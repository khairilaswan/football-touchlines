/**
 * Match engine sound settings & custom per-occasion audio storage.
 * Config is saved in localStorage ("fsw.matchSound.cfg") and uploaded custom
 * audio clips (.ogg / .mp3 / .wav) are persisted in IndexedDB ("fsw-match-sound").
 */

export type SoundOccasion =
  | "ambient"
  | "goal_home"
  | "goal_away"
  | "chance_home"
  | "chance_away"
  | "miss"
  | "save"
  | "rescue"
  | "woodwork"
  | "card"
  | "red"
  | "penalty_home"
  | "penalty_away"
  | "var_check"
  | "var_roar"
  | "var_boo"
  | "steal_home"
  | "steal_away"
  | "decision_against_away"
  | "decision_against_home"
  | "set_piece_away"
  | "set_piece_home"
  | "kickoff"
  | "half_time"
  | "full_time"
  | "sub"
  | "injury"
  | "sfx_kick"
  | "sfx_header"
  | "sfx_glove"
  | "sfx_bounce"
  | "sfx_tackle"
  | "sfx_post"
  | "sfx_net"
  | "sfx_whistle";

export interface SoundSlotInfo {
  id: SoundOccasion;
  label: string;
  group: "Atmosphere" | "Goals & Chances" | "Referee & Discipline" | "Set Pieces & VAR" | "On-Pitch Micro-SFX";
  description: string;
}

export const SOUND_SLOTS: SoundSlotInfo[] = [
  { id: "ambient", label: "Stadium ambient bed", group: "Atmosphere", description: "Individual calls, local crowds and stadium ambience by attendance" },
  { id: "kickoff", label: "Kick-off", group: "Atmosphere", description: "Opening whistle & crowd buzz" },
  { id: "half_time", label: "Half-time", group: "Atmosphere", description: "Half-time whistle & applause" },
  { id: "full_time", label: "Full-time", group: "Atmosphere", description: "Final whistle & stadium reaction" },
  { id: "sub", label: "Substitution", group: "Atmosphere", description: "Applause for players coming on/off" },
  { id: "injury", label: "Injury stoppage", group: "Atmosphere", description: "Concerned murmur / hush" },

  { id: "goal_home", label: "Home goal", group: "Goals & Chances", description: "Home supporters celebrate according to their numbers" },
  { id: "goal_away", label: "Away goal", group: "Goals & Chances", description: "Home hush + travelling supporters cheer" },
  { id: "chance_home", label: "Home chance", group: "Goals & Chances", description: "Oohs and gasps on a home shot" },
  { id: "chance_away", label: "Away chance", group: "Goals & Chances", description: "Nervous gasp on an away chance" },
  { id: "miss", label: "Close miss", group: "Goals & Chances", description: "A collective groan when a good chance goes begging" },
  { id: "save", label: "Goalkeeper save", group: "Goals & Chances", description: "Crowd appreciation for a big save" },
  { id: "rescue", label: "Last-ditch rescue", group: "Goals & Chances", description: "Double save or goal-line clearance" },
  { id: "woodwork", label: "Hits woodwork", group: "Goals & Chances", description: "Post clang + collective gasp" },

  { id: "card", label: "Yellow card", group: "Referee & Discipline", description: "Booking whistle & crowd reaction" },
  { id: "red", label: "Red card", group: "Referee & Discipline", description: "Sending-off uproar" },
  { id: "steal_away", label: "Away ball win", group: "Referee & Discipline", description: "Travelling support cheers a tackle or a skill move" },
  { id: "decision_against_away", label: "Decision against away", group: "Referee & Discipline", description: "Protests from the visiting section" },
  { id: "decision_against_home", label: "Decision against home", group: "Referee & Discipline", description: "Jeers / boos at a call against the home side" },
  { id: "steal_home", label: "Home ball steal / tackle", group: "Referee & Discipline", description: "Short roar for a crunching win" },

  { id: "penalty_home", label: "Home penalty", group: "Set Pieces & VAR", description: "Roar when home side wins a penalty" },
  { id: "penalty_away", label: "Away penalty", group: "Set Pieces & VAR", description: "Boos when away side wins a penalty" },
  { id: "set_piece_away", label: "Away corner / free kick", group: "Set Pieces & VAR", description: "Visiting support builds before a delivery" },
  { id: "set_piece_home", label: "Home corner / free kick", group: "Set Pieces & VAR", description: "Anticipation swell before delivery" },
  { id: "var_check", label: "VAR check", group: "Set Pieces & VAR", description: "Tense stadium hush during review" },
  { id: "var_roar", label: "VAR decision (for home)", group: "Set Pieces & VAR", description: "Relief / roar after favourable VAR call" },
  { id: "var_boo", label: "VAR decision (against home)", group: "Set Pieces & VAR", description: "Boos after unfavourable VAR call" },

  { id: "sfx_kick", label: "Ball contacts", group: "On-Pitch Micro-SFX", description: "Recorded foot touches, passes and drives, selected by ball speed" },
  { id: "sfx_header", label: "Header", group: "On-Pitch Micro-SFX", description: "Muffled impact in the air" },
  { id: "sfx_glove", label: "Keeper gloves", group: "On-Pitch Micro-SFX", description: "Glove slap on catches, tips and parries" },
  { id: "sfx_bounce", label: "Ball bounce", group: "On-Pitch Micro-SFX", description: "Ball landing on the turf" },
  { id: "sfx_tackle", label: "Tackle", group: "On-Pitch Micro-SFX", description: "Boot scuff and sliding turf" },
  { id: "sfx_post", label: "Goalpost clang", group: "On-Pitch Micro-SFX", description: "Metallic ring off the post or bar" },
  { id: "sfx_net", label: "Net swish", group: "On-Pitch Micro-SFX", description: "Crisp net ripple when a goal goes in" },
  { id: "sfx_whistle", label: "Referee whistle", group: "On-Pitch Micro-SFX", description: "Four whistle sounds with different rhythms for seven referee calls" },
];

export interface SlotConfig {
  muted: boolean;
  volume: number; // 0..2 (1 = default)
  pitch: number; // 0.5..1.5 (1 = default)
  cooldownMs: number; // 0..10000
  customName?: string;
}

export type CustomOccasion = SoundOccasion | "pa";

export interface MatchSoundMix {
  environmentGain: number;
  voiceGain: number;
  compression: number;
  masterGain: number; // 0..2
  ambientGain: number; // 0..2
  supporterGain: number; // 0..2
  sfxGain: number; // 0..2
  ducking: number; // 0..1 (0 = no ducking, 1 = deep duck)
  reactivity: number; // 0..2
  fastCutoff: number; // 2..32
}

export interface MatchSoundConfig {
  mix: MatchSoundMix;
  slots: Partial<Record<CustomOccasion, Partial<SlotConfig>>>;
}

export const DEFAULT_MIX: MatchSoundMix = {
  environmentGain: 1,
  voiceGain: 1,
  compression: 0.42,
  masterGain: 1,
  ambientGain: 1,
  supporterGain: 1,
  sfxGain: 1,
  ducking: 0.45,
  reactivity: 1,
  fastCutoff: 8,
};

export const DEFAULT_SLOT: SlotConfig = {
  muted: false,
  volume: 1,
  pitch: 1,
  cooldownMs: 0,
};

const CFG_KEY = "fsw.matchSound.cfg";
const DB_NAME = "fsw-match-sound";
const STORE_NAME = "clips";

export function loadMatchSoundConfig(): MatchSoundConfig {
  try {
    const raw = JSON.parse(localStorage.getItem(CFG_KEY) ?? "null");
    if (!raw || typeof raw !== "object") return { mix: { ...DEFAULT_MIX }, slots: {} };
    return {
      mix: { ...DEFAULT_MIX, ...(raw.mix ?? {}) },
      slots: raw.slots && typeof raw.slots === "object" ? raw.slots : {},
    };
  } catch {
    return { mix: { ...DEFAULT_MIX }, slots: {} };
  }
}

export function saveMatchSoundConfig(cfg: MatchSoundConfig) {
  try {
    localStorage.setItem(CFG_KEY, JSON.stringify(cfg));
    window.dispatchEvent(new CustomEvent("fsw-match-sound-changed"));
  } catch {
    /* ignore */
  }
}

export function getSlotConfig(cfg: MatchSoundConfig, id: CustomOccasion): SlotConfig {
  return { ...DEFAULT_SLOT, ...(cfg.slots[id] ?? {}) };
}

function openDb(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const req = indexedDB.open(DB_NAME, 1);
    req.onupgradeneeded = () => {
      const db = req.result;
      if (!db.objectStoreNames.contains(STORE_NAME)) {
        db.createObjectStore(STORE_NAME);
      }
    };
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
}

export interface StoredClip {
  name: string;
  mime: string;
  data: ArrayBuffer;
}

export async function saveCustomClip(id: CustomOccasion, clip: StoredClip): Promise<void> {
  const db = await openDb();
  await new Promise<void>((resolve, reject) => {
    const tx = db.transaction(STORE_NAME, "readwrite");
    tx.objectStore(STORE_NAME).put(clip, id);
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error);
  });
  const cfg = loadMatchSoundConfig();
  cfg.slots[id] = { ...getSlotConfig(cfg, id), customName: clip.name };
  saveMatchSoundConfig(cfg);
}

export async function loadCustomClip(id: CustomOccasion): Promise<StoredClip | null> {
  try {
    const db = await openDb();
    return await new Promise<StoredClip | null>((resolve, reject) => {
      const tx = db.transaction(STORE_NAME, "readonly");
      const req = tx.objectStore(STORE_NAME).get(id);
      req.onsuccess = () => resolve((req.result as StoredClip | undefined) ?? null);
      req.onerror = () => reject(req.error);
    });
  } catch {
    return null;
  }
}

export async function deleteCustomClip(id: CustomOccasion): Promise<void> {
  try {
    const db = await openDb();
    await new Promise<void>((resolve, reject) => {
      const tx = db.transaction(STORE_NAME, "readwrite");
      tx.objectStore(STORE_NAME).delete(id);
      tx.oncomplete = () => resolve();
      tx.onerror = () => reject(tx.error);
    });
  } catch {
    /* ignore */
  }
  const cfg = loadMatchSoundConfig();
  if (cfg.slots[id]) {
    const next = { ...cfg.slots[id] };
    delete next.customName;
    cfg.slots[id] = next;
    saveMatchSoundConfig(cfg);
  }
}

export async function resetAllMatchSounds(): Promise<void> {
  try {
    const db = await openDb();
    await new Promise<void>((resolve, reject) => {
      const tx = db.transaction(STORE_NAME, "readwrite");
      tx.objectStore(STORE_NAME).clear();
      tx.oncomplete = () => resolve();
      tx.onerror = () => reject(tx.error);
    });
  } catch {
    /* ignore */
  }
  saveMatchSoundConfig({ mix: { ...DEFAULT_MIX }, slots: {} });
}

function bufToBase64(buf: ArrayBuffer): string {
  const bytes = new Uint8Array(buf);
  let bin = "";
  const chunk = 0x8000;
  for (let i = 0; i < bytes.length; i += chunk) {
    bin += String.fromCharCode(...bytes.subarray(i, i + chunk));
  }
  return btoa(bin);
}

function base64ToBuf(b64: string): ArrayBuffer {
  const bin = atob(b64);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out.buffer;
}

export async function exportSoundPack(): Promise<string> {
  const cfg = loadMatchSoundConfig();
  const clips: Record<string, { name: string; mime: string; b64: string }> = {};
  for (const s of [...SOUND_SLOTS, { id: "pa" as const }]) {
    const c = await loadCustomClip(s.id);
    if (c) clips[s.id] = { name: c.name, mime: c.mime, b64: bufToBase64(c.data) };
  }
  return JSON.stringify({ version: 1, config: cfg, clips }, null, 2);
}

export async function importSoundPack(jsonText: string): Promise<void> {
  const parsed = JSON.parse(jsonText);
  if (!parsed || typeof parsed !== "object" || !parsed.config) {
    throw new Error("Invalid sound pack file.");
  }
  await resetAllMatchSounds();
  const cfg: MatchSoundConfig = {
    mix: { ...DEFAULT_MIX, ...(parsed.config.mix ?? {}) },
    slots: parsed.config.slots ?? {},
  };
  saveMatchSoundConfig(cfg);
  if (parsed.clips && typeof parsed.clips === "object") {
    for (const [id, c] of Object.entries(parsed.clips) as [CustomOccasion, { name: string; mime: string; b64: string }][]) {
      if (c && typeof c.b64 === "string") {
        await saveCustomClip(id, { name: c.name || "custom", mime: c.mime || "audio/ogg", data: base64ToBuf(c.b64) });
      }
    }
  }
}
