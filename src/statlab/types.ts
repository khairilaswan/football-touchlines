export type PlayerMode = "played" | "started" | "sub" | "not_played" | "not_started" | "scored" | "assisted" | "on_pitch" | "off_pitch";

export interface PlayerCond {
  player: number;
  mode: PlayerMode;
}

export interface Query {
  season: string;
  competition: string;
  venue: string;
  players: PlayerCond[];
  formation: string;
  opponent: string;
  opp_shape: string;
  result: string;
  half_time: string;
  first_goal: string;
  state: string;
  from: number;
  to: number;
  focus: "results" | "scored" | "conceded";
}

export const DEFAULT_QUERY: Query = {
  season: "this",
  competition: "competitive",
  venue: "any",
  players: [],
  formation: "any",
  opponent: "any",
  opp_shape: "any",
  result: "any",
  half_time: "any",
  first_goal: "any",
  state: "any",
  from: 0,
  to: 120,
  focus: "results",
};

export interface Opt {
  value: string;
  label: string;
  detail?: string;
}

export interface PlayerOpt {
  id: number;
  name: string;
  position: string;
  apps: number;
  starts: number;
  goals: number;
  current: boolean;
}

export interface Insight {
  id: string;
  category: string;
  tone: "good" | "bad";
  headline: string;
  detail: string;
  n: number;
  score: number;
  query: Query;
}

export interface SavedView {
  id: number;
  name: string;
  query: Query;
  headline: string;
  tone: string;
  n: number;
}

export interface StatLabView {
  club: string;
  season: number;
  season_label: string;
  total: number;
  this_season: number;
  no_lineups: number;
  seasons: Opt[];
  competitions: Opt[];
  opponents: Opt[];
  formations: Opt[];
  opp_formations: Opt[];
  players: PlayerOpt[];
  insights: Insight[];
  saved: SavedView[];
}

export interface Summary {
  n: number;
  w: number;
  d: number;
  l: number;
  gf: number;
  ga: number;
  clean: number;
  blank: number;
  btts: number;
  ppg: number;
  win_pct: number;
  wgf: number;
  wga: number;
  exposed: number;
  scored_in: number;
  conceded_in: number;
  minutes: number;
}

export interface Band {
  label: string;
  scored: number;
  conceded: number;
  in_window: boolean;
}

export interface ScorerRow {
  id: number;
  name: string;
  goals: number;
  assists: number;
  apps: number;
}

export interface GoalRow {
  minute: string;
  ours: boolean;
  name: string;
  counted: boolean;
}

export interface MatchRow {
  fixture_id: number;
  date: string;
  season: string;
  competition: string;
  cat: string;
  round: string;
  opponent_id: number;
  opponent: string;
  venue: "home" | "away" | "neutral";
  gf: number;
  ga: number;
  penalties: [number, number] | null;
  result: "W" | "D" | "L";
  half_time: [number, number];
  formation: string;
  opp_formation: string;
  wgf: number;
  wga: number;
  exposed: boolean;
  goals: GoalRow[];
  lineups: boolean;
}

export interface QueryResult {
  headline: string;
  tone: "good" | "bad" | "neutral";
  conditions: string[];
  window: string;
  windowed: boolean;
  n: number;
  summary: Summary;
  baseline: Summary | null;
  bands: Band[];
  scorers: ScorerRow[];
  runs: { best_wins: number; best_unbeaten: number; current: string };
  rows: MatchRow[];
  no_lineups: number;
  no_shape: number;
}

export interface ImpactRow {
  id: number;
  name: string;
  position: string;
  current: boolean;
  apps: number;
  starts: number;
  minutes: number;
  goals: number;
  assists: number;
  rating: number;
  with: Summary;
  without: Summary;
  ppg_diff: number;
}

export interface ImpactView {
  n: number;
  scope: string;
  no_lineups: number;
  rows: ImpactRow[];
}
