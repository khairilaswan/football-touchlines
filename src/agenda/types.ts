import type { AcademyTeam } from "../facilities/types";
import type { Id, Stop } from "../types";

export type Place = "office" | "training_ground" | "academy" | "boardroom" | "press_room" | "stadium" | "town" | "home" | "hotel";
export type Slot = "morning" | "afternoon" | "evening";
export type Kind =
  | "training"
  | "academy"
  | "office"
  | "day_off"
  | "club_meeting"
  | "board_meeting"
  | "team_meeting"
  | "press_conference"
  | "trip"
  | "travel"
  | "club_event"
  | "media_spot"
  | "appointment";
export type Topic =
  | "rally"
  | "praise_effort"
  | "demand_more"
  | "clear_the_air"
  | "set_targets"
  | "game_plan"
  | "match_review"
  | "leadership_check"
  | "progress"
  | "ask_funds"
  | "ambitions"
  | "window_strategy"
  | "training_review"
  | "recruitment"
  | "medical"
  | "match_prep_brief"
  | "match_debrief"
  | "youth_pathway"
  | "face_press"
  | "tunnel_word"
  | "back_the_manager"
  | "announce"
  | "calm_things"
  | "facilities";
export type Word = "encourage" | "praise" | "ask_how" | "challenge";
export type Status = "planned" | "done" | "missed" | "cancelled";

export type Who =
  | { kind: "user" }
  | { kind: "player"; id: Id }
  | { kind: "staff"; id: Id }
  | { kind: "owner"; id: Id }
  | { kind: "agent"; id: Id }
  | { kind: "journalist"; id: Id }
  | { kind: "referee"; id: Id };

export const whoKey = (w: Who) => (w.kind === "user" ? "user" : `${w.kind}:${w.id}`);

export interface Now {
  date: string;
  slot: Slot;
  place: Place;
  day_over: boolean;
  /** Minutes after midnight. */
  minute: number;
  away: Spot | null;
}

export type DayStart =
  | { mode: "first_event" }
  | { mode: "custom"; minute: number; place: Place };

export interface DayStartPreview {
  minute: number;
  clock: string;
  place: Place;
  reason: string;
}

export interface Spot {
  town: string;
  region: string;
  nation: string;
  club: Id | null;
}

export type Mode = "local" | "car" | "train" | "plane";

export const MODE_WORD: Record<Mode, string> = { local: "across town", car: "by car", train: "by train", plane: "by plane" };

/** "2h 05m", "40 min". */
export const duration = (m: number) => (m < 60 ? `${m} min` : `${Math.floor(m / 60)}h ${String(m % 60).padStart(2, "0")}m`);

export interface Destination {
  club_id: Id;
  name: string;
  town: string;
  nation: string;
  km: number;
  minutes: number;
  mode: Mode;
}

export interface ScoutMatch {
  fixture_id: number;
  date: string;
  home_id: Id;
  away_id: Id;
  home_name: string;
  away_name: string;
  competition: string;
  town: string;
  km: number;
  minutes: number;
  mode: Mode;
  kickoff: string;
  today: boolean;
  tags: string[];
}

/** What Continue is about to take the player to. */
export interface Upcoming {
  /** The diary entry; null for the trip home. */
  entry: number | null;
  title: string;
  /** "14:00": when it starts, or when the player sets off home. */
  starts: string;
  place: Place;
  town: string;
  /** Minutes to get there from here. */
  travel: number;
  people: string[];
  meeting: boolean;
  home: boolean;
  /** A meeting someone holds for the player if the player does not go. */
  auto: boolean;
  /** Who would hold the meeting instead. */
  chair: string | null;
}

/** A meeting under way: Continue waits until the player deals with it. */
export interface Ongoing {
  entry: number;
  title: string;
  place: Place;
  started: string;
  ends: string;
  /** The meeting's conversation, while it is open. */
  conv: number | null;
  press: boolean;
  people: string[];
  /** Who would take it over. */
  chair: string;
  auto: boolean;
}

/** What happened at a meeting the player was not at. */
export interface Report {
  chair: string;
  chair_role: string;
  present: string[];
  topic: string;
  points: string[];
  outcome: string;
  effects: string[];
  follow_up: string[];
  /** False: nobody held it. */
  held: boolean;
}

/** What Continue did. */
export interface KnockInfo {
  who: Who;
  request_id: number;
  name: string;
}

export type Step =
  | { kind: "event"; text: string; entry: number | null; hold: boolean; knock?: KnockInfo }
  | ({ kind: "upcoming" } & Upcoming)
  | { kind: "match"; fixture_id: number }
  | ({ kind: "in_progress" } & Ongoing)
  | { kind: "day"; stop: Stop };

export interface PlaceInfo {
  place: Place;
  title: string;
  blurb: string;
  people: number;
  /** Minutes to get there from here. */
  minutes: number;
  /** In the town the player is in now. */
  here_town: boolean;
  /** True for event-driven rooms (boardroom, press room, stadium). */
  situational: boolean;
  /** Active or upcoming event here today (e.g. "Board meeting at 14:00"). */
  active_event: string | null;
  /** Helpful status when empty (e.g. "Opens at 08:30"). */
  status_hint: string | null;
  /** If there is an unplayed match today, minutes to reach the match stadium from this place. */
  minutes_to_match_stadium?: number | null;
}

/** Summary of today's unplayed match for live top-bar status and matchday guardrails. */
export interface TodayMatchInfo {
  fixture_id: number;
  opponent: string;
  /** Actual kick-off time in minutes after midnight (e.g. 750 = 12:30). */
  kickoff_minute: number;
  /** Formatted kick-off clock ("12:30"). */
  kickoff: string;
  /** Matchday arrival time (kick-off minus 60m, e.g. 690 = 11:30). */
  arrival_minute: number;
  /** Formatted arrival clock ("11:30"). */
  arrival: string;
  /** Town where today's match is played. */
  venue_town: string;
  away: boolean;
  /** Travel minutes to reach today's match stadium from the player's current location. */
  travel_to_stadium: number;
  /** True if currently at today's match stadium in the match venue town. */
  at_stadium: boolean;
  /** True if the player manages the club (late/absent penalties apply). */
  manages: boolean;
}

export interface PersonHere {
  who: Who;
  name: string;
  role: string;
  short_role: string;
  group: string;
  group_order: number;
  doing: string;
  injured: boolean;
  walk_in: boolean;
  spoken: boolean;
}

export interface EntryView {
  id: number;
  date: string;
  slot: Slot;
  kind: Kind;
  invitees: Who[];
  urgent: boolean;
  routine: boolean;
  auto: boolean;
  status: Status;
  outcome: string | null;
  alerted: boolean;
  club: Id | null;
  fixture: number | null;
  reached: boolean;
  /** Exact start, minutes after midnight (else the slot's time). */
  minute: number | null;
  at: Place | null;
  announced: boolean;
  /** The meeting's conversation, once opened. */
  conv: number | null;
  /** The player was told the day before. */
  warned: boolean;
  /** What happened, when someone else held it (or nobody did). */
  report: Report | null;
  routine_key?: string | null;
  label?: string | null;
  /** The academy team to watch, for a visit to the academy. */
  team?: AcademyTeam | null;
  title: string;
  place: Place;
  invitee_names: string[];
  topics: [Topic, string, string][];
}

export type Cadence =
  | { every: "weekly"; weekday: number }
  | { every: "weekly_if_quiet"; weekday: number }
  | { every: "fortnightly"; weekday: number }
  | { every: "twice_monthly" }
  | { every: "monthly" }
  | { every: "pre_match" }
  | { every: "match_prep" }
  | { every: "post_match" }
  | { every: "post_match_review" }
  | { every: "match_day" }
  | { every: "milestones" };

export type Attendance = "always" | "big_games" | "delegate";

export type RoutineCategory = "press" | "staff" | "squad" | "board" | "training";

export interface Routine {
  key?: string;
  kind: Kind;
  cadence: Cadence;
  slot: Slot;
  on: boolean;
  auto: boolean;
  /** What a delegate raises (null: what fits the moment). */
  topic: Topic | null;
  attendance?: Attendance;
  auto_trim?: boolean;
  window_boost?: boolean;
}

export type Preset = "recommended" | "hands_on" | "light" | "off";

/** One routine, explained. */
export interface RoutineCard {
  routine: Routine;
  category?: RoutineCategory;
  title: string;
  place: Place;
  meeting: boolean;
  blurb: string;
  topics: [Topic, string, string][];
  chair: string | null;
  /** The next ones booked: "Mon 16 Nov, 10:00". */
  next: string[];
  summary: string;
  allowed_cadences?: Cadence["every"][];
  supports_attendance?: boolean;
  supports_auto_trim?: boolean;
  supports_window_boost?: boolean;
  window_boost_active?: boolean;
  trimmed_note?: string | null;
}

export interface KindInfo {
  kind: Kind;
  title: string;
  place: Place;
  meeting: boolean;
  notice: number;
}

export interface SquadHourItem {
  minute: number;
  title: string;
  kind: "training" | "recovery" | "team_meeting" | "club_meeting";
  detail?: string | null;
}

export interface DayCell {
  date: string;
  slots: (string | null)[];
  entry_ids: (number | null)[];
  matchday: boolean;
  md_tag?: string | null;
  rest_day?: boolean;
  squad_hours?: SquadHourItem[];
  planned?: boolean;
  venue?: string;
  venue_key?: string;
  match_label?: string | null;
  match_kickoff?: number | null;
}

export interface VipArrival {
  id: string;
  who: Who;
  name: string;
  role: string;
  place: Place;
  place_title: string;
  doing: string;
  same_place: boolean;
  headline: string;
  minute: number;
  clock?: string;
  phone_sender?: string;
  phone_sender_who?: Who | null;
}

export interface AgendaView {
  active: boolean;
  now: Now;
  places: PlaceInfo[];
  here: PersonHere[];
  /** Expected first-team squad players not currently at this venue (e.g. leave, international duty, academy, errand). */
  not_here?: PersonHere[];
  today: EntryView[];
  upcoming: EntryView[];
  recent: EntryView[];
  week: DayCell[];
  routines: Routine[];
  kinds: KindInfo[];
  visit_factor: number;
  visits_fortnight: number;
  visit_warning: string | null;
  crisis: string | null;
  words: [Word, string][];
  /** "09:40". */
  clock: string;
  town: string;
  home_town: string;
  /** Next today: [time, title]. */
  coming_up: [string, string] | null;
  /** Where the player wakes up tomorrow, if not at home. */
  tonight: string | null;
  /** Talks face to face and meetings under way: [conversation id, who]. Moving walks out of them. */
  in_person: [number, string][];
  /** The trip home from another town, when one is due today. */
  trip_home: { leave: string; minutes: number; from: string } | null;
  /** A meeting under way now. */
  ongoing: Ongoing | null;
  routine_cards: RoutineCard[];
  presets: [Preset, string, string][];
  /** Where the day starts (legacy location field synced with day_start). */
  start_place: Place | null;
  start_default: Place;
  start_places: Place[];
  /** Structured day-start mode: first meaningful event (default) or custom time & location. */
  day_start?: DayStart;
  /** Resolved time and location for tomorrow morning under the active day-start setting. */
  next_day_start?: DayStartPreview;
  /** Live match at the away stadium the player is currently visiting. */
  scout_match_here: ScoutMatch | null;
  scouted_today: boolean;
  /** Today's unplayed club match, if any, for live status and proactive guardrails. */
  match_today?: TodayMatchInfo | null;
  /** True when watching a training/youth session is relevant for the user's seat at this location. */
  can_watch?: boolean;
  /** Significant VIPs (e.g. club owner) who arrived on campus today. */
  vip_arrivals?: VipArrival[];
  /** When true, routine diary/meeting reminders are mirrored into Inbox Deadlines (off by default). */
  inbox_reminders?: boolean;
}

export interface TimeOption {
  minute: number;
  clock: string;
  /** Why it cannot be booked then, if it cannot. */
  why: string | null;
}

/** "08:00" from minutes after midnight. */
export const clockOf = (m: number) => `${String(Math.floor(((m % 1440) + 1440) % 1440 / 60)).padStart(2, "0")}:${String(((m % 1440) + 1440) % 60).padStart(2, "0")}`;

/** Formatted travel-time summary including estimated arrival clock. */
export const travelDetail = (nowMinute: number, travelMinutes: number) =>
  `Getting there takes ${duration(travelMinutes)} (arriving ~${clockOf(nowMinute + travelMinutes)}).`;

/** The usual start of a slot. */
export const SLOT_START: Record<Slot, number> = { morning: 600, afternoon: 840, evening: 1140 };

/** Places not open yet. */
export const COMING_SOON_PLACES: Place[] = [];

export interface Candidate {
  who: Who;
  name: string;
  role: string;
  default: boolean;
}

export interface Booking {
  kind: Kind;
  date: string;
  slot: Slot;
  invitees: Who[] | null;
  urgent: boolean;
  auto: boolean;
  club: Id | null;
  /** Exact start time, minutes after midnight. */
  minute?: number | null;
  /** A meeting called right now, with the people here. */
  now?: boolean;
}

export interface AgendaResult {
  message: string;
  view: AgendaView;
}

export const PLACE_TITLE: Record<Place, string> = {
  office: "Club office",
  training_ground: "Training ground",
  academy: "Youth academy",
  boardroom: "Boardroom",
  press_room: "Press room",
  stadium: "Stadium",
  town: "In town",
  home: "Home",
  hotel: "Hotel",
};

export const SLOT_TITLE: Record<Slot, string> = { morning: "Morning", afternoon: "Afternoon", evening: "Evening" };
export const SLOTS: Slot[] = ["morning", "afternoon", "evening"];
