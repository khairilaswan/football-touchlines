import type { Id } from "../types";
import type { StaffRole } from "../recruitment/types";

export type Department =
  | "management"
  | "coaching"
  | "medical"
  | "recruitment"
  | "youth";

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
  [key: string]: number;
}

export interface StaffRow {
  id: Id;
  name: string;
  age: number;
  nationality: string;
  role: StaffRole;
  role_title: string;
  department: Department;
  reputation: number;
  rating: number;
  best_role: StaffRole;
  best_rating: number;
  attributes: StaffAttributes;
  wage: number | null;
  expires: string | null;
  months_left: number | null;
  duties: string[];
  coaches: string[];
  flags: string[];
  is_me: boolean;
}

export interface Slot {
  role: StaffRole;
  title: string;
  have: number;
  limit: number;
}

export interface DepartmentView {
  department: Department;
  title: string;
  staff: StaffRow[];
  strength: number;
  rank: number;
  clubs: number;
}

export interface StaffView {
  departments: DepartmentView[];
  slots: Slot[];
  staff_wages: number;
  player_wages: number;
  wage_budget: number;
  wage_room: number;
  can_manage: boolean;
  auto_renew: boolean;
  expiring: number;
}

export interface Ask {
  wage: number;
  years: number;
  rounds_left: number;
}

export interface RoleFit {
  role: StaffRole;
  title: string;
  rating: number;
  open: boolean;
}

export interface StaffProfile {
  row: StaffRow;
  fits: RoleFit[];
  ask: Ask | null;
  preferred_formation: string;
  preferred_style: string;
  release_cost: number;
  can_manage: boolean;
  sheet: import("../attributes/AttributeSheet").SheetGroup[];
  /** What the job is for, in a sentence. */
  job: string;
  /** Duties someone in this job can be handed on the Responsibilities screen. */
  can_do: string[];
}

export interface StaffResult {
  message: string;
  view: StaffView;
}
