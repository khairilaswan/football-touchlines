import type { Id } from "../../../../types";
import { stands } from "../../../../facilities/estate/dressingRoom";

// Who sits where in the dressing room. The eleven have the wall that the
// manager faces and the places next to it. The substitutes sit beside him.

/** Around the room from the manager's left to his right, by the number of the place. */
const round = [13, 12, 11, 10, 9, 1, 2, 3, 4, 5, 6, 7, 8, 14, 15, 16, 17, 18];
const eleven = round.slice(3, 14);
/** The places of the substitutes, the best seen first. */
const others = [15, 11, 16, 12, 17, 13, 18];
/** From the wall to the middle of a man who sits. */
const out = 0.45;

export interface Seat {
  id: Id;
  /** The number of the place, from 1 to 18. Two share one when there are more men than places. */
  place: number;
  /** Middle of the seat, and the way it faces. */
  x: number;
  z: number;
  yaw: number;
}

export function seating(starters: Id[], subs: Id[]): Seat[] {
  const first = starters.slice(0, eleven.length),
    rest = [...starters.slice(eleven.length), ...subs];
  // A team that is short leaves free the places at the ends.
  const skip = Math.floor((eleven.length - first.length) / 2);
  const taken: [Id, number][] = [
    ...first.map((id, i): [Id, number] => [id, eleven[skip + i]]),
    // Those who find no place squeeze in, first with the other substitutes.
    ...rest.map((id, i): [Id, number] => [id, [...others, ...others, ...eleven][i % (2 * others.length + eleven.length)]]),
  ];
  const count = new Map<number, number>(),
    nth = new Map<number, number>();
  for (const [, place] of taken) count.set(place, (count.get(place) ?? 0) + 1);
  return taken.map(([id, place]) => {
    const { x, z, yaw } = stands[place - 1],
      i = nth.get(place) ?? 0,
      n = count.get(place)!,
      side = (i - (n - 1) / 2) * 0.56;
    nth.set(place, i + 1);
    return { id, place, x: x + side * Math.cos(yaw) + out * Math.sin(yaw), z: z - side * Math.sin(yaw) + out * Math.cos(yaw), yaw };
  });
}

/** What the plate above each place says: the number of the man who sits there, or nothing. */
export function plates(seats: Seat[], number: (id: Id) => number | undefined): string[] {
  return stands.map((stand) => {
    const id = seats.find((s) => s.place === stand.number)?.id;
    return String((id !== undefined && number(id)) || "");
  });
}
