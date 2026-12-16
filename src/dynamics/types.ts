// Types for the squad dynamics screen (fsw-core career::dynamics).
import type { Id, Position } from "../types";

export type Tier = "team_leader" | "highly_influential" | "influential" | "other";
export type CommitStatus = "open" | "kept" | "broken" | "done";

export interface Factor {
  key: string;
  label: string;
  value: number;
  note: string;
}

export interface DynPlayer {
  id: Id;
  name: string;
  position: Position;
  age: number;
  number: number | null;
  tier: Tier;
  influence: number;
  captain: boolean;
  years_at_club: number;
  happiness: number;
  mood_word: string;
  trend: number;
  heading: number;
  factors: Factor[];
  clique: number | null;
  role: string;
  on_loan: boolean;
}

export interface Clique {
  id: number;
  name: string;
  bond: string;
  leader: Id;
  members: Id[];
  mood: number;
}

export interface PromiseView {
  id: number;
  player: Id;
  name: string;
  text: string;
  made: string;
  due: string | null;
  status: CommitStatus;
  progress: string | null;
  tier: Tier;
  watchers: string[];
}

export interface Week {
  date: string;
  happiness: number;
  cohesion: number;
}

export interface DynLog {
  date: string;
  text: string;
  tone: number;
  player: Id | null;
}

export interface MentoringGroupView {
  id: number;
  mentor_id: Id;
  mentor_name: string;
  mentees: [Id, string, number][];
  started: string;
}

export interface DynamicsView {
  available: boolean;
  happiness: number;
  mood_word: string;
  cohesion: number;
  cohesion_word: string;
  captain: Id | null;
  players: DynPlayer[];
  cliques: Clique[];
  fringe: Id[];
  promises: PromiseView[];
  asking: [Id, string, string][];
  mentoring?: MentoringGroupView[];
  mentoring_delegated?: boolean;
  mentoring_staff?: string | null;
  weeks: Week[];
  log: DynLog[];
}
