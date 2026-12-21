import * as T from "three";
import { Blocks, texture } from "../../screens/career/live/three/surfaces";
import type { Plan, Plot } from "./plan";

export const steel = 0x435461,
  glass = 0x274659,
  pale = 0xe3e3db,
  trim = 0xb3b9b9,
  asphalt = 0x545d64;

// Local coordinates in metres, with the entrance facing positive Z.
// Every structural part of a building shares one instanced draw.
export class Structure {
  readonly root = new T.Group();
  readonly parts = new Blocks();
  readonly box = this.parts.add.bind(this.parts);
  finish(parent: T.Object3D) {
    const mesh = this.parts.build(this.root, true);
    if (mesh) mesh.castShadow = mesh.receiveShadow = true;
    parent.add(this.root);
  }
  sign(label: string, x: number, y: number, z: number, width: number, height: number, colour: string, yaw = 0) {
    const ink = new T.Color(colour);
    const map = texture(512, 64, (g) => {
      g.fillStyle = colour;
      g.fillRect(0, 0, 512, 64);
      g.fillStyle = ink.r * 0.21 + ink.g * 0.72 + ink.b * 0.07 > 0.45 ? "#092030" : "#fff";
      g.textAlign = "center";
      g.textBaseline = "middle";
      g.font = "bold 43px sans-serif";
      g.fillText(label.toUpperCase(), 256, 34, 472);
    });
    const panel = new T.Mesh(new T.PlaneGeometry(width, height), new T.MeshLambertMaterial({ map }));
    panel.position.set(x, y, z);
    panel.rotation.y = yaw;
    this.root.add(panel);
  }
}

export function weathered(c: T.ColorRepresentation, plot: Plot) {
  return new T.Color(c).lerp(new T.Color(0x86765c), Math.max(0, 85 - plot.row.condition) * 0.008);
}

export function building(s: Structure, p: Plot, plan: Plan) {
  const { kind, level, name } = p.row,
    b = s.box;
  const colour = weathered(plan.primary, p);
  const guest = kind === "guest_house",
    office = kind === "office",
    medical = kind === "medical_centre",
    gym = kind === "gym";
  const cafe = kind === "canteen",
    shop = kind === "club_shop";
  const floors = 1 + (guest || office ? Math.floor(level / 2) : medical && level >= 4 ? 1 : 0);
  const h = gym ? 6 + level * 0.65 : shop ? 5.6 : 4.5,
    height = h * floors;
  const w = p.width * (0.45 + 0.076 * level),
    d = p.depth * (0.46 + 0.057 * level);
  const wall = weathered(level < 3 ? 0x9c6451 : medical ? 0xf2f5ef : 0xcac9c0, p);
  const roof = weathered(level > 3 ? 0xd5d6d2 : 0x7a838c, p);
  b(0, 0.07, 0, w + 3, 0.18, d + 3, 0xb8b7ae);
  b(0, 0.06, (p.depth + d) / 4, 5, 0.14, (p.depth - d) / 2, trim);
  b(0, height / 2, 0, w, height, d, wall);
  b(0, 0.45, 0, w + 0.18, 0.65, d + 0.18, steel);
  // Ribbon glazing, mullions and recessed balcony railings.
  const bays = Math.max(3, Math.floor(w / 3));
  for (let f = 0; f < floors; f++) {
    const y = f * h;
    for (const end of [-1, 1]) {
      const z = end * d * 0.5;
      for (let k = 0; k < bays; k++) {
        const x = w * ((k + 0.5) / bays - 0.5);
        b(x, y + h * 0.5, z, w / bays - (level < 3 ? 0.8 : 0.18), h * 0.55, 0.16, k % 3 ? glass : 0x39596a);
        b(x, y + h * 0.5, z, 0.08, h * 0.55, 0.22, trim);
        if (guest && f > 0) {
          b(x, y + 0.13, z + 0.7 * end, w / bays - 0.12, 0.22, 1.6, pale);
          b(x, y + 0.65, z + end * 1.46, w / bays - 0.12, 0.8, 0.1, 0x627583);
        }
      }
      b(end * w * 0.5, y + h * 0.5, 0, 0.14, h * 0.47, d * 0.76, glass);
      for (let z = -d * 0.38; z <= d * 0.38; z += 2) b(end * w * 0.5, y + h * 0.5, z, 0.34, h * 0.63, 0.18, wall);
    }
    b(0, y + h - 0.33, 0, w + 0.4, 0.48, d + 0.4, f === floors - 1 ? colour : trim);
  }
  b(0, height, 0, w + 0.9, 0.32, d + 0.9, roof);
  for (let x = -w * 0.48; x < w * 0.49; x += 1.55) b(x, height + 0.19, 0, 0.052, 0.07, d + 0.9, trim);
  if (gym || level >= 4) {
    for (let i = 0; i < 4; i++)
      b((i - 1.5) * w * 0.215, height + 0.32, -d * 0.17, w * 0.205, 0.16, d * 0.43, gym ? 0x77969f : 0x334e63, 0, 0, -0.05);
  }
  for (let n = 0; n < level; n++) {
    b(-w * 0.37 + n * 1.6, height + 0.5, d * 0.28, 1.35, 0.7, 1.35, trim);
    b(-w * 0.37 + n * 1.6, height + 0.861, d * 0.28, 1, 0.04, 1, steel);
  }
  // Offset entrance, timber fins and cantilevered canopy.
  const entry = shop ? 0 : -w * 0.17;
  b(entry, 1.88, d / 2, 5, 3.7, 1.5, steel);
  b(entry, 1.55, d / 2 + 0.8, 3.3, 2.95, 0.2, glass);
  b(entry, 1.55, d / 2 + 0.93, 0.08, 2.95, 0.07, trim);
  b(entry, 3.45, d / 2 + 1.65, 6, 0.23, 3.5, pale);
  for (let i = 0; i < 6; i++)
    b(w * 0.37 + i * 0.37, height * 0.49, d / 2 + 0.18, 0.17, height * 0.92, 0.51, level >= 3 ? 0xac805a : colour);
  s.sign(shop ? plan.club : name, entry, 3.97, d / 2 + 0.82, Math.min(w * 0.7, 9), 1.06, plan.primary);
  if (medical) {
    b(w * 0.22, height * 0.55, d / 2 + 0.15, 3, 3, 0.3, pale);
    for (const k of [0, 1]) b(w * 0.22, height * 0.55, d / 2 + 0.33, k ? 0.7 : 2.2, k ? 2.2 : 0.7, 0.14, 0x158564);
  }
  if (cafe) {
    b(0, 0.13, d / 2 + 3, w, 0.16, 5.5, 0xb18d67);
    for (let x = 2; x < w * 0.47; x += 4) {
      b(x, 0.68, d / 2 + 3.5, 2.1, 0.17, 1.25, steel);
      b(x, 1.41, d / 2 + 3.5, 0.13, 2.55, 0.13, steel);
      b(x, 2.7, d / 2 + 3.5, 2.8, 0.18, 2.8, pale);
    }
  }
  if (office && level > 2) {
    b(w * 0.38, height * 0.56, 0, w * 0.25, height * 1.1, d + 0.92, glass);
    for (let i = 0; i < 6; i++) b(w * (0.26 + 0.048 * i), height * 0.56, d / 2 + 0.5, 0.13, height * 1.12, 0.28, pale);
  }
}

function coach(s: Structure, p: Plot, plan: Plan) {
  const b = s.box,
    l = 6 + p.row.level * 1.55,
    h = 2.1 + p.row.level * 0.31;
  b(0, 0.05, 0, p.width, 0.12, p.depth, asphalt);
  for (const z of [-2, 2]) b(0, 0.13, z, 18, 0.035, 0.12, pale);
  b(0, h * 0.5 + 0.4, 0, l, h, 2.65, weathered(plan.primary, p));
  b(0, h + 0.46, 0, l - 0.4, 0.19, 2.5, pale);
  b(0, h + 0.66, 0, l * 0.45, 0.26, 1.7, trim);
  b(0, h * 0.75 + 0.34, 0, l + 0.1, h * 0.45, 2.75, 0x192b38);
  b(0, h * 0.48 + 0.36, 0, l + 0.04, 0.16, 2.73, plan.secondary);
  for (let x = 1 - l / 2; x < l * 0.5; x += 1.45) b(x, h * 0.75 + 0.34, 0, 0.09, h * 0.46, 2.78, steel);
  for (const e of [-1, 1]) {
    b(l * 0.5, 0.94, e * 0.92, 0.1, 0.25, 0.5, 0xfff6d5);
    s.sign(plan.club, 0, h * 0.26 + 0.38, e * 1.34, l * 0.46, 0.74, plan.primary, e === 1 ? 0 : Math.PI);
    for (const x of [l * 0.34, -l * 0.31]) {
      for (const hub of [false, true]) {
        const r = hub ? 0.28 : 0.53;
        const tire = new T.Mesh(
          new T.CylinderGeometry(r, r, hub ? 0.44 : 0.4, 16),
          new T.MeshLambertMaterial({ color: hub ? trim : 0x242834 }),
        );
        tire.rotation.x = Math.PI / 2;
        tire.position.set(x, 0.66, e * 1.2);
        s.root.add(tire);
      }
    }
  }
}

function drills(s: Structure, p: Plot) {
  const b = s.box;
  b(0, 0.06, 0, 41, 0.15, 49, weathered(0x488459, p));
  for (let i = 0; i < p.row.level + 2; i++) {
    const x = i * 4 - 12;
    b(x, 1, -7, 0.61, 1.7, 0.23, 0xf0c134);
    b(x, 1.99, -7, 0.4, 0.38, 0.25, 0xf0c134);
    for (const z of [5, 10, 15]) {
      b(x, 0.28, z, 0.55, 0.18, 0.55, 0xff7f23);
      b(x, 0.49, z, 0.24, 0.39, 0.24, 0xff7f23);
    }
  }
  for (const e of [-1, 1]) {
    b(e * 3.66, 1.34, -19, 0.15, 2.44, 0.15, pale);
    b(0, 2.56, e === 1 ? -19 : -21, 7.47, 0.15, 0.15, pale);
    b(e * 3.66, 2.56, -20, 0.15, 0.15, 2, pale);
    b(e * 18, 1.67, 2, 0.2, 3, 0.2, 0xe7b232);
  }
  for (let x = -3.66; x <= 3.66; x += 0.32) b(x, 1.34, -21, 0.032, 2.44, 0.032, pale);
  for (let y = 0.2; y < 2.55; y += 0.32) b(0, y, -21, 7.32, 0.032, 0.032, pale);
}

export function asset(s: Structure, p: Plot, plan: Plan) {
  if (!p.row.level) {
    // Empty, selectable land. No speculative building or equipment.
    s.box(0, 0.04, 0, p.width * 0.91, 0.1, p.depth * 0.91, 0x959762);
    for (const x of [-1, 1]) for (const z of [-1, 1]) s.box(x * p.width * 0.45, 0.57, z * p.depth * 0.45, 0.22, 1.1, 0.22, trim);
  } else if (p.row.kind === "team_bus") coach(s, p, plan);
  else if (p.row.kind === "training_equipment") drills(s, p);
  else building(s, p, plan);
}

export function siteWorks(s: Structure, p: Plot) {
  if (!p.row.work) return;
  const z = p.depth / 2 - 0.35;
  for (let i = -4; i <= 4; i++) s.box(i * 2, 1.06, z, 1.96, 2, 0.16, i % 2 ? 0xf2b640 : steel);
  s.sign(p.row.work.action, 0, 1.4, z + 0.12, 6, 0.92, "#293643");
  for (const x of [-10, 10]) {
    s.box(x, 1.85, z, 0.14, 3.7, 0.14, steel);
    s.box(x, 3.75, z, 0.38, 0.45, 0.38, 0xff8c0e);
  }
}
