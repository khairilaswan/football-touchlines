import type { ClubInfo, FacilitiesView, FacilityKind, FacilityRow } from "../types";

import { frame, itemRect, movable, parcels, progress, poseEqual, sameItem, type Layout, type Site } from "./layout";

// Physical width/depth are local to the model. Rotate the footprint once
// when projecting it into map coordinates or checking site clearance.
export interface Plot {
  row: FacilityRow;
  x: number;
  z: number;
  width: number;
  depth: number;
  issues: number;
  turn: number;
  works?: { label: string; progress: number; done: string };
}
export type Identity = Pick<ClubInfo, "id" | "kit" | "town" | "tier">;
export type Plan = ReturnType<typeof estatePlan>;
/** What the buildings on the plots depend on, besides their own plot. An edit of the site leaves it as it is. */
export type Club = ReturnType<typeof clubOf>;
export function clubOf(plan: Plan) {
  const { lots, improvements, parcels, land, frame, reserved, ...club } = plan;
  return club;
}

function seedFor(key: string) {
  let hash = 2166136261;
  for (let i = 0; i < key.length; ++i) hash = Math.imul(hash ^ key.charCodeAt(i), 16777619);
  return hash >>> 0;
}

export function estatePlan(
  view: FacilitiesView,
  info: Identity | null,
  site: Site = "home",
  layout: Layout | undefined = view.estate?.state.layout,
) {
  const e = view.estate;
  const seed = seedFor("estate-v1/" + (e?.club_id ?? info?.id ?? view.club));
  const side = seed & 1 ? 1 : -1;
  const front = seed & 2 ? 1 : -1;
  const wings = seed & 4 ? 1 : -1;
  const ground = view.stadium;
  const length = Math.max(90, Math.min(120, ground?.pitch_length_m || 105));
  const width = Math.max(45, Math.min(90, ground?.pitch_width_m || 68));
  // Metres from the boulevard. The match pitch is nested inside the
  // stands. Each other asset has an independent address, even at level 0.
  const plots: Record<FacilityKind, [number, number, number, number]> = {
    stadium: [-103, -23, 190, 154],
    pitch: [-103, -23, length, width],
    locker_room: [-103, 84, 42, 24],
    office: [-103 + front * 61, 84, 46, 30],
    club_shop: [-103 - front * 61, 84, 42, 25],
    training_ground: [76, -51, 119, 83],
    training_equipment: [164, -51, 46, 55],
    gym: [76 - 32 * wings, 23, 50, 34],
    medical_centre: [76 + 32 * wings, 23, 50, 34],
    canteen: [167, 23, 44, 28],
    guest_house: [159, 83, 57, 32],
    team_bus: [91, 83, 30, 17],
  };
  const works = e?.state.works;
  const lots: Plot[] = [];
  for (const row of view.facilities) {
    const key = row.kind;
    const pose = movable(key) ? layout?.placements[key] : undefined;
    if ((pose?.site ?? "home") !== site) continue;
    const original = movable(key) ? e?.rules.lots[key] : undefined;
    const moving = works && movable(key) && !poseEqual(works.layout.placements[key], e.state.layout.placements[key]);
    const standWork=key==="stadium"?ground?.stand_works:null;
    const job = row.work ?? standWork ?? (moving ? works : null);
    const [x, z, w, d] = plots[row.kind];
    lots.push({
      row,
      x: pose?.x ?? x * side,
      z: pose?.z ?? z,
      turn: pose?.turn ?? 0,
      width: original?.width ?? w,
      depth: original?.depth ?? d,
      issues: view.situations.filter((s) => s.kind === key).length,
      works: job ? { progress: progress(e?.today, job), label: row.work?.action ?? (standWork?"Stadium works":"Relocation"), done: job.done } : undefined,
    });
  }
  const items = layout?.items.filter((a) => a.pose.site === site) ?? [];
  return {
    version: 2,
    bowl:e?.bowl, matchday:e?.matchday??false,
    site,
    reserved: site === "home" ? (e?.rules.reserved ?? []) : [],
    frame: frame(site, layout?.land ?? []),
    land: layout?.land ?? [],
    parcels: e && layout ? parcels(e, layout, site) : [],
    improvements: e
      ? items.map((item) => ({
          item,
          rect: itemRect(e.rules, item),
          work: works && !e.state.layout.items.some((a) => sameItem(a, item)) ? progress(e.today, works) : undefined,
        }))
      : [],
    seed,
    side,
    lots,
    length,
    width,
    ground,
    club: view.club,
    training: view.training_ground,
    town: info?.town,
    primary: info?.kit?.primary || "#185987",
    secondary: info?.kit?.secondary || "#f4f2db",
    statues: view.statues ?? [],
  };
}
