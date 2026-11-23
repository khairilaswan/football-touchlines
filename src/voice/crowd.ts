/**
 * Stadium crowd audio powered by royalty-free stadium recordings
 * (`public/audio/crowd/*.ogg`), dynamically mixed with Web Audio for:
 * - continuous stadium atmosphere (no synthetic ocean-wave noise),
 * - distinct home-goal roar vs. away-goal (home silence/groan + away-end cheer
 *   scaled by travelling support),
 * - big-chance gasps, saves, cards/red-card boos, and referee whistles.
 */

export type CrowdMoment =
  | "goal_home"
  | "goal_away"
  | "chance_home"
  | "chance_away"
  | "save"
  | "card"
  | "red"
  | "kickoff"
  | "half_time"
  | "full_time"
  | "sub"
  | "injury"
  | "var_check"
  | "var_roar"
  | "var_boo";

type StemKey = "ambient" | "goal_home" | "goal_away" | "chance" | "boo" | "applause";

const STEM_BASE: Record<StemKey, string> = {
  ambient: "/audio/crowd/ambient",
  goal_home: "/audio/crowd/goal_home",
  goal_away: "/audio/crowd/goal_away",
  chance: "/audio/crowd/chance",
  boo: "/audio/crowd/boo",
  applause: "/audio/crowd/applause",
};

function preferredExts(): [string, string] {
  try {
    const a = document.createElement("audio");
    if (a.canPlayType('audio/ogg; codecs="vorbis"')) return [".ogg", ".mp3"];
  } catch {
    /* ignore */
  }
  return [".mp3", ".ogg"];
}

let ctx: AudioContext | null = null;
const decodedCache = new Map<StemKey, AudioBuffer>();
const loadingCache = new Map<StemKey, Promise<AudioBuffer | null>>();

function audio(): AudioContext {
  if (!ctx) ctx = new AudioContext();
  if (ctx.state === "suspended") void ctx.resume();
  return ctx;
}

async function fetchDecode(c: AudioContext, url: string): Promise<AudioBuffer | null> {
  try {
    const r = await fetch(url);
    if (!r.ok) return null;
    const buf = await r.arrayBuffer();
    return await c.decodeAudioData(buf);
  } catch {
    return null;
  }
}

function loadStem(c: AudioContext, key: StemKey): Promise<AudioBuffer | null> {
  const hit = decodedCache.get(key);
  if (hit) return Promise.resolve(hit);
  const inflight = loadingCache.get(key);
  if (inflight) return inflight;
  const [first, second] = preferredExts();
  const base = STEM_BASE[key];
  const p = fetchDecode(c, base + first)
    .then((decoded) => decoded ?? fetchDecode(c, base + second))
    .then((decoded) => {
      if (decoded) decodedCache.set(key, decoded);
      return decoded;
    });
  loadingCache.set(key, p);
  return p;
}

export class Crowd {
  private c: AudioContext;
  private out: GainNode;
  private bed: GainNode;
  private bedSrc: AudioBufferSourceNode | null = null;
  private volume: number;
  private awayShare: number;
  private atmosphere: number;
  private tension = 0;
  private timer: number;
  private stopped = false;

  /**
   * @param volume Master crowd volume (0..1)
   * @param awayShare Fraction of travelling away supporters (0..1)
   * @param atmosphere Intensity multiplier (1.0 normal .. 1.35 derby/cup final cauldron)
   */
  constructor(volume: number, awayShare = 0.08, atmosphere = 1.0) {
    this.c = audio();
    this.volume = volume;
    this.awayShare = Math.min(0.65, Math.max(0.04, awayShare));
    this.atmosphere = Math.min(1.4, Math.max(0.85, atmosphere));
    this.out = this.c.createGain();
    this.out.gain.value = 0;
    this.out.connect(this.c.destination);
    this.bed = this.c.createGain();
    this.bed.gain.value = 0.48 * this.atmosphere;
    this.bed.connect(this.out);

    // Preload all royalty-free stems and start the seamless stadium ambient loop.
    (Object.keys(STEM_BASE) as StemKey[]).forEach((k) => {
      void loadStem(this.c, k).then((buf) => {
        if (k === "ambient" && buf && !this.stopped && !this.bedSrc) {
          const src = this.c.createBufferSource();
          src.buffer = buf;
          src.loop = true;
          src.connect(this.bed);
          src.start(0, Math.random() * Math.max(0.1, buf.duration - 1));
          this.bedSrc = src;
        }
      });
    });

    this.out.gain.setTargetAtTime(volume, this.c.currentTime, 0.8);
    // Tension gradually settles back toward baseline stadium atmosphere.
    this.timer = window.setInterval(() => {
      this.tension *= 0.88;
      const t = this.c.currentTime;
      this.bed.gain.setTargetAtTime((0.44 + 0.34 * this.tension) * this.atmosphere, t, 0.45);
    }, 450);
  }

  setVolume(v: number) {
    this.volume = v;
    if (this.c.state === "suspended" && v > 0) void this.c.resume();
    this.out.gain.setTargetAtTime(v, this.c.currentTime, 0.25);
  }

  /** Quieter while paused or watching a replay; back up when play resumes. */
  hush(on: boolean) {
    if (this.stopped) return;
    this.out.gain.setTargetAtTime(on ? this.volume * 0.3 : this.volume, this.c.currentTime, 0.45);
  }

  private playStem(key: StemKey, gain: number, playbackRate = 1.0, offset = 0, duration?: number) {
    if (this.stopped) return;
    const play = (buf: AudioBuffer | null) => {
      if (!buf || this.stopped) return;
      const t = this.c.currentTime;
      const src = this.c.createBufferSource();
      src.buffer = buf;
      src.playbackRate.value = playbackRate;
      const g = this.c.createGain();
      g.gain.setValueAtTime(0.0001, t);
      g.gain.linearRampToValueAtTime(gain, t + 0.08);
      src.connect(g).connect(this.out);
      const startOff = Math.min(offset, Math.max(0, buf.duration - 0.2));
      if (duration !== undefined) {
        src.start(t, startOff, Math.min(duration, buf.duration - startOff));
      } else {
        src.start(t, startOff);
      }
    };
    const cached = decodedCache.get(key);
    if (cached) play(cached);
    else void loadStem(this.c, key).then(play);
  }

  /** Temporarily ducks the home stadium bed (e.g. stunned silence on an away goal). */
  private duckBed(level: number, holdSeconds: number) {
    const t = this.c.currentTime;
    this.bed.gain.cancelScheduledValues(t);
    this.bed.gain.setTargetAtTime(level, t, 0.15);
    this.bed.gain.setTargetAtTime(0.46, t + holdSeconds, 0.9);
  }

  /** The referee's whistle: `blasts` short peeps, or one long one. */
  whistle(blasts: number, long = false) {
    const t0 = this.c.currentTime;
    for (let b = 0; b < blasts; b++) {
      const t = t0 + b * 0.42;
      const len = long && b === blasts - 1 ? 0.85 : 0.25;
      const o = this.c.createOscillator();
      o.type = "triangle";
      o.frequency.value = 2880;
      const lfo = this.c.createOscillator();
      lfo.frequency.value = 29;
      const depth = this.c.createGain();
      depth.gain.value = 135;
      lfo.connect(depth).connect(o.frequency);
      const g = this.c.createGain();
      g.gain.setValueAtTime(0.0001, t);
      g.gain.exponentialRampToValueAtTime(0.14, t + 0.02);
      g.gain.setValueAtTime(0.14, t + len - 0.04);
      g.gain.exponentialRampToValueAtTime(0.0001, t + len);
      o.connect(g).connect(this.out);
      o.start(t);
      lfo.start(t);
      o.stop(t + len + 0.05);
      lfo.stop(t + len + 0.05);
    }
  }

  /** Something happened on the pitch. `fast` = high speed (only big moments sound). */
  moment(m: CrowdMoment, fast = false) {
    if (this.stopped) return;
    if (fast && !["goal_home", "goal_away", "half_time", "full_time", "red"].includes(m)) return;
    const awayBoost = 0.65 + this.awayShare * 1.1;
    switch (m) {
      case "goal_home":
        // Massive home stadium roar + cheering + prolonged applause.
        this.tension = 1;
        this.playStem("goal_home", 1.25, 0.98 + Math.random() * 0.05);
        this.playStem("applause", 0.65, 1.0, 0.15);
        break;
      case "goal_away":
        // Home end drops into stunned hush/groans while the travelling section erupts.
        this.tension = 0.25;
        this.duckBed(0.16, 2.8);
        this.playStem("goal_away", Math.min(1.15, 0.78 * awayBoost), 1.0 + Math.random() * 0.04);
        break;
      case "chance_home":
        this.tension = Math.min(1, this.tension + 0.55);
        this.playStem("chance", 0.85, 1.04);
        break;
      case "chance_away":
        this.tension = Math.min(1, this.tension + 0.35);
        this.playStem("chance", 0.52 * awayBoost, 0.92);
        break;
      case "save":
        this.playStem("applause", 0.55, 1.05, 0, 2.2);
        break;
      case "card":
        this.playStem("boo", 0.55, 1.02, 0, 1.9);
        break;
      case "red":
        this.whistle(1);
        this.tension = Math.min(1, this.tension + 0.5);
        this.playStem("boo", 1.0, 0.95);
        break;
      case "kickoff":
        this.whistle(1);
        this.playStem("applause", 0.75, 1.0, 0, 2.8);
        break;
      case "half_time":
        this.whistle(2, true);
        this.playStem("applause", 0.6, 0.98, 0, 3.0);
        break;
      case "full_time":
        this.whistle(3, true);
        this.playStem("applause", 0.95, 1.0);
        this.playStem("goal_home", 0.55, 0.96, 0.4, 3.5);
        break;
      case "sub":
        this.playStem("applause", 0.45, 1.02, 0, 2.0);
        break;
      case "injury":
        this.tension *= 0.45;
        this.duckBed(0.24, 2.0);
        break;
      case "var_check":
        this.tension = 0.7;
        this.duckBed(0.22, 3.2);
        this.playStem("chance", 0.42, 0.85, 0, 2.4);
        break;
      case "var_roar":
        this.tension = 1;
        this.playStem("goal_home", 1.1 * this.atmosphere, 1.0);
        break;
      case "var_boo":
        this.tension = 0.8;
        this.playStem("boo", 1.05 * this.atmosphere, 0.94);
        break;
    }
  }

  stop() {
    if (this.stopped) return;
    this.stopped = true;
    window.clearInterval(this.timer);
    const t = this.c.currentTime;
    this.out.gain.setTargetAtTime(0, t, 0.5);
    window.setTimeout(() => {
      try {
        this.bedSrc?.stop();
      } catch {
        /* stopped */
      }
      this.out.disconnect();
    }, 2500);
  }
}
