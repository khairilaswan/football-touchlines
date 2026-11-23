import type { Id } from "../types";

/** A screen described by the game core and drawn as it comes (see career/pages.rs). */
export interface Page {
  key: string;
  title: string;
  intro: string;
  tabs: PageTab[];
}

export interface PageTab {
  key: string;
  label: string;
  badge: number;
  blocks: Block[];
}

export type Tone = "" | "good" | "ok" | "bad";

export type Block =
  | { kind: "note"; text: string; tone: Tone }
  | { kind: "facts"; title: string; rows: Fact[] }
  | { kind: "table"; title: string; columns: string[]; rows: Row[]; empty: string }
  | { kind: "meter"; label: string; value: number; text: string; tone: Tone }
  | { kind: "actions"; title: string; actions: Action[] }
  | { kind: "question"; title: string; text: string; options: Action[] }
  | { kind: "compare"; title: string; left: string; right: string; rows: CompareRow[] }
  | { kind: "bars"; title: string; rows: Bar[] }
  | { kind: "cards"; title: string; cards: Card[] }
  | { kind: "lineup"; title: string; lines: Card[][] }
  | { kind: "chart"; panel: import("../analytics/types").Panel };

/** One bar of a bar chart; widths are relative to the biggest value in the block. */
export interface Bar {
  label: string;
  value: number;
  text: string;
  tone: Tone;
}

/** A headline card: small title, big value, a detail line. */
export interface Card {
  title: string;
  value: string;
  detail: string;
  tone: Tone;
  player?: Id;
  club?: Id;
  nation?: string;
  colours?: [string, string];
}

export interface Fact {
  label: string;
  value: string;
  tone: Tone;
  tip: string;
}

export interface CompareRow {
  label: string;
  left: string;
  right: string;
  better: number;
  heading: boolean;
}

export interface Row {
  cells: Cell[];
  actions: Action[];
  tone: Tone;
}

export interface Cell {
  text: string;
  player?: Id;
  club?: Id;
  who?: import("../types").Who;
  /** A national team's code: its flag, and a click opens its page. */
  nation?: string;
  /** An international match: a click opens its details. */
  intl_match?: number;
  /** A club match (Rule #13): a click opens its details/preview. */
  fixture?: number;
  /** A club competition (Rule #14): a click opens its details. */
  competition?: Id;
  /** An international competition edition key (Rule #14). */
  intl_comp?: string;
  tone?: Tone;
  tip?: string;
}

export interface Action {
  label: string;
  command: string;
  args: Record<string, unknown>;
  inputs: Input[];
  confirm: string;
  disabled: string;
  tip: string;
  style: "" | "primary" | "danger";
}

export interface Input {
  key: string;
  label: string;
  kind: "number" | "money" | "text" | "select" | "date";
  value: unknown;
  options: [string, string][];
  min: number | null;
  max: number | null;
}

export interface PageInfo {
  key: string;
  label: string;
  group: string;
  tip: string;
  badge: number;
}

export interface PageResult {
  message: string;
  page: Page;
}
