import type { Who } from "../agenda/types";
import type { Id } from "../types";

export type Venue = "restaurant" | "hotel" | "estate_agent" | "car_dealer" | "pub";
export type Style = "british" | "nordic" | "continental" | "mediterranean" | "latin" | "desert" | "tropical" | "modern";
export type HomeKind = "city_flat" | "terrace" | "detached" | "villa";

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
}

export interface VenueView {
  venue: Venue;
  title: string;
  name: string;
  blurb: string;
  hours: string;
  open: boolean;
  people: Face[];
  offers: Offer[];
}

export interface CityClub {
  id: Id;
  name: string;
  short_name: string;
  stadium: string;
  capacity: number;
  primary: string;
  secondary: string;
  mine: boolean;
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
  clubs: CityClub[];
  venues: VenueView[];
  home: { kind: HomeKind | null; title: string; note: string };
  car: string | null;
  money: number;
  clock: string;
  minute: number;
  /** The player is in town. */
  here: boolean;
  /** The other town the player is in. */
  away: string | null;
  /** Minutes to get into town. */
  minutes: number;
}
