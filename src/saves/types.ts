export interface SaveSettings {
  enabled: boolean;
  /** Game days between autosaves; 0 saves after every Continue and match. */
  every_days: number;
  keep: number;
}

/** A snapshot read from disk without entering the saved game. */
export interface SavePreview {
  snapshot: import("../types").Loaded;
  size_bytes: number;
  saved_at: number;
  world_seed: string;
}

export interface SlotInfo {
  path: string;
  label: string;
  club: string;
  seat: string;
  date: string | null;
  /** Seconds since 1970. */
  saved_at: number;
  auto: boolean;
  main: boolean;
  current: boolean;
}

export interface SlotsView {
  slots: SlotInfo[];
  settings: SaveSettings;
  current_path: string | null;
}
