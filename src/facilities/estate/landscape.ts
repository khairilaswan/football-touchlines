import * as T from "three";
import { randomStream } from "../../screens/career/live/three/surfaces";
import { Structure, shadowsOf, trim, warm } from "./architecture";
import { hills } from "./country";
import { farm } from "./field";
import { house } from "./houses";
import { overlap, at } from "./layout";
import type { Palette } from "./materials";
import type { Parts } from "./parts";
import type { Plan } from "./plan";
import { lampPost } from "./props";
import { ways } from "./spread";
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
  const { spread, pitch } = plan,
    { X, Z, middle, more } = ways(spread),
    { out } = spread;
  // Flat as far as the roads of the estate reach.
  const [l, w] = plan.model?.well ?? [0, 0],
    hole = pitch.y ? { x: pitch.x, z: pitch.z, width: 2 * l, depth: 2 * w } : undefined;
  const ground = hills(palette, 372 + more, side, rng, undefined, undefined, { middle, hole });
  scene.add(ground.mesh);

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
  const crossings = (plan.site === "home" ? [-210, 0, 210] : [-210, 210]).map(X);
  town.noShadow(() => streets(town, plan));
  /** A street lamp with its arm over the road. */
  function lamp(x: number, z: number, armX: number, armZ: number) {
    lampPost(town, x, forecourt, z, 7.7, armX, armZ);
    town.pool({ x: x + armX * 1.7, z: z + armZ * 1.7, height: 7.7, reach: 21, colour: warm, power: 0.85 });
  }
  const back = Z(-111);
  for (const z of [back, 115]) {
    for (let i = -9; i <= 9; i++) {
      const x = i * 32 + 16,
        edge = i % 2 ? 1 : -1;
      if (![-210, 0, 210].some((c) => crossings.includes(X(c)) && Math.abs(c - x) < 9)) lamp(X(x), z + edge * 5.4, 0, -edge);
    }
    for (let i = 0; i * 32 < spread.x - 7; i++) lamp(out * (208 + i * 32), z + (i % 2 ? 5.4 : -5.4), 0, i % 2 ? -1 : 1);
  }
  for (const x of crossings) {
    for (let i = -4; i < 4; i++) {
      // The lamp at 53 stands opposite the inner road, not in it.
      const z = i * 34 + 19,
        edge = z === 53 ? Math.sign(x) || -plan.side : i % 2 ? 1 : -1;
      if (Math.abs(z + 111) > 9 && Math.abs(z - 115) > 9) lamp(x + edge * 5.4, z, -edge, 0);
    }
    for (let i = 0; i * 34 < spread.z - 15; i++) lamp(x + (i % 2 ? -5.4 : 5.4), -117 - i * 34, i % 2 ? 1 : -1, 0);
  }
  const cars: Car[] = [];
  if (plan.site === "home") {
    precinct(town, plan, (rect) => occupied.some((a) => overlap(a, rect)));
    for (let i = 0; i < 16; i++)
      for (const z of [67, 78, 88, 99]) {
        if (rng() < 0.46) continue;
        cars.push(carAt(plan, (16.5 + i * 3) * side, 0.045, z, Math.floor(rng() * 6)));
      }
    // The trees leave the way to the gates open.
    const gate = -side * (plan.lots.find((p) => p.row.kind === "stadium")?.x ?? -103 * side);
    for (let x = 13; x < 196; x += 10) {
      tree(side * x, -100, ["lime", "birch"]);
      tree(-side * x, 104, ["lime"], 2.4);
      if (Math.abs(x - gate) > 23) tree(-side * x, 61, ["lime"], 2.6);
      if (Math.abs(x - 116) > 6) tree(side * x, 61, ["birch"]);
    }
    for (let z = -96; z <= 101; z += 11) {
      for (const e of [-1, 1]) {
        tree(X(e * 201), z, ["plane", "oak", "lime"]);
        if (Math.abs(z - 53) > 6) tree(e * 9, z, ["lime"], 2.5);
      }
    }
    // Rows go on along the longer roads, and a small park grows behind the training side.
    for (let x = 203; x < 196 + spread.x; x += 10) {
      tree(out * x, 104, ["lime"], 2.4);
      if (Math.abs(x - gate) > 23) tree(out * x, 61, ["lime"], 2.6);
    }
    const luck = randomStream(plan.seed + 83);
    luck();
    for (let z = -107; z > -96 - spread.z; z -= 11) {
      for (const e of [-1, 1]) {
        tree(X(e * 201), z, ["plane", "oak", "lime"], 2.2 + luck() * 2.6);
        tree(e * 9, z, ["lime"], 2.5);
      }
      for (let x = 24; x < 190; x += 14)
        if (luck() < 0.42) tree(side * (x + luck() * 8), z - luck() * 5, ["oak", "birch", "plane", "lime"], 2.8 + luck() * 3);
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
  for (const x of [-318, 318]) for (let i = -100; i <= 100; i += 14) tree(X(x) - 12, i, ["poplar"]);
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
          z = Z(end * (146 + row * 35));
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
      // The streets are longer beside a bigger ground.
      const luck = randomStream(plan.seed + 89 + end * (row + 1));
      luck();
      for (let i = 14; i * 15 < 196 + spread.x; i++) {
        const x = out * i * 15,
          z = Z(end * (146 + row * 35));
        homes.push({
          ...{ x, z, front: -end, brick: luck() < 0.5, slate: luck() < 0.5, row },
          ...{ near: !row, garden: row ? 5.15 : 7.15, seed: plan.seed + i * 389 + z * 71, paint: (i * 7 + row) % 6 },
        });
        tree(x - 4, z - end * 11, ["birch", "lime"], 2.2 + luck() * 2.6);
      }
    }
    for (let i = 0; i < 80; i++)
      tree(
        X(end * ((plan.land.includes(end < 0 ? "west" : "east") ? 332 : 223) + rng() * 47)),
        Z(rng() * 264 - 132),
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
  const country = lanesOf(plan, trees);
  town.noShadow(() => lanes(town, country, ground.over));
  // Trees on paving stand in open soil with a stone edge.
  town.wear = 0;
  for (const { x, z } of trees) {
    const paved = [
      { x: out * (103 + spread.x / 2), z: 36, width: 188 + spread.x, depth: 130 },
      { x: side * 202, z: 53, width: 6, depth: 14 },
    ];
    if (plan.site !== "home" || !paved.some((a) => overlap(a, { x, z, width: 1, depth: 1 }))) continue;
    use("concrete");
    b(x, forecourt - 0.02, z, 2.1, 0.07, 2.1, trim);
    use("soil");
    b(x, forecourt - 0.01, z, 1.86, 0.07, 1.86, 0x54452f);
  }
  town.finish(scene);
  trees.push(...ground.trees(plan.seed + 5, farm.start + more + 60, 420, country));
  return trees;
}
