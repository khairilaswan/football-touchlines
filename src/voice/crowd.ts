import { getSlotConfig, loadCustomClip, loadMatchSoundConfig, type SoundOccasion } from "./matchSoundConfig";
import { reactions, TakeRotation, type CrowdMoment, type PitchSfx, type StemKey } from "./matchTakes";
import { effects, PitchSounds, type WhistleCall } from "./pitchSounds";
export type { CrowdMoment, PitchSfx } from "./matchTakes";

export const matchSoundTakes = { ...reactions, ...effects };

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
      loadingCache.delete(key);
      if (decoded) decodedCache.set(key, decoded);
      return decoded;
    });
  loadingCache.set(key, p);
  return p;
}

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

// Limit repeat cues even when several events arrive on the same frame.
const spacing: Partial<Record<SoundOccasion, number>> = {
  chance_home: 1.4,
  chance_away: 1.4,
  steal_home: 3.5,
  decision_against_home: 2.2,
  set_piece_home: 3,
  save: 1.2,
  var_roar: 0.5,
  var_boo: 0.5,
  sfx_kick: 0.075,
};
const bigMoments: CrowdMoment[] = ["goal_home", "goal_away", "half_time", "full_time", "red", "penalty_home", "penalty_away"];
// Keep rare cues (especially period boundaries) rotating across matches in
// the same session. Studio previews should never change the next match.
const matchRotation = new TakeRotation();
const previewRotation = new TakeRotation();

export class Crowd {
  private c = audio();
  private out = this.c.createGain();
  private bed = this.c.createGain();
  private limiter = this.c.createDynamicsCompressor();
  private pitch = new PitchSounds(this.c, this.out);
  private cfg = loadMatchSoundConfig();
  private sources = new Set<AudioBufferSourceNode>();
  private last = new Map<string, number>();
  private loop?: AudioBufferSourceNode;
  private bedBuffer?: AudioBuffer;
  private nextBed = 0;
  private nextSwell = this.c.currentTime + 8 + Math.random() * 7;
  private tension = 0;
  private cauldron = 0;
  private duckUntil = 0;
  private duckLevel = 0;
  private hushed = false;
  private stopped = false;
  private timer?: number;

  constructor(
    private volume: number,
    private awayShare = 0.08,
    private atmosphere = 1,
    private preview?: { id: SoundOccasion; index: number },
  ) {
    live.add(this);
    this.awayShare = Math.min(0.65, Math.max(0.04, awayShare));
    this.atmosphere = Math.min(1.4, Math.max(0.85, atmosphere));
    // Keep headroom for a shot, net ripple and two stands cheering together.
    this.limiter.threshold.value = -6;
    this.limiter.knee.value = 6;
    this.limiter.ratio.value = 8;
    this.limiter.attack.value = 0.004;
    this.limiter.release.value = 0.19;
    this.bed.connect(this.out).connect(this.limiter).connect(this.c.destination);
    this.out.gain.value = volume * this.cfg.mix.masterGain;
    if (preview) return;

    this.bed.gain.value = 0;
    window.addEventListener("fsw-match-sound-changed", this.sync);
    for (const key of Object.keys(STEM_BASE) as StemKey[]) void loadStem(this.c, key);
    void this.startBed();
    this.timer = window.setInterval(() => {
      this.tension *= 0.91;
      this.updateBed();
    }, 350);
  }

  private sync = () => {
    const prev = getSlotConfig(this.cfg, "ambient");
    this.cfg = loadMatchSoundConfig();
    this.setVolume(this.volume);
    const slot = getSlotConfig(this.cfg, "ambient");
    if (slot.customName !== prev.customName || slot.pitch !== prev.pitch) {
      this.bedBuffer = undefined;
      this.nextBed = 0;
      this.bed.disconnect();
      this.bed = this.c.createGain();
      this.bed.connect(this.out);
      if (this.loop) this.loop.stop();
      this.loop = undefined;
      void this.startBed();
    }
    this.updateBed();
  };

  private async startBed() {
    const dest = this.bed;
    const slot = getSlotConfig(this.cfg, "ambient");
    const clip = slot.customName && (await loadCustomBuffer(this.c, "ambient"));
    const buffer = clip || (await loadStem(this.c, "ambient"));
    if (!buffer || this.stopped || dest !== this.bed) return;
    if (clip) {
      this.loop = this.source(clip, slot.pitch);
      this.loop.loop = true;
      this.loop.connect(dest);
      this.loop.start();
    } else {
      this.bedBuffer = buffer;
    }
    this.updateBed();
  }

  private updateBed() {
    const now = this.c.currentTime;
    const slot = getSlotConfig(this.cfg, "ambient");
    const level = now < this.duckUntil ? this.duckLevel : 0.42 + this.tension * 0.34 + this.cauldron;
    const gain = slot.muted ? 0 : this.cfg.mix.ambientGain * slot.volume * this.atmosphere;
    this.bed.gain.setTargetAtTime(gain * level, now, now < this.duckUntil || !gain ? 0.11 : 0.43);
    if (!this.bedBuffer || !gain || !this.volume) return;
    // Overlap irregular slices of the quieter part of the terrace recording.
    // Schedule ahead on the audio clock to avoid gaps between timer ticks.
    if (now + 1 >= this.nextBed) {
      const offsets = [0.1, 4.2, 8, 1.8, 6];
      const offset = offsets[matchRotation.next("terrace", offsets.length)] + Math.random() * 0.36;
      const rate = (0.96 + Math.random() * 0.08) * slot.pitch;
      const length = Math.min(5.8 + Math.random() * 2.3, 15.3 - offset);
      const start = Math.max(now, this.nextBed);
      this.cut(this.bedBuffer, this.bed, start, offset, length, rate, 1, Math.random() * 0.36 - 0.18, 1.1, 1.1);
      this.nextBed = start + length / rate - 1.1;
    }
    if (!this.hushed && now >= this.duckUntil && now >= this.nextSwell) {
      this.nextSwell = now + 10 + Math.random() * 12;
      this.arrange("ambient", this.pick("ambient"), 1, slot.pitch, this.bed);
    }
  }

  private duck(seconds: number, deep = false) {
    if (!this.cfg.mix.ducking) return;
    this.duckUntil = this.c.currentTime + seconds;
    const normal = 0.42 + this.tension * 0.34 + this.cauldron;
    this.duckLevel = normal * (1 - this.cfg.mix.ducking) ** (deep ? 2 : 1.5);
    if (!this.preview) this.updateBed();
  }

  setVolume(v: number) {
    if (this.stopped) return;
    this.volume = v;
    if (v && this.c.state === "suspended") void this.c.resume();
    this.out.gain.setTargetAtTime(v * this.cfg.mix.masterGain * (this.hushed ? 0.3 : 1), this.c.currentTime, v ? 0.15 : 0.02);
  }

  isFast(speed: number) {
    return speed > this.cfg.mix.fastCutoff;
  }

  setMatchContext(minute: number, scoreDiff: number) {
    this.cauldron = Math.abs(scoreDiff) > 1 ? 0 : minute >= 75 ? 0.14 : minute >= 60 ? 0.06 : 0;
  }

  hush(on: boolean) {
    this.hushed = on;
    this.setVolume(this.volume);
  }

  private source(buf: AudioBuffer, rate: number) {
    const src = this.c.createBufferSource();
    src.buffer = buf;
    src.playbackRate.value = rate;
    this.sources.add(src);
    src.onended = () => this.sources.delete(src);
    return src;
  }

  private cut(
    buf: AudioBuffer,
    dest: AudioNode,
    t: number,
    off: number,
    length: number,
    rate: number,
    level: number,
    pan: number,
    attack: number,
    release = 0.35,
  ) {
    const raw = Math.min(length, buf.duration - off);
    if (raw <= 0 || !level) return;
    const duration = raw / rate;
    const src = this.source(buf, rate);
    const env = this.c.createGain();
    env.gain.setValueAtTime(0, t);
    env.gain.linearRampToValueAtTime(level, t + Math.min(attack, duration * 0.33));
    env.gain.setValueAtTime(level, t + duration - Math.min(release, duration * 0.33));
    env.gain.linearRampToValueAtTime(0, t + duration);
    const panner = this.c.createStereoPanner();
    panner.pan.value = pan;
    src.connect(env).connect(panner).connect(dest);
    src.start(t, off, raw);
  }

  private pick(id: SoundOccasion) {
    if (this.preview?.id === id) return this.preview.index;
    return (this.preview ? previewRotation : matchRotation).next(id, matchSoundTakes[id].length);
  }

  private arrange(id: CrowdMoment | "ambient", index: number, gain: number, pitch: number, dest: AudioNode = this.out) {
    const layers = reactions[id][index].layers;
    const play = () => {
      if (this.stopped) return;
      const now = this.c.currentTime;
      for (const l of layers) {
        const buf = decodedCache.get(l.stem);
        if (!buf) continue;
        const rate = pitch * l.rate * (this.preview ? 1 : 0.98 + Math.random() * 0.04);
        const off = l.offset + (this.preview ? 0 : Math.random() * 0.045);
        this.cut(buf, dest, now + l.delay, off, l.length, rate, gain * l.gain, l.pan, l.attack);
      }
    };
    if (layers.every((l) => decodedCache.has(l.stem))) play();
    else void Promise.all(layers.map((l) => loadStem(this.c, l.stem))).then(play);
  }

  /** Only audible, accepted events advance a shuffle. Uploads replace the whole cue. */
  private cue(id: SoundOccasion, play: (index: number, gain: number, pitch: number) => void, minimum = 0) {
    if (this.stopped || !this.volume || !this.cfg.mix.masterGain) return;
    const slot = getSlotConfig(this.cfg, id);
    const mix = this.cfg.mix;
    const gain = slot.volume * (id === "ambient" ? mix.ambientGain : id.startsWith("sfx_") ? mix.sfxGain : 1);
    if (slot.muted || !gain) return;
    const now = this.c.currentTime;
    const key = id === "chance_away" ? "chance_home" : id;
    const gap = Math.max(slot.cooldownMs / 1000, spacing[id] ?? 0, minimum);
    if (now - (this.last.get(key) ?? -Infinity) < gap) return;
    this.last.set(key, now);
    const builtIn = () => play(this.pick(id), gain, slot.pitch);
    if (!slot.customName) return builtIn();
    void loadCustomBuffer(this.c, id).then((buf) => {
      if (this.stopped) return;
      if (!buf) return builtIn();
      const scale = id in reactions && id !== "ambient" ? mix.reactivity : 1;
      this.cut(buf, this.out, this.c.currentTime, 0, buf.duration, slot.pitch, gain * scale * 0.85, 0, 0.005, 0.05);
    });
  }

  sfx(kind: PitchSfx) {
    this.cue(`sfx_${kind}`, (i, gain, pitch) => this.pitch.impact(kind, i, gain, pitch));
  }

  whistle(call: WhistleCall) {
    // A foul and the resulting card often arrive in the same batch.
    const gap = call === "full_time" || call === "half_time" ? 0 : 0.95;
    this.cue("sfx_whistle", (i, gain, pitch) => this.pitch.whistle(call, i, gain, pitch), gap);
  }

  moment(m: CrowdMoment, fast = false) {
    if (fast && !bigMoments.includes(m)) return;
    this.cue(m, (index, gain, pitch) => {
      switch (m) {
        case "goal_home":
        case "goal_away":
          this.sfx("net");
          this.tension = m === "goal_home" ? 1 : 0.25;
          if (m === "goal_away") this.duck(3, true);
          break;
        case "penalty_home":
        case "penalty_away":
          this.whistle("penalty");
          this.tension = m === "penalty_home" ? 0.92 : 0.88;
          if (m === "penalty_away") this.duck(2.4);
          break;
        case "woodwork":
          this.sfx("post");
          this.tension += 0.65;
          break;
        case "injury":
          this.tension *= 0.45;
          this.duck(2.2);
          break;
        case "var_check":
          this.tension = 0.72;
          this.duck(3.4);
          break;
        case "var_roar":
        case "var_boo":
          this.duckUntil = 0;
          this.tension = m === "var_roar" ? 1 : 0.85;
          break;
        case "half_time":
        case "full_time":
          this.whistle(m);
          break;
        case "red":
          this.whistle("booking");
          this.tension += 0.55;
          break;
        case "card":
          if (this.preview) this.whistle("booking");
          break;
        case "kickoff":
          // In a match the restart note is timed to the ball being played.
          if (this.preview) this.whistle("restart");
          break;
        case "chance_home":
          this.tension += 0.55;
          break;
        case "chance_away":
          this.tension += 0.35;
          break;
        case "set_piece_home":
          this.tension += 0.34;
          break;
        case "steal_home":
          this.tension += 0.25;
          break;
        case "decision_against_home":
          this.tension += 0.38;
          break;
      }
      this.tension = Math.min(1, this.tension);
      const support = m === "goal_away" || m === "chance_away" ? 0.65 + this.awayShare * 1.1 : this.atmosphere;
      // Reducing crowd reactivity should leave the pitch sounds audible.
      if (this.cfg.mix.reactivity) this.arrange(m, index, gain * support * this.cfg.mix.reactivity, pitch);
    });
  }

  audition(id: SoundOccasion, call: WhistleCall) {
    switch (id) {
      case "ambient":
        this.cue(id, (i, gain, pitch) => this.arrange(id, i, gain, pitch));
        break;
      case "sfx_whistle":
        this.whistle(call);
        break;
      case "sfx_kick":
        this.sfx("kick");
        break;
      case "sfx_post":
        this.sfx("post");
        break;
      case "sfx_net":
        this.sfx("net");
        break;
      default:
        this.moment(id);
    }
  }

  stop() {
    if (this.stopped) return;
    this.stopped = true;
    live.delete(this);
    window.clearInterval(this.timer);
    window.removeEventListener("fsw-match-sound-changed", this.sync);
    this.out.gain.setTargetAtTime(0, this.c.currentTime, this.preview ? 0.008 : 0.18);
    window.setTimeout(
      () => {
        for (const src of this.sources) src.stop();
        this.sources.clear();
        this.out.disconnect();
        this.limiter.disconnect();
        if (!live.size && this.c.state === "running") void this.c.suspend();
      },
      this.preview ? 60 : 1000,
    );
  }
}

let audition: Crowd | undefined;
let stopTimer: number | undefined;
export function stopMatchPreview() {
  window.clearTimeout(stopTimer);
  audition?.stop();
  audition = undefined;
}

/** Previews run without the looping stadium and never overlap a previous test. */
export function previewMatchSound(id: SoundOccasion, selected?: number, call: WhistleCall = "foul") {
  stopMatchPreview();
  const takes = matchSoundTakes[id];
  const index = selected !== undefined && takes[selected] ? selected : previewRotation.next(id, takes.length);
  audition = new Crowd(0.7, 0.12, 1, { id, index });
  audition.audition(id, call);
  stopTimer = window.setTimeout(stopMatchPreview, 6200 / getSlotConfig(loadMatchSoundConfig(), id).pitch);
  return takes[index].name;
}
