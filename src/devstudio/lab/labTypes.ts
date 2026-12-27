// Types for the Match lab commands (src-tauri/src/lab.rs, fsw_core::lab).
import type { Id, Instructions, LivePlayer, LiveSnapshot, MatchCommand, MatchEvent, MatchMove, MatchVisuals, Note, Position, Replay, Tactic, TacticView, TeamStats } from "../../types";

export type { MatchCommand, MatchEvent, MatchMove, MatchVisuals, Note, LiveSnapshot, LivePlayer, Tactic, TacticView, Instructions, Id, Position, Replay, TeamStats };

export type Weather = "clear" | "overcast" | "rain" | "wind" | "hot" | "snow";

export interface RefereeStyle {
  whistle: number;
  advantage: number;
  consistency: number;
  accuracy: number;
  home_bias: number;
}

/** The engine's match conditions (not the career's forecast view). */
export interface LabConditions {
  pitch_length: number;
  pitch_width: number;
  weather: Weather;
  home_advantage: boolean;
  referee_strictness: number;
  referee: RefereeStyle;
  pitch: number;
  temperature: number;
  knockout: boolean;
  seed: number;
  aggregate: [number, number];
}

export type SideSource = { kind: "club"; club_id: Id } | { kind: "custom"; players: Id[] } | { kind: "synthetic"; level: number; players: Id[] };

export interface AttrEdit {
  player: Id;
  attr: string;
  value: number;
}

export interface Tweak {
  player: Id;
  condition?: number | null;
  height_cm?: number | null;
  left_foot?: number | null;
  right_foot?: number | null;
  discipline?: number | null;
  injury_proneness?: number | null;
  traits?: string[] | null;
  pds_sensitivity?: number | null;
  states?: string[] | null;
  hothead?: boolean | null;
  debut?: boolean | null;
}

export interface Mood {
  mood: number;
  fire: number;
  focus: number;
}

export interface Drill {
  in_possession: number;
  out_of_possession: number;
  pressing: number;
  build_up: number;
  transition: number;
  set_pieces: number;
}

export interface SideSetup {
  source: SideSource;
  name: string;
  tactic: Tactic;
  auto_roles: boolean;
  auto_set_pieces: boolean;
  lineup: (Id | null)[];
  bench: Id[];
  edits: AttrEdit[];
  tweaks: Tweak[];
  drill: Drill;
  pds: { talk_power: number };
  mood: Mood;
  ai: boolean;
  ignore_availability: boolean;
  condition: number;
}

export interface TuningSet {
  values: Record<string, number>;
}

export interface Setup {
  home: SideSetup;
  away: SideSetup;
  conditions: LabConditions;
  knobs: TuningSet;
  switches: string[];
}

export interface PoolPlayer {
  id: Id;
  name: string;
  club: string;
  position: Position;
  other_positions: Position[];
  age: number;
  ability: number;
  lab_ability: number;
  original: number[];
  value: number[];
  cap: number[];
  condition: number;
  available: boolean;
  height_cm: number;
  left_foot: number;
  right_foot: number;
  discipline: number;
  injury_proneness: number;
  traits: string[];
  tweak: Tweak | null;
  virtual: boolean;
  edited: boolean;
}

export interface SideView {
  name: string;
  short_name: string;
  kit: [string, string];
  players: PoolPlayer[];
  lineup: (Id | null)[];
  bench: Id[];
  tactic: TacticView;
  xi_ability: number;
  xi_lab_ability: number;
  warnings: string[];
}

export interface MetricRule {
  id: string;
  label: string;
  metric: string;
  scope: Scope;
  above: boolean;
  value: number;
  after_minute: number;
}

export interface Rules {
  off: string[];
  on: string[];
  pause_on: string[];
  metric_rules: MetricRule[];
}

export interface SourceInfo {
  kind: "career" | "world" | "generated";
  label: string;
  target: string | null;
}

export interface LabView {
  source: SourceInfo;
  setup: Setup;
  rules: Rules;
  sides: (SideView | null)[];
  problems: string[];
  differs_from_game: number;
  watching: boolean;
  running: boolean;
  stadium?: string | null;
  visuals?: MatchVisuals | null;
}

export type Combine = { kind: "sum" } | { kind: "mean" } | { kind: "home" } | { kind: "ratio"; num: string; den: string; scale: number };

export interface MetricDef {
  id: string;
  label: string;
  group: string;
  unit: string;
  dp: number;
  combine: Combine;
  band: [number, number] | null;
  source: string;
  doc: string;
}

export type Severity = "info" | "odd" | "impossible";

export interface RuleDef {
  id: string;
  label: string;
  severity: Severity;
  /** Part of the impossible-event detector rather than a bookmark. */
  detector: boolean;
  default_on: boolean;
  doc: string;
}

export interface Switch {
  id: string;
  label: string;
  doc: string;
  knobs: [string, number][];
}

export interface Ceiling {
  attr: string;
  at: number;
  note: string;
}

export interface LabCatalogue {
  metrics: MetricDef[];
  rules: RuleDef[];
  switches: Switch[];
  ceilings: Ceiling[];
  /** [attribute, group] in the order attribute vectors use. */
  attributes: [string, string][];
  formations: string[];
  format: number;
  max_matches: number;
  threads: number;
}

export interface ClubRow {
  id: Id;
  name: string;
  league: string;
  nation: string;
  tier: number;
  reputation: number;
  xi: number;
  kit: [string, string];
}

export interface PlayerRow {
  id: Id;
  name: string;
  club: string;
  position: Position;
  age: number;
  ability: number;
  virtual: boolean;
}

export type Scope = "home" | "away" | "match" | "diff";

/** Every metric, [home, away], in catalogue order. */
export type Values = [number, number][];

export interface Mark {
  rule: string;
  label: string;
  severity: Severity;
  frame: number;
  minute: number;
  team: number | null;
  player: Id | null;
  text: string;
}

export interface LabPlayerRow {
  id: Id;
  team: number;
  number: number;
  position: Position;
  on_pitch: boolean;
  minutes: number;
  rating: number;
  goals: number;
  assists: number;
  shots: number;
  xg: number;
  xa: number;
  passes: number;
  pass_pct: number;
  key_passes: number;
  progressive: number;
  touches: number;
  dribbles: number;
  tackles: number;
  interceptions: number;
  clearances: number;
  aerials_won: number;
  distance_km: number;
  [k: string]: number | string | boolean;
}

export interface PeriodMark {
  frame: number;
  start_minute: number;
  length_minutes: number;
}

export interface Step {
  frames: number[];
  frame_numbers: number[];
  first_frame: number;
  frame_count: number;
  fine?: number[];
  ball_state?: number[];
  motion?: number[];
  condition?: number[];
  moves?: MatchMove[];
  scans?: [number, number, number][];
  events: MatchEvent[];
  notes: Note[];
  periods: PeriodMark[];
  snapshot: LiveSnapshot;
  at_break: boolean;
  finished: boolean;
  metrics: Values;
  players: LabPlayerRow[];
  marks: Mark[];
  paused: Mark | null;
  clock: number;
}

export interface SlotPlayer {
  id: Id;
  team: number;
  number: number;
  name: string;
  short: string;
  position: Position;
}

export interface WatchStart {
  seed: number;
  fps: number;
  frame_len: number;
  pitch: [number, number];
  names: [string, string];
  kits: [[string, string], [string, string]];
  slots: Id[];
  players: SlotPlayer[];
  stadium?: string | null;
  visuals?: MatchVisuals | null;
  first: Step;
}

export interface Final {
  seed: number;
  score: [number, number];
  penalties: [number, number] | null;
  metrics: Values;
  players: LabPlayerRow[];
  marks: Mark[];
  events: MatchEvent[];
}

export type Sim = "engine" | "quick";
export type Seeds = { kind: "each"; base: number } | { kind: "same"; seed: number };

export interface Stop {
  max_seconds?: number | null;
  settle?: { metric: string; scope: Scope; error: number; min_matches: number } | null;
  on_marks?: string[];
}

export type PlayerScope = { kind: "one"; id: Id } | { kind: "positions"; positions: Position[] } | { kind: "lineup" } | { kind: "all" };
export type AttrScope = { kind: "one"; name: string } | { kind: "group"; group: string } | { kind: "all" };
export type Change = { kind: "percent"; pct: number } | { kind: "value"; value: number } | { kind: "reset" };

export interface Variant {
  label: string;
  setup?: Setup | null;
  knobs?: Record<string, number>;
  switches?: string[] | null;
  conditions?: LabConditions | null;
}

export type SweepOf =
  | { kind: "knob"; key: string }
  | { kind: "attribute"; team: number; attr: AttrScope; players: PlayerScope }
  | { kind: "temperature" }
  | { kind: "strictness" }
  | { kind: "pitch" };

export type RunMode =
  | { mode: "series" }
  | { mode: "ab"; b: Variant }
  | { mode: "sweep"; of: SweepOf; values: number[] }
  | { mode: "impact"; team: number; attrs: string[]; pct: number; players: PlayerScope };

export type RunSpec = RunMode & {
  matches: number | null;
  seeds: Seeds;
  sim: Sim;
  threads?: number | null;
  stop: Stop;
  carry?: { recovery: number } | null;
};

export interface GroupInfo {
  id: number;
  label: string;
  x: number | null;
  from: number;
}

export interface RunRow {
  n: number;
  index: number;
  group: number;
  seed: number;
  score: [number, number];
  penalties: [number, number] | null;
  metrics: Values;
  marks: number;
  ms: number;
}

export interface RunMark extends Mark {
  group: number;
  index: number;
  seed: number;
}

export interface Poll {
  rows: RunRow[];
  marks: RunMark[];
  done: number;
  total: number | null;
  elapsed: number;
  finished: boolean;
  reason: string | null;
  minutes_per_second: number;
  eta: number | null;
  groups: GroupInfo[];
  layout: "series" | "grid";
}

export interface Stat {
  n: number;
  mean: number;
  sd: number;
  se: number;
  min: number;
  max: number;
}

export type Verdict = "low" | "in" | "high";

export interface Gate {
  id: string;
  label: string;
  unit: string;
  band: [number, number];
  stat: Stat;
  verdict: Verdict;
  clear_miss: boolean;
}

export interface Difference {
  id: string;
  scope: string;
  a: Stat;
  b: Stat;
  diff: Stat;
  real: boolean;
  pairs: number;
}

export interface CurvePoint {
  group: number;
  label: string;
  x: number;
  stat: Stat;
}

export interface Curve {
  id: string;
  scope: string;
  points: CurvePoint[];
  ceiling: number | null;
  best: number | null;
  trend: "rising" | "falling" | "flat";
}

export interface Impact {
  group: number;
  label: string;
  diff: Stat;
  real: boolean;
  relative: number;
}

export interface ReplayView {
  seed: number;
  replay: Replay | null;
  score: [number, number];
  penalties: [number, number] | null;
  events: MatchEvent[];
  marks: Mark[];
  metrics: Values;
  players: LabPlayerRow[];
  names: [string, string];
  kits: [[string, string], [string, string]];
  slots: Id[];
  roster: SlotPlayer[];
  stadium?: string | null;
  visuals?: MatchVisuals | null;
}

export interface About {
  name: string;
  description: string;
  author: string;
  tags: string[];
  saved: string;
}

export interface Parts {
  numbers: boolean;
  home: boolean;
  away: boolean;
  conditions: boolean;
  run: boolean;
  dashboard: boolean;
  rules: boolean;
}

export interface SettingsInfo {
  name: string;
  file: string;
  description: string;
  saved: string;
  tags: string[];
  parts: string[];
}

export interface LoadResult {
  view: LabView;
  warnings: string[];
  unknown_numbers: string[];
  rematched: number;
  missing: string[];
  run: unknown;
  dashboard: unknown;
  bands: Record<string, [number, number]> | null;
}

export interface KnobDiff {
  key: string;
  a: number;
  b: number;
}

export interface PlayerChange {
  player: Id;
  name: string;
  club: string;
  attr: string;
  from: number;
  to: number;
  wanted: number | null;
}

export interface ApplyPreview {
  kind: "tactic" | "numbers" | "players";
  allowed: boolean;
  problem: string | null;
  tactic: { club_id: Id; club: string; name: string; formation: string; saved: string[]; limit: number; replaces: boolean; allowed: boolean; problem: string | null } | null;
  numbers: KnobDiff[];
  players: { changes: PlayerChange[]; ability: [Id, string, number, number][]; warnings: string[] } | null;
  backup: string;
}

export interface UndoRecord {
  id: number;
  at: number;
  label: string;
  kind: "players" | "tactic" | "numbers";
  undone: boolean;
}

export interface Applied {
  record: UndoRecord;
  message: string;
  warnings: string[];
  view: LabView | null;
}
