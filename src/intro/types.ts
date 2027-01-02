import type { Id, KitView, MatchLook } from "../types";

export type Gender = "male" | "female" | "non_binary" | "unsaid";
export type Background = "ex_pro" | "coach" | "business" | "newcomer";

/** How the manager looks. Careers from before the appearance editor only have a skin tone, hair and the seed. */
export type Look = Omit<MatchLook, "build"> & { build?: string | null; face_seed: number };

export interface Profile {
  first_name: string;
  last_name: string;
  birth_date: string | null;
  gender: Gender;
  birth_city: string;
  birth_country: string;
  nationality: string;
  background: Background;
  look: Look;
  started?: string | null;
  wage_weekly?: number;
  contract_until?: string | null;
}

export interface LeagueChoice {
  id: Id;
  name: string;
  nation: string;
  nation_name: string;
  tier: number | null;
  clubs: number;
  players: number;
  playable: boolean;
  default_on: boolean;
}

export interface ClubChoice {
  id: Id;
  name: string;
  town: string;
  kit: KitView;
  competition_id: Id;
  competition: string;
  nation_name: string;
  tier: number;
  reputation: number;
  stadium: string;
  capacity: number;
  squad_strength: number;
  squad_value: number;
  balance: number;
  transfer_budget: number;
  wage_budget: number;
  expected_position: number;
  league_size: number;
  expectation: string;
  owner_wealth: number;
  price: number;
}

export interface Bond {
  who: { kind: string; id?: number };
  name: string;
  role: string;
  trust: number;
  respect: number;
  word: string;
}

export interface MyProfile {
  profile: Profile;
  name: string;
  age: number | null;
  role: string;
  club: string;
  background: string;
  before: string;
  reputation: number;
  reputation_word: string;
  days_in_job: number;
  stints: { club: string; role: string; from: string | null; to: string | null; seasons: { year: number; competition: string; position: number }[] }[];
  trophies: { year: number; name: string }[];
  bonds: Bond[];
  board_confidence: number;
  job_security: string;
  wage_weekly: number;
  contract_until: string | null;
  savings: number;
  money_log: { date: string; text: string; amount: number }[];
  owner_wealth: number | null;
}

export interface RetirementSummary {
  name: string;
  role: string;
  club: string;
  days_in_job: number;
  clubs_managed: number;
  seasons_managed: number;
  trophies: { year: number; name: string }[];
  reputation: number;
  reputation_word: string;
  date: string;
}

export interface ResignResult {
  message: string;
  header: import("../types").CareerHeader;
}

export interface RetireResult {
  summary: RetirementSummary;
  header: import("../types").CareerHeader;
}

export interface FoundServer {
  provider: string;
  base_url: string;
  models: string[];
}

export const BACKGROUNDS: { key: Background; title: string; body: string }[] = [
  { key: "ex_pro", title: "Former professional", body: "You played the game. Players respect you from day one; the press remember your playing days." },
  { key: "coach", title: "Career coach", body: "You came up through the coaching badges. Staff see a fellow professional." },
  { key: "business", title: "Businessperson", body: "You made your money outside football. Boards listen; the dressing room is not sure yet." },
  { key: "newcomer", title: "Newcomer", body: "Nobody knows your name. Everything you earn, you earn here." },
];
