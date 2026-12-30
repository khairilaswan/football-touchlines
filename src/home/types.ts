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
  kit: { primary: string; secondary: string; pattern: string };
  cups: { year: number; name: string }[];
  /** `null` until the player changes something. */
  look: HomeLook | null;
}
