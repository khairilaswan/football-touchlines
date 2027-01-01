import { getSlotConfig, loadCustomClip, loadMatchSoundConfig, type SoundOccasion, type CustomOccasion } from "./matchSoundConfig";
import type { Matchday } from "../matchday";
import type { GoalReaction } from "../goalReaction";
import { goalAudio, GoalReview, goalTakeCount } from "./goalAudio";
import { reactions, TakeRotation, type CrowdMoment, type PitchSfx, type StemKey } from "./matchTakes";
import { endEnergy, eventEnd, evolve, freshMood, react, sides, type Reply, type Mood } from "./supporterMood";
import { locate, StadiumAcoustics, touchline, type Listener } from "./stadiumAcoustics";
import { clubStyle, sections, styleFor, supportLevels, type End, type Section, type StadiumSound, type SupporterStyle } from "./supporters";
import { bankCut, banks, responses, supporterCuts, type SupporterCut, type Bank, type Population, type Response } from "./crowdBanks";
import { contactTake, effects, PitchSounds, type Impact, type WhistleCall } from "./pitchSounds";
import { MatchMix, SourceBudget, bufferBytes, cacheLimit, type MatchMeter } from "./matchMix";
import {
  calls,
  callLevel,
  CallSpacing,
  groundConditions,
  groundCuts,
  groundLoops,
  weatherAt,
  type FieldCue,
  type Loop,
  type GroundCue,
} from "./fieldAudio";
export type { CrowdMoment, PitchSfx } from "./matchTakes";

export const matchSoundTakes = { ...reactions, ...effects };

type Clip = Exclude<Bank, "stadium"> | StemKey | Section | "support" | "boots" | "murmur" | "grounds" | "touchline";
const STEM_BASE: Record<Clip, string> = {
  grounds: "/audio/match/grounds",
  touchline: "/audio/match/touchline",
  support: "/audio/match/support",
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
  if (hit) {
    decodedCache.delete(key);
    decodedCache.set(key, hit);
    return Promise.resolve(hit);
  }
  const inflight = loadingCache.get(key);
  if (inflight) return inflight;
  const [first, second] = preferredExts();
  const base = STEM_BASE[key];
  const p = fetchDecode(c, base + first)
    .then((decoded) => decoded ?? fetchDecode(c, base + second))
    .then((decoded) => {
      loadingCache.delete(key);
      if (decoded) {
        decodedCache.set(key, decoded);
        trimCache();
      }
      return decoded;
    });
  loadingCache.set(key, p);
  return p;
}

const customDecodedCache = new Map<CustomOccasion, AudioBuffer | null>();

function decodedBytes() {
  let total = 0;
  for (const buf of decodedCache.values()) total += bufferBytes(buf);
  for (const buf of customDecodedCache.values()) if (buf) total += bufferBytes(buf);
  return total;
}

// Prefer keeping the compact shipped banks over large user uploads.
function trimCache() {
  let used = decodedBytes();
  for (const [key, buf] of customDecodedCache) {
    if (used <= cacheLimit) return;
    if (buf) used -= bufferBytes(buf);
    customDecodedCache.delete(key);
  }
  for (const [key, buf] of decodedCache) {
    if (used <= cacheLimit) return;
    used -= bufferBytes(buf);
    decodedCache.delete(key);
  }
}

export function clearCustomAudioCache(id?: CustomOccasion) {
  if (id) customDecodedCache.delete(id);
  else customDecodedCache.clear();
}

if (typeof window !== "undefined") {
  window.addEventListener("fsw-match-sound-changed", () => customDecodedCache.clear());
}

async function loadCustomBuffer(c: AudioContext, id: CustomOccasion): Promise<AudioBuffer | null> {
  if (customDecodedCache.has(id)) return customDecodedCache.get(id) ?? null;
  const clip = await loadCustomClip(id);
  if (!clip) {
    customDecodedCache.set(id, null);
    return null;
  }
  try {
    const buf = await c.decodeAudioData(clip.data.slice(0));
    customDecodedCache.set(id, buf);
    trimCache();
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

interface Block {
  style: SupporterStyle;
  bed: GainNode;
  cheers: GainNode;
  nextWave: number;
  waves: number;
}
export class Crowd {
  private c = audio();
  private cfg = loadMatchSoundConfig();
  private mix = new MatchMix(this.c, this.cfg.mix);
  private out = this.mix.output;
  private budget = new SourceBudget();
  private voices = new PitchSounds(this.c, this.mix.voices);
  private groundFx = new PitchSounds(this.c, this.mix.weather);
  private spacing = new CallSpacing();
  private speaking = false;
  private conditions: ReturnType<typeof groundConditions>;
  private weather = new Map<Loop, GainNode>();
  private customBed = this.c.createGain();
  private room: StadiumAcoustics;
  private pitch: PitchSounds;
  private ear: Listener;
  private length: number;
  private width: number;

  private last = new Map<string, number>();
  private loop?: AudioBufferSourceNode;
  private beds: { side: End; bank: Bank; buffer: AudioBuffer; next: number; extra?: boolean }[] = [];
  private blocks: Block[];
  private support: ReturnType<typeof supportLevels>;
  private moods: [Mood, Mood] = [freshMood(), freshMood()];
  private pressure = 0;
  private scoreDiff = 0;
  private matchday?: Matchday;
  private celebration?: { bus: GainNode; sources: Set<AudioBufferSourceNode> };
  private goalReview = new GoalReview();
  private minute = 0;
  private duckUntil = 0;
  private generation = 0;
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
    this.length = stadium.pitchLength ?? 105;
    this.width = stadium.pitchWidth ?? 68;
    this.ear = touchline(this.length, this.width);
    this.conditions = groundConditions(stadium);
    this.room = new StadiumAcoustics(this.c, this.mix.input, stadium, this.mix.background);
    this.mix.voices.connect(this.room.pitch);
    this.pitch = new PitchSounds(this.c, this.room.pitch, this.budget.track);
    this.room.listen(this.ear, this.length, this.width);
    this.support = supportLevels(stadium);
    this.blocks = sides.map((side) => {
      const style = clubStyle(styleFor(stadium.nations?.[side]), stadium.clubs?.[side]);
      const bed = this.c.createGain(),
        cheers = this.c.createGain();
      bed.gain.value = 0;
      bed.connect(this.room.ends[side].input);
      cheers.connect(this.room.ends[side].input);
      return { style, bed, cheers, nextWave: this.c.currentTime + (side && this.support.levels[0] ? 6.4 : 1.2), waves: 0 };
    });
    live.add(this);
    this.atmosphere = Math.min(1.4, Math.max(0.85, atmosphere));
    this.customBed.connect(this.room.crowd);
    this.out.gain.value = volume * this.cfg.mix.masterGain;
    if (preview) return;
    this.customBed.gain.value = 0;
    window.addEventListener("fsw-match-sound-changed", this.sync);
    void loadStem(this.c, "boots");
    if (this.cfg.mix.voiceGain) void loadStem(this.c, "touchline");
    if (this.cfg.mix.environmentGain) void this.startWeather();
    // Include the visiting block even if it belongs to a different library.
    if (this.support.crowd) void loadStem(this.c, "support");
    for (const key of Object.keys(STEM_BASE) as Clip[]) {
      if (key === "boots" || key === "support" || key === "grounds" || key === "touchline") continue;
      const bank = key === "local" || key === "stand" || key === "sideline" ? key : "stadium";
      if (!this.support.ends.some((g) => g.banks[bank])) continue;
      if ((key === "bateria" || key === "curva") && !this.blocks.some(({ style }) => style.lead === key || style.answer === key)) continue;
      void loadStem(this.c, key);
    }
    void this.startBed();
    let lastBed = this.c.currentTime;
    this.timer = window.setInterval(() => {
      if (this.ear.angle !== "flat") {
        this.room.listen(this.ear, this.length, this.width);
        this.updateWeather();
      }
      const now = this.c.currentTime;
      if (now - lastBed < 0.25) return;
      for (const side of sides) evolve(this.moods[side], now - lastBed, side ? -this.pressure : this.pressure);
      lastBed = now;
      this.updateBed();
    }, 100);
  }

  setListener(ear?: Listener) {
    this.ear = ear ?? touchline(this.length, this.width);
    this.updateWeather();
    this.room.listen(this.ear, this.length, this.width);
  }

  seek() {
    this.generation++;
    this.pitch.reset();
    this.last.clear();
    this.pressure = this.duckUntil = 0;
    this.moods = [freshMood(), freshMood()];
    this.budget.stop(true);
    this.celebration = undefined;
    this.goalReview = new GoalReview();
    this.voices.reset();
    this.groundFx.reset();
    this.spacing.reset();
    this.mix.reset();
    for (const bed of this.beds) bed.next = 0;
    for (const side of sides) {
      const block = this.blocks[side];
      block.nextWave = this.c.currentTime + 1.2 + side * 5;
      block.cheers.gain.cancelScheduledValues(this.c.currentTime);
      block.cheers.gain.setValueAtTime(1, this.c.currentTime);
    }
  }

  private sync = () => {
    const prev = getSlotConfig(this.cfg, "ambient");
    this.cfg = loadMatchSoundConfig();
    this.mix.configure(this.cfg.mix);
    this.mix.dialogue(this.speaking, this.cfg.mix.voiceGain);
    if (this.cfg.mix.environmentGain && !this.weather.size) void this.startWeather();
    this.setVolume(this.volume);
    const slot = getSlotConfig(this.cfg, "ambient");
    if (slot.customName !== prev.customName || slot.pitch !== prev.pitch) {
      this.beds = [];
      for (const side of sides) {
        const block = this.blocks[side];
        block.bed.disconnect();
        block.bed = this.c.createGain();
        block.bed.gain.value = 0;
        block.bed.connect(this.room.ends[side].input);
      }
      if (this.loop) this.loop.stop();
      this.loop = undefined;
      void this.startBed();
    }
    this.updateBed();
  };

  private async startBed() {
    if (!this.support.crowd) return;
    const version = this.blocks[0].bed;
    const slot = getSlotConfig(this.cfg, "ambient");
    const clip = slot.customName && (await loadCustomBuffer(this.c, "ambient"));
    if (this.stopped || version !== this.blocks[0].bed) return;
    if (clip) {
      if (!this.budget.admit("texture")) return;
      this.loop = this.source(clip, slot.pitch);
      this.loop.loop = true;
      this.loop.connect(this.customBed);
      this.loop.start();
    } else {
      for (const side of sides) {
        const group = this.support.ends[side];
        for (const bank of banks) {
          if (!group.banks[bank] || bank === "sideline") continue;
          const buffer =
            bank === "stadium" ? ((await loadStem(this.c, "murmur")) ?? (await loadStem(this.c, "ambient"))) : await loadStem(this.c, bank);
          if (this.stopped || version !== this.blocks[0].bed) return;
          if (!buffer) continue;
          this.beds.push({ side, bank, buffer, next: 0 });
          if (group.density || (bank === "local" && group.gap > 0))
            this.beds.push({ side, bank, buffer, next: this.c.currentTime + 0.85, extra: true });
        }
      }
    }
    this.updateBed();
  }

  private updateBed() {
    const now = this.c.currentTime;
    const slot = getSlotConfig(this.cfg, "ambient");
    const duck = now < this.duckUntil;
    const gain = slot.muted
      ? 0
      : this.cfg.mix.ambientGain * slot.volume * this.atmosphere * this.support.crowd * (duck ? (1 - this.cfg.mix.ducking) ** 1.5 : 1);
    const { away, levels, ends } = this.support;
    let customGain = 0;
    for (const side of sides) {
      if (!levels[side]) continue;
      const block = this.blocks[side],
        group = ends[side],
        mood = this.moods[side];
      const energy = endEnergy(mood, this.minute, side ? -this.scoreDiff : this.scoreDiff, this.matchday?.teams[side]);
      const protest = this.matchday?.teams[side].campaign;
      const hush = protest?.kind === "silence" || protest?.kind === "backs";
      const bedLevel = energy.bed * this.remainingSupport(side) * (hush ? 0.09 : 1);
      customGain += bedLevel * (side ? away : 1 - away);
      block.bed.gain.setTargetAtTime(gain * bedLevel * levels[side], now, duck || !gain || mood.shock > 0.7 ? 0.1 : 0.42);
      const feeling = this.matchday?.teams[side];
      if (!gain || !this.volume || this.loop || this.hushed || duck || protest || feeling?.response || now < block.nextWave || mood.shock > 0.3 ||
          (feeling && Math.max(feeling.anticipation, feeling.dread) > 0.52)) continue;
      const { style, bed } = block;
      const first = block.waves++ === 0;
      block.nextWave =
        now + Math.max(7, (style.interval * energy.interval * group.interval * (0.82 + Math.random() * 0.42)) / this.atmosphere);
      const level = this.cfg.mix.supporterGain;
      if (!level) continue;
      if (!first && Math.random() < energy.dissent * style.dissent * 0.55) {
        this.reply(side, "boo", 0.62, slot.pitch, bed, 0);
        continue;
      }
      const wave = !first && style.answer !== "protest" && Math.random() < 0.42 ? style.answer : style.lead;
      this.smallResponse(group, wave === "ovation" ? "clap" : "appeal", level * 0.72, slot.pitch, bed);
      this.section(wave, side, 0.94, slot.pitch, bed, first ? 6.8 : 4.2 + Math.random() * 3.5);
      if (first || Math.random() < 0.46) this.claps(style, group, level * 0.66, slot.pitch, bed, 0.4);
      if (first && style.answer !== "protest") this.section(style.answer, side, 0.54, slot.pitch, bed, 3.4, style.replyDelay / slot.pitch);
    }
    this.customBed.gain.setTargetAtTime(gain * customGain, now, duck || !gain ? 0.11 : 0.43);
    if (!gain || !this.volume || this.loop) return;
    for (const bed of this.beds) {
      if (now + 1 < bed.next) continue;
      const ground = ends[bed.side];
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
      const pan = (Math.random() - 0.5) * 0.6;
      const buffer =
        bed.bank === "stadium" && (bed.extra || Math.random() < 0.21) ? (decodedCache.get("ambient") ?? bed.buffer) : bed.buffer;
      this.cut(buffer, this.blocks[bed.side].bed, start, offset, length, rate, volume, pan, 0.65, 0.97);
      bed.next = start + length / rate + gap * (0.45 + Math.random()) - 0.85;
    }
  }

  private whenLoaded(key: Clip, play: (buffer: AudioBuffer) => void) {
    const buffer = decodedCache.get(key);
    if (buffer) return play(buffer);
    const version = this.generation;
    void loadStem(this.c, key).then((buf) => {
      if (buf && !this.stopped && version === this.generation) play(buf);
    });
  }

  private remainingSupport(side: End) {
    // Independent voices add in power. A recovery can lift the remaining
    // supporters' mood, but cannot fill seats that have already emptied.
    return Math.sqrt(1 - (this.matchday?.departures[side] ?? 0));
  }

  /** Only the playback cursor crossing an onset can start a new sound.
   * A camera change, pause or seek must not retrigger a chant. */
  supporters(from: number, to: number) {
    if (!this.matchday || this.stopped || !this.volume || !this.cfg.mix.masterGain || this.hushed) return;
    for (const side of sides) {
      const { response, campaign } = this.matchday.teams[side];
      const cue = response ?? campaign;
      if (!cue || cue.start <= from || cue.start > to) continue;
      const slot = getSlotConfig(this.cfg, response?.source ?? "ambient");
      if (slot.muted || (slot.customName && response && response.source !== "ambient")) continue;
      const mix = this.cfg.mix;
      const gain = slot.volume * this.atmosphere * this.support.crowd * this.support.levels[side] *
        this.remainingSupport(side) * mix.reactivity * (response ? 1 : mix.ambientGain);
      if (!gain || !mix.supporterGain) continue;
      const { style, cheers } = this.blocks[side], group = this.support.ends[side];
      const pitch = slot.pitch;
      const kind = cue.kind;
      if (kind === "silence" || kind === "backs") continue;
      if (kind === "sub_boos" || kind === "boo" || kind === "walkout") {
        this.reply(side, "boo", gain * (kind === "sub_boos" ? 0.92 : 0.7), pitch, cheers, 0.1);
      } else if (kind === "groan") {
        this.reply(side, "gasp", gain * 0.79, pitch * 0.91, cheers, 0.06);
      } else if (kind === "chant" || kind === "sarcasm") {
        const board = campaign?.target === "board";
        const beat = response?.rhythm ?? (kind === "sarcasm" ? 0.87 : board ? 0.39 : 0.54);
        if (kind === "chant") {
          this.section(response ? style.lead : "protest", side, gain * 0.84, pitch, cheers, 5.3);
          this.smallResponse(group, response ? "cheer" : "appeal", gain * mix.supporterGain * 0.63, pitch, cheers);
        }
        const clap = group.banks.stadium || group.banks.stand ? "groupClap" : "closeClap";
        const rhythm = kind === "sarcasm" ? [0, 1, 2, 3, 4] : response ? [0, 1, 2, 4, 5, 6] :
          board ? [0, 1, 3, 4, 6, 7] : [0, 0.5, 1, 2, 3, 3.5, 4, 5];
        for (const t of rhythm) this.supporterCut(clap, gain * mix.supporterGain * 0.79, pitch, cheers, 0.12 + t * beat);
      } else {
        const strength = kind === "sympathy" ? 0.43 : kind === "ovation" ? 1 : 0.73;
        this.reply(side, "clap", gain * strength, pitch, cheers, 0.23);
        if (kind !== "sympathy")
          this.claps(style, group, gain * strength * mix.supporterGain * 0.66, pitch, cheers, 0.44);
      }
    }
  }

  private fadeGoal() {
    if (!this.celebration) return;
    const now = this.c.currentTime;
    this.celebration.bus.gain.setTargetAtTime(0, now, 0.025);
    for (const src of this.celebration.sources) src.stop(now + 0.12);
    this.celebration = undefined;
  }

  private playGoal(goal: GoalReaction, side: End, gain: number, pitch: number, fast: boolean) {
    const block = this.blocks[side];
    const take = this.rotation.next("goal-impact-" + side, goalTakeCount);
    const layers = goalAudio(goal, this.support.ends[side], block.style, take, fast);
    const start = this.c.currentTime;
    const bus = this.c.createGain();
    bus.connect(block.cheers);
    const sources = new Set<AudioBufferSourceNode>();
    this.celebration = { bus, sources };
    for (const layer of layers) {
      const level = gain * layer.gain * (layer.supporter ? this.cfg.mix.supporterGain : 1);
      if (!level) continue;
      const at = start + layer.delay;
      const rate = pitch * layer.rate;
      block.nextWave = Math.max(block.nextWave, at + layer.length / rate);
      this.whenLoaded(layer.stem, (buf) => {
        if (this.celebration?.bus !== bus) return;
        // A late decode joins the sound in progress, never a fresh roar.
        const now = this.c.currentTime;
        const elapsed = Math.max(0, now - at) * rate;
        const src = this.cut(buf, bus, Math.max(now, at), layer.offset + elapsed, layer.length - elapsed,
          rate, level, layer.pan, layer.attack, layer.release, "action");
        if (src) {
          sources.add(src);
          src.addEventListener("ended", () => sources.delete(src), { once: true });
        }
      });
    }
  }

  private supporterCut(key: SupporterCut, gain: number, pitch: number, dest: AudioNode, delay: number) {
    if (!gain) return;
    const [offset, width, count] = supporterCuts[key];
    const take = count > 1 ? this.rotation.next(key, count) : 0;
    this.whenLoaded("support", (buf) => {
      const rate = pitch * (0.95 + Math.random() * 0.1);
      this.cut(
        buf,
        dest,
        this.c.currentTime + delay,
        offset + take * width,
        width - 0.035,
        rate,
        gain,
        (Math.random() - 0.5) * 0.64,
        count > 1 ? 0.003 : 0.05,
        count > 1 ? 0.08 : 0.3,
      );
    });
  }

  private claps(style: SupporterStyle, group: Population, gain: number, pitch: number, dest: AudioNode, delay: number) {
    const { local, stand, stadium } = group.banks;
    // A few individuals cannot sustain coordinated applause.
    if (!local && !stand && !stadium) return;
    style.claps.forEach((time, i) => {
      const start = delay + time / pitch + Math.random() * 0.04;
      const level = gain * (i === 0 || i === style.claps.length - 1 ? 1 : 0.74);
      this.supporterCut("closeClap", local * level, pitch, dest, start);
      this.supporterCut("groupClap", Math.hypot(stand, stadium) * level, pitch, dest, start);
      if (stadium) this.supporterCut("groupClap", stadium * level * 0.64, pitch * 0.94, dest, start + 0.03 + Math.random() * 0.05);
    });
  }

  private smallResponse(group: Population, response: Response, gain: number, pitch: number, dest: AudioNode, delay = 0) {
    for (const bank of banks) {
      if (bank === "stadium" || !group.banks[bank] || !gain) continue;
      const variant =
        bank === "local" && response === "cheer"
          ? "localGoal"
          : bank === "stand" && response === "clap"
            ? "applause"
            : bank === "stand" && response === "gasp"
              ? "standGasps"
              : bank === "local" && response === "gasp"
                ? "fewGasps"
                : undefined;
      const take = this.rotation.next(bank + response, variant ? 3 : 2);
      const level = gain * group.banks[bank];
      if (variant && take === 2) {
        this.supporterCut(variant, level, pitch, dest, delay);
        continue;
      }
      const { offset, length } = bankCut(bank, response, take);
      this.whenLoaded(bank, (buf) => {
        const rate = pitch * (0.96 + Math.random() * 0.08);
        this.cut(buf, dest, this.c.currentTime + delay, offset, length, rate, level, (Math.random() - 0.5) * 0.46, 0.04);
      });
    }
  }

  private section(key: Section, side: End, gain: number, pitch: number, dest: AudioNode, length: number, delay = 0) {
    const weight = this.preview ? 1 : this.support.ends[side].banks.stadium;
    const level = weight * gain * this.cfg.mix.supporterGain * sections[key].level;
    if (!level || this.stopped) return;
    this.whenLoaded(key, (buf) => {
      const source = sections[key];
      const rate = pitch * (this.preview ? 1 : 0.965 + Math.random() * 0.07);
      const offset = source.offset + (this.preview ? 0 : Math.random() * Math.max(0, source.length - length));
      this.cut(
        buf,
        dest,
        this.c.currentTime + delay,
        offset,
        length,
        rate,
        level,
        (Math.random() - 0.5) * 0.34,
        length > 4 ? 0.68 : 0.16,
        length > 4 ? 1.2 : 0.52,
      );
    });
  }

  private reply(side: End, response: Reply, gain: number, pitch: number, dest: AudioNode, delay: number) {
    const style = this.blocks[side].style,
      group = this.support.ends[side];
    const level = this.cfg.mix.supporterGain * gain;
    if (!level) return;
    if (response === "boo") {
      const { sideline, local, stand, stadium } = group.banks;
      const boos = level * style.dissent;
      if (sideline)
        this.smallResponse({ ...group, banks: { sideline, local: 0, stand: 0, stadium: 0 } }, "appeal", boos, pitch, dest, delay);
      this.supporterCut("fewBoos", local * boos, pitch, dest, delay);
      this.supporterCut("localBoos", stand * boos, pitch, dest, delay);
      this.supporterCut("standBoos", stadium * boos * 0.74, pitch, dest, delay);
      this.section("protest", side, gain * style.dissent, pitch, dest, 2.8, delay + 0.15);
    } else {
      this.smallResponse(group, response, level, pitch, dest, delay);
      if (response === "gasp") {
        if (group.banks.stadium)
          this.whenLoaded("groan", (buf) => {
            this.cut(buf, dest, this.c.currentTime + delay, 1.36 + Math.random() * 0.44, 2.2, pitch, group.banks.stadium * level, 0, 0.06);
          });
      } else this.section(response === "clap" ? "ovation" : style.lead, side, gain, pitch, dest, 3.5, delay);
    }
  }

  auditionSection(style: SupporterStyle) {
    const slot = getSlotConfig(this.cfg, "ambient");
    if (slot.muted) return;
    const gain = slot.volume * this.cfg.mix.ambientGain;
    this.section(style.lead, 0, gain, slot.pitch, this.mix.input, 5.6);
    this.claps(style, this.support.ground, gain * this.cfg.mix.supporterGain * 0.65, slot.pitch, this.mix.input, 0.4);
    this.section(style.answer, 1, gain * 0.78, slot.pitch, this.mix.input, 4.1, style.replyDelay / slot.pitch);
  }

  setVolume(v: number) {
    if (this.stopped) return;
    this.volume = v;
    if (v && this.c.state === "suspended") void this.c.resume();
    this.out.gain.setTargetAtTime(
      v * this.cfg.mix.masterGain * (this.hushed ? 0.3 : 1) * (this.speaking ? 0.46 : 1),
      this.c.currentTime,
      v ? 0.15 : 0.02,
    );
  }

  setSpeaking(on: boolean) {
    this.speaking = on;
    this.mix.dialogue(on, this.cfg.mix.voiceGain);
    this.setVolume(this.volume);
  }

  meter(): MatchMeter {
    return { ...this.budget.read(), ...this.mix.read(), decodedBytes: decodedBytes(), pending: loadingCache.size };
  }

  isFast(speed: number) {
    return speed > this.cfg.mix.fastCutoff;
  }

  setMatchContext(minute: number, scoreDiff: number, matchday?: Matchday) {
    this.goalReview.nextFrame();
    this.matchday = matchday;
    this.scoreDiff = scoreDiff;
    this.minute = minute;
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
    this.budget.track(src);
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
    priority: "texture" | "action" | "whistle" = "texture",
  ) {
    const raw = Math.min(length, buf.duration - off);
    if (raw <= 0 || !level) return;
    if (!this.budget.admit(priority)) return;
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
    return src;
  }

  private pick(id: SoundOccasion) {
    if (this.preview?.id === id) return this.preview.index;
    return this.rotation.next(id, matchSoundTakes[id].length);
  }

  private arrange(id: CrowdMoment | "ambient", index: number, gain: number, pitch: number, dest: AudioNode = this.mix.input, side?: End) {
    const version = this.generation;
    const layers = reactions[id][index].layers;
    const play = () => {
      if (this.stopped || version !== this.generation) return;
      const now = this.c.currentTime;
      for (const l of layers) {
        const buf = decodedCache.get(l.stem);
        if (!buf) continue;
        const rate = pitch * l.rate * (this.preview ? 1 : 0.98 + Math.random() * 0.04);
        const off = l.offset + (this.preview ? 0 : Math.random() * 0.045);
        const pan = side === undefined ? l.pan : l.pan * 0.34;
        this.cut(buf, dest, now + l.delay, off, l.length, rate, gain * l.gain, pan, l.attack);
      }
    };
    if (layers.every((l) => decodedCache.has(l.stem))) play();
    else void Promise.all(layers.map((l) => loadStem(this.c, l.stem))).then(play);
  }

  /** Only audible, accepted events advance a shuffle. Uploads replace the whole cue. */
  private cue(id: SoundOccasion, play: (gain: number, pitch: number) => void, minimum = 0, impact?: Impact, customSide?: End, customGain = 1) {
    if (this.stopped || !this.volume || !this.cfg.mix.masterGain) return;
    const slot = getSlotConfig(this.cfg, id);
    const mix = this.cfg.mix;
    const gain = slot.volume * (id === "ambient" ? mix.ambientGain : id.startsWith("sfx_") ? mix.sfxGain : 1);
    if (slot.muted || !gain) return;
    const now = this.c.currentTime;
    const key = impact?.strike === "touch" && !slot.cooldownMs ? "touch" : id;
    const gap = Math.max(slot.cooldownMs / 1000, spacing[id] ?? 0, minimum);
    if (now - (this.last.get(key) ?? -Infinity) < gap) return;
    this.last.set(key, now);
    const builtIn = () => play(gain, slot.pitch);
    if (!slot.customName) return builtIn();
    const version = this.generation;
    void loadCustomBuffer(this.c, id).then((buf) => {
      if (this.stopped || version !== this.generation) return;
      if (!buf) return builtIn();
      const customWeight = customSide === undefined ? 1 : this.support.levels[customSide];
      const scale = id in reactions && id !== "ambient" ? mix.reactivity * this.support.crowd * customWeight : 1;
      const dest = impact ? this.pitch.at(impact) : customSide === undefined ? this.room.crowd : this.blocks[customSide].cheers;
      this.cut(
        buf,
        dest,
        this.c.currentTime,
        0,
        buf.duration,
        slot.pitch * (impact?.pitch ?? 1),
        gain * (impact?.gain ?? 1) * scale * customGain * 0.85,
        0,
        0.003,
        0.05,
        id === "sfx_whistle" ? "whistle" : impact ? "action" : "texture",
      );
    });
  }

  private async startWeather() {
    const buf = await loadStem(this.c, "grounds");
    if (!buf || this.stopped || this.weather.size) return;
    for (const layer of Object.keys(groundLoops) as Loop[]) {
      if (!this.conditions.loops[layer] || !this.budget.admit("texture")) continue;
      const src = this.source(buf, 1);
      const gain = this.c.createGain(),
        pan = this.c.createStereoPanner();
      pan.pan.value = { rain: -0.12, roof: 0.28, wind: -0.24, traffic: 0.48 }[layer];
      gain.gain.value = 0;
      this.weather.set(layer, gain);
      src.loop = true;
      src.loopStart = groundLoops[layer];
      src.loopEnd = src.loopStart + 10;
      src.connect(gain).connect(pan).connect(this.mix.weather);
      src.start(this.c.currentTime, src.loopStart + Math.random() * 9);
    }
    this.updateWeather();
  }

  private updateWeather() {
    for (const [layer, bus] of this.weather) {
      const value = this.conditions.loops[layer] * weatherAt(this.ear, layer);
      bus.gain.setTargetAtTime(value, this.c.currentTime, 0.28);
    }
  }

  private ground(kind: GroundCue, impact: Impact, delay: number) {
    if (!this.cfg.mix.environmentGain) return;
    if (kind === "flag" && !this.conditions.wind) return;
    if ((kind === "arrive" || kind === "depart") && !this.support.crowd) return;
    const now = this.c.currentTime;
    if (now - (this.last.get(kind) ?? -Infinity) < (kind === "board" ? 0.6 : kind === "flag" ? 5 : 0.19)) return;
    this.last.set(kind, now);
    const [start, width, count] = groundCuts[kind];
    const off = start + width * this.rotation.next("ground-" + kind, count);
    const level = (impact.gain ?? 1) * (kind === "flag" ? 0.48 : kind === "arrive" || kind === "depart" ? 0.36 : 1);
    this.whenLoaded("grounds", (buf) => {
      this.cut(
        buf,
        this.groundFx.at(impact),
        this.c.currentTime + delay,
        off,
        width - 0.035,
        0.97 + 0.06 * Math.random(),
        level,
        0,
        0.003,
        0.075,
      );
    });
  }

  field({ kind, impact, team, delay = 0 }: FieldCue) {
    if (this.stopped || !this.volume || !this.cfg.mix.masterGain) return;
    if (kind in groundCuts) return this.ground(kind as GroundCue, impact, delay);
    if (this.speaking || !this.cfg.mix.voiceGain) return;
    const call = kind as keyof typeof calls;
    const pool = calls[call];
    const slot = pool[this.rotation.next("call-" + kind, pool.length)];
    const level = callLevel(slot, impact.distance ?? 0);
    if (!level || !this.spacing.accept(call, slot, this.c.currentTime)) return;
    this.whenLoaded("touchline", (buf) => {
      if (this.speaking) return;
      const rate = (team === undefined ? 1 : team ? 0.961 : 1.029) * (0.987 + Math.random() * 0.026);
      if (call !== "breath") this.mix.focus(0.85 + delay, this.cfg.mix.ducking * 0.5);
      this.cut(buf, this.voices.at(impact), this.c.currentTime + delay, 1.8 * slot, 1.76, rate, level, 0, 0.005, 0.06, "action");
    });
  }

  // Dugouts stay put when the teams change ends.
  bench(kind: keyof typeof calls, team: End) {
    const impact = locate(this.ear, this.length * 0.5 + (team ? 9.5 : -9.5), 1.6, this.width + 3.5);
    this.field({ kind, team, impact, delay: 0.23 });
  }

  opening() {
    if (!this.support.crowd || !this.volume || this.stopped) return;
    this.field({ kind: "arrive", impact: { distance: 24, pan: -0.55 } });
    const slot = getSlotConfig(this.cfg, "pa");
    if (!slot.customName || slot.muted || this.speaking || !this.cfg.mix.voiceGain) return;
    const version = this.generation;
    void loadCustomBuffer(this.c, "pa").then((buf) => {
      if (!buf || this.stopped || version !== this.generation || this.speaking) return;
      const horn = this.c.createBiquadFilter();
      horn.type = "bandpass";
      horn.frequency.value = 1420;
      horn.Q.value = 0.62;
      horn.connect(this.mix.voices);
      this.cut(buf, horn, this.c.currentTime + 0.35, 0, Math.min(8, buf.duration), 1, slot.volume * 0.58, 0, 0.04, 0.25);
    });
  }

  sfx(kind: PitchSfx, impact: Impact = {}) {
    const id = `sfx_${kind}` as const;
    this.cue(
      id,
      (gain, pitch) => {
        gain *= impact.gain ?? 1;
        pitch *= impact.pitch ?? 1;
        if (!this.preview) {
          if (kind === "bounce") {
            gain *= this.conditions.bounce;
            pitch *= Math.sqrt(this.conditions.bounce);
          }
          if (this.conditions.foot && (kind === "kick" || kind === "tackle")) {
            this.field({ kind: this.conditions.foot, impact: { ...impact, gain: gain * (kind === "tackle" ? 0.46 : 0.22) } });
          }
          if (gain > 0.52 && (kind === "kick" || kind === "glove" || kind === "post")) this.mix.focus(0.16, this.cfg.mix.ducking * 0.38);
        }
        const take = contactTake(kind, impact, this.rotation, this.preview?.id === id ? this.preview.index : undefined);
        this.whenLoaded("boots", (buffer) => {
          const rate = pitch * (this.preview ? 1 : 0.982 + Math.random() * 0.036);
          this.cut(
            buffer,
            this.pitch.at(impact),
            this.c.currentTime,
            take.offset,
            take.length,
            rate,
            gain * 0.86,
            0,
            0.001,
            0.04,
            "action",
          );
        });
      },
      impact.strike === "touch" ? 0.23 : 0,
      impact,
    );
  }

  whistle(call: WhistleCall, impact: Impact = {}) {
    // A foul and the resulting card often arrive in the same batch.
    const gap = call === "full_time" || call === "half_time" ? 0 : 0.95;
    this.cue(
      "sfx_whistle",
      (gain, pitch) => {
        const blasts = call === "full_time" ? 3 : call === "half_time" ? 2 : 1;
        if (!this.budget.admit("whistle", 4 * blasts)) return;
        this.mix.focus(0.36 * blasts, 0.54 * this.cfg.mix.ducking);
        this.pitch.whistle(call, this.pick("sfx_whistle"), gain, pitch, this.pitch.at(impact));
      },
      gap,
      impact,
    );
  }

  /** Restore the original reaction on confirmation. Starting a generic
   * verdict here would replace even a consolation with a full roar. */
  private confirmGoal(event: CrowdMoment, goal: GoalReaction) {
    this.duckUntil = 0;
    const now = this.c.currentTime;
    for (const { cheers } of this.blocks) {
      cheers.gain.cancelScheduledValues(now);
      cheers.gain.setTargetAtTime(1, now, 0.07);
    }
    this.updateBed();
    // Explicit Sound Studio overrides still play from the home end.
    if (getSlotConfig(this.cfg, event).customName) this.cue(event, () => {}, 0, undefined, 0, goal.gain);
  }

  private review(event: CrowdMoment) {
    const now = this.c.currentTime;
    if (event === "injury" || event === "var_check") this.duckUntil = now + (event === "injury" ? 2.2 : 3.4);
    if (event !== "var_check" && event !== "var_boo" && event !== "var_roar") return;
    if (event !== "var_check") this.duckUntil = 0;
    for (const side of sides) {
      const block = this.blocks[side],
        old = block.cheers;
      old.gain.cancelScheduledValues(now);
      if (event === "var_check") {
        old.gain.setTargetAtTime(1 - this.cfg.mix.ducking, now + 0.28, 0.16);
        old.gain.setTargetAtTime(1, now + 3.4, 0.18);
      } else {
        // A verdict must never bring the first celebration back up.
        old.gain.setTargetAtTime(0, now, 0.04);
        block.cheers = this.c.createGain();
        block.cheers.connect(this.room.ends[side].input);
      }
    }
  }

  moment(m: CrowdMoment, fast = false, team?: End, strength = 1) {
    if (fast && !bigMoments.includes(m)) return;
    const goal = m === "goal_home" || m === "goal_away";
    const moment = goal && !this.preview ? this.matchday?.teams[m === "goal_home" ? 0 : 1].goal : undefined;
    const reviewed = this.goalReview.onMoment(m, moment);
    if (reviewed) {
      if (m !== "var_check") return this.confirmGoal(m, reviewed);
      strength *= Math.min(1, reviewed.gain);
    }
    if (goal || m === "var_boo" || m === "var_roar") this.fadeGoal();
    if (!this.preview && !fast) {
      const side = eventEnd(m, team) ?? 0;
      if (goal) {
        if (moment?.kind !== "consolation") this.bench(moment?.kind === "pursuit" ? "encourage" : "celebrate", side);
      } else if (m === "save" || m === "rescue") this.bench("saved", side);
      else if (m === "miss" || m === "woodwork") this.bench("miss", side);
      else if (m.startsWith("decision_")) this.bench("appeal", side);
      else if (m === "sub") this.bench("encourage", side);
      else if (m === "steal_home" || m === "steal_away") this.bench("defend", side ? 0 : 1);
      else if (m === "full_time" || m === "half_time")
        this.field({ kind: "depart", impact: { distance: 24, pan: -0.55 }, delay: m === "full_time" ? 0.28 : 1.2 });
    }
    this.cue(
      m,
      (gain, pitch) => {
        const level = gain * this.atmosphere * this.support.crowd * this.cfg.mix.reactivity * strength;
        if (this.preview) {
          if (m === "penalty_home" || m === "penalty_away") this.whistle("penalty");
          if (m === "half_time" || m === "full_time") this.whistle(m);
          if (m === "red" || m === "card") this.whistle("booking");
          if (goal) this.sfx("net");
          if (m === "woodwork") this.sfx("post");
          if (m === "kickoff") this.whistle("restart");
          this.arrange(m, this.pick(m), level, pitch);
          return;
        }
        if (!level) return;
        const reaction = react(this.moods, m, team, this.minute, this.scoreDiff, this.matchday?.teams);
        this.review(m);
        if ((m === "sub" || m === "injury") && team !== undefined &&
            this.matchday?.teams[team].response?.source === m) {
          this.updateBed();
          return;
        }
        // Away penalty takes are the home protest. The winners have their own cheer.
        const primary = m === "penalty_away" ? "penalty_home" : m;
        const [main, scale, tail] = responses[primary];
        for (const side of sides) {
          const group = this.support.ends[side],
            block = this.blocks[side];
          const volume = level * this.support.levels[side] * this.remainingSupport(side);
          if (!volume) continue;
          if (goal) block.nextWave = Math.max(block.nextWave, this.c.currentTime + (fast ? 2 : (moment?.peak ?? 5) + 2));
          const dest = m === "var_check" ? this.room.ends[side].input : block.cheers;
          if (reaction.side === undefined || reaction.side === side) {
            const amount = volume * reaction.intensity;
            if (moment) {
              this.playGoal(moment, side, amount, pitch, fast);
              continue;
            }
            if (group.banks.stadium) this.arrange(primary, this.pick(primary), amount * group.banks.stadium, pitch, dest, side);
            this.smallResponse(group, main, amount * scale, pitch, dest);
            if (!fast) {
              if (tail) this.smallResponse(group, tail, amount * 0.46, pitch, dest, goal ? 1.1 : 0.45);
              if (goal || m === "var_roar") {
                this.section(block.style.lead, side, amount * 0.72, pitch, dest, 5.6, 0.68);
                this.claps(block.style, group, amount * this.cfg.mix.supporterGain * 0.53, pitch, dest, 1.25);
              } else if (m === "red" || m === "card" || m.startsWith("decision_") || m === "var_boo") {
                this.reply(side, "boo", amount * (m === "red" ? 0.64 : 0.36), pitch, dest, 0.2);
              } else if (m.startsWith("set_piece_") || m.startsWith("penalty_")) {
                this.section(block.style.lead, side, amount * 0.5, pitch, dest, 3.2, 0.25);
              }
            }
          }
          if (m === "penalty_away" && side === 0 && group.banks.stadium)
            this.arrange(m, this.pick(m), volume * group.banks.stadium * 0.7, pitch, dest, side);
          if (fast) continue;
          for (const answer of reaction.answers) {
            if (answer.side !== side) continue;
            const replyGain = m === "penalty_away" ? 1 - group.banks.stadium * 0.58 : 1;
            this.reply(side, answer.response, volume * answer.gain * replyGain, pitch, dest, answer.delay);
          }
        }
        this.updateBed();
      },
      0,
      undefined,
      this.preview ? undefined : m === "penalty_away" ? 0 : eventEnd(m, team),
      moment?.gain ?? 1,
    );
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
        this.budget.stop();
        this.weather.clear();
        this.room.dispose();
        this.mix.dispose();
        if (!live.size && this.c.state === "running") void this.c.suspend();
      },
      quick ? 60 : 1000,
    );
  }
}

let audition: Crowd | undefined;
let stopTimer: number | undefined;
export function matchMeter() {
  const current = audition ?? live.values().next().value;
  return current?.meter();
}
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

/** Compare seats, grounds and supporter groups with the live mixer. */
export function previewAttendance(
  attendance: number,
  style: SupporterStyle,
  away = style,
  coveredPct = 60,
  ear: Listener = touchline(),
  scorer: End = 0,
  conditions: Pick<StadiumSound, "weather" | "surface" | "pitchCondition"> = {},
) {
  stopMatchPreview();
  const mix = new Crowd(
    0.7,
    {
      attendance,
      capacity: attendance ? attendance * 1.25 : 25000,
      coveredPct,
      nations: [style.countries[0], away.countries[0]],
      clubs: [10, 23],
      ...conditions,
    },
    1,
    undefined,
    previewRotation,
  );
  audition = mix;
  mix.setListener(ear);
  const point = (x: number, z: number) => locate(ear, scorer ? 105 - x : x, 0.3, z);
  const sequence: [number, () => void][] = [
    [200, () => mix.field({ kind: "offer", impact: point(47, 63), team: scorer })],
    [700, () => mix.sfx("kick", { ...point(43, 65), strike: "pass", gain: 0.84 })],
    [1300, () => mix.sfx("kick", { ...point(66, 4), strike: "pass", gain: 0.84 })],
    [1400, () => mix.sfx("kick", { ...point(86, 41), strike: "drive", gain: 1.16 })],
    [
      450,
      () => {
        mix.sfx("net", point(105, 34));
        mix.setMatchContext(86, scorer ? -1 : 1);
        mix.moment(scorer ? "goal_away" : "goal_home", false, scorer);
      },
    ],
    [6800, stopMatchPreview],
  ];
  const next = () => {
    const step = sequence.shift();
    if (step && audition === mix)
      stopTimer = window.setTimeout(() => {
        step[1]();
        next();
      }, step[0]);
  };
  next();
}

/** Overlap two supporter sections with pitch action and a three-blast whistle.
 * This uses the normal scheduler and the user's levels, including mutes. */
export function previewLoad() {
  stopMatchPreview();
  const mix = new Crowd(
    0.55,
    { attendance: 80000, capacity: 83000, awayAttendance: 40000, nations: ["ITA", "BRA"], coveredPct: 95, weather: "rain" },
    1,
    undefined,
    previewRotation,
  );
  audition = mix;
  stopTimer = window.setTimeout(() => {
    if (audition !== mix) return;
    for (const side of sides) {
      mix.moment(side ? "goal_away" : "goal_home", false, side);
      mix.moment(side ? "chance_away" : "chance_home", false, side);
      mix.moment(side ? "penalty_away" : "penalty_home", false, side);
    }
    mix.sfx("kick", { strike: "drive" });
    mix.sfx("net");
    mix.whistle("full_time");
    stopTimer = window.setTimeout(stopMatchPreview, 7200);
  }, 1450);
}

export function previewOpening() {
  stopMatchPreview();
  audition = new Crowd(0.7, { attendance: 20000, capacity: 25000 }, 1, undefined, previewRotation);
  audition.opening();
  stopTimer = window.setTimeout(stopMatchPreview, 9500);
}
