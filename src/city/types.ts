import type { Mode, Who } from "../agenda/types";

export type Venue = "restaurant" | "hotel" | "estate_agent" | "car_dealer" | "pub" | "hospital" | "golf_club";
export type Style = "british" | "nordic" | "continental" | "mediterranean" | "latin" | "desert" | "tropical" | "modern";

/** The page only sends back errands that the view gave it. */
export type Errand = { kind: string } & Record<string, unknown>;

export interface Choice {
  label: string;
  note: string;
  /** Already in town. */
  here: boolean;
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
}

export interface VenueView {
  venue: Venue;
  title: string;
  name: string;
  blurb: string;
  hours: string;
  open: boolean;
  /** The home the player lives in, or the car they drive. */
  yours: string | null;
  people: Face[];
  offers: Offer[];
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
  money: number;
  clock: string;
  minute: number;
  /** The player is in town. */
  here: boolean;
  /** The club's own city. */
  home: boolean;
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
