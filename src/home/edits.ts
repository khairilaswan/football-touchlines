import { fits, kindOf, settle, type Swatch } from "./looks";
import type { HomePlan } from "./plans";
import type { HomeLook, Piece, RoomLook } from "./types";

// Changes to a look. Each gives a new one, or `undefined` when it is not possible.

export const withRoom = (look: HomeLook, room: string, change: Partial<RoomLook>): HomeLook => ({
  ...look,
  rooms: look.rooms.map((r) => (r.room === room ? { ...r, ...change } : r)),
});
export const withPiece = (look: HomeLook, piece: Piece): HomeLook => ({ ...look, pieces: look.pieces.map((p) => (p.id === piece.id ? piece : p)) });
export const without = (look: HomeLook, id: number): HomeLook => ({ ...look, pieces: look.pieces.filter((p) => p.id !== id) });

/** Turn a piece one eighth, or further when it does not fit that way. A piece of a wall faces away from it. */
export function turned(plan: HomePlan, look: HomeLook, piece: Piece, way: 1 | -1): HomeLook | undefined {
  if (kindOf(piece.kind)?.layer === "wall") return;
  for (let i = 1; i < 8; i++) {
    const next = settle(plan, { ...piece, turn: (piece.turn + way * i + 8) % 8 }, piece.x, piece.z);
    if (fits(plan, next, look.pieces)) return withPiece(look, next);
  }
}

/** Push a piece some way, for those who use the keys. Over what stands there, it goes on to the next free place. */
export function pushed(plan: HomePlan, look: HomeLook, piece: Piece, dx: number, dz: number): HomeLook | undefined {
  for (let i = 1; i <= 24; i++) {
    const next = settle(plan, piece, piece.x + dx * i, piece.z + dz * i);
    if ((next.x !== piece.x || next.z !== piece.z) && fits(plan, next, look.pieces)) return withPiece(look, next);
  }
}

export const colourOf = (swatch: Swatch, club: string) => swatch.colour ?? club;
