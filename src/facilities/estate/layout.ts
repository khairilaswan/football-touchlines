import type { FacilityKind, FacilityRow } from "../types";
import { ways, type Spread } from "./spread";

export type Site = "home" | "training" | "academy";
export type Land = "west" | "east" | "training" | "academy";
export type Facility = Exclude<FacilityKind, "stadium" | "pitch">;
export const featureNames = {
  road: "Access road",
  path: "Footpath",
  parking: "Parking bays",
  power: "Power line",
  drain: "Drainage",
  lights: "Path lights",
  trees: "Tree row",
  hedge: "Hedge",
};
export type Feature = keyof typeof featureNames;
export const landNames: Record<Land, string> = {
  west: "West parcel",
  east: "East parcel",
  training: "Training centre",
  academy: "Academy campus",
};
export const siteNames: Record<Site, string> = { home: "Main grounds", training: landNames.training, academy: landNames.academy };
export interface Rect {
  x: number;
  z: number;
  width: number;
  depth: number;
}
export interface Pose {
  site: Site;
  x: number;
  z: number;
  turn: number;
}
export interface Item {
  feature: Feature;
  pose: Pose;
  length: number;
}
export interface Layout {
  land: Land[];
  placements: Record<Facility, Pose>;
  items: Item[];
}
export interface Timed {
  started: string;
  done: string;
}
export interface Estate {
  bowl?: import("./stadium").BowlView;
  limit:number;
  unit:number;
  available:number;
  matchday:boolean;
  history:import("./stadium").Snapshot[];
  club_id: number;
  today: string;
  rules: {
    home: Rect;
    annex: Record<Land, Rect>;
    reserved: Rect[];
    lots: Record<Facility, Rect>;
    prices: Record<Land, number>;
    features: Record<Feature, [number, number]>;
    moves: Record<Facility, number>;
    removal: number;
    limit: number;
  };
  state: { layout: Layout; revision: number; works: ({ layout: Layout; cost: number } & Timed) | null };
  request: { stadium?: import("./stadium").StandPlan; layout: Layout; cost: number; id: number; proposed: string; meeting: number | null } | null;
}
export type Tool = { kind: "move"; facility: Facility } | { kind: "place"; feature: Feature; length: number };
export function poseEqual(a: Pose, b: Pose) {
  return a.x === b.x && a.z === b.z && a.site === b.site && a.turn === b.turn;
}
export function sameItem(a: Item, b: Item) {
  return a.feature === b.feature && a.length === b.length && poseEqual(a.pose, b.pose);
}
export const at = (p: Pose, w: number, d: number): Rect => ({ x: p.x, z: p.z, width: p.turn % 2 ? d : w, depth: p.turn % 2 ? w : d });
export function boxFor(rules: Estate["rules"], tool: Tool, p: Pose) {
  if (tool.kind === "place") return at(p, tool.length, rules.features[tool.feature][0]);
  const lot = rules.lots[tool.facility];
  return at(p, lot.width, lot.depth);
}
export function itemRect(rules: Estate["rules"], item: Item) {
  return boxFor(rules, { kind: "place", ...item }, item.pose);
}
export function overlap(a: Rect, b: Rect) {
  return Math.abs(a.x - b.x) * 2 < a.width + b.width && Math.abs(a.z - b.z) * 2 < a.depth + b.depth;
}
function contains(a: Rect, b: Rect) {
  return Math.abs(a.x - b.x) * 2 + b.width <= a.width && Math.abs(a.z - b.z) * 2 + b.depth <= a.depth;
}
export function parcels(e: Estate, layout: Layout, site: Site) {
  const r = e.rules;
  if (site !== "home") return layout.land.includes(site) ? [r.annex[site]] : [];
  return [r.home, ...layout.land.filter((k) => k === "west" || k === "east").map((k) => r.annex[k])];
}
export const movable = (k: FacilityKind): k is Facility => k !== "stadium" && k !== "pitch";
export function facilities(l: Layout) {
  return Object.keys(l.placements) as Facility[];
}
export function utility(f: Feature) {
  return f === "power" || f === "drain";
}
function street(f: Feature) {
  return f === "road" || f === "path";
}

// Immediate visual feedback only. Rust checks the entire plan again before spending.
export function blocked(e: Estate, l: Layout, t: Tool, p: Pose) {
  if (!Number.isInteger(p.x) || !Number.isInteger(p.z)) return "Enter coordinates in whole metres.";
  if (!Number.isInteger(p.turn) || p.turn < 0 || p.turn > (t.kind === "move" ? 3 : 1)) return "Check the rotation.";
  if (t.kind === "place" && (t.length < 5 || t.length > 100 || t.length % 5 !== 0)) return "Choose a length in 5 m steps.";
  const r = e.rules,
    box = boxFor(r, t, p);
  if (!parcels(e, l, p.site).some((a) => contains(a, box))) return "Keep the whole footprint inside one owned parcel.";
  if (p.site === "home" && r.reserved.some((a) => overlap(a, box))) return "Leave the stadium, boulevard and public access clear.";
  for (const k of facilities(l)) {
    if (t.kind === "move" && t.facility === k) continue;
    const other = l.placements[k];
    if (other.site === p.site && overlap(box, boxFor(r, { kind: "move", facility: k }, other))) return "This plot is occupied.";
  }
  if (t.kind === "place" && l.items.length >= r.limit) return "Improvement limit reached.";
  for (const item of l.items) {
    if (item.pose.site !== p.site || !overlap(box, itemRect(r, item))) continue;
    if (t.kind === "place") {
      if (sameItem(item, { ...t, pose: p })) return "Already placed here.";
      if (utility(item.feature) || utility(t.feature) || (street(item.feature) && street(t.feature))) continue;
    }
    return "Clear the existing improvement first.";
  }
  return null;
}

export function edit(e: Estate, l: Layout, t: Tool, p: Pose) {
  if (blocked(e, l, t, p)) return l;
  if (t.kind === "move") return poseEqual(p, l.placements[t.facility]) ? l : { ...l, placements: { ...l.placements, [t.facility]: p } };
  return { ...l, items: [...l.items, { feature: t.feature, length: t.length, pose: p }] };
}

export function estimate(e: Estate, l: Layout, rows: FacilityRow[]) {
  const old = e.state.layout,
    r = e.rules;
  const land = l.land.filter((k) => !old.land.includes(k));
  const moves = facilities(l).filter((k) => !poseEqual(l.placements[k], old.placements[k]));
  const added = l.items.filter((a) => !old.items.some((b) => sameItem(a, b)));
  const removed = old.items.filter((a) => !l.items.some((b) => sameItem(a, b)));
  const purchase = land.reduce((n, k) => n + r.prices[k], 0);
  const relocations = moves.reduce((n, k) => n + r.moves[k], 0);
  const infrastructure = added.reduce((n, item) => n + item.length * r.features[item.feature][1], removed.length * r.removal);
  const days = Math.max(
    2,
    land.length ? 14 : 0,
    ...added.map((a) => 2 + a.length / 5),
    ...moves.map((k) => (rows.some((row) => row.kind === k && row.level && row.building) ? 28 : 3)),
  );
  return { land, moves, added, removed, purchase, relocations, infrastructure, cost: purchase + relocations + infrastructure, days };
}

export function progress(today: string | undefined, work: Timed) {
  if (!today) return 0;
  const start = Date.parse(work.started),
    now = Date.parse(today),
    end = Date.parse(work.done);
  return Math.max(0, Math.min(1, (now - start) / Math.max(1, end - start))) || 0;
}
/** What a drawing of a site has to show. */
export function frame(site: Site, land: Land[], spread: Spread) {
  if (site !== "home") return { x: 0, width: site === "training" ? 374 : 292, z: 0, depth: 260 };
  const { X } = ways(spread),
    left = X(land.includes("west") ? -316 : -221),
    right = X(land.includes("east") ? 316 : 221);
  return { x: (left + right) / 2, width: right - left, z: -spread.z / 2, depth: 260 + spread.z };
}
