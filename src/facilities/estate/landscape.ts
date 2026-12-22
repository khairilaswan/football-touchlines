import * as T from "three";
import { randomStream, texture } from "../../screens/career/live/three/surfaces";
import { Structure, asphalt, pale, trim, glass, steel } from "./architecture";
import { overlap, at } from "./layout";
import { coat, type Palette } from "./materials";
import type { Plan } from "./plan";

// Flat playable land surrounded by rolling fields. Variation comes only
// from club identity, independently of the current date and finances.
export function landscape(scene: T.Scene, plan: Plan, detail: number, palette: Palette) {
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
      r = Math.max(0, Math.hypot(x, z) - 340);
    land.attributes.uv.setXY(i, x, -z);
    v.setY(i, Math.min(1, r / 280) * (29 + 21 * Math.sin(x / 74 + side) * Math.cos(z / 55) + rng() * 3));
  }
  land.computeVertexNormals();
  const ground = new T.Mesh(coat(land, "lawn", 0x66824f), palette.solid);
  ground.receiveShadow = true;
  scene.add(ground);

  const wear = 0.2;
  const town = new Structure(palette, wear),
    { box: b, use } = town;
  const trunks = new Structure(palette);
  trunks.use("bark");
  const leaves: { x: number; y: number; z: number; r: number; c: T.Color }[] = [];
  const occupied = [...plan.lots.map((p) => at({ ...p, site: plan.site }, p.width, p.depth)), ...plan.improvements.map((a) => a.rect)];
  function tree(x: number, z: number, r = 2.2 + rng() * 2.6, planted = false) {
    // Clearing a plot does not reshuffle the houses or the other trees.
    const leafRng = randomStream(plan.seed + Math.round(x * 7321 + z * 637));

    if (!planted && occupied.some((a) => overlap(a, { x, z, width: 2 * r, depth: 2 * r }))) return;
    const t = 2.3 + r * 0.98;
    trunks.box(x, t * 0.44, z, 0.42, t * 0.88, 0.42, 0x584736);
    const c = new T.Color().setHSL(0.2 + leafRng() * 0.08, 0.36 + leafRng() * 0.2, 0.12 + leafRng() * 0.11);
    leaves.push({ x, y: t, z, r, c });
    for (let i = 0; i < 4; i++) {
      const a = leafRng() * Math.PI * 2;
      const y = t + (leafRng() - 0.42) * r,
        light = 0.85 + leafRng() * 0.45;
      if (detail)
        leaves.push({
          x: x + Math.cos(a) * r * 0.61,
          z: z + Math.sin(a) * r * 0.61,
          y,
          r: r * 0.62,
          c: c.clone().multiplyScalar(light),
        });
    }
  }
  for (const { item } of plan.improvements) {
    if (item.feature !== "trees") continue;
    const { x, z, turn } = item.pose;
    for (let d = 2.5 - item.length / 2; d < item.length / 2; d += 5) tree(x + (turn ? 0 : d), z + (turn ? d : 0), 2.23, true);
  }
  // Kerbs, a central boulevard and a perimeter road with lane markings.
  for (const x of plan.site === "home" ? [-210, 0, 210] : [-210, 210]) {
    use("paving");
    b(x, -0.06, 0, 13, 0.17, 560, trim);
    use("asphalt");
    b(x, 0.01, 0, 9, 0.08, 560, asphalt);
    use("paint");
    for (let z = -276; z < 276; z += 8) b(x, 0.057, z, 0.16, 0.02, 3, pale);
  }
  use("asphalt");
  for (const z of [-280, 280]) b(0, 0.016, z, 429, 0.08, 9, asphalt);
  for (const z of [-111, 115]) {
    use("paving");
    b(0, 0.03, z, 642, 0.09, 13, trim);
    use("asphalt");
    b(0, 0.068, z, 642, 0.076, 9, asphalt);
    use("paint");
    for (let x = -279; x < 279; x += 8) b(x, 0.112, z, 3, 0.02, 0.14, pale);
    for (let i = -4; i <= 4; i++) b(i, 0.113, z + 3, 0.47, 0.025, 2.4, pale);
  }
  if (plan.site === "home") {
    use("paving");
    b(-side * 103, 0.013, 36, 190, 0.072, 132, 0xbab8ad);
    b(side * 103, 0.017, 53, 195, 0.083, 11, trim);
    use("asphalt");
    b(side * 103, 0.046, 53, 195, 0.065, 7, asphalt);
    if (plan.lots.some((p) => p.row.kind === "team_bus" && p.x === 91 * side && p.z === 83))
      b(side * 91, 0.017, 83, 52, 0.078, 12, asphalt);
    b(side * 116, 0.023, 82, 9, 0.09, 55, asphalt);
    use("paving");
    if (!occupied.some((a) => overlap(a, { x: 104 * side, z: -2, width: 192, depth: 5 }))) b(side * 104, 0.014, -2, 192, 0.063, 5, trim);
    for (const p of plan.lots) {
      if (p.turn || p.x * side < 0 || (p.z !== 23 && p.z !== 83) || p.row.kind === "team_bus") continue;
      const end = p.z === 23 ? 49 : 108,
        start = p.z + p.depth / 2;
      const path = { x: p.x, z: (start + end) / 2, width: 4, depth: end - start };
      if (!occupied.some((a) => overlap(a, path))) b(path.x, 0.028, path.z, path.width, 0.067, path.depth, 0xc4c0b5);
    }
    for (let i = 0; i < 19; i++) {
      const x = (11 + i * 10) * side;
      use("paint");
      b(x, 0.084, 53, 3, 0.015, 0.14, pale);
      if (i % 2 === 0) {
        town.wear = 0;
        use("steel");
        b(x, 3.64, 47, 0.15, 7.2, 0.15, steel);
        b(x, 7.2, 47, 0.47, 0.24, 1.35, pale);
        use("fabric");
        b(x + 0.87, 5.37, 47, 1.7, 2.4, 0.08, plan.primary);
        b(x + 0.87, 4.47, 47, 1.7, 0.25, 0.1, plan.secondary);
        town.wear = wear;
      }
    }
    // Parking bays and access aisle.
    use("asphalt");
    b(side * 39, 0.006, 83, 52, 0.11, 40, asphalt);
    town.wear = 0;
    for (let i = 0; i <= 16; i++) {
      const x = (15 + i * 3) * side;
      for (const z of [67, 78, 88, 99]) {
        use("paint");
        b(x, 0.07, z, 0.11, 0.035, 5, pale);
        if (i === 16 || rng() < 0.46) continue;
        const car = [pale, 0x404655, 0x883f33, 0x22283b, 0xa5a9af, 0x315777][Math.floor(rng() * 6)];
        b(x + 1.5 * side, 0.59, z, 1.93, 0.79, 4.25, car);
        use("glass");
        b(x + 1.5 * side, 1.14, z, 1.78, 0.52, 2.74, glass);
        use("paint");
        b(x + 1.5 * side, 1.44, z, 1.65, 0.14, 2.06, car);
      }
    }
    town.wear = wear;
    for (let x = 13; x < 196; x += 10) {
      tree(side * x, -100);
      tree(-side * x, 104, 2.4);
      if (Math.abs(x - 103) > 23) tree(-side * x, 61, 2.6);
      if (Math.abs(x - 116) > 6) tree(side * x, 61);
    }
    for (let z = -96; z <= 101; z += 11) {
      for (const e of [-1, 1]) {
        tree(e * 201, z);
        if (Math.abs(z - 53) > 6) tree(e * 9, z, 2.5);
      }
    }
    // Paths and verge planting between the training lawns and pavilions.
    use("lawn");
    for (const z of [-6, 43]) {
      for (let i = 18; i < 189; i += 6) {
        if (
          occupied.some((a) => overlap(a, { x: side * i, z, width: 6, depth: 1.4 })) ||
          plan.lots.some((p) => Math.abs(p.x - side * i) < 4 && p.x * side > 0)
        )
          continue;
        b(side * i, 0.49, z, 5.85, 1.04, 1.35, 0x465f37);
      }
    }
  } else {
    for (let i = -190; i <= 190; i += 10) {
      tree(i, 104);
      tree(i, -104);
    }
  }
  use("asphalt");
  for (const z of [-200, -167, -129, 129, 166, 201]) {
    b(0, 0.01, z, 415, 0.07, 6.5, asphalt);
  }
  for (const x of [-318, 318]) {
    b(x, 0.015, 0, 7, 0.08, 225, asphalt);
    for (let i = -100; i <= 100; i += 14) tree(x - 12, i);
  }
  // Houses show the scale of the ground and break up the horizon.
  for (const end of [-1, 1]) {
    for (let row = 0; row < 3; row++) {
      for (let i = -13; i <= 13; i++) {
        if (Math.abs(i) < 1) continue;
        const x = i * 15,
          z = end * (146 + row * 35);
        if (rng() < 0.22) {
          tree(x, z, 6);
          continue;
        }
        const wall = rng() < 0.5 ? 0xbc9179 : 0xcfbca0,
          masonry = wall === 0xbc9179 ? "brick" : "render";
        const roof = rng() < 0.5 ? 0x665953 : 0x58606a;
        use(masonry);
        b(x, 3.5, z, 13, 7, 10, wall);
        b(x + 4, 8.55, z, 1.15, 4, 1, wall);
        use("lawn");
        b(x, 0.4, z + end * 7, 14.9, 0.8, 0.55, 0x476040);
        use("paint");
        b(x, 1.26, z - end * 5, 1.35, 2.52, 0.25, steel);
        use("glass");
        for (const j of [-1, 1]) b(x + j * 3.7, 1.6, z - end * 5, 2.66, 1.71, 0.28, glass);
        for (const k of [-1, 1]) {
          use("rooftile");
          b(x, 8.19, z + 2.65 * k, 13.65, 0.32, 6.02, roof, 0, 0, 0.46 * k);
          use("glass");
          for (let n = -2; n <= 2; n++) b(x + n * 2.5, 4.92, z + 5 * k, 1.25, 1.67, 0.12, glass);
        }
        tree(x - 4, z - end * 11);
      }
    }
    for (let i = 0; i < 80; i++)
      tree(end * ((plan.land.includes(end < 0 ? "west" : "east") ? 332 : 223) + rng() * 47), rng() * 264 - 132, 3 + rng() * 5);
  }
  town.finish(scene);
  trunks.finish(scene);
  // A shared irregular crown with a broken silhouette and dappled leaf clusters.
  const crown = new T.IcosahedronGeometry(1, detail > 0 ? 1 : 0);
  const vertices = crown.attributes.position;
  for (let i = 0; i < vertices.count; i++) {
    const x = vertices.getX(i),
      y = vertices.getY(i),
      z = vertices.getZ(i);
    const r = 1 + 0.13 * Math.sin(x * 7 + z * 17 + y * 33);
    vertices.setXYZ(i, x * r, y * r, z * r);
  }
  const foliage = texture(256, 256, (g) => {
    g.fillStyle = "#a6a6a6";
    g.fillRect(0, 0, 256, 256);
    for (let n = 0; n < 2500; n++) {
      g.fillStyle = rng() > 0.48 ? "#ffffff88" : "#41414188";
      g.beginPath();
      g.arc(rng() * 256, rng() * 256, 1 + rng() * 5, 0, Math.PI * 2);
      g.fill();
    }
  });
  foliage.wrapS = foliage.wrapT = T.RepeatWrapping;
  foliage.repeat.set(2, 1);
  const canopy = new T.InstancedMesh(crown, new T.MeshStandardMaterial({ map: foliage, roughness: 0.95 }), leaves.length);
  leaves.forEach(({ x, y, z, r, c }, i) => {
    canopy.setMatrixAt(i, new T.Matrix4().makeScale(r, r * 1.15, r * 0.95).setPosition(x, y, z));
    canopy.setColorAt(i, c.clone().multiplyScalar(2.35));
  });
  canopy.castShadow = canopy.receiveShadow = true;
  scene.add(canopy);
}
