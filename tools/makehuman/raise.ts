// Shoulders of a raised arm, for the match athlete and for the clothes of the
// press room. Skinning only mixes two turns, so a sleeve caves in, its seam
// crumples in the armpit and the muscle on top of the shoulder is gone.
//
//   bun tools/makehuman/raise.ts
//
// The folds of each mesh were draped with the arms down. Turned with a raised
// arm they would hang sideways or stand up. So here the cloth falls anew: it
// starts with the arm at the side, the arm goes up, and gravity, its own size
// and a simple body under it (ribs, collarbone, the muscle over the joint, the
// two folds of the armpit, the elbow) decide where it ends. The neck, the waist
// and the cuffs stay where they are. What differs from plain skinning goes into
// a small table, with how the normals turn and how much more or less light gets
// to each point, and the game mixes it by where the arm points.
import { execFile } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import * as T from "three";
import { parseAthlete, type AthleteMeta } from "../../src/screens/career/live/three/athleteModel";
import { skeleton, type Arms } from "../../src/screens/career/live/three/athlete";
import { shrug } from "../../src/screens/career/live/three/ik";
import { RAISED, ROLL_LENGTH, lifting, raising, type Raise } from "../../src/screens/career/live/three/raise";
import { NARROW, bends, type Sex } from "../../src/talk/press3d/wardrobe";

type V = [number, number, number];
const { smoothstep, clamp, lerp } = T.MathUtils;
const ATHLETE = new URL("../../src/screens/career/live/three/maps/athlete/", import.meta.url);
const CLOTHES = new URL("../../src/talk/press3d/maps/", import.meta.url);

/** How the arm is turned in each pose: pitch, out to the side, its roll, and the bend of the elbow. */
type Pose = [number, number, number, number];
const POSES: Record<Raise, Pose> = { out: [0, 1.57, 0, 0], high: [-0.35, 2.1, 0.9, -1.3], up: [-0.2, 2.6, 0, 0], front: [-1.57, 0.06, 0, 0] };
const HANG: Pose = [0, 0.06, 0, 0];
const DOWN = new T.Vector3(0, -1, 0);
const between = (a: Pose, b: Pose, t: number) => a.map((v, k) => lerp(v, b[k], t)) as Pose;

// Half width, half depth and middle of the ribs by height, as in kit.py
const RIBS = [
  [0.04, 0.062, 0.078, 0.11, 0.16, 0.21, 0.27, 0.33, 0.38, 0.43, 0.47, 0.52, 0.545, 0.575, 0.64],
  [0.139, 0.16, 0.1625, 0.159, 0.1545, 0.153, 0.1545, 0.1575, 0.158, 0.15, 0.13, 0.088, 0.069, 0.06, 0.058],
  [0.106, 0.1265, 0.1275, 0.121, 0.113, 0.109, 0.1125, 0.1185, 0.118, 0.107, 0.09, 0.066, 0.059, 0.054, 0.052],
  [0.018, 0.026, 0.029, 0.033, 0.035, 0.034, 0.033, 0.028, 0.022, 0.015, 0.012, 0.012, 0.015, 0.019, 0.024],
];
function at(y: number, row: number) {
  const ys = RIBS[0];
  let k = 1;
  while (k < ys.length - 1 && ys[k] < y) k++;
  return lerp(RIBS[row][k - 1], RIBS[row][k], clamp((y - ys[k - 1]) / (ys[k] - ys[k - 1]), 0, 1));
}
const union = (a: number, b: number, k: number) => {
  const h = clamp(0.5 + (0.5 * (b - a)) / k, 0, 1);
  return b * (1 - h) + a * h - k * h * (1 - h);
};
function cone(p: V, a: T.Vector3, b: T.Vector3, ra: number, rb: number) {
  const dx = b.x - a.x, dy = b.y - a.y, dz = b.z - a.z;
  const t = clamp(((p[0] - a.x) * dx + (p[1] - a.y) * dy + (p[2] - a.z) * dz) / (dx * dx + dy * dy + dz * dz), 0, 1);
  return Math.hypot(p[0] - a.x - t * dx, p[1] - a.y - t * dy, p[2] - a.z - t * dz) - (ra + (rb - ra) * t);
}

interface Mesh {
  name: string;
  count: number;
  position: ArrayLike<number>;
  normal: ArrayLike<number>;
  bones: ArrayLike<number>;
  weights: ArrayLike<number>;
  centre?: T.BufferAttribute;
  /** The closest level. */
  index: ArrayLike<number>;
  /** Which vertices can move. */
  free(i: number): boolean;
  /** Which are the shirt under a jumper or a jacket. */
  beneath?(i: number): boolean;
  /** The light that gets to each point is painted on it. */
  shaded?: boolean;
}

/** A rig, and how far its shoulders are drawn in: see person.ts. */
interface Frame {
  config: readonly (readonly number[])[];
  arms: Arms;
  narrow?: number;
  /** Long sleeves, which are cut wider under the arm and slip down a forearm that is up. */
  loose?: boolean;
}

/** The rig of one body, posed, and the simple body round its left shoulder. */
function figure({ config, arms, narrow = 1 }: Frame, pose?: Pose) {
  const rig = skeleton(config, arms),
    b = rig.bones;
  if (pose) for (const k of [6, 12]) b[k].position.x *= narrow;
  const joint = (k: number) => new T.Vector3().setFromMatrixPosition(b[k].matrixWorld);
  b[0].updateMatrixWorld(true);
  const rest = joint(12);
  if (pose) {
    for (const e of [-1, 1]) {
      const arm = b[e === 1 ? 12 : 6];
      const to = DOWN.clone().applyEuler(new T.Euler(pose[0], 0, e * pose[1], "ZXY"));
      arm.quaternion.setFromUnitVectors(DOWN, to).multiply(new T.Quaternion().setFromAxisAngle(new T.Vector3(0, 1, 0), e * pose[2]));
      b[e === 1 ? 13 : 7].rotation.x = pose[3];
      shrug(b[e === 1 ? 19 : 18], arm, e);
    }
    b[0].updateMatrixWorld(true);
  }
  const matrices = b.map((bone, k) => bone.matrixWorld.clone().multiply(rig.boneInverses[k]));
  const lifted = lifting(config);
  raising(b, lifted);
  // The skin of the shoulder does not roll with the arm: see RAISE_ROLL.
  const rolledBack = (k: number, y: number) => {
    const { x, y: top, z, w } = lifted.rolled[k === 12 ? 1 : 0];
    const back = new T.Matrix4().makeRotationY(-w * (1 - clamp((top - y) / ROLL_LENGTH, 0, 1)));
    return matrices[k].clone().multiply(new T.Matrix4().makeTranslation(x, 0, z)).multiply(back).multiply(new T.Matrix4().makeTranslation(-x, 0, -z));
  };
  // Made for the footballer: others are narrower.
  const wide = rest.x / 0.1995,
    lift = rest.y - 0.439;
  const own = (x: number, y: number, z: number) => new T.Vector3(x * wide, y + lift, z);
  const collar = (x: number, y: number, z: number) => own(x, y, z).applyMatrix4(matrices[19]);
  const arm = (out: number, down: number, ahead: number) => new T.Vector3(rest.x + out, rest.y - down, rest.z + ahead).applyMatrix4(rolledBack(12, rest.y - down));
  const fore = (out: number, down: number, ahead: number) => new T.Vector3(rest.x + out, rest.y - down, rest.z + ahead).applyMatrix4(matrices[13]);
  const middle = (x: number, y: number, z: number, share: number) => {
    const p = own(x, y, z);
    return p.clone().applyMatrix4(matrices[19]).lerp(p.clone().applyMatrix4(rolledBack(12, p.y)), share);
  };
  // The blade swings out under a raised arm and takes the side of the back with it.
  const blade = own(0.118, 0.31, -0.042).lerp(collar(0.118, 0.31, -0.042), 0.35);
  const slim = 0.5 + 0.5 * wide;
  const parts: [T.Vector3, T.Vector3, number, number][] = [
    [own(0.056, 0.508, -0.01), collar(0.108, 0.478, -0.002), 0.0455, 0.047],
    [collar(0.108, 0.478, -0.002), collar(0.156, 0.46, 0.004), 0.047, 0.049],
    [collar(0.156, 0.46, 0.004), middle(0.189, 0.433, 0.01, 0.5), 0.049, 0.0515],
    [middle(0.189, 0.433, 0.01, 0.5), arm(-0.002, 0.1, -0.004), 0.0515, 0.053],
    [arm(-0.002, 0.1, -0.004), arm(0, 0.225, -0.004), 0.053, 0.046],
    // The point of the elbow, and the forearm
    [arm(0, 0.225, -0.004), arm(0, 0.252, -0.017), 0.046, 0.033],
    [fore(0, 0.262, 0), fore(0.002, 0.33, 0.004), 0.043, 0.045],
    [fore(0.002, 0.33, 0.004), fore(0, 0.5, 0.004), 0.045, 0.028],
    // Over the joint, front, side and back
    [arm(0.008, 0.02, 0.016), arm(0.006, 0.095, 0.004), 0.046, 0.046],
    [arm(0.012, 0.03, -0.006), arm(0.008, 0.11, -0.002), 0.046, 0.045],
    [arm(0.002, 0.03, -0.018), arm(0.004, 0.1, -0.007), 0.04, 0.045],
    // The folds before and behind the armpit
    [own(0.092, 0.385, 0.06), arm(-0.012, 0.085, 0.014), 0.042, 0.036],
    [blade, arm(-0.014, 0.075, -0.014), 0.044, 0.036],
  ];
  const shape = (p: V) => {
    const y = p[1] - lift,
      x = p[0] / wide;
    const a = at(y, 1), d = at(y, 2);
    let r = ((Math.abs(x / a) ** 2.35 + Math.abs((p[2] - at(y, 3)) / d) ** 2.35) ** (1 / 2.35) - 1) * Math.min(a, d);
    for (const [from, to, ra, rb] of parts) r = union(r, cone(p, from, to, (ra - 0.002) * slim, (rb - 0.002) * slim), 0.042);
    return r;
  };
  const bone = (k: number, y: number) => (k === 6 || k === 12 ? rolledBack(k, y) : matrices[k]);
  const along = arm(0, 0.1, 0).sub(arm(0, 0.2, 0)).normalize();
  return { bone, shape, rest, along, middle: arm(0, 0.15, 0) };
}

/** The matrix that takes vertex `i` from the bind pose to where the game draws it, and the turn in it: see skinning.ts. */
function skinned({ position, bones, weights, centre }: Mesh, i: number, bone: (k: number, y: number) => T.Matrix4) {
  const mixed = new T.Matrix4().multiplyScalar(0),
    m = mixed.elements;
  let sum = 0;
  for (let k = 0; k < 4; k++) sum += weights[i * 4 + k];
  const size = new T.Vector3();
  for (let k = 0; k < 4; k++) {
    const w = weights[i * 4 + k] / sum,
      e = w ? bone(bones[i * 4 + k], position[i * 3 + 1]).elements : m;
    if (!w) continue;
    for (let j = 0; j < 16; j++) m[j] += w * e[j];
    size.x += w * Math.hypot(e[0], e[1], e[2]);
    size.y += w * Math.hypot(e[4], e[5], e[6]);
    size.z += w * Math.hypot(e[8], e[9], e[10]);
  }
  const plain = centre ? centre.getW(i) : 1;
  const turn = new T.Matrix3().setFromMatrix4(mixed).multiply(new T.Matrix3().set(1 / size.x, 0, 0, 0, 1 / size.y, 0, 0, 0, 1 / size.z));
  for (let n = 0; n < 6; n++) {
    const far = turn.clone().invert().transpose().elements;
    for (let j = 0; j < 9; j++) turn.elements[j] = 0.5 * (turn.elements[j] + far[j]);
  }
  const own = turn.clone();
  if (plain >= 1) return { way: mixed, turn: own };
  const s = turn.multiply(new T.Matrix3().set(size.x, 0, 0, 0, size.y, 0, 0, 0, size.z)).elements;
  const pivot = new T.Vector3().fromBufferAttribute(centre!, i).multiplyScalar(1.6),
    to = pivot.clone().applyMatrix4(mixed);
  const swung = new T.Matrix4().set(s[0], s[3], s[6], 0, s[1], s[4], s[7], 0, s[2], s[5], s[8], 0, 0, 0, 0, 1);
  const moved = pivot.applyMatrix4(swung);
  swung.setPosition(to.sub(moved));
  for (let j = 0; j < 16; j++) m[j] = lerp(swung.elements[j], m[j], plain);
  return { way: mixed, turn: own };
}

/** A tree of boxes round the triangles of a mesh, for rays. */
function tree(at: ArrayLike<number>, faces: number[][]) {
  const box = faces.map((f) => [0, 1, 2, 3, 4, 5].map((c) => (c < 3 ? Math.min : Math.max)(...f.map((k) => at[k * 3 + (c % 3)]))));
  type Node = { box: number[]; faces?: number[]; kids?: [Node, Node] };
  const build = (of: number[]): Node => {
    const own = [0, 1, 2, 3, 4, 5].map((c) => of.reduce((v, j) => (c < 3 ? Math.min : Math.max)(v, box[j][c]), c < 3 ? 9 : -9));
    if (of.length <= 4) return { box: own, faces: of };
    const c = [0, 1, 2].sort((i, j) => own[j + 3] - own[j] - own[i + 3] + own[i])[0];
    of.sort((i, j) => box[i][c] + box[i][c + 3] - box[j][c] - box[j][c + 3]);
    const half = of.length >> 1;
    return { box: own, kids: [build(of.slice(0, half)), build(of.slice(half))] };
  };
  const root = build(faces.map((_, j) => j));
  /** How far to the first triangle, or `far`. */
  return (o: V, d: V, far: number) => {
    const stack = [root];
    for (let node; (node = stack.pop()); ) {
      let from = 0, to = far;
      for (let c = 0; c < 3; c++) {
        const one = (node.box[c] - o[c]) / (d[c] || 1e-12), two = (node.box[c + 3] - o[c]) / (d[c] || 1e-12);
        from = Math.max(from, Math.min(one, two));
        to = Math.min(to, Math.max(one, two));
      }
      if (from > to) continue;
      if (node.kids) stack.push(...node.kids);
      else
        for (const j of node.faces!) {
          const [a, b, c] = faces[j].map((k) => k * 3);
          const ux = at[b] - at[a], uy = at[b + 1] - at[a + 1], uz = at[b + 2] - at[a + 2];
          const vx = at[c] - at[a], vy = at[c + 1] - at[a + 1], vz = at[c + 2] - at[a + 2];
          const px = d[1] * vz - d[2] * vy, py = d[2] * vx - d[0] * vz, pz = d[0] * vy - d[1] * vx;
          const det = ux * px + uy * py + uz * pz;
          if (Math.abs(det) < 1e-14) continue;
          const sx = o[0] - at[a], sy = o[1] - at[a + 1], sz = o[2] - at[a + 2];
          const u = (sx * px + sy * py + sz * pz) / det;
          if (u < 0 || u > 1) continue;
          const qx = sy * uz - sz * uy, qy = sz * ux - sx * uz, qz = sx * uy - sy * ux;
          const v = (d[0] * qx + d[1] * qy + d[2] * qz) / det;
          if (v < 0 || u + v > 1) continue;
          const t = (vx * qx + vy * qy + vz * qz) / det;
          if (t > 0 && t < far) far = t;
        }
    }
    return far;
  };
}

/** How the cloth falls. */
const CLOTH = {
  /** Turns of the arm on its way from the side of the body, and rests in between */
  ways: 48,
  steps: 6,
  settle: 160,
  sweeps: 4,
  fall: 9.8 * (1 / 240) ** 2,
  /** Cloth cannot stretch, but it folds finer than this mesh can show. */
  stretch: 0.9,
  squeeze: 0.05,
  bend: 0.25,
  spread: 0.01,
  /** Rounds of smoothing that take the old folds out */
  iron: 24,
  room: 0.14,
  open: 120,
  armpit: 0.05,
  hold: 0.04,
  drag: 0.96,
  grip: 0.25,
  /** Rounds that draw the threads straight again at the end */
  comb: 30,
};

/** For each pose how far every vertex moves, how its normal turns (both before the turn of its bones), and how much more light gets there. */
function raise(mesh: Mesh, frame: Frame) {
  const { position: p, normal: n, index, count } = mesh;
  const still = figure(frame);
  // One point for the copies of a vertex along a seam
  const keys = new Map<string, number>(),
    of = new Int32Array(count).fill(-1),
    copies: number[][] = [];
  let cuff = 0, measures = true;
  const sewn = new Uint8Array(count),
    onArm = new Float64Array(count);
  const near = (i: number, long = false) => {
    const x = Math.abs(p[i * 3]), down = still.rest.y - p[i * 3 + 1];
    let arm = 0, all = 0;
    for (let k = 0; k < 4; k++) {
      const w = mesh.weights[i * 4 + k], b = mesh.bones[i * 4 + k];
      all += w;
      if (/^(6|7|8|12|13|14)$/.test(String(b))) arm += w;
    }
    arm = smoothstep(arm / all, 0.3, 0.8);
    if (arm === 1 && measures && sewn[of[i]]) cuff = Math.max(cuff, down);
    // All of the cloth but the neck, the middle of the chest, the waist and what is below the elbow
    const high = smoothstep(-down, 0, 0.05);
    const body = smoothstep(x, still.rest.x * lerp(0.24, 0.08, high), still.rest.x * lerp(0.5, 0.25, high)) * (1 - smoothstep(down, 0.2, 0.38));
    if (measures && of[i] >= 0) onArm[of[i]] = arm;
    return lerp(body, !frame.loose ? 1 : 1 - (long ? smoothstep(down, cuff - 0.085, cuff - 0.03) : smoothstep(down, 0.15, 0.235)), arm);
  };
  for (let i = 0; i < count; i++) {
    if (!mesh.free(i)) continue;
    const key = [0, 1, 2].map((c) => Math.round(p[i * 3 + c] * 20000)).join();
    let k = keys.get(key);
    if (k === undefined) {
      keys.set(key, (k = copies.length));
      copies.push([]);
    }
    of[i] = k;
    copies[k].push(i);
  }
  const size = copies.length,
    links = copies.map(() => new Set<number>()),
    faces: [number, number, number][] = [];
  for (let t = 0; t < index.length; t += 3) {
    const f: [number, number, number] = [of[index[t]], of[index[t + 1]], of[index[t + 2]]];
    const [a, b, c] = f;
    if (a < 0 || b < 0 || c < 0 || a === b || b === c || a === c) continue;
    faces.push(f);
    for (const [u, v] of [[a, b], [b, c], [c, a]]) links[u].add(v), links[v].add(u);
  }
  // Collars, lapels and pockets are pieces of their own. They go where the cloth goes that they are sewn to.
  const pieces: number[][] = [],
    seen = new Uint8Array(size);
  for (let k = 0; k < size; k++) {
    if (seen[k] || !links[k].size) continue;
    const piece = [k];
    seen[k] = 1;
    for (const j of piece) for (const o of links[j]) if (!seen[o]) seen[o] = 1, piece.push(o);
    pieces.push(piece);
  }
  pieces.sort((a, b) => b.length - a.length);
  for (const k of pieces[0]) sewn[k] = 1;
  // A sleeve slips down as far as the cuff lets it.
  for (let i = 0; i < count; i++) if (of[i] >= 0) near(i);
  measures = false;
  const cuffs = !!frame.loose;
  const bind = Float64Array.from(copies.flatMap(([i]) => [p[i * 3], p[i * 3 + 1], p[i * 3 + 2]]));
  /** Where the game draws every point without this. */
  const drawn = (pose: Pose) => {
    const { bone } = figure(frame, pose),
      v = new T.Vector3();
    return Float64Array.from(copies.flatMap(([i], k) => v.fromArray(bind, k * 3).applyMatrix4(skinned(mesh, i, bone).way).toArray()));
  };
  const normals = (at: Float64Array) => {
    const out = copies.map(() => new T.Vector3());
    const [a, b, c] = [new T.Vector3(), new T.Vector3(), new T.Vector3()];
    for (const f of faces) {
      a.fromArray(at, f[0] * 3);
      b.fromArray(at, f[1] * 3).sub(a);
      c.fromArray(at, f[2] * 3).sub(a);
      b.cross(c);
      for (const k of f) out[k].add(b);
    }
    return out.map((v) => v.normalize());
  };
  const hanging = drawn(HANG);
  const length = (at: Float64Array, a: number, b: number) => Math.hypot(at[a * 3] - at[b * 3], at[a * 3 + 1] - at[b * 3 + 1], at[a * 3 + 2] - at[b * 3 + 2]);
  // Cut wider where the sleeve meets the side: nobody can lift an arm in a tube.
  const armpit = new T.Vector3(still.rest.x * 0.86, still.rest.y - 0.125, still.rest.z);
  const under = (k: number) => Math.exp(-((Math.hypot(Math.abs(bind[k * 3]) - armpit.x, bind[k * 3 + 1] - armpit.y, 0.7 * (bind[k * 3 + 2] - armpit.z)) / 0.07) ** 2));
  const room = (k: number) => 1 + CLOTH.room * under(k);
  // Threads along the edges
  const ties: number[] = [], rests: number[] = [], pushes: number[] = [];
  // What a lifted shoulder leaves over between it and the neck would stand up as a flap.
  const top = (k: number) => (1 - smoothstep(still.rest.y - bind[k * 3 + 1], 0.02, 0.1)) * (1 - smoothstep(Math.abs(bind[k * 3]), still.rest.x * 0.9, still.rest.x * 1.1));
  for (let a = 0; a < size; a++)
    for (const b of links[a])
      if (a < b) {
        ties.push(a, b), rests.push((length(hanging, a, b) * (room(a) + room(b))) / 2);
        pushes.push(CLOTH.squeeze * (1 - top(a)));
      }
  const around = Int32Array.from({ length: size + 1 }, () => 0),
    next: number[] = [];
  links.forEach((set, k) => {
    next.push(...set);
    around[k + 1] = next.length;
  });
  const facing = new Float64Array(size * 3),
    middle = new Float64Array(3);
  const face = (at: Float64Array) => {
    facing.fill(0);
    for (const [i, j, k] of faces) {
      const a = i * 3, b = j * 3, c = k * 3;
      const ux = at[b] - at[a], uy = at[b + 1] - at[a + 1], uz = at[b + 2] - at[a + 2];
      const vx = at[c] - at[a], vy = at[c + 1] - at[a + 1], vz = at[c + 2] - at[a + 2];
      const x = uy * vz - uz * vy, y = uz * vx - ux * vz, z = ux * vy - uy * vx;
      for (const p of [a, b, c]) facing[p] += x, facing[p + 1] += y, facing[p + 2] += z;
    }
    for (let k = 0; k < size * 3; k += 3) {
      const l = Math.hypot(facing[k], facing[k + 1], facing[k + 2]) + 1e-12;
      facing[k] /= l, facing[k + 1] /= l, facing[k + 2] /= l;
    }
  };
  /** From a point to the middle of those around it, and how much of that is straight out of the cloth. */
  const curve = (at: Float64Array, k: number) => {
    middle.fill(0);
    const n = around[k + 1] - around[k];
    for (let j = around[k]; j < around[k + 1]; j++) for (let c = 0; c < 3; c++) middle[c] += at[next[j] * 3 + c];
    for (let c = 0; c < 3; c++) middle[c] = middle[c] / n - at[k * 3 + c];
    return middle[0] * facing[k * 3] + middle[1] * facing[k * 3 + 1] + middle[2] * facing[k * 3 + 2];
  };
  // The old folds were made with the arm down: most of each is ironed out.
  const ironed = hanging.slice();
  for (let round = 0; round < CLOTH.iron; round++) {
    const old = ironed.slice();
    for (let k = 0; k < size; k++)
      if (links[k].size) {
        curve(old, k);
        for (let c = 0; c < 3; c++) ironed[k * 3 + c] += (round % 2 ? -0.52 : 0.5) * middle[c];
      }
  }
  face(ironed);
  const curved = Float64Array.from(links, (set, k) => (set.size ? curve(ironed, k) * (1 - 0.85 * top(k)) * (1 - 0.9 * under(k)) : 0));
  const body0 = figure(frame, HANG);
  // How close each point comes to the body: no closer than it does now
  const close = copies.map((own, k) => {
    const q: V = [Math.abs(hanging[k * 3]), hanging[k * 3 + 1], hanging[k * 3 + 2]];
    // Nothing in the simple body stands for the bust, the belly and what is worn beneath.
    const arm = smoothstep(q[0], still.rest.x * 0.5, still.rest.x * 0.75) * smoothstep(q[1], still.rest.y - 0.24, still.rest.y - 0.14);
    const thin = Math.max(smoothstep(still.rest.y - q[1], 0.26, 0.34), top(k));
    const most = lerp(0.06, frame.loose ? lerp(0.004, 0.011, thin) : 0.015, arm);
    // The arm of a player is rounder than this body, and comes out of a short sleeve.
    return Math.min(body0.shape(q) * lerp(0.8, 1, arm), most) - (mesh.beneath?.(own[0]) ? 0.008 : 0) + (frame.loose ? 0 : 0.006 * onArm[k] * smoothstep(still.rest.y - q[1], 0.08, 0.13));
  });
  const all = copies.map((_, k) => k);
  // A short sleeve cannot slide up the arm: there is no skin under it. It can lie on the arm and hang from it.
  const hems = all.map((k) => (cuffs ? 0 : smoothstep(still.rest.y - bind[k * 3 + 1], 0.09, 0.15) * onArm[k]));
  const fallen = (pose: Pose, share: Float64Array) => {
    const active = all.filter((k) => share[k] > 0 && sewn[k]);
    // The collar stays round the neck.
    const neck = all.map((k) => smoothstep(bind[k * 3 + 1] - still.rest.y, 0, 0.05) * (1 - smoothstep(Math.abs(bind[k * 3]), still.rest.x * 0.42, still.rest.x * 0.62)));
    const now = hanging.slice(), last = hanging.slice(), step = new Float64Array(3);
    const KEYS = 12;
    const keys = Array.from({ length: KEYS + 1 }, (_, j) => drawn(between(HANG, pose, j / KEYS)));
    const along = new Float64Array(size * 3), before = hanging.slice();
    let body = body0;
    const total = CLOTH.ways * CLOTH.steps + CLOTH.settle;
    for (let s = 1; s <= total; s++) {
      const way = Math.min(1, s / (CLOTH.ways * CLOTH.steps));
      if (way < 1 || s === CLOTH.ways * CLOTH.steps) {
        if (s % CLOTH.steps === 0) body = figure(frame, between(HANG, pose, way));
        const j = Math.min(KEYS - 1, Math.floor(way * KEYS)), f = way * KEYS - j;
        for (let c = 0; c < size * 3; c++) along[c] = lerp(keys[j][c], keys[j + 1][c], f);
      }
      // Cloth goes along with the arm, and falls.
      for (const k of active)
        for (let c = k * 3; c < k * 3 + 3; c++) {
          const moved = now[c] - last[c];
          last[c] = now[c] + along[c] - before[c];
          now[c] = last[c] + moved * CLOTH.drag - (c % 3 === 1 ? CLOTH.fall : 0);
        }
      for (let k = 0; k < size; k++)
        if (!share[k] || !sewn[k]) for (let c = k * 3; c < k * 3 + 3; c++) now[c] = along[c];
      before.set(along);
      for (let sweep = 0; sweep < CLOTH.sweeps; sweep++) {
        const back = sweep % 2 === 1;
        for (let m = 0; m < rests.length; m++) {
          const t = back ? rests.length - 1 - m : m;
          const a = ties[t * 2] * 3, b = ties[t * 2 + 1] * 3;
          const wa = share[ties[t * 2]] > 0 && sewn[ties[t * 2]] ? 1 : 0, wb = share[ties[t * 2 + 1]] > 0 && sewn[ties[t * 2 + 1]] ? 1 : 0;
          if (!(wa + wb)) continue;
          const x = now[a] - now[b], y = now[a + 1] - now[b + 1], z = now[a + 2] - now[b + 2];
          const l = Math.sqrt(x * x + y * y + z * z) + 1e-9, off = l - rests[t];
          const much = ((off > 0 ? CLOTH.stretch : pushes[t]) * off) / l / (wa + wb);
          now[a] -= wa * much * x, now[a + 1] -= wa * much * y, now[a + 2] -= wa * much * z;
          now[b] += wb * much * x, now[b + 1] += wb * much * y, now[b + 2] += wb * much * z;
        }
      }
      // Stiffness works out of the cloth, and a little of it along the cloth keeps the threads apart.
      face(now);
      for (const k of active) {
        const much = CLOTH.bend * (curve(now, k) - curved[k]), c = k * 3;
        const flat = much / CLOTH.bend + curved[k];
        for (let d = 0; d < 3; d++) now[c + d] += much * facing[c + d] + CLOTH.spread * (middle[d] - flat * facing[c + d]);
      }
      for (const k of active) {
        const c = k * 3, e = now[c] < 0 ? -1 : 1;
        // Sewn to what does not move
        const hold = CLOTH.hold * (1 - share[k]) ** 4, collar = 0.12 * neck[k];
        for (let d = 0; d < 3; d++) now[c + d] += hold * (along[c + d] - now[c + d]) + collar * (hanging[c + d] - now[c + d]);
        if (hems[k]) {
          const a = body.along;
          const off = (now[c] - along[c]) * a.x * e + (now[c + 1] - along[c + 1]) * a.y + (now[c + 2] - along[c + 2]) * a.z;
          const back = hems[k] * (off - clamp(off, -0.01, 0.002));
          now[c] -= back * a.x * e, now[c + 1] -= back * a.y, now[c + 2] -= back * a.z;
          // Nor can it sink into the skin that the game draws, which is no round pipe.
          const m = body.middle, o = [along[c] * e - m.x, along[c + 1] - m.y, along[c + 2] - m.z];
          const t = o[0] * a.x + o[1] * a.y + o[2] * a.z;
          o[0] -= t * a.x, o[1] -= t * a.y, o[2] -= t * a.z;
          const wide = Math.hypot(...o);
          const sunk = hems[k] * Math.min(0, ((now[c] - along[c]) * o[0] * e + (now[c + 1] - along[c + 1]) * o[1] + (now[c + 2] - along[c + 2]) * o[2]) / wide + 0.003);
          now[c] -= (sunk * o[0] * e) / wide, now[c + 1] -= (sunk * o[1]) / wide, now[c + 2] -= (sunk * o[2]) / wide;
        }
        const q: V = [now[c] * e, now[c + 1], now[c + 2]];
        const far = body.shape(q) - close[k];
        if (far >= 0) continue;
        let sum = 0;
        for (let d = 0; d < 3; d++) {
          const one = [...q] as V;
          one[d] += 0.001;
          step[d] = body.shape(one) - far - close[k];
          sum += step[d] ** 2;
        }
        sum = Math.sqrt(sum) + 1e-12;
        now[c] -= (far * step[0] * e) / sum, now[c + 1] -= (far * step[1]) / sum, now[c + 2] -= (far * step[2]) / sum;
        // It does not slide freely.
        for (let d = 0; d < 3; d++) now[c + d] += CLOTH.grip * 0.2 * (last[c + d] - now[c + d]);
      }
    }
    return { now, from: along };
  };
  // Threads that were pushed together lie in a zigzag, which a striped shirt shows. Where a point lies between
  // its neighbours with the arm down, there it goes along the cloth. Folds stay, and straight threads are straight.
  const shares = links.map(() => new Map<number, number>()),
    hem = new Map<number, number>();
  for (const f of faces)
    for (let c = 0; c < 3; c++) {
      const [a, b, d] = [f[c], f[(c + 1) % 3], f[(c + 2) % 3]];
      const ab = length(hanging, a, b) + 1e-9, ad = length(hanging, a, d) + 1e-9, bd = length(hanging, b, d);
      const half = Math.tan(Math.acos(clamp((ab * ab + ad * ad - bd * bd) / (2 * ab * ad), -1, 1)) / 2);
      shares[a].set(b, (shares[a].get(b) ?? 0) + half / ab);
      shares[a].set(d, (shares[a].get(d) ?? 0) + half / ad);
      const edge = Math.min(a, b) * size + Math.max(a, b);
      hem.set(edge, (hem.get(edge) ?? 0) + 1);
    }
  const loose = new Uint8Array(size).fill(1);
  for (const [edge, n] of hem) if (n === 1) loose[Math.floor(edge / size)] = loose[edge % size] = 0;
  const combed = (at: Float64Array, share: Float64Array) => {
    for (let round = 0; round < CLOTH.comb; round++) {
      const old = at.slice();
      if (round % 10 === 0) face(at);
      for (const k of all) {
        if (!share[k] || !sewn[k] || !loose[k]) continue;
        const c = k * 3, to = [0, 0, 0];
        let sum = 0;
        for (const [j, w] of shares[k]) {
          sum += w;
          for (let d = 0; d < 3; d++) to[d] += w * old[j * 3 + d];
        }
        for (let d = 0; d < 3; d++) to[d] = to[d] / sum - old[c + d];
        const out = to[0] * facing[c] + to[1] * facing[c + 1] + to[2] * facing[c + 2];
        for (let d = 0; d < 3; d++) at[c + d] += 0.5 * (1 - hems[k]) * Math.min(1, share[k] * 3) * (to[d] - out * facing[c + d]);
      }
    }
  };
  // Small creases that the mesh cannot carry would only flicker.
  const flatOf = (at: Float64Array, j: number) => {
    const [a, b, c] = faces[j].map((k) => new T.Vector3().fromArray(at, k * 3));
    return b.sub(a).cross(c.sub(a)).normalize();
  };
  const pairs = new Map<number, number[]>();
  faces.forEach((f, j) => {
    for (const [u, v] of [[f[0], f[1]], [f[1], f[2]], [f[2], f[0]]]) {
      if ([u, v].some((k) => under(k) < CLOTH.armpit && Math.hypot(Math.abs(bind[k * 3]) - still.rest.x, bind[k * 3 + 1] - still.rest.y, bind[k * 3 + 2] - still.rest.z) > 0.13)) continue;
      const edge = Math.min(u, v) * size + Math.max(u, v);
      pairs.set(edge, [...(pairs.get(edge) ?? []), j]);
    }
  });
  const hinges = [...pairs].filter(([, two]) => two.length === 2).map(([edge, [i, j]]) => [i, j, Math.floor(edge / size), edge % size]);
  const even = (at: Float64Array, share: Float64Array, rounds: number) => {
    // Under the arm and on top of the shoulder a fold would run through itself: draw it open until it is none.
    let sharp = new Set<number>();
    for (let round = 0; round < CLOTH.open; round++) {
      sharp = new Set();
      for (const [i, j, p, q] of hinges) {
        const [f, g] = [flatOf(at, i), flatOf(at, j)];
        if (f.dot(g) < 0.72) sharp.add(p).add(q);
      }
      if (!sharp.size) break;
      for (let ring = 0; ring < 2; ring++) for (const k of [...sharp]) for (const j of links[k]) sharp.add(j);
      const old = at.slice();
      for (const k of sharp) {
        if (!share[k]) continue;
        curve(old, k);
        for (let c = 0; c < 3; c++) at[k * 3 + c] += 0.5 * Math.min(1, share[k] * 3) * middle[c];
      }
    }
    if (sharp.size) console.log("  still folded:", sharp.size);
    for (let round = 0; round < rounds; round++) {
      const old = at.slice();
      for (const k of all) {
        if (!share[k] || !sewn[k]) continue;
        for (let c = 0; c < 3; c++) {
          let sum = 0;
          for (const j of links[k]) sum += old[j * 3 + c];
          at[k * 3 + c] = lerp(old[k * 3 + c], sum / links[k].size, (round % 2 ? -0.35 : 0.34) * Math.min(1, share[k] * 3) * (1 - hems[k]));
        }
      }
    }
  };
  // Coarser levels use points of their own. They follow the nearest ones of the closest level.
  const linked = all.filter((k) => links[k].size),
    cloth = all.filter((k) => sewn[k]);
  const near3 = (k: number) =>
    cloth
      .map((j) => [length(bind, j, k), j])
      .sort((a, b) => a[0] - b[0])
      .slice(0, 3);
  const loners = all.filter((k) => !sewn[k]).map((k) => [k, near3(k)] as const);
  // Light that gets to each point, the way tailor.py counts it
  const RAYS = 48,
    sky = Array.from({ length: RAYS }, (_, i) => {
      const u = (i + 0.5) / RAYS, a = 2 * Math.PI * ((i * 0.61803) % 1);
      return [Math.sqrt(u) * Math.cos(a), Math.sqrt(u) * Math.sin(a), Math.sqrt(1 - u)];
    });
  const lit = (at: Float64Array, facing: T.Vector3[]) => {
    const ray = tree(at, faces),
      out = new Float64Array(size).fill(1);
    const x = new T.Vector3(), y = new T.Vector3();
    for (const k of linked) {
      const z = facing[k];
      x.set(0.3, 0.9, 0.2).cross(z).normalize();
      y.crossVectors(z, x);
      const o: V = [at[k * 3] + z.x * 0.003, at[k * 3 + 1] + z.y * 0.003, at[k * 3 + 2] + z.z * 0.003];
      let shut = 0;
      for (const [a, b, c] of sky) {
        const far = ray(o, [x.x * a + y.x * b + z.x * c, x.y * a + y.y * b + z.y * c, x.z * a + y.z * b + z.z * c], 0.22);
        if (far < 0.22) shut += 1 - (0.5 * far) / 0.22;
      }
      out[k] = 1 - shut / RAYS;
    }
    for (let round = 0; round < 3; round++) {
      const old = out.slice();
      for (const k of linked) {
        let sum = 0;
        for (const j of links[k]) sum += old[j];
        out[k] = (old[k] + sum / links[k].size) / 2;
      }
    }
    return out;
  };
  const flat = normals(bind),
    dark = mesh.shaded ? lit(hanging, normals(hanging)) : undefined;
  const result = {} as Record<Raise, { move: Float32Array; turn: Float32Array; light: Float32Array }>,
    moved = new Uint8Array(count);
  for (const pose of RAISED) {
    const share = Float64Array.from(copies, (own) => near(own[0], cuffs && pose === "high"));
    const { now, from } = fallen(POSES[pose], share);
    even(now, share, 6);
    combed(now, share);
    for (const [k, by] of loners) {
      if (!share[k]) continue;
      let sum = 0;
      const shift = [0, 0, 0];
      for (const [far, j] of by) {
        const w = 1 / (far + 0.002);
        sum += w;
        for (let c = 0; c < 3; c++) shift[c] += w * (now[j * 3 + c] - from[j * 3 + c]);
      }
      for (let c = 0; c < 3; c++) now[k * 3 + c] = from[k * 3 + c] + shift[c] / sum;
    }
    const turned = normals(now),
      light = dark && lit(now, turned);
    const move = new Float32Array(count * 3), turn = new Float32Array(count * 3), more = new Float32Array(count);
    const v = new T.Vector3(), { bone } = figure(frame, POSES[pose]);
    let most = 0, mean = 0;
    for (let i = 0; i < count; i++) {
      const k = of[i];
      if (k < 0 || !share[k]) continue;
      moved[i] = 1;
      const { way, turn: own } = skinned(mesh, i, bone),
        back = own.invert();
      const was = new T.Vector3(p[i * 3], p[i * 3 + 1], p[i * 3 + 2]).applyMatrix4(way);
      v.fromArray(now, k * 3).sub(was).applyMatrix3(back);
      v.toArray(move, i * 3);
      most = Math.max(most, v.length());
      mean += v.length() / count;
      if (!links[k].size) continue;
      // A lip that is turned in looks the other way.
      v.copy(turned[k]).applyMatrix3(back).normalize();
      const f = flat[k];
      const inward = under(k) < 0.05 && f.x * n[i * 3] + f.y * n[i * 3 + 1] + f.z * n[i * 3 + 2] < 0 ? -1 : 1;
      for (let c = 0; c < 3; c++) turn[i * 3 + c] = (inward * v.getComponent(c) - n[i * 3 + c]) * Math.min(1, share[k] * 2);
      if (light) more[i] = (light[k] - dark[k]) * Math.min(1, share[k] * 2);
    }
    const strain = rests.map((l, t) => length(now, ties[t * 2], ties[t * 2 + 1]) / l - 1).sort((a, b) => a - b);
    console.log(mesh.name, pose, size, "points, at most", (most * 100).toFixed(1), "cm, stretched", [0.05, 0.5, 0.95, 0.99].map((q) => strain[Math.floor(q * strain.length)].toFixed(2)).join(" "));
    result[pose] = { move, turn, light: more };
  }
  return { result, moves: (i: number) => !!moved[i] };
}

/** The rows of one mesh: which vertices, then for each pose where they go, and then how their normals and the light change. */
function packed(mesh: Mesh, frame: Frame) {
  const { result, moves } = raise(mesh, frame);
  const rows = Array.from({ length: mesh.count }, (_, i) => i).filter(moves),
    n = rows.length,
    out = Buffer.alloc(n * (2 + 10 * RAISED.length));
  rows.forEach((i, r) => out.writeUInt16LE(i, r * 2));
  RAISED.forEach((pose, k) => {
    const { move, turn, light } = result[pose];
    rows.forEach((i, r) => {
      const at = n * 2 + (k * n + r) * 6,
        then = n * (2 + 6 * RAISED.length) + (k * n + r) * 4;
      for (let c = 0; c < 3; c++) {
        out.writeInt16LE(Math.round(clamp(move[i * 3 + c], -0.3, 0.3) * 1e5), at + c * 2);
        out.writeInt8(Math.round(clamp(turn[i * 3 + c] * 63, -127, 127)), then + c);
      }
      out.writeInt8(Math.round(clamp(light[i], -1, 1) * 127), then + 3);
    });
  });
  return out;
}

const only = process.argv[2];
const meta = JSON.parse(readFileSync(new URL("athlete.json", ATHLETE), "utf8")) as AthleteMeta;
const open = (url: URL) => {
  const file = readFileSync(url);
  return file.buffer.slice(file.byteOffset, file.byteOffset + file.byteLength) as ArrayBuffer;
};

if (!only || only === "athlete") {
  const g = parseAthlete(meta, open(new URL("athlete.bin", ATHLETE))).geometry(0, -1);
  const { position, normal, skinIndex, skinWeight, part, centre } = g.attributes as Record<string, T.BufferAttribute>;
  const shirt: Mesh = {
    name: "athlete",
    count: meta.count,
    position: position.array,
    normal: Float32Array.from(normal.array, (v) => v / 127),
    bones: skinIndex.array,
    weights: skinWeight.array,
    centre,
    index: g.index!.array,
    free: (i) => part.getX(i) === 1,
  };
  writeFileSync(new URL("raise.bin", ATHLETE), packed(shirt, meta));
}

/** One garment of the press room. */
function garment(name: string) {
  const data = JSON.parse(readFileSync(new URL("wardrobe.json", CLOTHES), "utf8")),
    bin = open(new URL("wardrobe.bin", CLOTHES));
  const e = data.garments[name],
    sex = name.split(".")[0] as Sex;
  const frame: Frame = { ...(sex === "woman" ? data.woman : meta), narrow: NARROW[sex], loose: true };
  const attribute = (a: ArrayLike<number>, size: number) => new T.BufferAttribute(a as Float32Array, size);
  const position = Float32Array.from(new Int16Array(bin, e.position, e.count * 3), (v) => v * data.step),
    bones = new Uint8Array(bin, e.bones, e.count * 4),
    weights = new Uint8Array(bin, e.shares, e.count * 4),
    detail = new Uint8Array(bin, e.detail, e.count * 4);
  const cloth: Mesh = {
    ...{ name, count: e.count, position, bones, weights },
    normal: Float32Array.from(new Int8Array(bin, e.normal, e.count * 3), (v) => v / 127),
    centre: bends(frame.config as never, { position: attribute(position, 3), skinIndex: attribute(bones, 4), skinWeight: attribute(weights, 4) }),
    index: new Uint16Array(bin, e.levels[0].offset, e.levels[0].count),
    free: () => true,
    beneath: (i) => detail[i * 4] === 2,
    shaded: true,
  };
  return packed(cloth, frame);
}

if (only?.includes(".")) writeFileSync(process.argv[3], garment(only));
else if (!only || only === "clothes") {
  // Each takes some seconds, so a few at a time
  const url = new URL("wardrobe.json", CLOTHES),
    data = JSON.parse(readFileSync(url, "utf8")),
    names = Object.keys(data.garments).filter((name) => !name.endsWith(".trousers")),
    folder = mkdtempSync(join(tmpdir(), "raise-"));
  const queue = [...names];
  const work = async () => {
    for (let name; (name = queue.shift()); )
      await new Promise<void>((done, failed) =>
        execFile(process.execPath, [fileURLToPath(import.meta.url), name, join(folder, name)], (error, out) => {
          console.log(out.trim());
          error ? failed(error) : done();
        }),
      );
  };
  await Promise.all([work(), work(), work()]);
  const all = names.map((name) => readFileSync(join(folder, name)));
  let size = 0;
  names.forEach((name, i) => {
    data.garments[name].raise = { offset: size, size: all[i].length };
    size += all[i].length;
  });
  rmSync(folder, { recursive: true });
  writeFileSync(new URL("raise.bin", CLOTHES), Buffer.concat(all));
  writeFileSync(url, JSON.stringify(data));
  console.log("clothes:", size >> 10, "KB");
}
