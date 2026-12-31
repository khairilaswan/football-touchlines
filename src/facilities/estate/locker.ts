import * as T from "three";
import { mergeGeometries } from "three/examples/jsm/utils/BufferGeometryUtils.js";
import type { Structure } from "./architecture";
import { boot, creased, cushion, shirt, towel } from "./kit";
import type { Surface } from "./layers";
import { coat, type Palette } from "./materials";
import type { Plan } from "./plan";

/** Width of one place. The boards of the timber map repeat after the same length, so their joints meet the panels. */
const pitch = 1.2;
/** From the wall to the front of a panel, and height of the rail for the shirts. */
const deep = 0.6,
  rail = 1.99;

/** The light above each place, from level 3 on. */
export const strip = { y: 2.43, z: deep - 0.026, colour: 0xffe0b8 };

/** What the places of a club look like at its level. */
export interface Style {
  level: number;
  wear: number;
  wood: T.ColorRepresentation;
  dark: T.ColorRepresentation;
  primary: string;
  secondary: string;
  shapes: ReturnType<typeof shapes>;
}

/** Shapes that many places share. To make each of them once saves a third of the time. */
export function shapes(level: number, fine: boolean) {
  const inner = pitch - 0.036,
    seams = level >= 4 ? 5 : 1,
    right = boot(fine);
  const mirrored = (geometry?: T.BufferGeometry) => {
    const other = geometry?.clone().scale(-1, 1, 1);
    return other?.setIndex(Array.from(other.index!.array).reverse());
  };
  return {
    seat: cushion(inner - 0.02, level >= 3 ? 0.085 : 0.055, 0.5, fine, seams, 0.011),
    back: cushion(inner - 0.08, 0.055, 0.4, fine, seams).rotateX(Math.PI / 2),
    towel: cushion(0.33, 0.034, 0.24, fine),
    shorts: cushion(0.3, 0.024, 0.24, fine),
    sock: cushion(0.09, 0.052, 0.13, fine),
    boots: [
      right,
      { upper: mirrored(right.upper)!, sole: mirrored(right.sole)!, laces: mirrored(right.laces), hollow: mirrored(right.hollow)! },
    ],
  };
}

/** Where each place stands: the middle of its back on the wall, and the way it faces. The numbers go from 1 to 18. */
export const places = (halfWidth: number, halfDepth: number) =>
  Array.from({ length: 18 }, (_, i) => {
    if (i < 8) return { number: i + 1, x: (i - 3.5) * pitch, z: -halfDepth, yaw: 0, last: i === 7 };
    const e = i < 13 ? -1 : 1;
    return { number: i + 1, x: e * halfWidth, z: (((i - 8) % 5) - 2) * pitch, yaw: (-e * Math.PI) / 2, last: i === (e < 0 ? 8 : 17) };
  });

/** Height of the bench, on top of its cushion. */
export const seatHeight = (level: number) => (level >= 3 ? 0.535 : level === 2 ? 0.505 : 0.452);

/** A number between 0 and 1 for each place and purpose. */
const luck = (i: number, k: number) => {
  const v = Math.sin(i * 127.1 + k * 311.7) * 43758.5453;
  return v - Math.floor(v);
};

/** Timber or laminate around one place: around the origin, with the wall behind it on z = 0. */
export function carcass(s: Structure, style: Style, i: number, last: boolean) {
  const { box: b, pipe, use } = s,
    { level, wood, dark } = style,
    fine = level >= 3,
    board = () => use(fine ? "timber" : "paint");
  const metal = level >= 4 ? 0x2a2d30 : 0xc4cccd;
  board();
  const thick = fine ? 0.036 : 0.022,
    top = fine ? 2.62 : 2.2;
  for (const e of last ? [-1, 1] : [-1]) {
    b((e * pitch) / 2, top / 2 + 0.05, deep / 2, thick, top - 0.1, deep, wood);
    b((e * pitch) / 2, 0.05, deep / 2 - 0.02, thick - 0.008, 0.1, deep - 0.05, dark);
    // A solid edge, a little proud of the panel, covers the layers of the board.
    s.noShadow(() => b((e * pitch) / 2, top / 2 + 0.05, deep + 0.004, thick + 0.012, top - 0.1, 0.02, fine ? wood : 0xd8d4c8));
  }
  // Back
  s.noShadow(() => b(0, (top + 0.42) / 2, 0.012, pitch - thick, top - 0.42, 0.018, fine ? wood : 0xc9c6bb));
  const inner = pitch - thick;
  // Shelf, and above it a locked box beside an open one.
  b(0, 2.11, 0.17, inner, 0.024, 0.34, wood);
  if (fine) {
    b(0, top - 0.012, deep / 2, inner, 0.024, deep, wood);
    b(0, top - 0.1, deep - 0.01, inner, 0.15, 0.02, dark);
    const side = i % 2 ? 1 : -1;
    b(side * 0.03, 2.36, 0.165, 0.02, 0.476, 0.33, wood);
    use(level >= 4 ? "timber" : "paint");
    b(side * 0.3, 2.36, 0.33, 0.518, 0.45, 0.02, level >= 4 ? wood : dark);
    s.near(() => {
      use("steel");
      pipe([side * 0.075, 2.36, 0.338], [side * 0.075, 2.36, 0.352], 0.012, metal);
      for (let k = 0; k < 5; k++) b(side * 0.3, 2.5 - k * 0.018, 0.341, 0.2, 0.006, 0.003, 0x0e1011);
    });
    // The strip shines down and back on the clothes.
    s.noShadow(() => {
      use("steel");
      b(0, strip.y + 0.01, strip.z, inner, 0.014, 0.034, 0x9ba1a4);
      s.lamp(1, 0, strip.y + 0.002, strip.z, inner - 0.02, 0.008, 0.024, strip.colour);
    });
  }
  // Rail with its brackets
  use("steel");
  pipe([-inner / 2, rail, 0.3], [inner / 2, rail, 0.3], 0.0125, metal);
  s.near(() => {
    for (const e of [-1, 1]) {
      pipe([(e * inner) / 2, rail, 0.3], [e * (inner / 2 - 0.007), rail, 0.3], 0.03, metal);
      pipe([e * (inner / 2 - 0.007), rail, 0.3], [e * (inner / 2 - 0.022), rail, 0.3], 0.018, metal);
    }
  });
  // Hooks on a small bar
  for (const x of [-0.43, 0.43]) {
    use(fine ? "steel" : "timber");
    s.noShadow(() => b(x, 1.66, 0.028, 0.16, 0.05, 0.014, fine ? metal : wood));
    use("steel");
    s.near(() => {
      for (const u of [-0.045, 0.045]) {
        pipe([x + u, 1.665, 0.03], [x + u, 1.655, 0.085], 0.006, metal);
        pipe([x + u, 1.655, 0.085], [x + u, 1.69, 0.1], 0.006, metal);
        pipe([x + u, 1.69, 0.1], [x + u, 1.694, 0.102], 0.011, metal);
      }
    });
  }
  bench(s, style, inner);
}

function bench(s: Structure, { level, wood, dark, primary, secondary, shapes }: Style, inner: number) {
  const { box: b, use } = s;
  const front = 0.74,
    rich = level >= 3;
  if (level < 2) {
    // Slats on a steel frame
    use("steel");
    for (const e of [-1, 1]) {
      b(e * 0.5, 0.21, front - 0.05, 0.035, 0.42, 0.035, 0x5c666c);
      b(e * 0.5, 0.405, front / 2, 0.035, 0.03, front, 0x5c666c);
    }
    use("timber");
    for (let k = 0; k < 4; k++) b(0, 0.436, 0.21 + k * 0.155, pitch, 0.032, 0.125, 0xa27d55);
    return;
  }
  use("timber");
  b(0, 0.42, front / 2 + 0.03, inner, 0.04, front - 0.06, rich ? wood : 0xa27d55);
  b(0, 0.375, front - 0.03, inner, 0.05, 0.03, rich ? wood : 0xa27d55);
  use(rich ? "timber" : "steel");
  for (const e of [-1, 1]) b(e * 0.53, 0.2, front - 0.06, rich ? 0.06 : 0.035, 0.4, 0.035, rich ? wood : 0x5c666c);
  const cover = level >= 4 ? "paint" : "fabric";
  s.noShadow(() => {
    s.shape(shapes.seat.clone().translate(0, 0.44, front - 0.26), cover, primary, 0);
    if (rich) s.shape(shapes.back.clone().translate(0, 0.83, 0.022), cover, dark, 0);
    if (level >= 4) {
      use("fabric");
      // Piping along the front edge
      s.pipe([-inner / 2 + 0.03, 0.516, front - 0.013], [inner / 2 - 0.03, 0.516, front - 0.013], 0.0045, secondary);
    }
  });
}

/**
 * Clothes, boots and small things of one player. `foot` marks a place where something stands on the floor.
 * Where somebody has `taken` the seat, nothing lies on it.
 */
export function belongings(
  s: Structure,
  style: Style,
  i: number,
  foot: (x: number, z: number, width: number, depth: number) => void,
  taken = false,
) {
  const { box: b, pipe, use } = s,
    { level, primary, secondary, shapes } = style,
    fine = s.palette.near > 0,
    pick = (k: number) => luck(i, k);
  const rich = level >= 3;
  s.wear = 0;
  s.noShadow(() => {
    // Boots under the seat
    const upper = [0x14161a, 0xe9e9e4, 0x14161a, primary][Math.floor(pick(1) * 4)],
      sole = [0xd9dbd6, 0x1b1d20, secondary, 0xb9372c][Math.floor(pick(2) * 4)];
    const middle = (pick(3) - 0.5) * 0.5,
      turn = (pick(4) - 0.5) * 0.5;
    shapes.boots.forEach((parts, k) => {
      const e = k ? 1 : -1,
        slip = (pick(5 + e) - 0.5) * 0.05,
        yaw = turn + e * (0.06 + pick(7 + e) * 0.12);
      const add = (geometry: T.BufferGeometry | undefined, surface: Surface, colour: T.ColorRepresentation) =>
        geometry &&
        s.shape(
          geometry
            .clone()
            .rotateY(yaw)
            .translate(middle + e * 0.068, 0.001, 0.53 + slip),
          surface,
          colour,
          0,
        );
      add(parts.upper, "paint", upper);
      add(parts.sole, "paint", sole);
      add(parts.laces, "fabric", upper === 0xe9e9e4 ? 0x2a2c30 : 0xe9e9e4);
      add(parts.hollow, "fabric", 0x08090a);
      foot(middle + e * 0.068, 0.53 + slip, 0.19, 0.4);
    });
    // Shelf: towel, bottle
    const side = i % 2 ? 1 : -1,
      shelf = 2.122;
    for (let k = 0; k < 3; k++)
      s.shape(
        shapes.towel
          .clone()
          .rotateY((pick(13 + k) - 0.5) * 0.09)
          .translate(-side * 0.31, shelf + k * 0.035, 0.17),
        "fabric",
        k === 1 && level >= 4 ? secondary : 0xd8d6cd,
        0,
      );
    if (!rich || pick(16) > 0.35) bottle(s, -side * (0.09 + pick(17) * 0.02), shelf, 0.2, primary);
    // Folded shorts and rolled socks on the seat
    const seat = seatHeight(level),
      x = (pick(18) > 0.5 ? 1 : -1) * (0.2 + pick(19) * 0.12),
      yaw = (pick(20) - 0.5) * 0.35;
    if (pick(21) > 0.2 && !taken) {
      for (const k of [0, 1])
        s.shape(
          shapes.shorts
            .clone()
            .scale(1 - k * 0.1, 0.9, 1 - k * 0.08)
            .rotateY(yaw + k * 0.05)
            .translate(x, seat + k * 0.021, 0.42),
          "fabric",
          secondary,
          0,
        );
      for (const e of [-1, 1])
        s.shape(
          shapes.sock
            .clone()
            .rotateY(yaw + e * 0.2)
            .translate(x + e * 0.062, seat + 0.043, 0.43),
          "fabric",
          primary,
          0,
        );
    }
    if (pick(22) > 0.55) {
      const hook = pick(23) > 0.5 ? 0.43 : -0.43;
      for (const face of towel(0.29, 0.5, pick(24), fine)) {
        s.shape(face.translate(hook, 1.665, 0.07), "fabric", pick(25) > 0.4 ? 0xd8d6cd : secondary, 0);
        creased(face);
      }
    }
    // Hanger
    use("steel");
    pipe([0, rail - 0.028, 0.3], [0, rail - 0.14, 0.3], 0.0024, 0xb9bfc2);
    s.near(() => {
      const hook = new T.TorusGeometry(0.0175, 0.0024, 6, 14, Math.PI * 1.35);
      hook.rotateY(Math.PI / 2).translate(0, rail - 0.0071, 0.3);
      s.shape(hook, "steel", 0xb9bfc2, 0);
    });
    use("paint");
    b(0, rail - 0.128, 0.3, 0.1, 0.018, 0.012, 0x16181a);
  });
}

function bottle(s: Structure, x: number, y: number, z: number, colour: T.ColorRepresentation) {
  const round = s.palette.near > 0 ? 16 : 7;
  const turn = (profile: [number, number][]) => {
    const geometry = new T.LatheGeometry(
      profile.map(([r, h]) => new T.Vector2(r, h)),
      round,
    );
    (geometry.attributes.uv as T.BufferAttribute).applyMatrix3(new T.Matrix3().makeScale(0.22, 0.2));
    return geometry.translate(x, y, z);
  };
  s.shape(
    turn([
      [0.001, 0],
      [0.034, 0.002],
      [0.036, 0.01],
      [0.036, 0.075],
      [0.032, 0.09],
      [0.036, 0.105],
      [0.036, 0.15],
      [0.027, 0.172],
    ]),
    "paint",
    0xe4e8ea,
    0,
  );
  s.shape(
    turn([
      [0.029, 0.168],
      [0.029, 0.184],
      [0.012, 0.19],
      [0.009, 0.207],
      [0.001, 0.209],
    ]),
    "paint",
    colour,
    0,
  );
}

/**
 * All shirts and number plates in one draw, with the numbers in the cloth, and a plain copy of the shirts for the shadow maps.
 * `number` 1 is the first cell of the letters. Whoever has `taken` his place wears his shirt.
 */
export function shirts(
  palette: Palette,
  material: T.Material,
  stands: ReturnType<typeof places>,
  { primary, secondary }: Pick<Plan, "primary" | "secondary">,
  style: Style,
  taken?: ReadonlySet<number>,
) {
  const fine = palette.near > 0,
    parts: T.BufferGeometry[] = [],
    plain: T.BufferGeometry[] = [];
  const dark = new T.Color(primary).multiplyScalar(0.2);
  // Three ways to hang are enough. Each also gets a tilt of its own.
  const models = [0.13, 0.47, 0.81].map((k) => [shirt(k, fine), shirt(k, false)]);
  // The weave of a shirt is finer than that of a towel.
  const finer = new T.Matrix3().makeScale(2.4, 2.4);
  for (const [{ cloth, trim }] of models)
    for (const { attributes } of [...cloth, ...trim]) (attributes.uv as T.BufferAttribute).applyMatrix3(finer);
  const size = 0.47;
  for (const { number, x, z, yaw } of stands) {
    const [model, shade] = models[(number * 7) % 3],
      tilt = (luck(number, 30) - 0.5) * 0.14,
      place = new T.Matrix4()
        .makeRotationY(yaw)
        .setPosition(x, 0, z)
        .multiply(new T.Matrix4().makeRotationY(tilt).setPosition((luck(number, 31) - 0.5) * 0.06, rail - 0.115, 0.3));
    const add = (geometry: T.BufferGeometry, colour: T.ColorRepresentation, printed = false) => {
      const own = creased(coat(geometry.clone(), "fabric", colour)),
        { position } = own.attributes,
        cell = new Float32Array(position.count * 3).fill(-9);
      if (printed)
        for (let i = 0; i < position.count; i++)
          cell.set([position.getX(i) / size + 0.5, (position.getY(i) + 0.29) / size + 0.5, number - 1], i * 3);
      own.setAttribute("print", new T.BufferAttribute(cell, 3));
      parts.push(own.applyMatrix4(place));
    };
    if (!taken?.has(number)) {
      model.cloth.forEach((geometry, i) => add(geometry, primary, !i));
      model.trim.forEach((geometry) => add(geometry, secondary));
      add(model.inside, dark);
      plain.push(...shade.cloth.map((geometry) => geometry.clone().applyMatrix4(place)));
    }
    if (style.level >= 3) {
      const plate = coat(new T.PlaneGeometry(0.17, 0.085), "paint", primary),
        cell = new Float32Array(12);
      for (let i = 0; i < 4; i++) {
        const { position } = plate.attributes;
        cell.set([position.getX(i) / 0.12 + 0.5, position.getY(i) / 0.12 + 0.5, number - 1], i * 3);
      }
      plate.setAttribute("print", new T.BufferAttribute(cell, 3));
      parts.push(plate.translate(0, 2.52, deep + 0.0015).applyMatrix4(new T.Matrix4().makeRotationY(yaw).setPosition(x, 0, z)));
    }
  }
  // Below level 3 there are no plates, so a full room can leave nothing to draw.
  const merged = (list: T.BufferGeometry[]) => (list.length ? mergeGeometries(list) : new T.BufferGeometry());
  const all = new T.Mesh(merged(parts), material),
    shade = new T.Mesh(merged(plain));
  for (const geometry of [...parts, ...plain, ...models.flat().flatMap((m) => [...m.cloth, ...m.trim, m.inside])]) geometry.dispose();
  return { all, shade };
}
