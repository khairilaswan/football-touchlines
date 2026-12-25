import * as T from "three";
import { randomStream } from "../../screens/career/live/three/surfaces";
import { Structure, shadowsOf, trim, warm } from "./architecture";
import { fieldAt, farm } from "./field";
import { meadow } from "./grass";
import { house } from "./houses";
import { overlap, at } from "./layout";
import { coat, type Palette } from "./materials";
import type { Parts } from "./parts";
import type { Plan } from "./plan";
import { lampPost } from "./props";
import { forecourt, kerbside, lanes, lanesOf, precinct, streets } from "./streets";
import type { Species } from "./treeShapes";
import type { TreeSpot } from "./trees";
import { carAt, park, type Car } from "./vehicles";

// Flat playable land surrounded by rolling fields. Variation comes only
// from club identity, independently of the current date and finances.
// Returns where the trees stand. `hedges` adds the leaves to the hedges of a group.
export function landscape(scene: T.Object3D, plan: Plan, palette: Palette, group: Parts["group"], hedges: (root: T.Object3D) => void) {
  const rng = randomStream(plan.seed),
    side = plan.side;
  // The painted ground of earlier versions took these numbers. Without the
  // gap each club would get another town.
  for (let i = 0; i < 135000; i++) rng();
  const land = new T.PlaneGeometry(1800, 1800, 100, 100);
  land.rotateX(-Math.PI / 2);
  const v = land.attributes.position;
  for (let i = 0; i < v.count; i++) {
    const x = v.getX(i),
      z = v.getZ(i),
      // Flat as far as the roads of the estate reach.
      r = Math.max(0, Math.hypot(x, z) - 372);
    // The outer hills are pulled away and up, to fade in the haze at the horizon.
    const far = 1 + 3.6 * (Math.max(0, Math.max(Math.abs(x), Math.abs(z)) - 520) / 380) ** 2;
    land.attributes.uv.setXY(i, x * far, -z * far);
    const y = Math.min(1, r / 248) * (29 + 21 * Math.sin(x / 74 + side) * Math.cos(z / 55) + rng() * 3);
    v.setXYZ(i, x * far, y * (0.7 + 0.3 * far), z * far);
  }
  land.computeVertexNormals();
  const ground = new T.Mesh(coat(land, "lawn", meadow), palette.land);
  ground.receiveShadow = true;
  scene.add(ground);

  const wear = 0.2;
  const town = new Structure(palette, wear),
    { box: b, use } = town;
  const trees: TreeSpot[] = [];
  const occupied = [...plan.lots.map((p) => at({ ...p, site: plan.site }, p.width, p.depth)), ...plan.improvements.map((a) => a.rect)];
  /** One of `kinds` grows here. */
  function tree(x: number, z: number, kinds: Species[], r = 2.2 + rng() * 2.6, planted = false) {
    // Clearing a plot does not reshuffle the houses or the other trees.
    if (!planted && occupied.some((a) => overlap(a, { x, z, width: 2 * r, depth: 2 * r }))) return;
    const luck = randomStream((plan.seed + Math.round(x * 7321 + z * 637)) >>> 0);
    luck(); // the first number of a stream follows its seed too closely
    trees.push({ x, z, r, kind: kinds[Math.floor(luck() * kinds.length)] });
  }
  for (const { item } of plan.improvements) {
    if (item.feature !== "trees") continue;
    const { x, z, turn } = item.pose;
    for (let d = 2.5 - item.length / 2; d < item.length / 2; d += 5) tree(x + (turn ? 0 : d), z + (turn ? d : 0), ["birch"], 2.23, true);
  }
  // A central boulevard, perimeter roads and streets with houses.
  const crossings = plan.site === "home" ? [-210, 0, 210] : [-210, 210];
  town.noShadow(() => streets(town, plan));
  /** A street lamp with its arm over the road. */
  function lamp(x: number, z: number, armX: number, armZ: number) {
    lampPost(town, x, forecourt, z, 7.7, armX, armZ);
    town.pool({ x: x + armX * 1.7, z: z + armZ * 1.7, height: 7.7, reach: 21, colour: warm, power: 0.85 });
  }
  for (const z of [-111, 115])
    for (let i = -9; i <= 9; i++) {
      const x = i * 32 + 16,
        edge = i % 2 ? 1 : -1;
      if (!crossings.some((c) => Math.abs(c - x) < 9)) lamp(x, z + edge * 5.4, 0, -edge);
    }
  for (const x of crossings)
    for (let i = -4; i < 4; i++) {
      // The lamp at 53 stands opposite the inner road, not in it.
      const z = i * 34 + 19,
        edge = z === 53 ? Math.sign(x) || -plan.side : i % 2 ? 1 : -1;
      if (Math.abs(z + 111) > 9 && Math.abs(z - 115) > 9) lamp(x + edge * 5.4, z, -edge, 0);
    }
  const cars: Car[] = [];
  if (plan.site === "home") {
    precinct(town, plan, (rect) => occupied.some((a) => overlap(a, rect)));
    for (let i = 0; i < 16; i++)
      for (const z of [67, 78, 88, 99]) {
        if (rng() < 0.46) continue;
        cars.push(carAt(plan, (16.5 + i * 3) * side, 0.045, z, Math.floor(rng() * 6)));
      }
    for (let x = 13; x < 196; x += 10) {
      tree(side * x, -100, ["lime", "birch"]);
      tree(-side * x, 104, ["lime"], 2.4);
      if (Math.abs(x - 103) > 23) tree(-side * x, 61, ["lime"], 2.6);
      if (Math.abs(x - 116) > 6) tree(side * x, 61, ["birch"]);
    }
    for (let z = -96; z <= 101; z += 11) {
      for (const e of [-1, 1]) {
        tree(e * 201, z, ["plane", "oak", "lime"]);
        if (Math.abs(z - 53) > 6) tree(e * 9, z, ["lime"], 2.5);
      }
    }
    // Paths and verge planting between the training lawns and pavilions.
    for (const z of [-6, 43]) {
      for (let i = 18; i < 189; i += 6) {
        if (
          occupied.some((a) => overlap(a, { x: side * i, z, width: 6, depth: 1.4 })) ||
          plan.lots.some((p) => Math.abs(p.x - side * i) < 4 && p.x * side > 0)
        )
          continue;
        town.hedge({ x: side * i, y: 0.49, z, width: 6, height: 1.04, depth: 1.35, colour: 0x3a5528 });
      }
    }
  } else {
    for (let i = -190; i <= 190; i += 10) {
      tree(i, 104, ["lime", "birch"]);
      tree(i, -104, ["poplar"]);
    }
  }
  for (const x of [-318, 318]) for (let i = -100; i <= 100; i += 14) tree(x - 12, i, ["poplar"]);
  for (const { x, z, paint } of kerbside(plan)) {
    const car = carAt(plan, x, 0.045, z, paint);
    cars.push({ ...car, z, yaw: car.yaw + Math.PI / 2 });
  }
  // Houses show the scale of the ground and break up the horizon.
  const homes: (Parameters<typeof house>[1] & { paint: number; row: number })[] = [];
  for (const end of [-1, 1]) {
    for (let row = 0; row < 3; row++) {
      for (let i = -13; i <= 13; i++) {
        if (Math.abs(i) < 1) continue;
        const x = i * 15,
          z = end * (146 + row * 35);
        if (rng() < 0.22) {
          tree(x, z, ["plane", "oak"], 6);
          continue;
        }
        const brick = rng() < 0.5,
          slate = rng() >= 0.5;
        homes.push({
          ...{ x, z, front: -end, brick, slate, row },
          ...{ near: !row, garden: row ? 5.15 : 7.15, seed: plan.seed + i * 389 + z * 71, paint: Math.abs(i * 7 + row) % 6 },
        });
        tree(x - 4, z - end * 11, ["birch", "lime", "lime"]);
      }
    }
    for (let i = 0; i < 80; i++)
      tree(
        end * ((plan.land.includes(end < 0 ? "west" : "east") ? 332 : 223) + rng() * 47),
        rng() * 264 - 132,
        ["oak", "oak", "plane", "pine", "birch"],
        3 + rng() * 5,
      );
  }
  // They look the same after most edits, and so do the cars.
  const terraces = group("houses", JSON.stringify(homes), (root) => {
    const rows = new Structure(palette, wear);
    root.userData.cars = homes
      .sort((a, b) => a.row - b.row)
      .flatMap((home) => {
        const { x, z, front, paint } = home;
        rows.hedge({ x, y: 0.4, z: z - front * 14.2, width: 14.9, height: 1.5, depth: 0.6, colour: 0x3a5528 });
        return house(rows, home).map((at) => carAt(plan, at.x, at.y, at.z, paint));
      });
    rows.finish(root);
    for (const mesh of rows.root.children) if (mesh instanceof T.InstancedMesh && mesh.castShadow) shadowsOf(mesh, mesh.count);
    hedges(root);
  });
  cars.push(...(terraces.userData.cars as Car[]));
  group("cars", JSON.stringify(cars), (root) => park(root, palette, cars));
  const ways = lanesOf(plan, trees);
  const over = (x: number, z: number) => {
    // The ground is a grid of triangles. A road has to lie on their very faces.
    const gx = T.MathUtils.clamp((x + 900) / 18, 0, 99.999),
      gz = T.MathUtils.clamp((z + 900) / 18, 0, 99.999);
    const [i, j] = [Math.floor(gx), Math.floor(gz)],
      [p, q] = [gx - i, gz - j],
      corner = (a: number, c: number) => new T.Vector3().fromBufferAttribute(v as T.BufferAttribute, (j + c) * 101 + i + a);
    const [near, east, south] = p + q <= 1 ? [corner(0, 0), corner(1, 0), corner(0, 1)] : [corner(1, 1), corner(0, 1), corner(1, 0)],
      [k, l] = p + q <= 1 ? [p, q] : [1 - p, 1 - q];
    return near.clone().addScaledVector(east.sub(near), k).addScaledVector(south.sub(near), l);
  };
  town.noShadow(() => lanes(town, ways, over));
  // Trees on paving stand in open soil with a stone edge.
  town.wear = 0;
  for (const { x, z } of trees) {
    const paved = [
      { x: -side * 103, z: 36, width: 188, depth: 130 },
      { x: side * 202, z: 53, width: 6, depth: 14 },
    ];
    if (plan.site !== "home" || !paved.some((a) => overlap(a, { x, z, width: 1, depth: 1 }))) continue;
    use("concrete");
    b(x, forecourt - 0.02, z, 2.1, 0.07, 2.1, trim);
    use("soil");
    b(x, forecourt - 0.01, z, 1.86, 0.07, 1.86, 0x54452f);
  }
  town.finish(scene);
  // Trees in the hedges and woods of the country around, on the grid of the ground.
  const luck = randomStream(plan.seed + 5),
    corner = [0, 1, 101, 102].map(() => new T.Vector3());
  for (let i = 0, room = 420; i < 20000 && room; i++) {
    const cell = Math.floor(luck() * 100) * 101 + Math.floor(luck() * 100),
      [a, c] = [luck(), luck()];
    corner.forEach((p, k) => p.fromBufferAttribute(v as T.BufferAttribute, cell + [0, 1, 101, 102][k]));
    const spot = corner[0].lerp(corner[1], a).lerp(corner[2].lerp(corner[3], a), c),
      { x, y, z } = spot;
    const away = Math.hypot(x, z);
    if (away < farm.start + 60 || away > 1000) continue;
    const { rim, wood } = fieldAt(x, z);
    if (!wood && rim > 3.5) continue;
    if (ways.some((way) => way.some((p) => Math.hypot(p.x - x, p.y - z) < 7))) continue;
    room--;
    trees.push({ x, y: y - 0.4, z, r: 3 + luck() * 3.5, kind: wood || luck() < 0.7 ? (luck() < 0.6 ? "oak" : "plane") : "poplar" });
  }
  return trees;
}
