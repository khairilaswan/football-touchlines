import type { FacilitiesView, FacilityRow, Project } from "../types";
import type { Estate, Timed } from "./layout";

export type Stand = { name: string; capacity: number; tiers: number; cover: number; colour: string; hospitality: boolean };
export type Bowl = {
  sides: Stand[];
  style: "heritage" | "contemporary" | "arena";
  corners: boolean[];
  screens: number;
  towers: boolean;
  tunnel: boolean;
  dugouts: boolean;
  digital: boolean;
};
/** `rebuilt`: the club has changed its stands, so an authored 3D model of the old ground no longer fits. */
export type BowlView = { design: Bowl; closed: boolean[]; rebuilt?: boolean };
export type StandPlan = { venue: number; original: Bowl; design: Bowl };
export type StandWorks = Timed & BowlView & { club: number; cost: number };
export type Snapshot = {
  year: number;
  date: string;
  state: Estate["state"];
  items: Pick<FacilityRow, "kind" | "level" | "condition" | "built">[];
  projects: Project[];
  statues: FacilitiesView["statues"];
  bowl: BowlView;
  capacity: number;
  stadium: string;
  surface: string;
  length: number;
  width: number;
  training: string;
  works: StandWorks | null;
};
export const ends = ["South", "East", "North", "West"];
export const total = (b: Bowl) => b.sides.reduce((n, s) => n + s.capacity, 0);
/** Whether the building itself differs, and not just names, seat colours or fittings. `Bowl::reshapes` in ground.rs is its twin. */
export function reshapes(before: Bowl, after: Bowl) {
  const shape = (b: Bowl) => JSON.stringify([b.style, b.corners, b.sides.map((s) => [s.capacity, s.tiers, s.cover, s.hospitality])]);
  return shape(before) !== shape(after);
}
export function stadiumQuote(before: Bowl, after: Bowl, unit: number, limit: number) {
  const diff = (a: number, b: number) => Math.abs(a - b);
  let cost = 0,
    days = 7;
  const changes: { label: string; cost: number }[] = [];
  const add = (label: string, n: number) => {
    if (n) {
      cost += n;
      changes.push({ label, cost: n });
    }
  };
  let reason = "";
  const closed = before.sides.map((x, i) => {
    const y = after.sides[i];
    const seats = diff(x.capacity, y.capacity),
      tiers = diff(x.tiers, y.tiers),
      roof = diff(x.cover, y.cover),
      corner = +(before.corners[i] !== after.corners[i]),
      boxes = +(x.hospitality !== y.hospitality);
    if (!y.name.trim() || y.capacity < 50 || y.capacity > 20000 * y.tiers || !Number.isInteger(y.capacity))
      reason = ends[i] + " needs a name and at least 50 seats, with a maximum of 20,000 per tier.";
    add(
      ends[i] + " stand",
      seats * 850 +
        tiers * 4 * unit +
        Math.floor((roof * unit) / 50) +
        corner * 2 * unit +
        boxes * unit +
        (x.colour !== y.colour ? Math.floor(unit / 4) : 0) +
        (x.name !== y.name ? 1000 : 0),
    );
    if (seats + tiers + roof + corner + boxes === 0) return false;
    days = Math.max(days, 28 + tiers * 40 + Math.floor(roof / 2) + Math.min(210, Math.floor(seats / 80)) + corner * 21 + boxes * 14);
    return true;
  });
  if (before.style !== after.style) {
    add("Exterior", 3 * unit);
    days = Math.max(days, 56);
  }
  add("Scoreboards", Math.floor((diff(before.screens, after.screens) * unit) / 2));
  if (before.towers !== after.towers) add("Lighting", unit);
  if (before.tunnel !== after.tunnel) add("Tunnel", Math.floor(unit / 2));
  if (before.dugouts !== after.dugouts) add("Dugouts", Math.floor(unit / 4));
  if (before.digital !== after.digital) add("Advertising", Math.floor(unit / 2));
  const capacity = total(after);
  if (capacity < 500 || capacity > limit) reason = "Ground capacity must be between 500 and " + limit.toLocaleString() + ".";
  const available = before.sides.reduce((n, s, i) => n + s.capacity - (closed[i] ? Math.floor(s.capacity / 2) : 0), 0);
  return { cost, days, capacity, available, closed, changes, reason };
}

export function historicView(v: FacilitiesView, h: Snapshot): FacilitiesView {
  const current = v.estate!;
  return {
    ...v,
    training_ground: h.training,
    statues: h.statues,
    situations: [],
    proposals: [],
    stadium: v.stadium
      ? {
          ...v.stadium,
          name: h.stadium,
          capacity: h.capacity,
          pitch_length_m: h.length,
          pitch_width_m: h.width,
          surface: h.surface,
          stand_works: h.works,
        }
      : null,
    estate: { ...current, bowl: h.bowl, state: h.state, request: null, today: h.date, matchday: false },
    facilities: v.facilities.map((row) => {
      const saved = h.items.find((i) => i.kind === row.kind);
      const condition = Math.round(saved?.condition ?? 0);
      return {
        ...row,
        ...saved,
        condition,
        condition_word: condition + "%",
        level: saved?.level ?? 0,
        work: h.projects.find((p) => p.kind === row.kind) ?? null,
        waiting: null,
        actions: [],
      };
    }),
  };
}
