import { everybody, type Seated } from "../../office/visitors";
import type { TalkView, Who } from "../../types";
import type { Dining } from "../types";
import { isNight } from "./people";

// The restaurant that the game says the player is in. No drawing in here.

/** What the player chose: the room or the list. The talk at the table asks the same. */
export const RESTAURANT_VIEW = "fsw.restaurant.view";

export const keyOf = (who: Who) => (who.kind === "user" ? "user" : `${who.kind}-${who.id}`);

/** As many as there are places across from the player. */
export const MOST = 3;
/** Everybody in a talk, when they are all in this restaurant, and nobody otherwise. */
export function atDinner(view: TalkView, { people }: Dining, moodOf: (who: Who) => number | undefined): Seated[] {
  const all = everybody(view, moodOf),
    here = (s: Seated) => people.some((p) => keyOf(p.who) === keyOf(s.who));
  return all.length <= MOST && all.every(here) ? all : [];
}

/** Another room has to be built when this changes, and not for every minute that goes by. */
export function roomKey({ seed, quiet, date, minute, people }: Dining) {
  return JSON.stringify([seed, quiet, date, isNight(minute), ...people.map((p) => [keyOf(p.who), p.mine, p.party, p.company, p.press])]);
}
