import type { KitDetails, KitPattern } from "../components/kitDesign";
import type { Style } from "../city/types";

export type HomeKind = "city_flat" | "terrace" | "detached" | "villa";

/** Colours and finishes of one room. Every number is a place in a list of `looks.ts`. */
export interface RoomLook {
  room: string;
  paint: number;
  floor: number;
  /** The finish of its main wall. */
  feature: number;
  curtain: number;
}

export interface Piece {
  id: number;
  kind: string;
  /** Metres from the middle of the home. */
  x: number;
  z: number;
  /** Eighths of a turn. A piece with 0 faces +z, one with 2 faces +x. */
  turn: number;
  /** Colour of the cloth or paint, and of the wood or metal. */
  tint: number;
  tone: number;
}

export interface HomeLook {
  rooms: RoomLook[];
  kitchen: [cupboards: number, worktop: number];
  pieces: Piece[];
}

export interface HomeView {
  /** `null` is the flat that the club arranged. */
  kind: HomeKind | null;
  title: string;
  city: string;
  held: string;
  seed: number;
  size: number;
  economy: number;
  style: Style;
  minute: number;
  club: string;
  kit: { primary: string; secondary: string; pattern: KitPattern; details?: KitDetails };
  cups: { year: number; name: string }[];
  /** `null` until the player changes something. */
  look: HomeLook | null;
  /** The level, when this is the player's office and not a home. */
  office?: number;
  /** What the things in an office show. */
  facts?: Facts;
}

/** What the game knows today, for the desk, the board and the screen of the office. */
export interface Facts {
  unread: number;
  /** The newest messages first. */
  subjects: string[];
  /** "Friday", "1" and "January 2027". */
  day: [weekday: string, day: string, month: string];
  next: { title: string; when: string } | null;
  table: { name: string; rows: { position: number; club: string; played: number; points: number; mine: boolean }[] } | null;
  /** From the own goal (0) to the other (1), and from the left touchline (0) to the right. */
  shape: { x: number; y: number }[];
  formation: string;
}

/** What the page gets about the office. */
export interface OfficeView extends Pick<HomeView, "city" | "seed" | "style" | "minute" | "club" | "kit" | "cups" | "look"> {
  club_id: number;
  /** 1 to 5. */
  level: number;
  /** The level when the player last changed something. */
  made_for: number;
}
