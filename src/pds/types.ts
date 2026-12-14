import type { Id, Position } from "../types";

/** A state's key, snake_case (for example "confidence_boost"). */
export type PdsKind = string;

export interface StateView {
  kind: PdsKind;
  name: string;
  icon: string;
  good: boolean;
  team: boolean;
  /** Passive identity/context state (armband, hometown, contract year, last dance). */
  passive: boolean;
  cause: string;
  /** Exact percentage text (Dev Studio / Show PDS numbers). */
  effect: string;
  /** Qualitative football feel (default display). */
  effect_qualitative: string;
  length: string;
  blurb: string;
  stacks: number;
}

export interface ClueView {
  date: string;
  by: string;
  role: string;
  text: string;
}

export interface SquadClueView extends ClueView {
  player: Id;
  name: string;
  position: Position;
}

export type CounterplayAction =
  | "rest_from_training"
  | "fine_player"
  | "quiet_warning"
  | "captain_mediation"
  | "compassionate_leave"
  | "compatriot_mentor"
  | "public_backing";

export interface CounterplayOption {
  action: CounterplayAction;
  label: string;
  detail: string;
  target_state: string;
  on_cooldown: boolean;
}

export interface ActionOutcome {
  ok: boolean;
  summary: string;
  cleared: PdsKind[];
  added: PdsKind[];
}

export interface AreaImpact {
  technical: number;
  mental: number;
  physical: number;
  keeping: number;
}

export interface LogView {
  date: string;
  name: string;
  icon: string;
  good: boolean;
  on: boolean;
  cause: string;
  how: string | null;
}

export interface PlayerPds {
  states: StateView[];
  hidden_hint: boolean;
  clues: ClueView[];
  actions: CounterplayOption[];
  is_matchday: boolean;
  matchday_impact: AreaImpact | null;
  effective: Record<string, number>;
  sensitivity: string | null;
  log: LogView[];
}

export interface PeakLine {
  player: Id;
  name: string;
  team: number;
  rating: number;
  goals: number;
  assists: number;
  headline: string;
  causes: string[];
  peak: boolean;
  flop?: boolean;
}

export interface MatchReport {
  fixture_id: number;
  date: string;
  title: string;
  lines: PeakLine[];
  swings: string[];
}

export interface MatchdayPlayerLine {
  id: Id;
  name: string;
  position: Position;
  states: StateView[];
  impact: AreaImpact;
  net: number;
}

export interface MatchdayOverview {
  fixture_id: number;
  title: string;
  date: string;
  team: StateView[];
  players: MatchdayPlayerLine[];
  opponent_name: string;
  opponent_team: StateView[];
  opponent_intel: MatchdayPlayerLine[];
}

export interface PlayerLine {
  id: Id;
  name: string;
  position: Position;
  states: StateView[];
  hidden_hint: boolean;
}

export interface OverviewLog {
  date: string;
  who: string;
  player: Id | null;
  name: string;
  icon: string;
  good: boolean;
  on: boolean;
  cause: string;
  how: string | null;
}

export interface PdsOverview {
  available: boolean;
  is_matchday: boolean;
  team: StateView[];
  manager: StateView[];
  talk_power: number;
  players: PlayerLine[];
  clues: SquadClueView[];
  log: OverviewLog[];
  reports: MatchReport[];
  off: boolean;
}

export interface CatalogueEntry {
  kind: PdsKind;
  name: string;
  icon: string;
  good: boolean;
  team: boolean;
  passive: boolean;
  effect: string;
  effect_qualitative: string;
  length: string;
  blurb: string;
}
