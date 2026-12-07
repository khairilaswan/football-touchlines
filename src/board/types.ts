import type { Id } from "../types";

export type Importance = "minor" | "important" | "critical";
export type Status = "pending" | "on_course" | "behind" | "at_risk" | "met" | "failed";
export type Stage = "normal" | "warned" | "ultimatum";
export type BudgetKind = "transfer" | "wage";
export type RequestOutcome = "pending" | "approved" | "partial" | "declined" | "lapsed";
export type Answer = "approve" | "half" | "decline";
export type Tone = "good" | "ok" | "bad" | "";

export interface ObjectiveView {
  id: number;
  title: string;
  importance: Importance;
  importance_label: string;
  status: Status;
  status_label: string;
  progress: string;
  options: [number, string][];
  target: number;
}

export interface Factor {
  label: string;
  value: string;
  tone: Tone;
}

export interface UltimatumView {
  matches: number;
  played: number;
  points: number;
  points_needed: number;
}

export interface RequestView {
  id: number;
  date: string;
  from: string;
  kind: BudgetKind;
  amount: number;
  granted: number;
  outcome: RequestOutcome;
  reason: string;
  reply: string;
  waiting: boolean;
}

export interface ManagerView {
  id: Id;
  name: string;
  since: string | null;
  security: string;
  tone: Tone;
  compensation: number;
}

export interface BoardNote {
  date: string;
  text: string;
  tone: Tone;
}

export interface ConfidenceEntry {
  date: string;
  delta: number;
  source: string;
}

export interface BoardView {
  chair: string;
  patience: string;
  ambition: string;
  confidence: number;
  trend: number;
  history: [string, number][];
  judged: "you" | "manager" | "none";
  security: string;
  security_tone: Tone;
  security_text: string;
  warn_at: number;
  ultimatum_at: number;
  sack_at: number;
  stage: Stage;
  ultimatum: UltimatumView | null;
  factors: Factor[];
  objectives: ObjectiveView[];
  objectives_editable: boolean;
  can_request: boolean;
  request_note: string;
  cooldown_transfer: number;
  cooldown_wage: number;
  transfer_budget: number;
  wage_budget: number;
  wage_bill: number;
  balance: number;
  requests: RequestView[];
  waiting: number;
  manager: ManagerView | null;
  can_sack: boolean;
  notes: BoardNote[];
  ledger?: ConfidenceEntry[];
  last_season: [number, string, boolean][];
  sacked: boolean;
}

export type BoardAction =
  | { action: "request"; kind: BudgetKind; amount: number; reason: string }
  | { action: "answer"; id: number; answer: Answer }
  | { action: "set_target"; id: number; target: number }
  | { action: "sack_manager" };

export interface BoardResult {
  message: string;
  view: BoardView;
}
