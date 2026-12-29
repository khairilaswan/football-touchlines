import * as T from "three";
import { randomStream } from "../../screens/career/live/three/surfaces";
import { fieldAt } from "./field";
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

/**
 * Rolling fields around a site that is flat up to `flat` metres from the middle. `phase` and `rough` make them those of
 * one place. `valley` is the share of their height that the hills keep somewhere, for a river. `colour` is that of the grass.
 */
export function hills(
  palette: Palette,
  flat: number,
  phase: number,
  rough: () => number,
  valley?: (x: number, z: number) => number,
  colour = meadow,
) {
  const land = new T.PlaneGeometry(2 * half, 2 * half, cells, cells);
  land.rotateX(-Math.PI / 2);
  const v = land.attributes.position as T.BufferAttribute;
  for (let i = 0; i < v.count; i++) {
    const x = v.getX(i),
      z = v.getZ(i),
      r = Math.max(0, Math.hypot(x, z) - flat);
    const far = pulled(Math.max(Math.abs(x), Math.abs(z)));
    land.attributes.uv.setXY(i, x * far, -z * far);
    const y = Math.min(1, r / 248) * (29 + 21 * Math.sin(x / 74 + phase) * Math.cos(z / 55) + rough() * 3);
    v.setXYZ(i, x * far, y * (0.7 + 0.3 * far) * (valley?.(x * far, z * far) ?? 1), z * far);
  }
  land.computeVertexNormals();
  const mesh = new T.Mesh(coat(land, "lawn", colour), palette.land);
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
        const away = Math.hypot(x, z);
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
