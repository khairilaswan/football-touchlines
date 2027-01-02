import * as T from "three";
import { Structure, wearOf, type Point } from "./architecture";
import type { EstateBudget } from "./budget";
import { belongings, carcass, places, shapes, shirts, strip, type Style } from "./locker";
import type { Palette } from "./materials";
import type { Plan } from "./plan";
import { casts, roomLight, type Glow } from "./roomLight";
import { texture } from "../../screens/career/live/three/surfaces";

// Loaded for the indoor stop only. The room is one closed box with 18 places
// along three walls. The fourth has the tactics board, a door and a wash place.
// Its light is worked out once, see roomLight.ts.

/** From the middle to the walls, and height of the ceiling. */
const [W, D, H] = [5.93, 4.43, 3.47];
export const entrance = { x: 3.95, z: D, width: 0.95, height: 2.1 };
/** Where each of the 18 places of the room stands. */
export const stands = places(W, D);

const tone = (colour: T.ColorRepresentation, power = 1) => new T.Color(colour).multiplyScalar(power);

/** Whose room it is, and in what state. Without a name for the `club` the wall has no sign. */
export type Rooms = Pick<Plan, "club" | "primary" | "secondary"> & {
  lots: { row: Pick<Plan["lots"][number]["row"], "kind" | "level" | "condition"> }[];
};

/** A team that is in the room. */
export interface Team {
  /** The matchday walk-in supplies its own moving leaf. Estate tours keep the fixed door. */
  walkIn?: boolean;
  /** Colours of the shirts at the free places, and of the number plates. */
  primary: string;
  secondary: string;
  /** What shirt and plate of each place say, from place 1 on. */
  numbers: string[];
  /** The places where somebody sits. */
  taken: ReadonlySet<number>;
  /** Those who sit there. The room lights them, but they throw no shadow in it. */
  people: T.Object3D;
}

/** Everything in the room, without its light. */
export function furnish(plan: Rooms, palette: Palette, team?: Team) {
  const plot = plan.lots.find((p) => p.row.kind === "locker_room")!,
    { level } = plot.row,
    wear = wearOf(plot),
    kit = team ?? plan;
  const coatRooms = { value: new T.Vector3(0, 0, 1) },
    printMap = { value: numbers(palette.near ? 256 : 128, team?.numbers) },
    printTone = { value: tone(new T.Color(kit.primary).getHSL({ h: 0, s: 0, l: 0 }).l > 0.6 ? 0x101622 : 0xffffff) };
  const surfaces = { ...palette, ...palette.indoors({ coatRooms, printMap, printTone }) },
    s = new Structure(surfaces, wear);
  const style: Style = {
    level,
    wear,
    wood: level >= 5 ? 0x7c573e : level >= 3 ? 0x8a6245 : 0xb9b5a9,
    dark: level >= 3 ? 0x2a3a4c : 0x59666e,
    primary: plan.primary,
    secondary: plan.secondary,
    shapes: shapes(level, palette.near > 0),
  };
  const lamps: Glow[] = [];
  const feet: [x: number, z: number, width: number, depth: number][] = [];
  const foot = (x: number, z: number, width: number, depth: number) => void feet.push([x, z, width, depth]);

  shell(s, style, lamps, team?.walkIn);
  for (const { number, x, z, yaw, last } of stands)
    s.turned(x, z, yaw, () => {
      const [sin, cos] = [Math.sin(yaw), Math.cos(yaw)];
      s.wear = wear;
      carcass(s, style, number, last);
      belongings(
        s,
        style,
        number,
        (u, v, w, d) => foot(x + u * cos + v * sin, z - u * sin + v * cos, ...((yaw ? [d, w] : [w, d]) as [number, number])),
        team?.taken.has(number),
      );
      if (level < 3) return;
      for (const u of [-0.29, 0.29])
        lamps.push({
          at: new T.Vector3(x + u * cos + strip.z * sin, strip.y - 0.012, z - u * sin + strip.z * cos),
          way: new T.Vector3(-sin * 0.42, -0.9, -cos * 0.42).normalize(),
          area: 0.012,
          tone: tone(strip.colour, 36),
        });
    });
  s.wear = wear;
  tactics(s, style);
  door(s, style, team?.walkIn);
  washPlace(s, style, foot);
  corners(s, style, foot);

  const { all, shade } = shirts(palette, surfaces.print, stands, kit, style, team?.taken);
  s.root.add(all);
  if (plan.club) {
    s.sign(plan.club, 0, 3.05, -D + 0.075, 4.2, 0.525, plan.primary);
    s.noShadow(() => {
      s.use("steel");
      s.box(0, 3.05, -D + 0.035, 4.26, 0.585, 0.07, 0x2a2d30);
    });
  }
  const scene = new T.Scene();
  s.finish(scene);
  s.root.traverse((o) => o.castShadow && o.layers.enable(casts));
  scene.add(contact(feet));
  return { scene, lamps, shade, style, power: coatRooms.value, printMap: printMap.value };
}

/** The numbers 1 to 18, or what else the places say, each in a cell of `size` pixels. The map has one channel. */
function numbers(size: number, says = Array.from({ length: 18 }, (_, i) => String(i + 1))) {
  const map = texture(size * 8, size * 4, (g) => {
    g.fillStyle = "#000";
    g.fillRect(0, 0, size * 8, size * 4);
    g.textAlign = "center";
    g.textBaseline = "middle";
    g.font = `bold ${size * 0.77}px sans-serif`;
    g.fillStyle = "#fff";
    says.forEach((text, i) => g.fillText(text, size * (0.5 + (i % 8)), size * (0.53 + Math.floor(i / 8)), size * 0.86));
  });
  map.format = T.RedFormat;
  map.colorSpace = T.NoColorSpace;
  return map;
}

/** Soft dark spots under small things. The light of the room is too coarse for them, and Low has no other shading there. */
export function contact(feet: [x: number, z: number, width: number, depth: number][], y = 0.0025) {
  const n = 32,
    data = new Uint8Array(n * n * 4);
  for (let i = 0; i < n * n; i++) {
    const [u, v] = [((i % n) + 0.5) / n, (Math.floor(i / n) + 0.5) / n].map((t) => Math.abs(t * 2 - 1));
    data[i * 4 + 3] = 255 * T.MathUtils.smoothstep(1 - (u ** 2.6 + v ** 2.6) ** (1 / 2.6), 0, 0.75);
  }
  const map = new T.DataTexture(data, n, n);
  map.magFilter = map.minFilter = T.LinearFilter;
  map.needsUpdate = true;
  const mesh = new T.InstancedMesh(
    new T.PlaneGeometry(1, 1).rotateX(-Math.PI / 2),
    new T.MeshBasicMaterial({ map, transparent: true, opacity: 0.72, depthWrite: false }),
    feet.length,
  );
  feet.forEach(([x, z, width, depth], i) => mesh.setMatrixAt(i, new T.Matrix4().makeScale(width, 1, depth).setPosition(x, y, z)));
  return mesh;
}

/** Floor, walls and ceiling, and the lamps in it. */
function shell(s: Structure, { level, wood, primary }: Style, lamps: Glow[], walkIn = false) {
  const { box: b, use } = s;
  const upper = level >= 3 ? 0xc6c4bb : 0xcfcbbd,
    foot = level >= 4 ? 0x2b3947 : level === 3 ? 0x33475a : 0x6d7f86;
  s.noShadow(() => {
    use("concrete");
    b(0, -0.125, 0, 2 * W + 0.3, 0.24, 2 * D + 0.3, 0x33383b);
    // Floor: rubber tiles with a line of the club around the free middle.
    use("rubber");
    const size = 0.6,
      band = new T.Color(0x3a4249).lerp(new T.Color(primary), level >= 4 ? 0.6 : 0);
    for (let i = -10; i < 10; i++)
      for (let j = -8; j < 8; j++) {
        const [x0, x1] = [Math.max(-W, i * size), Math.min(W, (i + 1) * size)],
          [z0, z1] = [Math.max(-D, j * size), Math.min(D, (j + 1) * size)];
        if (x1 - x0 < 0.01 || z1 - z0 < 0.01) continue;
        const line = level >= 3 && (((i === -7 || i === 6) && j >= -5 && j <= 4) || ((j === -5 || j === 4) && i >= -7 && i <= 6));
        // Cheap tiles differ more from each other, and some have been replaced.
        const odd = Math.abs(Math.sin(i * 12.9 + j * 78.2) % 1),
          shade = level >= 3 ? 0.94 + 0.12 * odd : odd > 0.93 ? 1.22 : 0.86 + 0.2 * odd;
        b(
          (x0 + x1) / 2,
          -0.004,
          (z0 + z1) / 2,
          x1 - x0 - 0.003,
          0.008,
          z1 - z0 - 0.003,
          tone(line ? band : level >= 3 ? 0x68737b : 0x77746a, shade),
        );
      }
    // Walls: paint above, a tougher coat below, skirting.
    for (const e of [-1, 1]) {
      const across = (y: number, z: number, w: number, h: number, d: number, colour: T.ColorRepresentation) => {
        if (!walkIn || e < 0) return b(0, y, z, w, h, d, colour);
        const left = entrance.x - entrance.width / 2, right = left + entrance.width;
        b((left - w / 2) / 2, y, z, left + w / 2, h, d, colour);
        b((right + w / 2) / 2, y, z, w / 2 - right, h, d, colour);
        const lintel = y + h / 2 - entrance.height;
        if (lintel > 0) b(entrance.x, entrance.height + lintel / 2, z, entrance.width, lintel, d, colour);
      };
      use(level >= 3 ? "paint" : "render");
      across(H / 2, e * (D + 0.075), 2 * W + 0.3, H, 0.15, upper);
      b(e * (W + 0.075), H / 2, 0, 0.15, H, 2 * D + 0.3, upper);
      use("paint");
      across(0.6, e * (D - 0.002), 2 * W, 1.2, 0.012, foot);
      b(e * (W - 0.002), 0.6, 0, 0.012, 1.2, 2 * D, foot);
      use(level >= 3 ? "timber" : "paint");
      across(1.215, e * (D - 0.008), 2 * W, 0.045, 0.024, level >= 3 ? wood : 0xb8b4a6);
      b(e * (W - 0.008), 1.215, 0, 0.024, 0.045, 2 * D, level >= 3 ? wood : 0xb8b4a6);
      use("rubber");
      across(0.055, e * (D - 0.009), 2 * W, 0.11, 0.02, 0x2a2e32);
      b(e * (W - 0.009), 0.055, 0, 0.02, 0.11, 2 * D, 0x2a2e32);
    }
    ceiling(s, level, lamps);
  });
}

function ceiling(s: Structure, level: number, lamps: Glow[]) {
  const { box: b, use } = s,
    fine = level >= 4;
  const [w, d] = fine ? [2.4, 0.3] : [1.2, 0.6],
    white = 0xf1f1ec;
  const panels = [-3, 0, 3].flatMap((x) => [-2.1, 2.1].map((z) => [x, z]));
  const vents = [
    [-1.5, -0.3],
    [1.5, -0.3],
  ];
  if (fine) {
    // Smooth plaster with a dark gap along the walls and cut-outs for the lamps.
    use("paint");
    b(0, H + 0.09, 0, 2 * W, 0.02, 2 * D, 0x17191b);
    const gap = 0.05,
      xs = [-W + gap, ...[-3, 0, 3].flatMap((x) => [x - w / 2, x + w / 2]), W - gap],
      z0 = 2.1 - d / 2,
      z1 = 2.1 + d / 2;
    b(0, H + 0.02, 0, 2 * (W - gap), 0.04, 2 * z0, white);
    for (const e of [-1, 1]) {
      b(0, H + 0.02, (e * (z1 + D - gap)) / 2, 2 * (W - gap), 0.04, D - gap - z1, white);
      for (let i = 0; i < xs.length; i += 2) b((xs[i] + xs[i + 1]) / 2, H + 0.02, e * 2.1, xs[i + 1] - xs[i], 0.04, d, white);
    }
  } else {
    // Mineral tiles on a grid of white bars
    use("paint");
    b(0, H + 0.09, 0, 2 * W, 0.02, 2 * D, 0x17191b);
    const size = 0.6;
    for (let i = -10; i < 10; i++)
      for (let j = -8; j < 8; j++) {
        const x = (i + 0.5) * size,
          z = (j + 0.5) * size;
        if (panels.some(([px, pz]) => Math.abs(px - x) < w / 2 && Math.abs(pz - z) < d / 2 + 0.01)) continue;
        const [x0, x1] = [Math.max(-W, i * size), Math.min(W, (i + 1) * size)],
          [z0, z1] = [Math.max(-D, j * size), Math.min(D, (j + 1) * size)];
        if (x1 - x0 < 0.03 || z1 - z0 < 0.03) continue;
        use("render");
        b(
          (x0 + x1) / 2,
          H + 0.02,
          (z0 + z1) / 2,
          x1 - x0 - 0.018,
          0.016,
          z1 - z0 - 0.018,
          tone(0xdcdbd2, 0.97 + 0.05 * Math.abs(Math.sin(i * 31.7 + j * 17.3) % 1)),
        );
      }
    use("steel");
    for (let i = -9; i < 10; i++) b(i * size, H + 0.006, 0, 0.024, 0.012, 2 * D, 0xdedfd9);
    for (let j = -7; j < 8; j++) b(0, H + 0.0055, j * size, 2 * W, 0.012, 0.024, 0xdedfd9);
  }
  for (const [x, z] of panels) {
    // Frame, and the diffuser a little deeper
    use("paint");
    for (const e of [-1, 1]) {
      b(x, H + 0.004, z + e * (d / 2 - 0.009), w, 0.03, 0.018, 0xf0f0ec);
      b(x + e * (w / 2 - 0.009), H + 0.004, z, 0.018, 0.03, d - 0.036, 0xf0f0ec);
    }
    s.lamp(1, x, H + 0.012, z, w - 0.036, 0.012, d - 0.036, 0xfff4e4);
    const [columns, rows] = fine ? [8, 1] : [4, 2];
    for (let i = 0; i < columns; i++)
      for (let j = 0; j < rows; j++)
        lamps.push({
          at: new T.Vector3(x + ((i + 0.5) / columns - 0.5) * w, H - 0.015, z + ((j + 0.5) / rows - 0.5) * d),
          way: new T.Vector3(0, -1, 0),
          area: (w * d) / columns / rows,
          tone: tone(0xfff4e4, 26),
        });
  }
  // Air outlets, detectors and sprinklers
  for (const [x, z] of vents) {
    use("paint");
    b(x, H - 0.006, z, 0.58, 0.012, 0.58, 0xe4e4de);
    // Square cones, one inside the other, with dark gaps between them
    s.near(() => {
      for (let k = 0; k < 8; k++) {
        const size = 0.5 - Math.floor(k / 2) * 0.12 - (k % 2) * 0.022;
        b(x, H - 0.0125 - k * 0.0012, z, size, 0.001, size, k % 2 ? 0xe4e4de : 0x3a3e40);
      }
    });
  }
  s.near(() => {
    for (const [x, z] of [
      [-0.9, 0.9],
      [0.9, -3.3],
    ]) {
      use("paint");
      s.pipe([x, H - 0.012, z], [x, H, z], 0.055, 0xf0f0ea);
      s.pipe([x, H - 0.038, z], [x, H - 0.012, z], 0.036, 0xf0f0ea);
    }
    for (const x of [-4.5, 4.5])
      for (const z of [-0.9, 3.3]) {
        use("steel");
        s.pipe([x, H - 0.006, z], [x, H, z], 0.032, 0xd6d9da);
        s.pipe([x, H - 0.04, z], [x, H - 0.006, z], 0.007, 0xb98d4c);
        s.pipe([x, H - 0.044, z], [x, H - 0.04, z], 0.017, 0xb98d4c);
      }
  });
}

/** On the wall behind +z. Seen from inside, x runs to the left there. */
function tactics(s: Structure, { level, primary }: Style) {
  const { box: b, use } = s,
    [w, h, y] = [3.4, 2.1, 1.78],
    z = D - 0.05;
  const metal = level >= 3 ? 0xb7bdc0 : 0x9aa0a0;
  use("paint");
  b(0, y, z, w, h, 0.03, 0x1f7a52);
  use("steel");
  for (const e of [-1, 1]) {
    b(0, y + e * (h / 2 + 0.02), z - 0.004, w + 0.08, 0.04, 0.05, metal);
    b(e * (w / 2 + 0.02), y, z - 0.004, 0.04, h, 0.05, metal);
  }
  const face = z - 0.0155;
  s.noShadow(() => {
    use("paint");
    const line = (x: number, v: number, width: number, height: number) => b(x, y + v, face, width, height, 0.0015, 0xe9ece4);
    const [a, c] = [1.6, 0.94],
      t = 0.014;
    for (const e of [-1, 1]) {
      line(0, e * c, 2 * a, t);
      line(e * a, 0, t, 2 * c);
      line(e * (a - 0.5), 0, t, 1.12);
      line(e * (a - 0.17), 0, t, 0.5);
      for (const k of [-1, 1]) {
        line(e * (a - 0.25), k * 0.56, 0.5, t);
        line(e * (a - 0.085), k * 0.25, 0.17, t);
      }
      s.shape(
        ring(0.25, t, -0.93, 0.93)
          .rotateZ(e > 0 ? Math.PI : 0)
          .rotateY(Math.PI)
          .translate(e * (a - 0.335), y, face - 0.001),
        "paint",
        0xe9ece4,
        0,
      );
      s.shape(new T.CircleGeometry(0.016, 12).rotateY(Math.PI).translate(e * (a - 0.335), y, face - 0.0012), "paint", 0xe9ece4, 0);
    }
    line(0, 0, t, 2 * c);
    s.shape(
      ring(0.25, t, 0, Math.PI * 2)
        .rotateY(Math.PI)
        .translate(0, y, face - 0.001),
      "paint",
      0xe9ece4,
      0,
    );
  });
  // Magnets: eleven against eleven
  for (const e of [-1, 1])
    for (let j = 0; j < 11; j++) {
      const x = e * (j === 0 ? 1.48 : j <= 4 ? 1.05 : j <= 7 ? 0.67 : 0.25),
        v = j === 0 ? 0 : j <= 4 ? (j - 2.5) * 0.44 : (((j - 2) % 3) - 1) * 0.55;
      s.noShadow(() => disc(s, x, y + v, face - 0.006, 0.047, 0.012, e === 1 ? primary : 0xf5dfbb));
      s.near(() => disc(s, x, y + v, face - 0.013, 0.036, 0.003, e === 1 ? primary : 0xf5dfbb));
    }
  // Tray with pens and a sponge
  use("steel");
  b(0, y - h / 2 - 0.045, z - 0.055, 1.5, 0.012, 0.09, metal);
  s.noShadow(() => {
    b(0, y - h / 2 - 0.035, z - 0.098, 1.5, 0.03, 0.006, metal);
    use("paint");
    [0x1c1e20, 0xb3261e, 0x1d4fa0].forEach((c, i) => {
      const x = 0.42 - i * 0.17;
      s.pipe([x, y - h / 2 - 0.03, z - 0.05], [x + 0.13, y - h / 2 - 0.03, z - 0.055 - i * 0.004], 0.009, c);
    });
    use("fabric");
    b(-0.45, y - h / 2 - 0.024, z - 0.055, 0.14, 0.032, 0.05, 0x3b4046);
  });
}

/** A round plate on the wall behind +z. */
const disc = (s: Structure, x: number, y: number, z: number, radius: number, thick: number, colour: T.ColorRepresentation) =>
  s.shape(
    new T.CylinderGeometry(radius, radius, thick, s.palette.near ? 32 : 14).rotateX(Math.PI / 2).translate(x, y, z),
    "paint",
    colour,
    0,
  );

/** Part of a flat ring around the origin that faces +z. */
function ring(radius: number, thick: number, from: number, to: number) {
  return new T.RingGeometry(radius - thick / 2, radius + thick / 2, Math.max(8, Math.round((to - from) * 9)), 1, from, to - from);
}

function door(s: Structure, { level, wood }: Style, walkIn = false) {
  const { box: b, use, pipe } = s,
    { x, z, width: w, height: h } = entrance;
  const frame = level >= 3 ? wood : 0x7f8a8f,
    leaf = level >= 3 ? 0x2b3744 : 0x8a9aa0,
    metal = 0xb7bdc0;
  s.noShadow(() => {
    use(level >= 3 ? "timber" : "paint");
    for (const e of [-1, 1]) b(x + e * (w / 2 + 0.035), (h + 0.07) / 2, z - 0.03, 0.07, h + 0.07, 0.06, frame);
    b(x, h + 0.035, z - 0.03, w, 0.07, 0.06, frame);
    if (!walkIn) {
      use("paint");
      b(x, h / 2 + 0.004, z - 0.018, w - 0.006, h - 0.008, 0.02, leaf);
      use("steel");
      b(x, 0.12, z - 0.029, w - 0.06, 0.2, 0.002, metal);
      b(x + 0.39, 1.05, z - 0.03, 0.05, 0.22, 0.004, metal);
      // Pane with a dark room behind it
      b(x, 1.55, z - 0.03, 0.27, 0.62, 0.006, metal);
      use("glass");
      b(x, 1.55, z - 0.034, 0.23, 0.58, 0.004, 0x10161a);
      use("steel");
      pipe([x + 0.39, 1.09, z - 0.032], [x + 0.39, 1.09, z - 0.075], 0.01, metal);
      pipe([x + 0.39, 1.09, z - 0.075], [x + 0.28, 1.09, z - 0.075], 0.0095, metal);
    }
    s.near(() => {
      for (const y of [0.25, 1.05, 1.88])
        pipe([x - w / 2 + 0.004, y - 0.05, z - 0.034], [x - w / 2 + 0.004, y + 0.05, z - 0.034], 0.008, metal);
      // Closer with its arm
      b(x - 0.27, h - 0.07, z - 0.055, 0.24, 0.055, 0.05, 0x9aa0a3);
      b(x - 0.16, h + 0.022, z - 0.09, 0.3, 0.008, 0.02, 0x9aa0a3, 0.25);
      use("paint");
      // Switches and a socket
      b(x + 0.72, 1.15, z - 0.016, 0.085, 0.085, 0.012, 0xeeeee8);
      b(x + 0.72, 1.15, z - 0.023, 0.03, 0.05, 0.008, 0xe2e2da);
      b(x + 0.72, 0.32, z - 0.016, 0.146, 0.085, 0.012, 0xeeeee8);
      for (const e of [-1, 1]) b(x + 0.72 + e * 0.036, 0.32, z - 0.0225, 0.03, 0.03, 0.002, 0x2b2d2e);
    });
    // Way out: the picture of a door and an arrow
    const top = 2.42;
    use("paint");
    b(x, top, z - 0.035, 0.36, 0.18, 0.05, 0xdfe3e0);
    s.lamp(0.55, x, top, z - 0.062, 0.34, 0.16, 0.006, 0x0b9a53);
    s.lamp(0.9, x + 0.085, top, z - 0.0665, 0.075, 0.115, 0.003, 0xf4fff8);
    s.lamp(0.9, x - 0.045, top, z - 0.0665, 0.12, 0.022, 0.003, 0xf4fff8);
    for (const e of [-1, 1]) s.lamp(0.9, x - 0.09, top + e * 0.021, z - 0.0665, 0.075, 0.02, 0.003, 0xf4fff8, 0, e * 0.75);
  });
  // Clock above the board
  const [cx, cy, cz] = [0, 3.14, z];
  use("paint");
  s.noShadow(() => {
    disc(s, cx, cy, cz - 0.0225, 0.16, 0.045, 0x1c1f22);
    disc(s, cx, cy, cz - 0.0455, 0.147, 0.003, 0xf1f1ec);
    for (let i = 0; i < 12; i++) {
      const a = (i / 12) * Math.PI * 2;
      b(
        cx + Math.sin(a) * 0.122,
        cy + Math.cos(a) * 0.122,
        cz - 0.0475,
        i % 3 ? 0.006 : 0.01,
        i % 3 ? 0.016 : 0.026,
        0.002,
        0x1c1f22,
        0,
        -a,
      );
    }
    for (const [a, length, width] of [
      [-5.32, 0.075, 0.011],
      [-1.15, 0.112, 0.008],
    ])
      b(cx + (Math.sin(-a) * length) / 2.4, cy + (Math.cos(-a) * length) / 2.4, cz - 0.049, width, length, 0.002, 0x15171a, 0, a);
  });
  // Speakers in the upper corners
  for (const e of [-1, 1]) {
    use("paint");
    b(e * (W - 0.13), 3.12, D - 0.16, 0.18, 0.28, 0.17, 0x1a1c1e, e * 0.7);
    s.near(() => {
      const at = (forward: number, y: number): Point => [
        e * (W - 0.13) - e * Math.sin(0.7) * forward,
        y,
        D - 0.16 - Math.cos(0.7) * forward,
      ];
      use("rubber");
      for (const [y, r] of [
        [3.07, 0.062],
        [3.19, 0.028],
      ])
        s.pipe(at(0.083, y), at(0.088, y), r, 0x0c0d0e);
    });
  }
}

function washPlace(s: Structure, { level }: Style, foot: (x: number, z: number, width: number, depth: number) => void) {
  const { box: b, use, pipe } = s,
    x0 = -W,
    x1 = -2.55,
    z0 = 3.14;
  const tiles = level >= 4 ? 0xd9dcd9 : 0xe6e4da,
    metal = 0xc2c8ca;
  s.noShadow(() => {
    use("tile");
    b((x0 + x1) / 2, 1.05, D - 0.012, x1 - x0, 2.1, 0.024, tiles);
    b(-W + 0.012, 1.05, (z0 + D) / 2, 0.024, 2.1, D - z0, tiles);
    b((x0 + x1) / 2, 0.002, (z0 + D) / 2, x1 - x0, 0.01, D - z0, level >= 4 ? 0x5a646b : 0x8d9491);
    use("steel");
    b((x0 + x1) / 2, 0.003, z0, x1 - x0, 0.012, 0.02, metal);
    b(x1, 0.003, (z0 + D) / 2, 0.02, 0.012, D - z0, metal);
    b(x1, 1.05, D - 0.014, 0.012, 2.1, 0.03, metal);
    b((x0 + x1) / 2, 2.104, D - 0.014, x1 - x0, 0.01, 0.03, metal);
    b(-W + 0.014, 2.104, (z0 + D) / 2, 0.03, 0.01, D - z0, metal);
    // Channel in the floor
    b((x0 + x1) / 2, 0.004, z0 + 0.22, 2.9, 0.012, 0.09, metal);
    s.near(() => {
      for (let i = 0; i < 48; i++) b((x0 + x1) / 2 + (i - 23.5) * 0.059, 0.0105, z0 + 0.22, 0.03, 0.002, 0.066, 0x0f1112);
    });
  });
  // A long trough for hands and boots
  const middle = (x0 + x1) / 2,
    long = 2.2;
  use("steel");
  for (const e of [-1, 1]) {
    b(middle, 0.82, D - 0.26 + e * 0.2, long, 0.2, 0.02, metal);
    b(middle + e * (long / 2 - 0.01), 0.82, D - 0.26, 0.02, 0.2, 0.4, metal);
    for (const u of [-0.95, 0.95]) b(middle + u, 0.36, D - 0.26 + e * 0.17, 0.035, 0.72, 0.035, metal);
  }
  b(middle, 0.73, D - 0.26, long, 0.02, 0.42, metal);
  s.noShadow(() => {
    for (const u of [-0.72, 0, 0.72]) {
      pipe([middle + u, 1.12, D - 0.024], [middle + u, 1.12, D - 0.07], 0.024, metal);
      pipe([middle + u, 1.12, D - 0.07], [middle + u, 1.12, D - 0.22], 0.011, metal);
      pipe([middle + u, 1.12, D - 0.22], [middle + u, 1.07, D - 0.235], 0.011, metal);
      pipe([middle + u, 1.12, D - 0.06], [middle + u, 1.17, D - 0.06], 0.016, metal);
    }
    use("paint");
    for (const u of [-0.36, 0.36]) {
      b(middle + u, 1.32, D - 0.07, 0.1, 0.2, 0.09, 0xe9ecea);
      b(middle + u, 1.21, D - 0.085, 0.06, 0.02, 0.05, 0x3a4044);
    }
  });
  // Paper towels, and a bin under them
  use("steel");
  const bx = -2.83;
  b(bx, 1.45, D - 0.09, 0.28, 0.34, 0.12, metal);
  s.noShadow(() => {
    use("fabric");
    b(bx, 1.27, D - 0.09, 0.2, 0.03, 0.07, 0xf2f1ea);
  });
  use("paint");
  pipe([bx, 0.03, D - 0.24], [bx, 0.6, D - 0.24], 0.15, 0x2c3338);
  use("steel");
  pipe([bx, 0.6, D - 0.24], [bx, 0.63, D - 0.24], 0.155, metal);
  foot(bx, D - 0.24, 0.42, 0.42);
}

/** What stands beside the rows of lockers. */
function corners(s: Structure, { level, primary }: Style, foot: (x: number, z: number, width: number, depth: number) => void) {
  const { box: b, use, pipe } = s;
  // A case for the kit on castors
  const [x, z] = [W - 0.52, D - 0.62];
  s.turned(x, z, -0.12, () => {
    use("paint");
    b(0, 0.44, 0, 0.62, 0.6, 0.96, 0x23282d);
    use("steel");
    s.noShadow(() => {
      for (const u of [-1, 1])
        for (const v of [-1, 1]) {
          b(u * 0.305, 0.44, v * 0.475, 0.03, 0.61, 0.03, 0xb9bfc2);
          b(u * 0.305, 0.44 + v * 0.295, 0, 0.03, 0.03, 0.95, 0xb9bfc2);
          b(0, 0.44 + v * 0.295, u * 0.475, 0.61, 0.03, 0.03, 0xb9bfc2);
        }
      for (const v of [-1, 1]) b(v * 0.312, 0.58, 0, 0.004, 0.02, 0.95, 0xb9bfc2);
      s.near(() => {
        for (const v of [-0.3, 0.3]) b(-0.315, 0.58, v, 0.008, 0.09, 0.07, 0xd6d9da);
        b(-0.315, 0.45, 0, 0.008, 0.1, 0.17, 0x14171a);
      });
      use("rubber");
      for (const u of [-1, 1])
        for (const v of [-1, 1]) pipe([u * 0.24 - 0.018, 0.055, v * 0.38], [u * 0.24 + 0.018, 0.055, v * 0.38], 0.055, 0x16181a);
      use("paint");
      b(-0.3125, 0.33, 0, 0.003, 0.1, 0.5, primary);
    });
  });
  foot(x, z, 0.95, 1.3);
  // Laundry on wheels
  const [lx, lz] = [-W + 0.5, -D + 0.62];
  s.turned(lx, lz, 0.08, () => {
    use("fabric");
    for (const e of [-1, 1]) {
      b(e * 0.27, 0.52, 0, 0.012, 0.62, 0.78, level >= 3 ? 0x36424d : 0x6f7a78);
      b(0, 0.52, e * 0.385, 0.54, 0.62, 0.012, level >= 3 ? 0x36424d : 0x6f7a78);
    }
    b(0, 0.24, 0, 0.54, 0.03, 0.78, 0x23282d);
    use("steel");
    for (const e of [-1, 1]) {
      pipe([e * 0.285, 0.84, -0.4], [e * 0.285, 0.84, 0.4], 0.013, 0xb9bfc2);
      pipe([-0.285, 0.84, e * 0.4], [0.285, 0.84, e * 0.4], 0.013, 0xb9bfc2);
      for (const k of [-1, 1]) {
        pipe([e * 0.285, 0.12, k * 0.4], [e * 0.285, 0.84, k * 0.4], 0.013, 0xb9bfc2);
        s.noShadow(() => {
          use("rubber");
          pipe([e * 0.285 - 0.014, 0.05, k * 0.4], [e * 0.285 + 0.014, 0.05, k * 0.4], 0.05, 0x16181a);
          use("steel");
        });
      }
    }
  });
  foot(lx, lz, 0.85, 1.1);
}

const indoors = { exposure: 1.85, saturation: 1, lift: [0.001, 0.002, 0.004], gain: [0.99, 1, 1.03] };

/** The furnished room with its light. The caller releases the scene, and `dispose` frees the rest.
 * It waits for the graphics card twice, and does no more work once the room is not `wanted`. */
export async function dressingRoom(
  renderer: T.WebGLRenderer,
  plan: Rooms,
  palette: Palette,
  budget: EstateBudget,
  wanted: () => boolean,
  team?: Team,
) {
  const { scene, lamps, shade, style, power, printMap } = furnish(plan, palette, team),
    light = roomLight(renderer, budget, new T.Vector3(2 * W, H, 2 * D));
  if (team) scene.add(team.people);
  const materials = new Set<T.Material>();
  scene.traverse((o) => o instanceof T.Mesh && materials.add(o.material));
  for (const material of materials) if (material instanceof T.MeshStandardMaterial) light.lit(material);
  const face = (x: number, y: number, z: number, way: [number, number, number], area: number, colour: T.ColorRepresentation): Glow => ({
    at: new T.Vector3(x, y, z),
    way: new T.Vector3(...way),
    area,
    tone: tone(colour),
  });
  // Rough patches are enough for the light that floor, ceiling and walls throw back. The rows of lockers count as walls.
  const faces: Glow[] = [];
  const middle = style.level >= 3 ? 0x6b5a50 : 0x9c958a;
  for (let i = 0; i < 6; i++) {
    const x = (i - 2.5) * 1.62;
    for (let j = 0; j < 4; j++) faces.push(face(x, 0.02, -2.7 + j * 1.95, [0, 1, 0], 1.62 * 1.95, 0x5f6a72));
    if (i % 2) continue;
    for (let j = 0; j < 4; j++) faces.push(face((i - 2) * 1.9, H - 0.02, -3.3 + j * 2.2, [0, -1, 0], 3.8 * 2.2, 0xe0e0da));
  }
  for (let i = 0; i < 5; i++) faces.push(face((i - 2) * 1.92, 1.45, -D + 0.8, [0, 0, 1], 1.92 * 2.4, middle));
  for (let i = 0; i < 4; i++) faces.push(face((i - 1.5) * 2.9, 1.5, D - 0.1, [0, 0, -1], 2.9 * 2.8, 0x77827f));
  for (const e of [-1, 1]) for (let j = 0; j < 3; j++) faces.push(face(e * (W - 0.8), 1.45, (j - 1) * 2, [-e, 0, 0], 2 * 2.4, middle));

  // Once for the picture that surfaces mirror, and again with the shaders that show it.
  await light.compiled(scene);
  if (wanted()) {
    shade.layers.set(casts);
    scene.add(shade);
    light.light(scene, lamps, faces, style.level >= 3 ? 2.66 : 2.3);
    shade.removeFromParent();
    // In the reflections the lamps are as strong as they are. To the eye they are only white.
    power.z = 26;
    if (team) team.people.visible = false;
    light.mirror(scene);
    if (team) team.people.visible = true;
    power.z = 1.35;
    await light.compiled(scene);
  }
  shade.geometry.dispose();
  return {
    scene,
    look: () => ({ grade: indoors, glow: 0.03 }),
    dispose() {
      printMap.dispose();
      light.dispose();
    },
  };
}
