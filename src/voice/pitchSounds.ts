import type { PitchSfx, TakeRotation } from "./matchTakes";

// Tone, flutter and envelope differ independently. The same whistle body
// sounds for all the blasts of a call, with a longer falling final note.
const whistles = [
  { name: "Sharp", hz: 3090, beat: 93, trill: 34, dip: 110, short: 0.194, long: 0.66, gap: 0.156 },
  { name: "Pea trill", hz: 2760, beat: 154, trill: 25, dip: 164, short: 0.266, long: 0.79, gap: 0.127 },
  { name: "Twin chamber", hz: 2985, beat: 216, trill: 42, dip: 68, short: 0.218, long: 0.73, gap: 0.196 },
  { name: "Breathy", hz: 2590, beat: 118, trill: 30, dip: 128, short: 0.245, long: 0.82, gap: 0.163 },
];
// The contact bank is packed on a 320 ms grid. Metal, mesh and turf
// sounds use two slots for their longer tails. Leave a gap at every cut.
function take(name: string, slot: number, width = 1) {
  return { name, offset: 0.32 * slot, length: 0.32 * width - 0.035 };
}
function takes(name: string, start: number, count: number, width = 1) {
  return Array.from({ length: count }, (_, i) => take(name + " " + (i + 1), start + width * i, width));
}
const strikes = {
  touch: takes("Touch", 0, 7),
  pass: takes("Pass", 7, 6),
  drive: takes("Drive", 13, 6),
};
const posts = {
  post: [take("Post 1", 34, 2), take("Post 2", 38, 2), take("Post 3", 42, 2)],
  bar: [take("Crossbar 1", 36, 2), take("Crossbar 2", 40, 2), take("Crossbar 3", 44, 2)],
};
export const effects = {
  sfx_kick: [...strikes.touch, ...strikes.pass, ...strikes.drive],
  sfx_bounce: takes("Bounce", 19, 5),
  sfx_glove: takes("Gloves", 24, 5),
  sfx_header: takes("Header", 29, 5),
  sfx_post: [...posts.post, ...posts.bar],
  sfx_net: takes("Net", 46, 3, 2),
  sfx_tackle: takes("Tackle", 52, 3, 2),
  sfx_whistle: whistles,
};

/** Select the physical contact first, independently of distance and mix gain. */
export function contactTake(kind: PitchSfx, impact: Impact, rotation: TakeRotation, previewIndex?: number) {
  const all = effects[`sfx_${kind}`];
  if (previewIndex !== undefined) return all[previewIndex];
  const group = impact.strike ?? "pass";
  if (kind === "kick") return strikes[group][rotation.next(group, strikes[group].length)];
  if (kind === "post" && impact.surface) {
    const pool = posts[impact.surface];
    return pool[rotation.next("frame-" + impact.surface, pool.length)];
  }
  return all[rotation.next(kind, all.length)];
}

export function distanceMix(metres: number) {
  // A compressed distance law keeps the far touchline audible. Limit travel
  // time to one tracking frame, even when the match clock is accelerated.
  const d = Math.max(0, metres - 8);
  return { gain: 1 / (1 + d / 31), cutoff: 16000 / (1 + d / 20), delay: Math.min(0.095, d / 343) };
}

export interface Impact {
  gain?: number;
  pitch?: number;
  pan?: number;
  distance?: number;
  strike?: keyof typeof strikes;
  surface?: "post" | "bar";
}
export type WhistleCall = "restart" | "foul" | "offside" | "booking" | "penalty" | "half_time" | "full_time";
export function whistlePattern(call: WhistleCall, index: number) {
  const w = whistles[index];
  const count = call === "full_time" ? 3 : call === "half_time" ? 2 : 1;
  const held = count > 1 || call === "booking" || call === "penalty";
  const duration = call === "restart" ? 1.34 : call === "offside" ? 0.79 : call === "penalty" ? 0.76 : 1;
  return Array.from({ length: count }, (_, i) => ({
    delay: i * (w.short + w.gap),
    length: (held && i === count - 1 ? w.long : w.short) * duration,
  }));
}

// Only the referee whistle still uses generated breath and tones.
const noiseCache = new WeakMap<BaseAudioContext, AudioBuffer>();
export class PitchSounds {
  readonly out: GainNode;
  constructor(
    private c: BaseAudioContext,
    destination: AudioNode,
  ) {
    this.out = c.createGain();
    this.out.connect(destination);
    // Two quiet early reflections from the stands give dry pitch sounds
    // some distance. No feedback or repeated tail between whistle blasts.
    const filter = c.createBiquadFilter();
    filter.type = "lowpass";
    filter.frequency.value = 3400;
    this.out.connect(filter);
    for (const [seconds, gain, pan] of [
      [0.032, 0.18, -0.52],
      [0.058, 0.11, 0.62],
    ]) {
      const delay = c.createDelay(0.1),
        reflection = c.createGain(),
        side = c.createStereoPanner();
      delay.delayTime.value = seconds;
      reflection.gain.value = gain;
      side.pan.value = pan;
      filter.connect(delay).connect(reflection).connect(side).connect(destination);
    }
  }
  private burst(t: number, hz: number, amp: number, duration: number, q = 1.2, dest: AudioNode = this.out) {
    const c = this.c;
    let noise = noiseCache.get(c);
    if (!noise) {
      noise = c.createBuffer(1, c.sampleRate, c.sampleRate);
      const data = noise.getChannelData(0);
      for (let k = 0; k < data.length; k++) data[k] = Math.random() * 2 - 1;
      noiseCache.set(c, noise);
    }
    const src = c.createBufferSource(),
      filter = c.createBiquadFilter(),
      g = c.createGain();
    src.buffer = noise;
    filter.type = "bandpass";
    filter.frequency.value = hz;
    filter.Q.value = q;
    g.gain.setValueAtTime(0, t);
    g.gain.linearRampToValueAtTime(amp, t + 0.004);
    g.gain.exponentialRampToValueAtTime(0.00001, t + duration);
    src.connect(filter).connect(g).connect(dest);
    src.start(t, Math.random() * (1 - duration), duration);
  }
  /** A separate signal path per contact lets near and far sounds overlap. */
  at({ distance, pan = 0 }: Impact): AudioNode {
    if (distance === undefined && !pan) return this.out;
    const side = this.c.createStereoPanner();
    side.pan.value = pan;
    side.connect(this.out);
    if (distance === undefined) return side;
    const mix = distanceMix(distance);
    const input = this.c.createGain(),
      filter = this.c.createBiquadFilter(),
      delay = this.c.createDelay(0.1);
    input.gain.value = mix.gain;
    filter.type = "lowpass";
    filter.frequency.value = Math.min(this.c.sampleRate / 2, mix.cutoff);
    filter.Q.value = -3;
    delay.delayTime.value = mix.delay;
    input.connect(filter).connect(delay).connect(side);
    return input;
  }
  whistle(call: WhistleCall, index: number, gain: number, pitch: number, dest: AudioNode) {
    const c = this.c,
      start = c.currentTime,
      w = whistles[index];
    for (const { delay, length } of whistlePattern(call, index)) {
      const t = start + delay,
        end = t + length;
      this.burst(t, w.hz * pitch, 0.041 * gain, 0.086, 2, dest);
      const flutter = c.createOscillator(),
        depth = c.createGain();
      flutter.frequency.value = w.trill;
      depth.gain.value = w.dip * pitch;
      flutter.connect(depth);
      for (const [delta, level] of [
        [0, 0.072],
        [w.beat, 0.043],
      ]) {
        const o = c.createOscillator(),
          g = c.createGain();
        const hz = (w.hz + delta) * pitch;
        o.frequency.setValueAtTime(hz * 0.89, t);
        o.frequency.linearRampToValueAtTime(hz, t + 0.019);
        o.frequency.linearRampToValueAtTime(hz * 0.994, end - 0.053);
        o.frequency.exponentialRampToValueAtTime(hz * 0.86, end);
        depth.connect(o.frequency);
        g.gain.setValueAtTime(0, t);
        g.gain.linearRampToValueAtTime(level * gain, t + 0.015);
        g.gain.linearRampToValueAtTime(level * gain * 0.87, end - 0.047);
        g.gain.exponentialRampToValueAtTime(0.00001, end);
        o.connect(g).connect(dest);
        o.start(t);
        o.stop(end);
      }
      flutter.start(t);
      flutter.stop(end);
    }
  }
}
