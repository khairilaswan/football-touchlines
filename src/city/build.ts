import * as T from "three";
import { Structure, glass, pale, warm } from "../facilities/estate/architecture";
import type { EstateBudget } from "../facilities/estate/budget";
import { hills, onMap } from "../facilities/estate/country";
import { lacquer, traffic, type Palette } from "../facilities/estate/materials";
import { lampPost } from "../facilities/estate/props";
import { lanes } from "../facilities/estate/streets";
import type { TreeSpot } from "../facilities/estate/trees";
import { randomStream } from "../screens/career/live/three/surfaces";
import { looks, type Look } from "./looks";
import { model, riverAt, storey, type Block, type Building, type CityPlan, type Front, type Plot, type River } from "./layout";
import { avenues, reachOf, suburbs } from "./suburbs";
import type { CityView, Venue } from "./types";

// Draws a plan. Everything is in metres and hangs in a group that is scaled to
// the size of the model. Trees and hills come in the metres of the scene.

/** Heights of the layers that lie on each other. They are thick enough to stay apart from far away. */
const road = 0.24,
  kerb = 0.44,
  floor = 0.5;
const water = 0x1f4650;

type Luck = () => number;
const chooser =
  (luck: Luck) =>
  <V>(list: readonly V[]) =>
    list[Math.floor(luck() * list.length)];
const quarter = (front: Front) => (front * Math.PI) / 2;

export function buildCity(site: T.Object3D, plan: CityPlan, city: CityView, palette: Palette, budget: EstateBudget) {
  const root = new T.Group();
  root.scale.setScalar(model);
  site.add(root);
  const look = looks[plan.style],
    fine = budget.maps > 0,
    trees: TreeSpot[] = [];
  const base = new Structure(palette, 0.15),
    town = new Structure(palette, 0.12);
  /** `r` is the size of a tree as in `TreeSpot`, for a tree in full size. */
  const tree = (luck: Luck, x: number, z: number, r = 2.4 + luck() * 1.8) => {
    if (luck() < look.palms) return palm(town, x, z, 6 + luck() * 4, luck);
    trees.push({ x: x * model, z: z * model, r: Math.max(0.6, r * model), kind: chooser(luck)(look.trees) });
  };

  base.noShadow(() => streets(base, plan));
  for (const block of plan.blocks) ground(base, town, block, plan, look, tree);
  for (const building of plan.buildings) build(town, building, look, fine);
  cars(town, plan);
  lamps(town, plan);
  if (plan.river) banks(base, plan, plan.river, tree);

  /** The places, which can be pointed at. Each is drawn with its front along +z in its own coordinates. */
  const targets = new Map<T.Object3D, Venue>(),
    pins = new Map<Venue, T.Vector3>();
  for (const [venue, plot] of Object.entries(plan.venues) as [Venue, Plot][]) {
    const s = new Structure(palette, 0.05),
      name = city.venues.find((v) => v.venue === venue)?.title ?? "",
      top = places[venue](s, plot, look, name, fine);
    s.root.position.set(plot.x, 0, plot.z);
    s.root.rotation.y = quarter(plot.front);
    s.finish(root);
    s.root.traverse((o) => void (o instanceof T.Mesh && targets.set(o, venue)));
    pins.set(venue, new T.Vector3(plot.x, top, plot.z).multiplyScalar(model));
  }
  // The country around, with the main roads running out into it.
  const luck = randomStream(plan.seed + 5);
  luck();
  const { river } = plan,
    beside = (x: number, z: number) => (river ? Math.abs(z - riverAt(river, x / model) * model) : Infinity);
  const flat = onMap(reachOf(plan)) + 22;
  const land = hills(palette, flat, luck() * 6, luck, river && ((x, z) => T.MathUtils.smoothstep(beside(x, z), 24 + Math.abs(x) * 0.05, 130 + Math.abs(x) * 0.14)), look.sand ? look.lawn : undefined);
  site.add(land.mesh);
  const ways = waysOut(plan, luck);
  const country = new Structure(palette, 0.2);
  country.noShadow(() => lanes(country, ways, land.over));
  if (river) stream(country, river);
  country.finish(site);
  if (plan.suburbs.length) suburbs(root, plan, look, palette);
  else outskirts(plan, luck, (x, z) => {
    if (!ways.some((way) => way.some((p) => Math.hypot(p.x - x * model, p.y - z * model) < 6))) tree(luck, x, z);
  });
  if (!(look.sand! > 0.5)) trees.push(...land.trees(plan.seed + 9, reachOf(plan) + 67, 560, ways, (x, z) => beside(x, z) < 26 + Math.abs(x) * 0.06));
  base.finish(root);
  town.finish(root);
  site.updateMatrixWorld(true);
  return { targets, pins, trees };
}

// ---------------------------------------------------------------- the ground

function streets(s: Structure, plan: CityPlan) {
  const lay = (x: number, z: number, width: number, depth: number) => s.box(x, road / 2 - 0.2, z, width, road + 0.4, depth, 0x5b5d5e);
  s.use("asphalt");
  for (const c of plan.crossings) lay(c.x, c.z, c.width, c.depth);
  s.wear = traffic;
  for (const r of plan.roads) lay(r.x, r.z, r.width, r.depth);
  s.wear = 0.15;
  for (const r of plan.roads) {
    const long = r.along === "x" ? r.width : r.depth,
      wide = r.along === "x" ? r.depth : r.width;
    const mark = (u: number, v: number, length: number, width: number) =>
      r.along === "x" ? s.mark(r.x + u, road, r.z + v, length, width, 0xe6e4da) : s.mark(r.x + v, road, r.z + u, width, length, 0xe6e4da);
    if (r.main) {
      for (const e of [-0.22, 0.22]) mark(0, e, long, 0.16);
      for (const e of [-1, 1]) for (let u = 4 - long / 2; u < long / 2 - 3; u += 8) mark(u, (e * wide) / 4, 3, 0.16);
      // Zebra crossings at both ends.
      for (const e of [-1, 1]) for (let v = 1 - wide / 2; v < wide / 2; v += 1.25) mark(e * (long / 2 - 2), v, 2.6, 0.6);
    } else for (let u = 6 - long / 2; u < long / 2 - 5; u += 7) mark(u, 0, 2.6, 0.14);
    if (!r.bridge) continue;
    s.use("concrete");
    for (const e of [-1, 1]) s.box(r.x + (e * (r.width + 0.5)) / 2, 0.75, r.z, 0.6, 1.5, r.depth, pale);
    s.use("asphalt");
  }
}

function ground(s: Structure, town: Structure, b: Block, plan: CityPlan, look: Look, tree: (luck: Luck, x: number, z: number, r?: number) => void) {
  const luck = randomStream((plan.seed + Math.round(b.x * 7321 + b.z * 637)) >>> 0);
  luck();
  const rim = 2.6,
    [w, d] = [b.width - 2 * rim, b.depth - 2 * rim];
  const paved = b.use === "centre" || b.use === "tower" || b.use === "square";
  s.noShadow(() => {
    s.use("concrete");
    s.box(b.x, kerb / 2 - 0.2, b.z, b.width, kerb + 0.4, b.depth, 0xb4b1a8);
    s.use(paved ? "paving" : b.use === "retail" ? "asphalt" : "lawn");
    s.box(b.x, floor / 2, b.z, w, floor, d, paved ? 0xb9b3a4 : b.use === "retail" ? 0x66686a : look.lawn);
  });
  const used = [...plan.buildings, ...Object.values(plan.venues)];
  const inBlock = used.filter((r) => Math.abs(r.x - b.x) * 2 < b.width && Math.abs(r.z - b.z) * 2 < b.depth);
  const free = (x: number, z: number, r: number) =>
    !inBlock.some((o) => Math.abs(o.x - x) < o.width / 2 + r && Math.abs(o.z - z) < o.depth / 2 + r);
  /** Trees at free places inside the block. */
  const scatter = (count: number, size: () => number, room = 2.4) => {
    for (let i = 0; i < count; i++) {
      const [x, z] = [b.x + (luck() - 0.5) * (w - 4), b.z + (luck() - 0.5) * (d - 4)];
      if (free(x, z, room)) tree(luck, x, z, size());
    }
  };
  /** Trees along the kerbs. */
  const avenue = (step: number, share: number, front = true) => {
    for (const [long, far, along] of [[b.width, b.depth, true], [b.depth, b.width, false]] as const)
      for (const e of [-1, 1])
        for (let u = step / 2 - long / 2; u < long / 2 - 2; u += step) {
          if (luck() > share || (!front && along && e > 0)) continue;
          const [x, z] = along ? [b.x + u, b.z + e * (far / 2 - 1.3)] : [b.x + e * (far / 2 - 1.3), b.z + u];
          if (free(x, z, 0.8)) tree(luck, x, z, 1.9 + luck() * 1.1);
        }
  };
  switch (b.use) {
    case "park":
      park(s, town, b, luck);
      scatter(Math.round((b.width * b.depth) / 190), () => 2.4 + luck() * 2.4);
      avenue(9, 0.8);
      break;
    case "square":
      square(s, town, b, look);
      avenue(9, 0.9);
      break;
    case "place": {
      // A paved court at the door, then a car park or a garden with a path to the street.
      const [kind, venue] = (Object.entries(plan.venues) as [Venue, Plot][]).find(([, v]) => inBlock.includes(v))!,
        south = b.z + b.depth / 2 - rim,
        back = venue.z - venue.depth / 2 - 1.5,
        wide = Math.min(w, venue.width + 9),
        parking = kind === "hospital" || kind === "estate_agent",
        edge = venue.z + venue.depth / 2 + courts[kind],
        // A strip that is too narrow for a row of cars stays paved.
        end = south - edge < (parking ? 7 : 3) ? south : edge;
      s.noShadow(() => {
        const lay = (from: number, to: number, width: number, colour: number) => s.box(venue.x, floor / 2 + 0.03, (from + to) / 2, width, floor, to - from, colour);
        s.use("paving");
        lay(back, end, wide, 0xc4bca9);
        if (end < south && !parking) lay(end, south, 5, 0xc4bca9);
        s.use("asphalt");
        if (end < south && parking) lay(end, south, wide, 0x66686a);
      });
      if (parking) bays(s, town, venue.x, wide, end, south, luck);
      for (let i = 0; i < 60; i++) {
        const [x, z] = [b.x + (luck() - 0.5) * (w - 4), b.z + (luck() - 0.5) * (d - 4)],
          aside = Math.abs(x - venue.x) > wide / 2 + 2.5,
          garden = !parking && z > end + 2.5 && Math.abs(x - venue.x) > 5;
        // Small trees in front, so that the place can be seen.
        if ((aside && i < 26 && free(x, z, 3)) || (garden && i % 3 === 0)) tree(luck, x, z, garden ? 1.3 + luck() * 0.7 : 2 + luck() * 1.8);
      }
      avenue(10, 0.6, false);
      break;
    }
    case "golf":
      for (let i = 0; i < (b.width * b.depth) / 120; i++) {
        const [x, z] = [(luck() - 0.5) * (w - 4), (luck() - 0.5) * (d - 4)];
        if (rough(plan.venues.golf_club, x, z)) tree(luck, b.x + x, b.z + z, 2.2 + luck() * 2.4);
      }
      avenue(7, 0.7, false);
      break;
    case "retail":
      retail(s, town, b, plan, luck);
      avenue(14, 0.5);
      break;
    case "house":
      scatter(9, () => 1.7 + luck() * 1.9);
      break;
    case "terrace":
      scatter(6, () => 1.4 + luck() * 1.2);
      // Fences between the back gardens.
      s.use(look.walled ? "render" : "timber");
      for (let u = 6 - w / 2; u < w / 2 - 4; u += 5.6) s.box(b.x + u, floor + 0.7, b.z, 0.12, 1.4, Math.max(4, d - 26), look.walled ? look.walls[0] : 0x86684c);
      s.box(b.x, floor + 0.75, b.z, w - 8, 1.5, 0.12, look.walled ? look.walls[0] : 0x86684c);
      break;
    case "slab":
      scatter(10, () => 2 + luck() * 1.8);
      avenue(12, 0.4);
      break;
    default:
      scatter(b.use === "centre" ? 6 : 4, () => 1.6 + luck());
      avenue(11, 0.35);
  }
}

function park(s: Structure, town: Structure, b: Block, luck: Luck) {
  const [w, d] = [b.width - 8, b.depth - 8];
  s.noShadow(() => {
    s.use("paving");
    s.box(b.x, floor + 0.02, b.z, w, 0.1, 2.4, 0xcbbf9f);
    s.box(b.x, floor + 0.03, b.z, 2.4, 0.1, d, 0xcbbf9f);
    const side = luck() < 0.5 ? -1 : 1;
    const pond = new T.CircleGeometry(1, 28).rotateX(-Math.PI / 2).scale(w * 0.17, 1, d * 0.15);
    s.shape(pond.translate(b.x + side * w * 0.26, floor + 0.09, b.z + d * 0.26), "paint", water, lacquer);
  });
  // A bandstand where the paths meet.
  town.use("concrete");
  town.pipe([b.x, floor, b.z], [b.x, floor + 0.8, b.z], 3.4, 0xd0cabb);
  for (let i = 0; i < 6; i++) {
    const [x, z] = [b.x + Math.cos((i * Math.PI) / 3) * 2.8, b.z + Math.sin((i * Math.PI) / 3) * 2.8];
    town.pipe([x, floor, z], [x, floor + 3.6, z], 0.1, 0xf0eee6);
  }
  const roof = new T.ConeGeometry(3.9, 1.9, 12);
  town.shape(roof.translate(b.x, floor + 4.5, b.z), "rooftile", 0x47675c);
}

/** The town hall with its clock tower, and a fountain in front. */
function square(s: Structure, town: Structure, b: Block, look: Look) {
  const { x } = b,
    z = b.z - b.depth / 2 + 13,
    w = Math.min(38, b.width - 14),
    wall = 0xd8ccb0;
  town.use("render");
  town.box(x, 6.5, z, w, 13, 14, wall);
  town.box(x, 13.3, z, w + 1, 0.6, 15, 0xe8e0cc);
  town.box(x, 12, z + 6, 7, 24, 7, wall);
  town.box(x, 24.3, z + 6, 8, 0.7, 8, 0xe8e0cc);
  town.shape(new T.ConeGeometry(5.2, 7, 4).rotateY(Math.PI / 4).translate(x, 28, z + 6), "rooftile", look.roofs[0]);
  town.noShadow(() => {
    town.use("glass");
    for (let u = 3 - w / 2; u < w / 2 - 1; u += 3.6) {
      if (Math.abs(u) < 4.4) continue;
      for (const y of [3.6, 9.2]) for (const e of [-1, 1]) town.box(x + u, y, z + e * 7.02, 1.7, 3.2, 0.1, glass);
    }
    for (let k = 0; k < 4; k++)
      town.turned(x, z + 6, (k * Math.PI) / 2, () => town.shape(new T.CircleGeometry(1.7, 24).translate(0, 20.5, 3.56), "paint", 0xf4f1e6, -0.5));
  });
  const front = b.z + b.depth / 2 - 13;
  s.use("concrete");
  s.pipe([x, floor, front], [x, floor + 0.7, front], 5, 0xc9c3b4);
  s.shape(new T.CircleGeometry(4.5, 28).rotateX(-Math.PI / 2).translate(x, floor + 0.76, front), "paint", water, lacquer);
  s.pipe([x, floor, front], [x, floor + 3, front], 0.6, 0xc9c3b4);
}

/** Bays in front of a large shop. The car dealer has the other end of the block. */
function retail(s: Structure, town: Structure, b: Block, plan: CityPlan, luck: Luck) {
  const south = b.z + b.depth / 2,
    show = plan.venues.car_dealer,
    from = show.z + show.depth / 2 + 14;
  bays(s, town, b.x, b.width - 6, from, south - 3, luck);
}

/** Rows of parking bays between two lines along the street, with cars in some of them. */
function bays(s: Structure, town: Structure, x: number, width: number, from: number, to: number, luck: Luck) {
  for (let z = from + 3; z < to - 2.6; z += 12)
    for (let u = 3 - width / 2; u < width / 2 - 3; u += 2.9) {
      s.mark(x + u, floor + 0.06, z, 0.12, 5, 0xe6e4da);
      if (luck() < 0.55) car(town, x + u + 1.45, floor, z, luck() < 0.5 ? 0 : Math.PI, paintOf(luck));
    }
}

/** The river between the hills and through the city, a little above the land. Its walls hide the step. */
function stream(s: Structure, river: River) {
  const position: number[] = [],
    uv: number[] = [],
    index: number[] = [];
  const far = 1700,
    step = 12;
  for (let x = -far, i = 0; x <= far; x += step, i++) {
    // Wider where the fields begin.
    const half = (river.width / 2) * model * (1 + Math.max(0, Math.abs(x) - 380) / 900),
      z = riverAt(river, x / model) * model;
    for (const e of [-1, 1]) {
      position.push(x, 0.12, z + e * half);
      uv.push(x, -z - e * half);
    }
    if (i) index.push(2 * i - 2, 2 * i - 1, 2 * i, 2 * i, 2 * i - 1, 2 * i + 1);
  }
  const geometry = new T.BufferGeometry();
  geometry.setAttribute("position", new T.Float32BufferAttribute(position, 3));
  geometry.setAttribute("uv", new T.Float32BufferAttribute(uv, 2));
  geometry.setIndex(index);
  geometry.computeVertexNormals();
  s.shape(geometry, "paint", water, lacquer);
}

function banks(s: Structure, plan: CityPlan, river: River, tree: (luck: Luck, x: number, z: number, r?: number) => void) {
  const luck = randomStream(plan.seed + 31),
    ends = plan.roads.filter((r) => Math.abs(r.z - river.z) < river.band).map((r) => r.x),
    [west, east] = [Math.min(...ends), Math.max(...ends)];
  const bridges = plan.roads.filter((r) => r.bridge);
  luck();
  for (let x = west; x < east; x += 6)
    for (const e of [-1, 1]) {
      const [a, b] = [x, x + 6].map((at) => riverAt(river, at) + e * (river.width / 2 + 0.4)),
        yaw = -Math.atan2(b - a, 6);
      s.use("concrete");
      s.box(x + 3, 0.4, (a + b) / 2, 6.2, 1.2, 0.8, 0xbdb7a8, yaw);
      s.noShadow(() => {
        s.use("paving");
        s.box(x + 3, 0.14, (a + b) / 2 + e * 3.2, 6.3, 0.32, 3.2, 0xb9b3a4, yaw);
      });
      if (luck() < 0.45 && !bridges.some((r) => Math.abs(r.x - x - 3) < r.width / 2 + 4)) tree(luck, x + 3, (a + b) / 2 + e * 6.6, 1.9 + luck());
    }
}

/** Trees between the last streets and the fields, thinner further out. */
function outskirts(plan: CityPlan, luck: Luck, put: (x: number, z: number) => void) {
  const built = [...plan.blocks, ...plan.roads, ...plan.crossings],
    step = 7,
    far = 52;
  for (let x = -plan.reach.x - far; x < plan.reach.x + far; x += step)
    for (let z = -plan.reach.z - far; z < plan.reach.z + far; z += step) {
      const [u, v, dice] = [x + luck() * step, z + luck() * step, luck()];
      if (dice > 0.4) continue;
      let away = Infinity;
      for (const r of built) away = Math.min(away, Math.max(Math.abs(u - r.x) - r.width / 2, Math.abs(v - r.z) - r.depth / 2));
      if (away < 3 || dice > (away < 11 ? 0.4 : 0.14 * (1 - away / far))) continue;
      if (plan.river && Math.abs(v - riverAt(plan.river, u)) < plan.river.band / 2 + 4) continue;
      put(u, v);
    }
}

/** The avenues leave the city and wind through the fields. Those beside a river turn away from it. */
function waysOut(plan: CityPlan, luck: Luck) {
  return avenues(plan).map(({ along, way, at, end }) => {
    const start = onMap(way * end * model),
      side = at * model;
    const away = plan.river && along === "x" ? Math.sign(at - plan.river.z) || 1 : luck() < 0.5 ? -1 : 1;
    const bend = away * (14 + luck() * 30),
      turn = 90 + luck() * 40;
    return Array.from({ length: 116 }, (_, i) => {
      const u = i * 5,
        off = side + Math.min(1, u / 110) ** 2 * bend * Math.sin(Math.min(Math.PI * 0.5, u / turn));
      return along === "x" ? new T.Vector2(way * (start + u), off) : new T.Vector2(off, way * (start + u));
    });
  });
}

// ---------------------------------------------------------------- buildings

function build(s: Structure, b: Building, look: Look, fine: boolean) {
  const luck = randomStream(b.seed);
  luck();
  const sideways = b.front % 2 === 1,
    [w, d] = sideways ? [b.depth, b.width] : [b.width, b.depth];
  s.turned(b.x, b.z, quarter(b.front), () => {
    if (b.use === "tower") tower(s, w, d, b.floors, luck);
    else if (b.use === "slab") slab(s, w, d, b.floors, look, luck, fine);
    else if (b.use === "centre") centre(s, w, d, b.floors, look, luck, fine);
    else if (b.use === "terrace") terrace(s, w, d, b.homes, look, luck, fine);
    else house(s, w, d, look, luck, fine);
  });
}

/** A roof over a building whose ridge runs along its front. */
function gable(s: Structure, w: number, d: number, eaves: number, slope: number, wall: number, brick: boolean, tiles: number) {
  const rise = Math.tan(slope) * (d / 2),
    over = 0.45,
    length = (d / 2 + over) / Math.cos(slope),
    middle = eaves + rise - (Math.tan(slope) * (d / 2 + over)) / 2;
  s.use("rooftile");
  for (const k of [-1, 1]) s.box(0, middle + 0.12, (k * (d / 2 + over)) / 2, w + 0.5, 0.22, length, tiles, 0, 0, slope * k);
  s.noShadow(() => {
    for (const e of [-1, 1]) {
      const shape = new T.Shape([new T.Vector2(-d / 2, eaves - 0.02), new T.Vector2(d / 2, eaves - 0.02), new T.Vector2(0, eaves + rise)]);
      s.shape(new T.ShapeGeometry(shape).rotateY((e * Math.PI) / 2).translate((e * w) / 2, 0, 0), brick ? "brick" : "render", wall);
    }
  });
  return eaves + rise;
}

/** A flat roof with a parapet, and what stands on it. */
function lid(s: Structure, w: number, d: number, top: number, wall: number, look: Look, luck: Luck) {
  s.use("concrete");
  s.box(0, top + 0.35, 0, w + 0.3, 0.7, d + 0.3, new T.Color(wall).multiplyScalar(0.92));
  s.noShadow(() => {
    s.use("asphalt");
    s.box(0, top + 0.72, 0, w - 0.9, 0.08, d - 0.9, 0x8d8a83);
  });
  if (w < 8) return top + 0.7;
  s.use("concrete");
  const u = (luck() - 0.5) * (w - 7);
  s.box(u, top + 1.7, -d * 0.12, 3.4, 2.4, 3, 0xb9b4a9);
  if (look.tanks && luck() < 0.6) {
    s.use("steel");
    s.pipe([-u * 0.8 + 1, top + 0.7, d * 0.2], [-u * 0.8 + 1, top + 2.5, d * 0.2], 0.9, luck() < 0.5 ? 0x2f3336 : 0xb8c2c6);
  }
  return top + 2.9;
}

/** Windows of one storey after the other as bands of glass, with piers between them. */
function windows(s: Structure, w: number, d: number, from: number, floors: number, wall: number, surface: "brick" | "render" | "concrete", fine: boolean, sides = false) {
  s.noShadow(() => {
    s.use("glass");
    for (let i = 0; i < floors; i++) {
      const y = from + i * storey + 1.75;
      s.box(0, y, 0, w - 1.2, 1.7, d + 0.12, glass);
      if (sides) s.box(0, y, 0, w + 0.12, 1.7, d - 1.2, glass);
    }
    if (!fine) return;
    s.use(surface);
    const tall = floors * storey;
    const piers = (long: number, box: (u: number) => void) => {
      const count = Math.max(1, Math.round((long - 1.2) / 2.9));
      for (let i = 1; i < count; i++) box(-long / 2 + 0.6 + (i * (long - 1.2)) / count);
    };
    piers(w, (u) => s.box(u, from + tall / 2, 0, 1.35, tall, d + 0.2, wall));
    if (sides) piers(d, (v) => s.box(0, from + tall / 2, v, w + 0.2, tall, 1.35, wall));
  });
}

function skin(look: Look, luck: Luck) {
  const pick = chooser(luck),
    brick = luck() < look.brick;
  return { brick, wall: pick(brick ? look.bricks : look.walls), surface: brick ? ("brick" as const) : ("render" as const) };
}

function tower(s: Structure, w: number, d: number, floors: number, luck: Luck) {
  const tall = floors * storey,
    tints = [0x274659, 0x2d4a4c, 0x3a4a5c, 0x33403f],
    frame = [0xd6d8d6, 0x8f969b, 0x4a5157, 0xc9bfae][Math.floor(luck() * 4)],
    ribbed = luck() < 0.55;
  s.use("concrete");
  s.box(0, 3.4, 0, w + 5, 6.8, d + 5, 0xc4c0b6);
  s.noShadow(() => {
    s.use("glass");
    s.box(0, 2.6, 0, w + 5.1, 3.6, d + 5.1, glass);
  });
  // Some step back near the top.
  const cut = luck() < 0.45 ? 0.72 : 1,
    parts: [number, number, number, number][] = cut < 1 ? [[w, d, 6.8, tall * cut], [w * 0.76, d * 0.76, tall * cut, tall]] : [[w, d, 6.8, tall]];
  const tint = tints[Math.floor(luck() * tints.length)];
  for (const [pw, pd, low, high] of parts) {
    s.use("glass");
    s.box(0, (low + high) / 2, 0, pw, high - low, pd, tint);
    s.noShadow(() => {
      s.use("steel");
      if (ribbed)
        for (const [long, across, turn] of [[pw, pd, false], [pd, pw, true]] as const)
          for (let u = 2.6 - long / 2; u < long / 2 - 1; u += 3.4) turn ? s.box(0, (low + high) / 2, u, across + 0.5, high - low, 0.4, frame) : s.box(u, (low + high) / 2, 0, 0.4, high - low, across + 0.5, frame);
      else for (let y = low + storey; y < high; y += storey) s.box(0, y, 0, pw + 0.4, 0.7, pd + 0.4, frame);
    });
    s.use("concrete");
    s.box(0, high + 0.4, 0, pw + 0.5, 0.8, pd + 0.5, frame);
  }
  s.use("steel");
  s.box(0, tall + 2, 0, w * 0.4, 3.2, d * 0.4, 0x8c9296);
  if (luck() < 0.4) s.pipe([w * 0.12, tall, 0], [w * 0.12, tall + 11, 0], 0.18, 0xc7ccd0);
}

function slab(s: Structure, w: number, d: number, floors: number, look: Look, luck: Luck, fine: boolean) {
  const { wall, surface } = skin({ ...look, brick: look.brick * 0.5 }, luck),
    tall = floors * storey;
  s.use(surface);
  s.box(0, tall / 2, 0, w, tall, d, wall);
  windows(s, w, d, 0, floors, wall, surface, fine);
  // Balconies on the sunny side.
  const count = Math.floor(w / 9),
    front = chooser(luck)([0xe6e3da, 0x7f8f96, 0xc98a5a, 0x5e7a6a]);
  s.noShadow(() => {
    s.use("concrete");
    for (let i = 0; i < count; i++) for (let k = 1; k < floors; k++) s.box((i + 0.5 - count / 2) * 9, k * storey + 0.5, d / 2 + 0.7, 4.2, 1.1, 1.4, front);
  });
  return lid(s, w, d, tall, wall, look, luck);
}

function centre(s: Structure, w: number, d: number, floors: number, look: Look, luck: Luck, fine: boolean, own?: { wall: number; brick: boolean }) {
  const pick = chooser(luck),
    { wall, surface, brick } = own ? { ...own, surface: own.brick ? ("brick" as const) : ("render" as const) } : skin(look, luck),
    tall = floors * storey + 0.6;
  s.use(surface);
  s.box(0, tall / 2, 0, w, tall, d, wall);
  windows(s, w, d, storey + 0.6, floors - 1, wall, surface, fine);
  // Shops on the ground floor.
  s.noShadow(() => {
    s.use("glass");
    s.box(0, 1.9, d / 2, w - 1, 2.6, 0.2, glass);
    s.use("paint");
    s.box(0, 3.5, d / 2 + 0.1, w - 0.6, 0.7, 0.35, pick([0x2f4a3c, 0x7a2a26, 0x23364f, 0x2b2d30, 0xa8803c, 0xd8d3c4]));
    if (luck() < 0.4) {
      s.use("fabric");
      s.box((luck() - 0.5) * (w - 6), 3, d / 2 + 1, 4.5, 0.12, 1.9, pick([0xa83a30, 0x2f6a50, 0xe0d8c0, 0x2d4f78]), 0, 0, 0.32);
    }
  });
  if (look.slope && luck() < look.pitched) {
    const top = gable(s, w, d, tall, look.slope, wall, brick, pick(look.roofs));
    if (look.chimneys) chimney(s, w / 2 - 0.9, top);
    return top;
  }
  return lid(s, w, d, tall, wall, look, luck);
}

function chimney(s: Structure, u: number, ridge: number) {
  s.use("brick");
  s.box(u, ridge + 0.3, 0, 0.9, 2.2, 1.3, 0x8f5f4b);
}

/** A window of a house in its frame. `way` is 1 on the front and -1 on the back. */
function pane(s: Structure, u: number, y: number, d: number, way: number, width: number, height: number, frame: number, fine: boolean) {
  if (fine) {
    s.use("paint");
    s.box(u, y, way * (d / 2 + 0.02), width + 0.3, height + 0.3, 0.1, frame);
  }
  s.use("glass");
  s.box(u, y, way * (d / 2 + 0.06), width, height, 0.1, glass);
}

function terrace(s: Structure, w: number, d: number, homes: number, look: Look, luck: Luck, fine: boolean) {
  const pick = chooser(luck),
    { wall, brick, surface } = skin(look, luck),
    each = w / homes,
    eaves = 6,
    tiles = pick(look.roofs);
  // In colourful places every home has its own colour.
  if (look.walled)
    for (let i = 0; i < homes; i++) {
      s.use(surface);
      s.box((i + 0.5 - homes / 2) * each, eaves / 2, 0, each, eaves, d, pick(look.walls));
    }
  else {
    s.use(surface);
    s.box(0, eaves / 2, 0, w, eaves, d, wall);
  }
  s.noShadow(() => {
    for (let i = 0; i < homes; i++) {
      const u = (i + 0.5 - homes / 2) * each,
        e = i % 2 ? -1 : 1;
      pane(s, u + e * 0.9, 1.7, d, 1, 1.9, 1.6, look.frames, fine);
      pane(s, u, 4.5, d, 1, 2.6, 1.3, look.frames, fine);
      pane(s, u, 3.1, d, -1, 2.6, 3.8, look.frames, false);
      s.use("paint");
      s.box(u - e * 1.6, 1.4, d / 2 + 0.06, 1, 2.1, 0.12, pick(look.doors));
    }
  });
  if (!look.slope) {
    lid(s, w, d, eaves, wall, look, luck);
    return;
  }
  const top = gable(s, w, d, eaves, look.slope, wall, brick, tiles);
  if (look.chimneys) for (let i = 1; i < homes; i += 2) chimney(s, (i - homes / 2) * each, top);
}

function house(s: Structure, w: number, d: number, look: Look, luck: Luck, fine: boolean) {
  const pick = chooser(luck),
    { wall, brick, surface } = skin(look, luck),
    low = luck() < 0.25,
    eaves = low ? 3.2 : 5.8,
    tiles = pick(look.roofs);
  s.use(surface);
  s.box(0, eaves / 2, 0, w, eaves, d, wall);
  const wing = w > 11 ? (luck() < 0.5 ? -1 : 1) : 0;
  if (wing) s.box(wing * (w / 2 - 2.2), eaves / 2 - 0.2, d / 2 + 0.8, 4, eaves - 0.4, 1.8, wall);
  s.noShadow(() => {
    const across = Math.max(2, Math.round(w / 5) & ~1);
    for (const u of Array.from({ length: across }, (_, i) => ((i + 0.5) / across - 0.5) * (across > 2 ? 0.96 : 1.2) * w))
      for (const y of low ? [1.75] : [1.75, 4.4]) for (const way of [1, -1]) pane(s, u, y, d + (way > 0 && wing * u > 0 ? 3.4 : 0), way, 2.1, 1.4, look.frames, fine);
    s.use("paint");
    s.box(0, 1.4, d / 2 + 0.06, 1.1, 2.2, 0.12, pick(look.doors));
    // The way to the door, and a drive.
    s.use("paving");
    s.box(0, floor + 0.03, d / 2 + 2.6, 1.5, 0.1, 5, 0xb5b0a2);
    s.box(-wing * (w / 2 + 2) || w / 2 + 2, floor + 0.03, d / 2 - 1, 3, 0.1, 12, 0x9c988d);
  });
  if (luck() < 0.5) car(s, -wing * (w / 2 + 2) || w / 2 + 2, floor, d / 2, 0, paintOf(luck));
  if (look.slope) {
    const top = gable(s, w, d, eaves, look.slope * 0.92, wall, brick, tiles);
    if (look.chimneys) chimney(s, w / 2 - 1.2, top);
  } else lid(s, w, d, eaves, wall, look, luck);
  if (look.walled) {
    s.use("render");
    for (const e of [-1, 1]) s.box((e * (w + 4.4)) / 2, floor + 0.7, 0, 0.25, 1.5, d + 7, wall);
  } else {
    s.use("lawn");
    for (const e of [-1, 1]) s.box((e * (w + 5)) / 2, floor + 0.6, -d / 2 - 2, 0.7, 1.3, 7, 0x31471d);
  }
  // A pool here and there where it is warm.
  if (look.palms > 0.04 && luck() < 0.22) pool(s, w * 0.1, -d / 2 - 5, 6.5, 3.6);
}

function pool(s: Structure, x: number, z: number, w: number, d: number) {
  s.noShadow(() => {
    s.use("paving");
    s.box(x, floor + 0.05, z, w + 2, 0.14, d + 2, 0xdcd6c6);
    s.wear = lacquer;
    s.use("paint");
    s.box(x, floor + 0.09, z, w, 0.14, d, 0x3fa3b5);
    s.wear = 0.1;
  });
}

// ---------------------------------------------------------------- places

const places: Record<Venue, (s: Structure, plot: Plot, look: Look, name: string, fine: boolean) => number> = {
  hotel(s, { width: w, depth: d, floors }, _look, name, fine) {
    const wall = 0xe8dfca,
      tall = floors * storey + 1.4;
    s.use("render");
    s.box(0, tall / 2, 0, w, tall, d, wall);
    windows(s, w, d, 4.7, floors - 1, wall, "render", fine, true);
    s.noShadow(() => {
      s.use("glass");
      s.box(0, 2.3, d / 2, w - 2, 3.4, 0.2, glass);
    });
    s.use("concrete");
    s.box(0, tall + 0.4, 0, w + 1.2, 0.8, d + 1.2, 0xf3ecdc);
    s.box(0, 4.6, 0, w + 0.6, 0.5, d + 0.6, 0xf3ecdc);
    // A porch to arrive under, with lamps.
    s.use("steel");
    s.box(0, 4.3, d / 2 + 2, 9, 0.35, 3.6, 0x3b2f2a);
    for (const e of [-1, 1]) {
      s.pipe([e * 4, floor, d / 2 + 3.4], [e * 4, 4.2, d / 2 + 3.4], 0.14, 0xb08d4a);
      s.lamp(0.9, e * 2, 4.08, d / 2 + 2, 1, 0.1, 1, warm);
    }
    s.pool({ x: 0, z: d / 2 + 2, height: 4, reach: 13, colour: warm, power: 0.9 });
    s.use("fabric");
    s.box(0, floor + 0.02, d / 2 + 2, 2.4, 0.08, 4, 0x8a2430);
    s.sign(name, 0, tall + 2.6, d / 2 - 1, Math.min(w - 4, 27), 3.4, "#3b2f2a");
    // A fountain to drive around, flags, and cars that wait for guests.
    const front = d / 2 + 13;
    s.use("asphalt");
    s.noShadow(() => s.pipe([0, floor, front], [0, floor + 0.08, front], 9.5, 0x77756f));
    s.use("concrete");
    s.pipe([0, floor, front], [0, floor + 0.9, front], 4, 0xd8d2c2);
    s.shape(new T.CircleGeometry(3.5, 28).rotateX(-Math.PI / 2).translate(0, floor + 0.96, front), "paint", water, lacquer);
    s.pipe([0, floor, front], [0, floor + 2.8, front], 0.5, 0xd8d2c2);
    for (const e of [-1, 1]) {
      car(s, e * 6.8, floor + 0.08, front, 0, 0x15181c);
      for (const u of [12, 15]) {
        s.use("steel");
        s.pipe([e * u, floor, front - 4], [e * u, 9.5, front - 4], 0.09, 0xd8dcde);
        s.use("fabric");
        s.box(e * u + 1.1, 8.6, front - 4, 2.1, 1.4, 0.06, u > 12 ? 0x8a2430 : 0xf3ecdc);
      }
    }
    return tall + 4.5;
  },
  restaurant(s, { width: w, depth: d, floors }, look, name, fine) {
    const luck = randomStream(77),
      top = centre(s, w, d, floors, { ...look, pitched: look.slope ? 1 : 0 }, luck, fine, { wall: 0xb9543a, brick: false });
    s.sign(name, 0, 4.4, d / 2 + 0.4, Math.min(w - 1, 18), 2, "#2a1a16");
    // Striped awnings, and tables under parasols.
    s.noShadow(() => {
      s.use("fabric");
      for (let i = 0; i < 8; i++) s.box((i - 3.5) * (w / 8.4), 3.1, d / 2 + 0.95, w / 8.4, 0.12, 1.9, i % 2 ? 0xf2ede0 : 0xa8322b, 0, 0, 0.3);
    });
    for (let i = 0; i < 18; i++) table(s, ((i % 6) - 2.5) * (w / 6), d / 2 + 3.4 + Math.floor(i / 6) * 3.6, i % 2 ? 0xf2ede0 : 0xa8322b);
    fence(s, w + 3, d / 2 + 1.5, 12.5);
    s.lamp(0.6, 0, 2.7, d / 2 + 0.3, w - 2, 0.1, 0.1, warm);
    s.pool({ x: 0, z: d / 2 + 1.5, height: 3, spread: [w / 2, 1], reach: 9, colour: warm, power: 0.8 });
    return top + 1;
  },
  estate_agent(s, { width: w, depth: d, floors }, look, name, fine) {
    const luck = randomStream(31),
      top = centre(s, w, d, floors, { ...look, pitched: look.slope ? 1 : 0 }, luck, fine, { wall: 0xeef0ea, brick: false });
    s.use("paint");
    s.box(0, 3.75, d / 2 + 0.25, w - 0.2, 1.5, 0.4, 0x1f6f6b);
    s.sign(name, 0, 4.2, d / 2 + 0.48, Math.min(w - 1, 17), 2, "#1f6f6b");
    // Boards of homes for sale on the lawn.
    s.noShadow(() => {
      s.use("lawn");
      s.box(0, floor + 0.06, d / 2 + 7.5, w, 0.12, 6, look.lawn);
    });
    for (let i = 0; i < 5; i++) {
      const u = (i - 2) * (w / 5.5);
      s.use("timber");
      s.pipe([u, floor, d / 2 + 7.5], [u, floor + 3.2, d / 2 + 7.5], 0.1, 0xf0eee6);
      s.use("paint");
      s.box(u + 0.95, floor + 2.5, d / 2 + 7.5, 1.8, 1.3, 0.1, i % 2 ? 0xf0f4f0 : 0x1f6f6b);
    }
    // Pictures of homes in the window.
    s.noShadow(() => {
      for (let i = 0; i < 6; i++) s.lamp(0.25, (i - 2.5) * 1.5, 1.9, d / 2 + 0.16, 1.1, 0.9, 0.06, [0xf4e3b8, 0xcfe3ea, 0xe8d5c2][i % 3]);
    });
    s.pool({ x: 0, z: d / 2 + 1, height: 3, spread: [w / 2, 0], reach: 7, colour: 0xe8f6ff, power: 0.6 });
    return top + 1;
  },
  pub(s, { width: w, depth: d, floors }, look, name, fine) {
    const luck = randomStream(53),
      top = centre(s, w, d, floors, { ...look, pitched: look.slope ? 1 : 0, chimneys: true }, luck, fine, { wall: look.brick > 0.5 ? 0x8a4f3c : 0xe6d7b4, brick: look.brick > 0.5 });
    s.use("paint");
    s.box(0, 2, d / 2 + 0.12, w + 0.1, 3.1, 0.3, 0x1d3a2c);
    s.noShadow(() => {
      s.use("glass");
      for (const u of [-0.36, -0.14, 0.14, 0.36]) s.box(u * w, 2.1, d / 2 + 0.3, 2, 1.7, 0.06, 0x6a5a30);
    });
    s.sign(name, 0, 4.4, d / 2 + 0.4, Math.min(w - 1, 18), 2, "#14281e");
    // The board over the pavement, barrels and benches.
    s.use("timber");
    s.pipe([w / 2 - 0.4, 6.2, d / 2], [w / 2 - 0.4, 6.2, d / 2 + 2], 0.08, 0x2a2420);
    s.box(w / 2 - 0.4, 5.3, d / 2 + 1.3, 0.14, 1.5, 1.2, 0xc9a24a);
    // The garden, with lamps on a string from post to post.
    s.noShadow(() => {
      s.use("lawn");
      s.box(0, floor + 0.03, d / 2 + 9, w + 2, 0.12, 11.5, look.lawn);
    });
    s.use("timber");
    for (let i = 0; i < 10; i++) {
      const [u, v] = [((i % 5) - 2) * (w / 5.2), d / 2 + 6.4 + Math.floor(i / 5) * 5];
      s.box(u, floor + 0.85, v, 3, 0.14, 1.1, 0x9a7650);
      for (const e of [-1, 1]) s.box(u, floor + 0.5, v + e * 1, 3, 0.12, 0.4, 0x9a7650);
    }
    for (const v of [d / 2 + 4, d / 2 + 14])
      for (let i = 0; i <= 4; i++) {
        const u = (i - 2) * (w / 4);
        s.pipe([u, floor, v], [u, floor + 3.4, v], 0.09, 0x3a2f28);
        if (i < 4) for (let k = 1; k < 4; k++) s.lamp(0.7, u + (k * w) / 16, floor + 3.3 - (k === 2 ? 0.5 : 0.3), v, 0.24, 0.24, 0.24, warm);
      }
    fence(s, w + 3, d / 2 + 2.6, 12.8);
    // A string of lamps, so that it stands out at night.
    for (let i = 0; i < 9; i++) s.lamp(0.8, (i - 4) * (w / 9), 3.65 - Math.abs(i % 2) * 0.2, d / 2 + 0.6, 0.22, 0.22, 0.22, warm);
    s.pool({ x: 0, z: d / 2 + 6, height: 3.4, spread: [w / 2, 4], reach: 13, colour: warm, power: 1 });
    return top + 1.5;
  },
  car_dealer(s, { width: w, depth: d }, _look, name) {
    s.wear = 0;
    s.use("glass");
    s.box(0, 3.2, 0, w, 6, d, 0x365a6c);
    s.use("concrete");
    s.box(0, 3.2, -d / 2 + 2, w + 0.3, 6.1, 4.3, 0xe6e8e8);
    s.use("cladding");
    s.box(0, 6.9, 0, w + 1.6, 1.6, d + 1.6, 0xf0f2f2);
    s.box(0, 7.75, 0, w + 1.7, 0.2, d + 1.7, 0xc23a2c);
    s.sign(name, 0, 9.6, d / 2, Math.min(w - 6, 24), 3, "#c23a2c");
    const shown = [0xb3261e, 0x1f4f8f, 0xe9eae8, 0x1d1f22, 0xd9a21b, 0x2f6b4f, 0x8f979c];
    const count = Math.floor(w / 4.6);
    for (let i = 0; i < count; i++) {
      const u = (i + 0.5 - count / 2) * 4.6;
      if (i % 2) car(s, u, 0.4, 2, 0.5, shown[(i * 3) % shown.length]);
      car(s, u, floor, d / 2 + 6, -0.45, shown[(i * 5 + 2) % shown.length]);
    }
    s.use("steel");
    for (const e of [-1, 0, 1]) {
      const x = e * (w / 2 + 1);
      s.pipe([x, floor, d / 2 + 11], [x, 9, d / 2 + 11], 0.09, 0xd8dcde);
      s.use("fabric");
      s.box(x + 0.65, 6.9, d / 2 + 11, 1.2, 3.6, 0.06, e ? 0xc23a2c : 0xf0f2f2);
    }
    s.pool({ x: 0, z: d / 2 + 6, height: 6, spread: [w / 2, 3], reach: 14, colour: 0xe8f2ff, power: 1.1 });
    return 11.5;
  },
  hospital(s, { width: w, depth: d, floors }, _look, name, fine) {
    const wall = 0xf1f3f1,
      blue = 0x2f6f9f,
      tall = floors * storey,
      deep = d * 0.6,
      back = deep / 2 - d / 2,
      face = back + deep / 2;
    s.use("render");
    s.box(0, tall / 2, back, w, tall, deep, wall);
    s.box(-w * 0.3, storey * 1.5, d / 2 - (d - deep) / 2, w * 0.4, storey * 3, d - deep, wall);
    s.turned(0, back, 0, () => windows(s, w, deep, storey, floors - 1, wall, "render", fine, true));
    s.turned(-w * 0.3, d / 2 - (d - deep) / 2, 0, () => windows(s, w * 0.4, d - deep, 0, 3, wall, "render", fine, true));
    s.use("cladding");
    s.box(w / 2 - 4, tall / 2 + 1.5, back, 7, tall + 3, deep + 0.8, blue);
    s.use("concrete");
    s.box(0, tall + 0.4, back, w + 0.6, 0.8, deep + 0.6, 0xdfe3e2);
    // A glass hall, and a roof for the ambulances.
    s.use("glass");
    s.box(w * 0.08, 3.4, face + 2, w * 0.3, 6.4, 5, 0x3d6f86);
    s.use("cladding");
    s.box(w * 0.3, 4.6, face + 5, w * 0.34, 0.5, 9, blue);
    s.use("steel");
    for (const e of [-1, 1]) s.pipe([w * 0.3 + e * w * 0.15, floor, face + 9], [w * 0.3 + e * w * 0.15, 4.4, face + 9], 0.16, 0xd8dcde);
    for (const [u, v] of [[w * 0.24, face + 6], [w * 0.36, face + 7], [w * 0.1, d / 2 + 9]]) ambulance(s, u, v);
    s.sign(name, -w * 0.08, tall - 2, back + deep / 2 + 0.3, Math.min(w * 0.72, 30), 3, "#2f6f9f");
    // The place for the helicopter.
    const [u, y] = [-w * 0.22, tall + 1.6];
    s.use("concrete");
    s.pipe([u, tall, back], [u, y, back], 6.4, 0x6a7276);
    for (const [x, z, long, wide] of [[-1.7, 0, 0.9, 6], [1.7, 0, 0.9, 6], [0, 0, 3, 0.9]]) s.mark(u + x, y + 0.08, back + z, long, wide, 0xffffff, 0);
    for (let i = 0; i < 8; i++) s.lamp(0.8, u + Math.cos((i * Math.PI) / 4) * 6, y + 0.15, back + Math.sin((i * Math.PI) / 4) * 6, 0.3, 0.3, 0.3, 0xe8f6ff);
    s.pool({ x: w * 0.15, z: face + 7, height: 4.4, spread: [w * 0.3, 2], reach: 16, colour: 0xe8f4ff, power: 1.1 });
    return tall + 9;
  },
  golf_club(s, plot, look, name, fine) {
    const { width: w, depth: d } = plot,
      grass = new T.Color(look.lawn).lerp(new T.Color(0x5f9440), 0.6);
    s.wear = 0;
    s.noShadow(() => {
      for (const hole of holesOf(plot)) {
        const line = hole.getPoints(26);
        const strip = new T.Shape([1, -1].flatMap((e) => {
          const edge = line.map((p, i) => {
            const [a, b] = [line[Math.max(0, i - 1)], line[Math.min(line.length - 1, i + 1)]],
              way = b.clone().sub(a).normalize(),
              half = fairway * (0.72 + 0.28 * Math.sin((i / 26) * Math.PI * 3)) * Math.min(1, 0.45 + i / 6, 0.45 + (26 - i) / 6);
            return new T.Vector2(p.x - way.y * half * e, -(p.y + way.x * half * e));
          });
          return e > 0 ? edge : edge.reverse();
        }));
        s.shape(new T.ShapeGeometry(strip).rotateX(-Math.PI / 2).translate(0, floor + 0.1, 0), "lawn", grass);
        const [tee, green, before] = [line[0], line[26], line[22]];
        const disc = (x: number, z: number, wide: number, deep: number, up: number, colour: T.ColorRepresentation, surface: "lawn" | "render" = "lawn") =>
          s.shape(new T.CircleGeometry(1, 24).rotateX(-Math.PI / 2).scale(wide, 1, deep).translate(x, floor + up, z), surface, colour);
        const beside = before.clone().sub(green).rotateAround(new T.Vector2(), Math.PI / 2).normalize().multiplyScalar(8);
        disc(green.x, green.y, 6.4, 5.4, 0.2, new T.Color(0x86bd52).lerp(grass, 0.15));
        disc(green.x + beside.x, green.y + beside.y, 3.4, 2.4, 0.2, 0xe9dbab, "render");
        disc(before.x - beside.x * 0.9, before.y - beside.y * 0.9, 2.8, 2.2, 0.2, 0xe9dbab, "render");
        s.use("lawn");
        s.box(tee.x, floor + 0.12, tee.y, 4, 0.2, 4, grass);
        s.use("steel");
        s.pipe([green.x, floor, green.y], [green.x, floor + 7, green.y], 0.12, 0xf4f4f0);
        s.use("fabric");
        s.box(green.x + 1.4, floor + 6.1, green.y, 2.7, 1.6, 0.1, 0xd0302a);
      }
      s.shape(new T.CircleGeometry(1, 28).rotateX(-Math.PI / 2).scale(w * 0.1, 1, d * 0.07).translate(-w * 0.04, floor + 0.12, d * 0.09), "paint", water, lacquer);
    });
    // The clubhouse with its terrace, and carts in a row.
    const [u, v] = clubhouse(plot);
    s.turned(u, v, 0, () => {
      s.use("render");
      s.box(0, 2.4, 0, 27, 4.8, 9, 0xf0e8d6);
      s.box(-8, 4.4, 1, 9, 8.8, 9.6, 0xf0e8d6);
      s.noShadow(() => {
        s.use("glass");
        s.box(4.5, 2.5, 4.55, 16, 2.6, 0.1, glass);
        for (const y of [2.5, 6.6]) s.box(-8, y, 5.85, 6, 2, 0.1, glass);
      });
      gable(s, 27, 9, 4.8, 0.5, 0xf0e8d6, false, 0x4d5a52);
      if (fine) for (let i = 0; i < 4; i++) table(s, 1 + i * 3.4, 7, i % 2 ? 0xf2ede0 : 0x1f4a30);
      for (let i = 0; i < 4; i++) cart(s, -13 + i * 2.4, 9.5);
    });
    s.turned(u - 8, v + 1, Math.PI / 2, () => gable(s, 9.6, 9, 8.8, 0.62, 0xf0e8d6, false, 0x4d5a52));
    s.sign(name, u + 4.5, 6.4, v + 5.2, 17, 2, "#1f4a30");
    s.pool({ x: u, z: v + 6, height: 4, spread: [10, 1], reach: 12, colour: warm, power: 0.8 });
    return 12;
  },
};

/** How far the paved court reaches from the door. */
const courts: Record<Venue, number> = { hotel: 99, restaurant: 17, estate_agent: 12, car_dealer: 0, pub: 18, hospital: 16, golf_club: 0 };
/** Half the width of a fairway. */
const fairway = 6.5;
/** The holes of the course as lines from the tee to the green, from the middle of its plot. */
function holesOf({ width: w, depth: d }: Plot) {
  const at = (x: number, z: number) => new T.Vector2(x * w, z * d);
  return [
    new T.QuadraticBezierCurve(at(-0.42, -0.24), at(-0.1, -0.52), at(0.4, -0.3)),
    new T.QuadraticBezierCurve(at(0.42, -0.1), at(0.12, 0.1), at(-0.4, -0.06)),
    new T.QuadraticBezierCurve(at(-0.42, 0.16), at(-0.3, 0.44), at(-0.02, 0.3)),
  ];
}
const clubhouse = ({ width: w, depth: d }: Plot) => [w / 2 - 19, d / 2 - 17] as const;
/** Whether a tree may stand at a place on the course. */
function rough(plot: Plot, x: number, z: number) {
  const [u, v] = clubhouse(plot),
    here = new T.Vector2(x, z);
  if (Math.abs(x - u) < 19 && z > v - 8) return false;
  if (Math.hypot(x + plot.width * 0.04, z - plot.depth * 0.09) < plot.width * 0.1 + 3) return false;
  return holesOf(plot).every((hole) => hole.getPoints(16).every((p) => p.distanceTo(here) > fairway + 4));
}

function cart(s: Structure, x: number, z: number) {
  s.use("paint");
  s.box(x, floor + 0.7, z, 1.2, 0.7, 2.2, 0xf4f4f0);
  s.box(x, floor + 2, z - 0.2, 1.3, 0.1, 1.7, 0xf4f4f0);
}

function ambulance(s: Structure, x: number, z: number) {
  s.use("paint");
  s.box(x, floor + 1.6, z - 0.6, 2.1, 2.5, 4.4, 0xf6f7f4);
  s.box(x, floor + 1.1, z + 2.3, 2, 1.5, 1.5, 0xf6f7f4);
  s.noShadow(() => {
    s.box(x, floor + 1.3, z - 0.6, 2.16, 0.6, 4.3, 0xd9c21f);
    s.lamp(1, x, floor + 2.95, z + 1.2, 1.5, 0.22, 0.4, 0x3a8bff);
  });
}

/** Low boxes with plants on the three outer sides of a terrace that begins at `from`. */
function fence(s: Structure, w: number, from: number, deep: number) {
  const plants = (x: number, z: number, width: number, depth: number) => {
    s.use("timber");
    s.box(x, floor + 0.3, z, width, 0.6, depth, 0x6b513a);
    s.use("lawn");
    s.box(x, floor + 0.85, z, width - 0.2, 0.6, depth - 0.2, 0x3f5e2a);
  };
  for (const e of [-1, 1]) {
    plants((e * w) / 2, from + deep / 2, 0.8, deep);
    // The way in is in the middle.
    plants((e * (w / 2 + 2)) / 2, from + deep, w / 2 - 2, 0.8);
  }
}

function table(s: Structure, x: number, z: number, colour: number) {
  s.use("timber");
  s.pipe([x, floor, z], [x, floor + 0.75, z], 0.45, 0x6f5138);
  s.pipe([x, floor, z], [x, floor + 2.4, z], 0.04, 0xe6e0d0);
  s.shape(new T.ConeGeometry(1.35, 0.55, 8).translate(x, floor + 2.55, z), "fabric", colour);
}

// ---------------------------------------------------------------- small things

const paints = [0xe9eae8, 0x2b2f35, 0x7c1a1c, 0x1d2a44, 0x9ca2a7, 0x24507e, 0x5b6166, 0xd8d3c4, 0xb5551f];
const paintOf = (luck: Luck) => paints[Math.floor(luck() * paints.length)];

/** From the air a car is its paint, its windows and the shadow under it. */
export function car(s: Structure, x: number, y: number, z: number, yaw: number, colour: T.ColorRepresentation) {
  const { frame } = { frame: { sin: Math.sin(yaw), cos: Math.cos(yaw) } },
    back = -0.25,
    wear = s.wear;
  s.wear = lacquer;
  s.use("paint");
  s.box(x, y + 0.68, z, 1.82, 0.62, 4.4, colour, yaw);
  s.box(x + frame.sin * back, y + 1.46, z + frame.cos * back, 1.5, 0.1, 1.9, colour, yaw);
  s.wear = wear;
  s.noShadow(() => {
    s.use("rubber");
    s.box(x, y + 0.25, z, 1.7, 0.42, 3.9, 0x1c1d1f, yaw);
    s.use("glass");
    s.box(x + frame.sin * back, y + 1.2, z + frame.cos * back, 1.58, 0.5, 2.4, 0x1d2a33, yaw);
  });
}

/** Cars on the way, and others at the kerb of quiet streets. */
function cars(s: Structure, plan: CityPlan) {
  const luck = randomStream(plan.seed + 71);
  luck();
  for (const r of plan.roads) {
    const long = r.along === "x" ? r.width : r.depth,
      wide = r.along === "x" ? r.depth : r.width;
    const put = (u: number, v: number, turn: number) =>
      r.along === "x" ? car(s, r.x + u, road, r.z + v, Math.PI / 2 + turn, paintOf(luck)) : car(s, r.x + v, road, r.z + u, turn, paintOf(luck));
    for (const e of [-1, 1]) {
      const lane = r.main ? [0.13, 0.37] : [0.14];
      for (const at of lane)
        if (luck() < (r.main ? 0.75 : 0.3)) put((luck() - 0.5) * (long - 14), e * wide * at * (r.along === "x" ? 1 : -1), e > 0 ? 0 : Math.PI);
      if (r.main || r.bridge) continue;
      for (let u = 8 - long / 2; u < long / 2 - 8; u += 5.6) if (luck() < 0.2) put(u, e * (wide / 2 - 1.1), e > 0 ? 0 : Math.PI);
    }
  }
}

function lamps(s: Structure, plan: CityPlan) {
  for (const r of plan.roads) {
    const long = r.along === "x" ? r.width : r.depth,
      wide = r.along === "x" ? r.depth : r.width,
      count = r.main ? 2 : 1;
    for (let i = 0; i < count; i++) {
      const u = ((i + 0.5) / count - 0.5) * long,
        e = (i + Math.round(r.x + r.z)) % 2 ? 1 : -1,
        out = e * (wide / 2 + 0.7);
      const [x, z] = r.along === "x" ? [r.x + u, r.z + out] : [r.x + out, r.z + u],
        arm = r.along === "x" ? [0, -e] : [-e, 0];
      if (r.bridge) continue;
      lampPost(s, x, kerb, z, 8, arm[0], arm[1]);
      s.pool({ x: x + arm[0] * 1.7, z: z + arm[1] * 1.7, height: 8, reach: 24, colour: warm, power: 0.85 });
    }
  }
}

function palm(s: Structure, x: number, z: number, height: number, luck: Luck) {
  const lean = (luck() - 0.5) * 1.2,
    top: [number, number, number] = [x + lean, floor + height, z + (luck() - 0.5) * 1.2];
  s.use("bark");
  s.pipe([x, 0, z], top, 0.24, 0x8d7355);
  const fronds = 9,
    position: number[] = [],
    index: number[] = [];
  for (let i = 0; i < fronds; i++) {
    const a = (i / fronds) * Math.PI * 2 + luck() * 0.4,
      long = 2.9 + luck() * 0.9,
      [c, d] = [Math.cos(a), Math.sin(a)],
      n = position.length / 3;
    // Four places along the rib, with a leaf that is widest in the middle.
    for (const [u, y, half] of [[0, 0, 0.12], [0.4, 0.5, 0.55], [0.75, 0.05, 0.5], [1, -0.95, 0.06]])
      for (const e of [-1, 1]) position.push(top[0] + c * u * long - d * half * e, top[1] + y, top[2] + d * u * long + c * half * e);
    for (let k = 0; k < 3; k++) {
      const [p, q, r, t] = [n + 2 * k, n + 2 * k + 1, n + 2 * k + 2, n + 2 * k + 3];
      index.push(p, q, r, r, q, t, p, r, q, r, t, q);
    }
  }
  const crown = new T.BufferGeometry();
  crown.setAttribute("position", new T.Float32BufferAttribute(position, 3));
  crown.setAttribute("uv", new T.Float32BufferAttribute(position.flatMap((_, i) => (i % 3 === 0 ? [position[i], position[i + 2]] : [])), 2));
  crown.setAttribute("normal", new T.Float32BufferAttribute(position.map((_, i) => (i % 3 === 1 ? 1 : 0)), 3));
  crown.setIndex(index);
  s.shape(crown, "lawn", 0x4f6f2c, 0);
}
