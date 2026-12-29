import * as T from "three";
import { randomStream } from "../../screens/career/live/three/surfaces";
import { fieldAt } from "./field";
import type { Rect } from "./layout";
import { meadow } from "./grass";
import { coat, type Palette } from "./materials";
import type { TreeSpot } from "./trees";

/** Side of a cell of the ground before the outer ones are pulled away, and their number. */
const side = 18,
  cells = 100,
  half = (side * cells) / 2;

/** How many times further away the outer hills are than on the flat map, to fade in the haze at the horizon. */
const pulled = (away: number) => 1 + 3.6 * (Math.max(0, away - 520) / 380) ** 2;
/** The place on the flat map of something `away` metres from the middle. */
export function onMap(away: number) {
  let v = away;
  for (let i = 0; i < 24; i++) v = (v + away / pulled(v)) / 2;
  return v;
}

/** The flat cells around a `hole` make way for four strips that end at its very edge. The vertices keep their places. */
function cut(land: T.PlaneGeometry, hole: Rect) {
  const v = land.attributes.position,
    sides = (at: number, size: number) => [Math.floor((at - size / 2) / side) * side, at - size / 2, at + size / 2, Math.ceil((at + size / 2) / side) * side],
    [west, left, right, east] = sides(hole.x, hole.width),
    [north, back, front, south] = sides(hole.z, hole.depth);
  const index = Array.from(land.index!.array),
    kept: number[] = [];
  for (let i = 0; i < index.length; i += 3) {
    const [x, z] = [0, 1].map((k) => index.slice(i, i + 3).reduce((sum, j) => sum + (k ? v.getZ(j) : v.getX(j)), 0) / 3);
    if (x < west || x > east || z < north || z > south) kept.push(...index.slice(i, i + 3));
  }
  const strips = [
    [west, east, north, back],
    [west, east, front, south],
    [west, left, back, front],
    [right, east, back, front],
  ].filter(([a, b, c, d]) => b > a && d > c);
  const places = strips.flatMap(([a, b, c, d]) => [a, c, b, c, a, d, b, d]),
    count = places.length / 2,
    at = (k: number) => [places[2 * k], places[2 * k + 1]];
  const add = (name: string, size: number, value: (x: number, z: number) => number[]) => {
    const extra = Array.from({ length: count }, (_, k) => value(at(k)[0], at(k)[1])).flat();
    land.setAttribute(name, new T.Float32BufferAttribute([...land.attributes[name].array, ...extra], size));
  };
  const first = v.count;
  add("position", 3, (x, z) => [x, 0, z]);
  add("normal", 3, () => [0, 1, 0]);
  add("uv", 2, (x, z) => [x, -z]);
  strips.forEach((_, k) => {
    const o = first + 4 * k;
    kept.push(o, o + 2, o + 1, o + 1, o + 2, o + 3);
  });
  land.setIndex(kept);
  return land;
}

/**
 * Rolling fields around a site that is flat up to `flat` metres from the `middle`. `phase` and `rough` make them those of
 * one place. `valley` is the share of their height that the hills keep somewhere, for a river. `colour` is that of the grass.
 * `hole` is a part of the flat land that is left out, for a pitch below the street.
 */
export function hills(
  palette: Palette,
  flat: number,
  phase: number,
  rough: () => number,
  valley?: (x: number, z: number) => number,
  colour = meadow,
  { middle = { x: 0, z: 0 }, hole }: { middle?: { x: number; z: number }; hole?: Rect } = {},
) {
  const land = new T.PlaneGeometry(2 * half, 2 * half, cells, cells);
  land.rotateX(-Math.PI / 2);
  const v = land.attributes.position as T.BufferAttribute;
  for (let i = 0; i < v.count; i++) {
    const x = v.getX(i),
      z = v.getZ(i),
      r = Math.max(0, Math.hypot(x - middle.x, z - middle.z) - flat);
    const far = pulled(Math.max(Math.abs(x), Math.abs(z)));
    land.attributes.uv.setXY(i, x * far, -z * far);
    const y = Math.min(1, r / 248) * (29 + 21 * Math.sin(x / 74 + phase) * Math.cos(z / 55) + rough() * 3);
    v.setXYZ(i, x * far, y * (0.7 + 0.3 * far) * (valley?.(x * far, z * far) ?? 1), z * far);
  }
  land.computeVertexNormals();
  const mesh = new T.Mesh(coat(hole ? cut(land, hole) : land, "lawn", colour), palette.land);
  mesh.receiveShadow = true;
  const corner = (i: number) => new T.Vector3().fromBufferAttribute(v, i);
  return {
    mesh,
    /** The place on the ground for one on the flat map. */
    over(x: number, z: number) {
      // The ground is a grid of triangles. A road has to lie on their very faces.
      const gx = T.MathUtils.clamp((x + half) / side, 0, cells - 0.001),
        gz = T.MathUtils.clamp((z + half) / side, 0, cells - 0.001);
      const [i, j] = [Math.floor(gx), Math.floor(gz)],
        [p, q] = [gx - i, gz - j],
        at = (a: number, c: number) => corner((j + c) * (cells + 1) + i + a);
      const [near, east, south] = p + q <= 1 ? [at(0, 0), at(1, 0), at(0, 1)] : [at(1, 1), at(0, 1), at(1, 0)],
        [k, l] = p + q <= 1 ? [p, q] : [1 - p, 1 - q];
      return near.clone().addScaledVector(east.sub(near), k).addScaledVector(south.sub(near), l);
    },
    /** Up to `count` trees in the hedges and woods beyond `from` metres, off the `ways`. */
    trees(seed: number, from: number, count: number, ways: T.Vector2[][], taken?: (x: number, z: number) => boolean) {
      const luck = randomStream(seed),
        found: TreeSpot[] = [];
      for (let i = 0; i < 20000 && found.length < count; i++) {
        const cell = Math.floor(luck() * cells) * (cells + 1) + Math.floor(luck() * cells),
          [a, c] = [luck(), luck()],
          [p, q, r, s] = [0, 1, cells + 1, cells + 2].map((k) => corner(cell + k));
        const { x, y, z } = p.lerp(q, a).lerp(r.lerp(s, a), c);
        const away = Math.hypot(x - middle.x, z - middle.z);
        if (away < from || away > 1000 || taken?.(x, z)) continue;
        const { rim, wood } = fieldAt(x, z);
        if (!wood && rim > 3.5) continue;
        if (ways.some((way) => way.some((p) => Math.hypot(p.x - x, p.y - z) < 7))) continue;
        found.push({ x, y: y - 0.4, z, r: 3 + luck() * 3.5, kind: wood || luck() < 0.7 ? (luck() < 0.6 ? "oak" : "plane") : "poplar" });
      }
      return found;
    },
  };
}
