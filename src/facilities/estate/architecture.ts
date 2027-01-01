import * as T from "three";
import { mergeGeometries } from "three/examples/jsm/utils/BufferGeometryUtils.js";
import { Blocks, texture } from "../../screens/career/live/three/surfaces";
import { surfaces, type Surface } from "./layers";
import type { Pool } from "./lighting";
import { coat, type Palette } from "./materials";
import type { Plot } from "./plan";
import type { Hedge } from "./trees";

export const steel = 0x435461,
  glass = 0x274659,
  pale = 0xe3e3db,
  trim = 0xb3b9b9,
  warm = 0xffd9a0,
  asphalt = 0x5b5d5e;

/** How weathered a plot looks, 0 to 1. Repair brings the shine back. An empty plot has nothing to weather. */
export const wearOf = ({ row }: { row: Pick<Plot["row"], "level" | "condition"> }) => (row.level ? Math.max(0, 85 - row.condition) / 85 : 0);

export type Point = [x: number, y: number, z: number];
type Part = Parameters<Blocks["add"]>;

// Small parts are drawn in squares of this side, so that only those around the eye cost anything.
const square = 64;

/** Everything that one draw call can hold, for each kind of shape. */
class Batch {
  private readonly boxes = new Blocks();
  private readonly pipes = new Blocks();
  private readonly shapes: T.BufferGeometry[] = [];
  private readonly finishes: [boxes: number[], pipes: number[]] = [[], []];
  add(pipe: boolean, part: Part, surface: Surface, wear: number) {
    (pipe ? this.pipes : this.boxes).add(...part);
    this.finishes[pipe ? 1 : 0].push(surfaces.indexOf(surface), wear);
  }
  shape(geometry: T.BufferGeometry) {
    this.shapes.push(geometry);
  }
  build(root: T.Object3D, palette: Palette) {
    const [boxes, pipes] = [this.boxes, this.pipes].map((parts) => parts.build(new T.Group(), true) as T.InstancedMesh | undefined);
    const found: T.Mesh[] = [];
    if (boxes) found.push(dress(boxes, this.finishes[0], palette.box));
    if (pipes) {
      const bar = coat(new T.CylinderGeometry(0.5, 0.5, 1, 8, 1), "steel", 0xffffff);
      (bar.attributes.uv as T.BufferAttribute).applyMatrix3(new T.Matrix3().makeScale(0.3, 2));
      pipes.geometry.dispose();
      pipes.geometry = bar;
      // Many bars are one draw of their own. A few go in with the free shapes.
      if (pipes.count > 600) found.push(dress(pipes, this.finishes[1], palette.solid));
      else {
        const place = new T.Matrix4(),
          tone = new T.Color();
        for (let i = 0; i < pipes.count; i++) {
          pipes.getMatrixAt(i, place);
          pipes.getColorAt(i, tone);
          const own = bar.clone().applyMatrix4(place),
            { color, finish } = own.attributes;
          for (let k = 0; k < color.count; k++) {
            color.setXYZ(k, tone.r, tone.g, tone.b);
            finish.setXY(k, this.finishes[1][i * 2], this.finishes[1][i * 2 + 1]);
          }
          this.shapes.push(own);
        }
        bar.dispose();
        pipes.dispose();
      }
    }
    if (this.shapes.length) found.push(new T.Mesh(mergeGeometries(this.shapes), palette.solid));
    this.shapes.forEach((geometry) => geometry.dispose());
    for (const mesh of found) root.add(mesh);
    return found;
  }
}

function dress(mesh: T.InstancedMesh, finishes: ArrayLike<number>, material: T.Material) {
  mesh.geometry.setAttribute("finish", new T.InstancedBufferAttribute(new Float32Array(finishes), 2));
  mesh.material = material;
  return mesh;
}

/** One of many like things. `plain` takes the place of `light` more than 45 m away. */
interface Member {
  x: number;
  z: number;
  light: T.BufferGeometry;
  plain?: T.BufferGeometry;
}
/**
 * Many like things in one draw. `full` gets the numbers of those that are nearer to the eye than `reach` metres,
 * and draws them better. They are then missing from the common draw.
 */
export function flock(parent: T.Object3D, palette: Palette, members: Member[], reach: number, full: (near: number[]) => void) {
  const parts = members.flatMap(({ light, plain }) => (plain ? [light, plain] : [light])),
    all = mergeGeometries(parts),
    mesh = new T.Mesh(all, palette.solid),
    // Where each shape starts in the index.
    order = Uint32Array.from(all.index!.array),
    shapes = new Map<T.BufferGeometry, Uint32Array>();
  let start = 0;
  for (const part of parts) shapes.set(part, order.subarray(start, (start += part.index!.count)));
  all.setIndex(new T.BufferAttribute(order.slice(), 1));
  mesh.receiveShadow = true;
  parent.add(mesh);
  let last = "";
  mesh.userData.follow = (eye: T.Vector3) => {
    const levels = members.map(({ x, z, plain }) => {
      const away = Math.hypot(x - eye.x, eye.y, z - eye.z);
      return away < reach ? 2 : plain && away > 45 ? 0 : 1;
    });
    if (levels.join() === last) return;
    last = levels.join();
    let count = 0;
    levels.forEach((level, i) => {
      if (level === 2) return;
      const part = shapes.get(level ? members[i].light : members[i].plain!)!;
      all.index!.array.set(part, count);
      count += part.length;
    });
    all.setDrawRange(0, count);
    all.index!.needsUpdate = true;
    full(levels.flatMap((level, i) => (level === 2 ? [i] : [])));
  };
}

const frustum = new T.Frustum(),
  view = new T.Matrix4();
/**
 * `mesh` throws shadows. Its first `shown` instances are in the picture too. Each map stops after the last instance
 * that it holds, so put those in the middle of the site first. Maps wider than `widest` metres are too coarse for it.
 */
export function shadowsOf(mesh: T.InstancedMesh, shown: number, widest = Infinity) {
  mesh.computeBoundingSphere();
  mesh.geometry.computeBoundingSphere();
  const all = mesh.count,
    place = new T.Matrix4();
  let spheres: T.Sphere[] | undefined;
  mesh.castShadow = true;
  mesh.count = shown;
  mesh.onBeforeShadow = (_renderer, _object, _camera, sun) => {
    spheres ??= Array.from({ length: all }, (_, i) => {
      mesh.getMatrixAt(i, place);
      return mesh.geometry.boundingSphere!.clone().applyMatrix4(place.premultiply(mesh.matrixWorld));
    });
    frustum.setFromProjectionMatrix(view.multiplyMatrices(sun.projectionMatrix, sun.matrixWorldInverse));
    const { right, left } = sun as T.OrthographicCamera;
    mesh.count = right - left > widest ? 0 : all;
    while (mesh.count && !frustum.intersectsSphere(spheres[mesh.count - 1])) mesh.count--;
  };
  mesh.onAfterShadow = () => (mesh.count = shown);
}

/** Everything in `site` that depends on the distance to the eye. Call `follow` before each picture. */
export function nearby(site: T.Object3D) {
  const small: { mesh: T.Mesh; bounds: T.Box3 }[] = [],
    flocks: ((eye: T.Vector3) => void)[] = [];
  site.updateMatrixWorld();
  site.traverse((o) => {
    if (o instanceof T.Mesh && o.userData.reach) small.push({ mesh: o, bounds: new T.Box3().setFromObject(o) });
    if (o.userData.follow) flocks.push(o.userData.follow);
  });
  return {
    follow(eye: T.Vector3) {
      for (const { mesh, bounds } of small) mesh.visible = bounds.distanceToPoint(eye) < mesh.userData.reach;
      for (const follow of flocks) follow(eye);
    },
  };
}

// Local coordinates in metres, with the entrance facing positive Z.
// Every structural part of a building shares one instanced draw.
export class Structure {
  readonly root = new T.Group();
  private readonly main = new Batch();
  private readonly flat = new Batch();
  private readonly small = new Map<string, Batch>();
  private readonly paint = new Blocks();
  private readonly paintWear: number[] = [];
  private surface: Surface = "paint";
  private close = false;
  private lit = true;
  /** Where the origin of the following parts lies, see `turned`. */
  private frame = { x: 0, z: 0, yaw: 0 };
  constructor(
    readonly palette: Palette,
    /** Dirt, stains and rust on the following boxes, 0 to 1. */
    public wear = 0,
  ) {}
  /** What the following boxes are made of. */
  readonly use = (surface: Surface) => {
    this.surface = surface;
  };
  private batch(x: number, z: number) {
    if (!this.close) return this.lit ? this.main : this.flat;
    const key = Math.round(x / square) + "," + Math.round(z / square);
    let batch = this.small.get(key);
    if (!batch) this.small.set(key, (batch = new Batch()));
    return batch;
  }
  private readonly place = ([x, y, z]: Point): Point => {
    const { frame } = this,
      [sin, cos] = [Math.sin(frame.yaw), Math.cos(frame.yaw)];
    return [frame.x + x * cos + z * sin, y, frame.z - x * sin + z * cos];
  };
  readonly box = (...part: Part) => {
    const [x, y, z, w, h, d, colour, yaw = 0, roll, pitch] = part,
      at = this.place([x, y, z]);
    this.batch(at[0], at[2]).add(false, [...at, w, h, d, colour, yaw + this.frame.yaw, roll, pitch], this.surface, this.wear);
  };
  /** A round bar between two points. */
  readonly pipe = (start: Point, end: Point, radius: number, colour: T.ColorRepresentation) => {
    const [from, to] = [start, end].map(this.place);
    const [dx, dy, dz] = to.map((v, i) => v - from[i]),
      [x, y, z] = from.map((v, i) => (v + to[i]) / 2);
    const part: Part = [
      x,
      y,
      z,
      radius * 2,
      Math.hypot(dx, dy, dz),
      radius * 2,
      colour,
      Math.atan2(dx, dz),
      0,
      Math.atan2(Math.hypot(dx, dz), dy),
    ];
    this.batch(x, z).add(true, part, this.surface, this.wear);
  };
  /** A free shape, already in its place, that shares a draw call with the others. See `coat` about its `uv`. */
  shape(geometry: T.BufferGeometry, surface: Surface, colour: T.ColorRepresentation, wear = this.wear) {
    geometry.rotateY(this.frame.yaw).translate(this.frame.x, 0, this.frame.z);
    const { position } = geometry.attributes;
    if (!geometry.index) geometry.setIndex(Array.from({ length: position.count }, (_, i) => i));
    this.batch(position.getX(0), position.getZ(0)).shape(coat(geometry, surface, colour, wear));
  }
  /** Small parts. Only somebody near them sees them. They throw no shadow, and Low does without. */
  near(build: () => void) {
    if (!this.palette.near) return;
    this.close = true;
    build();
    this.close = false;
  }
  /** Parts whose shadow nobody would miss: slabs on the ground, frames, gutters. */
  noShadow(build: () => void) {
    this.lit = false;
    build();
    this.lit = true;
  }
  /** Boxes, pipes and shapes of `build` around another origin, turned by `yaw`. */
  turned(x: number, z: number, yaw: number, build: () => void) {
    const { frame } = this;
    this.frame = { x, z, yaw };
    build();
    this.frame = frame;
  }
  /** Paint on a road or floor at the height `y`. `worn` is the share that traffic has rubbed off, at most 1. */
  mark(x: number, y: number, z: number, width: number, depth: number, colour: T.ColorRepresentation, worn = 0.3, yaw = 0) {
    this.lay("paint", worn, [x, y - 0.005, z, width, 0.01, depth, colour, yaw]);
  }
  /** New asphalt over a hole in the old, at the height `y`. With `oil` it is a place in a car park where engines drip, 0 to 1. */
  patch(x: number, y: number, z: number, width: number, depth: number, colour: T.ColorRepresentation, oil = 0) {
    this.lay("asphalt", oil, [x, y - 0.005, z, width, 0.01, depth, colour]);
  }
  private lay(surface: Surface, worn: number, part: Part) {
    this.paint.add(...part);
    this.paintWear.push(surfaces.indexOf(surface), worn);
  }
  /** A box that shines at dusk. A `power` of 1 is a street lamp. */
  lamp(power: number, ...part: Part) {
    const { surface, wear } = this;
    this.surface = "paint";
    this.wear = -power;
    this.box(...part);
    Object.assign(this, { surface, wear });
  }
  /** Light on the ground and on whatever stands there. It needs no real lamp, see `Pool`. */
  pool(pool: Pool) {
    (this.root.userData.pools ??= []).push(pool);
  }
  /** Clipped plants: a dark core, and leaves that `hedgerows` adds for the whole site. */
  hedge(hedge: Hedge) {
    const { x, y, z, width, height, depth, colour } = hedge,
      { surface } = this;
    this.surface = "soil";
    this.box(x, y - 0.12, z, width - 0.4, height - 0.24, depth - 0.4, new T.Color(colour).multiplyScalar(0.55));
    this.surface = surface;
    (this.root.userData.hedges ??= []).push(hedge);
  }
  /** A mesh of its own for a rounded or free shape. See `coat` about its `uv`. */
  solid(geometry: T.BufferGeometry, surface: Surface, colour: T.ColorRepresentation) {
    const mesh = new T.Mesh(coat(geometry, surface, colour, this.wear), this.palette.solid);
    mesh.castShadow = mesh.receiveShadow = true;
    this.root.add(mesh);
    return mesh;
  }
  /** Take over boxes that other code has batched, and tell the surface of each from its colour. Those without one vanish. */
  adopt(mesh: T.InstancedMesh, surfaceOf: (colour: number, i: number) => Surface | null) {
    const tone = new T.Color(),
      nothing = new T.Matrix4().makeScale(0, 0, 0),
      finishes = new Float32Array(mesh.count * 2);
    for (let i = 0; i < mesh.count; i++) {
      mesh.getColorAt(i, tone);
      const surface = surfaceOf(tone.getHex(), i);
      if (surface) finishes.set([surfaces.indexOf(surface), this.wear], i * 2);
      else mesh.setMatrixAt(i, nothing);
    }
    dress(mesh, finishes, this.palette.box);
  }
  finish(parent: T.Object3D) {
    for (const mesh of this.main.build(this.root, this.palette)) mesh.castShadow = mesh.receiveShadow = true;
    for (const mesh of this.flat.build(this.root, this.palette)) mesh.receiveShadow = true;
    for (const batch of this.small.values())
      for (const mesh of batch.build(this.root, this.palette)) mesh.userData.reach = this.palette.near;
    const paint = this.paint.build(this.root, true);
    // Only the upper face shows. It is the third of the six faces of a box.
    if (paint) dress(paint, this.paintWear, this.palette.marks).geometry.setDrawRange(12, 6);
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
    const material = new T.MeshStandardMaterial({ map, roughness: 0.5, emissive: 0xffffff, emissiveMap: map });
    material.userData.glow = [0, 0.75];
    const panel = new T.Mesh(new T.PlaneGeometry(width, height), material);
    panel.position.set(x, y, z);
    panel.rotation.y = yaw;
    this.root.add(panel);
  }
}
