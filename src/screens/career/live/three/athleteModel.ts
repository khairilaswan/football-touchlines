/// <reference types="vite/client" />
import * as T from "three";
import type { Arms } from "./athlete";
import type { Identity } from "./identity";
import { BOOTS, SOCKS, type KitChoice } from "./kitChoices";
import { loadMotion, type Motion } from "./capture";
import { scalpGeometry } from "./hairFur";
import { Bust, groom, plant } from "./hairGroom";
import type { Edges } from "./hairline";
import type { Hairdo } from "./hairStyles";
import { turningCentres } from "./skinning";
import { anatomyAttributes } from "./anatomy";
import { raiseTable } from "./raise";
import { collars } from "./collars";
import { portraitMesh } from "./portraitMesh";
import rigData from "./maps/athlete/athlete.json";

// The match athlete built from MakeHuman by tools/makehuman (see its README).
// One vertex buffer holds the body, kit, boots, eyes, brows and every hair
// style; each detail level is an index list into it. A player's geometry
// indexes only the hair style they wear, so the other styles cost nothing.

/** What `part` holds for each vertex. Hair styles are HAIR + style index. */
export const PART = { skin: 0, shirt: 1, shorts: 2, socks: 3, boots: 4, eyes: 5, brows: 6, teeth: 7, tongue: 8, lashes: 9, hair: 10 } as const;

interface Triangles {
  offset: number;
  count: number;
}

export interface AthleteMeta {
  /** Rig bind pose: [parent, x, y, z] per bone, like athlete.ts. */
  config: [number, number, number, number][];
  /** How long the arms are. The skin was made with shorter ones, and is stretched. */
  arms: Arms;
  count: number;
  hairStyles: string[];
  morphStep: number;
  /** Mean linear colour of each skin texture, light to dark. */
  skins: [number, number, number][];
  /** Mean brightness of each features atlas slot: eyes, brows, then hair styles. */
  features: number[];
  /** Metres across the kit's shared picture. */
  kit: number;
  /** Where bare arms, legs, calves and hands lie in that picture: x, y, width, height, from 0 to 1. */
  charts: Record<"arm" | "leg" | "calf" | "hand", number[]>;
  /** Pelvis-relative mouth height, front of the face, nose height. */
  face: [number, number, number];
  height: number;
  position: number;
  normal: number;
  uv: number;
  skinIndex: number;
  skinWeight: number;
  part: number;
  detail: number;
  morphs: { name: string; offset: number }[];
  /** Expressions of the face. Only `count` vertices move: `rows` holds the place of each vertex in `table`, from 1. */
  faces: { names: string[]; count: number; rows: number; table: number };
  /** What everybody wears, then what each kind of socks and boots adds: also
   * the knees and calves that some socks leave bare. */
  levels: (Triangles & { worn: { socks: Triangles[]; boots: Triangles[] } })[];
}

/** What of a player's clothes changes the shape. */
export type Cut = Pick<KitChoice, "socks" | "boots" | "collar">;

export interface AthleteArt {
  meta: AthleteMeta;
  /** One geometry per detail level, hair style (-1 for none), socks, boots and collar, shared by every player. */
  geometry(level: number, hair: number, choice?: Cut): T.BufferGeometry;
  geometries: Map<number, T.BufferGeometry>;
  grooms: Map<string, T.BufferGeometry>;
  /** How far each expression moves and turns the vertices of the face. All players read the same table. */
  faces: T.DataTexture;
  /** What a raised arm does to the cloth of the shoulder: see raise.ts. */
  raise?: T.DataTexture;
  /** The scalp alone, in this many layers, for short hair seen from close by. */
  scalp(layers: number): T.BufferGeometry;
  /** The locks of a hair style on this head, shared by everybody who wears it. `fine` is 1 for a close look and 0 for less. */
  locks(style: Hairdo, edges: Edges, fine: number, seed: number): T.BufferGeometry;
  features: T.Texture;
  /** Creases, seams and padding of the kit: slopes in red and green, depth in blue. */
  kit: T.Texture;
  skins: T.Texture[];
  /** Recorded movement. Without it the players move by formula. */
  motion?: Motion;
}

/** The top of the shoulder belongs to the shoulder blade as much as to the arm.
 * Skinned to the arm alone it folds in under the joint as the arm goes up, and
 * leaves a notch by the neck; on the blade alone it stands up as a knob. */
export function capShoulders(meta: Pick<AthleteMeta, "count" | "config">, attributes: Record<string, T.BufferAttribute>) {
  const joint = (k: number): number[] => {
    const [parent, x, y, z] = meta.config[k];
    const up = parent < 0 ? [0, 0, 0] : joint(parent);
    return [x + up[0], y + up[1], z + up[2]];
  };
  const p = attributes.position.array as Float32Array,
    bones = attributes.skinIndex.array as Uint8Array,
    weights = attributes.skinWeight.array as Uint8Array;
  for (const [arm, blade] of [[6, 18], [12, 19]]) {
    const [jx, jy, jz] = joint(arm);
    for (let i = 0; i < meta.count; i++) {
      const x = (p[i * 3] - jx) * Math.sign(jx),
        y = p[i * 3 + 1] - jy,
        z = p[i * 3 + 2] - jz;
      const far = Math.hypot(x, y, z);
      if (far > 0.17 || far < 1e-4) continue;
      let from = -1,
        to = -1,
        least = -1;
      for (let k = i * 4; k < i * 4 + 4; k++) {
        if (bones[k] === arm) from = k;
        else if (bones[k] === blade) to = k;
        else if (least < 0 || weights[k] < weights[least]) least = k;
      }
      if (from < 0 || !weights[from]) continue;
      // From nothing at the side of the arm to half of it straight above the joint.
      const share = 0.48 * T.MathUtils.smoothstep(y / far, -0.15, 0.85) * (1 - T.MathUtils.smoothstep(far, 0.13, 0.17));
      let moved = Math.round(weights[from] * share);
      if (!moved) continue;
      if (to < 0) {
        to = least;
        moved += weights[to];
        weights[from] += weights[to];
        bones[to] = blade;
        weights[to] = 0;
      }
      weights[from] -= moved;
      weights[to] += moved;
    }
  }
}

/** Skin that lies under the collar moves with the shirt there. On its own weights
 * it comes out through the collar when a player shrugs or turns his head. */
export function tuckNeck(meta: Pick<AthleteMeta, "count">, attributes: Record<string, T.BufferAttribute>) {
  const p = attributes.position.array,
    part = attributes.part.array,
    bones = attributes.skinIndex.array as Uint8Array,
    weights = attributes.skinWeight.array as Uint8Array;
  const near = (kind: number, low: number, high: number) => {
    const found: number[] = [];
    for (let i = 0; i < meta.count; i++) {
      const y = p[i * 3 + 1];
      if (part[i] === kind && y > low && y < high && Math.abs(p[i * 3]) < 0.15 && !(attributes.detail.array[i * 4 + 1] > 127)) found.push(i);
    }
    return found;
  };
  const shirt = near(PART.shirt, 0.36, 0.6);
  for (const i of near(PART.skin, 0.38, 0.588)) {
    let best = -1,
      least = 0.05 * 0.05;
    for (const k of shirt) {
      const d = (p[i * 3] - p[k * 3]) ** 2 + (p[i * 3 + 1] - p[k * 3 + 1]) ** 2 + (p[i * 3 + 2] - p[k * 3 + 2]) ** 2;
      if (d < least) {
        least = d;
        best = k;
      }
    }
    if (best < 0) continue;
    const share = 1 - T.MathUtils.smoothstep(p[i * 3 + 1], 0.556, 0.588);
    const sum = new Map<number, number>();
    for (let k = 0; k < 4; k++) {
      sum.set(bones[i * 4 + k], (sum.get(bones[i * 4 + k]) ?? 0) + (1 - share) * weights[i * 4 + k]);
      sum.set(bones[best * 4 + k], (sum.get(bones[best * 4 + k]) ?? 0) + share * weights[best * 4 + k]);
    }
    const four = [...sum].sort((a, b) => b[1] - a[1]).slice(0, 4);
    const total = four.reduce((n, [, w]) => n + w, 0);
    let left = 255;
    for (let k = 3; k >= 0; k--) {
      const w = k ? Math.round(((four[k]?.[1] ?? 0) / total) * 255) : left;
      bones[i * 4 + k] = four[k]?.[0] ?? 0;
      weights[i * 4 + k] = w;
      left -= w;
    }
  }
}

const COLLARS = ["crew", "v_neck", "polo", "stand"] as const;

/** Vertices in one row of the table of expressions. Each takes two texels: where it goes, and how its normal turns. */
export const FACE_ROW = 512;

function faceTable({ faces }: AthleteMeta, bin: ArrayBuffer, extra: [number, number][]) {
  const lines = Math.ceil((faces.count + extra.length) / FACE_ROW),
    poses = faces.names.length;
  const raw = new Int16Array(bin, faces.table, poses * faces.count * 6),
    data = new Uint16Array(FACE_ROW * 2 * lines * poses * 4);
  for (let k = 0; k < poses; k++)
    for (let i = 0; i < faces.count; i++) {
      const from = (k * faces.count + i) * 6,
        to = ((k * lines + Math.floor(i / FACE_ROW)) * FACE_ROW + (i % FACE_ROW)) * 8;
      // Millimetres, because half floats are coarse near zero.
      for (let c = 0; c < 3; c++) data[to + c] = T.DataUtils.toHalfFloat(raw[from + c] / 100);
      for (let c = 0; c < 3; c++) data[to + 4 + c] = T.DataUtils.toHalfFloat(raw[from + 3 + c] / 10000);
    }
  // An inserted vertex must follow both neighbours through a blink or shout.
  for (let k = 0; k < poses; k++) {
    const sample = (row: number, c: number) => row ? raw[(k * faces.count + row - 1) * 6 + c] : 0;
    extra.forEach(([a, b], j) => {
      const to = (k * lines * FACE_ROW + faces.count + j) * 8;
      for (let c = 0; c < 6; c++) {
        data[to + c + Number(c >= 3)] = T.DataUtils.toHalfFloat((sample(a, c) + sample(b, c)) / (c < 3 ? 200 : 20000));
      }
    });
  }
  const table = new T.DataTexture(data, FACE_ROW * 2, lines * poses, T.RGBAFormat, T.HalfFloatType);
  table.needsUpdate = true;
  return table;
}

/** Another person made from the same asset, such as the people of the press room (see src/talk/press3d). */
export interface Variant {
  meta?: Partial<AthleteMeta>;
  /** Change the arrays before anything is worked out from them. `morphs` can grow. */
  change?(attributes: Record<string, T.BufferAttribute>, morphs: T.BufferAttribute[]): void;
  /** Which vertices of the body show. A triangle needs all three. */
  keep?(vertex: number): boolean;
}

/** Build the shared attributes and the per-level index lists from the asset. It writes into `bin`. */
export function parseAthlete(meta: AthleteMeta, bin: ArrayBuffer, { change, keep }: Variant = {}, lifted?: ArrayBuffer) {
  const n = meta.count;
  const attributes: Record<string, T.BufferAttribute> = {
    position: new T.BufferAttribute(new Float32Array(bin, meta.position, n * 3), 3),
    normal: new T.BufferAttribute(new Int8Array(bin, meta.normal, n * 3), 3, true),
    uv: new T.BufferAttribute(new Float32Array(bin, meta.uv, n * 2), 2),
    skinIndex: new T.BufferAttribute(new Uint8Array(bin, meta.skinIndex, n * 4), 4),
    skinWeight: new T.BufferAttribute(new Uint8Array(bin, meta.skinWeight, n * 4), 4, true),
    part: new T.BufferAttribute(new Uint8Array(bin, meta.part, n), 1),
    detail: new T.BufferAttribute(new Uint8Array(bin, meta.detail, n * 4), 4, true),
    face: new T.BufferAttribute(new Uint16Array(bin, meta.faces.rows, n), 1),
  };
  const morphs = meta.morphs.map(({ name, offset }) => {
    const raw = new Int16Array(bin, offset, n * 3);
    const delta = new Float32Array(n * 3);
    for (let i = 0; i < delta.length; i++) delta[i] = raw[i] * meta.morphStep;
    const attribute = new T.BufferAttribute(delta, 3);
    attribute.name = name;
    return attribute;
  });
  change?.(attributes, morphs);
  capShoulders(meta, attributes);
  tuckNeck(meta, attributes);
  anatomyAttributes(attributes);
  attributes.centre = turningCentres(meta.config, attributes.position.array, attributes.skinIndex.array, attributes.skinWeight.array, n);
  const part = attributes.part.array as Uint8Array;
  // Per level: the indices of everything but hair, and of each hair style.
  const levels = meta.levels.map(({ offset, count, worn }) => {
    const all = new Uint32Array(bin, offset, count);
    const body: number[] = [];
    const hair: number[][] = meta.hairStyles.map(() => []);
    for (let t = 0; t < count; t += 3) {
      const p = part[all[t]];
      if (keep && !(keep(all[t]) && keep(all[t + 1]) && keep(all[t + 2]))) continue;
      const into = p >= PART.hair ? hair[p - PART.hair] : body;
      into.push(all[t], all[t + 1], all[t + 2]);
    }
    const added = (list: Triangles[]) =>
      list.map((t) => Array.from(new Uint32Array(bin, t.offset, t.count)).filter((_, i, own) => !keep || [0, 1, 2].every((k) => keep(own[i - (i % 3) + k]))));
    return { body, hair, socks: added(worn.socks), boots: added(worn.boots) };
  });
  // The far export drops the eyeballs and brows completely, exposing pink
  // inner lids. Keep the small reduced eye set even on Low and at distance.
  const far = levels[levels.length - 1].body;
  if (!far.some((i) => part[i] === PART.eyes)) {
    for (let l = levels.length - 2; l >= 0; l--) {
      const features = levels[l].body.filter((i) => part[i] === PART.eyes || part[i] === PART.brows);
      if (features.length) {
        far.push(...features);
        break;
      }
    }
  }
  const raise = lifted && raiseTable(lifted, attributes.face);
  const geometries = new Map<number, T.BufferGeometry>();
  const portrait = portraitMesh(attributes, morphs, levels[0].body, meta.faces.count);
  let close: ReturnType<typeof portrait.build> | undefined;
  let bounds: T.Sphere | undefined;
  // The other collars are sewn for the first kit that has one. A crew neck costs nothing.
  const sewn = () => (sewing ??= collars(attributes, morphs, levels.map(({ body }) => body), meta.config));
  let sewing: ReturnType<typeof collars> | undefined;
  let sewnClose: typeof close;
  function geometry(level: number, hair: number, choice?: Cut) {
    const l = T.MathUtils.clamp(level, 0, levels.length - 1);
    const h = hair >= 0 && hair < meta.hairStyles.length ? hair : -1;
    const socks = choice?.socks ?? SOCKS.regular;
    // Laces are too small to draw from a distance, so boots with and without them are one there.
    const boots = choice && (levels[l].boots[choice.boots].length || levels[l].boots[BOOTS.laced].length) ? choice.boots : BOOTS.laced;
    // Other clothes than a shirt have no neckline to change.
    const collar = keep || !choice?.collar || choice.collar === "v_insert" ? "crew" : choice.collar;
    const key = (((level < 0 ? levels.length : l) * 16 + h + 1) * 9 + socks * 3 + boots) * COLLARS.length + COLLARS.indexOf(collar);
    let g = geometries.get(key);
    if (!g) {
      g = new T.BufferGeometry();
      const { body, hair: styles, ...worn } = levels[l];
      let shape = { attributes, morphs, body };
      if (collar !== "crew") {
        const own = sewn();
        if (level < 0) sewnClose ??= portraitMesh(own.attributes, own.morphs, own.rest[0], meta.faces.count).build();
        const { body: rest, ...buffers } = level < 0 ? sewnClose! : { ...own, body: own.rest[l] };
        shape = { ...buffers, body: rest.concat(own.necks[collar][l]) };
      } else if (level < 0) shape = close ??= portrait.build();
      for (const [name, attribute] of Object.entries(shape.attributes)) g.setAttribute(name, attribute);
      g.morphAttributes.position = shape.morphs;
      g.morphTargetsRelative = true;
      const index = shape.body.concat(worn.socks[socks], worn.boots[boots], h < 0 ? [] : styles[h]);
      g.setIndex(g.attributes.position.count < 65536 ? new T.Uint16BufferAttribute(index, 1) : new T.Uint32BufferAttribute(index, 1));
      // Every player shares one bounding sphere, set per mesh in players.ts.
      bounds ??= new T.Sphere(new T.Vector3(0, 0, 0), 1.2);
      g.boundingSphere = bounds;
      geometries.set(key, g);
    }
    return g;
  }
  function scalp(layers: number) {
    const key = -layers;
    if (!geometries.has(key)) geometries.set(key, scalpGeometry(attributes, morphs, levels[0].body, layers));
    return geometries.get(key)!;
  }
  let bust: Bust | undefined;
  const grooms = new Map<string, T.BufferGeometry>();
  function locks(style: Hairdo, edges: Edges, fine: number, seed: number) {
    const key = JSON.stringify([style, edges.line, edges.left, fine, seed]);
    let g = grooms.get(key);
    if (!g) {
      const { skinIndex: bones, skinWeight: weights } = attributes;
      bust ??= new Bust(attributes, (i) => [0, 1, 2, 3].some((k) => [6, 7, 8, 12, 13, 14].includes(bones.getComponent(i, k)) && weights.getComponent(i, k) > 0.5));
      g = groom(bust, plant(attributes, levels[0].body, 1500, edges), style, edges, fine, seed + 1);
      // Somebody who tries every style in the editor leaves many behind. A
      // geometry that is still worn goes to the graphics card again by itself.
      if (grooms.size > 40) {
        const [[old, first]] = grooms;
        first.dispose();
        grooms.delete(old);
      }
    } else grooms.delete(key);
    grooms.set(key, g);
    return g;
  }
  return { geometry, geometries, grooms, scalp, locks, faces: faceTable(meta, bin, portrait.rows), raise };
}

async function image(url: URL, signal: AbortSignal, colour = true) {
  const response = await fetch(url, { signal });
  if (!response.ok) throw new Error("Missing athlete texture " + url.pathname);
  const bitmap = await createImageBitmap(await response.blob(), {
    imageOrientation: "flipY",
    colorSpaceConversion: colour ? "default" : "none",
  });
  const texture = new T.Texture(bitmap as unknown as HTMLImageElement);
  texture.flipY = false;
  texture.colorSpace = colour ? T.SRGBColorSpace : T.NoColorSpace;
  texture.anisotropy = 4;
  texture.needsUpdate = true;
  return texture;
}

/** Load the MakeHuman athlete; reject (and let the caller fall back to the code body) on any failure. */
export const loadAthlete = async (signal: AbortSignal): Promise<AthleteArt> => (await loadAthletes(signal, () => [{}]))[0];

/** Several kinds of people who share the pictures. `kinds` is asked once the asset is there. */
export async function loadAthletes(signal: AbortSignal, kinds: (meta: AthleteMeta, bin: ArrayBuffer) => Variant[]): Promise<AthleteArt[]> {
  // Bundle the rig with the lazy stadium chunk. Vite needs a literal URL
  // here to copy the binary asset into the packaged desktop game.
  const meta: AthleteMeta = {
    ...rigData,
    config: rigData.config.map(([parent, x, y, z]) => [parent, x, y, z]),
    skins: rigData.skins.map(([r, g, b]) => [r, g, b]),
    face: [rigData.face[0], rigData.face[1], rigData.face[2]],
  };
  const shoulders = fetch(new URL("./maps/athlete/raise.bin", import.meta.url), { signal });
  const response = await fetch(new URL("./maps/athlete/athlete.bin", import.meta.url), { signal });
  if (!response.ok) throw new Error("Missing athlete.bin");
  const bin = await response.arrayBuffer();
  const lifted = await (await shoulders).arrayBuffer();
  const skinUrls = [
    new URL("./maps/athlete/skin0.webp", import.meta.url),
    new URL("./maps/athlete/skin1.webp", import.meta.url),
    new URL("./maps/athlete/skin2.webp", import.meta.url),
    new URL("./maps/athlete/skin3.webp", import.meta.url),
    new URL("./maps/athlete/skin4.webp", import.meta.url),
    new URL("./maps/athlete/skin5.webp", import.meta.url),
  ].slice(0, meta.skins.length);
  // A match can go on without the recordings, on the older formulas.
  const moves = loadMotion(signal).catch(() => undefined);
  const [kit, features, ...skins] = await Promise.all([
    image(new URL("./maps/athlete/kit.webp", import.meta.url), signal, false),
    ...[new URL("./maps/athlete/features.webp", import.meta.url), ...skinUrls].map((url) => image(url, signal)),
  ]);
  const motion = await moves;
  return kinds(meta, bin).map((kind, i, all) => {
    const own = { ...meta, ...kind.meta };
    return { meta: own, features, kit, skins, motion, ...parseAthlete(own, i < all.length - 1 ? bin.slice(0) : bin, kind, lifted) };
  });
}

/** Frees the shapes and pictures that all bodies of one view share. */
export function freeAthlete({ geometries, grooms, features, kit, faces, raise, skins }: AthleteArt) {
  geometries.forEach((g) => g.dispose());
  grooms.forEach((g) => g.dispose());
  [features, kit, faces, raise, ...skins].forEach((map) => map?.dispose());
}

/** Which MakeHuman hair style a player wears (-1: none) and how much of
 * the scalp is painted in the hair colour (buzz cuts, cornrows, under hair).
 * It is for far away: hair.ts draws the real style near the camera. */
export function hairCut(styles: string[], p: Identity) {
  const a = p.a;
  const style = (a.hair_style ?? "").toLowerCase();
  const pick = (name: string) => ({ style: styles.indexOf(name), scalp: 0.9 });
  if (p.shaved) return { style: -1, scalp: 0.16 };
  // A strip, a bare top and flat rows are painted on the head itself.
  if (/cornrow|mohawk|horseshoe|balding/.test(style)) return { style: -1, scalp: 1 };
  if (p.buzz || /buzz|induction/.test(style)) return { style: -1, scalp: 0.8 };
  if (/short locs/.test(style) || /^twists$/.test(style)) return pick("short01");
  if (/braid|dread|locs|twist/.test(style)) return pick("braid01");
  if (/afro/.test(style) || (p.curl >= 1 && p.long <= 0.3 && !/bob|fade|fringe/.test(style))) return pick("afro01");
  if (/pony|bun|knot|plait|tied/.test(style) || (a.hair_accessory === "hair_tie" && p.long > 0)) return pick("ponytail01");
  if (p.long >= 0.76 || /long|shoulder|half up|shag/.test(style)) return pick("long01");
  if (/quiff|slick|pompadour|comb|parting|undercut|flow/.test(style)) return pick("short04");
  if (/^bob|curtain|mullet|headband|bowl|mop/.test(style) || p.long >= 0.3) return pick("short03");
  if (/curl|messy|textured|spiky|faux|high-top|flat top|tousled/.test(style) || p.curl >= 0.8) return pick("short01");
  return pick("short02");
}
