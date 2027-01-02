// Mirrors fsw-core career/facilities.rs.
import type { Estate, Layout } from "./estate/layout";
import type { DugoutStaff, Fact, Id, KitView, MatchBrand, MatchLook, MatchPlayer, Replay, SheetKit, Stadium, TeamSheet } from "../types";

export type FacilityKind =
  | "stadium"
  | "pitch"
  | "training_ground"
  | "training_equipment"
  | "gym"
  | "medical_centre"
  | "locker_room"
  | "office"
  | "canteen"
  | "guest_house"
  | "team_bus"
  | "club_shop";

export type FacilityAction = "repair" | "upgrade" | "downgrade" | "remove";
export type SituationAnswer = "fix" | "patch" | "leave";

export interface ActionOption {
  action: FacilityAction;
  label: string;
  /** Negative: the club gets money back. */
  cost: number;
  on_the_spot: boolean;
  blocked: string | null;
}

export interface Project {
  kind: FacilityKind;
  action: FacilityAction;
  to_level: number;
  cost: number;
  started: string;
  done: string;
}

export interface FacilityRow {
  kind: FacilityKind;
  name: string;
  description: string;
  affects: string;
  level: number;
  level_name: string;
  usual: number;
  condition: number;
  condition_word: string;
  built: number;
  optional: boolean;
  building: boolean;
  places: string[];
  work: Project | null;
  waiting: number | null;
  actions: ActionOption[];
}

export interface ProposalRow {
  id: number;
  kind: FacilityKind | null;
  label: string;
  cost: number;
  proposed: string;
  meeting: string | null;
}

export interface SituationRow {
  id: number;
  kind: FacilityKind;
  date: string;
  place: string;
  from: string;
  staff_id: Id | null;
  title: string;
  text: string;
  fix_cost: number;
  patch_cost: number;
  expires: string;
  place_title: string;
  fix_to_board: boolean;
  days_left: number;
}

export interface Statue {
  id: number;
  honouree: string;
  role: string;
  built_date: string;
  cost: number;
}

export interface SatelliteAcademy {
  id: number;
  nation: string;
  nation_name: string;
  city: string;
  built_date: string;
  cost: number;
  upkeep_weekly: number;
}

export interface SatelliteOption {
  nation: string;
  nation_name: string;
  city: string;
  youth_rating: number;
  build_cost: number;
  upkeep_weekly: number;
}

export interface FacilitiesView {
  estate?: Estate;
  club: string;
  seat: "owner" | "director" | "manager";
  can_act: boolean;
  spot_limit: number;
  balance: number;
  upkeep_weekly: number;
  training_ground: string;
  stadium: Stadium | null;
  facilities: FacilityRow[];
  proposals: ProposalRow[];
  situations: SituationRow[];
  projects: Project[];
  statues?: Statue[];
  satellites?: SatelliteAcademy[];
  statue_cost?: number;
  statue_candidates?: [string, string][];
  satellite_options?: SatelliteOption[];
  log: [string, string][];
  training_factor: number;
  rules: string[];
}

export type FacilitiesChange =
  | { kind: "stadium_design"; club:number; plan:import("./estate/stadium").StandPlan; expected:number }
  | { kind: "masterplan"; club:number; revision:number; layout:Layout; expected:number }
  | { kind: "act"; facility: FacilityKind; action: FacilityAction }
  | { kind: "withdraw"; id: number }
  | { kind: "book_meeting" }
  | { kind: "answer"; id: number; answer: SituationAnswer };

export interface FacilitiesResult {
  message: string;
  view: FacilitiesView;
}

export interface InfoPerson {
  role: string;
  name: string;
  link: "staff" | "player" | "owner" | "you";
  id: Id;
}

export interface ClubInfo {
  id: Id;
  name: string;
  short_name: string;
  nickname: string;
  code: string;
  founded: number;
  age_years: number;
  town: string;
  region: string;
  country: string;
  population_k: number | null;
  competition: string;
  tier: number;
  reputation: number;
  fan_base: number;
  colours: string[];
  stadium: Stadium | null;
  training_ground: string;
  people: InfoPerson[];
  rivals: [Id, string][];
  attendance: { home_games: number; average: number; best: number; fill_pct: number };
  facilities: [string, string, string][];
  seasons_in_career: number;
  trophies: number;
  kit: KitView;
  away_kit: KitView;
  details?: Fact[];
}

// Mirrors fsw-core career/training_ground.rs.

/** What there is to see in one hour. */
export type GroundScene = "ball" | "match" | "endurance" | "speed" | "recovery" | "gym" | "indoors" | "break";
export type GroundTask = "train" | "recover" | "physio" | "away";

/** The first team, the U21s or the U18s. */
export type GroundTeam = "senior" | "reserve" | "youth";
/** The academy teams, as people call them. */
export const academyTeams = { reserve: "U21", youth: "U18" } as const;
export type AcademyTeam = keyof typeof academyTeams;

export interface GroundSession {
  /** Minutes after midnight. */
  start: number;
  session: string;
  name: string;
  scene: GroundScene;
  /** Why there is nobody to watch, if so. */
  empty: string | null;
  /** What each player does, in the order of `players`, and a note about it. */
  tasks: [GroundTask, string][];
}

export interface GroundPlayer {
  player: MatchPlayer;
  look: MatchLook;
  sharpness: number;
  freshness: "fresh" | "tiring" | "jaded";
  /** -100 to 100. */
  mood: number;
  mood_word: string;
  injury_days: number;
}

export interface TrainingGroundView {
  club_id: Id;
  name: string;
  date: string;
  /** The time now, in minutes after midnight. */
  minute: number;
  /** Why there is no training all day, if so. */
  closed: string | null;
  /** Level of the gym. 0 when the club has none. */
  gym: number;
  sessions: GroundSession[];
  players: GroundPlayer[];
  /** The manager is among them when the user is not. */
  staff: (Omit<DugoutStaff, "station"> & { station: DugoutStaff["station"] | "manager" })[];
  kit_primary: string;
  kit_secondary: string;
  kit: SheetKit;
  brand: MatchBrand | null;
}

// Mirrors fsw-core career/canteen.rs
export interface CanteenTable {
  name: string;
  /** What keeps them together, or why somebody sits alone. */
  note: string;
  /** Ids in the order of the chairs: of staff at the staff table, of players at the others. */
  seats: Id[];
  staff: boolean;
  alone: boolean;
  /** -100 to 100. */
  mood: number;
  mood_word: string;
  /** The user has already eaten here today. */
  visited: boolean;
}

export interface Canteen {
  club_id: Id;
  /** Name of the club. */
  club: string;
  date: string;
  /** The time now, in minutes after midnight. */
  minute: number;
  /** When the first team eats today. */
  lunch: number | null;
  /** Why nobody eats here today, if so. */
  closed: string | null;
  /** Why the user can't join a table now, if so. */
  not_now: string | null;
  level: number;
  level_name: string;
  condition: number;
  /** What the food does to overnight recovery: 1.02 is 2% faster. */
  recovery: number;
  /** -2 to 2 points of happiness. */
  morale: number;
  players: GroundPlayer[];
  staff: DugoutStaff[];
  tables: CanteenTable[];
  /** Who is not here, and where he is. */
  away: [id: Id, name: string, doing: string][];
  kit_primary: string;
  kit_secondary: string;
  kit: SheetKit;
  brand: MatchBrand | null;
}

/** An hour in which an academy team is on the pitch or in the gym and the user is free to watch. */
export interface VisitHour {
  date: string;
  /** Minutes after midnight. */
  minute: number;
  name: string;
  scene: GroundScene;
}

export interface Practice {
  home: TeamSheet;
  away: TeamSheet;
  /** Players of the other academy teams who make up the numbers. */
  guests: GroundPlayer[];
  replay: Replay;
}

// Mirrors fsw-core career/press_board.rs
/** What the club puts up in its press room. */
export interface PressBoard {
  club_id: Id;
  name: string;
  /** 1 to 100 */
  reputation: number;
  kit_primary: string;
  kit_secondary: string;
  kit: SheetKit;
  brand: MatchBrand | null;
}
