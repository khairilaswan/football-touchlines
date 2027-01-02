import type { Mode, Who } from "../agenda/types";
import type { CarKind } from "../cars/cars";
import type { HomeKind } from "../home/types";

export type Venue = "restaurant" | "hotel" | "estate_agent" | "car_dealer" | "pub" | "hospital" | "golf_club";
export type Style = "british" | "nordic" | "continental" | "mediterranean" | "latin" | "desert" | "tropical" | "modern";

/** The page only sends back errands that the view gave it. */
export type Errand = { kind: string } & Record<string, unknown>;

/** Minutes from a home to each of them. */
export type Commute = [town: number, ground: number, training: number];

export interface Choice {
  label: string;
  note: string;
  errand: Errand;
}

export interface Offer {
  title: string;
  note: string;
  /** Below zero when the player gets money. */
  price: number;
  minutes: number;
  blocked: string | null;
  /** "Who with?". Empty when there is nothing to pick. */
  ask: string;
  choices: Choice[];
  /** The home to rent or to buy, which the player can look at first. */
  home: { kind: HomeKind; commute: Commute } | null;
  /** The car to buy or to sell. */
  car: CarKind | null;
}

export interface Face {
  who: Who;
  name: string;
  role: string;
  doing: string;
  /** They work for another club. */
  other: boolean;
  /** From another club, and they trust the player. */
  friend: boolean;
  /** The first few words with somebody from another club. */
  hello: Errand | null;
}

export interface VenueView {
  venue: Venue;
  title: string;
  /** The name of the place the player is in, if it is one of this kind. */
  name: string | null;
  blurb: string;
  hours: string;
  open: boolean;
  /** The home the player lives in, or the car they drive. */
  yours: string | null;
  /** Walk in, or go on to another one. */
  enter: Errand | null;
  /** A place to meet somebody. */
  meet: boolean;
  /** Who is here with the player. Nobody can tell from outside. */
  people: Face[];
  offers: Offer[];
}

/** Somebody from football in the restaurant with the player. */
export interface Diner {
  who: Who;
  name: string;
  role: string;
  /** At the player's own table. */
  mine: boolean;
  /** Those with the same number share a table. */
  party: number;
  /** Here with people whom the player does not know. */
  company: boolean;
  /** From the papers, and close enough to see who is with the player. */
  press: boolean;
}

/** The restaurant that the player is in. */
export interface Dining {
  name: string;
  /** The place is the same on every visit. */
  seed: number;
  style: Style;
  /** Of the town, 0 to 100. */
  size: number;
  date: string;
  /** 0 is Monday. */
  weekday: number;
  minute: number;
  people: Diner[];
  /** At a table in the corner, out of sight of the papers. */
  quiet: boolean;
}

/** An appointment in the diary. */
export interface Planned {
  entry: number;
  who: Who;
  name: string;
  role: string;
  venue: Venue;
  title: string;
  place: string;
  /** "Tomorrow, 19:00". */
  when: string;
  today: boolean;
  /** They are here with the player. */
  together: boolean;
  /** Go there now, when the hour and the town are right. */
  go: Errand | null;
}

/** Somebody waits for a yes or a no. */
export interface Asked {
  id: number;
  who: Who;
  name: string;
  role: string;
  venue: Venue;
  title: string;
  place: string;
  when: string;
  /** Another evening, named after the player asked. */
  answer: boolean;
}

/** What the player has heard today. */
export interface Tip {
  who: Who;
  name: string;
  role: string;
  venue: Venue;
  place: string;
  /** "around 19:30". */
  when: string;
  by: string;
  /** They said it about themselves. */
  friend: boolean;
}

export interface CityView {
  key: string;
  seed: number;
  name: string;
  nation: string;
  region: string;
  word: string;
  population_k: number;
  /** 0 (a small town) to 100 (one of the largest cities). */
  size: number;
  economy: number;
  cost: number;
  style: Style;
  climate: string | null;
  venues: VenueView[];
  plans: Planned[];
  invitations: Asked[];
  tips: Tip[];
  money: number;
  clock: string;
  minute: number;
  /** The player is in town. */
  here: boolean;
  /** The club's own city. */
  home: boolean;
  /** From the home that the player lives in now. */
  commute: Commute;
  /** The other town the player is in. */
  away: string | null;
  /** Minutes to get into town, and how when it is a journey. */
  minutes: number;
  mode: Mode | null;
  /** Stands for the town when travelling. */
  club: number;
  clubs: string[];
  /** Friends from other clubs who work here. */
  friends: string[];
}

/** A town to visit, by one of its clubs. */
export interface TownRow {
  club: number;
  name: string;
  nation: string;
  clubs: string[];
  friends: string[];
  km: number;
  minutes: number;
  mode: Mode;
  home: boolean;
  here: boolean;
}

/** Somebody the player can invite. */
export interface Contact {
  who: Who;
  name: string;
  role: string;
  group: string;
}

/** Where and when one person can be invited. */
export interface InviteForm {
  who: Who;
  name: string;
  role: string;
  venue: Venue;
  venues: { venue: Venue; title: string; note: string }[];
  club: number | null;
  towns: { club: number | null; name: string; note: string }[];
  days: { date: string; label: string; why: string | null; times: { minute: number | null; label: string; why: string | null }[] }[];
  /** 0 (very unlikely) to 3 (very likely). */
  chance: number;
  chance_text: string;
  reasons: string[];
  blocked: string | null;
}

export interface Ask {
  who: Who;
  venue: Venue;
  club: number | null;
  date: string;
  /** `null`: now. */
  minute: number | null;
}

export interface Answer {
  reply: "yes" | "other" | "no";
  text: string;
  /** The other evening to accept. */
  invitation: number | null;
}
