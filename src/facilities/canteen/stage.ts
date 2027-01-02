import * as T from "three";
import { Structure } from "../estate/architecture";
import type { EstateBudget } from "../estate/budget";
import { contact } from "../estate/dressingRoom";
import type { Palette } from "../estate/materials";
import { casts, roomLight, type Glow } from "../estate/roomLight";
import { ink, stamp } from "../../screens/career/live/three/brand";
import { randomStream, texture } from "../../screens/career/live/three/surfaces";
import { ground, type Club } from "../../talk/press3d/board";
import { Parts } from "../../talk/press3d/props";
import { BIG, COUNTER, ROOM, SEAT, SMALL, TOP, type Setting } from "./plan";
import { chair } from "./things";

// The canteen of the club: the counter with the kitchen behind it, the tables,
// and windows to the training pitch. A higher level is a finer room, and a
// kitchen that nobody repairs looks like it.

const { w: W, d: D, h: H } = ROOM;
const tone = (colour: T.ColorRepresentation, power = 1) => new T.Color(colour).multiplyScalar(power);

export interface Look {
  club: Club;
  /** 1 to 5 */
  level: number;
  /** 0 to 100 */
  condition: number;
}

/** What each level is made of. */
const styles = [
  { floor: 0x6f7873, wall: 0xcfc9b6, low: 0x8b9a92, top: 0xd9d6ca, leg: 0x8d9397, shell: 0x6b7478, tray: 0x7a5a3c, counter: 0xb9bcba },
  { floor: 0x7e868a, wall: 0xd3cfc3, low: 0x7d8f98, top: 0xdcdad2, leg: 0x8d9397, shell: 0x50606c, tray: 0x5a6a70, counter: 0xc4c6c3 },
  { floor: 0xa9a69c, wall: 0xd6d3c9, low: 0xb9b5a8, top: 0xb98f5e, leg: 0x5c6165, shell: 0xe0ddd4, tray: 0x4a5157, counter: 0xd5d3ca },
  { floor: 0x9a7a55, wall: 0xd8d4c8, low: 0xa9845a, top: 0xa87b4b, leg: 0x22262a, shell: 0xe3e0d8, tray: 0x33383d, counter: 0x2b3238 },
  { floor: 0x8a6a48, wall: 0xdad7cd, low: 0x8f6a44, top: 0x8f6238, leg: 0x1c1f22, shell: 0xe6e3db, tray: 0x24282c, counter: 0x1f262c },
];

/** Three windows, or one wall of glass. */
const windows = (level: number) => (level >= 4 ? { low: 0.12, high: 2.72 } : level === 3 ? { low: 0.6, high: 2.5 } : { low: 1.0, high: 2.3 });
const bays = [-1.75, 1.35, 4.05],
  bay = 2.5;

/** The training pitch on a bright day, as it looks from here. */
function outside({ primary }: Club) {
  return texture(2048, 768, (g) => {
    const horizon = 300;
    const sky = g.createLinearGradient(0, 0, 0, horizon);
    sky.addColorStop(0, "#7fa9d4");
    sky.addColorStop(1, "#dfe9ee");
    g.fillStyle = sky;
    g.fillRect(0, 0, 2048, horizon);
    const random = randomStream(9173);
    g.filter = "blur(9px)";
    for (let i = 0; i < 46; i++) {
      g.fillStyle = `rgba(255,255,255,${0.14 + 0.2 * random()})`;
      g.beginPath();
      g.ellipse(random() * 2048, 30 + random() * 120, 60 + random() * 150, 10 + random() * 22, 0, 0, 7);
      g.fill();
    }
    g.filter = "blur(1.2px)";
    for (const [n, base, tall, tones] of [[120, 302, 62, ["#6d8777", "#7b9382", "#60796b"]], [90, 318, 50, ["#3f5b38", "#4c6a3f", "#35502f", "#58753f"]]] as const)
      for (let i = 0; i < n; i++) {
        const r = tall * (0.35 + 0.4 * random());
        g.fillStyle = tones[Math.floor(random() * tones.length)];
        g.beginPath();
        g.ellipse((i + random()) * (2048 / n), base - r * 0.7, r * 0.62, r, 0, 0, 7);
        g.fill();
      }
    // The lawn with the bands of the mower, which run away from the window
    g.fillStyle = "#5d8236";
    g.fillRect(0, 312, 2048, 456);
    for (let i = -60; i < 60; i += 2) {
      g.fillStyle = "rgba(120,160,70,.42)";
      g.beginPath();
      g.moveTo(1024 + i * 24, 312);
      g.lineTo(1024 + (i + 1) * 24, 312);
      g.lineTo(1024 + (i + 1) * 120, 768);
      g.lineTo(1024 + i * 120, 768);
      g.fill();
    }
    g.strokeStyle = "rgba(240,243,236,.9)";
    const line = (wide: number, ...points: [number, number][]) => {
      g.lineWidth = wide;
      g.beginPath();
      points.forEach(([x, y], i) => (i ? g.lineTo(x, y) : g.moveTo(x, y)));
      g.stroke();
    };
    line(2, [120, 342], [1930, 342]);
    line(4, [-700, 560], [2750, 560]);
    line(2.5, [1010, 342], [980, 560]);
    for (const [x, k] of [[330, 1], [1640, 1]] as const) line(3.2 * k, [x - 46, 352], [x - 46, 322], [x + 46, 322], [x + 46, 352]);
    // Boards in the colour of the club
    g.fillStyle = primary;
    for (let i = 0; i < 9; i++) g.fillRect(260 + i * 170, 331, 150, 7);
  });
}

/** Chalk on black: what the kitchen cooks today. */
const menu = (title: string, lines: string[]) =>
  texture(768, 384, (g) => {
    g.fillStyle = "#1b1e20";
    g.fillRect(0, 0, 768, 384);
    g.strokeStyle = "rgba(240,238,230,.4)";
    g.lineWidth = 3;
    g.strokeRect(14, 14, 740, 356);
    g.textAlign = "center";
    g.textBaseline = "middle";
    g.fillStyle = "#f0eee4";
    g.font = "700 54px sans-serif";
    g.fillText(title, 384, 72, 690);
    g.font = "500 38px sans-serif";
    lines.forEach((l, i) => g.fillText(l, 384, 154 + i * 62, 690));
  });

/** The crest on its own, or nothing. */
function crestOf({ brand }: Club) {
  if (!brand?.crest) return undefined;
  const map = texture(512, 512, (g) => stamp(g, brand.crest!, 256, 256, 500, 500, ["#d8d4c8"]));
  return map;
}

function furnish({ club, level, condition }: Look, tables: Setting[], palette: Palette, things: T.Material) {
  const style = styles[level - 1],
    fine = level >= 3,
    best = level >= 4,
    main = ground(club),
    worn = Math.max(0, 85 - condition) / 85;
  const power = { value: new T.Vector3(0, 0, 1) },
    nothing = new T.DataTexture(new Uint8Array(4), 1, 1);
  nothing.needsUpdate = true;
  const s = new Structure({ ...palette, ...palette.indoors({ coatRooms: power, printMap: { value: nothing }, printTone: { value: tone(0xffffff) } }) }, 0.02 + 0.5 * worn);
  const { box: b, use, pipe } = s;
  const lamps: Glow[] = [],
    feet: Parameters<typeof contact>[0] = [],
    maps: T.Texture[] = [nothing];
  const show = (map: T.Texture, geometry: T.BufferGeometry, options: T.MeshStandardMaterialParameters = {}) => {
    maps.push(map);
    s.root.add(new T.Mesh(geometry, new T.MeshStandardMaterial({ map, roughness: 0.65, metalness: 0, ...options })));
  };

  // ---------------------------------------------------------- floor and walls
  // The walls end above the ceiling, or the light outside shows through the gap.
  const top = H + 0.1;
  const view = windows(level);
  s.noShadow(() => {
    if (best) {
      use("timber");
      const board = 0.2;
      for (let i = 0; i * board < 2 * W; i++) {
        const x = -W + (i + 0.5) * board,
          shift = ((i * 0.618) % 1) * 2.2;
        for (let z = -D - shift; z < D; z += 2.2) {
          const [z0, z1] = [Math.max(-D, z), Math.min(D, z + 2.2)];
          if (z1 - z0 > 0.02) b(x, -0.05, (z0 + z1) / 2, board - 0.003, 0.1, z1 - z0 - 0.003, tone(style.floor, 0.86 + 0.28 * Math.abs(Math.sin(i * 12.9 + z * 7.7))));
        }
      }
    } else {
      use(fine ? "tile" : "rubber");
      const size = fine ? 0.8 : 0.6;
      for (let i = 0; i < (2 * W) / size; i++)
        for (let j = 0; j < (2 * D) / size; j++) b(-W + (i + 0.5) * size, -0.05, -D + (j + 0.5) * size, size - 0.004, 0.1, size - 0.004, tone(style.floor, 0.95 + 0.1 * Math.abs(Math.sin(i * 31.7 + j * 17.3))));
    }
    use("paint");
    b(0, -0.07, 0, 2 * W + 0.3, 0.1, 2 * D + 0.3, 0x2c3032);
    b(-W - 0.075, top / 2, 0, 0.15, top, 2 * D + 0.3, style.wall);
    for (const e of [-1, 1]) b(0, top / 2, e * (D + 0.075), 2 * W + 0.3, top, 0.15, style.wall);
    // Lower half of the walls, where chairs knock against it
    use(best ? "timber" : "paint");
    const panel = best ? 0.32 : 1.6;
    for (let z = -D + 2.2; z < D - 0.01; z += panel) b(-W + 0.012, 0.56, z + panel / 2, 0.024, 1.12, panel - (best ? 0.012 : 0), style.low);
    for (let x = -W; x < W - 0.01; x += panel) b(x + panel / 2, 0.56, D - 0.012, panel - (best ? 0.012 : 0), 1.12, 0.024, style.low);
    use("paint");
    b(-W + 0.014, 1.15, 1.1, 0.028, 0.05, 2 * D - 2.2, main);
    b(0, 1.15, D - 0.014, 2 * W, 0.05, 0.028, main);
  });

  // ---------------------------------------------------------- windows
  const sill = 0.16,
    { wear } = s;
  // These are many pieces. Worn edges would show where they meet.
  s.wear = 0;
  use("paint");
  s.noShadow(() => {
    const edge = [-D - 0.15, ...bays.flatMap((z) => [z - bay / 2, z + bay / 2]), D + 0.15];
    for (let i = 0; i < edge.length; i += 2) b(W + 0.075, top / 2, (edge[i] + edge[i + 1]) / 2, 0.15, top, edge[i + 1] - edge[i], style.wall);
    for (const z of bays) {
      b(W + 0.075, view.low / 2, z, 0.15, view.low, bay, style.wall);
      b(W + 0.075, (view.high + top) / 2, z, 0.15, top - view.high, bay, style.wall);
      b(W - 0.03, view.low - 0.015, z, sill, 0.03, bay + 0.1, best ? 0x22262a : 0xe4e2da);
      const frame = best ? 0x22262a : 0xe9e8e3,
        tall = view.high - view.low;
      for (const u of [-1, 0, 1]) b(W + 0.05, view.low + tall / 2, z + u * (bay / 2 - 0.025), 0.06, tall, 0.05, frame);
      for (const y of [view.low + 0.025, view.high - 0.025]) b(W + 0.05, y, z, 0.06, 0.05, bay, frame);
    }
  });
  s.wear = wear;
  const far = 26;
  const scene = new T.Scene();
  const picture = outside(club);
  maps.push(picture);
  // The horizon is as high as the eyes.
  const wide = 92,
    tall = (wide * 768) / 2048;
  const land = new T.Mesh(new T.PlaneGeometry(wide, tall).rotateY(-Math.PI / 2).translate(W + far, 1.9 - tall * (0.5 - 305 / 768), 0), new T.MeshBasicMaterial({ map: picture, color: tone(0xffffff, 1.25) }));
  s.root.add(land);
  for (const z of bays)
    for (let i = 0; i < 3; i++)
      for (let j = 0; j < 2; j++) {
        const high = (view.high - view.low) / 2;
        // Above: the sky. Below: the lawn.
        lamps.push({ at: new T.Vector3(W - 0.09, view.low + (j + 0.5) * high, z + ((i + 0.5) / 3 - 0.5) * bay), way: new T.Vector3(-1, j ? -0.28 : 0.1, 0).normalize(), area: (bay / 3) * high, tone: j ? tone(0xdbe9ff, 3.4) : tone(0xe3ecd2, 1.7) });
      }

  // ---------------------------------------------------------- ceiling
  const panels = [-4.2, 0, 4.2].flatMap((x) => [-2.3, 0.7, 3.7].map((z) => [x, z] as const));
  s.noShadow(() => {
    use("paint");
    b(0, H + 0.1, 0, 2 * W + 0.3, 0.02, 2 * D + 0.3, 0x14161a);
    if (best) b(0, H + 0.02, 0, 2 * W, 0.04, 2 * D, 0xd6d4cb);
    else {
      const size = 0.6;
      use("render");
      for (let i = -11; i < 11; i++)
        for (let j = -10; j < 10; j++) {
          const [x, z] = [(i + 0.5) * size, (j + 0.5) * size],
            [x0, x1, z0, z1] = [Math.max(-W, x - 0.3), Math.min(W, x + 0.3), Math.max(-D, z - 0.3), Math.min(D, z + 0.3)];
          if (x1 - x0 < 0.03 || z1 - z0 < 0.03) continue;
          const stain = worn > 0.45 && Math.abs(Math.sin(i * 7.3 + j * 3.1)) < 0.06 ? 0.78 : 1;
          b((x0 + x1) / 2, H + 0.02, (z0 + z1) / 2, x1 - x0 - 0.016, 0.016, z1 - z0 - 0.016, tone(0xd3d1c6, stain * (0.97 + 0.05 * Math.abs(Math.sin(i * 31.7 + j * 17.3)))));
        }
      use("steel");
      for (let i = -10; i < 11; i++) b(i * size, H + 0.006, 0, 0.022, 0.012, 2 * D, 0xd6d7d2);
      for (let j = -9; j < 10; j++) b(0, H + 0.0055, j * size, 2 * W, 0.012, 0.022, 0xd6d7d2);
    }
  });
  const sheet = best ? { w: 2.6, d: 0.09 } : { w: 1.18, d: 0.58 };
  panels.forEach(([x, z], i) => {
    // In a room that nobody looks after, one of them is dark.
    const broken = worn > 0.55 && i === 4;
    s.noShadow(() => (broken ? (use("paint"), b(x, H - 0.002, z, sheet.w, 0.014, sheet.d, 0x8d8c84)) : s.lamp(0.85, x, H - 0.002, z, sheet.w, 0.014, sheet.d, 0xfff3e2)));
    if (broken) return;
    for (let k = 0; k < 3; k++)
      lamps.push({ at: new T.Vector3(x + ((k + 0.5) / 3 - 0.5) * sheet.w, H - 0.02, z), way: new T.Vector3(0, -1, 0), area: (best ? 0.42 : sheet.w * sheet.d) / 3, tone: tone(0xfff1de, 15) });
  });
  // Lamps over the tables
  if (best)
    for (const t of tables) {
      if (t.small) continue;
      for (const e of level > 4 ? [-0.45, 0.45] : [0]) {
        const [x, z, y] = [t.x, t.z + e, 2.12];
        s.noShadow(() => {
          use("steel");
          pipe([x, y + 0.2, z], [x, H, z], 0.005, 0x1a1c1f);
          s.shape(new T.LatheGeometry([[0.02, 0.2], [0.032, 0.19], [0.115, 0.02], [0.12, 0], [0.112, 0.004], [0.028, 0.175]].map(([r, h]) => new T.Vector2(r, h)), 32).translate(x, y, z), "paint", level > 4 ? 0x1d2124 : main, 0);
          s.lamp(0.9, x, y + 0.05, z, 0.07, 0.07, 0.07, 0xffe6bd);
        });
        lamps.push({ at: new T.Vector3(x, y - 0.01, z), way: new T.Vector3(0, -1, 0), area: 0.06, tone: tone(0xffe0b4, level > 4 ? 30 : 42) });
      }
    }

  // ---------------------------------------------------------- the counter and the kitchen
  const { front, back, left, right, height } = COUNTER,
    middle = (left + right) / 2,
    long = right - left,
    deep = front - back;
  use(best ? "timber" : "paint");
  const planks = Math.round(long / (best ? 0.16 : 0.92));
  for (let i = 0; i < planks; i++) b(left + ((i + 0.5) * long) / planks, height / 2, front - 0.03, long / planks - 0.008, height - 0.12, 0.04, style.counter);
  use("paint");
  b(middle, 0.06, front - 0.07, long - 0.04, 0.12, 0.05, 0x1b1e20);
  b(middle, height - 0.1, front - 0.005, long, 0.06, 0.012, main);
  for (const e of [-1, 1]) b(middle + (e * (long - 0.05)) / 2, height / 2, (front + back) / 2, 0.05, height - 0.04, deep - 0.06, style.counter);
  use("steel");
  b(middle, height - 0.02, (front + back) / 2, long + 0.04, 0.04, deep + 0.02, 0xaeb3b5);
  // Rails for the trays
  for (const z of [0.09, 0.2, 0.31]) pipe([left, height - 0.06, front + z], [right, height - 0.06, front + z], 0.011, 0xb4b9bb);
  for (let x = left + 0.3; x < right; x += 1.35) b(x, height - 0.09, front + 0.19, 0.03, 0.03, 0.36, 0x9aa0a3);
  // The glass over the food stands on posts, with a warm lamp along its top.
  const guard = { from: left + 0.55, to: right - 0.95, y: 1.36 };
  for (let k = 0; k <= 3; k++) {
    const x = guard.from + ((guard.to - guard.from) * k) / 3;
    pipe([x, height, front - 0.14], [x, guard.y, front - 0.14], 0.011, 0xb4b9bb);
  }
  const span = guard.to - guard.from,
    centre = (guard.from + guard.to) / 2;
  s.noShadow(() => {
    use("steel");
    b(centre, guard.y + 0.012, front - 0.24, span + 0.06, 0.024, 0.28, 0x9da2a5);
    s.lamp(0.8, centre, guard.y - 0.006, front - 0.24, span - 0.1, 0.012, 0.05, 0xffd49a);
  });
  for (let k = 0; k < 4; k++) lamps.push({ at: new T.Vector3(guard.from + ((k + 0.5) * span) / 4, guard.y - 0.02, front - 0.27), way: new T.Vector3(0, -1, 0), area: 0.05, tone: tone(0xffc98a, 10) });
  const pane = new T.Mesh(new T.PlaneGeometry(span, 0.26).rotateX(-0.12).translate(centre, guard.y - 0.13, front - 0.12), new T.MeshBasicMaterial({ color: 0xdfeaea, transparent: true, opacity: 0.1, depthWrite: false }));
  s.root.add(pane);

  // Behind it: tiles, a hood, the ovens and a shelf with plates
  s.noShadow(() => {
    use("tile");
    const size = 0.3;
    for (let i = 0; i < Math.round((right - left + 0.9) / size); i++)
      for (let j = 0; j < 7; j++) b(left - 0.45 + (i + 0.5) * size, 0.15 + (j + 0.5) * size, -D + 0.012, size - 0.005, size - 0.005, 0.024, tone(best ? 0xc9cdca : 0xd9dbd6, 0.95 + 0.08 * Math.abs(Math.sin(i * 5.1 + j * 9.7))));
  });
  use("steel");
  b(middle, 0.45, -D + 0.3, long, 0.86, 0.54, 0xa3a9ac);
  b(middle, 0.9, -D + 0.31, long + 0.02, 0.04, 0.58, 0xb6bbbd);
  for (let i = 0; i < 7; i++) {
    const x = left + ((i + 0.5) * long) / 7;
    use("paint");
    b(x, 0.47, -D + 0.575, long / 7 - 0.07, 0.6, 0.012, i % 3 === 1 ? 0x181a1c : 0x8f9698);
    use("steel");
    b(x, 0.79, -D + 0.6, long / 7 - 0.2, 0.02, 0.03, 0xc9cdce);
  }
  s.noShadow(() => {
    use("steel");
    b(-0.6, 2.28, -D + 0.42, 3.3, 0.42, 0.8, 0xa7adb0);
    b(-0.6, 2.06, -D + 0.44, 3.4, 0.03, 0.86, 0xc4c9ca);
    b(-0.6, 2.75, -D + 0.3, 0.7, 0.56, 0.5, 0x9ca2a5);
    s.lamp(0.7, -0.6, 2.04, -D + 0.5, 2.4, 0.012, 0.08, 0xfff2dd);
    for (const x of [-3.3, 2.2]) b(x, 1.62, -D + 0.17, 1.5, 0.03, 0.3, 0xb6bbbd);
  });
  for (const x of [-2.6, -0.6, 1.4]) lamps.push({ at: new T.Vector3(x, 2.02, -D + 0.62), way: new T.Vector3(0, -1, 0), area: 0.22, tone: tone(0xfff0da, 8) });

  // What it serves, over the heads of the cooks
  const boards: [string, string[]][] = [
    ["Main dishes", ["Pasta with tomato sauce", "Chicken, rice and greens", "Salmon, potatoes, broccoli"]],
    ["Lighter", ["Egg salad", "Vegetable soup", "Wholemeal bread"]],
    ["After", ["Fresh fruit", "Yoghurt with berries", fine ? "Coffee from the bar" : "Tea and coffee"]],
  ];
  boards.slice(0, fine ? 3 : 2).forEach(([title, lines], i, all) => {
    const x = middle + (i - (all.length - 1) / 2) * 1.75;
    use("paint");
    s.noShadow(() => b(x, 2.62, back + 0.25, 1.5, 0.76, 0.03, best ? 0x5b4229 : 0x2a2d30));
    use("steel");
    for (const e of [-1, 1]) pipe([x + e * 0.6, 3, back + 0.25], [x + e * 0.6, H, back + 0.25], 0.006, 0x3a3e41);
    show(menu(title, lines), new T.PlaneGeometry(1.43, 0.7).translate(x, 2.62, back + 0.267));
  });

  // ---------------------------------------------------------- both corners beside the kitchen
  const bar = { x: 4.85, z: -D + 0.34, w: 2.5 };
  use(best ? "timber" : "paint");
  b(bar.x, 0.44, bar.z, bar.w, 0.84, 0.58, best ? style.low : 0x9ca3a4);
  use(fine ? "concrete" : "paint");
  b(bar.x, 0.88, bar.z, bar.w + 0.06, 0.04, 0.64, fine ? 0x3b4044 : 0xd2d0c8);
  use("paint");
  for (let i = 0; i < 4; i++) s.noShadow(() => b(bar.x + (i - 1.5) * (bar.w / 4), 0.45, bar.z + 0.296, bar.w / 4 - 0.02, 0.74, 0.012, best ? 0x232a30 : 0xb9bdbb));
  const crest = crestOf(club);
  if (crest) show(crest, new T.PlaneGeometry(1.15, 1.15).translate(-5.45, 1.95, -D + 0.02), { roughness: 0.6, alphaTest: 0.5 });
  use("paint");
  s.noShadow(() => {
    // A door to the kitchen
    for (const e of [-1, 1]) b(-5.45 + e * 0.46, 0.98, -D + 0.03, 0.06, 1.96, 0.05, 0x3a4044);
    if (!crest) b(-5.45, 1.95, -D + 0.02, 1, 0.14, 0.02, main);
  });
  if (fine) {
    // The name of the club along the wall with the crests, for those who look back
    const letters = texture(1024, 128, (g) => {
      g.fillStyle = main;
      g.fillRect(0, 0, 1024, 128);
      g.fillStyle = ink(main);
      g.textAlign = "center";
      g.textBaseline = "middle";
      g.font = "800 74px sans-serif";
      g.fillText(club.name.toUpperCase(), 512, 68, 960);
    });
    show(letters, new T.PlaneGeometry(4.4, 0.55).rotateY(Math.PI / 2).translate(-W + 0.03, 2.1, 0.6));
  }

  // ---------------------------------------------------------- tables
  for (const t of tables) {
    const size = t.small ? SMALL : BIG,
      { x, z } = t;
    use(fine ? "timber" : "paint");
    b(x, TOP - 0.0125, z, size.width, 0.025, size.long, style.top);
    use("steel");
    const [hx, hz] = [size.width / 2 - 0.06, size.long / 2 - 0.1];
    if (best && !t.small)
      for (const e of [-1, 1]) {
        for (const u of [-1, 1]) pipe([x + u * 0.1, TOP - 0.03, z + e * (hz - 0.14)], [x + u * hx, 0.01, z + e * (hz - 0.14)], 0.017, style.leg);
        b(x, TOP - 0.035, z + e * (hz - 0.14), 2 * hx, 0.02, 0.05, style.leg);
      }
    else if (t.small) {
      pipe([x, 0.02, z], [x, TOP - 0.03, z], 0.032, style.leg);
      b(x, 0.012, z, 0.46, 0.02, 0.46, style.leg);
    } else for (const e of [-1, 1]) for (const u of [-1, 1]) pipe([x + e * hx, 0, z + u * hz], [x + e * hx, TOP - 0.025, z + u * hz], 0.016, style.leg);
    feet.push([x, z, size.width + 0.5, size.long + 0.5]);
  }
  feet.push([middle, (front + back) / 2 + 0.05, long + 0.3, deep + 0.4], [bar.x, bar.z + 0.1, bar.w + 0.3, 0.9]);
  s.finish(scene);

  // ---------------------------------------------------------- small things
  const p = new Parts(),
    random = randomStream(4177);
  // Trays of hot food under the lamps
  const pans = 6;
  for (let i = 0; i < pans; i++) {
    const x = guard.from + ((i + 0.5) * span) / pans,
      z = front - 0.34;
    p.box([0.46, 0.05, 0.34], 0x8f9598, [x, height + 0.024, z], undefined, 0.3, 0.1);
    const colours = [[0xb97a3a, 0xc98f4d], [0xe2c27c, 0xd8b265], [0x4f7d2c, 0x6d9a38], [0xf1ecdc, 0xe6dfc9], [0xa5301c, 0xb84a26], [0xe3c76f, 0xd5b457]][i];
    for (let k = 0; k < 60; k++) p.add(new T.IcosahedronGeometry(0.022 + 0.01 * random(), 1).scale(1, 0.6, 1), colours[k % 2], [x + (random() - 0.5) * 0.38, height + 0.05 + 0.012 * random(), z + (random() - 0.5) * 0.27], [random(), random() * 6, 0], 0.45);
  }
  /** Plates or bowls one on the other. */
  const stack = (x: number, y: number, z: number, n: number, r: number) => {
    for (let i = 0; i < n; i++) p.turned([[0, 0], [r * 0.6, 0], [r, 0.014], [r, 0.017], [0, 0.006]], 0xe6e5df, [x, y + i * 0.0085, z], undefined, 0.25, 24);
  };
  stack(right - 0.62, height + 0.001, front - 0.3, 16, 0.125);
  stack(right - 0.3, height + 0.001, front - 0.3, 11, 0.1);
  for (let k = 0; k < 9; k++) p.box([0.44, 0.011, 0.32], style.tray, [left + 0.26, height + 0.008 + k * 0.0135, front - 0.26], [0, 0.02 * Math.sin(k * 3), 0], 0.6, 0.4);
  for (const x of [-3.3, 2.2]) for (let i = 0; i < 4; i++) stack(x - 0.5 + i * 0.33, 1.636, -D + 0.17, 6 + ((i * 5) % 7), 0.1);
  for (const [x, r, tall_] of [[-1.5, 0.15, 0.2], [-0.95, 0.12, 0.15], [0.15, 0.16, 0.24]]) {
    p.rod(r, r, tall_, 0xa9aeb0, [x, 0.92 + tall_ / 2, -D + 0.32], undefined, 0.25, 30);
    for (const e of [-1, 1]) p.add(new T.TorusGeometry(0.03, 0.007, 6, 12), 0x3a3d40, [x + e * (r + 0.012), 0.92 + tall_ * 0.75, -D + 0.32], undefined, 0.5);
  }
  // The bar: coffee, cups, fruit and water
  const y = 0.9;
  if (fine) {
    p.box([0.72, 0.42, 0.44], 0x2a2d30, [bar.x - 0.62, y + 0.23, bar.z], undefined, 0.3, 0.08);
    p.box([0.74, 0.05, 0.46], 0xb4b8ba, [bar.x - 0.62, y + 0.45, bar.z], undefined, 0.25, 0.3);
    p.box([0.62, 0.02, 0.2], 0x8e9497, [bar.x - 0.62, y + 0.05, bar.z + 0.2], undefined, 0.3, 0.2);
    for (const e of [-1, 1]) {
      p.rod(0.03, 0.03, 0.05, 0xb4b8ba, [bar.x - 0.62 + e * 0.17, y + 0.25, bar.z + 0.24], undefined, 0.25);
      p.rod(0.011, 0.014, 0.15, 0x17191b, [bar.x - 0.62 + e * 0.17, y + 0.235, bar.z + 0.33], [1.45, 0, 0], 0.5);
    }
    for (let i = 0; i < 12; i++) p.turned([[0, 0], [0.024, 0], [0.036, 0.055], [0.033, 0.055], [0.022, 0.006], [0, 0.005]], 0xecebe5, [bar.x - 0.86 + (i % 6) * 0.095, y + 0.477, bar.z - 0.08 + Math.floor(i / 6) * 0.1], undefined, 0.25, 16);
  } else p.rod(0.14, 0.14, 0.42, 0xa9aeb0, [bar.x - 0.7, y + 0.22, bar.z], undefined, 0.28, 28);
  p.turned([[0, 0], [0.07, 0], [0.17, 0.08], [0.165, 0.083], [0.07, 0.01], [0, 0.01]], best ? 0x6b4a2c : 0xd9d6ca, [bar.x + 0.2, y, bar.z + 0.02], undefined, 0.5, 30);
  for (let i = 0; i < 15; i++) {
    const a = i * 2.4,
      r = i < 9 ? 0.1 : 0.05;
    p.add(new T.SphereGeometry(0.037, 14, 10), [0xc23a2c, 0xe39a2d, 0x86ab3c][i % 3], [bar.x + 0.2 + Math.sin(a) * r, y + (i < 9 ? 0.07 : 0.115), bar.z + 0.02 + Math.cos(a) * r], undefined, 0.35);
  }
  for (let i = 0; i < 3; i++) {
    const at: [number, number, number] = [bar.x + 0.62 + i * 0.2, y, bar.z + 0.02 * (i % 2)];
    p.turned([[0, 0.004], [0.058, 0], [0.064, 0.15], [0.05, 0.21], [0.055, 0.25], [0.051, 0.25], [0.046, 0.21], [0.058, 0.15], [0, 0.15]], 0xa9bfc8, at, undefined, 0.07, 26);
  }
  // Salt, pepper and napkins in the middle of the tables that somebody uses
  for (const t of tables) {
    if (t.small) continue;
    const at = (dx: number, dz: number, up = 0): [number, number, number] => [t.x + dx, TOP + up, t.z + dz];
    p.box([0.1, 0.07, 0.1], best ? 0x2a2e32 : 0x9ea4a6, at(0, -0.31, 0.035), undefined, 0.4, 0.15);
    p.box([0.085, 0.006, 0.085], 0xf3f2ec, at(0, -0.31, 0.072), undefined, 0.9, 0);
    for (const e of [-1, 1]) {
      p.rod(0.015, 0.018, 0.065, e > 0 ? 0xe9e8e2 : 0x33302c, at(e * 0.022, 0.31, 0.033), undefined, 0.3, 14);
      p.add(new T.SphereGeometry(0.0155, 12, 8), 0xb4b8ba, at(e * 0.022, 0.31, 0.068), undefined, 0.25);
    }
  }
  // Plants, from the fourth level on
  if (best)
    for (const [x, z] of [[W - 0.5, -3.55], [W - 0.45, D - 0.45], [-W + 0.45, -3.1], ...(level > 4 ? [[W - 0.4, -0.2], [-W + 0.42, 0.5]] : [])]) {
      p.turned([[0, 0], [0.17, 0], [0.21, 0.4], [0.19, 0.4], [0.18, 0.35], [0, 0.35]], level > 4 ? 0x24292d : 0xd7d4ca, [x, 0, z], undefined, 0.6, 30);
      for (let i = 0; i < 26; i++) {
        const a = i * 2.4 + random(),
          k = i / 26,
          lean = 0.95 - 0.75 * k,
          leaf = new T.SphereGeometry(0.075, 8, 6).scale(0.8, 1.75, 0.16).translate(0, 0.14, 0);
        const up = 0.55 + 0.75 * k;
        p.add(leaf, [0x3d6a34, 0x4d7d3c, 0x325a2e][i % 3], [x + Math.sin(a) * 0.18 * (1 - 0.5 * k), up, z + Math.cos(a) * 0.18 * (1 - 0.5 * k)], [lean, a, 0], 0.5);
      }
      for (let i = 0; i < 5; i++) p.rod(0.007, 0.01, 0.85, 0x5d6b3a, [x + 0.04 * Math.sin(i * 1.3), 0.75, z + 0.04 * Math.cos(i * 1.3)], [0.08 * Math.sin(i), 0, 0.08 * Math.cos(i)], 0.7, 6);
      feet.push([x, z, 0.65, 0.65]);
    }
  const small = new T.Mesh(p.geometry(), things);
  scene.add(small);

  // Chairs that nobody moves, and those of the people, which slide
  const every = tables.flatMap((t) => [...t.chairs.map((c) => ({ c, taken: true })), ...[...t.free, t.mine].map((c) => ({ c, taken: false }))]);
  const shell = level === 2 ? new T.Color(main).lerp(new T.Color(0x8b9296), 0.35) : new T.Color(style.shell);
  const chairs = new T.InstancedMesh(chair(shell, style.leg, SEAT), things, every.length);
  const place = new T.Matrix4();
  const put = (i: number, back: number) => {
    const { x, z, yaw } = every[i].c;
    chairs.setMatrixAt(i, place.makeRotationY(yaw).setPosition(x - Math.sin(yaw) * back, 0, z - Math.cos(yaw) * back));
    chairs.instanceMatrix.needsUpdate = true;
  };
  every.forEach(({ c, taken }, i) => {
    put(i, 0);
    if (taken) feet.push([c.x, c.z, 0.6, 0.6]);
    else feet.push([c.x, c.z, 0.5, 0.5]);
  });
  chairs.castShadow = true;
  chairs.frustumCulled = false;
  scene.add(chairs);
  small.castShadow = true;

  s.root.traverse((o) => o.castShadow && o.layers.enable(casts));
  for (const o of [small, chairs]) o.layers.enable(casts);
  scene.add(contact(feet));
  return {
    ...{ scene, lamps, power: power.value, maps, tray: style.tray },
    /** Slides a chair back from its table, in metres. */
    slide(chair: Setting["mine"], back: number) {
      const i = every.findIndex(({ c }) => c === chair);
      if (i >= 0) put(i, back);
    },
    style,
  };
}

/** How the room looks at noon. */
const daylight = { exposure: 1.36, saturation: 1.04, lift: [0.001, 0.002, 0.003], gain: [1.01, 1, 0.99] };

/**
 * The canteen with its light. `people` get its light too, but are not there while it is worked out. The caller releases
 * the scene, and `dispose` frees the rest. It does no more work once the room is not `wanted`.
 */
export async function canteenRoom(renderer: T.WebGLRenderer, look: Look, tables: Setting[], palette: Palette, budget: EstateBudget, people: T.Object3D, things: T.Material, wanted: () => boolean) {
  const { scene, lamps, power, maps, style, slide } = furnish(look, tables, palette, things),
    light = roomLight(renderer, budget, new T.Vector3(2 * W, H, 2 * D), {
      box: new T.Box3(new T.Vector3(-W, 0, -D), new T.Vector3(W, H, D)),
      eye: new T.Vector3(0, 1.6, 0.5),
    });
  scene.add(people);
  const materials = new Set<T.Material>();
  scene.traverse((o) => o instanceof T.Mesh && materials.add(o.material));
  for (const material of materials) if (material instanceof T.MeshStandardMaterial) light.lit(material);
  const faces: Glow[] = [];
  const face = (x: number, y: number, z: number, way: [number, number, number], area: number, colour: T.ColorRepresentation, dim = 1) =>
    faces.push({ at: new T.Vector3(x, y, z), way: new T.Vector3(...way), area, tone: tone(colour, dim) });
  const [cx, cz] = [(2 * W) / 4, (2 * D) / 4];
  for (let i = 0; i < 4; i++)
    for (let j = 0; j < 4; j++) {
      const [x, z] = [(i - 1.5) * cx, (j - 1.5) * cz];
      // Tables and people are darker than the floor.
      face(x, 0.3, z, [0, 1, 0], cx * cz, style.floor, 0.85);
      if ((i + j) % 2 === 0) face(x, H - 0.02, z, [0, -1, 0], 2 * cx * cz, 0xcfcec6);
    }
  for (let i = 0; i < 4; i++) {
    face((i - 1.5) * cx, 1.5, D - 0.15, [0, 0, -1], cx * 2.7, style.wall, 0.8);
    face((i - 1.5) * cx, 1.7, -D + 0.7, [0, 0, 1], cx * 2.4, 0xaab0ae, 0.8);
    face(-W + 0.15, 1.5, (i - 1.5) * cz, [1, 0, 0], cz * 2.7, style.wall, 0.8);
  }
  await light.compiled(scene);
  if (wanted()) {
    light.light(scene, lamps, faces, 2.6);
    // In the reflections the lamps are as strong as they are. To the eye they are only white.
    power.z = 20;
    people.visible = false;
    light.mirror(scene);
    people.visible = true;
    power.z = 1.3;
    await light.compiled(scene);
  }
  return {
    scene,
    slide,
    tray: style.tray,
    look: () => ({ grade: daylight, glow: 0.035 }),
    dispose() {
      maps.forEach((map) => map.dispose());
      light.dispose();
    },
  };
}
