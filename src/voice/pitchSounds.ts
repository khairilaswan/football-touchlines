import type { PitchSfx } from "./matchTakes";

// Tone, flutter and envelope differ independently. The same whistle body
// sounds for all the blasts of a call, with a longer falling final note.
const whistles = [
  { name: "Sharp", hz: 3090, beat: 93, trill: 34, dip: 110, short: 0.194, long: 0.66, gap: 0.156 },
  { name: "Pea trill", hz: 2760, beat: 154, trill: 25, dip: 164, short: 0.266, long: 0.79, gap: 0.127 },
  { name: "Twin chamber", hz: 2985, beat: 216, trill: 42, dip: 68, short: 0.218, long: 0.73, gap: 0.196 },
  { name: "Breathy", hz: 2590, beat: 118, trill: 30, dip: 128, short: 0.245, long: 0.82, gap: 0.163 },
];
const kicks = [
  { name: "Inside foot", body: 149, low: 61, decay: 0.092, click: 1650, gain: 0.15 },
  { name: "Laces", body: 173, low: 48, decay: 0.126, click: 2670, gain: 0.22 },
  { name: "Drive", body: 126, low: 42, decay: 0.161, click: 1220, gain: 0.27 },
  { name: "Brush", body: 162, low: 68, decay: 0.078, click: 3140, gain: 0.13 },
];
const posts = [
  { name: "Post", partials: [526, 827, 1330], decay: 0.46 },
  { name: "Crossbar", partials: [377, 675, 1048], decay: 0.61 },
  { name: "Glancing blow", partials: [653, 1112, 1573], decay: 0.29 },
];
const nets = [
  { name: "Side net", hz: 2110, beats: [0, 0.051, 0.12], decay: 0.123 },
  { name: "Deep net", hz: 1130, beats: [0, 0.083, 0.156, 0.257], decay: 0.176 },
  { name: "Roof", hz: 1680, beats: [0, 0.029, 0.091, 0.171], decay: 0.145 },
];
// A glove slap and a grass bounce have different attacks even at the same speed.
function contact(name: string, body: number, click: number, decay: number, thud: number, noise: number) {
  return { name, body, click, decay, thud, noise };
}
export const effects = {
  sfx_kick: kicks, sfx_post: posts, sfx_net: nets, sfx_whistle: whistles,
  sfx_header: [
    contact("Forehead", 211, 910, 0.085, 0.16, 0.12),
    contact("Glance", 236, 1300, 0.07, 0.13, 0.135),
    contact("Firm header", 194, 820, 0.1, 0.19, 0.16),
  ],
  sfx_glove: [
    contact("Palm", 174, 1800, 0.12, 0.17, 0.28),
    contact("Latex slap", 201, 2690, 0.1, 0.14, 0.3),
    contact("Cushion", 151, 1070, 0.16, 0.16, 0.21),
  ],
  sfx_bounce: [
    contact("Grass", 128, 610, 0.125, 0.13, 0.084),
    contact("Skid", 157, 940, 0.093, 0.11, 0.118),
    contact("Hollow bounce", 139, 530, 0.155, 0.15, 0.09),
  ],
  sfx_tackle: [
    contact("Studs", 103, 1870, 0.22, 0.135, 0.23),
    contact("Turf", 118, 1250, 0.31, 0.1, 0.25),
    contact("Slide", 91, 2180, 0.36, 0.13, 0.21),
  ],
};
export interface Impact {
  gain?: number;
  pitch?: number;
  pan?: number;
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

// Reuse a short noise buffer per audio context. Each strike starts at
// a different point, so even a repeated take has a new transient.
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
  private ring(dest: AudioNode, t: number, from: number, to: number, amp: number, duration: number) {
    const c = this.c,
      o = c.createOscillator(),
      g = c.createGain();
    o.frequency.setValueAtTime(from, t);
    o.frequency.exponentialRampToValueAtTime(to, t + duration * 0.59);
    g.gain.setValueAtTime(0, t);
    g.gain.linearRampToValueAtTime(amp, t + 0.003);
    g.gain.exponentialRampToValueAtTime(0.00001, t + duration);
    o.connect(g).connect(dest);
    o.start(t);
    o.stop(t + duration);
  }
  impact(kind: PitchSfx, index: number, gain: number, pitch: number, pan: number) {
    const t = this.c.currentTime;
    const side = this.c.createStereoPanner();
    side.pan.value = pan;
    side.connect(this.out);
    if (kind === "kick") {
      const k = kicks[index];
      this.ring(side, t, k.body * pitch, k.low * pitch, gain * k.gain, k.decay);
      this.burst(t, k.click * pitch, gain * k.gain * 0.77, 0.046, 1.2, side);
      this.burst(t + 0.005, 416 * pitch, gain * 0.086, k.decay, 1.55, side);
    } else if (kind === "post") {
      const p = posts[index];
      this.burst(t, 1770 * pitch, gain * 0.22, 0.055, 1.2, side);
      p.partials.forEach((hz, i) =>
        this.ring(side, t, hz * pitch, hz * pitch * 0.996, (gain * 0.147) / (1 + i * 0.54), p.decay * (1 - i * 0.14)),
      );
    } else if (kind === "net") {
      const n = nets[index];
      n.beats.forEach((dt, i) => this.burst(t + dt, n.hz * pitch * (1 - i * 0.084), (gain * 0.23) / (1 + 0.43 * i), n.decay, 0.83, side));
    } else {
      const k = effects[`sfx_${kind}`][index];
      this.ring(side, t, k.body * pitch, k.body * pitch * 0.54, gain * k.thud, Math.min(k.decay, 0.12));
      this.burst(t, k.click * pitch, gain * k.noise, k.decay, 0.78, side);
      if (kind === "glove") this.burst(t + 0.018, 780 * pitch, gain * 0.14, 0.086, 1.1, side);
      if (kind === "tackle") this.burst(t + 0.054, 680 * pitch, gain * 0.18, k.decay, 0.55, side);
    }
  }
  whistle(call: WhistleCall, index: number, gain: number, pitch: number) {
    const c = this.c,
      start = c.currentTime,
      w = whistles[index];
    for (const { delay, length } of whistlePattern(call, index)) {
      const t = start + delay,
        end = t + length;
      this.burst(t, w.hz * pitch, 0.041 * gain, 0.086, 2);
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
        o.connect(g).connect(this.out);
        o.start(t);
        o.stop(end);
      }
      flutter.start(t);
      flutter.stop(end);
    }
  }
}
