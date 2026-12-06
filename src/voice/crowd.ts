/**
 * Stadium crowd audio powered by royalty-free stadium recordings
 * (`public/audio/crowd/*.ogg`), dynamically mixed with Web Audio for:
 * - multi-layer phase-drifting stadium atmosphere (eliminating obvious loop repetition),
 * - distinct home-goal roar vs. away-goal (home stunned silence + travelling cheer),
 * - granular reactive triggers (home ball-steals, decisions against home side,
 *   set-piece anticipation, woodwork gasps, VAR drama, late close-game tension),
 * - subtle on-pitch micro-SFX (leather kick thud, woodwork clang, net swish, referee whistle).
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
  | "var_boo"
  | "steal_home"
  | "decision_against_home"
  | "set_piece_home"
  | "woodwork"
  | "penalty_home"
  | "penalty_away";

export type PitchSfx = "kick" | "post" | "net";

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
/** Every crowd that has not been stopped yet. */
const live = new Set<Crowd>();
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

import { getSlotConfig, loadCustomClip, loadMatchSoundConfig, type SoundOccasion } from "./matchSoundConfig";

const customDecodedCache = new Map<SoundOccasion, AudioBuffer | null>();

export function clearCustomAudioCache(id?: SoundOccasion) {
  if (id) customDecodedCache.delete(id);
  else customDecodedCache.clear();
}

if (typeof window !== "undefined") {
  window.addEventListener("fsw-match-sound-changed", () => customDecodedCache.clear());
}

async function loadCustomBuffer(c: AudioContext, id: SoundOccasion): Promise<AudioBuffer | null> {
  if (customDecodedCache.has(id)) return customDecodedCache.get(id) ?? null;
  const clip = await loadCustomClip(id);
  if (!clip) {
    customDecodedCache.set(id, null);
    return null;
  }
  try {
    const buf = await c.decodeAudioData(clip.data.slice(0));
    customDecodedCache.set(id, buf);
    return buf;
  } catch {
    customDecodedCache.set(id, null);
    return null;
  }
}

/**
 * Stops every crowd still playing. A safety net for when a match screen
 * closes: no crowd may outlive the match it belongs to.
 */
export function stopAllCrowds() {
  for (const c of [...live]) c.stop();
}

export class Crowd {
  private c: AudioContext;
  private out: GainNode;
  private bed: GainNode;
  private bedSrcs: AudioBufferSourceNode[] = [];
  private lfos: OscillatorNode[] = [];
  private volume: number;
  private awayShare: number;
  private atmosphere: number;
  private tension = 0;
  private cauldron = 0;
  private duckUntil = 0;
  private nextSwellAt = 0;
  private lastMomentAt = new Map<string, number>();
  private hushed = false;
  private timer: number;
  private stopped = false;
  private noiseBuf: AudioBuffer;

  /**
   * @param volume Master crowd volume (0..1)
   * @param awayShare Fraction of travelling away supporters (0..1)
   * @param atmosphere Intensity multiplier (1.0 normal .. 1.35 derby/cup final cauldron)
   */
  constructor(volume: number, awayShare = 0.08, atmosphere = 1.0) {
    this.c = audio();
    live.add(this);
    this.volume = volume;
    this.awayShare = Math.min(0.65, Math.max(0.04, awayShare));
    this.atmosphere = Math.min(1.4, Math.max(0.85, atmosphere));
    this.out = this.c.createGain();
    this.out.gain.value = 0;
    this.out.connect(this.c.destination);
    this.bed = this.c.createGain();
    const cfg = loadMatchSoundConfig();
    const ambSlot = getSlotConfig(cfg, "ambient");
    this.bed.gain.value = ambSlot.muted ? 0 : 0.46 * this.atmosphere * cfg.mix.ambientGain * ambSlot.volume;
    this.bed.connect(this.out);

    // Pre-generate 0.5s white noise buffer for subtle pitch micro-SFX (kick/net).
    const sr = this.c.sampleRate;
    this.noiseBuf = this.c.createBuffer(1, Math.floor(sr * 0.5), sr);
    const data = this.noiseBuf.getChannelData(0);
    for (let i = 0; i < data.length; i++) data[i] = Math.random() * 2 - 1;

    this.nextSwellAt = this.c.currentTime + 8 + Math.random() * 7;

    // Preload all royalty-free stems (or custom ambient clip if uploaded) and start a two-layer
    // phase-drifting ambient bed so the stadium atmosphere breathes organically.
    void loadCustomBuffer(this.c, "ambient").then((customAmb) => {
      if (customAmb && !this.stopped && this.bedSrcs.length === 0) {
        this.startAmbientLayers(customAmb);
      }
    });
    (Object.keys(STEM_BASE) as StemKey[]).forEach((k) => {
      void loadStem(this.c, k).then((buf) => {
        if (k === "ambient" && buf && !this.stopped && this.bedSrcs.length === 0 && !ambSlot.customName) {
          this.startAmbientLayers(buf);
        }
      });
    });

    this.out.gain.setTargetAtTime(volume * cfg.mix.masterGain, this.c.currentTime, 0.8);

    // Tension settles smoothly while respecting active ducking windows (`duckUntil`),
    // and triggers subtle organic stadium swells so the crowd feels genuinely alive.
    this.timer = window.setInterval(() => {
      if (this.stopped) return;
      this.tension *= 0.89;
      const t = this.c.currentTime;
      if (t >= this.duckUntil) {
        const target = (0.42 + 0.34 * this.tension + this.cauldron) * this.atmosphere;
        this.bed.gain.setTargetAtTime(target, t, 0.48);
      }
      if (!this.hushed && t >= this.duckUntil && t >= this.nextSwellAt && this.volume > 0.02) {
        this.nextSwellAt = t + 10 + Math.random() * 11;
        const pick = Math.random();
        if (pick < 0.55) {
          // Distant terrace chant/murmur variation
          this.playStem("ambient", 0.16 * this.atmosphere, 0.91 + Math.random() * 0.16, Math.random() * 8, 4.5, 1.1);
        } else {
          // Sporadic stand ripple / scattered applause
          this.playStem("applause", 0.14 * this.atmosphere, 0.92 + Math.random() * 0.14, Math.random() * 1.4, 2.4, 0.7);
        }
      }
    }, 450);
  }

  private startAmbientLayers(buf: AudioBuffer) {
    const dur = Math.max(0.5, buf.duration);
    const configs = [
      { rate: 0.968, offset: Math.random() * dur, filterFreq: 2200, baseGain: 0.56, lfoHz: 0.043, lfoDepth: 0.09 },
      { rate: 1.033, offset: (Math.random() * dur + dur * 0.47) % dur, filterFreq: 3400, baseGain: 0.48, lfoHz: 0.069, lfoDepth: 0.08 },
    ];
    for (const cfg of configs) {
      const src = this.c.createBufferSource();
      src.buffer = buf;
      src.loop = true;
      src.playbackRate.value = cfg.rate;

      const filter = this.c.createBiquadFilter();
      filter.type = "lowpass";
      filter.frequency.value = cfg.filterFreq;
      filter.Q.value = 0.6;

      const g = this.c.createGain();
      g.gain.value = cfg.baseGain;

      const lfo = this.c.createOscillator();
      lfo.type = "sine";
      lfo.frequency.value = cfg.lfoHz;
      const depth = this.c.createGain();
      depth.gain.value = cfg.lfoDepth;
      lfo.connect(depth).connect(g.gain);

      src.connect(filter).connect(g).connect(this.bed);
      src.start(0, cfg.offset % Math.max(0.2, dur - 0.5));
      lfo.start();
      this.bedSrcs.push(src);
      this.lfos.push(lfo);
    }
  }

  setVolume(v: number) {
    if (this.stopped) return;
    this.volume = v;
    if (this.c.state === "suspended" && v > 0) void this.c.resume();
    this.out.gain.setTargetAtTime(this.hushed ? v * 0.3 : v, this.c.currentTime, 0.25);
  }

  /** Raises baseline atmosphere slightly in tense late-match situations. */
  setMatchContext(minute: number, scoreDiff: number) {
    if (minute >= 75 && Math.abs(scoreDiff) <= 1) {
      this.cauldron = 0.14;
    } else if (minute >= 60 && Math.abs(scoreDiff) <= 1) {
      this.cauldron = 0.06;
    } else {
      this.cauldron = 0;
    }
  }

  /** Quieter while paused or watching a replay; back up when play resumes. */
  hush(on: boolean) {
    if (this.stopped) return;
    this.hushed = on;
    this.out.gain.setTargetAtTime(on ? this.volume * 0.3 : this.volume, this.c.currentTime, 0.45);
  }

  private playStem(key: StemKey, gain: number, playbackRate = 1.0, offset = 0, duration?: number, fadeIn = 0.08) {
    if (this.stopped) return;
    const play = (buf: AudioBuffer | null) => {
      if (!buf || this.stopped) return;
      const t = this.c.currentTime;
      const src = this.c.createBufferSource();
      src.buffer = buf;
      src.playbackRate.value = playbackRate;
      const startOff = Math.min(offset, Math.max(0, buf.duration - 0.25));
      const rawDur = duration !== undefined ? Math.min(duration, Math.max(0.15, buf.duration - startOff)) : Math.max(0.15, buf.duration - startOff);
      const realDur = rawDur / Math.max(0.5, playbackRate);
      const attack = Math.min(fadeIn, realDur * 0.32);
      const release = Math.min(0.32, realDur * 0.32);

      const g = this.c.createGain();
      g.gain.setValueAtTime(0.0001, t);
      g.gain.linearRampToValueAtTime(gain, t + attack);
      // Smooth fade-out before clip end so stems never click or pop.
      const fadeStart = Math.max(t + attack + 0.02, t + realDur - release);
      g.gain.setValueAtTime(gain, fadeStart);
      g.gain.linearRampToValueAtTime(0.0001, t + realDur);

      src.connect(g).connect(this.out);
      if (duration !== undefined) {
        src.start(t, startOff, rawDur);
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
    this.duckUntil = Math.max(this.duckUntil, t + holdSeconds);
    this.bed.gain.cancelScheduledValues(t);
    this.bed.gain.setTargetAtTime(level * this.atmosphere, t, 0.14);
    this.bed.gain.setTargetAtTime(0.44 * this.atmosphere, t + holdSeconds, 0.85);
  }

  private playCustomBuffer(buf: AudioBuffer, gain: number, rate = 1) {
    if (this.stopped) return;
    const t = this.c.currentTime;
    const src = this.c.createBufferSource();
    src.buffer = buf;
    src.playbackRate.value = Math.max(0.5, Math.min(2, rate));
    const g = this.c.createGain();
    g.gain.setValueAtTime(Math.max(0.0001, gain), t);
    src.connect(g).connect(this.out);
    src.start(t);
  }

  /** Subtle Web Audio micro-SFX for leather strikes, post clangs, and net swishes. */
  sfx(kind: PitchSfx) {
    if (this.stopped || this.hushed || this.volume <= 0.02) return;
    const cfg = loadMatchSoundConfig();
    const slotId: SoundOccasion = kind === "kick" ? "sfx_kick" : kind === "post" ? "sfx_post" : "sfx_net";
    const slot = getSlotConfig(cfg, slotId);
    if (slot.muted || cfg.mix.sfxGain <= 0.01) return;
    if (slot.cooldownMs > 0 && !this.cooledDown(`slot:${slotId}`, slot.cooldownMs / 1000)) return;
    const gainScale = cfg.mix.sfxGain * slot.volume;
    if (slot.customName) {
      void loadCustomBuffer(this.c, slotId).then((buf) => {
        if (buf) this.playCustomBuffer(buf, 0.7 * gainScale, slot.pitch);
      });
      return;
    }
    const t = this.c.currentTime;
    if (kind === "kick") {
      // Leather thump: short pitch-dropped sine + soft low-passed transient.
      const osc = this.c.createOscillator();
      osc.type = "sine";
      osc.frequency.setValueAtTime(125 * slot.pitch, t);
      osc.frequency.exponentialRampToValueAtTime(44 * slot.pitch, t + 0.065);
      const g = this.c.createGain();
      g.gain.setValueAtTime(0.0001, t);
      g.gain.linearRampToValueAtTime(0.22 * gainScale, t + 0.006);
      g.gain.exponentialRampToValueAtTime(0.0001, t + 0.085);
      osc.connect(g).connect(this.out);
      osc.start(t);
      osc.stop(t + 0.09);
    } else if (kind === "post") {
      // Metallic goalpost clang: inharmonic partials decaying crisply.
      for (const [freq, amp] of [
        [520, 0.16],
        [815, 0.11],
        [1290, 0.07],
      ] as const) {
        const osc = this.c.createOscillator();
        osc.type = "triangle";
        osc.frequency.setValueAtTime(freq * slot.pitch, t);
        const g = this.c.createGain();
        g.gain.setValueAtTime(amp * gainScale, t);
        g.gain.exponentialRampToValueAtTime(0.0001, t + 0.42);
        osc.connect(g).connect(this.out);
        osc.start(t);
        osc.stop(t + 0.45);
      }
    } else if (kind === "net") {
      // Crisp net ripple swish.
      const src = this.c.createBufferSource();
      src.buffer = this.noiseBuf;
      const bp = this.c.createBiquadFilter();
      bp.type = "bandpass";
      bp.frequency.setValueAtTime(1650 * slot.pitch, t);
      bp.Q.value = 1.4;
      const g = this.c.createGain();
      g.gain.setValueAtTime(0.0001, t);
      g.gain.linearRampToValueAtTime(0.18 * gainScale, t + 0.03);
      g.gain.exponentialRampToValueAtTime(0.0001, t + 0.24);
      src.connect(bp).connect(g).connect(this.out);
      src.start(t, 0, 0.26);
    }
  }

  /** The referee's whistle: `blasts` short peeps, or one long one. One call
   * blows the whistle once: a second call within a second (a foul and the
   * card that follows it, say) is the same blast and stays silent. */
  whistle(blasts: number, long = false) {
    if (this.stopped) return;
    if (!this.cooledDown("whistle", 1.0)) return;
    const cfg = loadMatchSoundConfig();
    const slot = getSlotConfig(cfg, "sfx_whistle");
    if (slot.muted || cfg.mix.sfxGain <= 0.01) return;
    const gainScale = cfg.mix.sfxGain * slot.volume;
    if (slot.customName) {
      void loadCustomBuffer(this.c, "sfx_whistle").then((buf) => {
        if (buf) this.playCustomBuffer(buf, 0.75 * gainScale, slot.pitch);
      });
      return;
    }
    const t0 = this.c.currentTime;
    for (let b = 0; b < blasts; b++) {
      const t = t0 + b * 0.42;
      const len = long && b === blasts - 1 ? 0.85 : 0.25;
      const o = this.c.createOscillator();
      o.type = "triangle";
      o.frequency.value = 2880 * slot.pitch;
      const lfo = this.c.createOscillator();
      lfo.frequency.value = 29;
      const depth = this.c.createGain();
      depth.gain.value = 135;
      lfo.connect(depth).connect(o.frequency);
      const g = this.c.createGain();
      g.gain.setValueAtTime(0.0001, t);
      g.gain.exponentialRampToValueAtTime(0.14 * gainScale, t + 0.02);
      g.gain.setValueAtTime(0.14 * gainScale, t + len - 0.04);
      g.gain.exponentialRampToValueAtTime(0.0001, t + len);
      o.connect(g).connect(this.out);
      o.start(t);
      lfo.start(t);
      o.stop(t + len + 0.05);
      lfo.stop(t + len + 0.05);
    }
  }

  private cooledDown(key: string, minSeconds: number): boolean {
    const now = this.c.currentTime;
    const prev = this.lastMomentAt.get(key) ?? -Infinity;
    if (now - prev < minSeconds) return false;
    this.lastMomentAt.set(key, now);
    return true;
  }

  /** Something happened on the pitch. `fast` = high speed (only big moments sound). */
  moment(m: CrowdMoment, fast = false) {
    if (this.stopped) return;
    if (fast && !["goal_home", "goal_away", "half_time", "full_time", "red", "penalty_home", "penalty_away"].includes(m)) return;
    const cfg = loadMatchSoundConfig();
    const slot = getSlotConfig(cfg, m);
    if (slot.muted) return;
    if (slot.cooldownMs > 0 && !this.cooledDown(`slot:${m}`, slot.cooldownMs / 1000)) return;
    if (slot.customName) {
      void loadCustomBuffer(this.c, m).then((buf) => {
        if (buf) this.playCustomBuffer(buf, 0.9 * slot.volume * cfg.mix.reactivity, slot.pitch);
      });
      return;
    }
    const awayBoost = 0.65 + this.awayShare * 1.1;
    const jitter = () => (0.96 + Math.random() * 0.09) * slot.pitch;
    switch (m) {
      case "goal_home":
        // Massive home stadium roar + net swish + prolonged applause.
        this.tension = 1;
        this.sfx("net");
        this.playStem("goal_home", 1.25 * this.atmosphere, 0.98 + Math.random() * 0.05);
        this.playStem("applause", 0.65, 1.0, 0.15);
        break;
      case "goal_away":
        // Home end drops into stunned hush/groans while the travelling section erupts.
        this.tension = 0.25;
        this.sfx("net");
        this.duckBed(0.14, 3.0);
        this.playStem("goal_away", Math.min(1.15, 0.78 * awayBoost), 1.0 + Math.random() * 0.04);
        break;
      case "chance_home":
        if (!this.cooledDown("chance", 1.4)) break;
        this.tension = Math.min(1, this.tension + 0.55);
        this.playStem("chance", 0.85 * this.atmosphere, 1.02 + Math.random() * 0.05);
        break;
      case "chance_away":
        if (!this.cooledDown("chance", 1.4)) break;
        this.tension = Math.min(1, this.tension + 0.35);
        this.playStem("chance", 0.52 * awayBoost, 0.9 + Math.random() * 0.05);
        break;
      case "woodwork":
        this.sfx("post");
        this.tension = Math.min(1, this.tension + 0.65);
        this.playStem("chance", 0.95 * this.atmosphere, 1.06, 0, 2.5);
        break;
      case "steal_home":
        // Punchy home-crowd burst when the home side wins a tackle / steals possession!
        if (!this.cooledDown("steal", 3.5)) break;
        this.tension = Math.min(1, this.tension + 0.25);
        this.playStem("applause", 0.44 * this.atmosphere, 1.04 + Math.random() * 0.06, Math.random() * 0.6, 1.65, 0.1);
        this.playStem("goal_home", 0.28 * this.atmosphere, 1.08 + Math.random() * 0.05, 0.25, 1.35, 0.14);
        break;
      case "decision_against_home":
        // Sharp jeers & indignation whenever a foul, card, offside, or penalty shout goes against the home side.
        if (!this.cooledDown("decision_home", 2.2)) break;
        this.tension = Math.min(1, this.tension + 0.38);
        this.playStem("boo", 0.84 * this.atmosphere, jitter(), Math.random() * 0.3, 2.2, 0.06);
        break;
      case "set_piece_home":
        // Rising anticipation swell for a home corner or dangerous free kick.
        if (!this.cooledDown("set_piece", 3.0)) break;
        this.tension = Math.min(1, this.tension + 0.34);
        this.playStem("applause", 0.48 * this.atmosphere, 0.98 + Math.random() * 0.05, 0.1, 2.2, 0.22);
        this.playStem("chance", 0.34 * this.atmosphere, 0.94, 0, 1.9, 0.25);
        break;
      case "penalty_home":
        this.whistle(1);
        this.tension = 0.92;
        this.playStem("goal_home", 0.65 * this.atmosphere, 1.04, 0.2, 2.4, 0.12);
        this.playStem("applause", 0.6 * this.atmosphere, 1.0, 0, 2.6, 0.15);
        break;
      case "penalty_away":
        this.whistle(1);
        this.tension = 0.88;
        this.duckBed(0.24, 2.4);
        this.playStem("boo", 1.05 * this.atmosphere, 0.94, 0, 3.0, 0.06);
        break;
      case "save":
        if (!this.cooledDown("save", 1.2)) break;
        this.playStem("applause", 0.55 * this.atmosphere, 1.02 + Math.random() * 0.06, 0, 2.1);
        break;
      case "card":
        this.playStem("boo", 0.58 * this.atmosphere, jitter(), 0, 1.9);
        break;
      case "red":
        this.whistle(1);
        this.tension = Math.min(1, this.tension + 0.55);
        this.playStem("boo", 1.05 * this.atmosphere, 0.95);
        break;
      case "kickoff":
        // The whistle itself comes with the kick-off note, as the ball is played.
        this.playStem("applause", 0.75 * this.atmosphere, 1.0, 0, 2.8);
        break;
      case "half_time":
        this.whistle(2, true);
        this.playStem("applause", 0.6, 0.98, 0, 3.0);
        break;
      case "full_time":
        this.whistle(3, true);
        this.playStem("applause", 0.95 * this.atmosphere, 1.0);
        this.playStem("goal_home", 0.55 * this.atmosphere, 0.96, 0.4, 3.5);
        break;
      case "sub":
        this.playStem("applause", 0.45, 1.02, 0, 2.0);
        break;
      case "injury":
        this.tension *= 0.45;
        this.duckBed(0.24, 2.2);
        break;
      case "var_check":
        this.tension = 0.72;
        this.duckBed(0.22, 3.4);
        this.playStem("chance", 0.42, 0.85, 0, 2.4);
        break;
      case "var_roar":
        this.tension = 1;
        this.playStem("goal_home", 1.1 * this.atmosphere, 1.0);
        break;
      case "var_boo":
        this.tension = 0.85;
        this.playStem("boo", 1.08 * this.atmosphere, 0.94);
        break;
    }
  }

  stop() {
    if (this.stopped) return;
    this.stopped = true;
    live.delete(this);
    window.clearInterval(this.timer);
    const t = this.c.currentTime;
    this.out.gain.setTargetAtTime(0, t, 0.5);
    window.setTimeout(() => {
      for (const s of this.bedSrcs) {
        try {
          s.stop();
        } catch {
          /* stopped */
        }
      }
      for (const l of this.lfos) {
        try {
          l.stop();
        } catch {
          /* stopped */
        }
      }
      this.bedSrcs = [];
      this.lfos = [];
      this.out.disconnect();
      // Nothing left to hear: let the audio device rest until the next match.
      if (live.size === 0 && this.c.state === "running") void this.c.suspend();
    }, 2500);
  }
}

/** Plays a short one-shot preview of any match engine sound occasion (used in Dev Studio). */
export async function previewMatchSound(occasion: SoundOccasion): Promise<void> {
  const c = audio();
  const cfg = loadMatchSoundConfig();
  const slot = getSlotConfig(cfg, occasion);
  if (slot.muted) return;
  const master = Math.max(0.05, cfg.mix.masterGain * slot.volume);
  const custom = await loadCustomBuffer(c, occasion);
  if (custom) {
    const src = c.createBufferSource();
    src.buffer = custom;
    src.playbackRate.value = Math.max(0.5, Math.min(2, slot.pitch));
    const g = c.createGain();
    g.gain.value = Math.min(1.5, 0.8 * master);
    src.connect(g).connect(c.destination);
    src.start(c.currentTime, 0, Math.min(custom.duration, 4.5));
    return;
  }
  const tmp = new Crowd(0.7, 0.12, 1.0);
  if (occasion === "ambient") {
    window.setTimeout(() => tmp.stop(), 2400);
  } else if (occasion === "sfx_kick") {
    tmp.sfx("kick");
    window.setTimeout(() => tmp.stop(), 400);
  } else if (occasion === "sfx_post") {
    tmp.sfx("post");
    window.setTimeout(() => tmp.stop(), 650);
  } else if (occasion === "sfx_net") {
    tmp.sfx("net");
    window.setTimeout(() => tmp.stop(), 500);
  } else if (occasion === "sfx_whistle") {
    tmp.whistle(1, false);
    window.setTimeout(() => tmp.stop(), 700);
  } else {
    tmp.moment(occasion as CrowdMoment, false);
    window.setTimeout(() => tmp.stop(), 2600);
  }
}

