import * as T from "three";
import { randomStream, texture } from "../../screens/career/live/three/surfaces";
import { Structure, asphalt, pale, trim, glass, steel } from "./architecture";
import type { Plan } from "./plan";

// Flat playable land surrounded by rolling fields. Variation comes only
// from club identity, independently of the current date and finances.
export function landscape(scene: T.Scene, plan: Plan, detail: number) {
  const rng = randomStream(plan.seed),
    side = plan.side;
  const map = texture(512, 512, (g) => {
    g.fillStyle = "#74894f";
    g.fillRect(0, 0, 512, 512);
    for (let i = 0; i < 45000; i++) {
      const size = i < 500 ? 28 : 2;
      g.fillStyle = rng() < 0.5 ? "#3745211d" : "#d1bd6b20";
      g.fillRect(rng() * 512, rng() * 512, size, size);
    }
  });
  map.wrapS = map.wrapT = T.RepeatWrapping;
  map.repeat.set(18, 18);
  const land = new T.PlaneGeometry(1800, 1800, 100, 100);
  land.rotateX(-Math.PI / 2);
  const v = land.attributes.position;
  for (let i = 0; i < v.count; i++) {
    const x = v.getX(i),
      z = v.getZ(i),
      r = Math.max(0, Math.hypot(x, z) - 340);
    v.setY(i, Math.min(1, r / 280) * (29 + 21 * Math.sin(x / 74 + side) * Math.cos(z / 55) + rng() * 3));
  }
  land.computeVertexNormals();
  const ground = new T.Mesh(land, new T.MeshLambertMaterial({ map }));
  ground.receiveShadow = true;
  scene.add(ground);

  const town = new Structure(),
    b = town.box;
  const trunks = new Structure();
  const leaves: { x: number; y: number; z: number; r: number; c: T.Color }[] = [];
  function tree(x: number, z: number, r = 2.2 + rng() * 2.6) {
    const t = 2.3 + r * 0.98;
    trunks.box(x, t * 0.44, z, 0.42, t * 0.88, 0.42, 0x584736);
    const c = new T.Color().setHSL(0.192 + rng() * 0.085, 0.29 + rng() * 0.19, 0.19 + rng() * 0.14);
    leaves.push({ x, y: t, z, r, c });
    for (let i = 0; i < (detail ? 4 : 0); i++) {
      const a = rng() * Math.PI * 2;
      leaves.push({
        x: x + Math.cos(a) * r * 0.61,
        z: z + Math.sin(a) * r * 0.61,
        y: t + (rng() - 0.42) * r,
        r: r * 0.62,
        c: c.clone().multiplyScalar(0.85 + rng() * 0.45),
      });
    }
  }
  // Kerbs, a central boulevard and a perimeter road with lane markings.
  for (const x of [-210, 0, 210]) {
    b(x, -0.06, 0, 13, 0.17, 630, trim);
    b(x, 0.01, 0, 9, 0.08, 630, asphalt);
    for (let z = -310; z < 312; z += 8) b(x, 0.057, z, 0.16, 0.02, 3, pale);
  }
  for (const z of [-111, 115]) {
    b(0, 0.03, z, 700, 0.09, 13, trim);
    b(0, 0.068, z, 700, 0.076, 9, asphalt);
    for (let x = -345; x < 345; x += 8) b(x, 0.112, z, 3, 0.02, 0.14, pale);
    for (let i = -4; i <= 4; i++) b(i, 0.113, z + 3, 0.47, 0.025, 2.4, pale);
  }
  b(-side * 103, 0.013, 36, 190, 0.072, 132, 0xbab8ad);
  b(side * 103, 0.017, 53, 195, 0.083, 11, trim);
  b(side * 103, 0.046, 53, 195, 0.065, 7, asphalt);
  b(side * 90, 0.017, 83, 62, 0.078, 12, asphalt);
  b(side * 116, 0.023, 82, 9, 0.09, 55, asphalt);
  b(side * 104, 0.014, -2, 192, 0.063, 5, trim);
  for (const p of plan.lots) {
    if (p.row.kind === "pitch" || p.row.kind === "stadium" || p.row.kind === "team_bus") continue;
    const z = p.z < 0 ? -2 : p.z < 50 ? 49 : 109;
    b(p.x, 0.028, (p.z + z) / 2, 4, 0.067, z - p.z, 0xc4c0b5);
  }
  for (let i = 0; i < 19; i++) {
    const x = (11 + i * 10) * side;
    b(x, 0.084, 53, 3, 0.015, 0.14, pale);
    if (i % 2 === 0) {
      b(x, 3.64, 47, 0.15, 7.2, 0.15, steel);
      b(x, 7.2, 47, 0.47, 0.24, 1.35, pale);
      b(x + 0.87, 5.37, 47, 1.7, 2.4, 0.08, plan.primary);
      b(x + 0.87, 4.47, 47, 1.7, 0.25, 0.1, plan.secondary);
    }
  }
  // Parking bays and access aisle.
  b(side * 39, 0.006, 83, 52, 0.11, 40, asphalt);
  for (let i = 0; i <= 16; i++) {
    const x = (15 + i * 3) * side;
    for (const z of [67, 78, 88, 99]) {
      b(x, 0.07, z, 0.11, 0.035, 5, pale);
      if (i === 16 || rng() < 0.46) continue;
      const car = [pale, 0x404655, 0x883f33, 0x22283b, 0xa5a9af, 0x315777][Math.floor(rng() * 6)];
      b(x + 1.5 * side, 0.59, z, 1.93, 0.79, 4.25, car);
      b(x + 1.5 * side, 1.14, z, 1.78, 0.52, 2.74, glass);
      b(x + 1.5 * side, 1.44, z, 1.65, 0.14, 2.06, car);
    }
  }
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
  // Houses show the scale of the ground and break up the horizon.
  for (const end of [-1, 1]) {
    for (let row = 0; row < 3; row++) {
      for (let i = -16; i <= 16; i++) {
        if (Math.abs(i) < 1) continue;
        const x = i * 15,
          z = end * (146 + row * 35);
        if (rng() < 0.22) {
          tree(x, z, 6);
          continue;
        }
        const wall = rng() < 0.5 ? 0xbc9179 : 0xcfbca0;
        const roof = rng() < 0.5 ? 0x665953 : 0x58606a;
        b(x, 3.5, z, 13, 7, 10, wall);
        for (const k of [-1, 1]) {
          b(x, 8.19, z + 2.65 * k, 13.65, 0.32, 6.02, roof, 0, 0, 0.46 * k);
          for (let n = -2; n <= 2; n++) b(x + n * 2.5, 4.92, z + 5 * k, 1.25, 1.67, 0.12, glass);
        }
        b(x + 4, 8.55, z, 1.15, 4, 1, wall);
        tree(x - 4, z - end * 11);
      }
    }
    for (let i = 0; i < 80; i++) tree(end * (223 + rng() * 47), rng() * 264 - 132, 3 + rng() * 5);
  }
  town.finish(scene);
  trunks.finish(scene);
  const canopy = new T.InstancedMesh(new T.DodecahedronGeometry(1, detail > 1 ? 1 : 0), new T.MeshLambertMaterial(), leaves.length);
  leaves.forEach(({ x, y, z, r, c }, i) => {
    canopy.setMatrixAt(i, new T.Matrix4().makeScale(r, r * 1.15, r * 0.95).setPosition(x, y, z));
    canopy.setColorAt(i, c);
  });
  canopy.castShadow = canopy.receiveShadow = true;
  scene.add(canopy);
}
