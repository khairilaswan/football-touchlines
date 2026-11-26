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

// ----- Opta-style Player Profile Analysis & Match Log (statlab/hub/player_analysis.rs) -----

export type PlayerMapKind = "chances" | "touch" | "heat" | "xg" | "pass" | "position";

export interface KitBadge {
  primary: string;
  secondary: string;
  crest: number;
  code: string;
}

export interface CompOpt {
  id: Id;
  name: string;
  kind: string;
  matches: number;
}

export interface MatchOpt {
  fixture_id: number;
  season: number;
  competition_id: Id;
  date: string;
  date_short: string;
  label: string;
  opponent_code: string;
  result: string;
}

export interface ShotEvent {
  x: number;
  y: number;
  xg: number;
  goal: boolean;
  on_target: boolean;
  header: boolean;
  phase: string;
  minute: number;
  competition_id: Id;
  fixture_id: number;
  opponent: string;
  date_short: string;
  result: string;
}

export interface ChanceEvent {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
  xg: number;
  assist: boolean;
  shooter: string;
  minute: number;
  competition_id: Id;
  fixture_id: number;
  opponent: string;
  date_short: string;
}

export interface PassEvent {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
  completed: boolean;
  progressive: boolean;
  key_pass: boolean;
  assist: boolean;
  minute: number;
  competition_id: Id;
  fixture_id: number;
  opponent: string;
  date_short: string;
}

export interface TouchPoint {
  x: number;
  y: number;
  in_box: boolean;
  competition_id: Id;
  fixture_id: number;
}

export interface MatchHeat {
  competition_id: Id;
  fixture_id: number;
  cols: number;
  rows: number;
  heat_in: number[];
  heat_out: number[];
}

export interface MatchPos {
  competition_id: Id;
  fixture_id: number;
  date_short: string;
  opponent: string;
  pos: string;
  minutes: number;
  avg_in: [number, number];
  avg_out: [number, number];
  distance: number;
  sprints: number;
}

export interface MatchMapSummary {
  competition_id: Id;
  fixture_id: number;
  minutes: number;
  goals: number;
  assists: number;
  shots: number;
  shots_on_target: number;
  xg: number;
  xa: number;
  key_passes: number;
  touches: number;
  touches_in_box: number;
  passes: number;
  passes_completed: number;
  progressive: number;
  distance: number;
  sprints: number;
}

export interface RadarMetric {
  key: string;
  label: string;
  full_label: string;
  group: number;
  group_name: string;
  percentile: number;
  display_value: string;
  raw_detail: string;
  per90: number;
  source: "match" | "projected" | string;
}

export interface RadarPage {
  id: string;
  title: string;
  subtitle: string;
  groups: [string, string, string];
  metrics: RadarMetric[];
}

export interface CompareCandidate {
  id: Id;
  name: string;
  position: string;
  club: string;
  club_code: string;
  kit: KitBadge | null;
  apps: number;
  minutes: number;
}

export interface MatchLogRow {
  fixture_id: number;
  season: number;
  date: string;
  date_short: string;
  competition_id: Id;
  competition: string;
  comp_kind: string;
  home_id: Id;
  home_name: string;
  home_code: string;
  home_kit: KitBadge;
  away_id: Id;
  away_name: string;
  away_code: string;
  away_kit: KitBadge;
  home_goals: number;
  away_goals: number;
  player_team: number;
  outcome: "W" | "D" | "L" | string;
  result_text: string;
  app: "Start" | "Sub" | "Bench" | string;
  minutes: number;
  played: boolean;
  detailed: boolean;
  goals: number | null;
  assists: number | null;
  shots: number | null;
  shots_on_target: number | null;
  tackles_won: number | null;
  tackles_att: number | null;
  passes_completed: number | null;
  passes_att: number | null;
  fouls_committed: number | null;
  yellow: number;
  red: boolean;
  rating: number | null;
  xg: number | null;
}

export interface PlayerAnalysisView {
  player_id: Id;
  player_name: string;
  position: string;
  pos_group: string;
  club_id: Id | null;
  club_name: string;
  club_code: string;
  club_kit: KitBadge | null;
  division_name: string;
  season_label: string;
  analysed_matches: number;
  data_source: "analysed" | "hybrid" | "projected" | string;
  competitions: CompOpt[];
  matches: MatchOpt[];
  shots: ShotEvent[];
  chances: ChanceEvent[];
  passes: PassEvent[];
  touches: TouchPoint[];
  heats: MatchHeat[];
  positions: MatchPos[];
  summary_by_match: MatchMapSummary[];
  radar_pages: RadarPage[];
  radar_footnote: string;
  radar_explainer: string;
  compare_candidates: CompareCandidate[];
  match_log: MatchLogRow[];
}

export interface CompareRadarView {
  player_id: Id;
  player_name: string;
  position: string;
  club_name: string;
  club_code: string;
  club_kit: KitBadge | null;
  analysed_matches: number;
  data_source: string;
  radar_pages: RadarPage[];
}

// ----- Opta-style Competition Analysis ("STATS") (statlab/hub/competition_analysis.rs) -----

export type StatsEntity = "players" | "clubs" | "nations";
export type StatsCategory = "attacking" | "passing" | "defending" | "carrying" | "goalkeeping";

export interface CompChoice {
  key: string;
  name: string;
  short_name: string;
  subtitle: string;
  group: "overview" | "domestic_league" | "domestic_cup" | "continental" | "international" | "friendly" | string;
  kind: string;
  nation: string;
  nation_name: string;
  tier: number | null;
  level: number;
  user_in: boolean;
  matches_played: number;
  is_international: boolean;
}

export interface PlayerStatRow {
  player_id: Id;
  name: string;
  position: string;
  pos_group: "GK" | "DEF" | "MID" | "FWD" | string;
  age: number;
  club_id: Id | null;
  club: string;
  club_code: string;
  kit: KitBadge | null;
  nation: string;
  nation_name: string;
  is_user_club: boolean;

  apps: number;
  starts: number;
  minutes: number;
  avg_rating: number;
  tracked_matches: number;

  goals: number;
  pen_goals: number;
  np_goals: number;
  xg: number;
  np_xg: number;
  shots: number;
  np_shots: number;
  shots_on_target: number;

  passes: number;
  passes_completed: number;
  progressive_passes: number;
  key_passes: number;
  assists: number;
  xa: number;

  tackles: number;
  tackles_attempted: number;
  interceptions: number;
  clearances: number;
  poss_won: number;
  aerials_won: number;
  aerials_lost: number;
  fouls: number;
  yellow: number;
  red: number;

  touches: number;
  touches_in_box: number;
  dribbles: number;
  dribbles_attempted: number;
  distance_km: number;
  sprints: number;

  clean_sheets: number;
  goals_conceded: number;
  shots_faced: number;
  saves: number;
  xg_faced: number;
}

export interface TeamStatRow {
  club_id: Id | null;
  code: string;
  name: string;
  subtitle: string;
  nation: string;
  confed: string;
  rank: number | null;
  kit: KitBadge | null;
  is_user: boolean;
  players_count: number;

  played: number;
  won: number;
  drawn: number;
  lost: number;
  minutes: number;

  goals: number;
  pen_goals: number;
  np_goals: number;
  xg: number;
  np_xg: number;
  shots: number;
  np_shots: number;
  shots_on_target: number;
  corners: number;
  goals_against: number;
  xga: number;
  shots_against: number;
  sot_against: number;

  possession: number;
  passes: number;
  passes_completed: number;
  progressive_passes: number;
  key_passes: number;
  assists: number;
  xa: number;

  tackles: number;
  tackles_attempted: number;
  interceptions: number;
  clearances: number;
  poss_won: number;
  aerials_won: number;
  aerials_lost: number;
  fouls: number;
  yellow: number;
  red: number;

  touches: number;
  touches_in_box: number;
  dribbles: number;
  dribbles_attempted: number;

  clean_sheets: number;
  shots_faced: number;
  saves: number;
  xg_faced: number;
}

export interface CompetitionAnalysisView {
  season_label: string;
  selected_key: string;
  selected_name: string;
  selected_subtitle: string;
  selected_kind: string;
  selected_nation: string;
  selected_level: number;
  is_international: boolean;
  clubs_mode: "club_teams" | "club_representation" | string;
  nations_mode: "national_teams" | "nationality_breakdown" | string;
  matches_played: number;
  user_club_id: Id;
  user_nation: string | null;
  competitions: CompChoice[];
  players: PlayerStatRow[];
  clubs: TeamStatRow[];
  nations: TeamStatRow[];
}


