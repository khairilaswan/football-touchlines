// Shoulders of a raised arm, for the match athlete and for the clothes of the
// press room. Skinning only mixes two turns, so a sleeve caves in, its seam
// crumples in the armpit and the muscle on top of the shoulder is gone.
//
//   bun tools/makehuman/raise.ts
//
// This takes each mesh as the game skins it with both arms out, up and in
// front, and lays it on a simple body in that pose: ribs, collarbone, the
// muscle over the joint, and the two folds of the armpit. The cloth keeps its
// distance to that body and its own size as far as it can. The difference goes
// into a small table, which the game mixes by where the arm points.
import { execFile } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import * as T from "three";
import { parseAthlete, type AthleteMeta } from "../../src/screens/career/live/three/athleteModel";
import { skeleton, type Arms } from "../../src/screens/career/live/three/athlete";
import { shrug } from "../../src/screens/career/live/three/ik";
import { RAISED, type Raise } from "../../src/screens/career/live/three/raise";
import { NARROW, bends, type Sex } from "../../src/talk/press3d/wardrobe";

type V = [number, number, number];
const { smoothstep, clamp, lerp } = T.MathUtils;
const ATHLETE = new URL("../../src/screens/career/live/three/maps/athlete/", import.meta.url);
const CLOTHES = new URL("../../src/talk/press3d/maps/", import.meta.url);

/** How the arm is turned in each pose: pitch, and out to the side. */
const POSES: Record<Raise, [number, number]> = { out: [0, 1.57], up: [-0.1, 2.9], front: [-1.57, 0.06] };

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
}

/** A rig, and how far its shoulders are drawn in: see person.ts. */
interface Frame {
  config: readonly (readonly number[])[];
  arms: Arms;
  narrow?: number;
  /** Loose cloth hangs across the hollow of the armpit, a tight shirt follows it. */
  loose?: boolean;
}

/** The rig of one body, posed, and the simple body round its left shoulder. */
function figure({ config, arms, narrow = 1, loose }: Frame, pose?: [number, number]) {
  const rig = skeleton(config, arms),
    b = rig.bones;
  if (pose) for (const k of [6, 12]) b[k].position.x *= narrow;
  const joint = (k: number) => new T.Vector3().setFromMatrixPosition(b[k].matrixWorld);
  b[0].updateMatrixWorld(true);
  const rest = joint(12);
  if (pose) {
    for (const e of [-1, 1]) {
      const arm = b[e === 1 ? 12 : 6];
      arm.quaternion.setFromEuler(new T.Euler(pose[0], 0, e * pose[1], "ZXY"));
      shrug(b[e === 1 ? 19 : 18], arm, e);
    }
    b[0].updateMatrixWorld(true);
  }
  const matrices = b.map((bone, k) => bone.matrixWorld.clone().multiply(rig.boneInverses[k]));
  // Made for the footballer: others are narrower.
  const wide = rest.x / 0.1995,
    lift = rest.y - 0.439;
  const own = (x: number, y: number, z: number) => new T.Vector3(x * wide, y + lift, z);
  const collar = (x: number, y: number, z: number) => own(x, y, z).applyMatrix4(matrices[19]);
  const arm = (out: number, down: number, ahead: number) => new T.Vector3(rest.x + out, rest.y - down, rest.z + ahead).applyMatrix4(matrices[12]);
  const between = (x: number, y: number, z: number, share: number) => {
    const p = own(x, y, z);
    return p.clone().applyMatrix4(matrices[19]).lerp(p.clone().applyMatrix4(matrices[12]), share);
  };
  // The blade swings out under a raised arm and takes the side of the back with it.
  const blade = own(0.118, 0.31, -0.042).lerp(collar(0.118, 0.31, -0.042), 0.35);
  const slim = 0.5 + 0.5 * wide;
  const parts: [T.Vector3, T.Vector3, number, number][] = [
    [own(0.056, 0.508, -0.01), collar(0.108, 0.478, -0.002), 0.0455, 0.047],
    [collar(0.108, 0.478, -0.002), collar(0.156, 0.46, 0.004), 0.047, 0.049],
    [collar(0.156, 0.46, 0.004), between(0.189, 0.433, 0.01, 0.5), 0.049, 0.0515],
    [between(0.189, 0.433, 0.01, 0.5), arm(-0.002, 0.1, -0.004), 0.0515, 0.053],
    [arm(-0.002, 0.1, -0.004), arm(0, 0.3, 0.005), 0.053, 0.053],
    // Over the joint, front, side and back
    [arm(0.008, 0.02, 0.016), arm(0.006, 0.095, 0.004), 0.046, 0.046],
    [arm(0.012, 0.03, -0.006), arm(0.008, 0.11, -0.002), 0.046, 0.045],
    [arm(0.004, 0.025, -0.026), arm(0.006, 0.095, -0.008), 0.042, 0.045],
    // The folds before and behind the armpit
    [own(0.092, 0.385, 0.06), arm(-0.012, 0.085, 0.014), 0.042, 0.036],
    [blade, arm(-0.014, 0.075, -0.014), 0.044, 0.036],
  ];
  if (loose)
    for (const z of [0.022, -0.016]) parts.push([own(0.098, 0.3, z).lerp(collar(0.098, 0.3, z), 0.2), arm(-0.012, 0.115, z * 0.5), 0.05, 0.042]);
  const shape = (p: V) => {
    const y = p[1] - lift,
      x = p[0] / wide;
    const a = at(y, 1), d = at(y, 2);
    let r = ((Math.abs(x / a) ** 2.35 + Math.abs((p[2] - at(y, 3)) / d) ** 2.35) ** (1 / 2.35) - 1) * Math.min(a, d);
    for (const [from, to, ra, rb] of parts) r = union(r, cone(p, from, to, ra * slim, rb * slim), 0.028);
    return r;
  };
  return { matrices, shape, joint: joint(12), rest };
}

/** The matrix that takes vertex `i` from the bind pose to where the game draws it, and the turn in it: see skinning.ts. */
function skinned({ bones, weights, centre }: Mesh, i: number, matrices: T.Matrix4[]) {
  const mixed = new T.Matrix4().multiplyScalar(0),
    m = mixed.elements;
  let sum = 0;
  for (let k = 0; k < 4; k++) sum += weights[i * 4 + k];
  const size = new T.Vector3();
  for (let k = 0; k < 4; k++) {
    const w = weights[i * 4 + k] / sum,
      e = matrices[bones[i * 4 + k]].elements;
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

/** For each pose how far every vertex moves, and how its normal turns, both before the turn of its bones. */
function raise(mesh: Mesh, frame: Frame) {
  const { position: p, normal: n, index, count } = mesh;
  const still = figure(frame);
  // One point for the copies of a vertex along a seam, mirrored to the left side
  const keys = new Map<string, number>(),
    of = new Int32Array(count).fill(-1),
    places: V[] = [],
    copies: number[][] = [];
  const used = new Uint8Array(count);
  for (let k = 0; k < index.length; k++) used[index[k]] = 1;
  const near = (i: number) => {
    const x = Math.abs(p[i * 3]), y = p[i * 3 + 1], z = p[i * 3 + 2], d = still.rest;
    if (x < 0.02) return 0;
    const down = d.y - y;
    // All of it round the joint, nothing at the neck, the middle of the chest, the waist and the cuff
    const arm = smoothstep(x, d.x * 0.76, d.x * 0.9) * smoothstep(down, 0, 0.05);
    const cuff = 1 - smoothstep(down, 0.095, 0.15);
    const body = smoothstep(x, d.x * 0.365, d.x * 0.52) * (1 - smoothstep(down, 0.1, 0.25));
    return lerp(body, Math.min(1, cuff), arm) * (1 - smoothstep(Math.hypot(x - d.x, 0.7 * down, z - d.z), 0.15, 0.2) * (1 - arm));
  };
  for (let i = 0; i < count; i++) {
    if (!mesh.free(i) || near(i) <= 0) continue;
    const key = [0, 1, 2].map((c) => Math.round(p[i * 3 + c] * 20000)).join();
    let k = keys.get(key);
    if (k === undefined) {
      keys.set(key, (k = places.length));
      places.push([p[i * 3], p[i * 3 + 1], p[i * 3 + 2]]);
      copies.push([]);
    }
    of[i] = k;
    copies[k].push(i);
  }
  const links = places.map(() => new Set<number>()),
    faces: [number, number, number][] = [];
  for (let t = 0; t < index.length; t += 3) {
    const [a, b, c] = [of[index[t]], of[index[t + 1]], of[index[t + 2]]];
    if (a < 0 || b < 0 || c < 0 || a === b || b === c || a === c) continue;
    faces.push([a, b, c]);
    for (const [u, v] of [[a, b], [b, c], [c, a]]) links[u].add(v), links[v].add(u);
  }
  // Coarser levels use points of their own. They follow the nearest ones of the closest level.
  const near3 = (k: number) => {
    const [x, y, z] = places[k];
    return places
      .map((q, j) => [links[j].size ? Math.hypot(q[0] - x, q[1] - y, q[2] - z) : 9, j])
      .sort((a, b) => a[0] - b[0])
      .slice(0, 3);
  };
  const share = places.map((_, k) => near(copies[k][0]));
  const normals = (at: V[]) => {
    const out = at.map(() => new T.Vector3());
    const [a, b, c] = [new T.Vector3(), new T.Vector3(), new T.Vector3()];
    for (const f of faces) {
      a.fromArray(at[f[0]]);
      b.fromArray(at[f[1]]).sub(a);
      c.fromArray(at[f[2]]).sub(a);
      b.cross(c);
      for (const k of f) out[k].add(b);
    }
    return out.map((v) => v.normalize());
  };
  const mirror = (v: V, left: boolean): V => (left ? v : [-v[0], v[1], v[2]]);
  const result = {} as Record<Raise, { move: Float32Array; turn: Float32Array }>;
  const stillSlope = (q: V): V => {
    const s = mirror(q, q[0] > 0), g: V = [0, 0, 0];
    for (let c = 0; c < 3; c++) {
      const a = [...s] as V, b = [...s] as V;
      a[c] += 0.001;
      b[c] -= 0.001;
      g[c] = still.shape(a) - still.shape(b);
    }
    return g;
  };
  const high = places.map((q, k) => still.shape(mirror(q, q[0] > 0)) - (mesh.beneath?.(copies[k][0]) ? 0.012 : 0));
  const flat = normals(places);
  for (const pose of RAISED) {
    const body = figure(frame, POSES[pose]);
    const ways = places.map((_, k) => skinned(mesh, copies[k][0], body.matrices));
    const from: V[] = places.map((q, k) => new T.Vector3(...q).applyMatrix4(ways[k].way).toArray() as V);
    let now = from.map((q) => [...q] as V);
    const slope = (q: V): V => {
      const e = 0.001, g: V = [0, 0, 0];
      for (let c = 0; c < 3; c++) {
        const a = [...q] as V, b = [...q] as V;
        a[c] += e;
        b[c] -= e;
        g[c] = body.shape(a) - body.shape(b);
      }
      const l = Math.hypot(...g) + 1e-9;
      return [g[0] / l, g[1] / l, g[2] / l];
    };
    const settle = (q: V, off: number, much: number): V => {
      const s = mirror(q, q[0] > 0),
        g = slope(s),
        d = (body.shape(s) - off) * much;
      return mirror([s[0] - g[0] * d, s[1] - g[1] * d, s[2] - g[2] * d], q[0] > 0);
    };
    const rounds = 260;
    const covariance = new T.Matrix3(), turnOf = places.map(() => new T.Matrix3());
    for (let round = 0; round < rounds; round++) {
      // The turn of the cloth round each point
      if (round % 4 === 0)
        places.forEach((q, k) => {
          const m = covariance.elements.fill(0);
          const N = flat[k];
          for (const j of links[k]) {
            const a = [places[j][0] - q[0], places[j][1] - q[1], places[j][2] - q[2]], b = [now[j][0] - now[k][0], now[j][1] - now[k][1], now[j][2] - now[k][2]];
            for (let r = 0; r < 3; r++) for (let c = 0; c < 3; c++) m[c * 3 + r] += b[r] * a[c];
          }
          // A flat patch has no thickness: its normal has to follow as well.
          const g = slope(mirror(now[k], now[k][0] > 0)), G = mirror(g, now[k][0] > 0);
          const weight = 0.0006 * links[k].size;
          for (let r = 0; r < 3; r++) for (let c = 0; c < 3; c++) m[c * 3 + r] += weight * G[r] * [N.x, N.y, N.z][c];
          const t = covariance.clone();
          const scale = Math.cbrt(Math.abs(t.determinant())) || 1;
          t.multiplyScalar(1 / scale);
          for (let it = 0; it < 12; it++) {
            if (Math.abs(t.determinant()) < 1e-7) break;
            const far = t.clone().invert().transpose().elements;
            for (let e = 0; e < 9; e++) t.elements[e] = 0.5 * (t.elements[e] + far[e]);
          }
          if (t.determinant() > 0) turnOf[k].copy(t);
        });
      const next = now.map((q) => [...q] as V);
      const d = new T.Vector3();
      places.forEach((q, k) => {
        if (!links[k].size || share[k] <= 0) return;
        const sum = [0, 0, 0];
        for (const j of links[k]) {
          d.set(q[0] - places[j][0], q[1] - places[j][1], q[2] - places[j][2]);
          const a = d.clone().applyMatrix3(turnOf[k]), b = d.applyMatrix3(turnOf[j]);
          for (let c = 0; c < 3; c++) sum[c] += now[j][c] + 0.5 * (a.getComponent(c) + b.getComponent(c));
        }
        const much = 0.6;
        next[k] = now[k].map((v, c) => v + much * (sum[c] / links[k].size - v)) as V;
      });
      now = next.map((q, k) => {
        if (!links[k].size || share[k] <= 0) return from[k];
        const s = settle(q, high[k], 0.8);
        return s.map((v, c) => lerp(from[k][c], v, share[k] ** 0.5)) as V;
      });
    }
    // Where a lot of cloth meets, in the fold over a lifted shoulder, cells can end up inside out. Even those out.
    const upward = (f: number[], at: V[], slopeAt: (q: V) => V) => {
      const [a, b, c] = f.map((k) => new T.Vector3(...at[k]));
      const over = b.clone().sub(a).cross(c.clone().sub(a)).normalize();
      const middle = a.add(b).add(c).divideScalar(3).toArray() as V;
      return over.dot(new T.Vector3(...mirror(slopeAt(mirror(middle, middle[0] > 0)), middle[0] > 0)).normalize());
    };
    const before = faces.map((f) => upward(f, places, stillSlope));
    let wrong = 0, first = -1;
    for (let round = 0; round < 60; round++) {
      const bad = new Set<number>();
      faces.forEach((f, j) => before[j] > 0.6 && f.some((k) => share[k] > 0.05) && upward(f, now, slope) < 0.2 && f.forEach((k) => bad.add(k)));
      wrong = bad.size;
      if (first < 0) first = wrong;
      if (!wrong) break;
      for (const k of [...bad]) for (const j of links[k]) bad.add(j);
      const next = now.map((q) => [...q] as V);
      for (const k of bad) {
        if (share[k] <= 0.02) continue;
        const sum = [0, 0, 0];
        for (const j of links[k]) for (let c = 0; c < 3; c++) sum[c] += now[j][c] / links[k].size;
        const s = settle(now[k].map((v, c) => lerp(v, sum[c], 0.5)) as V, high[k], 0.8);
        next[k] = s;
      }
      now = next;
    }
    console.log("  inside out:", first, "then", wrong);
    places.forEach((_, k) => {
      if (links[k].size) return;
      let sum = 0;
      const shift = [0, 0, 0];
      for (const [far, j] of near3(k)) {
        const w = 1 / (far + 0.002);
        sum += w;
        for (let c = 0; c < 3; c++) shift[c] += w * (now[j][c] - from[j][c]);
      }
      now[k] = from[k].map((v, c) => v + shift[c] / sum) as V;
    });
    const facing = normals(now);
    const move = new Float32Array(count * 3), turn = new Float32Array(count * 3);
    const v = new T.Vector3();
    for (let i = 0; i < count; i++) {
      const k = of[i];
      if (k < 0) continue;
      const { way, turn: own } = skinned(mesh, i, body.matrices),
        back = own.invert();
      const drawn = new T.Vector3(p[i * 3], p[i * 3 + 1], p[i * 3 + 2]).applyMatrix4(way);
      v.fromArray(now[k]).sub(drawn).applyMatrix3(back);
      for (let c = 0; c < 3; c++) move[i * 3 + c] = v.getComponent(c);
      if (!links[k].size) continue;
      // A lip that is turned in looks the other way.
      v.copy(facing[k]).applyMatrix3(back).normalize();
      const was = flat[k];
      const inward = was.x * n[i * 3] + was.y * n[i * 3 + 1] + was.z * n[i * 3 + 2] < 0 ? -1 : 1;
      for (let c = 0; c < 3; c++) turn[i * 3 + c] = inward * (v.getComponent(c) - was.getComponent(c)) * Math.min(1, share[k] * 2);
    }
    let most = 0, mean = 0;
    for (let i = 0; i < count; i++) {
      const far = Math.hypot(move[i * 3], move[i * 3 + 1], move[i * 3 + 2]);
      most = Math.max(most, far);
      mean += far / count;
    }
    console.log(mesh.name, pose, places.length, "points, at most", (most * 100).toFixed(1), "cm");
    result[pose] = { move, turn };
  }
  return { result, of };
}

/** The rows of one mesh: which vertices, then for each pose where they go and how their normals turn. */
function packed(mesh: Mesh, frame: Frame) {
  const { result, of } = raise(mesh, frame);
  const rows = [...of.keys()].filter((i) => of[i] >= 0),
    n = rows.length,
    out = Buffer.alloc(n * 2 + n * 12 * RAISED.length);
  rows.forEach((i, r) => out.writeUInt16LE(i, r * 2));
  RAISED.forEach((pose, k) =>
    rows.forEach((i, r) => {
      const at = n * 2 + (k * n + r) * 12;
      for (let c = 0; c < 3; c++) {
        out.writeInt16LE(Math.round(clamp(result[pose].move[i * 3 + c], -0.3, 0.3) * 1e5), at + c * 2);
        out.writeInt16LE(Math.round(clamp(result[pose].turn[i * 3 + c], -2, 2) * 1e4), at + 6 + c * 2);
      }
    }),
  );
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
