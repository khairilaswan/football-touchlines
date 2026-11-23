import { invoke } from "@tauri-apps/api/core";
import { trackDownload } from "../ui/downloads";
import type { Who } from "../types";

export type VoiceEngine = "off" | "builtin" | "chatterbox" | "server";

export interface VoiceConfig {
  engine: VoiceEngine;
  volume: number;
  chats: boolean;
  meetings: boolean;
  press: boolean;
  assistant: boolean;
  team_talks: boolean;
  touchline: boolean;
  bench: boolean;
  kickfeed: boolean;
  own_voice: boolean;
  short_lines: boolean;
  match_light: boolean;
  effects: boolean;
  barge_in: boolean;
  crowd: boolean;
  crowd_volume: number;
  device: string;
  threads: number;
  server_url: string;
  server_model: string;
  server_voices: string;
  server_tags: boolean;
  voice_input: boolean;
  input_language: string;
  cache_mb: number;
  timeout_secs: number;
}

export interface EngineInfo {
  id: VoiceEngine;
  name: string;
  licence: string;
  about: string;
}

export interface VoiceCatalogue {
  kokoro: { name: string; size_mb: number; licence: string };
  chatterbox: { name: string; licence: string; min_vram_gb: number; size_gb: number };
  whisper: { name: string; licence: string; size_gb: number };
  engines: EngineInfo[];
}

export interface VoiceStatus {
  builtin_installed: boolean;
  python_installed: boolean;
  chatterbox_installed: boolean;
  whisper_installed: boolean;
  server_running: boolean;
  server_stage: string | null;
  server_error: string | null;
  server_device: string | null;
  disk_mb: number;
}

export interface VoiceSettings {
  config: VoiceConfig;
  catalogue: VoiceCatalogue;
  status: VoiceStatus;
  hardware: { os: string; arch: string; ram_gb: number; gpu: string | null; vram_gb: number | null; unified: boolean };
  advice: { engine: VoiceEngine; device: string; reason: string };
  cache_mb: number;
}

export interface VoiceProfile {
  key: string;
  name: string;
  accent: string;
  speaker: number;
  stock: string;
  english: string;
  speed: number;
  pitch: number;
  fire: number;
  temperament: number;
  seed: number;
  summary: string;
}

export interface Clip {
  key: string;
  text: string;
}

/** One line to play, sentence by sentence. */
export interface Utterance {
  speaker: string;
  who: string;
  tone: string;
  room: string;
  pitch: number;
  pause_ms: number;
  cuts_in: boolean;
  clips: Clip[];
  profile: VoiceProfile;
  delivery: { tone: string; speed: number; emotion: number; guidance: number; pause_ms: number; sound: string | null };
  engine: VoiceEngine;
  volume: number;
  barge_in: boolean;
}

/** The parts of the game that can read lines aloud (each has a switch in Options). */
export type VoiceArea = "chats" | "meetings" | "press" | "assistant" | "team_talks" | "touchline" | "bench" | "kickfeed" | "test";

/** One line of a scene to read: a known person, a name to look up, or the assistant. */
export interface SayLine {
  who?: Who | null;
  name?: string | null;
  persona?: string | null;
  text: string;
  tone?: string | null;
  pace?: string | null;
  /** Read only the first sentence. */
  short?: boolean;
}

export interface VoicePerson {
  who: Who;
  name: string;
  role: string;
  profile: VoiceProfile;
}

export interface VoiceProgress {
  label: string;
  done: number;
  total: number | null;
}

const VOICE_PACK = { builtin: "built-in voices (Kokoro)", chatterbox: "Chatterbox voices", whisper: "voice input (Whisper)" } as const;

export const voiceApi = {
  settings: () => invoke<VoiceSettings>("voice_settings"),
  config: () => invoke<VoiceConfig>("voice_config"),
  save: (config: VoiceConfig) => invoke<VoiceSettings>("voice_save", { config }),
  install: (what: "builtin" | "chatterbox" | "whisper") =>
    trackDownload(`Voice: ${VOICE_PACK[what]}`, "voice", invoke<VoiceSettings>("voice_install", { what })),
  remove: (what: "builtin" | "python") => invoke<VoiceSettings>("voice_remove", { what }),
  restart: () => invoke<VoiceSettings>("voice_restart"),
  clearCache: () => invoke<VoiceSettings>("voice_clear_cache"),
  turn: (conv: number, turn: number) => invoke<Utterance | null>("voice_turn", { conv, turn }),
  line: (who: Who, text: string, tone?: string | null, pace?: string | null, room?: string | null) =>
    invoke<Utterance | null>("voice_line", { who, text, tone: tone ?? null, pace: pace ?? null, room: room ?? null }),
  say: (area: VoiceArea, lines: SayLine[], room?: string | null) => invoke<Utterance[]>("voice_say", { area, lines, room: room ?? null }),
  clip: (key: string) => invoke<ArrayBuffer>("voice_clip", { key }),
  listen: (wav: string) => invoke<string>("voice_listen", { wav }),
  people: (query?: string) => invoke<VoicePerson[]>("voice_people", { query: query ?? null }),
};
