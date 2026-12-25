import type { Id } from "../types";

/** A duty key, such as "match_subs" or "renewals" (snake_case of the Rust enum). */
export type Duty = string;
export type Area = "matches" | "training" | "medical" | "care" | "development" | "recruitment" | "contracts" | "business";
export type SeatKind = "owner" | "director" | "manager";
export type Mode = "ask" | "tell" | "quiet" | "suggest";
export type Risk = "cautious" | "balanced" | "bold";
export type Holder = { kind: "me" } | { kind: "staff"; id: Id } | { kind: "commercial" } | { kind: "board" };
export type ScoutTarget = "first_team" | "squad" | "prospect" | "any";
/** "live" (runs during matches), "report", "decide" (has modes) or "setting". */
export type DutyKind = "live" | "report" | "decide" | "setting";

export interface Guardrails {
  renew_max_rise: number;
  renew_max_years: number;
  renew_age_limit: number;
  bid_accept: number;
  bid_reject: number;
  protect_key_players: boolean;
  scout_target: ScoutTarget;
  sell_on_pct: number;
  buy_back_age: number;
  buy_back_pct: number;
  loan_wage_pct: number | null;
  loan_option: boolean;
}

export interface Limits {
  spend: number | null;
  risk: Risk;
  opts: Record<string, number>;
}

export interface Opt {
  key: string;
  label: string;
  help: string;
  min: number;
  max: number;
  default: number;
  unit: string;
  toggle: boolean;
  choices: string[];
  supports_auto?: boolean;
  custom_default?: number;
  auto_help?: string;
}

export interface CandidateView {
  holder: Holder;
  name: string;
  role: string;
  competence: number | null;
  load: number;
}

export interface DutyView {
  duty: Duty;
  title: string;
  detail: string;
  seat: SeatKind;
  editable: boolean;
  locked: string | null;
  holder: Holder;
  holder_name: string;
  holder_role: string;
  competence: number | null;
  mode: Mode;
  has_modes: boolean;
  candidates: CandidateView[];
  pending: number;
  /** The specialist job made for this duty, if there is one. */
  specialist: string | null;
  /** Whether the club employs that specialist. */
  has_specialist: boolean;
  kind: DutyKind;
  limits: Limits;
  options: Opt[];
  spends: boolean;
  spend_label: string;
  spend_default: number | null;
  risky: boolean;
  risk_help: string;
  /** Chance of a slip each time they act alone, in percent. */
  mistake_chance: number | null;
  trust: number | null;
  recent: string[];
}

export interface AreaView {
  area: Area;
  title: string;
  duties: DutyView[];
}

export interface PersonLoad {
  holder: Holder;
  name: string;
  role: string;
  duties: string[];
  stretched: boolean;
  trust: number | null;
  trust_word: string | null;
  good: number;
  mistakes: number;
  competence: number | null;
}

export interface ProposalView {
  id: number;
  duty: Duty;
  duty_title: string;
  date: string;
  from: string;
  title: string;
  detail: string;
  days_left: number;
  /** A suggestion: never blocks, used with one click. */
  advice: boolean;
  /** Asked because it costs more than they may spend alone. */
  over_limit: boolean;
}

export interface LogEntryView {
  date: string;
  duty: Duty;
  duty_title: string;
  who: string;
  text: string;
}

export interface MistakeView {
  date: string;
  duty: Duty;
  duty_title: string;
  who: string;
  text: string;
  cost: number;
}

export interface DutiesView {
  areas: AreaView[];
  people: PersonLoad[];
  proposals: ProposalView[];
  log: LogEntryView[];
  rules: Guardrails;
  rules_editable: boolean;
  settable: number;
  comfortable_load: number;
  delegated: number;
  mistakes: MistakeView[];
  recent_mistakes: number;
}

export type DutyChange =
  | { kind: "assign"; duty: Duty; holder: Holder }
  | { kind: "mode"; duty: Duty; mode: Mode }
  | { kind: "rules"; rules: Guardrails }
  | { kind: "preset"; name: "hands_on" | "balanced" | "hands_off" }
  | { kind: "approve"; id: number }
  | { kind: "decline"; id: number }
  | { kind: "limits"; duty: Duty; limits: Limits }
  | { kind: "buy_back"; player_id: Id };

export interface DutiesResult {
  message: string;
  view: DutiesView;
}

// ------------------------------------------------------------ squad plan

export interface PlanPlayer {
  id: Id;
  name: string;
  position: string;
  age: number;
  ability: number;
  flag: string;
  counts: boolean;
}

export interface PlanCell {
  players: PlanPlayer[];
  good: number;
  need: number;
  status: "ok" | "thin" | "short";
}

export interface PlanRow {
  key: string;
  label: string;
  need: number;
  seasons: PlanCell[];
}

export interface Gap {
  season: string;
  group: string;
  short: number;
  why: string;
}

export interface BuyBack {
  player_id: Id;
  name: string;
  club_id: Id;
  price: number;
  until: string;
}

export interface PlanView {
  seasons: string[];
  level: number;
  rows: PlanRow[];
  gaps: Gap[];
  who: string;
  delegated: boolean;
  buy_backs: BuyBack[];
}

// -------------------------------------------------------------- promises

export interface PromiseRow {
  id: number;
  to_kind: "player" | "staff" | "agent" | "owner" | "other";
  to_id: Id | null;
  to: string;
  text: string;
  made: string;
  due: string | null;
  days_left: number | null;
  status: "open" | "kept" | "broken" | "done";
  health: "on_track" | "at_risk" | "due_soon" | "";
  progress: string | null;
  watchers: string[];
}

export interface PromisesView {
  open: PromiseRow[];
  settled: PromiseRow[];
  kept: number;
  broken: number;
  who: string | null;
  delegated: boolean;
}
