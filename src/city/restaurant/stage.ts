import * as T from "three";
import { Structure, type Point } from "../../facilities/estate/architecture";
import type { EstateBudget } from "../../facilities/estate/budget";
import { contact } from "../../facilities/estate/dressingRoom";
import type { Palette } from "../../facilities/estate/materials";
import { casts, roomLight, type Glow } from "../../facilities/estate/roomLight";
import { Parts } from "../../talk/press3d/props";
import type { Look } from "./look";
import { cloth, courtyard, flames, lettering, menuBoard, PRINTS, prints, roadway, STREET, street, tiling } from "./pictures";
import { BENCH, BOOTH, COUNTER, facing, luckOf, PIER, place, SEAT, stretches, TOP, tops, type Feature, type Plan, type Seat, type Table, type Wall } from "./plan";
import { bottle, BOTTLES, centre, chair, cover, goblet, trestle } from "./things";

// The restaurant itself, for one floor plan and one set of colours: walls with
// windows to the street, the bar or the open kitchen, benches, tables, lamps
// and pictures, and the light of the hour.

const { PI, min, max, abs, sin, cos, sqrt, floor, round } = Math;
const tone = (colour: T.ColorRepresentation, power = 1) => new T.Color(colour).multiplyScalar(power);

/** What the hour and the guests change. */
export interface Evening {
  name: string;
  night: boolean;
  /** Something burns in the fireplace. */
  fire: boolean;
  /** Seats that somebody sits on. Their plates and glasses are drawn with them. */
  taken: ReadonlySet<Seat>;
}

/** How thick a wall is. */
const thick = { british: 0.24, mediterranean: 0.36 };
/** Along a wall as somebody sees it who looks at it. */
const along: Record<Wall, number> = { n: 1, e: 1, s: -1, w: -1 };
const DOOR = { width: 1, high: 2.25 };

function outline<P extends T.Path>(path: P, c: number, width: number, low: number, high: number, arch: boolean) {
  const r = width / 2,
    rise = arch ? min(r, 0.66) : 0;
  path.moveTo(c - r, low);
  path.lineTo(c + r, low);
  path.lineTo(c + r, high - rise);
  if (arch) path.absellipse(c, high - rise, r, rise, 0, PI, false);
  else path.lineTo(c - r, high);
  path.lineTo(c - r, low);
  return path;
}

function furnish(plan: Plan, look: Look, { name, night, fire, taken }: Evening, palette: Palette, things: T.Material) {
  const { w: W, d: D, h: H, town, holes, features, piers, door } = plan,
    british = town === "british",
    wall_ = thick[town];
  const nothing = new T.DataTexture(new Uint8Array(4), 1, 1),
    power = { value: new T.Vector3(0, 0, 1) };
  nothing.needsUpdate = true;
  const s = new Structure({ ...palette, ...palette.indoors({ coatRooms: power, printMap: { value: nothing }, printTone: { value: tone(0xffffff) } }) }, 0.02);
  const { box: b, use, pipe } = s,
    scene = new T.Scene(),
    luck = luckOf(look.seed, 8),
    p = new Parts(),
    maps: T.Texture[] = [nothing],
    lamps: Glow[] = [],
    feet: Parameters<typeof contact>[0] = [],
    moving: ((time: number) => void)[] = [];

  // ---------------------------------------------------------- helpers
  /** Builds in the space of a wall: x to the right for somebody who looks at it, z into the room. */
  const on = (wall: Wall, c: number, build: () => void) => s.turned(...place([W, D], wall, c, 0), facing[wall], build);
  /** The same for small things, which share one shape. */
  const set = (wall: Wall, c: number, build: (own: Parts) => void) => {
    const own = new Parts();
    build(own);
    const [x, z] = place([W, D], wall, c, 0);
    p.merge(own, [x, 0, z], facing[wall]);
  };
  const world = (wall: Wall, c: number, [x, y, z]: Point) => {
    const [u, v] = place([W, D], wall, c, 0),
      a = facing[wall];
    return new T.Vector3(u + x * cos(a) + z * sin(a), y, v - x * sin(a) + z * cos(a));
  };
  const show = (map: T.Texture | null, geometry: T.BufferGeometry, options: T.MeshStandardMaterialParameters = {}) => {
    if (map) maps.push(map);
    const mesh = new T.Mesh(geometry, new T.MeshStandardMaterial({ map, roughness: 0.65, metalness: 0, ...options }));
    s.root.add(mesh);
    return mesh;
  };
  const hang = (wall: Wall, c: number, geometry: T.BufferGeometry) => {
    const [x, z] = place([W, D], wall, c, 0);
    return geometry.rotateY(facing[wall]).translate(x, 0, z);
  };
  const glow = (at: T.Vector3, way: [number, number, number], area: number, colour: number, strength: number) => strength > 0 && lamps.push({ at, way: new T.Vector3(...way).normalize(), area, tone: tone(colour, strength) });
  /** Into the room from a wall. */
  const inward = (wall: Wall, up = 0): [number, number, number] => [sin(facing[wall]), up, cos(facing[wall])];
  /** Lamps burn by day too, but nobody notices them much. */
  const burning = night ? 1 : british ? 0.62 : 0.4;
  const shape = (geometry: T.BufferGeometry, surface: Parameters<typeof s.shape>[1], colour: T.ColorRepresentation, wear?: number) => s.shape(geometry, surface, colour, wear);

  // ---------------------------------------------------------- floor, walls and ceiling
  const top = H + 0.12;
  s.noShadow(() => {
    if (british) {
      use("timber");
      const board = 0.14;
      for (let i = 0; i * board < 2 * W; i++) {
        const x = -W + (i + 0.5) * board,
          shift = ((i * 0.618) % 1) * 2.4;
        for (let z = -D - shift; z < D; z += 2.4) {
          const [z0, z1] = [max(-D, z), min(D, z + 2.4)];
          if (z1 - z0 > 0.02) b(x, -0.05, (z0 + z1) / 2, board - 0.003, 0.1, z1 - z0 - 0.003, tone(look.floor[(i * 7 + round(z)) % 3 < 0 ? 0 : abs(i * 7 + round(z)) % 3], 0.88 + 0.24 * abs(sin(i * 12.9 + z * 7.7))));
        }
      }
    } else {
      use("concrete");
      const size = 0.33;
      for (let i = 0; i * size < 2 * W; i++)
        for (let j = 0; j * size < 2 * D; j++) {
          const [x0, z0] = [-W + i * size, -D + j * size],
            [x1, z1] = [min(W, x0 + size), min(D, z0 + size)];
          if (x1 - x0 < 0.03 || z1 - z0 < 0.03) continue;
          b((x0 + x1) / 2, -0.05, (z0 + z1) / 2, x1 - x0 - 0.007, 0.1, z1 - z0 - 0.007, tone(look.floor[(i * 5 + j * 3) % look.floor.length], 0.88 + 0.22 * abs(sin(i * 31.7 + j * 17.3))));
        }
    }
    use("paint");
    b(0, -0.07, 0, 2 * W + 0.4, 0.1, 2 * D + 0.4, british ? 0x2c241d : 0x8a7357);
  });
  // It keeps the sun out.
  use("paint");
  b(0, H + 0.06, 0, 2 * W + 0.5, 0.12, 2 * D + 0.5, look.ceiling);
  const bareWall = look.bare === null ? null : (features.find((f) => f.kind === "bench" || f.kind === "booths")?.wall ?? "n");
  for (const wall of ["n", "e", "s", "w"] as const) {
    const half = (wall === "n" || wall === "s" ? W : D) + wall_,
      side = along[wall],
      form = new T.Shape();
    form.moveTo(-half, -0.1);
    if (wall === "s") {
      const c = side * door,
        r = DOOR.width / 2;
      form.lineTo(c - r, -0.1);
      if (british) form.lineTo(c - r, DOOR.high).lineTo(c + r, DOOR.high);
      else form.lineTo(c - r, DOOR.high - 0.3).absellipse(c, DOOR.high - 0.3, r, 0.42, PI, 0, true);
      form.lineTo(c + r, -0.1);
    }
    form.lineTo(half, -0.1).lineTo(half, top).lineTo(-half, top).lineTo(-half, -0.1);
    for (const h of holes) if (h.wall === wall) form.holes.push(outline(new T.Path(), side * h.c, h.width, h.low, h.high, h.arch));
    const bare = wall === bareWall;
    on(wall, 0, () => shape(new T.ExtrudeGeometry(form, { depth: wall_, bevelEnabled: false, curveSegments: 24 }).translate(0, 0, -wall_), bare ? "brick" : british ? "paint" : "render", bare ? look.bare! : look.wall, 0));
  }

  /** Free stretches at the foot of a wall with the height that a strip there can have. */
  const strips = (wall: Wall, high: number): [number, number, number][] => {
    const half = wall === "n" || wall === "s" ? W : D;
    const stops = [
      ...holes.filter((h) => h.wall === wall && h.low < high + 0.05).map((h) => ({ from: h.c - h.width / 2, to: h.c + h.width / 2, high: h.low - 0.03 })),
      ...features.filter((f) => f.wall === wall && ["hearth", "service", "bar", "kitchen", "dresser"].includes(f.kind)).map((f) => ({ from: f.c - f.width / 2, to: f.c + f.width / 2, high: 0 })),
      ...(wall === "s" ? [{ from: door - DOOR.width / 2 - 0.1, to: door + DOOR.width / 2 + 0.1, high: 0 }] : []),
    ].sort((u, v) => u.from - v.from);
    const out: [number, number, number][] = [];
    let at = -half;
    for (const stop of [...stops, { from: half, to: half, high: 0 }]) {
      if (stop.from - at > 0.05) out.push([at, stop.from, high]);
      if (stop.high > 0.3) out.push([stop.from, stop.to, stop.high]);
      at = max(at, stop.to);
    }
    return out;
  };
  /** Panels of painted wood from -half to half, in the space of a wall. */
  const panels = (half: number, high: number, z: number, colour: number) => {
    const n = max(1, round((2 * half) / 0.58)),
      wide = (2 * half) / n;
    use("paint");
    b(0, high / 2, z + 0.008, 2 * half, high, 0.016, colour);
    for (let i = 0; i < n; i++) {
      const x = -half + (i + 0.5) * wide;
      if (wide > 0.24) {
        b(x, high / 2 + 0.03, z + 0.019, wide - 0.15, high - 0.3, 0.012, tone(colour, 1.14));
        b(x, high / 2 + 0.03, z + 0.0265, wide - 0.22, high - 0.37, 0.01, tone(colour, 1.02));
      }
    }
    b(0, 0.07, z + 0.022, 2 * half, 0.14, 0.03, tone(colour, 0.92));
    b(0, high - 0.02, z + 0.026, 2 * half, 0.04, 0.05, tone(colour, 1.1));
  };
  const tiled: T.BufferGeometry[] = [];
  /** Patterned tiles from -half to half. */
  const tiles = (wall: Wall, c: number, half: number, low: number, high: number, z: number) => {
    const size = 0.17,
      rows = max(1, round((high - low) / size)),
      columns = max(1, round((2 * half) / size)),
      g = new T.PlaneGeometry(2 * half, high - low).translate(0, (low + high) / 2, z);
    const uv = g.attributes.uv as T.BufferAttribute;
    for (let i = 0; i < uv.count; i++) uv.setXY(i, uv.getX(i) * columns, uv.getY(i) * rows);
    tiled.push(hang(wall, c, g));
  };
  const painted = !british && (look.seed >> 3) % 2 === 1,
    dado = british ? 1.12 : painted ? 1.2 : 1.02;
  for (const wall of ["n", "e", "s", "w"] as const)
    for (const [from, to, high] of strips(wall, dado)) {
      const [c, half] = [(from + to) / 2, (to - from) / 2];
      if (british) s.noShadow(() => on(wall, c, () => panels(half, high, 0, look.low)));
      else if (painted)
        s.noShadow(() =>
          on(wall, c, () => {
            use("render");
            b(0, high / 2, 0.006, 2 * half, high, 0.012, look.low);
            use("paint");
            b(0, high + 0.012, 0.01, 2 * half, 0.024, 0.02, look.accent);
          }),
        );
      else {
        tiles(wall, c, half, 0.1, high, 0.008);
        s.noShadow(() =>
          on(wall, c, () => {
            use("paint");
            b(0, 0.05, 0.008, 2 * half, 0.1, 0.016, look.accent);
            b(0, high + 0.014, 0.01, 2 * half, 0.03, 0.022, look.accent);
          }),
        );
      }
    }
  // Under the ceiling
  s.noShadow(() => {
    if (british) {
      use("paint");
      for (const wall of ["n", "e", "s", "w"] as const) {
        const half = wall === "n" || wall === "s" ? W : D;
        on(wall, 0, () => {
          b(0, H - 0.06, 0.05, 2 * half, 0.12, 0.1, look.ceiling);
          b(0, H - 0.14, 0.022, 2 * half, 0.05, 0.044, look.ceiling);
          if (wall !== bareWall) b(0, 2.52, 0.012, 2 * half, 0.045, 0.024, look.ceiling);
        });
      }
      if (plan.name === "hearth") {
        use("timber");
        for (let z = -D + 0.85; z < D - 0.3; z += 1.3) b(0, H - 0.07, z, 2 * W, 0.18, 0.15, look.wood);
      }
    } else {
      // Beams of old wood, from wall to wall
      use("timber");
      const step = plan.name === "patio" ? 0.82 : 0.66;
      for (let z = -D + 0.3; z < D; z += step) b(0, H - 0.05, z, 2 * W, 0.15, 0.11, plan.name === "patio" ? tone(0xd9d0ba, 0.95) : tone(look.wood, 0.9 + 0.2 * abs(sin(z * 7))));
    }
  });

  // ---------------------------------------------------------- windows and doors
  const frame = british ? (luck() < 0.5 ? look.low : 0x24282b) : look.frame === look.accent ? look.accent : look.wood;
  const open = new Set<Wall>();
  for (const h of holes) {
    const { wall, c, width, low, high, arch } = h;
    open.add(wall);
    s.noShadow(() =>
      on(wall, c, () => {
        const ring = outline(new T.Shape(), 0, width, low, high, arch);
        ring.holes.push(outline(new T.Path(), 0, width - 0.11, low + 0.055, high - 0.055, arch));
        const back = -wall_ * 0.62;
        shape(new T.ExtrudeGeometry(ring, { depth: 0.06, bevelEnabled: false, curveSegments: 20 }).translate(0, 0, back - 0.03), "paint", frame, 0);
        const r = width / 2,
          rise = arch ? min(r, 0.66) : 0,
          roof = (x: number) => high - rise + rise * sqrt(max(0, 1 - (x / r) ** 2));
        const n = low < 0.1 ? 2 : max(2, round(width / (british ? 0.95 : 0.6)));
        use("paint");
        for (let i = 1; i < n; i++) {
          const x = -r + (i * width) / n;
          b(x, (low + roof(x)) / 2, back, low < 0.1 ? 0.1 : 0.045, roof(x) - low, 0.05, frame);
        }
        const bars = british ? [low + (high - low) * 0.72] : low < 0.1 ? [0.32, 1.0, 1.72] : [low + (high - low) * 0.36, low + (high - low) * 0.7];
        for (const y of bars) b(0, y, back, width - 0.05, british ? 0.06 : 0.035, 0.045, frame);
        if (british) for (let i = 0; i < n * 2; i++) b(-r + ((i + 0.5) * width) / (n * 2), (bars[0] + high) / 2, back, 0.022, high - bars[0], 0.03, frame);
        if (low > 0.1) {
          use(british ? "timber" : "tile");
          b(0, low - 0.012, -wall_ / 2 + 0.05, width + (british ? 0.1 : 0), 0.036, wall_ + 0.08, british ? look.wood : look.accent);
        }
      }),
    );
    // What comes in
    const [nx, ny] = [width > 3 ? 4 : 2, 2],
      tall = (high - low) / ny;
    for (let i = 0; i < nx; i++)
      for (let j = 0; j < ny; j++) {
        const at = world(wall, c, [((i + 0.5) / nx - 0.5) * width, low + (j + 0.5) * tall, 0.03]),
          area = (width / nx) * tall * (arch && j ? 0.85 : 1);
        if (night) glow(at, inward(wall, j ? -0.2 : 0.1), area, j ? 0x3f5f9a : 0xffc27a, j ? 0.05 : 0.035);
        else glow(at, inward(wall, j ? -0.3 : 0.12), area, british ? (j ? 0xe6ebf0 : 0xdcdbd2) : j ? 0xd3e4ff : 0xffe9c6, (british ? 7.5 : 6.5) * (j ? 1 : 0.72));
      }
    if (british && wall === "s" && look.seed % 2) {
      // Curtains on both sides
      for (const e of [-1, 1]) {
        const wide = 0.34,
          u = e * (width / 2 + 0.02);
        const g = new T.PlaneGeometry(wide, high - 0.1, 28, 6),
          { position } = g.attributes;
        for (let i = 0; i < position.count; i++) position.setZ(i, 0.1 + 0.03 * sin(position.getX(i) * 72 + look.seed) * (0.7 + 0.3 * sin(position.getY(i) * 3)));
        g.computeVertexNormals();
        g.translate(u, high / 2 + 0.12, 0);
        on(wall, c, () => shape(g, "fabric", tone(look.bench, 1.05), 0));
      }
      s.noShadow(() =>
        on(wall, c, () => {
          use("steel");
          pipe([-width / 2 - 0.3, high + 0.1, 0.1], [width / 2 + 0.3, high + 0.1, 0.1], 0.013, 0xb08a45);
        }),
      );
    }
  }
  // The entrance
  on("s", door, () => {
    const back = -wall_ * 0.62,
      [wide, tall] = [DOOR.width, british ? DOOR.high : DOOR.high - 0.05];
    use("paint");
    for (const e of [-1, 1]) {
      b(e * (wide / 2 - 0.03), tall / 2, back, 0.06, tall, 0.1, frame);
      b(e * (wide / 2 - 0.115), 1.05, back + 0.01, 0.11, 2, 0.045, tone(frame, 1.08));
    }
    b(0, 0.24, back + 0.01, wide - 0.12, 0.44, 0.045, tone(frame, 1.08));
    b(0, 0.24, back + 0.036, wide - 0.38, 0.28, 0.012, tone(frame, 1.25));
    b(0, 2.0, back + 0.01, wide - 0.12, 0.12, 0.045, tone(frame, 1.08));
    b(0, british ? 2.21 : 2.3, back, wide, british ? 0.08 : 0.1, 0.1, frame);
    for (const y of [0.95, 1.45]) b(0, y, back + 0.01, wide - 0.3, 0.026, 0.03, frame);
    b(0, 1.2, back + 0.01, 0.026, 1.56, 0.03, frame);
    use("steel");
    pipe([0.36, 0.95, back + 0.07], [0.36, 1.25, back + 0.07], 0.011, 0xb08a45);
    if (british) {
      use("paint");
      for (const e of [-1, 1]) b(e * (wide / 2 + 0.05), DOOR.high / 2 + 0.03, 0.012, 0.1, DOOR.high + 0.06, 0.03, look.low);
      b(0, DOOR.high + 0.08, 0.016, wide + 0.26, 0.12, 0.04, look.low);
    }
    use("rubber");
    s.noShadow(() => b(0, 0.006, 0.62, 1.05, 0.012, 0.66, british ? 0x3a342c : 0x6d5638));
  });
  if (!night) glow(world("s", door, [0, 1.35, 0.03]), inward("s", 0), 0.9, british ? 0xdde3e8 : 0xe6e6e0, 2);

  // ---------------------------------------------------------- outside
  const facade = (map: T.Texture, wall: Wall, out: number) => {
    maps.push(map);
    // The same houses again on both sides: from a seat near the window you look far along the street.
    map.wrapS = T.RepeatWrapping;
    map.repeat.set(3, 1);
    map.offset.set(-1, 0);
    const g = new T.PlaneGeometry(STREET.wide * 3, STREET.tall).translate(0, STREET.tall / 2 - 0.12, -out);
    s.root.add(new T.Mesh(hang(wall, 0, g), new T.MeshBasicMaterial({ map, color: tone(0xffffff, night ? 0.95 : british ? 1.15 : 1.45) })));
  };
  const land = roadway(town, night);
  maps.push(land);
  land.wrapS = T.RepeatWrapping;
  land.repeat.set(36, 1);
  for (const [i, wall] of [...open].entries()) {
    const yard = plan.name === "patio" && wall !== "s",
      out = yard ? 6.5 : 9.5;
    facade(yard ? courtyard(look, night) : street(town, look.seed + (wall === "s" ? 0 : 5), night), wall, out);
    const g = new T.PlaneGeometry(STREET.wide * 3, out).rotateX(-PI / 2).translate(0, -0.13 - i * 0.01, -out / 2 - wall_);
    s.root.add(new T.Mesh(hang(wall, 0, g), new T.MeshBasicMaterial({ map: land, color: tone(0xffffff, night ? 0.8 : british ? 0.95 : 1.35) })));
  }
  const shopfront = holes.filter((h) => h.wall === "s").sort((u, v) => v.width - u.width)[0];
  if (shopfront) {
    const ink = lettering(name, night ? "#b99a58" : british ? "#e8cf93" : "#f3ead4"),
      wide = min(shopfront.width * 0.72, 2.6);
    maps.push(ink);
    const g = new T.PlaneGeometry(wide, wide * 0.156).rotateY(PI).translate(0, shopfront.low + (shopfront.high - shopfront.low) * 0.58, -wall_ * 0.62 - 0.04);
    s.root.add(new T.Mesh(hang("s", shopfront.c, g), new T.MeshBasicMaterial({ map: ink, transparent: true, side: T.BackSide, depthWrite: false })));
  }

  // ---------------------------------------------------------- pieces
  const brass = 0xb58d47,
    marble = 0xd6d2c8;
  /** Bottles side by side on a shelf. */
  const row = (own: Parts, from: number, to: number, y: number, z: number) => {
    for (let x = from + 0.05; x < to - 0.03; x += 0.082 + 0.03 * luck()) {
      if (luck() < 0.08) continue;
      const k = floor(luck() * BOTTLES.length);
      bottle(own, [x, y, z + 0.02 * (luck() - 0.5)], BOTTLES[k], luck() < 0.85 ? [0xe6dcc2, 0xc9b37a, 0x8a2f2a, 0x2c3a4a, 0xd8d2c2][floor(luck() * 5)] : null, 0.86 + 0.16 * luck());
    }
  };
  const glasses = (own: Parts, from: number, to: number, y: number, z: number) => {
    for (let x = from + 0.06; x < to - 0.04; x += 0.092) for (const e of [0, 1]) goblet(own, [x, y, z - 0.06 + e * 0.1], 0.95);
  };
  /** Front and top of a counter. Its front is at `z`. */
  const counter = (wall: Wall, c: number, half: number, z: number) => {
    const { deep, height } = COUNTER;
    on(wall, c, () => {
      use("paint");
      b(0, height / 2 - 0.02, z - deep / 2 - 0.01, 2 * half, height - 0.04, deep - 0.02, british ? tone(look.low, 0.9) : look.wall);
      if (british) {
        panels(half, height - 0.05, z - 0.02, look.low);
        use("timber");
        b(0, height - 0.01, z - deep / 2 + 0.02, 2 * half + 0.08, 0.05, deep + 0.1, look.wood);
        use("steel");
        pipe([-half, 0.17, z + 0.16], [half, 0.17, z + 0.16], 0.018, brass);
        for (let x = -half + 0.2; x <= half - 0.15; x += 0.95) pipe([x, 0.17, z + 0.16], [x, 0.2, z], 0.011, brass);
      } else {
        use("concrete");
        b(0, height - 0.01, z - deep / 2 + 0.02, 2 * half + 0.08, 0.045, deep + 0.1, marble);
        use("paint");
        b(0, 0.05, z + 0.004, 2 * half, 0.1, 0.02, look.accent);
      }
    });
    if (!british) tiles(wall, c, half, 0.1, height - 0.04, z + 0.008);
  };
  const build: Record<Feature["kind"], (f: Feature) => void> = {
    bar({ wall, c, width, deep }) {
      const half = width / 2;
      counter(wall, c, half, deep);
      on(wall, c, () => {
        // Cupboards, shelves and a mirror behind them
        use(british ? "timber" : "paint");
        b(0, 0.45, 0.2, 2 * half, 0.9, 0.4, british ? look.wood : look.low);
        for (let i = 0, n = round(width / 0.5); i < n; i++) b(-half + ((i + 0.5) * width) / n, 0.46, 0.405, width / n - 0.03, 0.74, 0.014, british ? tone(look.wood, 1.2) : tone(look.low, 1.12));
        b(0, 0.915, 0.21, 2 * half + 0.02, 0.035, 0.44, british ? look.wood : marble);
        for (const y of [1.34, 1.72, 2.1]) b(0, y, 0.12, 2 * half, 0.026, 0.22, british ? look.wood : look.wood);
        for (const x of [-half, -half / 3, half / 3, half]) b(x, 1.64, 0.125, 0.05, 1.42, 0.23, look.wood);
        b(0, 2.4, 0.15, 2 * half + 0.12, 0.13, 0.3, look.wood);
        use("steel");
        s.noShadow(() => b(0, 1.62, 0.012, 2 * half, 1.34, 0.014, 0x9aa3a6));
        s.noShadow(() => s.lamp(0.5 * (night ? 1 : 0.6), 0, 2.325, 0.24, 2 * half - 0.1, 0.012, 0.03, 0xffcf8d));
      });
      for (let k = 0; k < 3; k++) glow(world(wall, c, [(k - 1) * (width / 3), 2.3, 0.3]), [0, -1, 0], 0.07, 0xffc988, 9 * (night ? 1 : 0.55));
      set(wall, c, (own) => {
        for (const y of [1.353, 1.733, 2.113]) for (const k of [-1, 0, 1]) (y > 2 && k === 0 ? glasses : row)(own, (k * 2 - 1) * (half / 3) + 0.03, (k * 2 + 1) * (half / 3) - 0.03, y, 0.13);
        const y = COUNTER.height + 0.016,
          z = deep - 0.26;
        if (british) {
          // Three pumps for the beer
          own.box([0.56, 0.05, 0.16], 0x2a211b, [-half * 0.25, y + 0.02, z], undefined, 0.4, 0.2);
          for (const k of [-1, 0, 1]) {
            own.turned([[0.024, 0], [0.032, 0.05], [0.018, 0.09], [0.02, 0.15], [0, 0.155]], brass, [-half * 0.25 + k * 0.18, y + 0.04, z], undefined, 0.25, 18);
            own.turned([[0.01, 0], [0.019, 0.1], [0.024, 0.2], [0.016, 0.28], [0, 0.29]], [0x1d2a3a, 0x7a2a22, 0x23402f][k + 1], [-half * 0.25 + k * 0.18, y + 0.18, z], undefined, 0.3, 16);
            own.box([0.085, 0.11, 0.008], [0xe2d3a4, 0xd9c9b0, 0xe9e2cc][k + 1], [-half * 0.25 + k * 0.18, y + 0.24, z + 0.032], undefined, 0.5, 0.2);
            own.add(new T.TubeGeometry(new T.CatmullRomCurve3([[0, 0.12, 0.01], [0, 0.11, 0.06], [0, 0.05, 0.075]].map(([u, v, q]) => new T.Vector3(u - half * 0.25 + k * 0.18, v + y, q + z))), 8, 0.007, 8), brass, undefined, undefined, 0.25);
          }
        } else {
          // Barrels lie behind the bar, and a bowl of lemons stands on it.
          own.turned([[0, 0], [0.07, 0], [0.16, 0.08], [0.155, 0.083], [0.07, 0.01], [0, 0.01]], look.accent, [-half * 0.3, y, z], undefined, 0.3, 28);
          for (let i = 0; i < 9; i++) own.add(new T.SphereGeometry(0.034, 12, 9).scale(1, 0.9, 1.25), 0xe6c43c, [-half * 0.3 + sin(i * 2.4) * (i < 6 ? 0.075 : 0.03), y + (i < 6 ? 0.055 : 0.1), z + cos(i * 2.4) * (i < 6 ? 0.075 : 0.03)], [0, i, 0], 0.45);
          for (const k of [0, 1]) {
            own.rod(0.022, 0.022, 0.3, silver_, [half * 0.1 + k * 0.1, y + 0.15, z], undefined, 0.25, 14);
            own.add(new T.TorusGeometry(0.03, 0.009, 8, 16, PI), silver_, [half * 0.1 + k * 0.1, y + 0.3, z + 0.03], [0, PI / 2, 0], 0.25);
          }
        }
        // The till, a stack of napkins and a tray
        own.box([0.3, 0.2, 0.24], 0x24272a, [half - 0.34, y + 0.1, z - 0.06], undefined, 0.4, 0.1);
        own.box([0.28, 0.19, 0.012], 0x0e1216, [half - 0.34, y + 0.3, z - 0.12], [-0.25, 0, 0], 0.15, 0.1);
        own.rod(0.17, 0.17, 0.012, british ? 0x2b2420 : 0x8a5f38, [half * 0.42, y + 0.008, z + 0.02], undefined, 0.4, 36);
        for (const [u, v] of [[0.05, 0.03], [-0.06, 0.04], [0, -0.07]]) goblet(own, [half * 0.42 + u, y + 0.014, z + 0.02 + v]);
        for (let i = 0; i < 2; i++) bottle(own, [-half + 0.3 + i * 0.1, y, z - 0.03 * i], BOTTLES[i * 2], 0xe6dcc2);
      });
    },
    kitchen({ wall, c, width, deep }) {
      const half = width / 2;
      counter(wall, c, half, deep);
      // White tiles behind the cook
      s.noShadow(() =>
        on(wall, c, () => {
          use("tile");
          const size = 0.2;
          for (let i = 0; i < round(width / size); i++) for (let j = 0; j < 11; j++) b(-half + ((i + 0.5) * width) / round(width / size), (j + 0.5) * size, 0.01, width / round(width / size) - 0.005, size - 0.005, 0.02, tone(0xe6e1d2, 0.93 + 0.1 * abs(sin(i * 5.1 + j * 9.7))));
        }),
      );
      // The oven is a dome of plaster with an arch for the bread.
      const oven = -half + 0.95,
        r = 0.82;
      on(wall, c, () => {
        use("render");
        b(oven, 0.45, 0.42, 1.72, 0.9, 0.84, look.wall);
        const dome = new T.SphereGeometry(r, 34, 16, 0, PI * 2, 0, PI / 2).scale(1, 1.02, 0.62).translate(oven, 0.9, 0.3);
        shape(dome, "render", tone(look.wall, 1.02), 0);
        b(oven, 2.1, 0.2, 0.42, 1.2, 0.36, look.wall);
        const mouth = new T.Shape();
        mouth.moveTo(-0.42, 0.9).lineTo(0.42, 0.9).lineTo(0.42, 1.2).absellipse(0, 1.2, 0.42, 0.32, 0, PI, false);
        mouth.lineTo(-0.42, 0.9);
        mouth.holes.push(outline(new T.Path(), 0, 0.58, 0.905, 1.42, true));
        shape(new T.ExtrudeGeometry(mouth, { depth: 0.3, bevelEnabled: false, curveSegments: 20 }).translate(oven, 0, 0.56), "brick", 0xa9623e, 0);
        use("paint");
        b(oven, 1.16, 0.58, 0.56, 0.52, 0.02, 0x120c08);
        use("concrete");
        b(oven, 0.915, 0.62, 1.76, 0.04, 0.54, marble);
      });
      burns(wall, c, [oven, 0.935, 0.7], 0.46, 0.3);
      glow(world(wall, c, [oven, 1.12, 0.92]), inward(wall, 0.1), 0.16, 0xff8a3a, 6);
      on(wall, c, () => {
        // The stove, shelves with plates, and pans on a rail
        const from = oven + 0.95,
          mid = (from + half) / 2,
          long = half - from;
        use("steel");
        b(mid, 0.45, 0.33, long, 0.88, 0.62, 0x9fa5a8);
        b(mid, 0.9, 0.33, long + 0.02, 0.03, 0.66, 0xb6bbbd);
        for (let i = 0; i < floor(long / 0.55); i++) b(from + 0.28 + i * 0.55, 0.48, 0.645, 0.5, 0.62, 0.014, i % 2 ? 0x17191b : 0x8f9698);
        pipe([from, 1.92, 0.3], [half, 1.92, 0.3], 0.01, 0x2a2a2a);
        use("timber");
        for (const y of [1.45, 2.2]) b(mid, y, 0.15, long - 0.1, 0.035, 0.27, look.wood);
      });
      const warm = 0xffcf96;
      for (let k = 0; k < 3; k++) glow(world(wall, c, [-half + ((k + 0.5) * width) / 3, 2.42, 0.78]), [0, -1, 0], 0.16, warm, 13 * (night ? 1 : 0.6));
      s.noShadow(() => on(wall, c, () => s.lamp(0.85, 0, 2.44, 0.78, width - 0.5, 0.02, 0.06, 0xffdcae)));
      on(wall, c, () => {
        // A beam with herbs, garlic and peppers in front of the lamp
        use("timber");
        b(0, 2.5, deep - 0.3, width, 0.16, 0.14, look.wood);
        for (const e of [-1, 1]) {
          b(e * (half - 0.07), (COUNTER.height + 2.42) / 2, deep - 0.3, 0.12, 2.42 - COUNTER.height, 0.12, look.wood);
          b(e * (half - 0.07), (2.58 + H) / 2, deep - 0.3, 0.12, H - 2.58, 0.12, look.wood);
        }
      });
      set(wall, c, (own) => {
        const from = oven + 0.95,
          y = COUNTER.height + 0.014;
        for (let x = from + 0.2, k = 0; x < half - 0.1; x += 0.24, k++) {
          const size = 0.075 + 0.03 * ((k * 7) % 3);
          own.rod(size, size * 0.92, 0.05 + 0.02 * (k % 2), k % 3 ? 0xb4683a : 0x3a3d40, [x, 1.76, 0.3], [PI / 2, 0, 0], 0.28, 22);
          own.box([0.014, 0.16, 0.006], 0x2a2a2a, [x, 1.86, 0.3], undefined, 0.5, 0);
        }
        for (let x = from + 0.25; x < half - 0.15; x += 0.3) {
          for (let i = 0; i < 9; i++) own.turned([[0, 0], [0.06, 0], [0.11, 0.013], [0.11, 0.016], [0, 0.006]], 0xe9e6dc, [x, 1.47 + i * 0.009, 0.15], undefined, 0.25, 20);
          own.turned([[0, 0], [0.05, 0], [0.055, 0.02], [0.055, 0.15], [0.045, 0.16], [0.045, 0.19], [0, 0.19]], [0xb06a45, look.accent, 0xd9c9a0][floor(x * 9) % 3 < 0 ? 0 : floor(abs(x) * 9) % 3], [x, 2.22, 0.15], undefined, 0.5, 18);
        }
        for (const [u, r_, tall] of [[0.35, 0.13, 0.18], [0.85, 0.11, 0.13]]) if (from + u < half - 0.15) own.rod(r_, r_, tall, 0xa9aeb0, [from + u, 0.915 + tall / 2, 0.32], undefined, 0.25, 28);
        for (let x = -half + 0.25, k = 0; x < half - 0.1; x += 0.31, k++) {
          if (k % 3 === 2) {
            for (let i = 0; i < 9; i++) own.add(new T.SphereGeometry(0.021, 8, 6), 0xe8e0cf, [x + 0.02 * sin(i * 2), 2.36 - i * 0.032, deep - 0.3 + 0.02 * cos(i * 2)], undefined, 0.6);
          } else if (k % 3 === 1) for (let i = 0; i < 14; i++) own.add(new T.ConeGeometry(0.013, 0.085, 6).rotateX(PI), 0xa8261c, [x + 0.03 * sin(i * 2.4), 2.34 - i * 0.02, deep - 0.3 + 0.03 * cos(i * 2.4)], [0.5, i * 2.4, 0], 0.35);
          else for (let i = 0; i < 22; i++) own.add(new T.OctahedronGeometry(0.02).scale(0.5, 1.5, 0.18), [0x5f7a3d, 0x788a52][i % 2], [x + 0.045 * sin(i * 2.4), 2.38 - 0.012 * i, deep - 0.3 + 0.045 * cos(i * 2.4)], [0.5, i * 2.4, 0], 0.7);
        }
        // On the counter: lemons, bread and oil
        const z = deep - 0.28;
        own.turned([[0, 0], [0.07, 0], [0.17, 0.08], [0.165, 0.083], [0.07, 0.01], [0, 0.01]], look.accent, [-half * 0.1, y, z], undefined, 0.3, 28);
        for (let i = 0; i < 10; i++) own.add(new T.SphereGeometry(0.034, 12, 9).scale(1, 0.9, 1.25), 0xe6c43c, [-half * 0.1 + sin(i * 2.4) * (i < 7 ? 0.085 : 0.03), y + (i < 7 ? 0.055 : 0.1), z + cos(i * 2.4) * (i < 7 ? 0.085 : 0.03)], [0, i, 0], 0.45);
        own.box([0.5, 0.05, 0.3], 0x9a6b40, [half * 0.5, y + 0.025, z], undefined, 0.7, 0.1);
        for (const k of [-1, 0, 1]) own.add(new T.SphereGeometry(0.07, 16, 10).scale(0.8, 0.65, 1.5), 0xb5803f, [half * 0.5 + k * 0.15, y + 0.085, z], [0, 0.3 * k, 0], 0.75);
        for (let i = 0; i < 3; i++) bottle(own, [-half + 0.35 + i * 0.09, y, z + 0.02 * (i % 2)], [0x7f8a2c, 0x1f3324, 0xa8b04a][i], null, 0.95);
      });
    },
    service({ wall, c, width }) {
      on(wall, c, () => {
        use("paint");
        const colour = british ? look.low : look.accent;
        for (const e of [-1, 1]) b(e * (width / 2 - 0.03), 1.06, 0.022, 0.08, 2.12, 0.05, tone(colour, 1.12));
        b(0, 2.15, 0.022, width + 0.02, 0.08, 0.05, tone(colour, 1.12));
        b(0, 1.04, 0.014, width - 0.13, 2.05, 0.03, colour);
        b(0, 0.5, 0.032, width - 0.36, 0.7, 0.01, tone(colour, 1.2));
        use("steel");
        b(0, 0.11, 0.033, width - 0.16, 0.18, 0.006, brass);
        b(width / 2 - 0.15, 1.08, 0.04, 0.05, 0.22, 0.01, brass);
        s.noShadow(() => shape(new T.CylinderGeometry(0.155, 0.155, 0.02, 30).rotateX(PI / 2).translate(0, 1.55, 0.03), "steel", brass, 0));
        s.noShadow(() => shape(new T.CylinderGeometry(0.128, 0.128, 0.026, 30).rotateX(PI / 2).translate(0, 1.55, 0.03), "paint", 0xffdca6, -0.45));
      });
    },
    hearth({ wall, c, width, deep }) {
      const half = width / 2,
        breast = new T.Shape();
      breast.moveTo(-half, 0).lineTo(-0.46, 0).lineTo(-0.46, 0.68).quadraticCurveTo(0, 0.86, 0.46, 0.68).lineTo(0.46, 0).lineTo(half, 0);
      breast.lineTo(half, top).lineTo(-half, top).lineTo(-half, 0);
      const brick = look.bare ?? (luck() < 0.5 ? 0x8a5644 : null);
      on(wall, c, () => {
        shape(new T.ExtrudeGeometry(breast, { depth: deep - 0.06, bevelEnabled: false }), brick === null ? "paint" : "brick", brick ?? look.wall, 0);
        use("brick");
        b(0, 0.45, 0.02, 1, 0.95, 0.03, 0x2b1f1a);
        for (const e of [-1, 1]) b(e * 0.47, 0.4, 0.2, 0.03, 0.85, 0.36, 0x3a2822);
        // The surround
        use(british ? "timber" : "render");
        for (const e of [-1, 1]) b(e * 0.62, 0.55, deep - 0.03, 0.2, 1.1, 0.08, look.wood);
        b(0, 1.01, deep - 0.03, 1.44, 0.2, 0.08, look.wood);
        b(0, 1.15, deep + 0.02, 1.64, 0.07, 0.24, look.wood);
        use("concrete");
        s.noShadow(() => b(0, 0.012, deep + 0.16, 1.5, 0.024, 0.42, 0x3b3a38));
        use("steel");
        for (const e of [-1, 1]) {
          b(e * 0.26, 0.13, 0.24, 0.03, 0.26, 0.3, 0x17181a);
          pipe([e * 0.26, 0.05, 0.38], [e * 0.26, 0.34, 0.38], 0.016, brass);
        }
      });
      set(wall, c, (own) => {
        for (const [x, y, z, a] of [[0, 0.15, 0.2, 0.1], [-0.03, 0.15, 0.3, -0.12], [0.02, 0.24, 0.25, 0.25]]) own.rod(0.045, 0.05, 0.52, fire ? 0x2a1a12 : 0x6b4a30, [x, y, z], [0, a, PI / 2], 0.95, 12);
        // On the mantelpiece: candlesticks and a clock
        for (const e of [-1, 1]) {
          own.turned([[0.045, 0], [0.04, 0.012], [0.01, 0.025], [0.014, 0.09], [0.009, 0.13], [0.024, 0.165], [0, 0.165]], brass, [e * 0.66, 1.186, deep + 0.03], undefined, 0.25, 20);
          own.rod(0.011, 0.011, 0.15, 0xf1ead6, [e * 0.66, 1.42, deep + 0.03], undefined, 0.6, 12);
        }
        own.box([0.24, 0.24, 0.11], look.wood, [0, 1.306, deep + 0.02], undefined, 0.4, 0.12);
        own.rod(0.088, 0.088, 0.01, 0xf0ead8, [0, 1.32, deep + 0.078], [PI / 2, 0, 0], 0.4, 30);
        for (const [a, l] of [[0.7, 0.055], [-1.9, 0.075]]) own.box([0.006, l, 0.003], 0x1b1b1b, [(sin(a) * l) / 2, 1.32 + (cos(a) * l) / 2, deep + 0.085], [0, 0, -a], 0.4, 0);
      });
      if (night) for (const e of [-1, 1]) flame(world(wall, c, [e * 0.66, 1.515, deep + 0.03]));
      // A mirror in a frame over it
      on(wall, c, () => {
        use("timber");
        for (const e of [-1, 1]) {
          b(e * 0.5, 1.98, deep - 0.04, 0.07, 0.94, 0.05, brass);
          b(0, 1.98 + e * 0.435, deep - 0.04, 1.06, 0.07, 0.05, brass);
        }
        use("glass");
        use("steel");
        s.noShadow(() => b(0, 1.98, deep - 0.052, 0.95, 0.82, 0.02, 0xc4cccc));
      });
      if (fire) {
        burns(wall, c, [0, 0.2, 0.27], 0.62, 0.5);
        glow(world(wall, c, [0, 0.36, deep - 0.02]), inward(wall, 0.25), 0.3, 0xff8436, night ? 7 : 4.5);
      }
    },
    wine({ wall, c, width }) {
      const half = width / 2,
        [low, high] = [british ? 1.2 : 1.16, 2.5];
      on(wall, c, () => {
        use("timber");
        for (let y = low, k = 0; y <= high + 0.01; y += (high - low) / 4, k++) b(0, y, 0.09, width, 0.035, 0.18, look.wood);
        for (let i = 0, n = round(width / 0.55); i <= n; i++) b(-half + (i * width) / n, (low + high) / 2, 0.09, 0.035, high - low, 0.18, look.wood);
        s.noShadow(() => (use("paint"), b(0, (low + high) / 2, 0.006, width, high - low, 0.01, tone(look.wood, 0.7))));
        // Bottles lie in the squares, with their ends to the room.
        use("paint");
        const n = round(width / 0.55),
          cell = width / n,
          rise = (high - low) / 4;
        for (let i = 0; i < n; i++)
          for (let j = 0; j < 4; j++) {
            const many = 3 + floor(luck() * 7);
            for (let k = 0, left = many, y = 0; left > 0 && y < 3; y++) {
              const fit = min(left, 5 - y);
              for (let x = 0; x < fit; x++, k++) {
                const at: Point = [-half + i * cell + 0.065 + (x + y / 2) * 0.083, low + j * rise + 0.056 + y * 0.072, 0];
                pipe([at[0], at[1], 0.02], [at[0], at[1], 0.165], 0.039, BOTTLES[floor(luck() * 4)]);
                pipe([at[0], at[1], 0.165], [at[0], at[1], 0.19], 0.024, [0x8a2a2a, 0xb08a45, 0x2f5a42, 0x2c3a52][floor(luck() * 4)]);
              }
              left -= fit;
            }
          }
      });
    },
    bench({ wall, c, width }) {
      const half = width / 2;
      on(wall, c, () => {
        if (british) {
          panels(half, SEAT - 0.1, BENCH.deep - 0.1, look.low);
          use("timber");
          b(0, BENCH.back + 0.015, 0.075, width + 0.04, 0.035, 0.17, look.wood);
          for (const e of [-1, 1]) b(e * (half + 0.01), 0.52, BENCH.deep / 2 - 0.02, 0.05, 1.04, BENCH.deep, look.wood);
        } else {
          use("render");
          b(0, (SEAT - 0.08) / 2, BENCH.deep / 2, width, SEAT - 0.08, BENCH.deep, look.wall);
          b(0, 0.56, 0.055, width, 1.12 - 0.36, 0.11, look.wall);
          use("paint");
          b(0, 0.955, 0.06, width + 0.02, 0.03, 0.14, look.accent);
        }
      });
      set(wall, c, (own) => {
        const n = round(width / (british ? 0.72 : 0.86)),
          piece = width / n;
        for (let i = 0; i < n; i++) own.box([piece - 0.008, 0.1, BENCH.deep - 0.13], tone(look.bench, 0.94 + 0.1 * luck()), [-half + (i + 0.5) * piece, SEAT - 0.062, BENCH.deep / 2 + 0.065], undefined, british ? 0.42 : 0.9, 0.32);
        if (british) {
          // The back is sewn in channels.
          const m = round(width / 0.17);
          for (let i = 0; i < m; i++) own.box([width / m - 0.001, 0.52, 0.1], look.bench, [-half + ((i + 0.5) * width) / m, 0.735, 0.095], [-0.06, 0, 0], 0.42, 0.36);
        } else
          for (let x = -half + 0.35, k = 0; x < half - 0.25; x += 0.55 + 0.5 * luck(), k++)
            own.add(pillow(0.38, 0.34, 0.15), [look.accent, look.linen, look.low][k % 3], [x, 0.61, 0.19], [-0.24, 0.06 * (k % 3) - 0.06, 0.07 * ((k % 2) * 2 - 1)], 0.92);
      });
      feet.push([...place([W, D], wall, c, BENCH.deep / 2 + 0.05), ...((wall === "n" ? [width, BENCH.deep + 0.3] : [BENCH.deep + 0.3, width]) as [number, number])]);
    },
    booths({ wall, c, width }) {
      const n = round(width / BOOTH.pitch),
        deep = BOOTH.deep - 0.06;
      for (let i = 0; i <= n; i++) {
        const x = -width / 2 + i * BOOTH.pitch;
        on(wall, c, () => {
          use("timber");
          b(x, 0.66, deep / 2, 0.06, 1.32, deep, look.wood);
          b(x, 1.335, deep / 2, 0.11, 0.035, deep + 0.03, tone(look.wood, 1.15));
          b(x, 0.66, deep, 0.12, 1.3, 0.05, look.wood);
        });
        set(wall, c, (own) => {
          for (const e of [-1, 1]) {
            if ((i === 0 && e < 0) || (i === n && e > 0)) continue;
            own.box([0.45, 0.1, deep - 0.06], look.bench, [x + e * 0.335, SEAT - 0.062, deep / 2], undefined, 0.42, 0.3);
            own.box([0.44, SEAT - 0.12, deep - 0.08], tone(look.low, 0.9), [x + e * 0.32, (SEAT - 0.12) / 2, deep / 2], undefined, 0.6, 0.02);
            for (let k = 0; k < 7; k++) own.box([0.09, 0.66, (deep - 0.06) / 7 - 0.001], look.bench, [x + e * 0.072, 0.9, 0.03 + ((k + 0.5) * (deep - 0.06)) / 7], [0, 0, e * -0.05], 0.42, 0.34);
          }
        });
        feet.push([...place([W, D], wall, c + along[wall] * x, deep / 2), ...((wall === "e" || wall === "w" ? [deep + 0.2, 1.1] : [1.1, deep + 0.2]) as [number, number])]);
      }
    },
    tree({ wall, c, out }) {
      const [x, z] = place([W, D], wall, c, out!);
      p.turned([[0, 0], [0.24, 0], [0.29, 0.06], [0.38, 0.42], [0.41, 0.44], [0.41, 0.52], [0.36, 0.52], [0.34, 0.46], [0, 0.46]], 0xb06a45, [x, 0, z], undefined, 0.85, 36);
      p.turned([[0.392, 0.3], [0.4, 0.33], [0.39, 0.36]], 0xa55f3b, [x, 0, z], undefined, 0.85, 36);
      const trunk: [number, number, number][] = [[x, 0.42, z], [x + 0.05, 0.85, z - 0.03], [x - 0.04, 1.25, z + 0.04], [x + 0.03, 1.65, z]];
      p.add(new T.TubeGeometry(new T.CatmullRomCurve3(trunk.map((v) => new T.Vector3(...v))), 24, 0.045, 9), 0x7a6a55, undefined, undefined, 0.95);
      for (let k = 0; k < 9; k++) {
        const a = k * 2.4,
          lean = 0.5 + 0.35 * ((k * 0.618) % 1);
        const tip = new T.Vector3(x + sin(a) * lean * 0.7, 1.95 + 0.42 * ((k * 0.37) % 1), z + cos(a) * lean * 0.7);
        p.add(new T.TubeGeometry(new T.QuadraticBezierCurve3(new T.Vector3(x, 1.45 + 0.03 * k, z), new T.Vector3(x + sin(a) * 0.14, 1.85, z + cos(a) * 0.14), tip), 8, 0.012, 6), 0x7a6a55, undefined, undefined, 0.95);
        for (let i = 0; i < 210; i++) {
          const [u, v, q] = [luck() * 2 - 1, luck() * 2 - 1, luck() * 2 - 1];
          if (u * u + v * v + q * q > 1) continue;
          p.add(new T.OctahedronGeometry(0.048).scale(0.3, 0.08, 1.1), [0x6f8055, 0x85946a, 0x5c6d45][i % 3], [tip.x + u * 0.34, tip.y + v * 0.26, tip.z + q * 0.34], [luck() * 2 - 1, luck() * 7, luck()], 0.6);
        }
      }
      feet.push([x, z, 1.2, 1.2]);
    },
    barrel({ wall, c, out }) {
      const [x, z] = place([W, D], wall, c, out!);
      p.turned([[0, 0], [0.235, 0], [0.285, 0.25], [0.3, 0.45], [0.285, 0.65], [0.235, 0.9], [0, 0.9]], 0x8a5f38, [x, 0, z], undefined, 0.7, 26);
      for (const [y, r] of [[0.05, 0.246], [0.2, 0.278], [0.7, 0.278], [0.85, 0.246]]) p.rod(r + 0.003, r + 0.003, 0.045, 0x3a3d40, [x, y, z], undefined, 0.45, 26);
      p.rod(0.34, 0.34, 0.035, look.wood, [x, 0.93, z], undefined, 0.5, 34);
      for (let i = 0; i < 3; i++) bottle(p, [x - 0.1 + 0.1 * i, 0.948, z + 0.07 * (i % 2)], BOTTLES[i], 0xe6dcc2);
      goblet(p, [x + 0.05, 0.948, z - 0.14]);
      feet.push([x, z, 0.95, 0.95]);
    },
    dresser({ wall, c, width }) {
      const half = width / 2;
      on(wall, c, () => {
        use("timber");
        b(0, 0.44, 0.21, width, 0.86, 0.42, look.wood);
        b(0, 0.89, 0.215, width + 0.05, 0.04, 0.46, tone(look.wood, 1.15));
        for (let i = 0; i < 3; i++) b((i - 1) * (width / 3), 0.42, 0.425, width / 3 - 0.05, 0.6, 0.014, tone(look.wood, 1.25));
        for (const e of [-1, 1]) b(e * (half - 0.03), 1.55, 0.13, 0.05, 1.3, 0.25, look.wood);
        b(0, 1.55, 0.012, width, 1.3, 0.02, tone(look.wood, 0.85));
        for (const y of [1.28, 1.65, 2.02]) b(0, y, 0.12, width - 0.08, 0.026, 0.22, tone(look.wood, 1.1));
        b(0, 2.22, 0.15, width + 0.08, 0.08, 0.32, look.wood);
      });
      set(wall, c, (own) => {
        for (const y of [1.293, 1.663])
          for (let x = -half + 0.2; x < half - 0.1; x += 0.27) own.turned([[0, 0.004], [0.07, 0], [0.082, 0.004], [0.12, 0.017], [0.118, 0.02], [0.08, 0.008], [0, 0.008]], luck() < 0.4 ? 0x6f8fae : 0xe9e6dc, [x, y + 0.115, 0.06], [PI / 2 - 0.2, 0, 0], 0.25, 28);
        for (let x = -half + 0.18; x < half - 0.1; x += 0.2) own.turned([[0, 0], [0.035, 0], [0.05, 0.05], [0.042, 0.1], [0.046, 0.12], [0.042, 0.12], [0, 0.1]], [look.accent, 0xe9e6dc, 0xb06a45][floor(luck() * 3)], [x, 2.034, 0.12], undefined, 0.35, 18);
        row(own, -half + 0.1, 0, 0.91, 0.2);
        glasses(own, 0.1, half - 0.1, 0.91, 0.22);
      });
      const [x, z] = place([W, D], wall, c, 0.26);
      feet.push([x, z, ...((wall === "n" ? [width + 0.2, 0.8] : [0.8, width + 0.2]) as [number, number])]);
    },
  };
  /** Flames that move, in the space of a wall. They add light to what is behind them. */
  function burns(wall: Wall, c: number, [x, y, z]: Point, wide: number, tall: number) {
    const map = flames(look.seed);
    maps.push(map);
    const at = world(wall, c, [x, y, z]);
    for (const [k, turn] of [0, 0.5, -0.6].entries()) {
      const mesh = new T.Mesh(
        new T.PlaneGeometry(wide, tall).translate(0, tall / 2, 0),
        new T.MeshBasicMaterial({ map, color: tone(0xffffff, 1.5), transparent: true, blending: T.AdditiveBlending, depthWrite: false, side: T.DoubleSide }),
      );
      mesh.position.copy(at);
      mesh.rotation.y = facing[wall] + turn;
      s.root.add(mesh);
      moving.push((time) => {
        mesh.scale.set(k % 2 ? -1 : 1, 0.86 + 0.13 * sin(time * 7.3 + k * 2) + 0.08 * sin(time * 12.1 + k), 1);
        (mesh.material as T.MeshBasicMaterial).color.setScalar(1.35 + 0.2 * sin(time * 9.1 + k * 3) + 0.12 * sin(time * 17.7));
      });
    }
  }
  function flame(at: T.Vector3, size = 1) {
    s.noShadow(() => shape(new T.SphereGeometry(0.0065 * size, 10, 8).scale(1, 2.5, 1).translate(at.x, at.y, at.z), "paint", 0xffca72, -1));
  }
  for (const f of features) build[f.kind](f);
  for (const f of features)
    if (f.kind === "bar" || f.kind === "kitchen") {
      const [x, z] = place([W, D], f.wall, f.c, f.deep - COUNTER.deep / 2),
        side = f.wall === "e" || f.wall === "w";
      feet.push([x, z, (side ? COUNTER.deep : f.width) + 0.35, (side ? f.width : COUNTER.deep) + 0.35]);
    }

  // ---------------------------------------------------------- a row of arches
  if (piers) {
    const spring = 2.02,
      half = PIER,
      form = new T.Shape(),
      ends = [-D, ...piers.z.flatMap((z) => [z - half, z + half]), D];
    form.moveTo(-D, top);
    for (let i = 0; i < ends.length; i += 2) {
      const [from, to] = [ends[i], ends[i + 1]],
        r = (to - from) / 2;
      form.lineTo(from, spring);
      form.absellipse((from + to) / 2, spring, r, min(r, 0.95), PI, 0, true);
    }
    form.lineTo(D, top).lineTo(-D, top);
    // Its length goes along z.
    const g = new T.ExtrudeGeometry(form, { depth: 2 * half - 0.06, bevelEnabled: false, curveSegments: 40 }).translate(0, 0, -half + 0.03).rotateY(-PI / 2).translate(piers.x, 0, 0);
    shape(g, "render", look.wall, 0);
    for (const z of piers.z) {
      use("render");
      b(piers.x, spring / 2, z, 2 * half - 0.06, spring + 0.02, 2 * half - 0.02, look.wall);
      use("concrete");
      b(piers.x, 0.09, z, 2 * half + 0.05, 0.18, 2 * half + 0.05, tone(look.floor[0], 0.9));
      b(piers.x, spring - 0.03, z, 2 * half + 0.05, 0.07, 2 * half + 0.05, tone(look.floor[0], 1.05));
      feet.push([piers.x, z, 0.75, 0.75]);
    }
  }

  // ---------------------------------------------------------- tables
  const covers: T.Matrix4[] = [],
    seats: Seat[] = [],
    linens: T.BufferGeometry[] = [];
  const all: Table[] = [plan.mine, ...plan.tables];
  all.forEach((t, k) => {
    const [a, c] = tops[t.kind].map((v) => v / 2),
      turn = (x: number, z: number): [number, number] => [t.x + x * cos(t.yaw) + z * sin(t.yaw), t.z - x * sin(t.yaw) + z * cos(t.yaw)];
    const clothed = look.cloth !== null && t.kind !== "long";
    s.turned(t.x, t.z, t.yaw, () => {
      const y = TOP - (clothed ? 0.004 : 0);
      if (t.kind === "round") shape(new T.CylinderGeometry(a, a, 0.032, 56).translate(0, y - 0.016, 0), "timber", look.top, 0);
      else {
        use("timber");
        b(0, y - 0.016, 0, 2 * a, 0.032, 2 * c, look.top);
      }
    });
    trestle(p, t.kind, town, look.wood, [t.x, t.z], t.yaw, TOP - 0.03);
    if (clothed) linens.push(spread(t, a, c));
    centre(p, look, [t.x, TOP, t.z], t.yaw, k, t.kind === "two" ? 0.27 : t.kind === "long" ? 0.32 : 0);
    // A candle on a small table stands to one side, so that it is not before the face across.
    const at = new T.Vector3(t.x, TOP, t.z);
    if (night) {
      flame(at.clone().setY(TOP + 0.071));
      glow(at.clone().setY(TOP + 0.1), [0, 1, 0], 0.02, 0xffbe7a, 20);
    }
    const [x, z] = [t.x, t.z],
      deep = abs(sin(t.yaw)) > 0.5;
    feet.push([x, z, 2 * (deep ? c : a) + 0.35, 2 * (deep ? a : c) + 0.35]);
    for (const seat of t.seats) {
      if (!taken.has(seat)) covers.push(new T.Matrix4().makeRotationY(seat.yaw).setPosition(seat.x, TOP + (clothed ? 0.001 : 0), seat.z));
      if (!seat.bench) {
        seats.push(seat);
        feet.push([seat.x, seat.z, 0.56, 0.56]);
      }
    }
    hangLamp(turn(0, 0), t.kind);
    if (t.kind === "long") for (const e of [-0.62, 0.62]) hangLamp(turn(e, 0), t.kind);
  });
  /** A cloth that falls over the edges in soft folds. Over the knees it is short. */
  function spread({ kind, x, z, yaw }: Table, a: number, c: number) {
    const n = 176,
      edge: [number, number, number][] = [];
    for (let i = 0; i < n; i++) {
      const t = (i / n) * PI * 2;
      if (kind === "round") edge.push([cos(t) * a, sin(t) * a, 0.15 + 0.02 * sin(t * 4)]);
      else {
        // Around a rectangle, with the corners hanging lower
        const k = max(abs(cos(t)) / a, abs(sin(t)) / c),
          [u, v] = [cos(t) / k, sin(t) / k],
          close = min(a - abs(u), c - abs(v)) + min(1, max(a - abs(u), c - abs(v)) / 0.2);
        edge.push([u, v, (abs(v) > c - 0.001 ? 0.115 : 0.2) + 0.1 * (1 - min(1, close))]);
      }
    }
    const points: number[] = [0, TOP, 0],
      uv: number[] = [0, 0],
      index: number[] = [];
    const rows: [out: number, drop: number][] = [[0, 0], [0.012, 0.006], [0.018, 0.03], [0.02, 0.5], [0.024, 1]];
    for (const [out, drop] of rows)
      edge.forEach(([u, v, long], i) => {
        const fold = drop > 0.1 ? drop * 0.016 * sin(i * 0.72 + x * 9) : 0,
          l = max(0.01, Math.hypot(u, v)),
          [nu, nv] = kind === "round" ? [u / l, v / l] : [abs(u) > a - 0.001 ? Math.sign(u) : 0, abs(v) > c - 0.001 ? Math.sign(v) : 0],
          y = drop < 0.04 ? drop : 0.03 + (long - 0.03) * drop;
        const [px, pz] = [u + nu * (out + fold), v + nv * (out + fold)];
        points.push(px, TOP - y, pz);
        uv.push((u + nu * y) / 0.24, (v + nv * y) / 0.24);
      });
    for (let i = 0; i < n; i++) {
      const j = (i + 1) % n;
      index.push(0, 1 + j, 1 + i);
      for (let r = 0; r < rows.length - 1; r++) {
        const [p0, p1, q0, q1] = [1 + r * n + i, 1 + r * n + j, 1 + (r + 1) * n + i, 1 + (r + 1) * n + j];
        index.push(p0, p1, q0, p1, q1, q0);
      }
    }
    const g = new T.BufferGeometry();
    g.setAttribute("position", new T.Float32BufferAttribute(points, 3));
    g.setAttribute("uv", new T.Float32BufferAttribute(uv, 2));
    g.setIndex(index);
    g.computeVertexNormals();
    return g.rotateY(yaw).translate(x, 0, z);
  }
  /** A lamp over a table. */
  function hangLamp([x, z]: [number, number], kind: Table["kind"]) {
    // Not in the arches
    if (piers && abs(x - piers.x) < 0.5) return;
    const y = kind === "two" ? 1.98 : 1.92,
      { shade, shadeColour } = look,
      big = kind === "round" || kind === "four" ? 1.25 : 1;
    s.noShadow(() => {
      use("steel");
      pipe([x, y + 0.2 * big, z], [x, H, z], 0.0045, 0x1a1a1b);
      b(x, H - 0.012, z, 0.09, 0.024, 0.09, shade === "brass" ? brass : 0x1a1a1b);
      const turned = (points: [number, number][], surface: "paint" | "steel", colour: number, wear = 0) =>
        shape(new T.LatheGeometry(points.map(([r, h]) => new T.Vector2(r * big, h * big)), 34).translate(x, y, z), surface, colour, wear);
      if (shade === "opal") {
        shape(new T.SphereGeometry(0.11 * big, 28, 18).translate(x, y + 0.1 * big, z), "paint", 0xffe3b8, night ? -0.62 : -0.5);
        turned([[0.045, 0.19], [0.05, 0.2], [0.03, 0.24], [0, 0.245]], "steel", brass);
      } else if (shade === "rattan") {
        // Canes around a bulb
        for (let k = 0; k < 9; k++) {
          const t = k / 8,
            r = (0.09 + 0.12 * sin(t * 2.5 + 0.35)) * big;
          shape(new T.TorusGeometry(r, 0.0062, 5, 34).rotateX(PI / 2).translate(x, y + (0.02 + t * 0.26) * big, z), "timber", shadeColour, 0);
        }
        for (let k = 0; k < 18; k++) {
          const q = (k / 18) * 2 * PI,
            line = Array.from({ length: 9 }, (_, i) => {
              const t = i / 8,
                r = (0.09 + 0.12 * sin(t * 2.5 + 0.35)) * big;
              return new T.Vector3(x + sin(q + t * 0.6) * r, y + (0.02 + t * 0.26) * big, z + cos(q + t * 0.6) * r);
            });
          shape(new T.TubeGeometry(new T.CatmullRomCurve3(line), 12, 0.0045, 4), "timber", tone(shadeColour, 1.1), 0);
        }
        shape(new T.SphereGeometry(0.045, 16, 12).translate(x, y + 0.13 * big, z), "paint", 0xffdca0, -1);
      } else if (shade === "iron") {
        for (const [u, v] of [[-1, -1], [1, -1], [1, 1], [-1, 1]]) pipe([x + u * 0.06 * big, y, z + v * 0.06 * big], [x + u * 0.085 * big, y + 0.24 * big, z + v * 0.085 * big], 0.006, 0x1c1c1d);
        for (const [h, r] of [[0, 0.066], [0.24, 0.092]]) for (const [u, v] of [[1, 0], [0, 1]]) for (const e of [-1, 1]) b(x + e * u * r * big, y + h * big, z + e * v * r * big, u ? 0.012 : 2 * r * big, 0.012, u ? 2 * r * big : 0.012, 0x1c1c1d);
        shape(new T.ConeGeometry(0.125 * big, 0.08 * big, 4, 1, true).rotateY(PI / 4).translate(x, y + 0.285 * big, z), "steel", 0x1c1c1d, 0);
        shape(new T.CylinderGeometry(0.078 * big, 0.056 * big, 0.22 * big, 4, 1, true).rotateY(PI / 4).translate(x, y + 0.12 * big, z), "paint", 0xffcf8c, night ? -0.42 : -0.3);
      } else {
        const colour = shade === "brass" ? brass : shadeColour,
          surface = shade === "brass" ? "steel" : "paint";
        const bell: [number, number][] = shade === "brass" ? [[0.02, 0.2], [0.035, 0.185], [0.05, 0.12], [0.13, 0.02], [0.138, 0], [0.132, 0.002], [0.045, 0.11], [0.02, 0.17]] : [[0.02, 0.21], [0.03, 0.2], [0.035, 0.165], [0.1, 0.135], [0.155, 0.06], [0.168, 0], [0.16, 0.002], [0.145, 0.055], [0.09, 0.125], [0.02, 0.15]];
        turned(bell, surface, colour);
        shape(new T.SphereGeometry(0.034 * big, 16, 12).translate(x, y + 0.045 * big, z), "paint", 0xffe2b2, -1);
      }
    });
    const soft = shade === "opal" || shade === "rattan" || shade === "iron";
    glow(new T.Vector3(x, y - 0.02, z), [0, -1, 0], 0.055 * big, 0xffdcb0, (soft ? 34 : 48) * burning);
    if (soft && night) glow(new T.Vector3(x, y + 0.27 * big, z), [0, 1, 0], 0.05 * big, 0xffd8a6, 10);
  }

  // ---------------------------------------------------------- walls
  const sheet = prints(look);
  const canvases: T.BufferGeometry[] = [];
  let next = floor(luck() * PRINTS),
    board = false;
  const lowest = 1.34;
  for (const wall of ["n", "e", "w", "s"] as const)
    for (const [from, to] of stretches(plan, wall)) {
      const long = to - from;
      if (long < 0.55) continue;
      const n = max(1, round(long / 1.05)),
        cell = long / n;
      for (let i = 0; i < n; i++) {
        const c = from + (i + 0.5) * cell,
          [x] = place([W, D], wall, c, 0.1);
        // Nothing behind the arches or the cupboards
        if (piers && abs(x - piers.x) < 0.35) continue;
        if (n > 2 && i % 3 === 1) {
          sconce(wall, c);
          continue;
        }
        if (!board && long > 0.8) {
          board = true;
          const [u, v] = [min(0.72, cell - 0.1), min(0.72, cell - 0.1) * 1.4];
          const y = lowest + v / 2;
          s.noShadow(() => on(wall, c, () => (use("timber"), b(0, y, 0.014, u + 0.07, v + 0.07, 0.028, look.wood))));
          show(menuBoard(name, town, look.seed), hang(wall, c, new T.PlaneGeometry(u, v).translate(0, y, 0.03)), { roughness: 0.85 });
          continue;
        }
        if (!british && luck() < 0.5) {
          plates(wall, c, cell);
          continue;
        }
        const group = british && cell > 0.9 && luck() < 0.5 ? 2 : 1;
        for (let k = 0; k < group; k++) {
          const size = group === 2 ? min(0.4, cell / 2 - 0.08) : min(0.44 + 0.24 * luck(), cell - 0.2),
            high = size * (luck() < 0.5 ? 1 : 0.74),
            at = c + (group === 2 ? (k - 0.5) * (size + 0.09) : 0),
            y = 1.78 + (group === 2 ? 0.06 * (k * 2 - 1) : 0);
          s.noShadow(() => on(wall, at, () => (use("timber"), b(0, y, 0.012, size + 0.055, high + 0.055, 0.024, luck() < 0.5 ? 0x2a211b : british ? brass : look.wood), use("paint"), b(0, y, 0.0255, size, high, 0.004, 0xeee8d8))));
          const inset = british ? 0.05 : 0,
            g = new T.PlaneGeometry(size - 2 * inset, high - 2 * inset).translate(0, y, 0.0285),
            uv = g.attributes.uv as T.BufferAttribute,
            crop = high / size;
          for (let j = 0; j < uv.count; j++) uv.setXY(j, ((next % 4) + uv.getX(j)) / 4, (1 - floor(next / 4) + 0.5 + (uv.getY(j) - 0.5) * crop) / 2);
          canvases.push(hang(wall, at, g));
          next = (next + 3) % PRINTS;
        }
      }
    }
  function plates(wall: Wall, c: number, cell: number) {
    set(wall, c, (own) => {
      const n = cell > 0.9 ? 6 : 3;
      for (let k = 0; k < n; k++) {
        const r = 0.085 + 0.05 * luck(),
          [x, y] = [((k % 3) - 1) * min(0.3, cell / 3.2) + 0.03 * (luck() - 0.5), 1.62 + floor(k / 3) * 0.33 + 0.07 * (luck() - 0.5)],
          colour = [look.accent, look.low, 0xd9a441, 0xc5503a][floor(luck() * 4)];
        own.turned([[0, 0.01], [r * 0.62, 0.008], [r * 0.68, 0.012], [r, 0.026], [r * 0.99, 0.03], [0, 0.02]], 0xf0ebdc, [x, y, 0.006], [PI / 2, 0, 0], 0.25, 32);
        own.add(new T.TorusGeometry(r * 0.88, r * 0.05, 5, 36), colour, [x, y, 0.033], undefined, 0.3);
        for (let i = 0; i < 8; i++) own.add(new T.SphereGeometry(r * 0.16, 8, 6).scale(0.5, 1.5, 0.12), i % 2 ? colour : look.accent, [x + sin(i * 0.785) * r * 0.36, y + cos(i * 0.785) * r * 0.36, 0.024], [0, 0, -i * 0.785], 0.3);
      }
    });
  }
  function sconce(wall: Wall, c: number) {
    const y = 1.92;
    s.noShadow(() =>
      on(wall, c, () => {
        use("steel");
        const metal = british ? brass : 0x1c1c1d;
        b(0, y - 0.05, 0.012, 0.07, 0.16, 0.02, metal);
        pipe([0, y - 0.06, 0.02], [0, y - 0.04, 0.11], 0.007, metal);
        pipe([0, y - 0.04, 0.11], [0, y, 0.11], 0.009, metal);
        shape(new T.CylinderGeometry(0.045, 0.085, 0.14, 26, 1, true).translate(0, y + 0.075, 0.11), "paint", british ? 0xffdfae : 0xffd49a, night ? -0.42 : -0.3);
      }),
    );
    glow(world(wall, c, [0, y + 0.06, 0.2]), inward(wall, -0.15), 0.035, 0xffdaac, 20 * burning);
    if (night) glow(world(wall, c, [0, y + 0.17, 0.11]), [0, 1, 0], 0.02, 0xffdaac, 20);
  }

  // ---------------------------------------------------------- one draw each
  s.finish(scene);
  const merge = (list: T.BufferGeometry[], map: T.Texture, options: T.MeshStandardMaterialParameters) => {
    if (!list.length) return map.dispose();
    const mesh = show(map, joined(list), options);
    mesh.receiveShadow = true;
    return mesh;
  };
  const pattern = tiling(look),
    weave = cloth(look.linen, look.cloth === "check" ? look.accent : null);
  for (const map of [pattern, weave]) map.wrapS = map.wrapT = T.RepeatWrapping;
  merge(tiled, pattern, { roughness: 0.34 });
  merge(canvases, sheet, { roughness: 0.5 });
  const linen = merge(linens, weave, { roughness: 0.94, side: T.DoubleSide });
  const small = new T.Mesh(p.geometry(), things);
  scene.add(small);
  const chairs = new T.InstancedMesh(chair(look.chair, look), things, max(1, seats.length));
  chairs.count = seats.length;
  const spot = new T.Matrix4();
  seats.forEach(({ x, z, yaw }, i) => chairs.setMatrixAt(i, spot.makeRotationY(yaw + 0.05 * sin(i * 7.7) * Number(!taken.has(seats[i]))).setPosition(x, 0, z)));
  const laid = new T.InstancedMesh(cover(look.linen), things, max(1, covers.length));
  laid.count = covers.length;
  covers.forEach((m, i) => laid.setMatrixAt(i, m));
  for (const o of [chairs, laid]) {
    o.frustumCulled = false;
    scene.add(o);
  }
  s.root.traverse((o) => o.castShadow && o.layers.enable(casts));
  for (const o of [small, chairs, ...(linen ? [linen] : [])]) {
    o.layers.enable(casts);
    o.castShadow = o.receiveShadow = true;
  }
  laid.receiveShadow = true;
  scene.add(contact(feet));
  return { scene, lamps, maps, power: power.value, moving };
}
const silver_ = 0xb4b8ba;

/** A cushion, thin at its edges. */
function pillow(wide: number, tall: number, deep: number) {
  const g = new T.SphereGeometry(1, 26, 18),
    { position } = g.attributes;
  const square = (v: number) => Math.sign(v) * abs(v) ** 0.42;
  for (let i = 0; i < position.count; i++) {
    const [x, y] = [square(position.getX(i)), square(position.getY(i))];
    position.setXYZ(i, (x * wide) / 2, (y * tall) / 2, (position.getZ(i) * deep) / 2);
  }
  g.computeVertexNormals();
  return g;
}

function joined(list: T.BufferGeometry[]) {
  const count = list.reduce((n, g) => n + g.attributes.position.count, 0),
    out = new T.BufferGeometry(),
    index: number[] = [];
  for (const [name, size] of [["position", 3], ["normal", 3], ["uv", 2]] as const) {
    const all = new Float32Array(count * size);
    let at = 0;
    for (const g of list) {
      all.set(g.attributes[name].array as Float32Array, at);
      at += g.attributes[name].array.length;
    }
    out.setAttribute(name, new T.BufferAttribute(all, size));
  }
  let from = 0;
  for (const g of list) {
    for (const i of g.index!.array) index.push(from + i);
    from += g.attributes.position.count;
    g.dispose();
  }
  out.setIndex(index);
  return out;
}

/** The way of the sun into a room, or nothing under a grey sky. */
export function sunOf({ town, holes }: Plan, night: boolean): T.Vector3 | null {
  if (night || town === "british") return null;
  // From the side, where there are windows: somebody at the door then sees where it lands.
  const wall = holes.find((h) => h.wall !== "s")?.wall ?? "s",
    a = facing[wall] + (wall === "e" ? -0.42 : 0.42);
  return new T.Vector3(sin(a) * 0.72, -0.69, cos(a) * 0.72).normalize();
}

const grades = {
  day: { exposure: 1.5, saturation: 1.06, lift: [0.002, 0.002, 0.002], gain: [1.02, 1, 0.965] },
  sun: { exposure: 1.5, saturation: 1.03, lift: [0.002, 0.002, 0.003], gain: [1.01, 1, 0.99] },
  night: { exposure: 2.05, saturation: 0.98, lift: [0.003, 0.002, 0.002], gain: [0.99, 0.99, 1.02] },
};

/**
 * The restaurant with its light. `people` get its light too, but are not there while it is worked out. The caller
 * releases the scene, and `dispose` frees the rest. It does no more work once the room is not `wanted`.
 */
export async function restaurantRoom(renderer: T.WebGLRenderer, plan: Plan, look: Look, evening: Evening, palette: Palette, budget: EstateBudget, people: T.Object3D, things: T.Material, wanted: () => boolean) {
  const { scene, lamps, power, maps, moving } = furnish(plan, look, evening, palette, things),
    { w: W, d: D, h: H } = plan,
    { night } = evening,
    light = roomLight(renderer, budget, new T.Vector3(2 * W, H, 2 * D), {
      box: new T.Box3(new T.Vector3(-W, 0, -D), new T.Vector3(W, H, D)),
      eye: new T.Vector3(0, 1.6, 0),
    });
  scene.add(people);
  // One map of the shadows of the sun does for all pictures. Low does without the sun.
  const ray = budget.cascades ? sunOf(plan, night) : null;
  // Whoever sits beside the window is in the sun, and nobody else.
  if (ray) people.traverse((o) => void (o.receiveShadow = true));
  if (ray) {
    const sun = new T.DirectionalLight(0xffe6c0, 3.6),
      reach = Math.hypot(W, D) + 1;
    sun.position.copy(ray).multiplyScalar(-18);
    sun.castShadow = true;
    sun.shadow.mapSize.setScalar(budget.shadowSize);
    sun.shadow.bias = -0.0004;
    sun.shadow.normalBias = 0.012;
    sun.shadow.radius = 2;
    Object.assign(sun.shadow.camera, { left: -reach, right: reach, top: reach, bottom: -reach, near: 1, far: 36 });
    scene.add(sun, sun.target);
    renderer.shadowMap.enabled = true;
    renderer.shadowMap.autoUpdate = false;
    renderer.shadowMap.needsUpdate = true;
  }
  const materials = new Set<T.Material>();
  scene.traverse((o) => o instanceof T.Mesh && (Array.isArray(o.material) ? o.material : [o.material]).forEach((m: T.Material) => materials.add(m)));
  for (const material of materials) if (material instanceof T.MeshStandardMaterial) light.lit(material);
  const faces: Glow[] = [];
  const face = (x: number, y: number, z: number, way: [number, number, number], area: number, colour: T.ColorRepresentation, dim = 1) =>
    faces.push({ at: new T.Vector3(x, y, z), way: new T.Vector3(...way), area, tone: tone(colour, dim) });
  const [cx, cz] = [(2 * W) / 3, (2 * D) / 4];
  for (let i = 0; i < 3; i++)
    for (let j = 0; j < 4; j++) {
      const [x, z] = [(i - 1) * cx, (j - 1.5) * cz];
      face(x, 0.35, z, [0, 1, 0], cx * cz, look.floor[0], 0.95);
      if ((i + j) % 2 === 0) face(x, H - 0.12, z, [0, -1, 0], 2 * cx * cz, look.ceiling, 0.9);
    }
  for (let i = 0; i < 3; i++) {
    face((i - 1) * cx, 1.6, -D + 0.15, [0, 0, 1], cx * 2.6, look.wall, 0.75);
    face((i - 1) * cx, 1.6, D - 0.15, [0, 0, -1], cx * 2, look.wall, 0.6);
  }
  for (let i = 0; i < 4; i++) for (const e of [-1, 1]) face(e * (W - 0.15), 1.6, (i - 1.5) * cz, [-e, 0, 0], cz * 2.5, look.wall, 0.72);
  if (ray) {
    // Where the sun lands, the floor shines back.
    for (const h of plan.holes) {
      const way = new T.Vector3(sin(facing[h.wall]), 0, cos(facing[h.wall])),
        enters = ray.dot(way);
      if (enters < 0.1) continue;
      const [x, z] = place([W, D], h.wall, h.c, 0),
        y = (h.low + h.high) / 2,
        far = (y - 0.05) / -ray.y;
      const at = new T.Vector3(T.MathUtils.clamp(x + ray.x * far, 0.2 - W, W - 0.2), 0.3, T.MathUtils.clamp(z + ray.z * far, 0.2 - D, D - 0.2));
      lamps.push({ at, way: new T.Vector3(0, 1, 0), area: (h.width * (h.high - h.low) * enters) / -ray.y, tone: tone(look.floor[0], 1.9) });
    }
  }
  // Low puts the light on the screen without the grade, and its tone curve turns warm lamps orange.
  if (!budget.cascades && night) for (const { tone: c } of lamps) c.lerp(new T.Color().setScalar(0.3 * c.r + 0.59 * c.g + 0.11 * c.b), 0.4);
  await light.compiled(scene);
  if (wanted()) {
    light.light(scene, lamps, faces, H - 0.5);
    // In the reflections the lamps are as strong as they are. To the eye they are only white.
    power.z = night ? 12 : 8;
    people.visible = false;
    light.mirror(scene);
    people.visible = true;
    power.z = night ? 1.25 : 1.5;
    await light.compiled(scene);
  }
  return {
    scene,
    moves: (time: number) => moving.forEach((m) => m(time)),
    look: () => ({ grade: night ? (budget.cascades ? grades.night : { ...grades.night, exposure: 1.75 }) : ray ? grades.sun : grades.day, glow: night ? 0.07 : 0.035 }),
    /** So many lamps and faces, for a look at what it costs. */
    lamps: lamps.length + faces.length,
    dispose() {
      maps.forEach((map) => map.dispose());
      light.dispose();
    },
  };
}
