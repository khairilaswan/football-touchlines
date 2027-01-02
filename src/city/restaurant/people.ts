import { randomStream } from "../../screens/career/live/three/surfaces";
import type { Person } from "../../talk/press3d/person";
import { clothesOf, dresser, frames, JACKETS, mix, stranger, type Random } from "../../talk/press3d/plan";
import type { Plan, Seat, Table, Town } from "./plan";

// Who sits where. People of the game come first, and the others fill the room
// as far as the hour and the day do. No drawing in here.

const { hypot } = Math;

/** Somebody of the game who is here. */
export interface Known {
  key: string;
  /** Those with the same number came together. */
  party: number;
  /** They are here with somebody whom the game does not know. */
  company: boolean;
  /** From the papers. Close enough to see who sits with the player, unless they moved away. */
  press?: boolean;
  person: Pick<Person, "sex" | "look">;
  /** Their own clothes and glasses come from this number. */
  seed: number;
}
export type Course = "meal" | "coffee" | "drink";
export interface Patron {
  seat: Seat;
  /** In `plan.tables`. */
  table: number;
  person: Person;
  course: Course;
  /** A number from 0 to 1 that stays theirs. */
  own: number;
  key?: string;
}
export interface Hour {
  /** Minutes after midnight. */
  minute: number;
  /** 0 is Monday. */
  weekday: number;
  /** "2027-01-02" */
  date: string;
}

/** The lamps are on, and it is dark outside. The page around it uses the same hours. */
export const isNight = (minute: number) => minute < 7 * 60 || minute >= 18 * 60;
/** People eat now, and do not only drink coffee. The south eats later. */
export function serves(town: Town, minute: number) {
  const late = town === "mediterranean" ? 45 : 0;
  return (minute >= 11 * 60 + 45 + late && minute < 15 * 60 + late) || (minute >= 17 * 60 + 45 + late && minute < 23 * 60 + late);
}
/** The share of the seats that is taken, 0 to 1. */
export function busy(town: Town, { minute, weekday }: Hour) {
  const late = town === "mediterranean" ? 45 : 0,
    weekend = weekday >= 5,
    out = weekday === 4 || weekday === 5,
    near = (peak: number, wide: number) => Math.exp(-(((minute - late - peak) / wide) ** 2));
  return Math.min(1, 0.1 + (weekend ? 0.72 : 0.5) * near(13 * 60, 75) + (out ? 0.9 : weekend ? 0.55 : 0.62) * near(20 * 60, 95) + 0.12 * near(16 * 60, 90));
}

/** Clothes for a dinner: a jacket is more likely in the evening. */
function clothes(r: Random, smart: number) {
  const wear = dresser(r);
  return () => {
    const own = wear();
    if (r() < smart) own.top = JACKETS[Math.floor(r() * JACKETS.length)];
    return own;
  };
}

/** Two who talk sit across from each other. */
const inPairs = (t: Table) => (t.kind === "round" ? [0, 1, 2, 3] : t.seats.map((_, i) => i));

/**
 * Everybody but the player's own table. Nobody of the game is ever left out, and `most` is for how many others this PC
 * has the time. The same hour of the same day gives the same people.
 */
export function guests(plan: Plan, hour: Hour, known: Known[], most: number, quiet = false): Patron[] {
  const day = [...hour.date].reduce((sum, c) => Math.imul(sum, 31) + c.charCodeAt(0), plan.seed) >>> 0,
    r = randomStream(mix(day, Math.floor(hour.minute / 60)));
  r();
  const night = isNight(hour.minute),
    eats = serves(plan.town, hour.minute),
    wear = clothes(r, night ? 0.3 : 0.12),
    free = new Set(plan.tables.map((_, i) => i)),
    out: Patron[] = [];
  const course = (): Course => (eats ? (r() < 0.72 ? "meal" : r() < 0.6 ? "drink" : "coffee") : r() < 0.78 ? "coffee" : "drink");
  function sit(table: number, people: (Known | null)[]) {
    free.delete(table);
    const t = plan.tables[table],
      seats = inPairs(t),
      // Everybody at a table is at the same point of the evening.
      same = course();
    // A single guest has the wall behind them.
    people.forEach((k, i) => {
      const own = k ? randomStream(mix(k.seed, 5)) : r;
      const face = k ? k.person : stranger(r);
      out.push({
        ...{ table, seat: t.seats[seats[i]], own: own(), key: k?.key },
        course: r() < 0.85 ? same : course(),
        person: { seed: k ? k.seed : mix(day, 100 + out.length), ...face, ...(face.look.outfit ? clothesOf(face.look.outfit) : k ? clothes(own, night ? 0.3 : 0.1)() : wear()), glasses: k ? undefined : frames(r, 0.22) },
      });
    });
  }
  // ---------------------------------------------------------- those of the game
  const parties = new Map<number, Known[]>();
  for (const k of known) parties.set(k.party, [...(parties.get(k.party) ?? []), k]);
  /** From the player's table one sees them best where nothing is between. So they get the tables that were set first. */
  const choose = (n: number) => {
    const fits = [...free].filter((i) => plan.tables[i].seats.length >= n).sort((a, b) => plan.tables[a].seats.length - plan.tables[b].seats.length || a - b);
    return fits[0] ?? [...free].sort((a, b) => plan.tables[b].seats.length - plan.tables[a].seats.length)[0];
  };
  const press = (party: Known[]) => Number(party.some((k) => k.press)),
    away = (i: number) => hypot(plan.tables[i].x - plan.mine.x, plan.tables[i].z - plan.mine.z);
  for (const party of [...parties.values()].sort((a, b) => press(b) - press(a) || b.length - a.length)) {
    let left: (Known | null)[] = [...party];
    // At least two others, or it would look as if the game knew who the one is.
    if (party.some((k) => k.company)) for (let i = 0; i < 2 + Number(r() < 0.4); i++) left.splice(1 + i * 2, 0, null);
    while (left.length) {
      const table = press(party) ? [...free].sort((a, b) => (away(a) - away(b)) * (quiet ? -1 : 1))[0] : choose(left.length);
      if (table === undefined) break;
      const room = plan.tables[table].seats.length;
      sit(table, left.slice(0, room));
      // Strangers who find no seat stay away.
      left = left.slice(room).filter(Boolean);
    }
  }
  // ---------------------------------------------------------- the others
  const seats = plan.tables.reduce((n, t) => n + t.seats.length, 0),
    want = Math.min(most, Math.round(busy(plan.town, { ...hour, minute: Math.floor(hour.minute / 60) * 60 + 30 }) * seats * 0.92) - out.length);
  let more = 0;
  for (const table of [...free].map((i) => [r(), i] as const).sort((a, b) => a[0] - b[0]).map(([, i]) => i)) {
    if (more >= want) break;
    const size = plan.tables[table].seats.length,
      u = r(),
      n = size === 2 ? (u < 0.16 ? 1 : 2) : size === 4 ? (u < 0.35 ? 2 : u < 0.6 ? 3 : 4) : u < 0.5 ? 4 : 6;
    const party = Math.min(n, Math.max(1, want - more));
    sit(table, Array.from({ length: party }, () => null));
    more += party;
  }
  return out;
}

/** Those who work here. They stay the same for a restaurant. */
export function staff({ seed, town }: Pick<Plan, "seed" | "town">): { waiter: Person; post: Person } {
  const one = (k: number, top: Person["top"]): Person => {
    const r = randomStream(mix(seed, k));
    return { seed: mix(seed, k + 1), ...stranger(r), top: { ...top, tucked: true }, trousers: { weave: "chino", colour: "#1f2124", tucked: true }, shoes: ["#1a1a1b", "#1a1a1b", "#101011"], socks: "#17181a" };
  };
  const black = "#24262a",
    white = "#eceae3";
  return {
    waiter: one(61, { kind: "shirt", weave: "cotton", colour: town === "british" ? black : white }),
    post: one(71, { kind: "shirt", weave: "cotton", colour: town === "british" ? white : "#f0efe9" }),
  };
}
/** What the player's own guests wear. */
export function dressed(seed: number, who: Pick<Person, "sex" | "look">, minute: number): Person {
  const r = randomStream(mix(seed, 5));
  r();
  return { seed, ...who, ...clothes(r, isNight(minute) ? 0.4 : 0.15)() };
}
