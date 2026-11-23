import { audio } from "./player";

/**
 * The crowd at a match, made on the fly (no recordings, so nothing to
 * license): a murmur that rises as chances come, a roar for a home goal and a
 * groan for an away one, applause for saves, boos for cards and the
 * referee's whistle. It follows the match engine's events, so it fits what is
 * on the pitch.
 */

function noise(c: AudioContext, seconds: number): AudioBuffer {
  const len = Math.floor(c.sampleRate * seconds);
  const buf = c.createBuffer(2, len, c.sampleRate);
  for (let ch = 0; ch < 2; ch++) {
    const d = buf.getChannelData(ch);
    // Pinkish noise: many voices at once.
    let b0 = 0,
      b1 = 0,
      b2 = 0;
    for (let i = 0; i < len; i++) {
      const w = Math.random() * 2 - 1;
      b0 = 0.99765 * b0 + w * 0.099046;
      b1 = 0.963 * b1 + w * 0.2965164;
      b2 = 0.57 * b2 + w * 1.0526913;
      d[i] = (b0 + b1 + b2 + w * 0.1848) * 0.18;
    }
  }
  return buf;
}

/** Hands clapping: short random clicks. */
function claps(c: AudioContext, seconds: number, density: number): AudioBuffer {
  const len = Math.floor(c.sampleRate * seconds);
  const buf = c.createBuffer(2, len, c.sampleRate);
  for (let ch = 0; ch < 2; ch++) {
    const d = buf.getChannelData(ch);
    const n = Math.floor(seconds * density);
    for (let k = 0; k < n; k++) {
      const at = Math.floor(Math.random() * (len - 800));
      const amp = 0.3 + Math.random() * 0.5;
      for (let i = 0; i < 700; i++) d[at + i] += (Math.random() * 2 - 1) * amp * Math.exp(-i / 90);
    }
    // Fade in and out.
    for (let i = 0; i < len; i++) d[i] *= Math.min(1, i / (c.sampleRate * 0.3), (len - i) / (c.sampleRate * 1.2)) * 0.25;
  }
  return buf;
}

export type CrowdMoment = "goal_home" | "goal_away" | "chance_home" | "chance_away" | "save" | "card" | "red" | "kickoff" | "half_time" | "full_time" | "sub" | "injury";

export class Crowd {
  private c: AudioContext;
  private out: GainNode;
  private bed: GainNode;
  private bedFilter: BiquadFilterNode;
  private src: AudioBufferSourceNode;
  private noiseBuf: AudioBuffer;
  private volume: number;
  private tension = 0;
  private timer: number;
  private stopped = false;

  constructor(volume: number) {
    this.c = audio();
    this.volume = volume;
    this.out = this.c.createGain();
    this.out.gain.value = 0;
    this.out.connect(this.c.destination);
    this.noiseBuf = noise(this.c, 6);
    this.bedFilter = this.c.createBiquadFilter();
    this.bedFilter.type = "bandpass";
    this.bedFilter.frequency.value = 520;
    this.bedFilter.Q.value = 0.6;
    this.bed = this.c.createGain();
    this.bed.gain.value = 0.5;
    this.src = this.c.createBufferSource();
    this.src.buffer = this.noiseBuf;
    this.src.loop = true;
    this.src.connect(this.bedFilter).connect(this.bed).connect(this.out);
    this.src.start();
    this.out.gain.setTargetAtTime(volume, this.c.currentTime, 1.2);
    // Tension eases back to the murmur; the bed breathes a little.
    this.timer = window.setInterval(() => {
      this.tension *= 0.85;
      const t = this.c.currentTime;
      const wobble = 0.08 * Math.sin(t / 3.1) + 0.05 * Math.sin(t / 1.7);
      this.bed.gain.setTargetAtTime(0.42 + 0.5 * this.tension + wobble, t, 0.4);
      this.bedFilter.frequency.setTargetAtTime(480 + 520 * this.tension, t, 0.4);
    }, 400);
  }

  setVolume(v: number) {
    this.volume = v;
    this.out.gain.setTargetAtTime(v, this.c.currentTime, 0.3);
  }

  /** Quieter while paused or watching a replay; back up when play resumes. */
  hush(on: boolean) {
    if (this.stopped) return;
    this.out.gain.setTargetAtTime(on ? this.volume * 0.35 : this.volume, this.c.currentTime, 0.5);
  }

  private burst(freq: number, q: number, peak: number, attack: number, hold: number, release: number, sweepTo?: number) {
    const t = this.c.currentTime;
    const s = this.c.createBufferSource();
    s.buffer = this.noiseBuf;
    s.loop = true;
    const f = this.c.createBiquadFilter();
    f.type = "bandpass";
    f.frequency.setValueAtTime(freq, t);
    if (sweepTo) f.frequency.linearRampToValueAtTime(sweepTo, t + attack + hold + release);
    f.Q.value = q;
    const g = this.c.createGain();
    g.gain.setValueAtTime(0.0001, t);
    g.gain.exponentialRampToValueAtTime(peak, t + attack);
    g.gain.setValueAtTime(peak, t + attack + hold);
    g.gain.exponentialRampToValueAtTime(0.0001, t + attack + hold + release);
    s.connect(f).connect(g).connect(this.out);
    s.start(t, Math.random() * 4);
    s.stop(t + attack + hold + release + 0.1);
  }

  private applause(seconds: number, density: number, level: number) {
    const s = this.c.createBufferSource();
    s.buffer = claps(this.c, seconds, density);
    const g = this.c.createGain();
    g.gain.value = level;
    s.connect(g).connect(this.out);
    s.start();
  }

  /** The referee's whistle: `blasts` short peeps, or one long one. */
  whistle(blasts: number, long = false) {
    const t0 = this.c.currentTime;
    for (let b = 0; b < blasts; b++) {
      const t = t0 + b * 0.45;
      const len = long && b === blasts - 1 ? 0.9 : 0.28;
      const o = this.c.createOscillator();
      o.type = "triangle";
      o.frequency.value = 2900;
      // The pea in the whistle: a fast trill.
      const lfo = this.c.createOscillator();
      lfo.frequency.value = 28;
      const depth = this.c.createGain();
      depth.gain.value = 140;
      lfo.connect(depth).connect(o.frequency);
      const g = this.c.createGain();
      g.gain.setValueAtTime(0.0001, t);
      g.gain.exponentialRampToValueAtTime(0.16, t + 0.02);
      g.gain.setValueAtTime(0.16, t + len - 0.04);
      g.gain.exponentialRampToValueAtTime(0.0001, t + len);
      o.connect(g).connect(this.out);
      o.start(t);
      lfo.start(t);
      o.stop(t + len + 0.05);
      lfo.stop(t + len + 0.05);
    }
  }

  /** Something happened on the pitch. `fast` = the match is running at high speed (only the big moments sound). */
  moment(m: CrowdMoment, fast = false) {
    if (this.stopped) return;
    if (fast && !["goal_home", "goal_away", "half_time", "full_time", "red"].includes(m)) return;
    switch (m) {
      case "goal_home":
        this.tension = 1;
        this.burst(900, 0.5, 1.6, 0.25, 2.2, 2.5);
        this.burst(1800, 0.8, 0.6, 0.3, 1.8, 2.0);
        this.applause(6, 260, 1.1);
        break;
      case "goal_away":
        // The away end celebrates, the home end groans.
        this.burst(1100, 0.9, 0.45, 0.2, 1.4, 1.6);
        this.burst(420, 1.2, 0.7, 0.3, 0.6, 1.6, 240);
        break;
      case "chance_home":
        this.tension = Math.min(1, this.tension + 0.6);
        this.burst(700, 0.8, 0.8, 0.5, 0.3, 1.0, 380);
        break;
      case "chance_away":
        this.tension = Math.min(1, this.tension + 0.35);
        this.burst(520, 1.0, 0.5, 0.4, 0.2, 0.9, 320);
        break;
      case "save":
        this.applause(2.5, 160, 0.7);
        break;
      case "card":
        this.burst(260, 2.0, 0.5, 0.3, 0.8, 1.0);
        break;
      case "red":
        this.whistle(1);
        this.burst(260, 2.0, 0.9, 0.3, 1.6, 1.4);
        break;
      case "kickoff":
        this.whistle(1);
        this.applause(3, 200, 0.8);
        break;
      case "half_time":
        this.whistle(2, true);
        this.applause(4, 140, 0.6);
        break;
      case "full_time":
        this.whistle(3, true);
        this.applause(7, 200, 0.9);
        break;
      case "sub":
        this.applause(2.5, 90, 0.5);
        break;
      case "injury":
        this.tension *= 0.5;
        break;
    }
  }

  stop() {
    if (this.stopped) return;
    this.stopped = true;
    window.clearInterval(this.timer);
    const t = this.c.currentTime;
    this.out.gain.setTargetAtTime(0, t, 0.6);
    window.setTimeout(() => {
      try {
        this.src.stop();
      } catch {
        /* stopped */
      }
      this.out.disconnect();
    }, 3000);
  }
}
