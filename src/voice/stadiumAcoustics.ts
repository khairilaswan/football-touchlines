import type { StadiumSound, End } from "./supporters";
import type { Angle } from "../screens/career/live/three/cameras";

// Renderer world axes are X along the pitch, Y up, Z across it.
export interface Listener {
  x: number;
  y: number;
  z: number;
  rightX: number;
  rightZ: number;
  angle: Angle | "flat" | "zoom";
}
export function touchline(length = 105, width = 68): Listener {
  return { x: length / 2, y: 4, z: width + 8, rightX: 1, rightZ: 0, angle: "flat" };
}
const clamp = (n: number) => Math.min(1, Math.max(0, n));
export function locate(ear: Listener, x: number, y: number, z: number) {
  const dx = x - ear.x,
    dz = z - ear.z;
  const distance = Math.hypot(dx, dz, y - ear.y);
  const projection = (dx * ear.rightX + dz * ear.rightZ) / Math.max(1, distance);
  return { distance, pan: 0.81 * Math.max(-1, Math.min(1, projection)) };
}

/** Cover is a percentage. A stand under construction loses alternate bays.
 * MatchVisuals capacity already excludes unavailable seats. */
export function groundAcoustics(stadium: StadiumSound) {
  const { bowl, pitchLength: L = 105, pitchWidth: W = 68 } = stadium;
  const capacity = Math.max(1, stadium.capacity || stadium.attendance || 25000);
  const occupancy = stadium.attendance != null && Number.isFinite(stadium.attendance) ? clamp(stadium.attendance / capacity) : 0.8;
  const size = clamp(Math.sqrt(capacity / 80000));
  const design = bowl?.design;
  const corners = design ? design.corners.filter(Boolean).length / 4 : size * 0.75;
  const walls = [0, 1, 2, 3].map((side) => {
    const stand = design?.sides[side];
    const open = bowl?.closed[side] ? 0.5 : 1;
    const cover = clamp((stand?.cover ?? stadium.coveredPct ?? 80 * size) / 100);
    const tiers = clamp(((stand?.tiers ?? 1 + size * 2) - 1) / 2);
    const seats = stand?.capacity ?? capacity * (side % 2 ? 0.2 : 0.3);
    const depth = 9 + Math.min(27, (seats / (side % 2 ? W : L)) * 0.14);
    const height = 4 + tiers * 12 + depth * 0.32;
    const reflect = (0.07 + 0.57 * cover + 0.26 * tiers + 0.1 * corners) * open;
    return {
      x: side === 1 ? L + depth : side === 3 ? -depth : L / 2,
      z: side === 0 ? W + depth : side === 2 ? -depth : W / 2,
      y: height,
      delay: (2 * Math.hypot(depth, height)) / 343,
      gain: reflect * (0.17 - occupancy * 0.045),
      reflect,
    };
  });
  const enclosure = walls.reduce((n, w) => n + w.reflect, 0) / walls.length;
  const decay = (0.22 + 0.29 * size + 0.94 * enclosure + 0.39 * corners) * (1 - 0.27 * occupancy);
  return { walls, decay, cutoff: 6500 - 2550 * occupancy, tail: 0.026 + 0.29 * enclosure + 0.052 * corners };
}

export function perspective(ear: Listener) {
  const high = clamp((ear.y - 20) / 85);
  const fan = ear.angle === "fanPov" || ear.angle === "crowd";
  const field = ["managerPov", "playerPov", "dugoutSeat", "refCam", "ballCam", "goalNet", "touchline"].includes(ear.angle);
  return {
    pitch: fan ? 0.73 : field ? 1.22 : 1 - high * 0.23,
    crowd: fan ? 1.22 : field ? 0.88 : 1 - high * 0.24,
    cutoff: fan ? 15500 : field ? 12400 : 11900 - high * 7600,
    wet: (fan ? 1.16 : field ? 0.86 : 1) * (1 - high * 0.55),
  };
}

export function sectionPosition(ear: Listener, side: End, length: number, width: number) {
  // Visitors occupy the east end in stands.ts. Fans stay put at half time.
  const location = locate(ear, side ? length + 14 : -14, 6, width * 0.5);
  const near = clamp((65 - location.distance) / 55);
  return {
    pan: location.pan * (0.74 - near * 0.36),
    gain: Math.max(0.31, Math.min(1.44, 1.02 + (68 - location.distance) / 126)),
    cutoff: 7200 + near * 7500,
  };
}

/** Seeded, energy-normalised stereo impulse. Reserve the onset for direct sound. */
export function diffuseTail(rate: number, decay: number, channel: number) {
  const data = new Float32Array(Math.ceil((decay + 0.06) * rate));
  const onset = Math.round(0.055 * rate);
  let seed = 47471 + channel * 18661,
    energy = 0;
  for (let i = onset; i < data.length; i++) {
    seed = (Math.imul(1664525, seed) + 1013904223) >>> 0;
    const t = (i - onset) / rate;
    const value = (seed / 2147483648 - 1) * Math.min(1, t * 38) * Math.exp((-6.91 * t) / decay);
    data[i] = value;
    energy += value * value;
  }
  const scale = 1 / Math.sqrt(energy);
  for (let i = onset; i < data.length; i++) data[i] *= scale;
  return data;
}
function lowpass(c: BaseAudioContext, hz: number) {
  const filter = c.createBiquadFilter();
  filter.type = "lowpass";
  filter.frequency.value = Math.min(hz, c.sampleRate * 0.48);
  filter.Q.value = -3;
  return filter;
}

/** Both supporter ends and the pitch share one convolution. The crowd
 * recordings already have reflections so they need less of the room. */
export class StadiumAcoustics {
  readonly pitch: GainNode;
  readonly crowd: GainNode;
  readonly ends: { input: GainNode; tone: BiquadFilterNode; panner: StereoPannerNode }[];
  private tone: BiquadFilterNode;
  private wet: GainNode;
  private room: ConvolverNode;
  private previous?: Listener;
  private reflections: { gain: GainNode; panner: StereoPannerNode; wall: ReturnType<typeof groundAcoustics>["walls"][number] }[];
  constructor(
    private c: BaseAudioContext,
    destination: AudioNode,
    stadium: StadiumSound,
    background?: GainNode,
  ) {
    this.pitch = c.createGain();
    this.crowd = c.createGain();
    this.tone = lowpass(c, 12000);
    this.wet = c.createGain();
    this.ends = [0, 1].map(() => {
      const input = c.createGain(),
        tone = lowpass(c, 9000),
        panner = c.createStereoPanner();
      input.connect(tone).connect(panner).connect(this.crowd);
      return { input, tone, panner };
    });
    const profile = groundAcoustics(stadium);
    const send = lowpass(c, profile.cutoff),
      crowdSend = c.createGain();
    this.pitch.connect(destination);
    this.pitch.connect(send);
    const bus = background ? this.crowd.connect(background) : this.crowd;
    bus.connect(this.tone).connect(destination);
    this.tone.connect(crowdSend).connect(send);
    crowdSend.gain.value = 0.43;
    this.wet.connect(destination);
    this.reflections = profile.walls.map((wall) => {
      const delay = c.createDelay(0.4),
        gain = c.createGain(),
        panner = c.createStereoPanner();
      delay.delayTime.value = wall.delay;
      gain.gain.value = wall.gain;
      send.connect(delay).connect(gain).connect(panner).connect(this.wet);
      return { gain, panner, wall };
    });
    const left = diffuseTail(c.sampleRate, profile.decay, 0);
    const impulse = c.createBuffer(2, left.length, c.sampleRate);
    impulse.getChannelData(0).set(left);
    impulse.getChannelData(1).set(diffuseTail(c.sampleRate, profile.decay, 1));
    this.room = c.createConvolver();
    this.room.normalize = false;
    this.room.buffer = impulse;
    const tail = c.createGain();
    tail.gain.value = profile.tail;
    send.connect(this.room).connect(tail).connect(this.wet);
  }
  listen(ear: Listener, length: number, width: number) {
    // The renderer mutates the listener in place. Skip stationary cameras.
    const prev = this.previous;
    if (
      prev &&
      prev.angle === ear.angle &&
      prev.x === ear.x &&
      prev.y === ear.y &&
      prev.z === ear.z &&
      prev.rightX === ear.rightX &&
      prev.rightZ === ear.rightZ
    )
      return;
    this.previous = { ...ear };
    const now = this.c.currentTime;
    const smooth = (p: AudioParam, value: number) => p.setTargetAtTime(value, now, 0.07);
    const mix = perspective(ear);
    smooth(this.pitch.gain, mix.pitch);
    smooth(this.crowd.gain, mix.crowd);
    smooth(this.tone.frequency, mix.cutoff);
    smooth(this.wet.gain, mix.wet);
    for (const { gain, panner, wall } of this.reflections) {
      const { pan, distance } = locate(ear, wall.x, wall.y, wall.z);
      smooth(panner.pan, pan);
      smooth(gain.gain, wall.gain * Math.min(1.32, 140 / (80 + distance)));
    }
    this.ends.forEach(({ input, tone, panner }, i) => {
      const pos = sectionPosition(ear, i as End, length, width);
      smooth(input.gain, pos.gain);
      smooth(tone.frequency, pos.cutoff);
      smooth(panner.pan, pos.pan);
    });
  }
  dispose() {
    this.room.disconnect();
    this.room.buffer = null;
    this.pitch.disconnect();
    this.tone.disconnect();
    this.wet.disconnect();
  }
}
export const listeningPoints = {
  Touchline: touchline(),
  Broadcast: { ...touchline(), y: 17, angle: "broadcast" },
  "Reverse broadcast": { ...touchline(), z: -8, y: 17, rightX: -1, angle: "reverseBroadcast" },
  Manager: { ...touchline(), x: 44, y: 1.72, z: 70, angle: "managerPov" },
  "Home end": { x: -12, y: 8, z: 34, rightX: 0, rightZ: 1, angle: "fanPov" },
  "Away end": { x: 117, y: 8, z: 34, rightX: 0, rightZ: -1, angle: "fanPov" },
  Aerial: { ...touchline(), y: 105, angle: "aerial" },
} satisfies Record<string, Listener>;
