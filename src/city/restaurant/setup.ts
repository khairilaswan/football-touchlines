import { faceOf } from "../../talk/press3d/faces";
import { mix } from "../../talk/press3d/plan";
import type { Who } from "../../types";
import type { Dining } from "../types";
import { keyOf, MOST } from "./dining";
import { dressed, type Course } from "./people";
import type { Setup } from "./room";

/** A number of their own, from their name in the save. */
const ofKey = (key: string) => [...key].reduce((n, c) => mix(n, c.charCodeAt(0)), 77);

/** `warmth` is how somebody at the player's table feels about them, from -1 to 1. */
export async function setupOf(dining: Dining, course: Course, warmth: (who: Who) => number): Promise<Setup> {
  const { name, seed, style, size, quiet, minute, weekday, date } = dining;
  const all = await Promise.all(
    dining.people.flatMap((p) => (p.who.kind === "user" ? [] : [faceOf(p.who, p.name).then((face) => ({ p, face, key: keyOf(p.who) }))])),
  );
  // Who finds no chair at the player's table gets one nearby.
  const mine = all.filter((d) => d.p.mine).slice(0, MOST),
    others = all.filter((d) => !mine.includes(d));
  return {
    ...{ name, seed, style, size, quiet, course },
    hour: { minute, weekday, date },
    known: others.map(({ p, face, key }) => ({ key, party: p.party, company: p.company, press: p.press, person: face, seed: ofKey(key) })),
    company: mine.map(({ p, face, key }) => ({ key, person: dressed(ofKey(key), face, minute), warmth: warmth(p.who) })),
  };
}
