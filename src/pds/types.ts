import type { Id, Position } from "../types";

/** A state's key, snake_case (for example "confidence_boost"). */
export type PdsKind = string;

export interface StateView {
  kind: PdsKind;
  name: string;
  icon: string;
  good: boolean;
  team: boolean;
  cause: string;
  effect: string;
  length: string;
  blurb: string;
  stacks: number;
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
}

export interface MatchReport {
  fixture_id: number;
  date: string;
  title: string;
  lines: PeakLine[];
  swings: string[];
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
  team: StateView[];
  manager: StateView[];
  talk_power: number;
  players: PlayerLine[];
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
  effect: string;
  length: string;
  blurb: string;
}
