import { getSlotConfig, loadCustomClip, loadMatchSoundConfig, type SoundOccasion } from "./matchSoundConfig";
import { reactions, TakeRotation, type CrowdMoment, type PitchSfx, type StemKey } from "./matchTakes";
import { sections, styleFor, supportLevels, type End, type Section, type StadiumSound, type SupporterStyle } from "./supporters";
import { bankCut, banks, responses, type Bank, type Population, type Response } from "./crowdBanks";
import { contactTake, effects, PitchSounds, type Impact, type WhistleCall } from "./pitchSounds";
export type { CrowdMoment, PitchSfx } from "./matchTakes";

export const matchSoundTakes = { ...reactions, ...effects };

type Clip = Exclude<Bank, "stadium"> | StemKey | Section | "boots" | "murmur";
const STEM_BASE: Record<Clip, string> = {
  sideline: "/audio/match/sideline",
  local: "/audio/match/local",
  stand: "/audio/match/stand",
  ambient: "/audio/crowd/ambient",
  applause: "/audio/crowd/applause",
  terrace: "/audio/match/terrace",
  ovation: "/audio/match/ovation",
  curva: "/audio/match/curva",
  bateria: "/audio/match/bateria",
  protest: "/audio/match/protest",
  groan: "/audio/match/groan",
  boots: "/audio/match/boots",
  eruption: "/audio/match/eruption",
  murmur: "/audio/match/murmur",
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
const decodedCache = new Map<Clip, AudioBuffer>();
const loadingCache = new Map<Clip, Promise<AudioBuffer | null>>();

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

function loadStem(c: AudioContext, key: Clip): Promise<AudioBuffer | null> {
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
  steal_away: 3.5,
  decision_against_away: 2.2,
  set_piece_away: 3,
  miss: 1.5,
  rescue: 1.4,
  sfx_kick: 0.1,
  sfx_post: 0.12,
  sfx_net: 0.9,
  sfx_bounce: 0.31,
  sfx_tackle: 0.38,
  sfx_glove: 0.15,
  sfx_header: 0.14,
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
  private cheers = this.c.createGain();
  private limiter = this.c.createDynamicsCompressor();
  private pitch = new PitchSounds(this.c, this.out);
  private cfg = loadMatchSoundConfig();
  private sources = new Set<AudioBufferSourceNode>();
  private last = new Map<string, number>();
  private loop?: AudioBufferSourceNode;
  private beds: { bank: Bank; buffer: AudioBuffer; next: number; extra?: boolean }[] = [];
  private nextSwell = this.c.currentTime + 1.2;
  private waves = 0;
  private pressure = 0;
  private scoreDiff = 0;
  private ends: [SupporterStyle, SupporterStyle];
  private support: ReturnType<typeof supportLevels>;
  private tension = 0;
  private cauldron = 0;
  private duckUntil = 0;
  private duckLevel = 0;
  private hushed = false;
  private stopped = false;
  private timer?: number;

  constructor(
    private volume: number,
    stadium: StadiumSound = {},
    private atmosphere = 1,
    private preview?: { id: SoundOccasion; index: number },
    private rotation = preview ? previewRotation : matchRotation,
  ) {
    live.add(this);
    this.ends = [styleFor(stadium.nations?.[0]), styleFor(stadium.nations?.[1])];
    this.support = supportLevels(stadium);
    this.atmosphere = Math.min(1.4, Math.max(0.85, atmosphere));
    // Keep headroom for a shot, net ripple and two stands cheering together.
    this.limiter.threshold.value = -11;
    this.limiter.knee.value = 6;
    this.limiter.ratio.value = 8;
    this.limiter.attack.value = 0.001;
    this.limiter.release.value = 0.19;
    this.cheers.connect(this.out);
    this.bed.connect(this.out).connect(this.limiter).connect(this.c.destination);
    this.out.gain.value = volume * this.cfg.mix.masterGain;
    if (preview) return;

    this.bed.gain.value = 0;
    window.addEventListener("fsw-match-sound-changed", this.sync);
    void loadStem(this.c, "boots");
    // Include the visiting block even if it belongs to a different library.
    const groups = [this.support.ground, ...this.support.ends];
    for (const key of Object.keys(STEM_BASE) as Clip[]) {
      if (key === "boots") continue;
      const bank = key === "local" || key === "stand" || key === "sideline" ? key : "stadium";
      if (!groups.some((g) => g.banks[bank])) continue;
      if ((key === "bateria" || key === "curva") && !this.ends.some((end) => end.lead === key || end.answer === key)) continue;
      void loadStem(this.c, key);
    }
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
      this.beds = [];
      this.bed.disconnect();
      this.bed = this.c.createGain();
      this.bed.gain.value = 0;
      this.bed.connect(this.out);
      if (this.loop) this.loop.stop();
      this.loop = undefined;
      void this.startBed();
    }
    this.updateBed();
  };

  private async startBed() {
    if (!this.support.crowd) return;
    const dest = this.bed;
    const slot = getSlotConfig(this.cfg, "ambient");
    const clip = slot.customName && (await loadCustomBuffer(this.c, "ambient"));
    if (this.stopped || dest !== this.bed) return;
    if (clip) {
      this.loop = this.source(clip, slot.pitch);
      this.loop.loop = true;
      this.loop.connect(dest);
      this.loop.start();
    } else {
      const { banks: weights, density } = this.support.ground;
      for (const bank of banks) {
        if (!weights[bank] || bank === "sideline") continue;
        const buffer = bank === "stadium"
          ? (await loadStem(this.c, "murmur")) ?? (await loadStem(this.c, "ambient"))
          : await loadStem(this.c, bank);
        if (this.stopped || dest !== this.bed) return;
        if (buffer) this.beds.push({ bank, buffer, next: 0 });
        if (buffer && (density || (bank === "local" && this.support.ground.gap > 0))) {
          this.beds.push({ bank, buffer, next: this.c.currentTime + 0.85, extra: true });
        }
      }
    }
    this.updateBed();
  }

  private updateBed() {
    const now = this.c.currentTime;
    const slot = getSlotConfig(this.cfg, "ambient");
    const level = now < this.duckUntil ? this.duckLevel
      : 0.36 + this.tension * 0.28 + this.cauldron + Math.abs(this.pressure) * 0.21;
    const gain = slot.muted ? 0 : this.cfg.mix.ambientGain * slot.volume * this.atmosphere * this.support.crowd;
    this.bed.gain.setTargetAtTime(gain * level, now, now < this.duckUntil || !gain ? 0.11 : 0.43);
    if (!gain || !this.volume || this.loop) return;
    const { ground, away, levels, ends } = this.support;
    for (const bed of this.beds) {
      if (now + 1 < bed.next) continue;
      // Short, separated conversations at local games. Continuous crossfades
      // in bigger stands, with a second offset set of voices at large gates.
      const gap = bed.extra ? 0 : ground.gap;
      const length = 5.8 - gap * 0.8 + Math.random() * 2;
      const end = bed.bank === "stadium" ? 15.3 : 18;
      const offsets = 5;
      const slice = this.rotation.next("bed-" + bed.bank, offsets);
      const offset = ((slice + Math.random() * 0.85) / offsets) * (end - length);
      const rate = (0.96 + Math.random() * 0.08) * slot.pitch;
      const start = Math.max(now, bed.next);
      // Keep a quiet floor under the groups of voices at a local game.
      const extraLevel = bed.bank === "local" ? ground.gap * 0.095 : ground.density * 0.58;
      const volume = ground.banks[bed.bank] * (bed.extra ? extraLevel : 1);
      const pan = bed.extra ? 0.38 : (Math.random() - 0.5) * (0.36 + gap * 0.18);
      const buffer = bed.bank === "stadium" && (bed.extra || Math.random() < 0.21)
        ? decodedCache.get("ambient") ?? bed.buffer : bed.buffer;
      this.cut(buffer, this.bed, start, offset, length, rate, volume, pan, 0.65, 0.97);
      bed.next = start + length / rate + gap * (0.45 + Math.random()) - 0.85;
    }
    if (this.hushed || now < this.duckUntil || now < this.nextSwell) return;
    const visiting = this.waves === 1 || (this.waves > 1 && Math.random() < 0.16 + away * 0.68 - this.pressure * 0.13);
    const side: End = away === 1 || (away > 0 && visiting) ? 1 : 0;
    const style = this.ends[side];
    const first = this.waves++ < 2;
    this.nextSwell = now + (first ? 8 : style.interval * (0.8 + Math.random() * 0.55) / this.atmosphere) * ground.interval;
    const reply = this.waves === 2 && this.ends[0].lead === style.lead;
    const wave = reply || (!first && Math.random() < 0.45) ? style.answer : style.lead;
    const block = ends[side];
    const blockGain = levels[side] * this.cfg.mix.supporterGain;
    this.smallResponse(block, wave === "ovation" ? "clap" : "appeal", blockGain * 0.75, slot.pitch, this.bed, side);
    if (!block.banks.stadium) return;
    if (!first && Math.random() < 0.24) {
      this.arrange("ambient", this.pick("ambient"), levels[side] * block.banks.stadium, slot.pitch, this.bed);
    } else {
      this.section(wave, side, levels[side] * 0.94, slot.pitch, this.bed, first ? 7.5 : 5 + Math.random() * 4);
      if (first && !reply && style.answer !== "protest") {
        this.section(style.answer, side, levels[side] * 0.44, slot.pitch, this.bed, 3.4, 3.85 / slot.pitch);
      }
    }
  }

  private smallResponse(group: Population, response: Response, gain: number, pitch: number, dest: AudioNode, side?: End, delay = 0) {
    for (const bank of banks) {
      if (bank === "stadium" || !group.banks[bank] || !gain) continue;
      const { offset, length } = bankCut(bank, response, this.rotation.next(bank + response, 2));
      const play = (buf: AudioBuffer | null) => {
        if (!buf || this.stopped) return;
        const pan = (side == null ? 0 : side ? 0.48 : -0.34) + (Math.random() - 0.5) * 0.46;
        const rate = pitch * (0.96 + Math.random() * 0.08);
        this.cut(buf, dest, this.c.currentTime + delay, offset, length, rate, gain * group.banks[bank], pan, 0.04);
      };
      const buffer = decodedCache.get(bank);
      if (buffer) play(buffer);
      else void loadStem(this.c, bank).then(play);
    }
  }

  private section(key: Section, side: End, gain: number, pitch: number, dest: AudioNode, length: number, delay = 0) {
    const weight = this.preview ? 1 : this.support.ends[side].banks.stadium;
    const level = weight * gain * this.cfg.mix.supporterGain * sections[key].level;
    if (!level || this.stopped) return;
    const play = (buf: AudioBuffer | null) => {
      if (!buf || this.stopped) return;
      const source = sections[key];
      const rate = pitch * (this.preview ? 1 : 0.965 + Math.random() * 0.07);
      const offset = source.offset + (this.preview ? 0 : Math.random() * Math.max(0, source.length - length));
      this.cut(buf, dest, this.c.currentTime + delay, offset, length, rate, level, side ? 0.55 : -0.37,
        length > 4 ? 0.68 : 0.16, length > 4 ? 1.2 : 0.52);
    };
    const buf = decodedCache.get(key);
    if (buf) play(buf);
    else void loadStem(this.c, key).then(play);
  }

  auditionSection(style: SupporterStyle) {
    const slot = getSlotConfig(this.cfg, "ambient");
    if (slot.muted) return;
    const gain = slot.volume * this.cfg.mix.ambientGain;
    this.section(style.lead, 0, gain, slot.pitch, this.out, 5.6);
    this.section(style.answer, 1, gain * 0.78, slot.pitch, this.out, 4.1, 4.45 / slot.pitch);
  }

  private duck(seconds: number, deep = false) {
    if (!this.cfg.mix.ducking) return;
    this.duckUntil = this.c.currentTime + seconds;
    const normal = 0.36 + this.tension * 0.28 + this.cauldron;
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
    this.scoreDiff = scoreDiff;
    this.cauldron = Math.abs(scoreDiff) > 1 ? 0 : minute >= 75 ? 0.14 : minute >= 60 ? 0.06 : 0;
  }

  setPressure(pressure: number) {
    this.pressure = pressure;
  }

  hush(on: boolean) {
    this.hushed = on;
    if (on) this.pressure = 0;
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
    return this.rotation.next(id, matchSoundTakes[id].length);
  }

  private arrange(id: CrowdMoment | "ambient", index: number, gain: number, pitch: number, dest: AudioNode = this.out, side?: End) {
    const layers = reactions[id][index].layers;
    const play = () => {
      if (this.stopped) return;
      const now = this.c.currentTime;
      for (const l of layers) {
        const buf = decodedCache.get(l.stem);
        if (!buf) continue;
        const rate = pitch * l.rate * (this.preview ? 1 : 0.98 + Math.random() * 0.04);
        const off = l.offset + (this.preview ? 0 : Math.random() * 0.045);
        const pan = side === undefined ? l.pan : (side ? 0.47 : -0.29) + l.pan * 0.48;
        this.cut(buf, dest, now + l.delay, off, l.length, rate, gain * l.gain, pan, l.attack);
      }
    };
    if (layers.every((l) => decodedCache.has(l.stem))) play();
    else void Promise.all(layers.map((l) => loadStem(this.c, l.stem))).then(play);
  }

  /** Only audible, accepted events advance a shuffle. Uploads replace the whole cue. */
  private cue(id: SoundOccasion, play: (gain: number, pitch: number) => void, minimum = 0, impact?: Impact, customWeight = 1) {
    if (this.stopped || !this.volume || !this.cfg.mix.masterGain) return;
    const slot = getSlotConfig(this.cfg, id);
    const mix = this.cfg.mix;
    const gain = slot.volume * (id === "ambient" ? mix.ambientGain : id.startsWith("sfx_") ? mix.sfxGain : 1);
    if (slot.muted || !gain) return;
    const now = this.c.currentTime;
    const key = impact?.strike === "touch" && !slot.cooldownMs ? "touch" : id === "chance_away" ? "chance_home" : id;
    const gap = Math.max(slot.cooldownMs / 1000, spacing[id] ?? 0, minimum);
    if (now - (this.last.get(key) ?? -Infinity) < gap) return;
    this.last.set(key, now);
    const builtIn = () => play(gain, slot.pitch);
    if (!slot.customName) return builtIn();
    void loadCustomBuffer(this.c, id).then((buf) => {
      if (this.stopped) return;
      if (!buf) return builtIn();
      const scale = id in reactions && id !== "ambient" ? mix.reactivity * this.support.crowd * customWeight : 1;
      const dest = impact ? this.pitch.at(impact) : this.out;
      this.cut(buf, dest, this.c.currentTime, 0, buf.duration, slot.pitch * (impact?.pitch ?? 1),
        gain * (impact?.gain ?? 1) * scale * 0.85, 0, 0.003, 0.05);
    });
  }

  sfx(kind: PitchSfx, impact: Impact = {}) {
    const id = `sfx_${kind}` as const;
    this.cue(id, (gain, pitch) => {
      gain *= impact.gain ?? 1;
      pitch *= impact.pitch ?? 1;
      const take = contactTake(kind, impact, this.rotation, this.preview?.id === id ? this.preview.index : undefined);
      const play = (buffer: AudioBuffer | null) => {
        if (!buffer || this.stopped) return;
        const rate = pitch * (this.preview ? 1 : 0.982 + Math.random() * 0.036);
        this.cut(buffer, this.pitch.at(impact), this.c.currentTime, take.offset, take.length, rate, gain * 0.86, 0, 0.001, 0.04);
      };
      const buffer = decodedCache.get("boots");
      if (buffer) play(buffer);
      else void loadStem(this.c, "boots").then(play);
    }, impact.strike === "touch" ? 0.23 : 0, impact);
  }

  whistle(call: WhistleCall, impact: Impact = {}) {
    // A foul and the resulting card often arrive in the same batch.
    const gap = call === "full_time" || call === "half_time" ? 0 : 0.95;
    this.cue("sfx_whistle", (gain, pitch) => this.pitch.whistle(call, this.pick("sfx_whistle"), gain, pitch, this.pitch.at(impact)), gap, impact);
  }

  moment(m: CrowdMoment, fast = false, team?: End, strength = 1) {
    if (fast && !bigMoments.includes(m)) return;
    const specific = m.endsWith("_home") || m.endsWith("_away");
    const side = team ?? (specific ? (m.endsWith("_away") ? 1 : 0) : undefined);
    // The away penalty cue is the home crowd's protest.
    const reacting = m === "penalty_away" ? 0 : side;
    const weight = this.preview || reacting === undefined ? 1 : this.support.levels[reacting];
    this.cue(m, (gain, pitch) => {
      switch (m) {
        case "goal_home":
        case "goal_away":
          if (this.preview) this.sfx("net");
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
          if (this.preview) this.sfx("post");
          this.tension += 0.65;
          break;
        case "injury":
          this.tension *= 0.45;
          this.duck(2.2);
          break;
        case "var_check": {
          this.tension = 0.72;
          this.duck(3.4);
          // Let the initial goal reaction through, then quiet it during the
          // review. The on-field whistle and the review cue stay audible.
          const now = this.c.currentTime;
          this.cheers.gain.cancelScheduledValues(now);
          this.cheers.gain.setTargetAtTime(1 - this.cfg.mix.ducking, now + 0.28, 0.16);
          this.cheers.gain.setTargetAtTime(1, now + 3.4, 0.18);
          break;
        }
        case "var_roar":
        case "var_boo":
          this.duckUntil = 0;
          this.cheers.gain.cancelScheduledValues(this.c.currentTime);
          this.cheers.gain.setTargetAtTime(1, this.c.currentTime, 0.12);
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
        case "miss":
        case "rescue":
        case "chance_home":
          this.tension += 0.55;
          break;
        case "chance_away":
          this.tension += 0.35;
          break;
        case "set_piece_away":
        case "set_piece_home":
          this.tension += 0.34;
          break;
        case "steal_away":
        case "steal_home":
          this.tension += 0.25;
          break;
        case "decision_against_away":
        case "decision_against_home":
          this.tension += 0.38;
          break;
      }
      this.tension = Math.min(1, this.tension);
      const level = gain * this.atmosphere * this.support.crowd * this.cfg.mix.reactivity * strength;
      if (!level) return;
      const group = this.preview || reacting === undefined ? this.support.ground : this.support.ends[reacting];
      const goal = m === "goal_home" || m === "goal_away";
      // Score is the displayed score after this event. A late equaliser or
      // go-ahead goal gets a bigger release than another goal in a rout.
      const decisive = goal && (this.scoreDiff === 0 || this.scoreDiff === (side === 1 ? -1 : 1));
      const intensity = decisive ? 1 + this.cauldron : goal && Math.abs(this.scoreDiff) >= 3 ? 0.84 : 1;
      const dest = m === "var_check" ? this.out : this.cheers;
      const volume = level * weight * intensity;
      const stadium = this.preview ? 1 : group.banks.stadium;
      if (volume && stadium) this.arrange(m, this.pick(m), volume * stadium, pitch, dest, specific ? undefined : side);
      if (!this.preview) {
        const [main, scale, tail] = responses[m];
        this.smallResponse(group, main, volume * scale, pitch, dest, reacting);
        if (tail && !fast) this.smallResponse(group, tail, volume * 0.46, pitch, dest, reacting, goal ? 1.1 : 0.45);
        if (!fast) this.respond(m, side, level, pitch);
      }
    }, 0, undefined, weight);
  }

  private respond(m: CrowdMoment, side: End | undefined, level: number, pitch: number) {
    const end = (team: End, key: Section, gain: number, length: number, delay: number) =>
      this.section(key, team, level * this.support.levels[team] * gain, pitch, this.cheers, length, delay);
    if (m === "full_time" && this.scoreDiff !== 0) {
      const winner = this.scoreDiff > 0 ? 0 : 1;
      end(winner, this.ends[winner].lead, 0.65, 4.5, 0.32);
    } else if (m === "var_boo" || m === "var_roar") {
      const winner = m === "var_roar" ? 0 : 1;
      end(winner, this.ends[winner].lead, 0.52, 3.1, 0.32);
    } else if (side !== undefined) {
      const style = this.ends[side];
      const opposite = side ? 0 : 1;
      if (m === "goal_home" || m === "goal_away") {
        this.nextSwell = this.c.currentTime + 7;
        end(side, style.lead, 0.75 + this.cauldron, 5.9, 0.64);
        if (side) end(0, "protest", 0.22, 1.9, 0.12);
      } else if (m === "card" || m === "red" || m.startsWith("decision_")) {
        end(side, "protest", m === "red" ? 0.64 : 0.34, 2.25, 0.18);
        if (m === "red") end(opposite, "ovation", 0.58, 3.3, 0.36);
      } else if (m === "save" || m === "rescue" || m === "woodwork" || m === "miss") {
        const relieved = m === "save" || m === "rescue" ? side : opposite;
        end(relieved, "ovation", m === "rescue" ? 0.55 : 0.36, 2.6, 0.48);
      } else if (m.startsWith("set_piece_") || m.startsWith("penalty_")) {
        end(side, style.lead, 0.49, 3.6, 0.12);
        if (m.startsWith("penalty_") || this.ends[opposite].answer === "protest") {
          end(opposite, "protest", 0.35, 2.7, 0.27);
        }
      }
    }
  }

  audition(id: SoundOccasion, call: WhistleCall) {
    switch (id) {
      case "ambient":
        this.cue(id, (gain, pitch) => this.arrange(id, this.pick(id), gain, pitch));
        break;
      case "sfx_whistle":
        this.whistle(call);
        break;
      case "sfx_kick":
      case "sfx_header":
      case "sfx_tackle":
      case "sfx_bounce":
      case "sfx_glove":
      case "sfx_post":
      case "sfx_net":
        this.sfx(id.slice(4) as PitchSfx);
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
    const quick = this.rotation === previewRotation;
    this.out.gain.setTargetAtTime(0, this.c.currentTime, quick ? 0.008 : 0.18);
    window.setTimeout(
      () => {
        for (const src of this.sources) src.stop();
        this.sources.clear();
        this.out.disconnect();
        this.limiter.disconnect();
        if (!live.size && this.c.state === "running") void this.c.suspend();
      },
      quick ? 60 : 1000,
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
  audition = new Crowd(0.7, { neutral: true }, 1, { id, index });
  audition.audition(id, call);
  stopTimer = window.setTimeout(stopMatchPreview, 8300 / getSlotConfig(loadMatchSoundConfig(), id).pitch);
  return takes[index].name;
}

export function previewSupporters(style: SupporterStyle) {
  stopMatchPreview();
  audition = new Crowd(0.7, {}, 1, { id: "ambient", index: 0 });
  audition.auditionSection(style);
  stopTimer = window.setTimeout(stopMatchPreview, 9000 / getSlotConfig(loadMatchSoundConfig(), "ambient").pitch);
}

/** Compare the same action and seat occupancy with the live mixer. */
export function previewAttendance(attendance: number, style: SupporterStyle) {
  stopMatchPreview();
  const nation = style.countries[0];
  const mix = new Crowd(0.7, { attendance, capacity: attendance * 1.25, nations: [nation, nation] }, 1, undefined, previewRotation);
  audition = mix;
  const sequence: [number, () => void][] = [
    [900, () => mix.sfx("kick", { distance: 10, pan: -0.45, strike: "pass", gain: 0.84 })],
    [1300, () => mix.sfx("kick", { distance: 75, pan: 0.45, strike: "pass", gain: 0.84 })],
    [1400, () => mix.sfx("kick", { distance: 42, pan: 0.5, strike: "drive", gain: 1.16 })],
    [450, () => {
      mix.sfx("net", { distance: 60, pan: 0.64 });
      mix.moment("goal_home", false, 0);
    }],
    [6800, stopMatchPreview],
  ];
  const next = () => {
    const step = sequence.shift();
    if (step && audition === mix) stopTimer = window.setTimeout(() => {
      step[1]();
      next();
    }, step[0]);
  };
  next();
}
