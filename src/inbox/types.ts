export type InboxKind = "message" | "decision" | "deadline";
export type InboxCategory =
  | "board"
  | "staff"
  | "squad"
  | "transfers"
  | "scouting"
  | "money"
  | "media"
  | "matches"
  | "diary"
  | "other";

export type EmailTone = "neutral" | "accent" | "positive" | "warning" | "danger" | "euro" | "board" | "media";

export type EmailMastheadArchetype =
  | "board"
  | "competition"
  | "staff"
  | "medical"
  | "transfers"
  | "scouting"
  | "money"
  | "media"
  | "diary"
  | "club";

export interface EmailMasthead {
  archetype: EmailMastheadArchetype;
  senderName: string;
  senderRole: string;
  kicker: string;
  tone: EmailTone;
  /** Optional European competition badge level (1 = UCL/Supereuro, 2 = UEL, 3 = UECL, 4 = Super Cup). */
  euroLevel?: number;
}

export interface EmailHeroBlock {
  type: "hero";
  kicker: string;
  title: string;
  subtitle?: string;
  tone: EmailTone;
  euroLevel?: number;
  clubLabel?: string;
}

export interface EmailKpiItem {
  label: string;
  value: string;
  sub?: string;
  tone?: EmailTone;
}

export interface EmailKpiStripBlock {
  type: "kpi_strip";
  items: EmailKpiItem[];
}

export interface EmailTableColumn {
  key: string;
  label: string;
  align?: "left" | "right" | "center";
  numeric?: boolean;
  /** When true, render cell content through RichText entity linker. */
  richText?: boolean;
}

export interface EmailTableRow {
  id: string;
  cells: Record<string, string>;
  /** Optional raw sort values (numbers or strings) per column key. */
  sortValues?: Record<string, number | string>;
  /** Optional semantic tone for the last/status column or row highlight. */
  statusTone?: EmailTone;
  statusColumn?: string;
}

export interface EmailDataTableBlock {
  type: "data_table";
  title?: string;
  columns: EmailTableColumn[];
  rows: EmailTableRow[];
  initialVisible?: number;
  overflowSummary?: string;
  defaultSortKey?: string;
  defaultSortDir?: "asc" | "desc";
  emptyText?: string;
}

export interface EmailFixtureItem {
  opponent: string;
  dateLabel: string;
  isoDate: string;
  venue: "Home" | "Away" | "Neutral";
  gapLabel?: string;
  note?: string;
}

export interface EmailFixtureStripBlock {
  type: "fixture_strip";
  title?: string;
  fixtures: EmailFixtureItem[];
}

export interface EmailRosterPerson {
  name: string;
  role: string;
  meta?: string;
  department: string;
}

export interface EmailRosterGridBlock {
  type: "roster_grid";
  title?: string;
  people: EmailRosterPerson[];
  groupByDepartment?: boolean;
}

export interface EmailDealSummaryBlock {
  type: "deal_summary";
  dealKind: "bid" | "counter" | "terms" | "sponsor" | "clause" | "contract";
  headline: string;
  subjectEntity: string;
  counterparty: string;
  primaryMetricLabel: string;
  primaryMetricValue: string;
  secondaryMetrics?: { label: string; value: string; tone?: EmailTone }[];
  note?: string;
}

export interface EmailChecklistItem {
  text: string;
  priority?: string;
  tone?: EmailTone;
}

export interface EmailChecklistBlock {
  type: "checklist";
  title?: string;
  items: EmailChecklistItem[];
}

export interface EmailProgressionZone {
  range: string;
  outcome: string;
  tone: EmailTone;
  flex: number;
}

export interface EmailProgressionBarBlock {
  type: "progression_bar";
  title?: string;
  zones: EmailProgressionZone[];
}

export interface EmailCalloutBlock {
  type: "callout";
  title?: string;
  text: string;
  tone: EmailTone;
}

export interface EmailProseBlock {
  type: "prose";
  paragraphs: string[];
}

export interface EmailTrainingSessionSlice {
  label: string;
  count: number;
  color: string;
}

export interface EmailTrainingPlayerRating {
  id: number | null;
  name: string;
  rating: number;
  delta: number;
}

export interface EmailTrainingReviewBlock {
  type: "training_review";
  squadKey: "first_team" | "u21" | "u18";
  squadTitle: string;
  intro: string;
  sessions: EmailTrainingSessionSlice[];
  intensityLevel: "Low" | "Medium" | "High";
  intensityScore: number;
  intensityNote: string;
  avgRating: number;
  performanceNote: string;
  best: EmailTrainingPlayerRating[];
  worst: EmailTrainingPlayerRating[];
  familiarityPct: number;
  familiaritySessions: number;
  familiarityNote: string;
  gains: string[];
  injuries: string[];
}

export type EmailBlock =
  | EmailHeroBlock
  | EmailKpiStripBlock
  | EmailDataTableBlock
  | EmailFixtureStripBlock
  | EmailRosterGridBlock
  | EmailDealSummaryBlock
  | EmailChecklistBlock
  | EmailProgressionBarBlock
  | EmailCalloutBlock
  | EmailProseBlock
  | EmailTrainingReviewBlock;

export type EmailInlineActionCommand =
  | { kind: "answer_bid"; dealId: number; answer: "accept" | "reject" }
  | { kind: "accept_counter"; dealId: number }
  | { kind: "withdraw_deal"; dealId: number }
  | { kind: "duty_decision"; proposalId: number; approve: boolean }
  | { kind: "sponsor_decision"; offerId: number; accept: boolean }
  | { kind: "facility_answer"; situationId: number; answer: "fix" | "patch" | "leave" }
  | { kind: "send_assistant_press" }
  | { kind: "toggle_training_emails"; squad: "first_team" | "u21" | "u18" };

export interface EmailInlineAction {
  id: string;
  label: string;
  intent: "primary" | "secondary" | "danger";
  tip?: string;
  command: EmailInlineActionCommand;
}

export interface EmailDocument {
  masthead: EmailMasthead;
  subject: string;
  blocks: EmailBlock[];
  primaryCtaLabel: string;
  /** Suppress the generic fallback screen-jump button when richer inline actions replace it (e.g. staff proposals). */
  hidePrimaryScreenCta?: boolean;
  inlineActions: EmailInlineAction[];
  templateId: string;
}

export interface InboxItem {
  key: string;
  kind: InboxKind;
  category: InboxCategory;
  date: string;
  due: string | null;
  days_left: number | null;
  from: string;
  subject: string;
  body: string;
  read: boolean;
  flagged: boolean;
  archived: boolean;
  urgent: boolean;
  /** Career screen (a Tab key) where it is dealt with. */
  screen: string | null;
  action: string | null;
  message_id: number | null;
  /** Optional subject player id (e.g. for scouting reports and references). */
  player_id?: number | null;
  /** Optional native structured blocks from backend (Phase 1+ forward compatibility). */
  blocks?: EmailBlock[];
  masthead?: EmailMasthead;
  inline_actions?: EmailInlineAction[];
}

export interface InboxView {
  today: string;
  items: InboxItem[];
  unread: number;
  decisions: number;
  deadlines: number;
  flagged: number;
  archived: number;
  categories: { category: InboxCategory; title: string; count: number }[];
}

export type InboxChange =
  | { kind: "read"; id: number; read: boolean }
  | { kind: "flag"; id: number; flagged: boolean }
  | { kind: "archive"; id: number; archived: boolean }
  | { kind: "read_all" }
  | { kind: "archive_read" }
  | { kind: "send_assistant_press" };
