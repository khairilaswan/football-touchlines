import * as T from "three";
import { ink, stamp, type Picture } from "./brand";
import { Blocks, texture } from "./surfaces";

// The way out to the pitch: a real opening through the main stand, and the
// covered tunnel with its arch that reaches from the stand to the boards.
// Depths are metres behind the first row of the main stand, as in `stands.ts`,
// so the touchline is at -FRONT.

/** Where the players come from, in metres behind the touchline: the arch, and the door at the far end. */
export interface Exit {
  arch: number;
  door: number;
}
/** Metres from the touchline to the first row. */
export const FRONT = 9;
/** Half the clear width, where two files of players walk side by side. */
export const HALF = 2.1;
const WALL = 0.32;
/** The stand opens this far either side of the middle, and the boards a little further, for the arch. */
const CUT = HALF + WALL,
  BOARDS = HALF + 0.62;
const ROOM = 2.95;
/** The arch stands between the dugouts, just in front of the boards. */
export const ARCH = -4.1;
const DOOR = { half: 1.62, top: 2.42 };

export interface Mouth {
  /** Rows that make way for the opening. */
  open: number;
  /** Where the rows above begin to roof it over, and where the tunnel ends. */
  front: number;
  end: number;
}
type Deck = { rows: number; base: number; rise: number };

/** How far a stand has to open before its rows clear the players' heads. */
export function tunnelMouth({ rows, base, rise }: Deck): Mouth {
  let open = 0;
  while (open < rows && base + open * rise - 0.48 < ROOM + 0.2) open++;
  const back = rows * 0.8;
  // A low terrace opens all the way to the wall behind it.
  if (open === rows) return { open, front: back - 0.4, end: back - 0.3 };
  return { open, front: open * 0.8 - 0.4, end: Math.min(back - 0.3, open * 0.8 + 5.6) };
}

/** The height up to which the stand is open at a depth. */
const clear = (m: Mouth, d: number) => (d < -6 || d > m.end + 0.7 ? 0 : d < m.front ? 5.2 : d > m.end ? DOOR.top : ROOM);

/** What is left of a box `w` wide and `h` high, `u` from the middle of the tunnel: left, right and above. */
export function carve(m: Mouth, u: number, y: number, d: number, w: number, h: number) {
  const top = clear(m, d),
    half = d < -3 ? BOARDS : d > m.end ? DOOR.half : CUT;
  const from = u - w / 2,
    to = u + w / 2,
    low = y - h / 2,
    high = y + h / 2;
  if (low >= top || from >= half || to <= -half) return [{ u, y, w, h }];
  const pieces: { u: number; y: number; w: number; h: number }[] = [];
  const add = (a: number, b: number, c: number, e: number) => {
    if (b - a > 0.02 && e - c > 0.02) pieces.push({ u: (a + b) / 2, y: (c + e) / 2, w: b - a, h: e - c });
  };
  add(from, Math.min(to, -half), low, high);
  add(Math.max(from, half), to, low, high);
  add(Math.max(from, -half), Math.min(to, half), Math.max(low, top), high);
  return pieces;
}

interface Dress {
  name: string;
  colours: [string, string];
  crest?: Picture;
}
const rail = 0xb5b7b5,
  concrete = 0xb5babc,
  coping = 0xb8b5a9;

/** Walls, ceiling, lamps and the door at the far end. `solid` gets concrete and steel, `painted` the rest. */
export function tunnelWalls(
  m: Mouth,
  { base, rise }: Deck,
  L: number,
  W: number,
  solid: Blocks,
  painted: Blocks,
  lights: Blocks,
  club: Dress,
) {
  const x = L / 2,
    at = (d: number) => W + FRONT + d;
  const [main, trim] = club.colours;
  const box = (blocks: Blocks, u: number, y: number, d: number, w: number, h: number, depth: number, colour: T.ColorRepresentation, pitch = 0) =>
    blocks.add(x + u, y, at(d), w, h, depth, colour, 0, 0, pitch);
  const light = solid.light;
  for (const e of [-1, 1]) {
    const wall = e * (HALF + WALL / 2);
    // Retaining walls step up with the rows, under a coping that follows the rake.
    for (let k = 0; k < m.open; k++) {
      const top = base + k * rise + 0.5;
      box(solid, wall, top / 2, k * 0.8, WALL, top, 0.81, concrete);
    }
    box(solid, wall, 0.72, -0.72, WALL, 1.44, 0.65, concrete);
    const run = (m.open - 1) * 0.8,
      climb = (m.open - 1) * rise,
      slope = -Math.atan2(rise, 0.8),
      along = Math.hypot(run, climb) + 0.86;
    const mid = base + climb / 2;
    box(solid, wall, mid + 0.62, run / 2, WALL + 0.06, 0.42, along, coping, slope);
    box(painted, wall, mid + 0.86, run / 2, WALL + 0.1, 0.09, along + 0.05, main, slope);
    box(painted, wall - e * (WALL / 2 + 0.035), mid + 0.56, run / 2, 0.02, 0.07, along, trim, slope);
    box(solid, wall, mid + 1.3, run / 2, 0.05, 0.05, along, rail, slope);
    for (let k = 0; k <= m.open - 1; k += 2) box(solid, wall, base + k * rise + 1.06, k * 0.8, 0.045, 0.5, 0.045, rail);
    // Low returns lead from the front wall to the boards.
    box(solid, e * (BOARDS - 0.08), 0.5, -2.28, 0.14, 1, 2.42, concrete);
    box(painted, e * (BOARDS - 0.08), 1.03, -2.28, 0.2, 0.07, 2.44, main);
  }
  const deep = m.end - m.front;
  if (deep > 0.3) {
    const middle = (m.front + m.end) / 2;
    solid.light = painted.light = 0.5 * light;
    for (const e of [-1, 1]) {
      box(solid, e * (HALF + WALL / 2), ROOM / 2, middle, WALL, ROOM, deep, concrete);
      box(painted, e * (HALF - 0.012), 1.02, middle, 0.02, 0.5, deep, main);
      box(painted, e * (HALF - 0.014), 1.32, middle, 0.02, 0.06, deep, trim);
    }
    box(solid, 0, ROOM + 0.1, middle, 2 * CUT, 0.2, deep, coping);
    for (let d = m.front + 1.1; d < m.end - 0.4; d += 1.7) box(lights, 0, ROOM - 0.03, d, 1.7, 0.05, 0.2, 0xfff4dc);
    solid.light = painted.light = light;
    // The parapet over the opening: high enough for the row behind it.
    const low = ROOM,
      high = base + m.open * rise + 0.9;
    box(solid, 0, (low + high) / 2, m.front - 0.08, 2 * CUT, high - low, 0.26, concrete);
    box(painted, 0, high + 0.03, m.front - 0.08, 2 * CUT + 0.1, 0.1, 0.36, main);
  }
  farEnd(x, at(ARCH), at(m.end), Math.max(ROOM, deep > 0.3 ? 0 : base + (m.open - 1) * rise), solid, painted, lights, club);
}

/** The far end, a wall with a wide, dark doorway that the players come out of, and a carpet from there to the grass. */
function farEnd(x: number, arch: number, end: number, top: number, solid: Blocks, painted: Blocks, lights: Blocks, { colours: [main, trim] }: Dress) {
  const light = solid.light;
  solid.light = 0.42 * light;
  for (const e of [-1, 1]) solid.add(x + e * ((CUT + DOOR.half) / 2), top / 2, end, CUT - DOOR.half, top, 0.2, concrete);
  solid.add(x, (DOOR.top + top) / 2, end, 2 * DOOR.half, top - DOOR.top, 0.2, concrete);
  solid.light = light;
  lights.add(x, DOOR.top / 2, end + 0.16, 2 * CUT, DOOR.top + 0.1, 0.06, 0x07090d);
  const start = arch - 0.55,
    middle = (start + end) / 2;
  painted.add(x, 0.002, middle, 2 * HALF - 0.06, 0.022, end - start, new T.Color(main).multiplyScalar(0.62));
  for (const e of [-1, 1]) painted.add(x + e * (HALF - 0.24), 0.0035, middle, 0.09, 0.023, end - start, trim);
}

/** Height of the straight sides, and of the crown. */
const STRAIGHT = 1.2,
  HIGH = 2.86;

/** The outline of the covered tunnel: straight sides and a round roof, from the left foot to the right one. */
function outline(half: number, straight: number, round: number, steps: number) {
  const points: [number, number][] = [[-half, 0]];
  for (let i = 0; i <= steps; i++) {
    const a = Math.PI * (1 - i / steps);
    points.push([half * Math.cos(a), straight + round * Math.sin(a)]);
  }
  points.push([half, 0]);
  return points;
}

/** Strips swept along or across the tunnel, with a colour at every corner. */
class Skin {
  private position: number[] = [];
  private colour: number[] = [];
  private uv: number[] = [];
  private index: number[] = [];

  quad(corners: [number, number, number][], colours: T.Color[], uv?: [number, number][]) {
    const n = this.position.length / 3;
    corners.forEach((c, i) => {
      this.position.push(...c);
      this.colour.push(...colours[i % colours.length].toArray());
      this.uv.push(...(uv?.[i] ?? [0, 0]));
    });
    this.index.push(n, n + 1, n + 2, n, n + 2, n + 3);
  }
  /** One face between two outlines. */
  between(a: [number, number][], za: number, b: [number, number][], zb: number, near: T.Color, far = near) {
    for (let i = 0; i + 1 < a.length; i++)
      this.quad([[...a[i], za], [...a[i + 1], za], [...b[i + 1], zb], [...b[i], zb]], [near, near, far, far]);
  }
  build(material: T.Material) {
    const g = new T.BufferGeometry();
    g.setAttribute("position", new T.Float32BufferAttribute(this.position, 3));
    g.setAttribute("color", new T.Float32BufferAttribute(this.colour, 3));
    g.setAttribute("uv", new T.Float32BufferAttribute(this.uv, 2));
    g.setIndex(this.index);
    g.computeVertexNormals();
    return new T.Mesh(g, material);
  }
}

/** The club's name and crest all the way round the arch. */
function archFace({ name, colours: [main, trim], crest }: Dress, length: number, wide: number) {
  const h = 96,
    w = Math.round((h * length) / wide);
  return texture(w, h, (g) => {
    g.fillStyle = main;
    g.fillRect(0, 0, w, h);
    g.fillStyle = trim;
    g.fillRect(0, 0, w, 7);
    g.fillRect(0, h - 7, w, 7);
    const colour = ink(main);
    g.textAlign = "center";
    g.textBaseline = "middle";
    for (let i = 0; i < 3; i++) {
      const cx = (w * (i + 0.5)) / 3;
      g.font = "900 54px sans-serif";
      g.fillStyle = colour;
      g.fillText(name.toUpperCase(), cx, h * 0.53, w * 0.215);
      if (i === 2) continue;
      const between = (w * (i + 1)) / 3;
      if (crest) stamp(g, crest, between, h / 2, 74, 74, [main]);
      else {
        g.fillStyle = trim;
        g.beginPath();
        g.arc(between, h / 2, 17, 0, 7);
        g.fill();
      }
    }
  });
}

/** Fabric over steel ribs from the stand to the pitch, and the club's arch at its mouth. */
export function coveredTunnel(scene: T.Object3D, L: number, z0: number, z1: number, club: Dress, quality: number, night: boolean) {
  const steps = [10, 16, 22, 28][quality];
  const [main, trim] = club.colours;
  const shape = (grow: number) => outline(HALF - 0.02 + grow, STRAIGHT, HIGH - STRAIGHT + grow, steps);
  const inside = shape(0),
    outside = shape(0.05);
  const skin = new Skin();
  const cloth = new T.Color(main),
    dark = cloth.clone().multiplyScalar(0.3);
  // Daylight comes through the fabric near the mouth and fades towards the stand.
  const lining = new T.Color(0xe8ebee).lerp(cloth, 0.22).multiplyScalar(night ? 0.62 : 0.8),
    depth = lining.clone().multiplyScalar(0.36);
  skin.between(outside, z1, outside, z0, dark, cloth);
  skin.between(inside, z0, inside, z1, lining, depth);
  const steel = new T.Color(0x39424e),
    ribs = Math.max(2, Math.round((z1 - z0) / 1.15));
  for (let i = 1; i <= ribs; i++) {
    const z = z0 + ((z1 - z0) * i) / (ribs + 0.4),
      hoop = shape(-0.07),
      tone = steel.clone().lerp(new T.Color(0x0c0f14), i / (ribs + 2));
    skin.between(inside, z - 0.035, hoop, z - 0.035, tone);
    skin.between(hoop, z - 0.035, hoop, z + 0.035, tone);
  }
  // Two rails along each side and one along the crown tie the ribs together.
  for (const i of [2, Math.round(steps * 0.28) + 1, Math.round(steps / 2) + 1, Math.round(steps * 0.72) + 1, steps]) {
    const [x, y] = inside[i],
      s = 0.03;
    const line: [number, number][] = [[x * 0.985 - s, y * 0.985], [x * 0.985 + s, y * 0.985]];
    skin.quad([[...line[0], z0], [...line[1], z0], [...line[1], z1], [...line[0], z1]], [steel]);
  }
  // The arch: a thick ring that stands just proud of the fabric.
  const front = z0 - 0.42,
    inner = shape(-0.03),
    outer = shape(0.5);
  const edge = new T.Color(trim),
    body = new T.Color(main).multiplyScalar(0.75);
  skin.between(outer, z0 + 0.06, outer, front, body);
  skin.between(inner, front, inner, z0 + 0.06, edge);
  skin.between(outer, z0 + 0.06, inner, z0 + 0.06, body);
  const fabric = skin.build(new T.MeshLambertMaterial({ vertexColors: true, side: T.DoubleSide }));
  fabric.castShadow = !night;
  const face = new Skin(),
    white = [new T.Color(1, 1, 1)];
  const reach = [0];
  for (let i = 1; i < outer.length; i++) reach.push(reach[i - 1] + Math.hypot(outer[i][0] - outer[i - 1][0], outer[i][1] - outer[i - 1][1]));
  const length = reach[reach.length - 1];
  // Seen from the pitch the arch starts on the far side of the x axis.
  for (let i = 0; i + 1 < outer.length; i++) {
    const a = 1 - reach[i] / length,
      b = 1 - reach[i + 1] / length;
    face.quad(
      [[...inner[i], front], [...inner[i + 1], front], [...outer[i + 1], front], [...outer[i], front]],
      white,
      [[a, 0], [b, 0], [b, 1], [a, 1]],
    );
  }
  const sign = face.build(new T.MeshBasicMaterial({ map: archFace(club, length, 0.53), side: T.DoubleSide }));
  if (night) (sign.material as T.MeshBasicMaterial).color.setScalar(1.12);
  for (const part of [fabric, sign]) {
    part.position.x = L / 2;
    scene.add(part);
  }
}

/**
 * The way out through an uploaded stadium. Its stands are one closed shell,
 * so the pixels inside the tunnel are left out as they are drawn, and the
 * covered tunnel stands in the gap. Measured from the model itself, because
 * every ground has its boards and its first row somewhere else.
 */
export function modelTunnel(scene: T.Scene, root: T.Object3D, L: number, W: number, club: Dress, quality: number, night: boolean) {
  root.updateMatrixWorld(true);
  const zone = new T.Box3(new T.Vector3(L / 2 - 4, 0.1, W + 0.4), new T.Vector3(L / 2 + 4, 4, W + 20)),
    box = new T.Box3();
  const near: T.Mesh[] = [];
  root.traverse((part) => {
    if (!(part instanceof T.Mesh) || !box.setFromObject(part).intersectsBox(zone)) return;
    // A canopy that the model brings itself makes way for this one, which people can walk through.
    if (box.min.x > zone.min.x && box.max.x < zone.max.x && box.min.z > W && box.max.y < 4.5) part.visible = false;
    else near.push(part);
  });
  const ray = new T.Raycaster(),
    ahead = new T.Vector3(0, 0, 1);
  /** Metres from the touchline to whatever stands in the way at these heights. */
  const wall = (heights: number[]) => {
    let nearest = Infinity;
    for (const y of heights)
      for (const u of [-1.6, 0, 1.6]) {
        ray.set(new T.Vector3(L / 2 + u, y, W + 0.05), ahead);
        nearest = Math.min(nearest, (ray.intersectObjects(near, false)[0]?.distance ?? Infinity) + 0.05);
      }
    return nearest;
  };
  const front = wall([0.3, 0.6, 1]),
    arch = T.MathUtils.clamp(front - 0.12, 2.4, FRONT + ARCH);
  // The tunnel ends once the seats run over it.
  const under = Math.min(16, wall([ROOM + 0.25]));
  const door = T.MathUtils.clamp(under + 1.2, arch + 4.5, 17.5);
  const cut = { value: new T.Vector4(L / 2, W + arch - 0.5, W + door + 0.1, W + Math.min(front, arch + 3) - 0.05) };
  const done = new Set<T.Material>();
  for (const part of near)
    for (const material of [part.material].flat()) {
      if (done.has(material)) continue;
      done.add(material);
      material.onBeforeCompile = (shader) => {
        shader.uniforms.wayOut = cut;
        shader.vertexShader = shader.vertexShader
          .replace("#include <common>", "#include <common>\nvarying vec3 vOut;")
          .replace("#include <project_vertex>", "#include <project_vertex>\nvOut=(modelMatrix*vec4(transformed,1.)).xyz;");
        shader.fragmentShader = shader.fragmentShader
          .replace("#include <common>", "#include <common>\nvarying vec3 vOut; uniform vec4 wayOut;")
          .replace(
            "#include <clipping_planes_fragment>",
            `#include <clipping_planes_fragment>
            {
              // The tunnel's own outline, and room for the arch in front of it.
              vec2 at=vec2(abs(vOut.x-wayOut.x),vOut.y);
              float roof=${STRAIGHT.toFixed(2)}+${(HIGH - STRAIGHT + 0.04).toFixed(2)}*sqrt(max(0.,1.-at.x*at.x/${((HALF + 0.03) ** 2).toFixed(3)}));
              if(at.y>.012&&vOut.z>wayOut.y&&vOut.z<wayOut.z&&at.x<${(HALF + 0.03).toFixed(2)}&&at.y<roof)discard;
              if(at.y>.06&&vOut.z>wayOut.y-3.&&vOut.z<wayOut.w&&at.x<4.45&&at.y<4.)discard;
            }`,
          );
      };
      material.needsUpdate = true;
    }
  const solid = new Blocks(),
    painted = new Blocks(),
    lit = new Blocks();
  farEnd(L / 2, W + arch, W + door, ROOM, solid, painted, lit, club);
  solid.build(scene, true);
  painted.build(scene, true);
  lit.build(scene);
  coveredTunnel(scene, L, W + arch, W + door, club, quality, night);
  /** Whether somebody in this seat would sit inside the tunnel. */
  const inside = (x: number, z: number) => Math.abs(x - L / 2) < HALF + 0.42 && z > W && z < W + under + 0.3;
  return { exit: { arch, door } satisfies Exit, inside };
}
