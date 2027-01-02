import type { KitDetails, KitPattern } from "./components/kitDesign";
// Mirrors the Rust types serialized by fsw-core (summary.rs and model.rs).

export type Id = number;
export type Position =
  | "GK"
  | "LB"
  | "CB"
  | "RB"
  | "DM"
  | "CM"
  | "LW"
  | "AM"
  | "RW"
  | "ST";

export interface WorldSummary {
  seed: number;
  generator_version: number;
  country: string;
  /** Nations with league systems, home first. */
  nations: string[];
  start_date: string;
  competitions: number;
  league_clubs: number;
  clubs: number;
  players: number;
  senior_players: number;
  youth_players: number;
  free_agents: number;
  staff: number;
  owners: number;
  referees: number;
  agents: number;
  journalists: number;
}

export interface SaveInfo {
  name: string;
  path: string;
  saved_at: number;
  kind: "world" | "career";
  /** For a career: its main save, named slots and autosaves. */
  slots: import("./saves/types").SlotInfo[];
}

export interface CompetitionRow {
  id: Id;
  /** Nation code ("ENG", "ITA") and display name. */
  nation: string;
  nation_name: string;
  name: string;
  short_name: string;
  kind: "league" | "cup" | "international";
  tier: number | null;
  playable: boolean;
  clubs: number;
  format: string;
}

export interface ClubRow {
  id: Id;
  name: string;
  code: string;
  town: string;
  region: string;
  reputation: number;
  stadium: string;
  capacity: number;
  average_ability: number;
  squad_value: number;
  colours: [string, string];
  crest: number;
  pattern: KitPattern;
}

export interface Kit {
  primary: string;
  secondary: string;
  pattern: KitPattern;
  /** Missing when the shorts are in the second colour and the socks in the first. */
  shorts?: string;
  socks?: string;
  details?: KitDetails;
}

export interface Club {
  id: Id;
  name: string;
  short_name: string;
  code: string;
  nickname: string;
  town: string;
  region: string;
  nation: string;
  founded: number;
  tier: number;
  reputation: number;
  fan_base: number;
  colours: string[];
  home_kit: Kit;
  away_kit: Kit;
  finances: {
    balance: number;
    wage_budget_weekly: number;
    transfer_budget: number;
  };
}

export interface Stadium {
  id?: number;
  town?: string;
  stand_works?: import("./facilities/estate/stadium").StandWorks | null;
  name: string;
  capacity: number;
  pitch_length_m: number;
  pitch_width_m: number;
  surface: string;
  covered_pct: number;
  opened: number;
  /** Which authored 3D model belongs to the ground, see `StadiumLookup`. */
  asset?: string | null;
  source_ids?: Record<string, string>;
}

export interface OwnerView {
  id: Id;
  name: string;
  age: number;
  nationality: string;
  kind: string;
  wealth: number;
  ambition: number;
  patience: number;
  involvement: number;
}

export interface PlayerRow {
  id: Id;
  name: string;
  age: number;
  nationality: string;
  position: Position;
  other_positions: Position[];
  squad_number: number | null;
  ability: number;
  potential: number;
  value: number;
  wage_weekly: number | null;
  contract_expires: string | null;
}

export interface StaffRow {
  id: Id;
  name: string;
  age: number;
  nationality: string;
  role: string;
  reputation: number;
  preferred_formation: string;
  preferred_style: string;
}

export interface ClubDetail {
  club: Club;
  competition: string;
  nation_name: string;
  stadium: Stadium | null;
  owner: OwnerView | null;
  rivals: [Id, string][];
  squad: PlayerRow[];
  reserves?: PlayerRow[];
  youth: PlayerRow[];
  staff: StaffRow[];
  wage_bill_weekly: number;
  crest: number;
}

export interface Player {
  id: Id;
  person: {
    first_name: string;
    last_name: string;
    birth_date: string;
    nationality: string;
  };
  position: Position;
  other_positions: Position[];
  foot: string;
  ability: number;
  attributes: Record<string, number>;
  hidden: Record<string, number>;
  appearance: {
    height_cm: number;
    weight_kg: number;
    build: string;
    skin_tone: number;
    hair_style: string;
    hair_colour: string;
    face_seed: number;
  };
  contract: {
    wage_weekly: number;
    expires: string;
    squad_number: number | null;
  } | null;
  value: number;
  loan?: Loan | null;
  /** Ability with each foot, 1 to 100. */
  left_foot?: number;
  right_foot?: number;
  /** Comfort in positions other than the natural one, 1 to 100 (75+ = can play there). */
  familiarity?: Partial<Record<Position, number>>;
  traits?: string[];
  reputation?: { home: number; current: number; world: number };
  caps?: number;
  languages?: { name: string; level: number }[];
}

export interface PlayerDetail {
  player: Player;
  age: number;
  club: [Id, string] | null;
  agent: string | null;
  attribute_names: string[];
  kit: [string, string] | null;
  /** Identity, football background, contract extras and looks. */
  background?: Fact[];
}

export interface Fact {
  group: string;
  label: string;
  value: string;
}

// ----- Career (fsw-core career/view.rs, career/mod.rs, matchsim) -----

export type StaffJob = "coach" | "scout" | "physio" | "analyst";

export type PersonSeat =
  | { kind: "staff"; id: Id; job: StaffJob }
  | { kind: "footballer"; id: Id }
  | { kind: "agent"; id: Id }
  | { kind: "journalist"; id: Id };

export interface Seat {
  owner: boolean;
  manager: boolean;
  director?: boolean;
  person?: PersonSeat | null;
}

export interface KitView {
  primary: string;
  secondary: string;
  pattern: KitPattern;
  crest: number;
  code: string;
  details?: KitDetails;
}

export type FixtureKind = "league" | "cup" | "playoff" | "friendly";

export interface FixtureRow {
  id: number;
  date: string;
  competition_id: Id;
  competition: string;
  kind: FixtureKind;
  round_name: string;
  /** Matchweek (league) or round number. */
  round: number;
  home_id: Id;
  home: string;
  home_kit: KitView;
  away_id: Id;
  away: string;
  away_kit: KitView;
  neutral: boolean;
  venue: string;
  home_goals: number | null;
  away_goals: number | null;
  penalties: [number, number] | null;
  extra_time: boolean;
  attendance: number | null;
  away_attendance?: number | null;
  /** 1 or 2 for the legs of a two-legged tie, 0 otherwise. */
  leg: number;
  /** Aggregate after a second leg: home side's, away side's. */
  aggregate: [number, number] | null;
  /** Kick-off time, "15:00". */
  kickoff: string;
  /** False while the league has still to confirm the time (TV picks come about five weeks ahead). */
  kickoff_set: boolean;
}

export interface CareerHeader {
  career_uid?: string;
  date: string;
  weekday: number;
  season: number;
  club_id: Id;
  club: string;
  short_name: string;
  kit: KitView;
  seat: Seat;
  competition_id: Id;
  competition: string;
  position: number | null;
  played: number;
  points: number;
  expected_position: number;
  board_confidence: number;
  balance: number;
  unread: number;
  next_fixture: FixtureRow | null;
  match_today: boolean;
  sacked: boolean;
  window_open: boolean;
  bids_waiting: number;
  editor_used: boolean;
  /** A press conference is waiting (manager seat). */
  press_due: boolean;
  seat_title: string;
  person_name: string | null;
  /** Offers waiting for an answer (footballer and agent seats). */
  decisions: number;
  /** Unread news stories about the club. */
  news_unread: number;
  /** Unread Kickfeed notifications. */
  kickfeed_unread?: number;
  /** Sponsorship offers waiting for the owner. */
  sponsor_offers: number;
  /** Staff proposals waiting for approval on the Staff duties screen. */
  duty_proposals: number;
  /** Decisions of every kind waiting in the inbox. */
  inbox_decisions: number;
  board_alerts: number;
  facility_alerts: number;
  /** Sections the core describes itself (medical centre, job centre and the rest). */
  pages: import("./pages/types").PageInfo[];
  /** A manager between jobs: the career goes on from the job centre. */
  out_of_work: boolean;
  /** True when the manager formally retired and is watching the living world in Spectator Mode. */
  retired_spectator?: boolean;
}

export type Stop =
  | { kind: "match_day"; fixture_id: number }
  | { kind: "intl_match_day"; fixture_id: number }
  | { kind: "season_end"; year: number }
  | { kind: "sacked" }
  | { kind: "week"; date: string };

export interface Advanced {
  stop: Stop;
  header: CareerHeader;
}

export interface Loaded {
  summary: WorldSummary;
  career: CareerHeader | null;
}

export interface PortalBootstrap {
  inbox_view: import("./inbox/types").InboxView;
  news_feed: import("./officeTypes").NewsFeed;
  fixtures: FixtureRow[];
  table: TableView | null;
  finances: FinanceView;
  training: TrainingView;
  opp_report: OppositionReport | null;
}

export interface CareerBootstrap {
  header: CareerHeader;
  agenda: import("./agenda/types").AgendaView | null;
  phone_badge: import("./phone/types").PhoneBadge;
  own_player_ids: Id[];
  talks: TalkSummary[];
  portal: PortalBootstrap | null;
}

export interface TableRowView {
  position: number;
  club_id: Id;
  club: string;
  played: number;
  won: number;
  drawn: number;
  lost: number;
  goals_for: number;
  goals_against: number;
  goal_difference: number;
  points: number;
  form: string;
  zone: "" | "champions" | "promotion" | "playoff" | "relegation";
}

export interface TableView {
  competition_id: Id;
  name: string;
  rows: TableRowView[];
}

export interface CupView {
  competition_id: Id;
  nation: string;
  nation_name: string;
  name: string;
  format: string;
  rounds: { name: string; date: string; fixtures: FixtureRow[] }[];
  winner: string | null;
  winner_id: Id | null;
  user_alive: boolean;
  /** Continental competitions: groups of four, then two-legged knockouts. */
  continental: boolean;
  groups: { name: string; rows: TableRowView[] }[];
  final_venue: string | null;
  /** European competitions: 1 Supereuro, 2 Premieuro, 3 Segundoeuro; 0 otherwise, the other continents' cups included. */
  level: number;
  /** League phase table: zone "champions" 1st-8th, "playoff" 9th-24th, "relegation" out. */
  league: TableRowView[];
  pots: { id: Id; name: string; nation: string }[][];
  user_path: string | null;
  ranking: NationCoefficient[];
  club_ranking?: ClubCoefficient[];
}

export interface NationCoefficient {
  rank: number;
  code: string;
  name: string;
  coefficient: number;
  seasons: number[];
  places: string;
}

export interface ClubCoefficient {
  rank: number;
  club_id: Id;
  name: string;
  nation: string;
  coefficient: number;
  seasons: number[];
  floor_active: boolean;
  pot: number | null;
}

export type Freshness = "fresh" | "tiring" | "jaded";

export type TeamScope = "senior" | "reserve" | "youth";

export interface YouthTeamConfig {
  delegated: boolean;
  mirror_tactic: boolean;
  formation: string;
  mentality: string;
  training_focus: string;
  training_intensity: string;
  attend_next: boolean;
}

export interface SquadRow {
  id: Id;
  name: string;
  number: number | null;
  position: Position;
  other_positions: Position[];
  age: number;
  ability: number;
  potential_hint: string;
  /** Jadedness in words; the number stays hidden. */
  freshness: Freshness;
  condition: number;
  injury_days: number;
  suspended: number;
  yellows: number;
  apps: number;
  goals: number;
  assists: number;
  average_rating: number | null;
  wage: number;
  contract_expires: string | null;
  youth: boolean;
  with_first_team?: boolean;
  squad_role?: TeamScope;
  value: number;
  listed: boolean;
  loan_listed: boolean;
  loan_from: string | null;
  loaned_to: string | null;
  release_clause: number | null;
  leaving: boolean;
  /** Formatted return date when the player is currently away on granted leave. */
  on_leave_until?: string | null;
}

export type Focus = "mixed" | "left" | "centre" | "right" | "flanks";
export type CrossStyle = "mixed" | "floated" | "whipped" | "low";
export type Patience = "standard" | "early_crosses" | "work_into_box";
export type Amount = "standard" | "less" | "more";
export type Reception = "balanced" | "feet" | "space";
export type SupportRuns = "balanced" | "overlap_left" | "overlap_right" | "overlap_both" | "underlap_left" | "underlap_right" | "underlap_both";
export type BuildUp = "balanced" | "play_through" | "bypass";
export type OnLoss = "balanced" | "counter_press" | "regroup";
export type OnWin = "balanced" | "counter" | "hold_shape";
export type Distribution = "mixed" | "short" | "long" | "quick_throw" | "target_man";
export type GkTarget = "any" | "centre_backs" | "full_backs" | "flanks" | "playmaker" | "target_forward" | "over_defence";
export type GkSpeed = "balanced" | "slow_down" | "quickly";
export type Trap = "none" | "inside" | "outside";
export type Tackling = "normal" | "stay_on_feet" | "get_stuck_in";
export type LineBehaviour = "balanced" | "step_up" | "drop_off";
export type CrossEngagement = "balanced" | "stop" | "invite";

export interface Instructions {
  mentality: number;
  line_height: number;
  pressing: number;
  tempo: number;
  width: number;
  directness: number;
  focus: Focus;
  reception: Reception;
  dribbling: Amount;
  support_runs: SupportRuns;
  patience: Patience;
  shots: Amount;
  cross_style: CrossStyle;
  creative_freedom: number;
  time_wasting: boolean;
  build_up: BuildUp;
  distribution: Distribution;
  gk_target: GkTarget;
  gk_speed: GkSpeed;
  on_loss: OnLoss;
  on_win: OnWin;
  engagement: number;
  line_behaviour: LineBehaviour;
  trap: Trap;
  tackling: Tackling;
  cross_engagement: CrossEngagement;
  prevent_short_gk: boolean;
  tight_marking: boolean;
  advanced: Advanced;
  /** Separate setups for build-up, progression and the final third (unset values follow the main ones). */
  phases?: PhasePlans;
}

export type AttackPhase = "build_up" | "progression" | "final_third";

export interface PhaseSetup {
  mentality?: number | null;
  tempo?: number | null;
  width?: number | null;
  directness?: number | null;
  creative_freedom?: number | null;
  dribbling?: Amount | null;
  reception?: Reception | null;
  shots?: Amount | null;
}

export interface PhasePlans {
  build_up: PhaseSetup;
  progression: PhaseSetup;
  final_third: PhaseSetup;
}

/** Painted zones: cells of a 6 x 5 grid in our frame (x towards their goal), cell = row * 6 + column. */
export interface Painted {
  press: number[];
  protect: number[];
}

export interface RoleTweaks {
  advance: number;
  width: number;
  runs: number;
  roam: number;
  risk: number;
  press: number;
  shoot: number;
  dribble: number;
}

export interface CustomRole {
  id: string;
  name: string;
  base: TacticalRole;
  tweaks: RoleTweaks;
  note: string;
  legend?: string | null;
}

export type RunWhen = "always" | "ball_on_side" | "final_third" | "counter";

export interface CustomRun {
  x: number;
  y: number;
  when: RunWhen;
}

export type PlayerOrder =
  | { kind: "man_mark"; target: Id }
  | { kind: "close_down"; target: Id }
  | { kind: "provoke"; target: Id }
  | { kind: "rough_up"; target: Id }
  | { kind: "reckless"; target: Id }
  | { kind: "isolate"; target: Id }
  | {
      kind:
        | "shoot_on_sight"
        | "hold_position"
        | "get_forward"
        | "stay_back"
        | "press_more"
        | "tackle_harder"
        | "ease_off"
        | "keep_it_simple"
        | "take_them_on"
        | "draw_fouls"
        | "time_waste"
        | "switch_wings"
        | "push_hard"
        | "conserve_energy"
        | "clear";
    };

export interface FamiliarityAreas {
  shape: number;
  pressing: number;
  passing: number;
  set_pieces: number;
}

export type Overload = "none" | "left" | "centre" | "right";
export type PostFocus = "any" | "near_post" | "far_post";
export type PressZone = "everywhere" | "wide" | "central";
export type MarkingScheme = "mixed" | "zonal" | "man";
export type DefendZone = "balanced" | "centre" | "flanks" | "box";
/** How the team plays the ball in its own penalty area. */
export type OwnBox = "balanced" | "play_out" | "clear";

/** Detailed team instructions; the defaults change nothing. */
export interface Advanced {
  switch_play: Amount;
  half_spaces: boolean;
  third_man_runs: boolean;
  overload: Overload;
  cutbacks: boolean;
  late_runs: boolean;
  box_presence: Amount;
  post_focus: PostFocus;
  play_for_set_pieces: boolean;
  waste_level: Amount;
  keeper_in_build_up: boolean;
  drop_midfielder: boolean;
  compactness: number;
  vertical_compactness: number;
  defensive_width: number;
  /** Players kept behind the ball in possession; 0 = players decide. */
  rest_defence: number;
  press_zone: PressZone;
  trigger_back_pass: boolean;
  trigger_touchline: boolean;
  trigger_poor_touch: boolean;
  trigger_sideways?: boolean;
  trigger_full_back?: boolean;
  partnerships?: Partnership[];
  /** Seconds of counter-pressing; 0 = the team's usual. */
  counter_press_secs: number;
  marking: MarkingScheme;
  double_wide: boolean;
  track_runners: boolean;
  defend_zone: DefendZone;
  painted?: Painted;
  /** How aggressively players spend short-burst energy ("less" = Conserve, "standard" = Auto, "more" = Push hard). */
  energy_effort?: Amount;
  /** In your own box: play it out, clear it, or let the players judge. */
  own_box?: OwnBox;
}

export type ScoreState = "any" | "winning" | "drawing" | "losing" | "winning_by2" | "losing_by2" | "not_winning" | "not_losing";
export type MenState = "any" | "fewer_men" | "more_men";
export type PlanPreset = "none" | "protect_lead" | "chase_goal" | "ten_men" | "opponent_ten_men" | "extra_time" | "keep_ball" | "sit_deep" | "press_high";

export interface PlanWhen {
  from_minute: number;
  to_minute: number;
  score: ScoreState;
  men: MenState;
  tired_below: number;
  weather: string;
  opponent_formation: string;
}

export interface PlanAction {
  preset: PlanPreset;
  mentality: number | null;
  formation: string | null;
  /** Plan B / Plan C: switch to this saved tactic. */
  tactic?: string | null;
}

export type PartnerKind = "one_two" | "switch_flanks" | "drop_and_run" | "overlap" | "cover_pair";

export interface Partnership {
  a: number;
  b: number;
  kind: PartnerKind;
}

export interface ChemistryLink {
  a: number;
  b: number;
  good: boolean;
  text: string;
}

export interface Objection {
  slot: number;
  player: Id;
  name: string;
  refuse: string;
  instruction: string;
  why: string;
  trust: number;
  follows: boolean;
}

export interface FitCandidate {
  id: Id;
  name: string;
  position: Position;
  fit: number;
  familiarity: number;
  likes: boolean;
  dislikes: boolean;
  available: boolean;
}

export interface SlotFit {
  slot: number;
  role: TacticalRole;
  oop_role: TacticalRole;
  current: FitCandidate | null;
  best: FitCandidate[];
  warning: string | null;
}

export interface PlanRule {
  name: string;
  when: PlanWhen;
  then: PlanAction;
  revert: boolean;
}

export interface PlannedSub {
  minute: number;
  off: Id | null;
  on: Id | null;
  score: ScoreState;
}

export interface MatchPlan {
  rules: PlanRule[];
  subs: PlannedSub[];
  delegate: boolean;
  /** Switched off: kept, but not used in matches. */
  off?: boolean;
}

export type TacticalRole = string;
export type RolePhase = "both" | "in_possession" | "out_of_possession";
export type IpDuty = "defend" | "support" | "attack" | "automatic";
export type OopDuty = "defend" | "stopper" | "cover" | "support" | "attack";
export type DribbleDirection = "standard" | "cut_inside" | "run_wide";
export type CrossFrom = "standard" | "byline" | "deep";
export type CrossTarget = "any" | "near_post" | "centre" | "far_post" | "target_forward";
export type AttackSpace = "auto" | "half_space" | "wide" | "box";

export interface MoveZone {
  x0: number;
  x1: number;
  y0: number;
  y1: number;
}

export interface PlayerInstructions {
  shooting: number;
  dribbling: number;
  passing: number;
  crossing: number;
  forward_runs: number;
  width: number;
  channels: boolean;
  hold_position: boolean;
  roam: boolean;
  dribble_direction: DribbleDirection;
  hold_up: boolean;
  cross_from: CrossFrom;
  cross_target: CrossTarget;
  pressing: number;
  tackling: number;
  mark_tightly: boolean;
  mark_position: Position | null;
  mark_player: Id | null;
  stay_back: boolean;
  attack_space: AttackSpace;
  through_balls: number;
  cutbacks: boolean;
  weak_side: boolean;
  third_man: boolean;
  stay_forward: boolean;
  drop_deeper: boolean;
  press_player: Id | null;
  protect: number | null;
  shadow_playmaker: boolean;
  cover_full_back: boolean;
  zone: MoveZone | null;
  /** A run drawn on the board. */
  run?: CustomRun | null;
  /** Energy effort lean: -1 conserve, 0 auto, 1 push hard. */
  effort?: number;
}

export interface SlotPlan {
  role: TacticalRole;
  oop_role: TacticalRole | null;
  /** Phase-specific in-possession duty (Defend / Support / Attack / Automatic). */
  ip_duty?: IpDuty | null;
  /** Targeted out-of-possession duty (CB: Defend / Stopper / Cover; Sweeper Keeper: Defend / Support / Attack). */
  oop_duty?: OopDuty | null;
  instructions: PlayerInstructions;
  /** A custom or legend role on top of `role` (its base). */
  custom?: CustomRole | null;
}

export interface SetPieceTakers {
  captain: Id | null;
  penalties: Id | null;
  free_kicks: Id | null;
  corners: Id | null;
  corners_left: Id | null;
  corners_right: Id | null;
  free_kicks_left: Id | null;
  free_kicks_right: Id | null;
  free_kicks_indirect: Id | null;
  throws_left: Id | null;
  throws_right: Id | null;
  long_throws: Id | null;
  penalty_order: Id[];
}

export type Delivery = "mixed" | "near_post" | "centre" | "far_post" | "short";
export type Marking = "mixed" | "zonal" | "man";
export type FreeKickChoice = "auto" | "shoot" | "cross" | "short";
export type ThrowStyle = "auto" | "short" | "long";
export type Task = "auto" | "target" | "near_post" | "far_post" | "blocker" | "edge_of_box" | "stay_back" | "short_option" | "decoy";
export type RoutineKind = "corner" | "free_kick" | "throw_in";

export interface Job {
  slot: number;
  task: Task;
  x: number;
  y: number;
}

export interface Routine {
  name: string;
  kind: RoutineKind;
  delivery: Delivery;
  choice: FreeKickChoice;
  throw: ThrowStyle;
  jobs: Job[];
}

export interface SetPieces {
  routines: Routine[];
  corner_left: number | null;
  corner_right: number | null;
  free_kick_left: number | null;
  free_kick_right: number | null;
  throw_left: number | null;
  throw_right: number | null;
  corner_marking: Marking;
  corner_forwards: number;
  free_kick_marking: Marking;
  defensive_throws: ThrowStyle;
  /** Players in the wall; 0 = the keeper decides. */
  wall: number;
  /** Who marks whom at set pieces: our slot and their player. */
  assignments: { slot: number; player: Id }[];
}

export type ShowFoot = "default" | "left" | "right" | "weaker";

export interface OppInstruction {
  player: Id | null;
  position: Position | null;
  tight: boolean;
  press: number;
  tackle: number;
  show: ShowFoot;
}

export interface RoleEntry {
  role: TacticalRole;
  name: string;
  description: string;
  phase: RolePhase;
  key: string[];
  allows: string[];
  /** What you will see the player do, in plain words. */
  movement: string;
  /** Board arrows: [forward, outward, "ball" | "def"] in pitch fractions. */
  arrows: [number, number, "ball" | "def"][];
  /** Built-in role tendencies per instruction key ("-1"/"0"/"1" or enum name). */
  defaults?: Record<string, string>;
  /** Allowed in-possession duties for this role. */
  ip_duties?: IpDuty[];
  /** Default in-possession duty for this role (neutral baseline). */
  default_ip_duty?: IpDuty | null;
  /** Targeted out-of-possession duties (CB: Defend/Stopper/Cover; Sweeper Keeper: Defend/Support/Attack). */
  oop_duties?: OopDuty[];
  /** Default out-of-possession duty when oop_duties is non-empty. */
  default_oop_duty?: OopDuty | null;
  positions: Position[];
}

export interface Preset {
  name: string;
  description: string;
  instructions: Instructions;
}

export interface Style {
  name: string;
  description: string;
  tactic: Tactic;
}

export interface Catalogue {
  roles: RoleEntry[];
  defaults: [Position, TacticalRole][];
  presets: Preset[];
  styles: Style[];
  mentalities: [string, number][];
  formations: string[];
  shapes: [string, Position[]][];
  layouts: [string, Slot[]][];
  max_saved: number;
}

export interface Slot {
  position: Position;
  x: number;
  y: number;
}

export interface PersonalizedPlan {
  player: Id;
  position: Position;
  plan: SlotPlan;
}

export interface Tactic {
  formation: string;
  instructions: Instructions;
  lineup: (Id | null)[];
  bench: Id[];
  auto_select: boolean;
  plans: SlotPlan[];
  personalized?: PersonalizedPlan[];
  takers: SetPieceTakers;
  shape: Slot[];
  oop_formation: string | null;
  oop_shape: Slot[];
  set_pieces: SetPieces;
  opposition: OppInstruction[];
  style: string | null;
  match_plan: MatchPlan;
}

export interface OpponentPlayer {
  id: Id;
  name: string;
  position: Position;
  ability: number;
  foot: "left" | "right" | "both";
}

export interface TacticalRoleStat {
  role: TacticalRole;
  apps: number;
  goals: number;
  assists: number;
  avg_rating: number;
}

export interface TacticalPlayerProfile {
  attributes: Record<string, number>;
  foot: "left" | "right" | "both";
  left_foot: number;
  right_foot: number;
  traits: string[];
  appearance: {
    skin_tone: number;
    hair_style: string;
    hair_colour: string;
    build: string;
    face_seed?: number;
  };
  role_stats: TacticalRoleStat[];
}

export interface TacticView {
  tactic: Tactic;
  role_ratings: Record<Id, Record<TacticalRole, number>>;
  formations: string[];
  slots: Slot[];
  oop_slots: Slot[];
  lineup: (Id | null)[];
  bench: Id[];
  editable: boolean;
  familiarity: number;
  role_familiarity: ([number, number] | null)[];
  saved: string[];
  opponent: { club_id: Id; name: string; formation: string; players: OpponentPlayer[] } | null;
  chemistry: ChemistryLink[];
  objections: Objection[];
  fit: SlotFit[];
  likes: Record<Id, TacticalRole[]>;
  dislikes: Record<Id, TacticalRole[]>;
  /** Familiarity by part of the tactic, 0 to 100. */
  areas?: FamiliarityAreas;
  /** The club's own roles and the legend roles. */
  custom_roles?: CustomRole[];
  /** Tactical profiles (attributes, traits, foot, look, role stats) for squad players. */
  player_profiles?: Record<Id, TacticalPlayerProfile>;
}

// ---------------------------------------------------------------- tactics pack

export interface MatchupDot {
  id: Id;
  name: string;
  number: number;
  position: Position;
  x: number;
  y: number;
}

export interface ZoneCount {
  third: number;
  lane: number;
  us: number;
  them: number;
}

export interface Duel {
  ours: Id;
  our_name: string;
  theirs: Id;
  their_name: string;
  area: string;
  contest: string;
  edge: number;
  text: string;
}

export interface CounterChange {
  key: string;
  label: string;
  why: string;
}

export interface MatchupPreview {
  club: Id;
  club_name: string;
  formation: string;
  their_formation: string;
  attack_us: MatchupDot[];
  attack_them: MatchupDot[];
  attack_zones: ZoneCount[];
  defend_us: MatchupDot[];
  defend_them: MatchupDot[];
  defend_zones: ZoneCount[];
  duels: Duel[];
  notes: string[];
  counter: CounterChange[];
  memory: string | null;
}

export interface CodePeek {
  kind: "tactic" | "role";
  name: string;
  summary: string;
}

export interface WorkshopEntry {
  id: string;
  kind: "tactic" | "role";
  name: string;
  description: string;
  tags: string[];
  code: string;
  saved: string;
  builtin: boolean;
}

export interface MatchClip {
  label: string;
  minute: number;
  us: boolean;
  shot: boolean;
  frames: number[];
  key_frame: number;
}

export interface MatchClips {
  fps: number;
  frame_len: number;
  pitch_length: number;
  pitch_width: number;
  home: boolean;
  home_colour: string;
  away_colour: string;
  slot_ids?: Id[];
  clips: MatchClip[];
}

export interface Ledger {
  gate: number;
  tv: number;
  commercial: number;
  /** Sponsorship deals and their bonuses. */
  sponsorship: number;
  prize: number;
  owner_funding: number;
  player_wages: number;
  staff_wages: number;
  transfers_in: number;
  transfers_out: number;
  fees_and_bonuses: number;
  /** Youth academy building work and running costs. */
  academy: number;
  /** Scouting trips and recruitment expenses. */
  scouting?: number;
  facilities: number;
  /** Bank loan interest, early-payoff fees, and overdraft interest. */
  loans?: number;
  /** Bank loan principal repaid (cash flow only; excluded from operating net). */
  loan_principal?: number;
  /** Financial rules (FFP/PSR) fines. */
  ffp_fines?: number;
  /** Fines the club took from its own players. */
  fines: number;
  /** Corporation tax paid on the season's profit. */
  tax: number;
}

export interface ManagerOption {
  id: Id;
  name: string;
  reputation: number;
  formation: string;
  style: string;
  age: number;
}

export interface FinanceView {
  balance: number;
  wage_budget_weekly: number;
  transfer_budget: number;
  player_wages_weekly: number;
  staff_wages_weekly: number;
  commercial_wages_weekly?: number;
  ticket_price: number;
  normal_ticket_price: number;
  stadium: string;
  capacity: number;
  owner_name: string;
  owner_wealth: number;
  season: Ledger;
  last_season: Ledger | null;
  manager: ManagerOption | null;
  available_managers: ManagerOption[];
  board_confidence: number;
  expected_position: number;
}

export interface Message {
  id: number;
  date: string;
  from: string;
  subject: string;
  body: string;
  read: boolean;
  flagged: boolean;
  archived: boolean;
}

export interface HistoryView {
  year: number;
  competition: string;
  position: number;
  champions: [string, string][];
  cup_winners: [string, string][];
}

export interface MatchPlayer {
  traits?: string[];
  left_foot?: number;
  right_foot?: number;
  id: Id;
  name: string;
  number: number;
  natural_position: Position;
  attributes: Record<string, number>;
  condition: number;
  injury_proneness: number;
  height_cm: number;
}

export interface SheetKit {
  pattern: KitPattern | null;
  shorts: string;
  socks: string;
  keeper_primary: string;
  keeper_secondary: string;
  crest: number;
  details?: KitDetails;
  keeper?: Kit;
}

export interface TeamSheet {
  club_id: Id;
  name: string;
  short_name: string;
  kit_primary: string;
  kit_secondary: string;
  /** The rest of today's kit (pattern, shorts, socks, crest, goalkeeper
   * kit). Missing on older sheets; empty strings mean "derive it". */
  kit?: SheetKit;
  formation: string;
  instructions: Instructions;
  slots: Slot[];
  starters: MatchPlayer[];
  bench: MatchPlayer[];
  plans: SlotPlan[];
  takers: SetPieceTakers;
  match_plan?: MatchPlan;
  manager_name?: string;
  captain_id?: Id;
  changes_in?: string[];
  changes_out?: string[];
}

export type EventKind =
  | { type: "kickoff" }
  | {
      type: "goal";
      scorer: Id;
      assist: Id | null;
      penalty: boolean;
      own_goal: boolean;
    }
  | { type: "shot"; player: Id; on_target: boolean; xg: number }
  | { type: "save"; keeper: Id }
  | { type: "yellow"; player: Id }
  | { type: "red"; player: Id }
  | { type: "injury"; player: Id }
  | { type: "substitution"; off: Id; on: Id }
  | { type: "half_time" }
  | { type: "full_time" }
  | { type: "extra_time" }
  | { type: "penalties"; home: number; away: number };

export interface MatchEvent {
  minute: number;
  stoppage: number;
  team: number;
  frame: number;
  kind: EventKind;
}

export interface TeamStats {
  possession: number;
  shots: number;
  on_target: number;
  xg: number;
  passes: number;
  passes_completed: number;
  tackles: number;
  fouls: number;
  corners: number;
  yellow: number;
  red: number;
}

export interface PlayerMatchStats {
  id: Id;
  team: number;
  minutes: number;
  rating: number;
  goals: number;
  assists: number;
  yellow: number;
  red: boolean;
  injury_days: number | null;
}

export interface MatchMove {
  early_ms?: number;
  /** Ball coordinates in centimetres before the engine resolves contact. */
  contact?: [number, number, number];
  frame: number;
  slot: number;
  kind: "control" | "touch" | "pass" | "cross" | "shot" | "clear" | "throw" | "header" | "jump" | "dive" | "keeper_touch" | "tackle" | "contact" | "keeper_set" | "carry" | "woodwork" | "net" | "bounce";
  control?: "cushion" | "across" | "heavy" | "close" | "sprint" | "roll" | "drag" | "feint" | "shield";
  surface?: "inside" | "outside" | "instep" | "sole" | "toe" | "heel" | "shin" | "thigh" | "chest" | "head" | "glove" | "post" | "bar" | "grass" | "net";
  save?: "set" | "step" | "collapse" | "extension" | "high" | "spread" | "smother" | "catch" | "tip" | "parry" | "punch" | "claim";
  /** Pitch-space angular velocity in radians per second. */
  spin?: [number, number, number];
  left?: boolean;
  direction?: number;
  speed?: number;
  jump?: number;
  opponent?: number;
}

export interface MatchTrack {
  /** Three 47-coordinate centimetre samples ending on each clock frame. */
  fine?: Int16Array;
  frames: Int16Array;
  ball_state?: Uint8Array;
  motion?: Uint8Array;
  condition?: Uint8Array;
  moves?: MatchMove[];
  /** Sparse engine observations [frame, player slot, target slot]. */
  scans?: [number, number, number][];
}

export interface Replay extends MatchTrack {
  fps: number;
  pitch_length: number;
  pitch_width: number;
  frame_len: number;
  slot_players: Id[];
  periods: { frame: number; start_minute: number; length_minutes: number }[];
}

export interface MatchOutcome {
  home_goals: number;
  away_goals: number;
  extra_time: boolean;
  penalties: [number, number] | null;
  events: MatchEvent[];
  stats: [TeamStats, TeamStats];
  players: PlayerMatchStats[];
  replay: Replay | null;
  analysis?: MatchAnalysis | null;
  /** Commentary notes of a recorded match (offsides with their line). */
  notes?: Note[];
}

/** Older match snapshots only carry basic kit and appearance fields. */
export interface MatchLook {
  skin_tone: number;
  hair_style: string;
  hair_colour: string;
  build: string;
  height_cm?: number;
  weight_kg?: number;
  face_seed?: number;
  muscularity?: number;
  body_fat?: number;
  shoulder_width?: number;
  arm_length?: number;
  leg_length?: number;
  torso_length?: number;
  skin_shade?: number;
  freckles?: number;
  age_spots?: number;
  wrinkles?: number;
  blemishes?: number;
  moles?: number;
  greying?: number;
  baldness?: number;
  hair_density?: number;
  beard_greying?: number;
  beard_density?: number;
  cheek_fullness?: number;
  cheekbones?: number;
  brow_thickness?: number;
  lip_fullness?: number;
  ear_size?: number;
  symmetry?: number;
  undertone?: string;
  complexion?: string;
  skin_texture?: string;
  hair_length?: string;
  hair_texture?: string;
  facial_hair?: string;
  beard_colour?: string;
  beard_length?: string;
  moustache?: string;
  sideburns?: string;
  hairline?: string;
  parting?: string;
  eye_colour?: string;
  eye_shape?: string;
  brow_colour?: string;
  brow_shape?: string;
  face_shape?: string;
  jaw?: string;
  chin?: string;
  nose?: string;
  forehead?: string;
  lip_shape?: string;
  posture?: string;
  gait?: string;
  run_style?: string;
  /** Before grey hair or a dye. */
  natural_hair_colour?: string;
  dyed_hair_colour?: string | null;
  hair_accessory?: string | null;
  /** A hex colour. */
  accessory_colour?: string | null;
  highlights?: boolean;
  eyewear?: string;
  frames?: string;
  /** A hex colour. */
  frame_colour?: string;
  scars?: { place: string; size: number }[];
  tattoos?: { place: string; size: number }[];
  // Proportions of the face that somebody set by hand, from 1 to 100. What is missing comes from the face seed.
  face_width?: number;
  jaw_width?: number;
  chin_length?: number;
  chin_depth?: number;
  eye_spacing?: number;
  eye_depth?: number;
  eye_height?: number;
  eye_tilt?: number;
  nose_width?: number;
  nose_length?: number;
  nose_bridge?: number;
  mouth_width?: number;
  mouth_corners?: number;
  outfit?: LookOutfit | null;
}

/** Clothes that were picked for a person. Colours are hex. */
export interface LookOutfit {
  top: "jacket" | "shirt" | "jumper" | "zip" | "hoodie";
  colour: string;
  pattern?: "plain" | "stripes" | "check" | "marl" | "hoops" | null;
  second?: string | null;
  /** The shirt under a suit. */
  under?: string | null;
  tie?: string | null;
  trousers: "wool" | "chino" | "denim";
  trousers_colour: string;
  shoes: string;
}

export type DugoutStaffStation = "assistant" | "physio" | "analyst" | "coach";

export interface DugoutStaff {
  id: Id;
  name: string;
  role: string;
  station: DugoutStaffStation;
  look?: MatchLook;
}

/** A company on a shirt or a board. */
export interface MatchLogo {
  id: number;
  name: string;
  /** Brand colours as #rrggbb, main first. */
  colours: string[];
}

/** What a club wears and shows on the day of a match. */
export interface MatchBrand {
  /** The club's code and own colours, for its drawn crest. */
  code: string;
  primary: string;
  secondary: string;
  maker?: MatchLogo;
  shirt?: MatchLogo;
  sleeve?: MatchLogo;
  training?: MatchLogo;
  naming?: MatchLogo;
  partner?: MatchLogo;
}

/** Optional on matches recorded before the 3D viewer. */
/** Snapshot at kickoff, in today's home/away order. Older recordings omit it. */
export interface MatchdayFacts {
  kind: FixtureKind;
  round: string;
  neutral: boolean;
  knockout: boolean;
  continental: boolean;
  leg: number;
  carried: [number, number];
  reputation: [number, number];
  races: [LeagueRace | null, LeagueRace | null];
  terraces?: [TerraceFacts, TerraceFacts];
}

export interface TerraceFacts {
  loyalty: number;
  passion: number;
  patience: number;
  organised: boolean;
  confidence: number;
  sentiment: number;
  credit: number;
  board_grievance: number;
  players: {
    id: Id;
    name: string;
    favourite: boolean;
    academy_debut: boolean;
    returning: boolean;
    struggling: boolean;
    former: boolean;
    resented: boolean;
  }[];
}

export interface LeagueRace {
  prize: "title" | "promotion" | "playoff" | "survival";
  remaining: number;
  gap: number;
}

export interface MatchVisuals {
  matchday?: MatchdayFacts;
  /** Home and away league nations, absent from older replays. */
  supporter_nations?: [string, string];
  bowl?: import("./facilities/estate/stadium").BowlView;
  capacity: number;
  covered_pct: number;
  surface: "grass" | "hybrid" | "artificial";
  /** Local kick-off time in minutes after midnight. */
  kickoff: number;
  looks: Record<Id, MatchLook>;
  stadium_id?: Id;
  stadium_asset?: string;
  stadium_source_ids?: Record<string, string>;
  /** Absent from older replays. */
  stadium_town?: string;
  bench_staff?: [DugoutStaff[], DugoutStaff[]];
  /** Kit makers and sponsors, home then away. Absent from older replays. */
  brands?: [MatchBrand, MatchBrand];
  /** The clubs are rivals. */
  derby?: boolean;
  /** Players facing a club they used to play for. */
  returning?: Id[];
  /** The day and the place of the match, which give it its daylight. Absent from older replays. */
  date?: string;
  /** Absent too where the game knows no coordinates. `nation` is its code. */
  place?: { nation: string; latitude: number; longitude: number };
  /** Optional lab override: leave undefined or "auto" for natural sun/dusk lighting. */
  floodlights?: "auto" | "on" | "off";
}

export interface StadiumLookup {
  stadium_id?: Id | null;
  stadium_name: string;
  stadium_asset?: string | null;
  stadium_source_ids?: Record<string, string>;
  /** Tells grounds with the same name apart. */
  stadium_town?: string | null;
  world_seed?: number | null;
}

export interface ResolvedStadium {
  source: "studio" | "pack" | "user" | "builtin";
  pack_id?: string | null;
  slug: string;
  base_url: string;
  version: string;
}

export interface StadiumPackInfo {
  id: string;
  name: string;
  version: string;
  priority: number;
  enabled: boolean;
  source: "pack" | "user" | "builtin";
  stadium_count: number;
  slugs: string[];
}

export interface PlayedMatch {
  visuals?: MatchVisuals;
  fixture: {
    id: number;
    date: string;
    round_name: string;
    competition_id: Id;
    result?: { attendance: number; away_attendance?: number } | null;
    neutral: boolean;
  };
  home: TeamSheet;
  away: TeamSheet;
  outcome: MatchOutcome;
  stadium: string;
  weather: string;
  /** Missing on matches played before conditions were kept. */
  conditions?: MatchConditions | null;
}

// ---- Transfer market (career/market.rs)

export type DealKind = "permanent" | "loan" | "free" | "pre_contract";
export type Role = "star" | "key" | "regular" | "rotation" | "backup" | "prospect";
export type Answer = "accept" | "reject" | "counter";
export type Stage =
  | "club_talks"
  | "awaiting_user"
  | "personal_terms"
  | "agreed"
  | "done"
  | "collapsed";

export interface Offer {
  fee: number;
  installments: number;
  sell_on_pct: number;
  buy_back_fee?: number | null;
  loan_until: string | null;
  loan_wage_pct: number;
  option_to_buy: number | null;
  mandatory_buy?: number | null;
  /** Loans: whether he may face his parent club (unset: barred in every competition). */
  vs_parent?: ParentClause | null;
  /** Loans: a fee per match that lifts that ban (unset: a plain ban). */
  vs_parent_fee?: number | null;
}

export type ParentClause = "may_play" | "barred_all" | "barred_league" | "barred_cups";

export interface Terms {
  wage_weekly: number;
  years: number;
  signing_bonus: number;
  release_clause: number | null;
  relegation_release?: number | null;
  appearance_bonus?: number;
  goal_bonus?: number;
  role: Role;
}

export interface MarketPlayer {
  id: Id;
  name: string;
  age: number;
  position: Position;
  club_id: Id | null;
  club: string;
  tier: number | null;
  ability_lo: number;
  ability_hi: number;
  potential: [number, number] | null;
  value: number;
  wage: number;
  contract_expires: string | null;
  listed: boolean;
  loan_listed: boolean;
  on_loan: boolean;
  shortlisted: boolean;
}

export interface Deal {
  id: number;
  player_id: Id;
  player_name: string;
  from: Id | null;
  to: Id;
  kind: DealKind;
  offer: Offer;
  counter: Offer | null;
  demand: Terms | null;
  terms: Terms | null;
  agent_fee: number;
  stage: Stage;
  rounds: number;
  terms_rounds: number;
  created: string;
  updated: string;
  completes: string | null;
  note: string;
  from_name: string;
  to_name: string;
  incoming: boolean;
  /** True when an incoming single-instalment permanent bid meets a release or buy-back clause. */
  binding?: boolean;
  player: MarketPlayer | null;
}

export interface NewsItem {
  date: string;
  player_id: Id;
  player_name: string;
  from: Id | null;
  to: Id | null;
  kind: DealKind;
  fee: number;
  text: string;
  from_name: string;
  to_name: string;
}

export interface MarketView {
  window_open: boolean;
  window_closes: string | null;
  window_opens: string;
  transfer_budget: number;
  wage_budget: number;
  wage_room: number;
  can_trade: boolean;
  inflation: number;
  deals: Deal[];
  news: NewsItem[];
  installments_owed: number;
  installments_due_to_us: number;
}

export interface Search {
  name?: string | null;
  position?: Position | null;
  min_age?: number | null;
  max_age?: number | null;
  max_value?: number | null;
  tier?: number | null;
  min_ability?: number | null;
  free_agents: boolean;
  listed_only: boolean;
  shortlist: boolean;
}

export interface Enquiry {
  player_id: Id;
  available: boolean;
  reason: string;
  asking_price: number;
  release_clause: number | null;
  loan_available: boolean;
  kind: DealKind;
  interested: boolean;
  interest_note: string;
  expected_wage: number;
  window_open: boolean;
  window_note: string;
  /** A pre-contract target you can also buy now for a fee while the window is open: what his club asks. */
  fee_now: number | null;
}

export interface Loan {
  parent_id: Id;
  until: string;
  wage_pct: number;
  option_to_buy: number | null;
}

export interface TacticalFit {
  formation: string;
  best_role: string;
  fit_score: number;
  in_formation: boolean;
  dislikes_role: boolean;
}

export interface SquadFit {
  same_pos_count: number;
  best_ability: number | null;
  highest_wage: number;
}

export interface ClubRepInfo {
  club_id: Id;
  name: string;
  role: string;
}

export interface ConsultStaff {
  id: Id;
  name: string;
  role: string;
  whereabouts: string | null;
}

export interface Prospect {
  player: MarketPlayer;
  enquiry: Enquiry | null;
  enquiry_error: string | null;
  scout_ready: string | null;
  /** One of your own players you may open contract talks with. */
  can_renew: boolean;
  /** Why he will not talk about a new contract now. */
  renew_blocker: string | null;
  own: boolean;
  loan: Loan | null;
  transfer_budget?: number;
  wage_room?: number;
  has_permission?: boolean;
  club_rep?: ClubRepInfo | null;
  consult_staff?: ConsultStaff[];
  tactical_fit?: TacticalFit | null;
  squad_fit?: SquadFit;
  fee_adj_pct?: number;
  interest_boost?: number;
}

// ---- Database editor (editor.rs)

export type Table =
  | "clubs"
  | "players"
  | "staff"
  | "stadiums"
  | "competitions"
  | "owners"
  | "referees"
  | "agents"
  | "agencies"
  | "media_outlets"
  | "journalists"
  | "nations"
  | "regions"
  | "cities"
  | "associations";

export type Cell =
  | string
  | number
  | boolean
  | null
  | unknown[]
  | Record<string, unknown>;

export interface Grid {
  table: Table;
  columns: string[];
  total: number;
  rows: Cell[][];
}

export interface EditResult {
  record: Record<string, unknown> | null;
  warnings: string[];
}

export interface EditorInfo {
  tables: [Table, number][];
  edited: boolean;
  in_career: boolean;
  problems: string[];
}

export interface CsvImport {
  updated: number;
  unchanged: number;
  errors: string[];
}

export type MergeMode = "replace" | "merge" | "add_only";

export interface MergeReport {
  added: [Table, number][];
  updated: [Table, number][];
  skipped: [Table, number][];
  problems: string[];
}

export interface Issue {
  severity: "error" | "warning";
  table: Table | null;
  message: string;
}

export interface PackImport {
  summary: WorldSummary;
  warnings: string[];
}

// ------------------------------------------------------------- AI and talk

export type AiMode = "off" | "local" | "api";

export type AiIntensity = "low" | "normal" | "rich";

export type AiStage = "career" | "live" | "replay";
export type AiProfile = "auto" | "compact" | "balanced" | "custom";
export interface AiAllocation {
  stage: AiStage;
  profile: AiProfile;
  mode: AiMode;
  model: string | null;
  context: number;
  slots: number;
  gpu_layers: number;
  quality: "low" | "medium" | "high" | "manual";
}
export interface AiResources {
  allocation: AiAllocation;
  loaded: string | null;
  pending: number;
  free_ram_mib: number | null;
  free_vram_mib: number | null;
  timings: { requests: number; failures: number; cached: number; last_ms: number; tokens_per_sec: number | null };
}
export interface AiConfig {
  profile?: AiProfile;
  match_model?: string | null;
  match_device?: "auto" | "cpu" | "gpu";
  mode: AiMode;
  /** How much the model is used: low, normal or rich. */
  intensity?: AiIntensity;
  wizard_done: boolean;
  local_model: string | null;
  gpu_layers: number;
  threads?: number | null;
  context: number;
  provider: string;
  base_url: string | null;
  quick_model: string;
  big_model: string;
  session_cap: number | null;
  season_cap: number | null;
  timeout_secs: number;
  advanced: AiAdvanced;
  /** Rest the AI while a picture draws on this PC (on by default). */
  rest_while_drawing: boolean;
  /** Requests answered at once (the built-in engine's batch size). */
  parallel?: number;
  /** A small local model for short posts and reactions (null: the main model). */
  small_model?: string | null;
  /** Background words use written templates when the AI is busy or the PC is weak. */
  templates_when_busy?: boolean;
}

export interface AiAdvanced {
  thinking: boolean;
  effort: string;
  max_reply_tokens: number | null;
  temperature: number | null;
  top_p: number | null;
  system_prompt: string;
  history_turns: number | null;
  cache: boolean;
  kv_quant?: boolean;
}

export interface LocalModel {
  id: string;
  name: string;
  licence: string;
  params_b: number;
  file: string;
  url: string;
  size_gb: number;
  min_vram_gb: number;
  cpu_ram_gb: number | null;
}

export interface Provider {
  id: string;
  name: string;
  kind: "anthropic" | "openai";
  base_url: string;
  signup_url: string;
  quick_model: string;
  big_model: string;
  prices: Record<string, [number, number]>;
  needs_key: boolean;
}

export interface AiCatalogue {
  version: number;
  note: string;
  models: LocalModel[];
  providers: Provider[];
}

export interface Hardware {
  os: string;
  arch: string;
  ram_gb: number;
  gpu: string | null;
  vram_gb: number | null;
  unified: boolean;
}

export interface LocalStatus {
  server_installed: boolean;
  models: [string, boolean][];
  running: boolean;
  port: number | null;
  model: string | null;
}

export interface Meter {
  session_in: number;
  session_out: number;
  season: number;
  season_in: number;
  season_out: number;
  calls: number;
  cache_hits: number;
  failures: number;
  session_cost: number;
  season_cost: number;
  last_error: string | null;
}

export interface AiSettings {
  config: AiConfig;
  catalogue: AiCatalogue;
  hardware: Hardware;
  recommended: string | null;
  local: LocalStatus;
  keys: [string, string][];
  meter: Meter;
  season_cost: number | null;
  resolved_profile?: AiProfile;
}

export interface AiProgress {
  label: string;
  done: number;
  total: number | null;
}

export interface AiTest {
  text: string;
  model: string;
  millis: number;
  tokens_per_sec?: number | null;
}

export type Who =
  | { kind: "user" }
  | { kind: "player"; id: Id }
  | { kind: "staff"; id: Id }
  | { kind: "owner"; id: Id }
  | { kind: "agent"; id: Id }
  | { kind: "journalist"; id: Id }
  | { kind: "referee"; id: Id }
  | { kind: "guardian"; id: Id };

export type TalkKind =
  | { kind: "press"; fixture: number | null }
  | { kind: "agent"; player: Id }
  | { kind: "player"; player: Id }
  | { kind: "staff"; staff: Id }
  | { kind: "owner"; owner: Id }
  | { kind: "team" }
  | { kind: "guardian"; player: Id }
  | { kind: "club_rep"; player: Id; club: Id };

export type Approach =
  | "promise_minutes"
  | "praise"
  | "criticise"
  | "ask_future"
  | "reassure"
  | "sell_project"
  | "hardball"
  | "ask_interest"
  | "flatter"
  | "calm"
  | "confident"
  | "back_players"
  | "blame_players"
  | "deflect"
  | "ask_report"
  | "scout_request"
  | "challenge_rating"
  | "discuss_tactics"
  | "ask_budget"
  | "ask_support"
  | "motivate"
  | "demand"
  | "humour"
  | "mind_games"
  | "abuse"
  | "other"
  | "goodbye";

export interface ScreenCue {
  target: string;
  label: string;
  reason?: string | null;
  auto?: boolean;
}

export interface OfferDraft {
  loan: boolean;
  fee: number;
  installments: number;
  sell_on_pct: number;
  buy_back_fee?: number | null;
  loan_wage_pct: number;
  option_to_buy?: number | null;
  mandatory_buy?: number | null;
}

export interface SuggestedOffer {
  player_id: Id;
  loan: boolean;
  fee: number;
  installments: number;
  sell_on_pct: number;
  buy_back_fee?: number | null;
  loan_wage_pct: number;
  option_to_buy?: number | null;
  label?: string | null;
}

export interface SuggestedTactic {
  formation?: string | null;
  style?: string | null;
  mentality?: number | null;
  pressing?: number | null;
  line_height?: number | null;
  label?: string | null;
}

export interface FilmMomentRef {
  fixture_id?: number | null;
  minute: number;
  actor_id?: Id | null;
  target_id?: Id | null;
  label?: string | null;
  summary?: string | null;
}

export interface CoachingImprint {
  target?: Id | null;
  pass_bias: number;
  shot_bias: number;
  hesitation: number;
  track_bias: number;
  matches_left: number;
  label: string;
  source_fixture?: number | null;
}

export interface TapeHighlight {
  fixture_id: number;
  minute: number;
  second: number;
  category: "missed_pass" | "wasteful_shot" | "off_ball_lapse" | "standout_play" | string;
  verdict_tag: string;
  actor_id: Id;
  actor_name: string;
  target_id?: Id | null;
  target_name?: string | null;
  title: string;
  detail: string;
  starter_question: string;
  severity: number;
  can_mediate: boolean;
  actor_pos?: [number, number] | null;
  target_pos?: [number, number] | null;
  open_space_m?: number | null;
  action_kind?: string | null;
  frame?: number | null;
  staff_role?: string | null;
  staff_name?: string | null;
}

export interface SlotPlayerInfo {
  slot: number;
  id: Id;
  name: string;
  number: number;
  us: boolean;
}

export interface PlayerImprintView {
  player_id: Id;
  player_name: string;
  imprints: CoachingImprint[];
}

export interface MatchFilmView {
  fixture_id: number;
  opponent: string;
  score: string;
  has_film_data: boolean;
  manager_credibility: number;
  credibility_label: string;
  highlights: TapeHighlight[];
  slot_players: SlotPlayerInfo[];
  active_imprints: PlayerImprintView[];
}

export interface ScreenContext {
  screen: string;
  player_id?: Id | null;
  club_id?: Id | null;
  compare_a?: Id | null;
  compare_b?: Id | null;
  prospect_id?: Id | null;
  offer_draft?: OfferDraft | null;
  user_showing?: boolean;
  film_moment?: FilmMomentRef | null;
  focused_slot?: number | null;
}

export interface Turn {
  user: boolean;
  text: string;
  tone: string | null;
  by_ai: boolean;
  note: string | null;
  /** Who said it, in a meeting with several people (and stamped on 1-on-1 NPC turns). */
  speaker: string | null;
  /** Immutable speaker identity so room target switches never mutate earlier avatars/labels. */
  speaker_who?: Who | null;
  /** Who the manager was addressing in a multi-person room (shown on user bubble). */
  addressed_to?: string | null;
  /** How they took it, -2 (angry) to 2 (delighted), for the mood ring. */
  mood?: number | null;
  /** Compact stat-shift pills (e.g. ["Morale", -2], ["Respect", 1]) rendered below the bubble. */
  deltas?: [string, number][];
  /** Short micro-reasons parallel to `deltas` explaining why each shift occurred. */
  delta_reasons?: string[];
  /** Earlier quote being called back by a reporter in a press conference. */
  quote?: string | null;
  /** Optional screen, player profile, or comparison pulled up during this turn. */
  show?: ScreenCue | null;
  /** Optional transfer or loan offer proposed in chat (clickable "Load into Offer Form"). */
  suggested_offer?: SuggestedOffer | null;
  /** Optional tactical tweak proposed by own-club staff (clickable "Apply tactic"). */
  suggested_tactic?: SuggestedTactic | null;
}

/** Someone in a meeting. */
export interface RoomMember {
  who: Who;
  name: string;
  role: string;
  patience: number;
  patience_max: number;
  left: boolean;
  /** Exchanges since their patience ran out. */
  strain: number;
  /** "wants to wrap up", "sulking", "stormed out"... */
  state: string | null;
  /** Reactive tension (-5 warm to +5 strained). */
  tension?: number;
}

export interface ConversationMeter {
  mode: "reception" | "deal" | "working" | "room" | "micro" | string;
  label: string;
  state: string;
  tone: "good" | "neutral" | "warn" | "bad" | string;
  fill_pct: number | null;
  tip: string;
}

export interface PromiseBadge {
  text: string;
  due_label: string | null;
  overdue: boolean;
}

export interface StandingCard {
  who_name: string;
  trust_label: string;
  respect_label: string;
  regard: string | null;
  promises: PromiseBadge[];
  memories: string[];
  tells: string[];
}

export interface DealPriority {
  label: string;
  status: "addressed" | "open" | "concern" | string;
  detail: string;
}

export interface BringInCandidate {
  who: Who;
  name: string;
  role: string;
  group: string;
}

export interface QuickWordPreset {
  id: string;
  label: string;
  text: string;
}

export interface QuickWordReply {
  who: Who;
  who_name: string;
  who_role: string;
  sent: string;
  reply: string;
  by_ai: boolean;
  deltas: [string, number][];
  delta_reasons: string[];
  note: string | null;
}

export interface MicroEncounter {
  id: string;
  setting: string;
  title: string;
  teaser: string;
  who: Who;
  who_name: string;
  who_role: string;
  opener: string;
  subject: import("./comms/types").Subject;
}

/** How the person answering in a meeting was chosen. */
export type AddressHow = "mention" | "name" | "role" | "pinned" | "flow" | "group" | "subject" | "lead";

export type PressStyle = "hostile" | "probing" | "fair" | "friendly" | "tabloid";

export interface Reporter {
  id: Id;
  name: string;
  outlet: string;
  outlet_id: Id;
  medium: string;
  style: PressStyle;
  angle: string;
  warmth: number;
  asked: number;
  sensational: number;
  /** How often the manager called on somebody else while this hand was up. */
  passed?: number;
}

export interface PressQuestion {
  by: number;
  angle: string;
  text: string;
  about: Who | null;
  follow_up: boolean;
  quote: string | null;
  /** Meant for whoever sits beside the manager. */
  to_guest?: boolean;
  /** The guest has given a view on it already. */
  viewed?: boolean;
}

/** Somebody from the club beside the manager at a press conference. */
export interface PressGuest {
  who: Who;
  name: string;
  /** What the reporters call them. */
  first: string;
  role: string;
  signing: boolean;
  interpreter?: string;
  /** The questions got to them. */
  shaken: boolean;
}

/** Somebody who could come along. */
export interface PressInvitation {
  who: Who;
  name: string;
  role: string;
  /** What they are like in front of reporters. */
  hint: string;
  /** Why they fit today. */
  why?: string;
  /** Why they can't come, or won't. */
  no?: string;
  interpreter: boolean;
}
export interface PressInvitations {
  occasion: string;
  /** The competition that wants a player here as well. */
  asked_for?: string;
  people: PressInvitation[];
}
/** The guest answers in the manager's place, or says something first. */
export type PressAsk = "answer" | "view";

export interface Headline {
  outlet: string;
  medium: string;
  text: string;
  tone: "glowing" | "neutral" | "critical" | "sensational";
  quote: string;
  by_ai: boolean;
  /** Whose words these are, when they are not the manager's. */
  by?: string | null;
}

/** A press conference: the reporters in the room and their questions. */
export interface Presser {
  reporters: Reporter[];
  queue: PressQuestion[];
  current: PressQuestion | null;
  /** Reporters with a hand up, the press officer's choice first. Only between two questions. */
  hands?: number[];
  asked: number;
  planned: number;
  follow_ups: number;
  heat: number;
  occasion: string;
  headlines: Headline[];
  stances: [string, number, string][];
  caught_out: number;
  /** The manager has not sat down yet, and can still bring somebody along. */
  seating?: boolean;
  guest?: PressGuest | null;
}

/** A meeting: several people in one conversation. */
export interface Room {
  entry: number;
  title: string;
  members: RoomMember[];
  lead: Who;
  raised: string | null;
  /** Topics already raised in this meeting (up to 3). */
  raised_topics?: string[];
  /** Who the player picked to talk to (null: the room). */
  pinned: Who | null;
  addressed: Who | null;
  last_speaker: Who | null;
  how: AddressHow | null;
}

export interface TalkView {
  id: number;
  kind: TalkKind;
  with: Who;
  with_name: string;
  with_role: string;
  user_name?: string | null;
  date: string;
  turns: Turn[];
  open: boolean;
  summary: string | null;
  approaches: [Approach, string][];
  /** How, where and about what (see src/comms/types.ts). */
  method: import("./comms/types").Method;
  subject: import("./comms/types").Subject;
  place: import("./comms/types").Place;
  urgent: boolean;
  patience: number;
  patience_max: number;
  tension?: number;
  working_session?: boolean;
  confidential?: boolean;
  resolution?: "none" | "open" | "deferred" | "settled";
  resolution_note?: string | null;
  micro?: boolean;
  micro_label?: string | null;
  refused: string | null;
  ended_by_them: boolean;
  mentions: import("./comms/types").Mention[];
  log: import("./comms/types").LogEntry[];
  negotiation: number | null;
  fit: number;
  actions: import("./comms/types").ActionDef[];
  /** Face to face: time was taken when it started; ending takes the rest. */
  timed: boolean;
  room: Room | null;
  walked_out: boolean;
  strain: number;
  state: string | null;
  presser: Presser | null;
  /** In a meeting: agenda items that can still be raised. */
  agenda_items: [import("./agenda/types").Topic, string, string][];
  /** People who would feel unheard if the talk ended now. */
  unheard: { who: Who; name: string }[];
  /** Short pre-meeting assistant briefing bullets. */
  briefing?: string[];
  /** Context-aware reception/deal/working/room status meter. */
  meter?: ConversationMeter | null;
  /** Sidebar Standing & History card (promises, memories, discovered tells). */
  standing?: StandingCard | null;
  /** Live "What they care about" priorities checklist in deal/persuasion talks. */
  priorities?: DealPriority[];
  /** Club staff and players who can be pulled straight into this conversation. */
  bring_in?: BringInCandidate[];
  language_status?: "clear" | "limited" | "barrier";
  language_note?: string | null;
  language_course?: string | null;
  suggested_replies?: SuggestedReply[];
  voice: "classic" | "local" | "online";
  ai_note: string | null;
  prompt_tokens: number | null;
  tokens_per_sec?: number | null;
}

export interface SuggestedReply {
  tone: string;
  text: string;
}

export interface TalkSummary {
  id: number;
  kind: TalkKind;
  with_name: string;
  date: string;
  open: boolean;
  summary: string | null;
  method?: "face_to_face" | "phone" | "kick_chat" | "team_meeting" | "intermediary" | "social_media" | "media";
  place?: "office" | "training_ground" | "stadium" | "town" | "away";
}

export interface Person {
  who: Who;
  name: string;
  role: string;
}

export interface FactLine {
  id: number;
  date: string;
  topic: string;
  text: string;
  importance: number;
  truth: "true" | "rumour" | "false";
  scope: string;
  share_at: number | null;
  holders: number;
}

export interface Rel {
  trust: number;
  respect: number;
  rivalry: number;
}

export interface Knowledge {
  who: Who;
  name: string;
  role: string;
  quadrants: {
    open: FactLine[];
    blind: FactLine[];
    hidden: FactLine[];
    unknown: string[];
  };
  towards_you: Rel;
  from_you: Rel;
  mood: number | null;
  facts_total: number;
}

// ----- Phase 4 roles (fsw-core career/roles) -----

export type TrainingFocus =
  | "balanced"
  | "attacking"
  | "defending"
  | "playmaking"
  | "physical"
  | "goalkeeping"
  | "fitness";
export type RecoveryPlan = "cautious" | "standard" | "aggressive";
export type AnalysisFocus = "their_attack" | "their_defence" | "their_press";
export type Lifestyle = "professional" | "balanced" | "socialite";
export type BossAsk = "minutes" | "transfer" | "new_contract" | "commit";
export type Line = [string, string];

export interface PersonRow {
  id: Id;
  name: string;
  detail: string;
}

export interface SeatOptions {
  staff: [StaffJob, PersonRow][];
  players: PersonRow[];
  agents: PersonRow[];
  journalists: PersonRow[];
}

export interface RolePlayerRow {
  id: Id;
  name: string;
  position: Position;
  age: number;
  club: string;
  ability: number;
  wage: number;
  note: string;
}

export interface TermsOffer {
  deal_id: number;
  player: string;
  club: string;
  wage: number;
  years: number;
  bonus: number;
  note: string;
}

export interface ScoutBrief {
  position: Position | null;
  max_age: number;
  max_value: number;
}

export interface ScoutFind {
  player_id: Id;
  date: string;
  ability: number;
  potential: number;
  recommended: boolean;
  signed: boolean;
}

export interface AnalystReport {
  fixture_id: number;
  opponent: string;
  formation: string;
  style: string[];
  danger: string | null;
  chosen: AnalysisFocus | null;
}

export type Claim =
  | { kind: "interest"; player: Id; club: Id }
  | { kind: "wants_out"; player: Id }
  | { kind: "injured"; player: Id };

export interface Tip {
  id: number;
  date: string;
  claim: Claim;
  text: string;
  source: string;
  used: boolean;
  sources: number;
}

export interface Story {
  date: string;
  claim: Claim;
  headline: string;
  true_then: boolean;
  confirmed: boolean;
  exposed: boolean;
}

export interface RoleView {
  title: string;
  scoreboard: Line[];
  seasons: { year: number; lines: Line[] }[];
  offers: TermsOffer[];
  staff: {
    job: StaffJob;
    training: TrainingFocus;
    brief: ScoutBrief;
    finds: [RolePlayerRow, ScoutFind][];
    injuries: { id: Id; name: string; days: number; plan: RecoveryPlan }[];
    report: AnalystReport | null;
    offer: [string, number, string] | null;
  } | null;
  footballer: {
    me: RolePlayerRow | null;
    training: TrainingFocus;
    lifestyle: Lifestyle;
    standing: number;
    agent: string | null;
    agents: PersonRow[];
    listed: boolean;
    retired: boolean;
    can_retire: boolean;
  } | null;
  agent: {
    clients: RolePlayerRow[];
    prospects: RolePlayerRow[];
    clubs: [Id, string, number][];
  } | null;
  journalist: {
    outlet: string;
    beat: string;
    notebook: Tip[];
    stories: Story[];
    squad: PersonRow[];
    fired: boolean;
  } | null;
}

export type RoleAction =
  | { action: "set_training"; focus: TrainingFocus }
  | { action: "set_brief"; brief: ScoutBrief }
  | { action: "recommend"; player: Id }
  | { action: "set_plan"; player: Id; plan: RecoveryPlan }
  | { action: "set_focus"; focus: AnalysisFocus }
  | { action: "accept_job" }
  | { action: "decline_job" }
  | { action: "set_lifestyle"; lifestyle: Lifestyle }
  | { action: "ask_boss"; ask: BossAsk }
  | { action: "choose_agent"; agent: Id | null }
  | { action: "retire" }
  | { action: "approach"; player: Id }
  | { action: "release"; player: Id }
  | { action: "pitch"; player: Id; club: Id }
  | {
      action: "answer_terms";
      deal: number;
      accept: boolean;
      wage: number | null;
    }
  | { action: "interview"; player: Id }
  | { action: "publish"; tip: number | null; claim: Claim | null };

// ----- AI portraits (fsw-ai images.rs, src-tauri portraits.rs) -----

export type ImageMode = "off" | "local" | "external" | "online" | "comfy";
export type PortraitScope = "own_club" | "league" | "world";

export interface ImageConfig {
  mode: ImageMode;
  local_model: string | null;
  external_url: string;
  online_provider: string;
  scope: PortraitScope;
  style: string;
  comfy: ComfyConfig;
  quality: ImageQuality;
  advanced: ImageAdvanced;
  /** Draw with the model's Lightning LoRA (fast mode) when it is downloaded. */
  lightning: boolean;
  /** Keep the built-in sd-server warm in memory between pictures for faster batches. */
  keep_warm?: boolean;
}

/** How hard the engine works on a picture: smaller and fewer steps is faster. */
export type ImageQuality = "draft" | "standard" | "high";

/** Engine settings for advanced players; null keeps the quality level's choice. */
export interface ImageAdvanced {
  on: boolean;
  size_pct: number | null;
  steps: number | null;
  cfg: number | null;
  sampler: string | null;
  scheduler: string | null;
  flow_shift: number | null;
  seed: number | null;
  offload: boolean | null;
  flash_attention: boolean | null;
  vae_tiling: boolean;
  threads: number | null;
  lora: string;
  lora_strength: number;
  negative: string;
}

export interface ComfyConfig {
  url: string;
  unet: string;
  clip: string;
  vae: string;
  steps: number;
  cfg: number;
  workflow: string;
}

export interface ImageModel {
  id: string;
  name: string;
  licence: string;
  min_vram_gb: number;
  size_gb: number;
  edit?: boolean;
  family?: string;
  quant?: string;
  note?: string;
  /** Optional fast mode: a few-step LoRA. */
  lightning?: { licence: string; size_gb: number; steps: number } | null;
}

export interface QueueStatus {
  running: boolean;
  done: number;
  total: number;
  failed: number;
  last_error: string | null;
}

export interface ImageSettings {
  config: ImageConfig;
  catalogue: {
    models: ImageModel[];
    online: {
      id: string;
      name: string;
      signup_url: string;
      model: string;
      price_per_image: number;
    }[];
  };
  hardware: { gpu: string | null; vram_gb: number | null; ram_gb: number };
  recommended: string | null;
  recommended_edit: string | null;
  can_edit: boolean;
  engine_installed: boolean;
  /** Whether sd-server is available alongside sd-cli for warm-in-memory renders. */
  server_available?: boolean;
  /** Model id currently kept warm in sd-server, if running. */
  warm_model?: string | null;
  /** Models whose fast mode is downloaded. */
  fast_ready: string[];
  models: [string, boolean][];
  keys: [string, string][];
  to_draw: number;
  cost: number | null;
  world_cost: number | null;
  queue: QueueStatus;
}

export type PortraitSubject =
  | { kind: "player"; id: Id }
  | { kind: "staff"; id: Id }
  | { kind: "owner"; id: Id };

// ---- Live match (matchsim/engine.rs, career/live.rs)

export type Shout =
  | "encourage"
  | "praise"
  | "demand_more"
  | "fire_up"
  | "calm_down"
  | "focus"
  | "rage";

export type MatchCommand =
  | { type: "substitute"; off: Id; on: Id }
  | { type: "substitutions"; pairs: [Id, Id][] }
  | { type: "instructions"; instructions: Instructions }
  | { type: "plan"; player: Id; plan: SlotPlan }
  | {
      type: "formation";
      formation: string;
      assignment: (Id | null)[];
      plans: SlotPlan[];
      shape?: Slot[];
      oop_formation?: string | null;
      oop_shape?: Slot[];
    }
  | { type: "takers"; takers: SetPieceTakers }
  | { type: "opposition"; opposition: OppInstruction[] }
  | { type: "set_pieces"; set_pieces: SetPieces }
  | { type: "shout"; shout: Shout; team_talk: boolean }
  | { type: "talk"; player: Id; shout: Shout }
  | { type: "preset"; preset: PlanPreset }
  | { type: "revert" }
  | { type: "match_plan"; plan: MatchPlan }
  | { type: "delegate"; on: boolean }
  | { type: "order"; player: Id; order: PlayerOrder };

export type NoteKind =
  | { type: "foul"; offender: Id; victim: Id }
  | { type: "free_kick"; taker: Id }
  | { type: "penalty"; taker: Id }
  | { type: "corner"; taker: Id }
  | { type: "tactical"; text: string }
  | { type: "offside"; player: Id; chance: boolean; line?: number; pass_frame?: number }
  | { type: "woodwork"; player: Id; bar: boolean }
  /** The referee blows to start play from the centre spot (each half, and after every goal). */
  | { type: "kick_off" }
  /** The referee plays advantage after a foul (team = the offender's side). */
  | { type: "advantage"; offender: Id; victim: Id }
  /** A penalty shout turned down (team = the side that wanted it). */
  | { type: "penalty_waved"; victim: Id }
  /** A goal struck off after a VAR review. */
  | { type: "var_disallowed"; scorer: Id; reason: string }
  /** A cynical professional foul stopping a breakaway. */
  | { type: "tactical_foul"; offender: Id; victim: Id }
  /** A trailing goalkeeper comes up into the opposition box for a late corner. */
  | { type: "keeper_up"; keeper: Id }
  /** A throw-in restart along the touchline. */
  | { type: "throw_in"; taker: Id; long: boolean }
  /** A goal kick restart from the six-yard box. */
  | { type: "goal_kick"; taker: Id }
  // ---- U5 Signature Football Moves ----
  | { type: "one_two"; passer: Id; partner: Id }
  | { type: "hospital_pass"; passer: Id; victim: Id }
  | { type: "nutmeg"; attacker: Id; defender: Id }
  | { type: "shepherding"; defender: Id; attacker: Id }
  | { type: "near_post_flick"; flicker: Id; target: Id }
  | { type: "diving_header"; player: Id }
  | { type: "panenka"; taker: Id; scored: boolean }
  | { type: "olympic_goal"; taker: Id }
  | { type: "third_man_run"; passer: Id; layoff: Id; runner: Id }
  | { type: "dummy_leave"; dummy: Id; receiver: Id }
  | { type: "trivela"; passer: Id; target: Id }
  | { type: "switch_of_play"; passer: Id; target: Id }
  | { type: "backheel"; passer: Id; target: Id }
  | { type: "cruyff_turn"; attacker: Id; defender: Id }
  | { type: "corner_shielding"; player: Id }
  | { type: "cut_back"; passer: Id; target: Id }
  | { type: "chip_shot"; shooter: Id }
  | { type: "bicycle_kick"; shooter: Id }
  | { type: "scorpion_kick"; shooter: Id }
  | { type: "quick_free_kick"; taker: Id; target: Id }
  | { type: "under_wall_free_kick"; taker: Id; blocked_by_excluder: boolean }
  | { type: "goal_line_clearance"; defender: Id }
  | { type: "offside_trap"; line_leader: Id; caught: Id }
  | { type: "sweeper_clearance"; keeper: Id }
  | { type: "double_save"; keeper: Id }
  | { type: "quick_counter_dist"; keeper: Id; target: Id }
  | { type: "simulation"; player: Id; booked: boolean }
  | { type: "shirt_pull"; offender: Id; victim: Id }
  | { type: "keeper_mind_games"; keeper: Id; taker: Id };

export interface CompetitionHubEntry {
  competition_id: Id | null;
  intl_key: string | null;
  name: string;
  subtitle: string;
  nation: string;
  nation_name: string;
  kind: string;
  tier: number | null;
  level: number;
  holder: string | null;
  user_in: boolean;
  matches_played: number;
}

export interface CompetitionsHubView {
  own_nation: string;
  club_domestic: CompetitionHubEntry[];
  club_continental: CompetitionHubEntry[];
  club_global: CompetitionHubEntry[];
  club_other: CompetitionHubEntry[];
  nation_continental: CompetitionHubEntry[];
  nation_world: CompetitionHubEntry[];
  nation_other: CompetitionHubEntry[];
}

export type ArcKind = "homesick" | "party_spiral" | "extra_grind" | "agent_push";

export interface PulseArcRow {
  player_id: Id;
  player_name: string;
  kind: ArcKind;
  stage: number;
  note: string;
  channel: string;
}

export interface PulseActivityRow {
  date: string;
  who_name: string;
  player_id: Id | null;
  activity: string;
  note: string;
  channel: string;
}

export interface FreeWillPulseView {
  arcs: PulseArcRow[];
  recent: PulseActivityRow[];
  objections: {
    slot: number;
    player: Id;
    name: string;
    refuse: string;
    instruction: string;
    why: string;
    trust: number;
    follows: boolean;
  }[];
  hidden_count: number;
}

export interface Note {
  minute: number;
  stoppage: number;
  team: number;
  frame: number;
  kind: NoteKind;
}

export interface Incident {
  kind: "injury" | "red";
  team: number;
  player: Id;
}

export interface LivePlayer {
  id: Id;
  team: number;
  number: number;
  slot: number | null;
  position: Position;
  role: TacticalRole;
  oop_role: TacticalRole;
  ip_duty?: IpDuty | null;
  oop_duty?: OopDuty | null;
  instructions: PlayerInstructions;
  custom?: CustomRole | null;
  ip_slot: Slot;
  oop_slot: Slot;
  on_pitch: boolean;
  /** Match fitness (condition), 0 to 1. */
  fitness: number;
  /** Short-burst explosive energy, 0 to energy_cap. */
  energy: number;
  /** Maximum short-burst energy this player can currently refill to. */
  energy_cap: number;
  /** True when energy is empty and the player is pushing through on overdraft. */
  overdrafting?: boolean;
  rating: number;
  goals: number;
  assists: number;
  yellow: number;
  red: boolean;
  injured: boolean;
  minutes: number;
  /** Performance Dynamics states active right now (keys into the catalogue). */
  states?: string[];
  /** Player-specific match mood offset from talks/shouts (-1 to 1). */
  mood?: number;
}

export interface LiveSnapshot {
  minute: number;
  stoppage: number;
  period: number;
  score: [number, number];
  stats: [TeamStats, TeamStats];
  players: LivePlayer[];
  subs_used: [number, number];
  max_subs: number;
  formation: [string, string];
  instructions: [Instructions, Instructions];
  mood: [number, number];
  /** Team aggression/fire from talks and shouts (-1 to 1). */
  fire?: [number, number];
  /** Team concentration/focus from talks and shouts (0 to 1). */
  focus?: [number, number];
  /** Share of a shout's effect if a side shouted now (0.35 to 1). */
  shout_power: [number, number];
  /** Seconds until a side's next shout has full effect. */
  shout_ready_in: [number, number];
  holder: Id | null;
  frame: number;
  suggestions?: [Suggestion[], Suggestion[]];
  delegated?: [boolean, boolean];
  plan_active?: [boolean[], boolean[]];
  plans?: [MatchPlan, MatchPlan];
  /** Shouts and one-to-one talks given so far, oldest first. */
  shouts?: ShoutMark[];
  /** Substitutes being got ready: warming up or spoken to. */
  bench_prep?: BenchPrep[];
  /** Orders given to single players during the match. */
  orders?: OrderMark[];
}

export interface OrderMark {
  team: number;
  player: Id;
  order: PlayerOrder;
  minute: number;
}

/** A substitute being got ready (engine BenchPrep). */
export interface BenchPrep {
  team: number;
  player: Id;
  /** Minutes warming up, while he is. */
  warming: number | null;
  ready: boolean;
  briefed: Shout | null;
}

/** Someone on the bench during a match (career/bench.rs). */
export interface BenchPerson {
  who: Who;
  name: string;
  role: string;
  position: Position | null;
  number: number | null;
  condition: number | null;
  warming: number | null;
  ready: boolean;
  briefed: boolean;
  mood: string | null;
}

export type BenchAsk = "advice" | "warm_up" | "sit_down" | "ready" | "brief" | "chat";

export interface BenchReply {
  said: { speaker: string | null; text: string };
  line: string;
  ask: BenchAsk;
  bench: BenchPerson[];
  snapshot: LiveSnapshot;
  voice?: string;
  ai_note: string | null;
}

/** How the room is listening in a team talk. */
export type Listening = "attentive" | "restless" | "tuned_out";

/** Someone who can speak to the team in a team talk. */
export interface GuestOption {
  who: Who;
  name: string;
  role: string;
  tip: string;
}

export interface GuestReply {
  tone: Shout;
  power: number;
  line: string;
  said: { speaker: string | null; text: string }[];
  snapshot: LiveSnapshot;
  voice?: string;
  ai_note: string | null;
  /** How each player of the squad feels now, -1 to 1. */
  feelings?: [Id, number][];
}

/** When a dressing-room team talk is given. */
export type TalkPhase = "pre_match" | "half_time" | "full_time" | "in_play";

/** A moment the commentary team reacts to (career/colour.rs). */
export interface ColourMoment {
  kind: string;
  minute: string;
  text: string;
  recent: string[];
  at_frame?: number;
}

/** One line of a team talk. */
export interface TeamTalkLine {
  from: "you" | "players";
  speaker?: string | null;
  text: string;
  /** The tone your words were read as (your lines only). */
  tone?: Shout;
  /** How it landed, when it took effect. */
  landed?: string | null;
  /** Who said it, when known (a guest speaker). */
  who?: Who;
  /** How the speaker took it, -2 to 2, for the mood ring. */
  mood?: number;
  /** Whether the reply came from local AI, online AI, or classic fallback. */
  voice?: string;
}

export interface TeamTalkReply {
  tone: Shout;
  line: string;
  said: { speaker: string | null; text: string }[];
  snapshot: LiveSnapshot;
  voice: string;
  ai_note: string | null;
  /** Patience the audience has left (0 to 100), for a dressing-room talk. */
  patience: number | null;
  listening: Listening;
  /** Players singled out with @, and how it landed with each. */
  singled: [Id, string][];
  /** What talking on did once they had stopped listening. */
  effect: string | null;
  /** How each player of the squad feels now, -1 to 1. */
  feelings?: [Id, number][];
}

/** A shout or talk given during a live match, for the pitch view. */
export interface ShoutMark {
  team: number;
  shout: Shout;
  /** Replay frame at which it was given. */
  frame: number;
  /** The player spoken to; null for the whole team. */
  player: Id | null;
  team_talk: boolean;
}

export interface Suggestion {
  text: string;
  preset: PlanPreset;
  player: Id | null;
}

export interface PeriodMark {
  frame: number;
  start_minute: number;
  length_minutes: number;
}

export interface LiveChunk extends MatchTrack {
  first_frame: number;
  events: MatchEvent[];
  notes: Note[];
  periods: PeriodMark[];
  snapshot: LiveSnapshot;
  at_break: boolean;
  incident: Incident | null;
  finished: boolean;
}

export interface OtherMatch {
  fixture_id: number;
  competition_id: Id;
  competition: string;
  home_id: Id;
  away_id: Id;
  home: string;
  away: string;
  goals: [number, number][];
  penalties: [number, number] | null;
  /** Kick-off, "17:30". */
  kickoff: string;
  /** Clock minutes between its kick-off and ours (positive: it started earlier). */
  offset: number;
}

export interface LiveStart {
  visuals?: MatchVisuals;
  fixture_id: number;
  competition_id: Id;
  competition: string;
  league: boolean;
  home: TeamSheet;
  away: TeamSheet;
  side: number;
  controls: boolean;
  stadium: string;
  attendance?: number;
  away_attendance?: number;
  weather: string;
  conditions?: MatchConditions;
  fps: number;
  frame_len: number;
  pitch_length: number;
  pitch_width: number;
  slot_players: Id[];
  others: OtherMatch[];
  snapshot: LiveSnapshot;
  /** The manager is serving a touchline ban and watches from the stands. */
  touchline_ban?: boolean;
  /** Manager matchday presence from the diary (at_ground, late, or absent). */
  presence?: MatchdayPresence;
  /** Match atmosphere intensity: "normal" | "heated" | "electric" | "cauldron". */
  atmosphere?: string;
  atmosphere_note?: string | null;
  assistant_name?: string | null;
}

export type MatchdayPresence =
  | { kind: "at_ground" }
  | { kind: "late"; minutes: number; from: string }
  | { kind: "absent"; location: string };

export interface CompStatRow {
  player_id: Id;
  player: string;
  club_id: Id | null;
  club: string;
  nation: string;
  value: number;
  apps: number;
}

export interface IntlStandingRow {
  position: number;
  code: string;
  name: string;
  played: number;
  won: number;
  drawn: number;
  lost: number;
  goal_difference: number;
  points: number;
}

export interface IntlCompGroup {
  name: string;
  rows: IntlStandingRow[];
}

export interface PastWinnerRow {
  season: number;
  winner: string;
  club_id: Id | null;
  nation_code: string | null;
}

export interface CompetitionOvrLeader {
  bucket: "gk" | "def" | "mid" | "fwd";
  player_id: Id;
  name: string;
  club_id: Id | null;
  club: string;
  position: Position;
  overall: number;
}

export interface CompetitionDetail {
  title: string;
  subtitle: string;
  kind: "league" | "cup" | "continental" | "international";
  nation: string;
  nation_name: string;
  intl_key: string | null;
  competition_id: Id | null;
  rules: [string, string][];
  table: TableView | null;
  cup: CupView | null;
  fixtures: FixtureRow[];
  intl_groups: IntlCompGroup[];
  intl_fixtures: FixtureRow[];
  top_scorers: CompStatRow[];
  top_assists: CompStatRow[];
  top_rated: CompStatRow[];
  past_winners: PastWinnerRow[];
  ovr_leaders?: CompetitionOvrLeader[];
}

export interface HolidayOptions {
  stop_on_bid?: boolean;
  stop_on_injury?: boolean;
  stop_on_urgent?: boolean;
  use_current_tactic?: boolean;
  offer_policy?: "leave" | "reject_all" | "accept_listed";
}

export interface HolidayStep {
  date: string;
  done: boolean;
  played_today: boolean;
  match_summary: string | null;
  reason: string | null;
}

export interface DeadlineDayView {
  date: string;
  is_deadline: boolean;
  window_name: string;
  hour: number;
  closed: boolean;
  transfer_budget: number;
  wage_room: number;
  open_deals: Deal[];
  recent_moves: NewsItem[];
  agent_tips: MarketPlayer[];
  ticker: string[];
}

// ---- League statistics and the player profile (career/view.rs)

export interface LeaguePlayerLine {
  player_id: Id;
  name: string;
  club_id: Id;
  club: string;
  position: Position;
  age: number;
  apps: number;
  starts: number;
  minutes: number;
  goals: number;
  assists: number;
  average_rating: number | null;
  yellow: number;
  red: number;
  clean_sheets: number;
  best: number;
  overall?: number;
}

export interface TeamLine {
  club_id: Id;
  club: string;
  played: number;
  goals_for: number;
  goals_against: number;
  clean_sheets: number;
  failed_to_score: number;
  yellow: number;
  red: number;
  biggest_win: string | null;
}

export interface LeagueStats {
  competition_id: Id;
  name: string;
  players: LeaguePlayerLine[];
  teams: TeamLine[];
  home: TableRowView[];
  away: TableRowView[];
  form: TableRowView[];
}

export interface CompetitionLine {
  competition_id: Id;
  competition: string;
  apps: number;
  starts: number;
  minutes: number;
  goals: number;
  assists: number;
  average_rating: number | null;
  yellow: number;
  red: number;
  clean_sheets: number;
  best: number;
}

export interface PlayerProfile {
  detail: PlayerDetail;
  own: boolean;
  scout_ready?: string | null;
  has_scout_report?: boolean;
  shortlisted?: boolean;
  training_deltas?: Record<string, number>;
  youth_caps?: number;
  awards_won?: number;
  condition: number;
  injury_days: number;
  suspended: number;
  season: CompetitionLine[];
  history: {
    year: number;
    club_id: Id;
    club: string;
    apps: number;
    goals: number;
    assists: number;
    average_rating: number | null;
    ability: number | null;
    potential: number | null;
  }[];
  positions: [Position, number][];
  roles: { role: TacticalRole; name: string; rating: number }[];
  strengths: string[];
  weaknesses: string[];
  personality: string[];
  potential_hint: string;
  listed: boolean;
  loan_listed: boolean;
  /** How well your club knows the player, 0 to 100. */
  knowledge: number;
  /** Set while the player is not well known: attributes are then the middles of these ranges. */
  attribute_ranges: Record<string, [number, number]> | null;
  ability_range: [number, number] | null;
  potential_range: [number, number] | null;
  /** Player traits with their labels. */
  traits: [string, string][];
  /** Hidden attributes and character are known. */
  hidden_known: boolean;
  /** Today's chronological club + personal schedule (only shown when enabled in Options). */
  day_schedule?: NpcScheduleBlock[];
  /** Date that `day_schedule` applies to. */
  schedule_date?: string;
}

export type ClashStatus = "none" | "requested" | "excused" | "cancelled";

export interface NpcScheduleBlock {
  start_min: number;
  end_min: number;
  label: string;
  kind: "training" | "match" | "travel" | "personal";
  place_key: string;
  place_label: string;
  late_minutes: number;
  travel_minutes: number;
  clash_status: ClashStatus;
  activity?: string | null;
  duration_hours: number;
}

// ---- Training

export type Session =
  | "rest"
  | "recovery"
  | "endurance"
  | "power"
  | "speed"
  | "ball_mastery"
  | "finishing"
  | "defending"
  | "attacking_play"
  | "shape"
  | "game_reading"
  | "set_pieces"
  | "match_practice"
  | "opponent_review"
  | "team_bonding"
  | "attacking_shape"
  | "defensive_shape"
  | "pressing_drills"
  | "build_up_play"
  | "transitions"
  | "free_easy"
  | "post_match_review"
  | "game_plan_meeting"
  | "squad_meeting"
  | "staff_briefing";
export type TrainingCategory =
  | "fitness"
  | "technical"
  | "tactical"
  | "goalkeeping";
export type TrainingUnit = "keepers" | "back_line" | "front_line";
export type TeamIntensity = "light" | "normal" | "hard";
export type PlayerLoad = "rest" | "light" | "normal" | "extra";

export interface DailyBlocks {
  morning_start: number;
  morning_end: number;
  break_start: number;
  break_end: number;
  afternoon_start: number;
  afternoon_end: number;
  extra_start: number;
  extra_end: number;
  extra_enabled: boolean;
}

export interface TrainingRules {
  recover_after_match: boolean;
  ease_before_match: boolean;
  rest_below: number;
  microcycle_auto?: boolean;
  non_starter_topup?: boolean;
  auto_rest_day?: boolean;
  auto_trim_congested?: boolean;
}

export interface SessionInfo {
  session: Session;
  name: string;
  description: string;
  load: number;
  units: [TrainingUnit, TrainingCategory | null, string[]][];
}

export interface HourConflict {
  hour_idx: number;
  reason: string;
  excused: boolean;
}

export interface PresenceSummary {
  scheduled_hours: number;
  present_hours: number;
  excused_hours: number;
  unexcused_hours: number;
  efficiency: number;
  assistant_name: string;
  assistant_rating: number;
  delegate_schedule: boolean;
  trust_risk: boolean;
  note: string;
}

export interface DayEvent {
  minute: number;
  title: string;
  kind: string;
  place_key: string;
  place_label: string;
}

export interface DayPlan {
  date: string;
  sessions: Session[];
  changed: [number, string][];
  match_today: string | null;
  after_match: boolean;
  load: number;
  md_tag?: string | null;
  non_starter_topup?: boolean;
  rest_day?: boolean;
  congested?: boolean;
  hourly?: Session[];
  hourly_changed?: [number, string][];
  conflicts?: HourConflict[];
  planned?: boolean;
  venue?: string;
  venue_key?: string;
  match_away?: boolean;
  match_kickoff?: number | null;
  /** When the first team eats in the canteen, in minutes after midnight. */
  lunch?: number | null;
  events?: DayEvent[];
}

export interface CoachRow {
  id: Id;
  name: string;
  role: string;
  ratings: [TrainingCategory, number][];
  covering: TrainingCategory[];
}

export interface TrainingPlayer {
  id: Id;
  name: string;
  age: number;
  position: Position;
  other_positions: Position[];
  ability: number;
  unit: TrainingUnit;
  unit_set: boolean;
  load: PlayerLoad;
  focus: string | null;
  role: string;
  role_set: boolean;
  learn: [Position, number] | null;
  mentor: Id | null;
  condition: number;
  sharpness: number;
  freshness: Freshness;
  injury_days: number;
  acute: number;
  chronic: number;
  ratio: number;
  risk_week: number;
  risk: "Low" | "Raised" | "High" | "Injured";
  last_load: number;
  season_change: number;
  attributes: [string, number, number][];
  verdict: string;
}

export interface WeekReport {
  week_ending: string | null;
  plan: string;
  changes: [Id, string, number][];
  injuries: [Id, number][];
  learned: [Id, Position][];
  notes: string[];
  average_load: number;
  names: Record<string, string>;
}

export interface TrainingView {
  editable: boolean;
  delegate: boolean;
  assistant_note?: string | null;
  assistant_tweaks?: [number, number][];
  manager_overrides?: [number, number][];
  plan: string | null;
  plan_name: string;
  presets: [string, string, string][];
  schedule: Session[][];
  hourly?: Session[][];
  hour_starts?: number[];
  presence?: PresenceSummary;
  intensity: TeamIntensity;
  rules: TrainingRules;
  daily_blocks?: DailyBlocks;
  baseline: number;
  sessions: SessionInfo[];
  days: DayPlan[];
  quality: [TrainingCategory, number][];
  assignments: [TrainingCategory, Id[], boolean][];
  coaches: CoachRow[];
  players: TrainingPlayer[];
  familiarity: [string, number][];
  formation: string;
  cohesion: number;
  set_pieces_drilled: number;
  prepared: boolean;
  reports: WeekReport[];
  drilled?: Drill;
  complexity?: number;
  capacity?: number;
  learning?: number;
  today?: string;
  season_end?: string;
  early_planned_weeks?: string[];
  email_prefs?: TrainingEmailPrefs;
}

export interface TrainingEmailPrefs {
  first_team: boolean;
  u21: boolean;
  u18: boolean;
}

/** How well drilled the team is in each part of the tactic, 0.5 to 1. */
export interface Drill {
  in_possession: number;
  out_of_possession: number;
  pressing: number;
  build_up: number;
  transition: number;
  set_pieces: number;
}

export type TrainingChange =
  | { kind: "session"; day: number; slot: number; session: Session }
  | { kind: "hourly_session"; day: number; hour_idx: number; session: Session }
  | { kind: "hourly_date_session"; date: string; hour_idx: number; session: Session }
  | { kind: "plan_week_early"; week_start: string }
  | { kind: "preset"; key: string }
  | { kind: "intensity"; intensity: TeamIntensity }
  | { kind: "rules"; rules: TrainingRules }
  | { kind: "daily_blocks"; blocks: DailyBlocks }
  | { kind: "delegate"; on: boolean }
  | { kind: "replan_week" }
  | { kind: "coaches"; category: TrainingCategory; staff: Id[] | null }
  | { kind: "player_load"; player: Id; load: PlayerLoad }
  | { kind: "focus"; player: Id; attribute: string | null }
  | { kind: "role"; player: Id; role: string | null }
  | { kind: "unit"; player: Id; unit: TrainingUnit | null }
  | { kind: "learn"; player: Id; position: Position | null }
  | { kind: "mentor"; player: Id; mentor: Id | null }
  | { kind: "resolve_clash"; player: Id; date: string; excuse: boolean }
  | { kind: "email_prefs"; prefs: TrainingEmailPrefs };

// ---------------------------------------------------------------- tactical analysis

export interface TeamAnalysis {
  zones: [number, number, number];
  directions: [number, number, number];
  network: [Id, Id, number][];
  heat: number[];
  crosses: number;
  cutbacks: number;
  switches: number;
  through_balls: number;
  offsides: number;
  counter_press_wins: number;
  high_turnovers: number;
}

export interface PlayerAnalysis {
  id: Id;
  team: number;
  avg_in: [number, number];
  avg_out: [number, number];
  heat: number[];
  touches: number;
  passes: number;
  passes_completed: number;
  tackles: number;
  interceptions: number;
  shots: number;
  xg: number;
}

export interface ShotRecord {
  team: number;
  player: Id;
  minute: number;
  x: number;
  y: number;
  xg: number;
  on_target: boolean;
  goal: boolean;
  header: boolean;
  set_piece: boolean;
}

export interface ActionRecord {
  team: number;
  player: Id;
  minute: number;
  x: number;
  y: number;
  kind: "tackle" | "interception" | "foul" | "clearance" | "recovery";
}

export interface SetPieceRecord {
  team: number;
  kind: RoutineKind;
  routine: string | null;
  shot: boolean;
  goal: boolean;
}

export interface MatchAnalysis {
  teams: [TeamAnalysis, TeamAnalysis];
  players: PlayerAnalysis[];
  shots: ShotRecord[];
  actions: ActionRecord[];
  set_pieces: SetPieceRecord[];
  field_tilt: number;
}

export interface AnalysisView {
  home: string;
  away: string;
  score: [number, number];
  analysis: MatchAnalysis;
  names: [Id, string, number][];
  side: number | null;
}

export interface MatchSummary {
  date: string;
  opponent_id: Id;
  opponent: string;
  home: boolean;
  goals_for: number;
  goals_against: number;
  xg_for: number;
  xg_against: number;
  shots_for: number;
  shots_against: number;
  possession: number;
  pass_pct: number;
  formation: string;
  oop_formation: string | null;
  style: string | null;
  mentality: number;
  field_tilt: number | null;
  high_turnovers: number | null;
  counter_press_wins: number | null;
  crosses: number | null;
  through_balls: number | null;
  switches: number | null;
  set_piece_goals: number | null;
}

export interface RoutineStat {
  name: string;
  used: number;
  shots: number;
  goals: number;
}

export interface DangerPlayer {
  id: Id;
  name: string;
  position: Position;
  ability: number;
  reason: string;
}

export interface OppositionReport {
  club_id: Id;
  name: string;
  formation: string;
  oop_formation: string | null;
  style: string | null;
  mentality: string;
  approach: string[];
  strengths: string[];
  weaknesses: string[];
  dangerous: DangerPlayer[];
  pressing: string;
  set_pieces: string;
  form: string;
  suggested: OppInstruction[];
  advice: string[];
}

export interface Matchup {
  ours: string;
  our_position: Position;
  theirs: string;
  their_position: Position;
  edge: number;
  note: string;
}

export interface Disagreement {
  player: Id;
  name: string;
  role: TacticalRole;
  role_name: string;
  preferred: TacticalRole | null;
  preferred_name: string | null;
  note: string;
  promised: boolean;
}

export interface TacticReview {
  strengths: string[];
  weaknesses: string[];
  conflicts: string[];
  warnings: string[];
  open_space: boolean[];
  open_notes: string[];
  complexity: number;
  capacity: number;
  matchups: Matchup[];
  disagreements: Disagreement[];
}

export interface Fit {
  name: string;
  score: number;
  note: string;
}

export interface TestReport {
  opponent: string;
  runs: number;
  wins: number;
  draws: number;
  losses: number;
  goals_for: number;
  goals_against: number;
  xg_for: number;
  xg_against: number;
  shots_for: number;
  shots_against: number;
  possession: number;
  field_tilt: number;
  notes: string[];
}

export interface LabView {
  matches: MatchSummary[];
  routines: RoutineStat[];
  delegate_opposition: boolean;
  report: OppositionReport | null;
  review: TacticReview;
  formations: Fit[];
  styles: Fit[];
  last: AnalysisView | null;
  plan_templates: PlanRule[];
}

export interface SetPieceAdvice {
  set_pieces: SetPieces;
  takers: SetPieceTakers;
  notes: string[];
}

// ---- Match conditions (career/extra/conditions.rs)

export interface RefereeStyle {
  whistle: number;
  advantage: number;
  consistency: number;
  accuracy: number;
  home_bias: number;
  /** Video review: absent or 0 without VAR, otherwise its quality 1 to 99. */
  var?: number;
}

/** Weather, temperature, pitch and referee for one match. */
export interface MatchConditions {
  weather: string;
  weather_label: string;
  temperature: number;
  /** 0 to 100; 75 is a good, normal pitch. */
  pitch: number;
  pitch_label: string;
  referee: Id | null;
  referee_name: string;
  referee_type: string;
  referee_style: RefereeStyle;
  referee_strictness: number;
  advice: string[];
}

export interface MatchForecast {
  conditions: MatchConditions;
  confidence: number;
  days_ahead: number;
  referee_named: boolean;
}

/** Something the manager can do at the final whistle (career/whistle.rs). */
export type WhistleAct =
  | "shake_hands"
  | "refuse_handshake"
  | "confront_manager"
  | "thank_crowd"
  | "celebrate_fans"
  | "thank_officials"
  | "complain_officials"
  | "straight_to_tunnel";

export interface WhistleOffer {
  act: WhistleAct;
  label: string;
  blurb: string;
  done: boolean;
  /** Why it cannot be done now, if so. */
  blocked: string | null;
}

export interface WhistleReply {
  act: WhistleAct;
  scene: { speaker: string | null; text: string }[];
  /** How it landed, in words. */
  landed: string[];
  ai_note: string | null;
  offers: WhistleOffer[];
}

/** Who the manager can turn to on the touchline during play (career/confront.rs). */
export type ConfrontTarget = "fourth_official" | "referee" | "linesman" | "their_manager" | "their_bench" | "our_fans" | "their_fans" | "ball_boys";

export type Sanction = "none" | "warning" | "yellow" | "red";

export interface ConfrontOffer {
  id: string;
  label: string;
  blurb: string;
  /** "calm", "edgy", "heated" or "reckless"; empty for own words. */
  risk: string;
}

export interface ConfrontTargetOffer {
  target: ConfrontTarget;
  label: string;
  who: string;
  approaches: ConfrontOffer[];
}

export interface Clash {
  minute: number;
  target: ConfrontTarget;
  approach: string;
  label: string;
  said: string;
  scene: { speaker: string | null; text: string }[];
  heat: number;
  sanction: Sanction;
  /** A charge after the match: [fine, ban matches]. */
  charge: [number, number] | null;
}

export interface ConfrontView {
  targets: ConfrontTargetOffer[];
  warnings: number;
  warnings_to_yellow: number;
  yellow: boolean;
  sent_off: number | null;
  banned: boolean;
  blocked: string | null;
  ready_in: number;
  cooldown_mins?: number;
  last_minute?: number | null;
  log: Clash[];
  bans_left: number;
}

export type MatchListener =
  | { kind: "player" | "sub" | "staff"; id: Id }
  | { kind: "referee" | "fourth_official" | "supporters" };

export interface MatchContact {
  listener: MatchListener;
  name: string;
  role: string;
  blocked: string | null;
}

export interface MatchExchange {
  listener: MatchListener;
  minute: number;
  words: string;
  answer: string;
  effect: string;
  reaction: "open" | "steady" | "guarded" | "upset";
  source: "model" | "game";
}

export interface MatchPeople {
  contacts: MatchContact[];
  exchanges: MatchExchange[];
}

export interface MatchWord {
  exchange: MatchExchange;
  snapshot: LiveSnapshot;
  view: ConfrontView;
  voice?: string;
}

export interface ConfrontReply {
  clash: Clash;
  landed: string[];
  ai_note: string | null;
  view: ConfrontView;
  snapshot: LiveSnapshot;
}

/** Everything known about one fixture (played or still to come). */
export interface MatchDetails {
  fixture: FixtureRow;
  played: boolean;
  competition: string;
  day: string;
  kickoff: string;
  kickoff_note: string;
  venue: string;
  capacity: number;
  days_away: number;
  conditions: MatchConditions | null;
  forecast_confidence: number | null;
  referee_known: boolean;
  half_time: [number, number] | null;
  goals: MatchGoalLine[];
  events: MatchEventLine[];
  stats: [ResultStatsView, ResultStatsView] | null;
  cards: [[number, number], [number, number]];
  formations: [string, string] | null;
  lineups: [MatchLineupLine[], MatchLineupLine[]];
  player_of_match: MatchLineupLine | null;
  standing: [MatchStanding | null, MatchStanding | null];
  meetings: MatchMeeting[];
  scorers: [MatchScorer[], MatchScorer[]];
  absent: [MatchAbsent[], MatchAbsent[]];
  notes: string[];
}
export interface ResultStatsView {
  possession: number;
  shots: number;
  on_target: number;
  xg: number;
  passes: number;
  pass_pct: number;
  tackles: number;
  fouls: number;
  corners: number;
}
export interface MatchGoalLine {
  minute: number;
  stoppage: number;
  team: number;
  player_id: Id;
  player: string;
  assist_id: Id | null;
  assist: string | null;
  penalty: boolean;
  own_goal: boolean;
  score: [number, number];
}
export interface MatchEventLine {
  minute: number;
  team: number;
  kind: "yellow" | "red" | "sub" | "injury";
  player_id: Id;
  player: string;
  other_id: Id | null;
  other: string | null;
}
export interface MatchLineupLine {
  id: Id;
  name: string;
  number: number;
  position: string;
  started: boolean;
  minutes: number;
  rating: number;
  goals: number;
  assists: number;
  yellow: boolean;
  red: boolean;
  on: number | null;
  off: number | null;
  team: number;
}
export interface MatchStanding {
  position: number;
  played: number;
  points: number;
  goals_for: number;
  goals_against: number;
  form: string;
}
export interface MatchMeeting {
  fixture_id: number | null;
  date: string;
  competition_id?: Id | null;
  intl_key?: string | null;
  competition: string;
  home_id: Id;
  home: string;
  away_id: Id;
  away: string;
  home_goals: number;
  away_goals: number;
}
export interface MatchScorer {
  id: Id;
  name: string;
  goals: number;
  assists: number;
}
export interface MatchAbsent {
  id: Id;
  name: string;
  reason: string;
}

/** A match kept in full (see Matches > Saved matches). */
export interface SavedMatchInfo {
  id: string;
  title: string;
  date: string;
  fixture_id: number;
  competition: string;
  round: string;
  home: string;
  away: string;
  home_id: Id;
  away_id: Id;
  home_goals: number;
  away_goals: number;
  has_replay: boolean;
  bytes: number;
}

export interface SavedMatch {
  info: SavedMatchInfo;
  played: PlayedMatch;
}

export interface LastMatchState {
  can_save: boolean;
  fixture_id: number | null;
  saved: string | null;
}
