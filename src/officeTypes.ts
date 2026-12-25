/** Types for the club office: sponsorship, the news desk and the calendar. */
import type { FixtureRow, Id } from "./types";

export type Slot = "shirt_front" | "kit_supplier" | "stadium_naming" | "shirt_sleeve" | "training_wear" | "official_partner";
export type SponsorSize = "local" | "regional" | "national" | "global";
export type BonusKind = "title" | "promotion" | "cup_win" | "top_half" | "survival";
export type CommercialRole = "commercial_director" | "partnerships_manager" | "marketing_manager";

export interface Bonus {
  kind: BonusKind;
  amount: number;
}

export interface SponsorDealView {
  id: number;
  slot: Slot;
  sponsor_id: number;
  annual: number;
  starts: string;
  ends: string;
  bonuses: Bonus[];
  bonus_paid: number;
  sponsor: string;
  industry: string;
  size: SponsorSize;
  slot_title: string;
  running: boolean;
}

export interface SponsorOfferView {
  id: number;
  slot: Slot;
  sponsor_id: number;
  annual: number;
  years: number;
  bonuses: Bonus[];
  made: string;
  expires: string;
  countered: boolean;
  note: string;
  sponsor: string;
  industry: string;
  size: SponsorSize;
  slot_title: string;
  typical: number;
}

export interface SlotView {
  slot: Slot;
  title: string;
  current: SponsorDealView | null;
  next: SponsorDealView | null;
  offers: SponsorOfferView[];
  needs_sponsor: boolean;
  typical: number;
  note?: string | null;
}

export interface CommercialStaffView {
  id: number;
  role: CommercialRole;
  negotiation: number;
  network: number;
  marketing: number;
  wage_weekly: number;
  contract_until: string | null;
  appearance: import("./components/Face").FaceLook;
  name: string;
  age: number;
  role_title: string;
  skill: number;
}

export interface BonusPaid {
  year: number;
  sponsor: string;
  kind: BonusKind;
  amount: number;
}

export interface CommercialView {
  can_manage: boolean;
  pot: number;
  weekly_sponsorship: number;
  weekly_shop: number;
  weekly_wages: number;
  slots: SlotView[];
  staff: CommercialStaffView[];
  vacancies: string[];
  candidates: CommercialStaffView[];
  bonuses: BonusPaid[];
  past: SponsorDealView[];
  roles: [CommercialRole, string, string][];
}

export type CommercialAction =
  | { kind: "accept"; offer_id: number }
  | { kind: "reject"; offer_id: number }
  | { kind: "counter"; offer_id: number; percent: number }
  | { kind: "hire"; candidate_id: number }
  | { kind: "dismiss"; staff_id: number }
  | { kind: "extend"; staff_id: number };

export type NewsCategory = "match" | "transfer" | "rumour" | "injury" | "discipline" | "manager" | "competition" | "club" | "award" | "press";
export type RumourStatus = "open" | "confirmed" | "denied";

export interface RumourView {
  player_id: Id;
  player: string;
  from: Id | null;
  from_name: string;
  to: Id;
  to_name: string;
  status: RumourStatus;
  reliability: number;
  outcome: string;
  settled: string | null;
  /** Once settled: whether a club really did make an approach. */
  real_interest: boolean | null;
}

export interface NewsView {
  id: number;
  date: string;
  category: NewsCategory;
  headline: string;
  body: string;
  source: string;
  clubs: [Id, string][];
  players: [Id, string][];
  importance: number;
  ours: boolean;
  read: boolean;
  rumour: RumourView | null;
}

export interface NewsFeed {
  items: NewsView[];
  categories: [NewsCategory, string][];
  unread_ours: number;
  open_rumours_ours: number;
}

export type EventKind =
  | "match"
  | "press"
  | "board"
  | "window"
  | "season"
  | "cup"
  | "award"
  | "contract"
  | "transfer"
  | "payment"
  | "scouting"
  | "sponsor"
  | "birthday"
  | "reminder"
  | "meeting"
  | "plan";

export interface CalendarEvent {
  date: string;
  kind: EventKind;
  title: string;
  detail: string;
  mine: boolean;
  fixture: FixtureRow | null;
  reminder_id: number | null;
}

export interface CalendarDay {
  date: string;
  weekday: number;
  events: CalendarEvent[];
}

export interface Reminder {
  id: number;
  date: string;
  text: string;
  stop: boolean;
  fired: boolean;
}

export interface CalendarView {
  year: number;
  month: number;
  today: string;
  days: CalendarDay[];
  agenda: CalendarEvent[];
  reminders: Reminder[];
  season_start: string;
  season_end: string;
}

/** A sponsor company (the same brands in every new career). */
export interface Company {
  id: number;
  name: string;
  industry: string;
  size: SponsorSize;
  /** Brand colours, main first (#rrggbb). */
  colours: string[];
  /** A few words about the logo, for the image studio. */
  logo: string;
  deleted: boolean;
  stars: number;
  size_title: string;
  kit_maker: boolean;
  clubs: { club_id: Id; club: string; slot: Slot; slot_title: string }[];
  yours: string[];
}

export interface Companies {
  companies: Company[];
  industries: string[];
  catalogue: boolean;
}

export type CompanyAction =
  | { kind: "save"; id: number; name: string; industry: string; size: SponsorSize; colours: string[]; logo: string }
  | { kind: "delete"; id: number };
