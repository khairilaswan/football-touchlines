import type { ClubInfo, FacilitiesView, FacilityKind, FacilityRow } from "../types";

import { frame, itemRect, movable, parcels, progress, poseEqual, sameItem, type Layout, type Rect, type Site } from "./layout";
import { plotFor, ways, type GroundModel, type Spread } from "./spread";
import { reshapes, type Bowl } from "./stadium";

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
  const { lots, improvements, parcels, land, frame, reserved, spread, ...club } = plan;
  return club;
}

function seedFor(key: string) {
  let hash = 2166136261;
  for (let i = 0; i < key.length; ++i) hash = Math.imul(hash ^ key.charCodeAt(i), 16777619);
  return hash >>> 0;
}

/** The land that a bigger stadium plot adds to the main grounds beside the forecourt and behind the training side. Nothing can stand there. */
function added({ out, x, z }: Spread): Rect[] {
  return [
    { x: out * (198 + x / 2), z: 82.5, width: x, depth: 37 },
    { x: -out * 102.5, z: -101 - z / 2, width: 191, depth: z },
  ].filter((a) => a.width && a.depth);
}

/** The same club with other stands. */
export function redesigned(view: FacilitiesView, design: Bowl, closed = [false, false, false, false]): FacilitiesView {
  const { bowl } = view.estate!,
    rebuilt = bowl?.rebuilt || (!!bowl && reshapes(bowl.design, design));
  return { ...view, estate: { ...view.estate!, bowl: { design, closed, rebuilt } } };
}

/**
 * Where everything stands, in the coordinates of the drawing. `model` is the authored 3D model of the club's ground.
 * It keeps its plot after the club has rebuilt the stands, so that nothing else moves, but then it is not shown.
 */
export function estatePlan(
  view: FacilitiesView,
  info: Identity | null,
  site: Site = "home",
  layout: Layout | undefined = view.estate?.state.layout,
  model?: GroundModel,
) {
  const e = view.estate;
  const seed = seedFor("estate-v1/" + (e?.club_id ?? info?.id ?? view.club));
  const side: 1 | -1 = seed & 1 ? 1 : -1;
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
  const out = side > 0 ? -1 : 1,
    shown = site === "home" && model && !e?.bowl?.rebuilt ? model : undefined;
  let spread: Spread = { out, x: 0, z: 0 },
    centre = { x: -103 * side, z: -23 };
  if (model && site === "home") {
    ({ spread, ...centre } = plotFor(out, model.reach));
    const [left, right, back, near] = shown ? model.reach : [-95, 95, -77, 77];
    plots.stadium = [(centre.x + (left + right) / 2) * side, centre.z + (back + near) / 2, right - left, near - back];
    plots.pitch = [centre.x * side, centre.z, length, width];
  }
  const { X, Z, shift, stretch } = ways(spread);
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
      x: pose ? X(pose.x) : x * side,
      z: pose ? Z(pose.z) : z,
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
    spread,
    /** The centre of the match pitch, which lies below the street in some grounds. */
    pitch: { ...centre, y: 0 - (shown?.street ?? 0) },
    /** The authored model of the ground, if that is what stands there. */
    model: shown,
    reserved: site === "home" ? [...(e?.rules.reserved ?? []).map(stretch), ...added(spread)] : [],
    frame: frame(site, layout?.land ?? [], spread),
    land: layout?.land ?? [],
    parcels: e && layout ? parcels(e, layout, site).map((a) => (a === e.rules.home ? stretch(a) : shift(a))) : [],
    improvements: e
      ? items.map((item) => ({
          item: { ...item, pose: { ...item.pose, x: X(item.pose.x), z: Z(item.pose.z) } },
          rect: shift(itemRect(e.rules, item)),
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
