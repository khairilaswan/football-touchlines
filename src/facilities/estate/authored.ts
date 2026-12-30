import * as T from "three";
import type { Stadium } from "../../types";
import { dugouts } from "../../screens/career/live/three/dugout";
import type { Budget, Quality } from "../../screens/career/live/three/quality";
import {
  applyShadowFlags,
  createLedRibbonTexture,
  hangBoards,
  letter,
  loadGround,
  lookUp,
  plainWords,
  recolour,
  showOn,
  type StadiumMeta,
} from "../../screens/career/live/three/stadiumModel";
import { texture } from "../../screens/career/live/three/surfaces";
import type { Structure } from "./architecture";
import type { Club, Plot } from "./plan";
import { plotFor, type GroundModel } from "./spread";

// Some grounds have a 3D model of their own, which the match shows too (assets/stadiums).
// The estate stands it on its own streets: what the model has around the walls stays out.

/** The last model stays in memory: every view of the estate draws it, and each closes its own copy. */
let last: { base: string; meta: StadiumMeta; root: T.Group } | undefined;

/** Walls and roofs count for the size of a plot, steps and planters do not. */
const low = 4;

/** Take out what the estate has itself, or what only makes sense in the model's own surroundings. */
function bare(root: T.Object3D, meta: StadiumMeta) {
  const out = new Set(meta.estate?.hide ?? meta.cutaways?.groups?.exterior_site ?? []),
    gone: T.Object3D[] = [];
  root.traverse((o) => {
    if (out.has(o.name) || (o instanceof T.Mesh && [o.material].flat().every((m) => out.has(m.name)))) gone.push(o);
  });
  gone.forEach((o) => o.removeFromParent());
}

/** How far a building reaches from the centre of its pitch, all that stands higher than `above`: left, right, back, front. */
export function reachOf(root: T.Object3D, above: number): GroundModel["reach"] {
  const box = new T.Box3(),
    p = new T.Vector3();
  root.updateMatrixWorld(true);
  root.traverse((o) => {
    if (!(o instanceof T.Mesh)) return;
    const { position } = (o.geometry as T.BufferGeometry).attributes;
    for (let i = 0; i < position.count; i++) if (p.fromBufferAttribute(position, i).applyMatrix4(o.matrixWorld).y > above) box.expandByPoint(p);
  });
  return [box.min.x, box.max.x, box.min.z, box.max.z];
}

/** Load the model of a ground and measure it. Undefined if it has none. */
export async function measure(
  stadium: Stadium,
  quality: Quality,
  signal: AbortSignal,
): Promise<GroundModel | undefined> {
  const found = await loadGround(lookUp(stadium), stadium.pitch_length_m, stadium.pitch_width_m, quality, signal);
  if (!found) return undefined;
  const { meta, root, base } = found,
    { street = 0, well = [0, 0] } = meta.estate ?? {};
  bare(root, meta);
  const reach = reachOf(root, street + low);
  if (!reach.every(Number.isFinite)) return undefined;
  last = { base, meta, root };
  return { base, slug: meta.slug, reach: reach.map((v) => Math.round(v * 10) / 10) as GroundModel["reach"], street, well };
}

/** What a big screen shows between matches. */
const idle = (club: string, ground: string, colour: string) => {
  const map = texture(768, 256, (g) => {
    g.fillStyle = "#081426";
    g.fillRect(0, 0, 768, 256);
    g.fillStyle = colour;
    g.fillRect(0, 214, 768, 42);
    g.textAlign = "center";
    g.textBaseline = "middle";
    g.fillStyle = "#ffffff";
    g.font = "900 84px sans-serif";
    g.fillText(club.toUpperCase(), 384, 92, 700);
    g.fillStyle = "#93ebcc";
    g.font = "bold 44px sans-serif";
    g.fillText(ground, 384, 166, 700);
  });
  map.flipY = false;
  return map;
};

/** The parts of a rectangle beside a hole in it, as places and sizes. */
export function around(x: [number, number], z: [number, number], hole?: { x: [number, number]; z: [number, number] }) {
  const parts = hole
    ? [
        [x, [z[0], hole.z[0]]],
        [x, [hole.z[1], z[1]]],
        [[x[0], hole.x[0]], hole.z],
        [[hole.x[1], x[1]], hole.z],
      ]
    : [[x, z]];
  return parts
    .map(([[a, b], [c, d]]) => ({ x: (a + b) / 2, z: (c + d) / 2, width: b - a, depth: d - c }))
    .filter((a) => a.width > 0 && a.depth > 0);
}

/** Stand the model on its plot. False if it is not at hand. */
export function authored(s: Structure, p: Plot, plan: Club, budget: Budget) {
  const { model, pitch, length: l, width: w, side } = plan;
  if (!model || last?.base !== model.base) return false;
  const { meta } = last,
    root = last.root.clone(true),
    home = { name: plan.club, short_name: plan.club, kit_primary: plan.primary, kit_secondary: plan.secondary, club_id: plan.seed },
    ground = plan.ground?.name || plan.club,
    // A nameless ground wears the colours of its club, and no name.
    nameless = !!meta.surfaces?.nameless,
    words = nameless ? plainWords : ([plan.club, ground] as [string, string]),
    sign = nameless ? { ...home, name: "", short_name: "" } : home;
  // Each view changes the shaders of its materials and throws them away at the end.
  const copies = new Map<T.Material, T.Material>(),
    copy = (m: T.Material) => copies.get(m) ?? copies.set(m, m.clone()).get(m)!;
  root.traverse((o) => {
    if (o instanceof T.Mesh) o.material = Array.isArray(o.material) ? o.material.map(copy) : copy(o.material);
  });
  for (const { material, day, night } of meta.surfaces?.emissive_night ?? [])
    for (const m of copies.values()) if (m.name === material) m.userData.glow = [day, night];
  applyShadowFlags(root, meta, false, true);
  recolour(root, meta, home);
  showOn(root, meta, idle(...words, plan.primary));
  hangBoards(root, meta, createLedRibbonTexture(home, words));
  letter(root, meta, sign, nameless ? "" : ground, false);

  // Seen from the middle of the plot.
  const x = pitch.x - p.x,
    z = pitch.z - p.z,
    y = pitch.y + 0.2;
  root.position.set(x, y, z);
  s.root.add(root);
  if (!meta.touchline?.hide_procedural_dugouts) {
    const benches = new T.Scene(),
      group = new T.Group();
    dugouts(benches, l, w, [sign, sign], budget.detail, true);
    group.add(...benches.children.slice());
    group.position.set(x - l / 2, y, z - w / 2);
    s.root.add(group);
  }

  const { spread } = plotFor(side > 0 ? -1 : 1, model.reach),
    from = -side * 8.5 - p.x,
    to = -side * (197.5 + spread.x) - p.x,
    [half, deep] = model.well;
  s.use("paving");
  const hole = pitch.y ? { x: [x - half, x + half] as [number, number], z: [z - deep, z + deep] as [number, number] } : undefined;
  for (const a of around([Math.min(from, to), Math.max(from, to)], [-99.5 - spread.z - p.z, 53.5 - p.z], hole))
    s.box(a.x, 0.07, a.z, a.width, 0.15, a.depth, 0x94958e);
  if (hole) s.box(x, pitch.y + 0.07, z, 2 * half, 0.15, 2 * deep, 0x94958e);
  return true;
}
