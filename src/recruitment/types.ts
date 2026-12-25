// Mirrors fsw-core career/recruit.rs and career/club_page.rs.
import type {
  Club,
  DealKind,
  FixtureRow,
  Id,
  KitView,
  MarketPlayer,
  OwnerView,
  Position,
  Search,
  Stadium,
} from "../types";

export type StaffRole =
  | "manager"
  | "assistant_manager"
  | "coach"
  | "goalkeeping_coach"
  | "fitness_coach"
  | "physio"
  | "scout"
  | "analyst"
  | "youth_coach"
  | "director_of_football"
  | "technical_director"
  | "head_of_youth_development"
  | "loan_manager"
  | "chief_scout"
  | "recruitment_analyst"
  | "head_performance_analyst"
  | "set_piece_coach"
  | "sports_scientist"
  | "head_of_sports_science"
  | "head_physio";

export const STAFF_ROLES: [StaffRole, string][] = [
  ["assistant_manager", "Assistant manager"],
  ["coach", "Coach"],
  ["goalkeeping_coach", "Goalkeeping coach"],
  ["fitness_coach", "Fitness coach"],
  ["physio", "Physio"],
  ["scout", "Scout"],
  ["analyst", "Performance analyst"],
  ["youth_coach", "Youth coach"],
  ["director_of_football", "Director of football"],
  ["technical_director", "Technical director"],
  ["head_of_youth_development", "Head of youth development"],
  ["loan_manager", "Loan manager"],
  ["chief_scout", "Chief scout"],
  ["recruitment_analyst", "Recruitment analyst"],
  ["head_performance_analyst", "Head performance analyst"],
  ["set_piece_coach", "Set-piece coach"],
  ["sports_scientist", "Sports scientist"],
  ["head_of_sports_science", "Head of sports science"],
  ["head_physio", "Head physio"],
  ["manager", "Manager"],
];

export function roleName(r: string): string {
  return STAFF_ROLES.find(([k]) => k === r)?.[1] ?? r;
}

export type Focus =
  | { kind: "competition"; id: Id }
  | { kind: "club"; id: Id }
  | { kind: "region"; name: string }
  | { kind: "free_agents" }
  | { kind: "youth" }
  | { kind: "everywhere" }
  | { kind: "nation"; code: string }
  | { kind: "match"; fixture: number }
  | { kind: "tournament"; key: string; nation?: string | null };

export type Target = "first_team" | "squad" | "prospect" | "any";

export interface Brief {
  position: Position | null;
  min_age: number | null;
  max_age: number | null;
  max_value: number | null;
  max_wage?: number | null;
  target: Target;
}

export interface Assignment {
  id: number;
  scout_id: Id;
  focus: Focus;
  brief: Brief;
  started: string;
  until: string | null;
  watched: number;
  focus_text: string;
  scout: string;
}

export interface ScoutView {
  id: Id;
  name: string;
  age: number;
  judging_ability: number;
  judging_potential: number;
  adaptability: number;
  assignment: Assignment | null;
}

export type Grade = "A" | "B" | "C" | "D";

export interface ReportRow {
  player: MarketPlayer;
  knowledge: number;
  graded: boolean;
  grade: Grade;
  grade_text: string;
  current_stars: number;
  potential_stars: number;
  scout: string;
  date: string;
  new: boolean;
}

export interface RecruitView {
  can_act: boolean;
  scouts: ScoutView[];
  assignments: Assignment[];
  reports: ReportRow[];
  new_reports: number;
  shortlist: ReportRow[];
  pending: [Id, string, string][];
  competitions: [Id, string][];
  regions: string[];
  squad_level: number;
  judging: [number, number];
}

export interface FullReport extends ReportRow {
  nationality: string;
  foot: "left" | "right" | "both";
  height_cm: number;
  other_positions: Position[];
  pros: string[];
  cons: string[];
  personality: string[];
  verdict: string;
  asking_price: number | null;
  interest: string | null;
  expected_wage: number | null;
  season: [number, number, number, number | null] | null;
}

export interface PlayerSearch extends Search {
  nationality?: string | null;
  foot?: "left" | "right" | null;
  any_position?: boolean;
  max_wage?: number | null;
  contract_months?: number | null;
  min_potential?: number | null;
  min_knowledge?: number | null;
  youth?: boolean;
  competition_id?: Id | null;
  club_id?: Id | null;
  attribute?: [string, number] | null;
  /** Several attribute minimums; a player must meet them all. */
  attributes?: [string, number][];
  /** Any of these positions (picked on the pitch). */
  positions?: Position[];
  /** Include your own players. */
  include_own?: boolean;
  /** Only players who would come and whom the club can afford. */
  realistic?: boolean;
  /** Only players currently eligible for a Bosman pre-contract approach by your club. */
  bosman_only?: boolean;
}

export interface Paging {
  page: number;
  per_page?: number;
  sort?: string;
  asc?: boolean;
}

export interface SearchPage {
  rows: SearchRow[];
  total: number;
  page: number;
  per_page: number;
}

export interface SearchRow extends ReportRow {
  nationality: string;
  other_positions: Position[];
  squad: "senior" | "youth";
}

export interface StaffAttributes {
  coaching: number;
  tactical: number;
  man_management: number;
  motivation: number;
  judging_ability: number;
  judging_potential: number;
  medical: number;
  fitness: number;
  youth_development: number;
  discipline: number;
  attacking?: number;
  defending?: number;
  possession?: number;
  technical?: number;
  set_pieces?: number;
  gk_distribution?: number;
  gk_handling?: number;
  gk_shot_stopping?: number;
  determination?: number;
  authority?: number;
  judging_staff?: number;
  negotiating?: number;
  analysing_data?: number;
  judging_player_data?: number;
  judging_team_data?: number;
  presenting_data?: number;
  sports_science?: number;
}

export interface StaffSearch {
  name?: string | null;
  role?: StaffRole | null;
  free_only?: boolean;
  shortlist?: boolean;
  min_rating?: number | null;
  max_age?: number | null;
}

export interface StaffCandidate {
  id: Id;
  name: string;
  age: number;
  nationality: string;
  role: StaffRole;
  reputation: number;
  rating: number;
  attributes: StaffAttributes;
  adaptability: number;
  club_id: Id | null;
  club: string;
  wage: number | null;
  contract_expires: string | null;
  demand: number;
  compensation: number;
  willing: boolean;
  note: string;
  shortlisted: boolean;
  own: boolean;
  preferred_formation: string;
  preferred_style: string;
}

export interface ClubPlayer extends MarketPlayer {
  nationality: string;
  other_positions: Position[];
  squad_number: number | null;
  knowledge: number;
  apps: number;
  goals: number;
  assists: number;
  average_rating: number | null;
  injured: boolean;
  loan_club: [Id, string] | null;
}

export interface ClubStaffRow {
  id: Id;
  name: string;
  age: number;
  nationality: string;
  role: StaffRole;
  reputation: number;
  rating: number;
  contract_expires: string | null;
  preferred_formation: string;
  preferred_style: string;
}

export interface ClubSeason {
  year: number;
  competition_id?: Id | null;
  competition: string;
  position: number | null;
  champions: boolean;
  promoted: boolean;
  relegated: boolean;
  cups: string[];
}

export interface ClubRecords {
  top_scorer: [Id, string, number] | null;
  most_apps: [Id, string, number] | null;
  youngest_player: [Id, string, number] | null;
  record_fee_paid: [Id, string, number, string] | null;
  record_fee_received: [Id, string, number, string] | null;
}

export interface ClubMove {
  date: string;
  player_id: Id;
  player: string;
  incoming: boolean;
  other_id: Id | null;
  other: string;
  kind: DealKind;
  fee: number;
}

export interface ClubPage {
  club: Club & { stadium_id: Id; rival_ids: Id[] };
  own: boolean;
  kit: KitView;
  away_kit: KitView;
  competition_id: Id;
  competition: string;
  reputation_word: string;
  standing: {
    competition_id: Id;
    competition: string;
    position: number;
    of: number;
    played: number;
    points: number;
    goal_difference: number;
    form: string;
  } | null;
  expected_position: number | null;
  manager: [Id, string] | null;
  stadium: (Stadium & { town: string; surface: string }) | null;
  owner: OwnerView | null;
  location: {
    town: string;
    region: string;
    country: string;
    population_k: number | null;
    half: string | null;
    neighbours: [Id, string, number][];
  };
  rivals: [Id, string][];
  finances: {
    balance: number;
    wage_budget_weekly: number;
    transfer_budget: number;
  } | null;
  finance_word: string;
  wage_bill_weekly: number;
  squad_value: number;
  average_age: number;
  squad: ClubPlayer[];
  reserves?: ClubPlayer[];
  youth: ClubPlayer[];
  loaned_out: ClubPlayer[];
  staff: ClubStaffRow[];
  fixtures: FixtureRow[];
  history: ClubSeason[];
  honours: { competition_id?: Id | null; competition: string; years: number[] }[];
  moves: ClubMove[];
  biggest_win: FixtureRow | null;
  worst_defeat: FixtureRow | null;
  records?: ClubRecords;
  can_scout: boolean;
  scouted_by: string | null;
}
