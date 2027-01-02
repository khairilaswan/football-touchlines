import type { ImageQuality } from "../types";
// Mirrors src-tauri/src/studio.rs and fsw-core studio.rs.
import type { Id, ImageMode, Who } from "../types";
import type { KitDetails, KitPattern } from "../components/kitDesign";

/** Anyone in the world, or a club. */
export type Target = Who | { kind: "club"; id: Id } | { kind: "sponsor"; id: number };

export type Source = "generated" | "edited" | "uploaded";

export interface Picture {
  id: string;
  kind: string;
  source: Source;
  prompt: string;
  model: string;
  seed: number;
  width: number;
  height: number;
  created: number;
  parent: string | null;
  /** Crop centre, 0 to 100 on each axis. */
  focus: [number, number];
  favourite: boolean;
  thumb: string | null;
}

export interface Preset {
  key: string;
  label: string;
  hint: string;
  icon: string;
  width: number;
  height: number;
  slot: string;
}

export interface Style {
  key: string;
  label: string;
  words: string;
}

export interface Recipe {
  key: string;
  label: string;
  hint: string;
  icon: string;
  refs: ("kit_home" | "kit_away" | "kit_third" | "kit_keeper" | "training_top" | "crest")[];
}

export interface EngineView {
  mode: ImageMode;
  label: string;
  ready: boolean;
  can_edit: boolean;
  hint: string | null;
}

export interface StudioKit {
  primary: string;
  secondary: string;
  pattern: KitPattern;
  details?: KitDetails;
}

export interface StudioClub {
  id: Id;
  name: string;
  code: string;
  crest: number;
  home: StudioKit;
  away: StudioKit;
  sponsor: string | null;
}

export interface StudioLook {
  skin_tone: number;
  hair_style: string;
  hair_colour: string;
  build: string;
  face_seed: number;
}

export interface StudioView {
  target: Target;
  name: string;
  role: string;
  presets: Preset[];
  styles: Style[];
  recipes: Recipe[];
  slots: [string, string][];
  pictures: Picture[];
  chosen: Record<string, string>;
  engine: EngineView;
  style: string;
  quality: ImageQuality;
  /** The player's advanced engine settings are on. */
  custom: boolean;
  club: StudioClub | null;
  look: StudioLook | null;
  /** A club's brand steps in order: the crest, then each sponsor's logo. */
  brand: BrandStep[];
}

export interface BrandStep {
  label: string;
  /** The club (crest) or the company (logo); null when the slot has no sponsor. */
  target: Target | null;
  slot: string;
  name: string;
  done: boolean;
}

/** A picture being drawn or edited in the background. */
export interface StudioJob {
  target: Target;
  /** Whose picture. */
  name: string;
  /** What is being made, such as "Home kit". */
  what: string;
  /** Which variation (1-based) of how many. */
  picture: number;
  pictures: number;
  phase: "loading" | "drawing" | "finishing";
  done: number;
  total: number;
  eta_secs: number | null;
  /** Unix seconds. */
  started: number;
}

/** Sent when a background picture is finished (or failed). */
export interface StudioDone {
  target: Target;
  name: string;
  what: string;
  ok: boolean;
  /** The player stopped it: no notice needed. */
  cancelled?: boolean;
  error: string | null;
  picture: string | null;
}

export const targetKey = (t: Target) => ("id" in t ? `${t.kind}-${t.id}` : t.kind);

// ------------------------------------------------------------ the browser

export type BrowseWho = "players" | "staff" | "clubs";

export interface BrowseFilters {
  leagues: { id: Id; name: string; parent: string }[];
  clubs: { id: Id; name: string; parent: string; league?: Id }[];
  nations: { code: string; name: string }[];
}

export interface BrowseSearch {
  who: BrowseWho;
  text: string;
  club: Id | null;
  league: Id | null;
  nation: string | null;
  has_art?: boolean | null;
}

export interface BrowseRow {
  target: Target;
  name: string;
  detail: string;
  nation: string;
  thumb: string | null;
  pictures: number;
}

export interface BrowseFound {
  rows: BrowseRow[];
  total: number;
  total_all: number;
  with_art: number;
}

export interface BulkRequest {
  targets: Target[];
  kinds: string[];
  quality: ImageQuality;
  style: string | null;
  skip_done: boolean;
}

export interface BulkPlan {
  count: number;
  skipped: number;
  capped: number;
}
