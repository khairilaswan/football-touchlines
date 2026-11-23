// Mirrors crates/fsw-core/src/career/statlab/hub (the Analytics hub).
type Id = number;

export interface Tile { label: string; value: string; detail?: string; tone?: string }
export interface Series { name: string; colour: string; points: [number, number][]; step?: boolean; dashed?: boolean; area?: boolean }
export interface Mark { x: number; y?: number | null; label: string; kind: string; hidden?: boolean }
export interface BarSeries { name: string; colour: string; values: number[] }
export interface ShotDot { x: number; y: number; xg: number; outcome: string; us: boolean; label: string; clip?: number | null }
export interface Node { id: Id; label: string; x: number; y: number; size: number }
export interface Dot { x: number; y: number; kind: string; label?: string }
export type Layer =
  | { layer: "heat"; cols: number; rows: number; values: number[]; colour: string }
  | { layer: "shots"; shots: ShotDot[] }
  | { layer: "network"; nodes: Node[]; edges: [Id, Id, number][]; colour?: string }
  | { layer: "dots"; dots: Dot[] }
  | { layer: "zones"; cols: number; rows: number; values: number[]; labels: string[]; colour: string };
export interface RadarSeries { name: string; colour: string; values: number[] }
export interface PctRow { label: string; value: string; pct: number | null; group?: string }
export interface Point { x: number; y: number; size: number; label: string; colour: string; detail?: string; player?: Id | null }
export interface Row { cells: string[]; tone?: string; player?: Id | null }
export interface Line { text: string; tone?: string }
export interface Zone { from: number; to: number; label: string; tone: string }
export interface FlowItem { label: string; value: number; colour: string; detail?: string }
export interface BudgetBar { label: string; parts: [string, number, string][]; limit?: number | null; limit_label?: string; unit?: string; text?: string; tone?: string }
export interface Span { label: string; from: number; to: number; colour: string; detail?: string; end?: string; player?: Id | null }
export interface ClipView { label: string; minute: number; us: boolean; frames: number[]; key_frame: number; detail?: string }

export type Chart =
  | { type: "tiles"; tiles: Tile[] }
  | { type: "line"; x_label: string; y_label: string; series: Series[]; marks: Mark[]; y_min: number | null; y_max: number | null; x_ticks: [number, string][]; zero: boolean }
  | { type: "bars"; categories: string[]; series: BarSeries[]; stacked: boolean; horizontal: boolean; unit: string }
  | { type: "pitch"; layers: Layer[]; legend: [string, string][] }
  | { type: "radar"; axes: string[]; series: RadarSeries[] }
  | { type: "percentiles"; rows: PctRow[] }
  | { type: "scatter"; x_label: string; y_label: string; points: Point[]; x_ref: number | null; y_ref: number | null; quadrants: string[] }
  | { type: "table"; columns: string[]; rows: Row[] }
  | { type: "text"; lines: Line[] }
  | { type: "rank"; teams: number; series: Series[]; zones: Zone[]; x_ticks: [number, string][]; x_label: string }
  | { type: "flow"; centre: string; inputs: FlowItem[]; outputs: FlowItem[]; unit: string }
  | { type: "budget"; bars: BudgetBar[] }
  | { type: "timeline"; from: number; to: number; now: number | null; ticks: [number, string][]; rows: Span[]; legend: [string, string][] }
  | { type: "clips"; fps: number; frame_len: number; pitch_length: number; pitch_width: number; home_colour: string; away_colour: string; clips: ClipView[] };

export interface Panel { key: string; title: string; sub?: string; size: "s" | "m" | "l" | "xl"; chart: Chart; notes?: string[]; locked?: string | null; help?: string }
export interface Opt { value: string; label: string; detail?: string | null }
export interface TabDef { key: string; label: string; tip: string }
export interface Control { key: string; label: string; kind: "select" | "multi"; options: Opt[]; value: string[]; max: number }
export interface Analyst { level: number; tier: string; head: string | null; analysts: number; next: string }
export interface SectionView { section: string; title: string; tabs: TabDef[]; tab: string; controls: Control[]; panels: Panel[]; analyst: Analyst; args: Record<string, unknown> }
export interface Answer { question: string; text: string; panels: Panel[]; open: [string, string, Record<string, unknown> | null] | null; suggestions: string[] }
export interface Pin { id: number; section: string; tab: string; panel: string; args: unknown; title: string }
export interface AlertView { id: number; kind: string; text: string; on: boolean; status: string }
export interface Dashboard { pins: [Pin, Panel][]; alerts: AlertView[]; analyst: Analyst; players: Opt[]; kinds: Opt[]; summary: Panel[] }
