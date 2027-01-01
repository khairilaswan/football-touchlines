import * as T from "three";
import { Structure, type Point } from "../../facilities/estate/architecture";
import type { EstateBudget } from "../../facilities/estate/budget";
import { contact } from "../../facilities/estate/dressingRoom";
import { cushion } from "../../facilities/estate/kit";
import type { Palette } from "../../facilities/estate/materials";
import { casts, roomLight, type Glow } from "../../facilities/estate/roomLight";
import { backdrop, bottleLabel, ground, nameCard, tableFront, welcome, type Club } from "./board";
import { CHAIRS, GUEST, MANAGER, officerAt, ROOM, SEAT, STAGE, TABLE } from "./plan";
import { bottle, glass, Parts, recorder, standing, tally, television } from "./props";

// The press room of the club: a stage with the top table and the board with
// the sponsors, four rows of chairs, and the television at the back. It is
// built with the surfaces and the light of the club's estate.

const { w: W, d: D, h: H } = ROOM;
const top = STAGE.height + TABLE.height;

const tone = (colour: T.ColorRepresentation, power = 1) => new T.Color(colour).multiplyScalar(power);

export interface Show {
  club: Club;
  /** 1 to 100 */
  reputation: number;
  manager: string;
  /** Who sits beside the manager, if anybody. */
  guest?: { name: string; role: string };
  televisions: number;
  occasion: string;
  /** Outlets whose microphones and recorders are on the table. */
  outlets: { name: string; medium: string }[];
}

/** Colours of the cubes on the microphones. An outlet keeps its own, unless another one on the table has it already. */
const stations = ["#c8322b", "#1f4f9c", "#e0a526", "#1d1f23", "#2f7d4f", "#e9e9e4", "#6a3f8f", "#d9662b"];
function cubes(names: string[]) {
  const taken = new Set<number>();
  return names.map((name) => {
    let k = [...name].reduce((sum, c) => (sum * 31 + c.charCodeAt(0)) >>> 0, 7) % stations.length;
    while (taken.has(k) && taken.size < stations.length) k = (k + 1) % stations.length;
    taken.add(k);
    return stations[k];
  });
}

/** The room without anybody in it, and without its light. */
function furnish(show: Show, palette: Palette, pixels: number, things: T.Material) {
  const { club, reputation } = show,
    /** A club of the second division or better has a proper room. */
    fine = reputation >= 62,
    main = ground(club),
    aide = officerAt(!!show.guest);
  const power = { value: new T.Vector3(0, 0, 1) },
    nothing = new T.DataTexture(new Uint8Array(4), 1, 1);
  nothing.needsUpdate = true;
  const surfaces = { ...palette, ...palette.indoors({ coatRooms: power, printMap: { value: nothing }, printTone: { value: tone(0xffffff) } }) },
    s = new Structure(surfaces, fine ? 0.02 : 0.22);
  const { box: b, use, pipe } = s;
  const lamps: Glow[] = [],
    feet: Parameters<typeof contact>[0] = [],
    high: Parameters<typeof contact>[0] = [];
  const prints: [map: T.Texture, mesh: T.Mesh][] = [];
  /** A flat picture, and what it is printed on. */
  function print(map: T.Texture, geometry: T.BufferGeometry, rough = 0.62) {
    const mesh = new T.Mesh(geometry, new T.MeshStandardMaterial({ map, roughness: rough, metalness: 0 }));
    prints.push([map, mesh]);
    s.root.add(mesh);
  }

  // ---------------------------------------------------------- floor, walls
  const wall = fine ? 0x9aa0a4 : 0xc2beb1,
    low = fine ? 0x3a4046 : 0x858b8b;
  s.noShadow(() => {
    use("fabric");
    b(0, -0.06, 0, 2 * W + 0.3, 0.12, 2 * D + 0.3, fine ? 0x3d434a : 0x4b5358);
    use("paint");
    for (const e of [-1, 1]) {
      b(0, H / 2, e * (D + 0.075), 2 * W + 0.3, H, 0.15, wall);
      b(e * (W + 0.075), H / 2, 0, 0.15, H, 2 * D + 0.3, wall);
    }
    // Panels with felt on them keep the echo down.
    use(fine ? "fabric" : "paint");
    const long = 2 * D - 0.4,
      n = 7;
    for (const e of [-1, 1])
      for (let i = 0; i < n; i++) {
        const z = -D + 0.2 + ((i + 0.5) * long) / n;
        if (e > 0 && z < -D + 2.1) continue; // the door
        b(e * (W - 0.022), 1.42, z, 0.044, fine ? 2.1 : 1.0, long / n - 0.05, fine ? (i % 2 ? 0x454c54 : 0x50585f) : low);
      }
    use("rubber");
    for (const e of [-1, 1]) {
      b(0, 0.05, e * (D - 0.008), 2 * W, 0.1, 0.016, 0x23272b);
      b(e * (W - 0.008), 0.05, 0, 0.016, 0.1, 2 * D, 0x23272b);
    }
    // A line in the club's colour under the ceiling
    use("paint");
    for (const e of [-1, 1]) b(e * (W - 0.01), 2.66, 0, 0.02, 0.05, 2 * D, main);
    b(0, 2.66, -D + 0.01, 2 * W, 0.05, 0.02, main);
  });

  // ---------------------------------------------------------- ceiling
  const panel = { w: 1.18, d: 0.58 },
    panels: [number, number][] = [-2.4, 0, 2.4].flatMap((x) => [-3.3, -0.9, 1.5].map((z): [number, number] => [x, z]));
  s.noShadow(() => {
    use("paint");
    b(0, H + 0.1, 0, 2 * W + 0.3, 0.02, 2 * D + 0.3, 0x14161a);
    const size = 0.6;
    for (let i = -8; i < 8; i++)
      for (let j = -9; j < 9; j++) {
        const [x, z] = [(i + 0.5) * size, (j + 0.5) * size],
          [x0, x1, z0, z1] = [Math.max(-W, x - 0.3), Math.min(W, x + 0.3), Math.max(-D, z - 0.3), Math.min(D, z + 0.3)];
        if (x1 - x0 < 0.03 || z1 - z0 < 0.03 || panels.some(([px, pz]) => Math.abs(px - x) < 0.5 && Math.abs(pz - z) < 0.3)) continue;
        use("render");
        b((x0 + x1) / 2, H + 0.02, (z0 + z1) / 2, x1 - x0 - 0.016, 0.016, z1 - z0 - 0.016, tone(fine ? 0xc9cac6 : 0xdad8cc, 0.97 + 0.05 * Math.abs(Math.sin(i * 31.7 + j * 17.3) % 1)));
      }
    use("steel");
    for (let i = -7; i < 8; i++) b(i * size, H + 0.006, 0, 0.022, 0.012, 2 * D, 0xd6d7d2);
    for (let j = -8; j < 9; j++) b(0, H + 0.0055, j * size, 2 * W, 0.012, 0.022, 0xd6d7d2);
  });
  for (const [x, z] of panels) {
    s.noShadow(() => s.lamp(0.85, x, H + 0.01, z, panel.w, 0.014, panel.d, 0xfff3e2));
    for (let i = 0; i < 4; i++)
      for (let j = 0; j < 2; j++)
        lamps.push({
          at: new T.Vector3(x + ((i + 0.5) / 4 - 0.5) * panel.w, H - 0.012, z + ((j + 0.5) / 2 - 0.5) * panel.d),
          way: new T.Vector3(0, -1, 0),
          area: (panel.w * panel.d) / 8,
          tone: tone(0xfff3e2, 15),
        });
  }
  // Spots on a rail: on the faces at the table, on the board, and a few on the press, so that nobody sits in the dark.
  const rail = 1.95;
  use("steel");
  pipe([-3.1, H - 0.14, rail], [3.1, H - 0.14, rail], 0.017, 0x1a1c1f);
  for (const x of [-2.9, 0, 2.9]) pipe([x, H - 0.14, rail], [x, H, rail], 0.01, 0x1a1c1f);
  const spot = (x: number, at: Point, strength: number, area: number) => {
    const from = new T.Vector3(x, H - 0.27, rail),
      way = new T.Vector3(...at).sub(from).normalize(),
      back = from.clone().addScaledVector(way, -0.13);
    s.noShadow(() => {
      pipe([x, H - 0.14, rail], back.toArray() as Point, 0.009, 0x1a1c1f);
      pipe(back.toArray() as Point, from.toArray() as Point, 0.052, 0x1c1e21);
      const d = from.clone().addScaledVector(way, 0.004);
      const face = new T.CylinderGeometry(0.043, 0.043, 0.006, 20).applyQuaternion(new T.Quaternion().setFromUnitVectors(new T.Vector3(0, 1, 0), way)).translate(d.x, d.y, d.z);
      const wear = s.wear;
      s.shape(face, "paint", 0xfff0dc, -0.9);
      s.wear = wear;
    });
    lamps.push({ at: from.addScaledVector(way, 0.03), way, area, tone: tone(0xffecd4, strength) });
  };
  for (const x of [-2.1, 1.3]) spot(x, [-0.42, 1.25, MANAGER.z], 62, 0.05);
  spot(-0.5, [show.guest ? GUEST.x : aide.x, 1.2, aide.z], show.guest ? 56 : 44, 0.05);
  if (show.guest) spot(1.9, [aide.x, 1.2, aide.z], 40, 0.05);
  for (const x of [-2.7, 2.5]) spot(x, [x * 0.45, 1.5, D - 0.3], 44, 0.05);
  for (const x of [-1.25, 0.6, 2.0]) spot(x, [x * 0.8, 0.9, -0.3], 46, 0.06);

  // ---------------------------------------------------------- stage and board
  const deep = D - STAGE.z;
  s.noShadow(() => {
    use("fabric");
    b(0, STAGE.height - 0.01, STAGE.z + deep / 2, 2 * W, 0.02, deep, fine ? 0x2c3138 : 0x3f464b);
    use("paint");
    b(0, (STAGE.height - 0.02) / 2, STAGE.z + 0.01, 2 * W, STAGE.height - 0.02, 0.02, 0x1d2024);
    use("steel");
    b(0, STAGE.height - 0.004, STAGE.z + 0.004, 2 * W, 0.022, 0.02, 0x9da3a6);
  });
  const board = { w: 5.4, h: 2.42, y: STAGE.height + 0.06 + 1.21, z: D - 0.16 };
  use("paint");
  b(0, board.y, board.z + 0.05, board.w, board.h, 0.07, 0x24282d);
  use("steel");
  for (const e of [-1, 1]) {
    b(e * (board.w / 2 + 0.012), board.y, board.z + 0.045, 0.024, board.h + 0.05, 0.085, 0x8f969a);
    b(0, board.y + e * (board.h / 2 + 0.012), board.z + 0.045, board.w + 0.05, 0.024, 0.085, 0x8f969a);
    for (const u of [0.25, 1]) b(e * board.w * 0.5 * u, STAGE.height + 0.02, board.z + 0.03, 0.06, 0.04, 0.36, 0x6b7175);
  }
  print(backdrop(club, board.w, board.h, pixels), new T.PlaneGeometry(board.w, board.h).rotateY(Math.PI).translate(0, board.y, board.z + 0.012), 0.7);

  // ---------------------------------------------------------- the table
  const front = TABLE.z - TABLE.depth / 2;
  use(fine ? "timber" : "paint");
  b(0, top - 0.018, TABLE.z, TABLE.width, 0.036, TABLE.depth, fine ? 0x3a2c22 : 0xd8d5cb);
  use("paint");
  b(0, STAGE.height + (TABLE.height - 0.036) / 2, front + 0.045, TABLE.width - 0.06, TABLE.height - 0.05, 0.03, 0x1a1d21);
  for (const e of [-1, 1]) b(e * (TABLE.width / 2 - 0.05), STAGE.height + (TABLE.height - 0.036) / 2, TABLE.z + 0.02, 0.03, TABLE.height - 0.036, TABLE.depth - 0.08, 0x1a1d21);
  const plate = { w: TABLE.width - 0.09, h: TABLE.height - 0.08 };
  print(tableFront(club, plate.w, plate.h, pixels * 0.75), new T.PlaneGeometry(plate.w, plate.h).rotateY(Math.PI).translate(0, STAGE.height + 0.37, front + 0.0285), 0.55);
  high.push([0, TABLE.z + 0.05, TABLE.width + 0.3, TABLE.depth + 0.35]);

  // ---------------------------------------------------------- chairs
  const padded = palette.near > 0;
  const chair = (at: { x: number; z: number; floor: number; yaw: number }, colour: number, arms: boolean) => {
    s.turned(at.x, at.z, at.yaw, () => {
      const y = at.floor + SEAT,
        metal = 0x8d9397;
      const seat = cushion(0.46, 0.062, 0.44, padded, 0, 0.012).translate(0, y - 0.066, 0.02);
      s.shape(seat, "fabric", colour, 0);
      const back = cushion(0.44, 0.05, 0.36, padded).rotateX(Math.PI / 2 - 0.16).translate(0, y + 0.3, -0.262);
      s.shape(back, "fabric", colour, 0);
      use("paint");
      b(0, y + 0.3, -0.268, 0.43, 0.35, 0.014, 0x17191c, 0, 0, -0.16);
      use("steel");
      for (const e of [-1, 1]) {
        pipe([e * 0.212, at.floor, 0.2], [e * 0.205, y - 0.07, 0.17], 0.011, metal);
        pipe([e * 0.212, at.floor, -0.27], [e * 0.205, y - 0.07, -0.2], 0.011, metal);
        pipe([e * 0.205, y - 0.072, -0.2], [e * 0.205, y - 0.072, 0.2], 0.011, metal);
        pipe([e * 0.205, y - 0.07, -0.2], [e * 0.2, y + 0.3, -0.276], 0.011, metal);
        if (!arms) continue;
        pipe([e * 0.245, y - 0.07, 0.1], [e * 0.255, y + 0.2, 0.1], 0.011, metal);
        pipe([e * 0.255, y + 0.2, 0.12], [e * 0.25, y + 0.2, -0.24], 0.011, metal);
        s.noShadow(() => {
          use("rubber");
          b(e * 0.254, y + 0.212, -0.05, 0.045, 0.022, 0.25, 0x17191c);
          use("steel");
        });
      }
    });
  };
  const cloth = fine ? 0x262b31 : 0x35475a;
  for (const at of CHAIRS) {
    chair(at, cloth, false);
    feet.push([at.x, at.z - 0.02, 0.62, 0.66]);
  }
  for (const at of show.guest ? [MANAGER, GUEST, aide] : [MANAGER, aide]) {
    chair(at, 0x1f2328, true);
    high.push([at.x, at.z, 0.7, 0.72]);
  }

  // ---------------------------------------------------------- the back of the room
  const door = W - 1.1;
  s.noShadow(() => {
    use("paint");
    for (const e of [-1, 1]) b(door + e * 0.52, 1.07, -D + 0.03, 0.07, 2.14, 0.06, 0x2b3036);
    b(door, 2.14, -D + 0.03, 1.11, 0.07, 0.06, 0x2b3036);
    b(door, 1.05, -D + 0.02, 0.97, 2.08, 0.03, fine ? 0x59626a : 0x77807f);
    use("steel");
    b(door - 0.4, 1.04, -D + 0.037, 0.05, 0.2, 0.004, 0xb9bfc2);
    pipe([door - 0.4, 1.06, -D + 0.04], [door - 0.4, 1.06, -D + 0.085], 0.009, 0xb9bfc2);
    pipe([door - 0.4, 1.06, -D + 0.085], [door - 0.29, 1.06, -D + 0.085], 0.009, 0xb9bfc2);
    s.lamp(0.5, door, 2.36, -D + 0.05, 0.34, 0.15, 0.05, 0x0b9a53);
    s.lamp(0.85, door, 2.36, -D + 0.078, 0.2, 0.025, 0.004, 0xf4fff8);
  });
  // A clock, and a screen that says what this is
  s.noShadow(() => {
    use("paint");
    const [cx, cy, cz] = [1.25, 2.3, -D + 0.02];
    const disc = (r: number, z: number, colour: number) => s.shape(new T.CylinderGeometry(r, r, 0.03, 40).rotateX(Math.PI / 2).translate(cx, cy, z), "paint", colour, 0);
    disc(0.17, cz, 0x1c1f22);
    disc(0.155, cz + 0.004, 0xf1f1ec);
    for (let i = 0; i < 12; i++) b(cx + Math.sin((i * Math.PI) / 6) * 0.13, cy + Math.cos((i * Math.PI) / 6) * 0.13, cz + 0.02, i % 3 ? 0.006 : 0.011, 0.024, 0.002, 0x1c1f22, 0, (-i * Math.PI) / 6);
    for (const [a, long, wide] of [
      [-0.9, 0.08, 0.012],
      [2.1, 0.12, 0.008],
    ])
      b(cx + (Math.sin(-a) * long) / 2.4, cy + (Math.cos(-a) * long) / 2.4, cz + 0.022, wide, long, 0.002, 0x15171a, 0, a);
    b(-2.55, 1.78, -D + 0.035, 1.5, 0.87, 0.06, 0x0f1114);
  });
  const glass_ = new T.Mesh(new T.PlaneGeometry(1.46, 0.83).translate(-2.55, 1.78, -D + 0.0665), new T.MeshBasicMaterial({ map: welcome(club, show.occasion), color: 0xb4b4b4 }));
  s.root.add(glass_);
  // Crest of the club on the back wall, where the manager sees it
  if (club.brand?.crest) {
    const { crest } = club.brand;
    const side = 1.15,
      canvas = document.createElement("canvas");
    canvas.width = canvas.height = 512;
    const g = canvas.getContext("2d")!,
      k = Math.min(500 / crest.width, 500 / crest.height);
    g.drawImage(crest, 256 - (crest.width * k) / 2, 256 - (crest.height * k) / 2, crest.width * k, crest.height * k);
    const map = new T.CanvasTexture(canvas);
    map.colorSpace = T.SRGBColorSpace;
    map.anisotropy = 8;
    const mesh = new T.Mesh(new T.PlaneGeometry(side, side).translate(-0.35, 1.84, -D + 0.02), new T.MeshStandardMaterial({ map, roughness: 0.6, alphaTest: 0.5 }));
    prints.push([map, mesh]);
    s.root.add(mesh);
  }

  const scene = new T.Scene();
  s.finish(scene);

  // ---------------------------------------------------------- small things
  const p = new Parts();
  const add = (geometry: T.BufferGeometry) => {
    const mesh = new T.Mesh(geometry, things);
    mesh.castShadow = true;
    scene.add(mesh);
    return mesh;
  };
  const towards = Math.atan2(0, 1); // the microphones point at the manager, who sits behind the table
  const onTable = (x: number, z: number): Point => [x, top, z];
  const heard = show.outlets.filter(({ medium }) => /tv|television|radio/i.test(medium)),
    written = show.outlets.filter(({ medium }) => !/tv|television|radio/i.test(medium));
  const places = [-0.66, -0.2, -0.86, 0.02].map((x, i): [number, number] => [x, TABLE.z - 0.1 - 0.05 * (i % 2)]);
  const colours = cubes([...heard.map((o) => o.name), "one", "two"]);
  places.forEach(([x, z], i) => {
    const from = heard[i];
    if (!from && i >= 2) return;
    standing(p, onTable(x, z), towards + Math.atan2(MANAGER.x - x, 0.55), 0.62, from || !i ? "cube" : "foam", colours[i]);
  });
  // The club's own microphones, one for everybody at the table
  standing(p, onTable(MANAGER.x + 0.03, TABLE.z - 0.06), 0, 0.5, "slim", "#111111");
  standing(p, onTable(aide.x, TABLE.z - 0.06), 0, 0.5, "slim", "#111111");
  if (show.guest) {
    standing(p, onTable(GUEST.x - 0.02, TABLE.z - 0.06), 0, 0.5, "slim", "#111111");
    // The stations bring a second one.
    [-0.29, 0.25].forEach((dx, i) => standing(p, onTable(GUEST.x + dx, TABLE.z - 0.19), Math.atan2(-dx, 0.6), 0.6, heard[i] ? "cube" : "foam", colours[i]));
  }
  written.slice(0, 4).forEach(({ name }, i) =>
    recorder(p, onTable(MANAGER.x - 0.33 + i * 0.2 + (i > 1 ? 0.07 : 0), TABLE.z - 0.24 + 0.03 * (i % 2)), 0.35 - i * 0.3, i % 2 ? "recorder" : "phone", ["#1a1c1f", "#3a3e44", "#d9dadb", "#26303a"][[...name].length % 4]),
  );
  const drinks: Point[] = [onTable(MANAGER.x - 0.5, TABLE.z + 0.06), onTable(MANAGER.x - 0.59, TABLE.z + 0.02), onTable(show.guest ? GUEST.x + 0.42 : aide.x + 0.34, TABLE.z + 0.05)];
  const print3 = bottleLabel(club);
  for (const [i, at] of drinks.entries()) {
    bottle(p, at, i === 1 ? 0xb25a1e : 0xa9c6d2, i === 1 ? 0x1c1e21 : 0x2d6fa8);
    print(print3, new T.CylinderGeometry(0.0332, 0.0332, 0.062, 28, 1, true).rotateY(i * 0.9).translate(at[0], at[1] + 0.1, at[2]), 0.4);
  }
  glass(p, onTable(MANAGER.x - 0.4, TABLE.z + 0.12));
  glass(p, onTable(show.guest ? GUEST.x + 0.33 : aide.x + 0.25, TABLE.z + 0.1));
  // Papers in front of the press officer
  p.box([0.21, 0.004, 0.297], 0xf3f2ec, [aide.x - 0.03, top + 0.002, TABLE.z + 0.16], [0, 0.08, 0], 0.9, 0);
  for (let i = 0; i < 11; i++) p.box([i % 4 === 3 ? 0.09 : 0.155, 0.0004, 0.0022], 0x6d7278, [aide.x - 0.03, top + 0.0043, TABLE.z + 0.27 - i * 0.02], [0, 0.08, 0], 0.9, 0);
  // Folded cards with the names on both sides
  const cards = [{ name: show.manager, role: "Manager", at: MANAGER.x + 0.17 }, ...(show.guest ? [{ ...show.guest, at: GUEST.x + 0.02 }] : [])];
  for (const { name, role, at } of cards.filter((c) => c.name)) {
    const [x, z] = [at, front + 0.07],
      card = nameCard(name, role, club),
      side = () => new T.PlaneGeometry(0.212, 0.073);
    for (const e of [-1, 1]) p.box([0.22, 0.078, 0.003], 0xf0f0ec, [x, top + 0.0365, z + e * 0.011], [-e * 0.28, 0, 0], 0.7, 0);
    print(card, side().rotateX(-0.28).translate(x, top + 0.037, z + 0.0132), 0.6);
    print(card, side().rotateY(Math.PI).rotateX(0.28).translate(x, top + 0.037, z - 0.0132), 0.6);
  }
  const table = add(p.geometry());
  table.castShadow = false;

  // Television at the back of the room
  const red: T.Vector3[] = [];
  const spots: [number, number, number][] = [
    [0.15, -2.75, 1.5],
    [-1.55, -2.95, 1.56],
    [1.9, -3.05, 1.47],
  ];
  spots.slice(0, show.televisions).forEach(([x, z, up]) => {
    const yaw = Math.atan2(MANAGER.x - x, MANAGER.z - z),
      turn = new T.Matrix4().makeRotationY(yaw).setPosition(x, 0, z);
    add(television(up).applyMatrix4(turn));
    red.push(tally(up).applyMatrix4(turn));
    feet.push([x, z, 1.1, 1.1]);
  });
  const lights = new T.Mesh(new T.SphereGeometry(0.007, 10, 8), new T.MeshBasicMaterial({ color: new T.Color(3.2, 0.12, 0.08) }));
  const tallies = new T.InstancedMesh(lights.geometry, lights.material, Math.max(1, red.length));
  red.forEach((at, i) => tallies.setMatrixAt(i, new T.Matrix4().setPosition(at)));
  tallies.count = red.length;
  scene.add(tallies);
  // A bag here and there beside a chair
  const bags = new Parts();
  for (const [i, at] of CHAIRS.entries()) {
    const odd = Math.abs(Math.sin(i * 45.17) % 1);
    if (odd > 0.42) continue;
    const [x, z] = [at.x + 0.33, at.z - 0.12];
    bags.box([0.13, 0.27 + 0.08 * odd, 0.36], ["#23272c", "#3c4650", "#4b3f33"][i % 3], [x, 0.14 + 0.04 * odd, z], [0, 0.2 * odd, 0], 0.9, 0.35);
    bags.add(new T.TorusGeometry(0.07, 0.007, 6, 16, Math.PI), "#1a1c1f", [x, 0.28 + 0.08 * odd, z], [0, Math.PI / 2, 0], 0.9);
    feet.push([x, z, 0.24, 0.48]);
  }
  add(bags.geometry());

  s.root.traverse((o) => o.castShadow && o.layers.enable(casts));
  scene.traverse((o) => o instanceof T.Mesh && o.castShadow && o.layers.enable(casts));
  const ground_ = contact(feet),
    stage = contact(high, STAGE.height + 0.0025);
  scene.add(ground_, stage);
  return { scene, lamps, power: power.value, nothing, prints, fine };
}

/** How the room looks through a television camera. */
const indoors = { exposure: 1.72, saturation: 1.02, lift: [0.001, 0.002, 0.004], gain: [1, 1, 1.02] };

/**
 * The room with its light. `people` get its light too, but are not there while it is worked out. The caller releases
 * the scene, and `dispose` frees the rest. It waits for the graphics card twice, and does no more work once the room is
 * not `wanted`.
 */
export async function pressRoom(
  renderer: T.WebGLRenderer,
  show: Show,
  palette: Palette,
  budget: EstateBudget,
  people: T.Object3D,
  /** What all small things are made of, see `solid`. */
  things: T.Material,
  wanted: () => boolean,
) {
  const { scene, lamps, power, nothing, prints, fine } = furnish(show, palette, budget.maps >= 1024 ? 2048 : 1400, things),
    light = roomLight(renderer, budget, new T.Vector3(2 * W, H, 2 * D), {
      box: new T.Box3(new T.Vector3(-W, 0, -D), new T.Vector3(W, H, D)),
      eye: new T.Vector3(0, 1.5, 1.9),
    });
  scene.add(people);
  const materials = new Set<T.Material>();
  scene.traverse((o) => o instanceof T.Mesh && materials.add(o.material));
  for (const material of materials) if (material instanceof T.MeshStandardMaterial) light.lit(material);
  const faces: Glow[] = [];
  const face = (x: number, y: number, z: number, way: [number, number, number], area: number, colour: T.ColorRepresentation) =>
    faces.push({ at: new T.Vector3(x, y, z), way: new T.Vector3(...way), area, tone: tone(colour) });
  const side = fine ? 0x5b6269 : 0xa3a399;
  for (let i = 0; i < 4; i++)
    for (let j = 0; j < 5; j++) {
      const [x, z] = [(i - 1.5) * 2.1, (j - 2) * 2.05];
      // Chairs and people are darker than they are.
      face(x, j === 4 ? STAGE.height + 0.02 : 0.25, z, [0, 1, 0], 2.1 * 2.05, 0x565c62);
      if (i % 2 === 0) face((i - 1) * 2.1, H - 0.02, z, [0, -1, 0], 4.2 * 2.05, 0xcfcfca);
    }
  for (let i = 0; i < 4; i++) {
    face((i - 1.5) * 2.1, 1.5, D - 0.2, [0, 0, -1], 2.1 * 2.7, ground(show.club));
    face((i - 1.5) * 2.1, 1.5, -D + 0.1, [0, 0, 1], 2.1 * 2.7, side);
  }
  for (const e of [-1, 1]) for (let j = 0; j < 5; j++) face(e * (W - 0.1), 1.5, (j - 2) * 2.05, [-e, 0, 0], 2.05 * 2.7, side);

  await light.compiled(scene);
  if (wanted()) {
    light.light(scene, lamps, faces, 2.6);
    // In the reflections the lamps are as strong as they are. To the eye they are only white.
    power.z = 22;
    people.visible = false;
    light.mirror(scene);
    people.visible = true;
    power.z = 1.3;
    await light.compiled(scene);
  }
  return {
    scene,
    look: () => ({ grade: indoors, glow: 0.035 }),
    dispose() {
      nothing.dispose();
      prints.forEach(([map]) => map.dispose());
      light.dispose();
    },
  };
}
