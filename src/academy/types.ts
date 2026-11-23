import type { Id } from "../types";

export type Facility = "training" | "recruitment" | "junior";

export interface FacilityRow {
  key: Facility;
  name: string;
  description: string;
  level: number;
  level_name: string;
  /** The usual level for the club's division. */
  usual: number;
  effect: string;
  next_cost: number | null;
  next_days: number | null;
}

export interface CoachRow {
  id: Id;
  name: string;
  rating: number;
  youth_development: number;
  coaching: number;
  judging_potential: number;
  head: boolean;
}

export interface YouthRow {
  id: Id;
  name: string;
  age: number;
  position: string;
  nationality: string;
  ability: number;
  stars: number;
  view: string;
  first_team: boolean;
  decision_due: boolean;
  intake_year: number | null;
}

export interface Project {
  facility: Facility;
  level: number;
  cost: number;
  started: string;
  done: string;
}

export interface Request {
  facility: Facility;
  level: number;
  cost: number;
  asked: string;
  decide_on: string;
}

export interface Preview {
  year: number;
  date: string;
  grade: string;
  by: string;
}

export interface IntakeRow {
  year: number;
  date: string;
  grade: string;
  /** id, name, still at the club, in the senior squad */
  players: [Id, string, boolean, boolean][];
}

export interface AcademyView {
  club: string;
  has_academy: boolean;
  can_build: boolean;
  owner: boolean;
  can_coach: boolean;
  can_decide: boolean;
  can_name_head: boolean;
  balance: number;
  upkeep: number;
  facilities: FacilityRow[];
  project: Project | null;
  project_days_left: number;
  request: Request | null;
  refused_until: string | null;
  head: CoachRow | null;
  head_named: boolean;
  coaches: CoachRow[];
  quality: number;
  growth_pct: number;
  players_per_coach: number;
  plan: string;
  /** key, name, description */
  plans: [string, string, string][];
  /** Monday to Sunday, the sessions of each day. */
  sessions: string[][];
  players: YouthRow[];
  preview: Preview | null;
  preview_label: string | null;
  next_preview: string;
  next_intake: string;
  intakes: IntakeRow[];
  log: [string, string][];
}

export type AcademyChange =
  | { kind: "upgrade"; facility: Facility }
  | { kind: "head"; staff_id: Id | null }
  | { kind: "plan"; key: string }
  | { kind: "first_team"; player_id: Id; on: boolean }
  | { kind: "promote"; player_id: Id }
  | { kind: "release"; player_id: Id };

export interface AcademyResult {
  message: string;
  view: AcademyView;
}
