export type Num = "real" | "whole";

export interface Knob {
  key: string;
  label: string;
  code: string;
  group: string;
  section: string;
  doc: string;
  num: Num;
  value: number;
  default: number;
  min: number;
  max: number;
  step: number;
  changed: boolean;
  affects_match: boolean;
  source: string;
}

export interface Group {
  id: string;
  label: string;
  icon: string;
  blurb: string;
  affects_match: boolean;
  count: number;
  changed: number;
}

export interface Studio {
  groups: Group[];
  knobs: Knob[];
  total: number;
  changed: number;
  preset: string | null;
  folder: string;
}

export interface PresetInfo {
  name: string;
  description: string;
  author: string;
  tags: string[];
  saved: string;
  changes: number;
  builtin: boolean;
  unknown: number;
  match_changes: number;
}

export interface Diff {
  key: string;
  label: string;
  group: string;
  section: string;
  a: number;
  b: number;
  default: number;
}

export type Sim = "engine" | "quick";

export interface BenchRow {
  key: string;
  label: string;
  format: "n1" | "n2" | "pct";
  a: number;
  b: number;
}

export interface BenchReport {
  sim: Sim;
  matches: number;
  rows: BenchRow[];
  seconds: number;
}

/** One side's averages in a test against one club. */
export interface VsSide {
  goals: number;
  xg: number;
  shots: number;
  possession: number;
  pass_completion: number;
}

/** Your club (with a tactic) against one club, many times. */
export interface VsReport {
  sim: Sim;
  matches: number;
  opponent: string;
  tactic: string;
  home: boolean;
  win: number;
  draw: number;
  loss: number;
  us: VsSide;
  them: VsSide;
  seconds: number;
}
