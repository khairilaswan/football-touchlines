import * as T from "three";
import { Structure, glass } from "../facilities/estate/architecture";
import { coat, type Palette } from "../facilities/estate/materials";
import { randomStream } from "../screens/career/live/three/surfaces";
import { model, storey, type CityPlan } from "./layout";
import type { Look } from "./looks";

// The suburbs of a larger city. Nobody comes near them, so a house is a box
// with a roof, a tree is a ball, and all of it takes a handful of draw calls.

const lawn = 0.34;

/** A roof one metre long, wide and high, on the ground, with its ridge along x. */
function ridge() {
  const [a, b, c, d, e, f] = [[-0.5, 0, 0.5], [0.5, 0, 0.5], [0.5, 0, -0.5], [-0.5, 0, -0.5], [-0.5, 1, 0], [0.5, 1, 0]];
  const faces = [a, b, f, a, f, e, c, d, e, c, e, f, d, a, e, b, c, f];
  const roof = new T.BufferGeometry();
  roof.setAttribute("position", new T.Float32BufferAttribute(faces.flat(), 3));
  // Tiles of about their real size on a usual house.
  roof.setAttribute("uv", new T.Float32BufferAttribute(faces.flatMap(([x, y]) => [x * 16, y * 6]), 2));
  roof.computeVertexNormals();
  return roof;
}

/** Many of one shape in one draw, with a size, a place and a colour each. */
class Many {
  private readonly places: T.Matrix4[] = [];
  private readonly tones: T.Color[] = [];
  add(x: number, y: number, z: number, w: number, h: number, d: number, colour: number, yaw = 0) {
    this.places.push(new T.Matrix4().compose(new T.Vector3(x, y, z), new T.Quaternion().setFromAxisAngle(new T.Vector3(0, 1, 0), yaw), new T.Vector3(w, h, d)));
    this.tones.push(new T.Color(colour));
  }
  finish(root: T.Object3D, geometry: T.BufferGeometry, material: T.Material) {
    if (!this.places.length) return geometry.dispose();
    const mesh = new T.InstancedMesh(geometry, material, this.places.length);
    this.places.forEach((m, i) => mesh.setMatrixAt(i, m));
    this.tones.forEach((c, i) => mesh.setColorAt(i, c));
    mesh.castShadow = mesh.receiveShadow = true;
    root.add(mesh);
  }
}

export function suburbs(root: T.Object3D, plan: CityPlan, look: Look, palette: Palette) {
  const s = new Structure(palette, 0.25),
    roofs = new Many(),
    crowns = new Many();
  for (const { x, z, width, depth, use, seed } of plan.suburbs) {
    const luck = randomStream(seed);
    luck();
    const pick = <V>(list: readonly V[]) => list[Math.floor(luck() * list.length)];
    s.noShadow(() => {
      s.use("asphalt");
      s.box(x, 0.03, z, width + 9, 0.26, depth + 9, 0x5b5d5e);
      s.use(use === "works" ? "concrete" : "lawn");
      s.box(x, lawn / 2, z, width, lawn, depth, use === "works" ? 0x8b8c88 : look.lawn);
    });
    // Rows run along the streets of one direction or the other.
    const turned = luck() < 0.4,
      yaw = turned ? Math.PI / 2 : 0,
      [long, deep] = turned ? [depth, width] : [width, depth],
      at = (u: number, v: number) => (turned ? [x + v, z + u] : [x + u, z + v]);
    const block = (u: number, v: number, w: number, h: number, d: number, colour: number, surface: "brick" | "render" | "cladding") => {
      const [px, pz] = at(u, v);
      s.use(surface);
      s.box(px, h / 2, pz, w, h, d, colour, yaw);
    };
    /** Its windows are dark bands, one for each floor. */
    const glazed = (u: number, v: number, w: number, d: number, floors: number) =>
      s.noShadow(() => {
        const [px, pz] = at(u, v);
        s.use("glass");
        for (let k = 0; k < floors; k++) s.box(px, k * storey + 1.8, pz, w - 1.6, 1.3, d + 0.12, glass, yaw);
      });
    const walls = () => (luck() < look.brick ? ([pick(look.bricks), "brick"] as const) : ([pick(look.walls), "render"] as const));
    const trees = { park: 16, house: 8, terrace: 4, slab: 7, works: 1 }[use];
    for (let i = 0; i < trees; i++) {
      const size = 3 + luck() * 3.4,
        // Between the rows, where the gardens are.
        [px, pz] = at((luck() - 0.5) * (long - 6), (luck() - 0.5) * (use === "park" ? deep - 6 : deep * 0.3));
      crowns.add(px, size * 0.75, pz, size, size * 1.15, size, pick([0x3f5a2a, 0x48652f, 0x37502a, 0x557038]), luck() * 6);
    }
    if (use === "house" || use === "terrace") {
      const [least, gap, thick] = use === "house" ? [11.5, 5.5, 9] : [26, 3.5, 8.6],
        count = Math.max(1, Math.floor((long - 4 + gap) / (least + gap))),
        each = (long - 4 - (count - 1) * gap) / count,
        [wall, surface] = walls();
      for (const e of [-1, 1])
        for (let i = 0; i < count; i++) {
          const u = (i - (count - 1) / 2) * (each + gap),
            v = e * (deep / 2 - thick / 2 - 4),
            [px, pz] = at(u, v),
            [own, kind] = use === "house" ? walls() : [wall, surface];
          block(u, v, each, 5.8, thick, own, kind);
          glazed(u, v, each, thick, 2);
          if (look.slope) roofs.add(px, 5.75, pz, each + 0.6, (Math.tan(look.slope) * thick) / 2, thick + 0.9, pick(look.roofs), yaw);
        }
    } else if (use === "slab") {
      const floors = 4 + Math.floor(luck() * 5),
        [wall, surface] = walls();
      for (const e of [-1, 1]) {
        block(0, e * (deep / 2 - 11), long - 14, floors * storey, 12, wall, surface);
        glazed(0, e * (deep / 2 - 11), long - 14, 12, floors);
      }
    } else if (use === "works") {
      const sheds = long > 66 ? 2 : 1,
        w = (long - 8) / sheds - 5;
      for (let i = 0; i < sheds; i++) block((i - (sheds - 1) / 2) * (w + 5), -4, w, 8 + luck() * 4, deep - 20, pick([0xc9ccc8, 0xaeb6ba, 0xd8d4c8, 0x9aa8ac]), "cladding");
    }
  }
  // The avenues run on between them.
  s.noShadow(() => {
    s.use("asphalt");
    for (const { along, at, from, to } of avenues(plan)) {
      const [mid, long] = [(from + to) / 2, to - from];
      if (along === "x") s.box(mid, 0.06, at, long, 0.26, 15, 0x5b5d5e);
      else s.box(at, 0.06, mid, 15, 0.26, long, 0x5b5d5e);
    }
  });
  s.finish(root);
  roofs.finish(root, coat(ridge(), "rooftile", 0xffffff, 0.25), palette.solid);
  const ball = new T.IcosahedronGeometry(1, 1);
  ball.setAttribute("normal", ball.attributes.position.clone());
  crowns.finish(root, coat(ball, "lawn", 0xffffff), palette.solid);
}

/** The outer ends of the main roads of the city: each goes on as far as the suburbs reach. */
export function avenues(plan: CityPlan) {
  const mains = plan.roads.filter((r) => r.main && !r.bridge);
  return [-1, 1].flatMap((e) =>
    (["x", "z"] as const).flatMap((along) => {
      const last = mains.filter((r) => r.along === along).sort((a, b) => e * (b[along] - a[along]))[0];
      if (!last) return [];
      const start = last[along] + (e * (along === "x" ? last.width : last.depth)) / 2,
        end = e * Math.max(e * start + 9, plan.suburbs.length ? plan.extent[along] * 0.93 : 0);
      return [{ along, way: e, at: last[along === "x" ? "z" : "x"], from: Math.min(start, end), to: Math.max(start, end), end }];
    }),
  );
}

/** Metres of the scene from the middle to the end of everything that is built. */
export const reachOf = ({ extent }: CityPlan) => Math.max(extent.x, extent.z) * model;
