// Mirrors fsw-core career/scouting (view.rs, report.rs, clips.rs).
import type { Id, Position } from "../types";
import type { Assignment, FullReport, ReportRow } from "../recruitment/types";

export type Rec = "sign" | "consider" | "monitor" | "avoid";
export type Decision = "shortlist" | "ignore" | "more_checks" | "trial";
export type Philosophy = "balanced" | "data" | "eye" | "youth" | "bargain";
export type Watcher = { who: "me" } | { who: "scout"; id: Id } | { who: "together"; id: Id };
export type SimilarMode = "any" | "cheaper" | "younger";

export interface DecoyCandidate {
  id: Id;
  name: string;
  position: Position;
  age: number;
  club: string;
  value: number;
}

export interface Tournament {
  key: string;
  nation: string | null;
  name: string;
  when: string;
  open: boolean;
  youth: boolean;
}

export interface NationView {
  code: string;
  name: string;
  knowledge: number;
  home: boolean;
  regions: { name: string; knowledge: number }[];
  scouts: string[];
  partners: string[];
  leagues: [Id, string, boolean][];
  players_known: number;
}

export interface BudgetView {
  total: number;
  spent: number;
  left: number;
  lines: [string, number][];
  abroad_ok: boolean;
  week_home: number;
  week_abroad: number;
  pack_price: number;
  partner_price: number;
  school_price: number;
}

export interface SigningRow {
  player: Id;
  name: string;
  date: string;
  fee: number;
  value_now: number;
  minutes_share: number;
  rating: number | null;
  scouted: boolean;
  sold_for: number | null;
}

export interface Kpis {
  season: number;
  signings: number;
  scouted_share: number;
  fees: number;
  value_now: number;
  value_then: number;
  regulars: number;
  avg_rating: number | null;
  resale: number;
  verdict: string;
  rows: SigningRow[];
}

export interface SchoolFind {
  name: string;
  age: number;
  position: Position;
  promise: number;
  found: string;
  ready_for: number;
  joined: Id | null;
}

export interface Counts {
  new_reports: number;
  meeting: number;
  intel: number;
  focus_new: number;
  shortlist: number;
  assignments: number;
}

export interface Overview {
  can_act: boolean;
  head: string | null;
  delegate: boolean;
  philosophy: Philosophy;
  philosophies: [Philosophy, string, string][];
  nations: NationView[];
  budget: BudgetView;
  kpis: Kpis;
  partners: [Id, string, string, string][];
  partner_candidates: [Id, string, string, number][];
  max_partners: number;
  schools_level: number;
  school_levels: number;
  school_finds: SchoolFind[];
  stories: [string, string][];
  counts: Counts;
  squad_level: number;
}

export interface ScoutCard {
  id: Id;
  name: string;
  age: number;
  role: string;
  nationality: string;
  nation_name: string;
  judging_ability: number;
  judging_potential: number;
  adaptability: number;
  contacts: number;
  bias: string | null;
  bias_label: string | null;
  bias_blurb: string | null;
  knows: [string, string, number][];
  calls_right: number;
  calls_judged: number;
  calls_open: number;
  record_text: string;
  quality: number;
  assignment: (Assignment & { focus_text: string; scout: string }) | null;
  stuck_until: string | null;
  reports: number;
  calls: [Id, string, string, boolean | null][];
}

export interface Row extends ReportRow {
  rec: Rec | null;
  rec_label: string | null;
  confidence: number | null;
  by: string | null;
  tags: string[];
  disagree: boolean;
  opinions: number;
  nation: string;
  heat: number;
  rivals: number;
}

export interface RecruitFocus {
  id: number;
  name: string;
  position: Position | null;
  min_age: number | null;
  max_age: number | null;
  max_fee: number | null;
  max_wage: number | null;
  min_now: number | null;
  min_later: number | null;
  nation: string | null;
  foot: "left" | "right" | "both" | null;
  active: boolean;
  created: string;
  found: Id[];
  fresh: Id[];
}

export interface FocusView extends RecruitFocus {
  summary: string;
  rows: Row[];
}

export type FocusInput = Omit<RecruitFocus, "id" | "active" | "created" | "found" | "fresh"> & { id?: number | null };

export interface OpinionView {
  scout: Id | null;
  by: string;
  date: string;
  age_days: number;
  now: number;
  later: number;
  rec: Rec;
  rec_label: string;
  confidence: number;
  bias: string | null;
  in_person: boolean;
  tags: string[];
  note: string;
  record: string;
  trusted: boolean;
}

export interface MeetingItemView {
  row: Row;
  pitch: string;
  decision: Decision | null;
  decision_label: string | null;
  opinion: OpinionView | null;
  trial_ok: boolean;
}

export interface MeetingView {
  date: string | null;
  chair: string;
  delegated: boolean;
  summary: string;
  items: MeetingItemView[];
  minutes: [string, string][];
  next: string;
  ignored: [Id, string][];
}

export interface IntelView {
  id: number;
  date: string;
  kind: string;
  player: Id | null;
  club: Id | null;
  from: Id | null;
  from_name: string;
  title: string;
  text: string;
  price: number;
  open: boolean;
  outcome: string;
  seen: boolean;
  kind_label: string;
  player_name: string | null;
  yes: string | null;
  no: string | null;
}

export interface MatchOption {
  fixture: number;
  date: string;
  label: string;
  competition: string;
}

export interface Layer {
  name: string;
  open: boolean;
  how: string;
}

export interface RoleFit {
  role: string;
  rating: number;
  in_tactic: string | null;
  yours: number | null;
}

export interface Metric {
  key: string;
  label: string;
  value: number;
  text: string;
  pct: number;
}

export interface StateView {
  name: string;
  icon: string;
  good: boolean;
  cause: string;
  effect: string;
  length: string;
  blurb: string;
}

export interface DeepReport extends FullReport {
  headline: OpinionView | null;
  opinions: OpinionView[];
  disagree: boolean;
  confidence: number;
  report_age_days: number | null;
  rec: Rec | null;
  rec_label: string | null;
  tags: string[];
  layers: Layer[];
  role_fit: RoleFit[];
  references: { who: string; text: string }[];
  references_status: string;
  private_life: string[];
  states: StateView[];
  medical: { checked: boolean; can_physical_medical?: boolean; risk: string; summary: string; history: [string, string, number][]; injured_days: number };
  adaptation: { chance: number; verdict: string; lines: string[] };
  projection: { year: number; age: number; lo: number; mid: number; hi: number }[];
  prices: [string, number][];
  price_trend: string;
  data: { competition: [Id, string] | null; available: boolean; pack_price: number; group: string; minutes: number; apps: number; metrics: Metric[] };
  rivals: string[];
  heat: number;
  watch: { next_match: string | null; booked: string | null; past: string[]; seen_live: number; trip_cost: number };
  trial_block: string | null;
  trial: string | null;
  ignored: boolean;
  costs: { trial: number; medical: number; references: number; trip: number; budget_left: number };
}

export interface CompareRow {
  row: ReportRow;
  own: boolean;
  attributes: [string, number, boolean][];
  rec: string | null;
  wage: number;
  minutes: number;
  apps: number;
  goals: number;
  assists: number;
}

export interface Clip {
  label: string;
  minute: number;
  frames: number[];
  key_frame: number;
}

export interface Clips {
  player: Id;
  name: string;
  slot: number;
  fps: number;
  frame_len: number;
  pitch_length: number;
  pitch_width: number;
  home: string;
  away: string;
  home_colour: string;
  away_colour: string;
  score: string;
  clips: Clip[];
  summary: string;
}
