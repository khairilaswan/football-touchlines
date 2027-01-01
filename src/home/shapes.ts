import * as T from "three";
import { RoundedBoxGeometry } from "three/examples/jsm/geometries/RoundedBoxGeometry.js";
import type { Point, Structure } from "../facilities/estate/architecture";
import type { Surface } from "../facilities/estate/layers";
import type { Glow } from "../facilities/estate/roomLight";
import { randomStream, texture } from "../screens/career/live/three/surfaces";
import { tones } from "./looks";
import type { HomeView } from "./types";

// Building blocks of the furniture. All shapes have a `uv` in metres.

/** Unfold a shape from the nearest of six sides, so that cloth and wood keep their scale on it. */
export function unfold<G extends T.BufferGeometry>(geometry: G): G {
  const { position, normal, uv } = geometry.attributes;
  for (let i = 0; i < position.count; i++) {
    const [x, y, z] = [position.getX(i), position.getY(i), position.getZ(i)],
      [a, b, c] = [normal.getX(i), normal.getY(i), normal.getZ(i)].map(Math.abs);
    if (b > a && b > c) uv.setXY(i, x, -z);
    else if (a > c) uv.setXY(i, z, y);
    else uv.setXY(i, x, y);
  }
  return geometry;
}

/** A lamp of a piece, in the coordinates of the piece. */
export type Light = Glow;

/** What the builders of `furniture.ts` get to work with. */
export class Bench {
  readonly lights: Light[] = [];
  constructor(
    readonly s: Structure,
    readonly tint: string,
    readonly tone: number,
    readonly home: Pick<HomeView, "kit" | "club" | "cups" | "minute" | "facts">,
    /** The piece's own number, for books and leaves that no other has. */
    readonly luck: () => number,
    /** Lamps are on. */
    readonly evening: boolean,
    /** Height of the ceiling. */
    readonly height: number,
    /** People who come to the desk. */
    readonly visitors = 0,
  ) {}
  get fine() {
    return this.s.palette.near > 0;
  }
  get wood() {
    return tones[this.tone].colour!;
  }
  get grain(): Surface {
    return this.tone < 2 ? "timber" : this.tone < 4 ? "paint" : "steel";
  }
  /** Leather shines a little, cloth does not. */
  get cloth(): Surface {
    return ["#9a6238", "#202124"].includes(this.tint) ? "paint" : "fabric";
  }
  shade = (colour: T.ColorRepresentation, k: number) => new T.Color(colour).multiplyScalar(k);

  /** Put a shape around the origin into its place. */
  add(geometry: T.BufferGeometry, surface: Surface, colour: T.ColorRepresentation, [x, y, z]: Point, turn: Point = [0, 0, 0], glow = 0) {
    if (turn.some(Boolean)) geometry.applyMatrix4(new T.Matrix4().makeRotationFromEuler(new T.Euler(...turn, "YXZ")));
    this.s.shape(geometry.translate(x, y, z), surface, colour, -glow);
  }
  /** A block with round edges. */
  soft(size: Point, surface: Surface, colour: T.ColorRepresentation, at: Point, turn?: Point, round = 0.03) {
    const radius = Math.min(round, ...size.map((v) => v * 0.499));
    this.add(unfold(new RoundedBoxGeometry(...size, this.fine ? 3 : 1, radius)), surface, colour, at, turn);
  }
  /** Something turned on a lathe: radius and height from bottom to top. */
  turned(profile: [radius: number, height: number][], surface: Surface, colour: T.ColorRepresentation, at: Point, turn?: Point, glow = 0) {
    const shape = new T.LatheGeometry(profile.map(([r, h]) => new T.Vector2(Math.max(r, 0.0005), h)), this.fine ? 28 : 12),
      reach = Math.max(...profile.map(([r]) => r));
    (shape.attributes.uv as T.BufferAttribute).applyMatrix3(new T.Matrix3().makeScale(reach * 6.28, profile[profile.length - 1][1] - profile[0][1] || 0.1));
    this.add(shape, surface, colour, at, turn, glow);
  }
  rod(radius: number, height: number, surface: Surface, colour: T.ColorRepresentation, at: Point, turn?: Point, top = radius) {
    this.turned([[0, 0], [radius, 0], [top, height], [0, height]], surface, colour, at, turn);
  }
  /** A bent bar through some points. */
  bent(points: Point[], radius: number, surface: Surface, colour: T.ColorRepresentation, round = 24) {
    const line = new T.CatmullRomCurve3(points.map((p) => new T.Vector3(...p))),
      shape = new T.TubeGeometry(line, this.fine ? round : 8, radius, this.fine ? 10 : 5);
    (shape.attributes.uv as T.BufferAttribute).applyMatrix3(new T.Matrix3().makeScale(line.getLength(), radius * 6.28));
    this.add(shape, surface, colour, [0, 0, 0]);
  }
  /** Four legs that lean outwards. `x` and `z` are where they start under the frame. */
  legs(x: number, z: number, height: number, radius = 0.018, lean = 0.12, surface = this.grain, colour: T.ColorRepresentation = this.wood) {
    for (const a of [-1, 1])
      for (const b of [-1, 1]) this.rod(radius * 0.6, height, surface, colour, [a * (x + Math.sin(lean) * height), 0, b * (z + Math.sin(lean) * height)], [-b * lean, 0, a * lean], radius);
  }
  /** Light in the evening. `power` 1 is a small lamp. */
  shine([x, y, z]: Point, [a, b, c]: Point, power: number, colour: T.ColorRepresentation = 0xffd3a0, area = 0.02, always = false) {
    if (!this.evening && !always) return;
    this.lights.push({ at: new T.Vector3(x, y, z), way: new T.Vector3(a, b, c).normalize(), area, tone: new T.Color(colour).multiplyScalar((power * 1.1) / area) });
  }
  /** A picture painted on a canvas of `w` by `h` pixels. With `glow` it shines like a screen. */
  picture(w: number, h: number, paint: (g: CanvasRenderingContext2D) => void, [width, height]: [number, number], [x, y, z]: Point, turn: Point = [0, 0, 0], glow = 0) {
    const map = texture(w, h, paint);
    map.anisotropy = 8;
    const material = glow
      ? new T.MeshStandardMaterial({ color: 0x050505, roughness: 0.25, emissive: new T.Color(glow, glow, glow), emissiveMap: map })
      : new T.MeshStandardMaterial({ map, roughness: 0.75 });
    const mesh = new T.Mesh(new T.PlaneGeometry(width, height), material);
    mesh.position.set(x, y, z);
    mesh.rotation.set(...turn, "YXZ");
    mesh.receiveShadow = true;
    this.s.root.add(mesh);
  }
}

/** Numbers from 0 to 1 that belong to `seed`. */
export function lucky(seed: number) {
  const next = randomStream(seed * 7919 + 13);
  next();
  return next;
}

/** Lines of a football pitch on a canvas. */
export function pitch(g: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, line: string) {
  g.strokeStyle = line;
  g.lineWidth = Math.max(1.5, w / 170);
  g.strokeRect(x, y, w, h);
  g.beginPath();
  g.moveTo(x + w / 2, y);
  g.lineTo(x + w / 2, y + h);
  g.moveTo(x + w / 2 + h * 0.135, y + h / 2);
  g.arc(x + w / 2, y + h / 2, h * 0.135, 0, 7);
  g.stroke();
  for (const e of [0, 1]) {
    for (const [deep, wide] of [[0.157, 0.59], [0.052, 0.27]]) g.strokeRect(e ? x + w * (1 - deep) : x, y + (h * (1 - wide)) / 2, w * deep, h * wide);
    g.beginPath();
    g.arc(x + (e ? w * 0.895 : w * 0.105), y + h / 2, h * 0.135, e ? Math.PI - 0.92 : -0.92, e ? Math.PI + 0.92 : 0.92);
    g.stroke();
  }
}
