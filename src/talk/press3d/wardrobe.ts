import * as T from "three";
import { PART, loadAthletes, type AthleteArt, type AthleteMeta, type Variant } from "../../screens/career/live/three/athleteModel";
import { raiseTable } from "../../screens/career/live/three/raise";
import { turningCentres } from "../../screens/career/live/three/skinning";
import data from "./maps/wardrobe.json";

// People who are no footballers. Head, hands and shoes are the match
// athlete's, the clothes come from tools/makehuman/wardrobe, draped over
// somebody who sits. A woman is the same mesh, moved into her shape.

export type Sex = "man" | "woman";
/** Shoulders of somebody who sits at a desk, and not of an athlete. */
export const NARROW: Record<Sex, number> = { man: 0.945, woman: 0.96 };
export type Garment = "shirt" | "jumper" | "zip" | "hoodie" | "jacket" | "trousers";

interface Entry {
  count: number;
  position: number;
  normal: number;
  uv: number;
  bones: number;
  shares: number;
  detail: number;
  mass: number;
  levels: { offset: number; count: number }[];
  /** What a raised arm does to it: bytes of raise.bin. */
  raise?: { offset: number; size: number };
}
const garments = data.garments as unknown as Record<`${Sex}.${Garment}`, Entry>;
type Config = AthleteMeta["config"];

export interface Wardrobe {
  people: Record<Sex, AthleteArt>;
  /** A garment in one of `levels` levels of detail, the best first. Everybody who wears it shares it. */
  garment(sex: Sex, kind: Garment, level: number): T.BufferGeometry;
  dispose(): void;
}
export const levels = 3;

/** Where the bones of a rig start, from the hips. */
export function joints(config: Config) {
  const at: T.Vector3[] = [];
  const joint = (k: number): T.Vector3 => {
    const [parent, x, y, z] = config[k];
    return (at[k] ??= new T.Vector3(x, y, z).add(parent < 0 ? new T.Vector3() : joint(parent)));
  };
  config.forEach((_, k) => joint(k));
  return at;
}

/** Where the cloth turns. Sleeves stay round at a bent elbow. Everywhere else the
 * plain mix holds: the clothes were draped with it, and lie as they fell. */
export function bends(config: Config, { position, skinIndex, skinWeight }: Record<string, T.BufferAttribute>) {
  const centre = turningCentres(config, position.array, skinIndex.array, skinWeight.array, position.count);
  for (let i = 0; i < position.count; i++) {
    const on = (bone: number) => [0, 1, 2, 3].reduce((sum, k) => sum + (skinIndex.array[i * 4 + k] === bone ? skinWeight.array[i * 4 + k] / 255 : 0), 0);
    const elbow = [6, 12].map((arm) => Math.min(on(arm), on(arm + 1)) * (on(arm) + on(arm + 1)) ** 4);
    centre.setW(i, 1 - T.MathUtils.smoothstep(Math.max(...elbow), 0, 0.12));
  }
  return centre;
}

/** Everything that clothes hide would only cost, and come out through a fold. */
function shows(meta: AthleteMeta, bin: ArrayBuffer) {
  const p = new Float32Array(bin.slice(meta.position, meta.position + meta.count * 12)),
    part = new Uint8Array(bin.slice(meta.part, meta.part + meta.count)),
    detail = new Uint8Array(bin.slice(meta.detail, meta.detail + meta.count * 4)),
    bones = new Uint8Array(bin.slice(meta.skinIndex, meta.skinIndex + meta.count * 4)),
    shares = new Uint8Array(bin.slice(meta.skinWeight, meta.skinWeight + meta.count * 4));
  const forearm = (i: number) => [0, 1, 2, 3].reduce((sum, k) => sum + (/^(7|8|13|14)$/.test(String(bones[i * 4 + k])) ? shares[i * 4 + k] : 0), 0) > 127;
  return (i: number) => {
    const [x, y, z] = [Math.abs(p[i * 3]), p[i * 3 + 1], p[i * 3 + 2]];
    if (part[i] === PART.shirt || part[i] === PART.shorts) return false;
    // The ankle, in a plain sock
    if (part[i] === PART.socks) return y < -0.79 && detail[i * 4 + 1] < 128;
    // Studs are no use in here.
    if (part[i] === PART.boots) return detail[i * 4 + 1] !== 100;
    if (part[i] !== PART.skin) return true;
    // Head and neck, down to where an open collar ends
    if (x < 0.13 && y > 0.3) return y > 0.505 + 0.35 * Math.max(0, x - 0.055) - (z > 0.01 ? 0.17 * Math.max(0, 1 - x / 0.115) : 0);
    return y < 0.01 && forearm(i);
  };
}

/** What makes the athlete a woman: a last morph that is always on, her own normals and rig, and no beard. */
function woman(meta: AthleteMeta, bin: ArrayBuffer): Variant {
  const { config, arms, height, count, vertex, move, normal } = data.woman;
  const his = joints(meta.config),
    hers = joints(config as Config);
  return {
    meta: { config: config as Config, arms, height },
    change(attributes, morphs) {
      const which = new Uint16Array(bin, vertex, count),
        by = new Int16Array(bin, move, count * 3),
        turned = new Int8Array(bin, normal, count * 3);
      const { position, normal: n, part, detail } = attributes;
      const all = new Float32Array(position.count * 3);
      which.forEach((v, i) => {
        for (let c = 0; c < 3; c++) {
          all[v * 3 + c] = by[i * 3 + c] * data.moveStep;
          n.array[v * 3 + c] = turned[i * 3 + c];
        }
      });
      // Her shoes are two sizes smaller, and stand where her feet are.
      const p = new T.Vector3(),
        from = new T.Vector3(),
        to = new T.Vector3();
      for (let i = 0; i < position.count; i++) {
        const kind = part.getX(i);
        if (kind === PART.skin) detail.setZ(i, 0);
        if (kind !== PART.boots && kind !== PART.socks) continue;
        p.fromBufferAttribute(position, i);
        const k = p.x < 0 ? 4 : 10;
        const up = kind === PART.boots ? 0 : T.MathUtils.clamp((p.y - his[k + 1].y) / (his[k].y - his[k + 1].y), 0, 1);
        from.lerpVectors(his[k + 1], his[k], up);
        to.lerpVectors(hers[k + 1], hers[k], up);
        const size = kind === PART.boots ? 0.9 : 0.86;
        to.add(p.clone().sub(from).multiply(from.set(size, kind === PART.boots ? 1 : 0, size))).sub(p);
        to.toArray(all, i * 3);
      }
      const attribute = new T.BufferAttribute(all, 3);
      attribute.name = "woman";
      morphs.push(attribute);
    },
  };
}

/** Everybody and everything that they can wear. */
export async function loadWardrobe(signal: AbortSignal): Promise<Wardrobe> {
  const lifted = fetch(new URL("./maps/raise.bin", import.meta.url), { signal });
  // Waited for below. Who leaves before that stops both.
  lifted.catch(() => {});
  const response = await fetch(new URL("./maps/wardrobe.bin", import.meta.url), { signal });
  if (!response.ok) throw new Error("Missing wardrobe.bin");
  const bin = await response.arrayBuffer();
  const shoulders = await (await lifted).arrayBuffer();
  const [man, lady] = await loadAthletes(signal, (meta, body) => {
    const keep = shows(meta, body);
    return [{ keep }, { ...woman(meta, bin), keep }];
  });
  const made = new Map<string, T.BufferGeometry>();
  function garment(sex: Sex, kind: Garment, level: number) {
    const key = `${sex}.${kind}` as const,
      own = `${key}.${level}`;
    let g = made.get(own);
    if (g) return g;
    const e = garments[key],
      first = level ? garment(sex, kind, 0) : undefined;
    g = new T.BufferGeometry();
    if (first) {
      for (const [name, attribute] of Object.entries(first.attributes)) g.setAttribute(name, attribute);
      g.morphAttributes.position = first.morphAttributes.position;
      g.userData.raise = first.userData.raise;
    } else {
      const wide = (offset: number, size: number, step: number) =>
        new T.BufferAttribute(Float32Array.from(new Int16Array(bin, offset, e.count * size), (v) => v * step), size);
      const bytes = (offset: number, share: boolean) => new T.BufferAttribute(new Uint8Array(bin, offset, e.count * 4), 4, share);
      g.setAttribute("position", wide(e.position, 3, data.step));
      g.setAttribute("normal", new T.BufferAttribute(new Int8Array(bin, e.normal, e.count * 3), 3, true));
      g.setAttribute("uv", wide(e.uv, 2, data.uvStep));
      g.setAttribute("skinIndex", bytes(e.bones, false));
      g.setAttribute("skinWeight", bytes(e.shares, true));
      g.setAttribute("detail", bytes(e.detail, true));
      if (e.raise) {
        const face = new T.BufferAttribute(new Uint16Array(e.count), 1);
        g.userData.raise = raiseTable(shoulders.slice(e.raise.offset, e.raise.offset + e.raise.size), face);
        g.setAttribute("face", face);
        g.setAttribute("centre", bends((sex === "man" ? man : lady).meta.config, g.attributes as Record<string, T.BufferAttribute>));
      }
      const mass = wide(e.mass, 3, data.moveStep);
      mass.name = "mass";
      g.morphAttributes.position = [mass];
    }
    g.morphTargetsRelative = true;
    const { offset, count } = e.levels[level];
    g.setIndex(new T.BufferAttribute(new Uint16Array(bin, offset, count), 1));
    g.boundingSphere = new T.Sphere(new T.Vector3(), 1.2);
    made.set(own, g);
    return g;
  }
  return {
    people: { man, woman: lady },
    garment,
    dispose: () =>
      made.forEach((g) => {
        g.userData.raise?.dispose();
        g.dispose();
      }),
  };
}
