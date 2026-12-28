import * as T from "three";
import { WALKOUT_PROCESSION_END } from "../walkoutBeats";
import { Mover, type Stride } from "./mover";
import type { Act as Leap } from "./actions";
import { SOLE, type Motion } from "./capture";
import { soleHeight } from "./gait";
import type { Identity } from "./identity";
import { reachHand, shrug } from "./ik";
import { armOf, turnHand } from "./limbs";
import { ease } from "./motion";
import { followPath } from "./procession";
import { randomStream } from "./surfaces";
import { breadth, embrace, frontRow, PHOTO, restArms, settle, standTall, towardsLens } from "./teamPhoto";
import type { Exit } from "./tunnel";

// The teams come out: two files behind the officials, on recorded strides,
// each player with habits of their own. Then both teams pose for a picture.

const { sin, cos, PI, abs, max, min, atan2 } = Math;
const { lerp, clamp } = T.MathUtils;

/** Metres a second, and metres from one player to the next in a file. */
export const PACE = 1.34;
const GAP = 1.36;
/** Where the first player is at the start, in metres past the arch. */
const LEAD = -0.7;
const LANE = 0.92;

// ---------------------------------------------------------------- the way out

/** Straight through the arch and over the line, then each file bends away to its own half. */
const BEND = 5.2,
  STEP = 0.1;
const way: [number, number][] = [[0, 0]];
const swerve = (s: number) => 0.5 * ease((s - BEND) / 5);
for (let i = 1; i < 320; i++) {
  const a = swerve((i - 0.5) * STEP);
  way.push([way[i - 1][0] + STEP * sin(a), way[i - 1][1] + STEP * cos(a)]);
}

/** Where somebody stands `s` metres past the arch. `side` is -1 for home, 1 for away and 0 for the officials. */
export function placeOut(s: number, side: number, L: number, mouth: number) {
  if (s <= 0 || !side) return { x: L / 2 + side * LANE, z: mouth - s, yaw: PI };
  const at = min(way.length - 1.001, s / STEP),
    i = Math.floor(at),
    u = at - i;
  const [ax, az] = way[i],
    [bx, bz] = way[i + 1];
  return { x: L / 2 + side * (LANE + lerp(ax, bx, u)), z: mouth - lerp(az, bz, u), yaw: PI - side * swerve(s) };
}

// ------------------------------------------------------------------- habits

export const HABITS = ["wave", "greet", "clap", "applaud", "pray", "thank", "jump", "across", "circles", "twist", "knees", "badge", "roll"] as const;
export type Habit = (typeof HABITS)[number];
/** Seconds that each one takes. */
const LAST: Record<Habit, number> = {
  wave: 2.6,
  greet: 2.3,
  clap: 2.6,
  applaud: 2.6,
  pray: 2.9,
  thank: 2.9,
  jump: 1.7,
  across: 2.8,
  circles: 2.5,
  twist: 2.5,
  knees: 2.7,
  badge: 2.2,
  roll: 2.4,
};
/** Things people do for the crowd, and things they do for their legs. */
const forCrowd = new Set<Habit>(["wave", "greet", "clap", "applaud", "badge"]);

/** Two habits for each player: their own favourites, but no two players in a row do the same. */
export function habits(ids: readonly number[]): [Habit, Habit][] {
  const used = new Map<Habit, number>();
  let before: Habit[] = [];
  return ids.map((id) => {
    const random = randomStream(Math.imul(id, 40503) ^ 0x51ed);
    const taste = HABITS.map((habit) => ({ habit, score: random() - 0.55 * (used.get(habit) ?? 0) - (before.includes(habit) ? 2 : 0) }));
    taste.sort((a, b) => b.score - a.score);
    const first = taste[0].habit;
    const second = taste.find((t) => t.habit !== first && forCrowd.has(t.habit) !== forCrowd.has(first))!.habit;
    before = [first, second];
    for (const [k, habit] of before.entries()) used.set(habit, (used.get(habit) ?? 0) + (k ? 0.6 : 1));
    return [first, second];
  });
}

const span = (u: number, last: number, rise = 0.42, fall = 0.5) => ease(u / rise) * (1 - ease((u - last + fall) / fall));

/** A jump on the move: slow into the crouch, fly, and catch up again after the landing. */
function drift(u: number) {
  if (u < 0) return 0;
  if (u < 0.62) return -0.3 * ease(u / 0.62);
  if (u < 1.14) return -0.3 + 0.26 * ((u - 0.62) / 0.52);
  if (u < 1.5) return -0.04 - 0.2 * ease((u - 1.14) / 0.36);
  return -0.24 * (1 - ease((u - 1.5) / 1.5));
}

// ------------------------------------------------------------- hands and arms

const point = new T.Vector3(),
  local = new T.Vector3(),
  other = new T.Vector3(),
  euler = new T.Euler(),
  q = new T.Quaternion();

/** Turn an arm at the joints: `pitch` negative is forward, `out` 0 hanging and 3 overhead. */
function swing(bones: T.Bone[], side: number, w: number, pitch: number, out: number, bend: number, cross = 0) {
  if (w <= 0) return;
  const [shoulder, elbow, wrist] = armOf(bones, side);
  shoulder.quaternion.slerp(q.setFromEuler(euler.set(pitch, 0, side * out, "ZXY")), w);
  elbow.quaternion.slerp(q.setFromEuler(euler.set(bend, 0, side * cross, "XYZ")), w);
  wrist.quaternion.slerp(q.identity(), w);
}

/** Bring the wrist to a point in the world, with the elbow low and outside, or in front when the arm crosses the chest. */
function bring(bones: T.Bone[], side: number, w: number, target: T.Vector3, across = false) {
  if (w <= 0) return;
  const [shoulder, elbow, wrist, clavicle] = armOf(bones, side);
  // Carry the wrist there from where the walk has it. Turning each joint a
  // share of the way instead can take the long way round.
  shoulder.updateWorldMatrix(false, true);
  other.setFromMatrixPosition(wrist.matrixWorld).lerp(target, w);
  const before = [shoulder.quaternion.clone(), elbow.quaternion.clone(), wrist.quaternion.clone()];
  reachHand(shoulder, elbow, wrist, other, side, 1, true, across);
  if (shrug(clavicle, shoulder, side)) {
    // The collarbone moved the joint: solve once more from where it is now.
    clavicle.updateWorldMatrix(false, true);
    reachHand(shoulder, elbow, wrist, other, side, 1, true, across);
  }
  [shoulder, elbow, wrist].forEach((bone, k) => bone.quaternion.copy(before[k].slerp(bone.quaternion, ease(w * 2.5))));
}

const up = new T.Vector3(0, 1, 0);
const onChest = (bones: T.Bone[], x: number, y: number, z: number) => point.set(x, y, z).applyMatrix4(bones[16].matrixWorld);

/** What a habit asks of the stride before the arms are laid on: turns of the body, and a jump. */
function carriage(habit: Habit, u: number, strong: number, stand: number) {
  const last = LAST[habit],
    w = span(u, last);
  const c = { watch: 0, gaze: 0, nod: 0 };
  if (w <= 0) return c;
  if (forCrowd.has(habit)) {
    c.watch = 0.3 * stand * w;
    c.gaze = 0.62 * stand * w;
    c.nod = 0.2 * w;
  } else if (habit === "pray") c.nod = w * lerp(-0.42, 0.42, ease((u - 1.35) / 0.55));
  else if (habit === "thank") c.nod = w * lerp(-0.12, 0.45, ease((u - 0.5) / 0.7));
  else if (habit === "twist") {
    c.watch = 0.72 * sin(u * 4.6) * w * strong;
    c.gaze = -0.3 * sin(u * 4.6) * w * strong;
  } else if (habit === "roll") {
    c.gaze = 0.62 * sin(u * 3.4) * w * strong;
    c.nod = 0.3 * cos(u * 3.4) * w;
  } else if (habit === "circles") c.nod = 0.08 * w;
  return c;
}

/** Lay a habit over the arms. Returns how far each hand is curled, right then left. */
function gesture(bones: T.Bone[], habit: Habit, u: number, strong: number, stand: number, heading: number, curl: [number, number]) {
  const last = LAST[habit],
    w = span(u, last);
  if (w <= 0) return;
  const weak = -strong,
    h = heading;
  const open = (side: number, to = 0.02) => (curl[side === 1 ? 1 : 0] = lerp(curl[side === 1 ? 1 : 0], to, w));
  const raise = (side: number, v: number, sway: number, lean: number) => {
    swing(bones, side, v, -0.28 - lean, 2.42 + 0.13 * sway, -0.42 + 0.14 * sway);
    const [shoulder, , , clavicle] = armOf(bones, side);
    if (v > 0.05) shrug(clavicle, shoulder, side);
    turnHand(bones, side, v, h, [side * (0.12 + 0.42 * sway), 1, 0.05], [0, 0.1, 1]);
    open(side);
  };
  switch (habit) {
    case "wave":
      raise(strong, w, sin(u * 11), 0);
      break;
    case "greet": {
      const both = span(u - 0.12, last - 0.12);
      raise(strong, w, sin(u * 5.2), 0.1);
      raise(weak, both, sin(u * 5.2 + 0.7), 0.1);
      break;
    }
    case "clap": {
      const beat = abs(sin(u * 9.4)) ** 0.8;
      for (const side of [-1, 1]) {
        // Towards the crowd, not straight ahead.
        bring(bones, side, w, onChest(bones, side * (0.036 + 0.12 * beat) + 0.07 * stand, 0.2, 0.33));
        turnHand(bones, side, w, h + 0.2 * stand, [-side * (0.2 - 0.3 * beat), 0.72, 0.62], [-side, 0, 0]);
        open(side);
      }
      break;
    }
    case "applaud": {
      // Arms up in front, elbows a little out, and the hands meet over the head.
      const beat = abs(sin(u * 7.6)) ** 0.8;
      for (const side of [-1, 1]) {
        swing(bones, side, w, -2.62, -0.33, -0.16, 0.42 * beat - 1.17);
        const [shoulder, , , clavicle] = armOf(bones, side);
        shrug(clavicle, shoulder, side);
        open(side);
      }
      break;
    }
    case "pray": {
      // Palms together with the head bowed, then both hands up to the sky.
      const lift = ease((u - 1.35) / 0.5);
      for (const side of [-1, 1]) {
        const down = w * (1 - lift);
        if (lift < 1) {
          bring(bones, side, w, onChest(bones, side * 0.034, 0.15, 0.24));
          turnHand(bones, side, w, h, [-side * 0.05, 1, 0.2], [-side, 0, 0]);
        }
        const high = w * lift;
        if (high > 0) {
          swing(bones, side, high, -0.62, 2.35, -0.32);
          const [shoulder, , , clavicle] = armOf(bones, side);
          if (!down) shrug(clavicle, shoulder, side);
          turnHand(bones, side, high, h, [side * 0.1, 1, 0.25], [-side * 0.5, 0.4, 0.6]);
        }
        open(side);
      }
      break;
    }
    case "thank":
      // Open palms held up in front of the face, then a hand wiped down it.
      for (const side of [-1, 1]) {
        const close = ease((u - 1.7) / 0.35);
        bring(bones, side, w, onChest(bones, side * lerp(0.115, 0.06, close), lerp(0.2, 0.3, close), lerp(0.3, 0.21, close)));
        turnHand(bones, side, w, h, [-side * 0.12, 0.86, lerp(0.42, 0.02, close)], [0, 0.42, -1]);
        open(side, 0.08);
      }
      break;
    case "across": {
      // One straight arm over the chest, pulled in by the other. Then the other side.
      const swap = u > last / 2,
        a = swap ? weak : strong,
        v = span(swap ? u - last / 2 : u, last / 2, 0.34, 0.34);
      bring(bones, a, v, onChest(bones, -a * 0.38, 0.27, 0.25), true);
      const [, elbow] = armOf(bones, a);
      elbow.updateWorldMatrix(true, false);
      point.setFromMatrixPosition(elbow.matrixWorld);
      local.set(a * 0.05, -0.02, 0.085).applyAxisAngle(up, h);
      bring(bones, -a, v, point.add(local), false);
      turnHand(bones, -a, v, h, [a * 0.9, 0.34, -0.1], [0, 0, -1]);
      open(a, 0.3);
      open(-a, 0.35);
      break;
    }
    case "circles": {
      const turn = 2 * PI * 2 * ease(u / last);
      const v = span(u, last, 0.2, 0.25);
      for (const side of [-1, 1]) {
        swing(bones, side, v, turn, 0.04 + 0.22 * cos(turn), -0.16);
        const [shoulder, , , clavicle] = armOf(bones, side);
        shrug(clavicle, shoulder, side);
        open(side, 0.12);
      }
      break;
    }
    case "twist":
      for (const side of [-1, 1]) {
        bring(bones, side, w, onChest(bones, side * 0.06, 0.2, 0.27));
        turnHand(bones, side, w, h + bones[16].rotation.y, [-side, 0.15, 0.1], [0, -0.7, -0.7]);
        open(side, 0.5);
      }
      break;
    case "badge": {
      const beat = max(0, sin(u * 8.5)) * (1 - ease((u - 1.3) / 0.3));
      bring(bones, strong, w, onChest(bones, 0.08 + strong * 0.075, 0.125, 0.2 + 0.11 * beat), strong < 0);
      turnHand(bones, strong, w, h, [-strong * 0.85, 0.5, 0.12], [0, 0, -1]);
      open(strong, 0.12);
      break;
    }
    case "roll":
      // Shake the arms loose.
      for (const side of [-1, 1]) {
        const shake = sin(u * 21 + side);
        swing(bones, side, w * 0.9, 0.02 + 0.05 * shake, 0.24 + 0.05 * shake, -0.2 - 0.09 * shake);
        open(side, 0.08);
      }
      break;
  }
}

/** Lift the knees on the way through each step, or flick the heels up behind. */
function prance(bones: T.Bone[], phase: number, w: number, heels: boolean) {
  if (w <= 0) return;
  for (const side of [-1, 1]) {
    // The left boot lands at 0 and leaves the ground at about 0.62.
    const u = (phase + (side === 1 ? 0 : 0.5) + 10) % 1;
    const s = clamp((u - 0.62) / 0.36, 0, 1),
      lift = sin(PI * s) ** 2 * w;
    if (!lift) continue;
    const i = side === 1 ? 9 : 3;
    bones[i].quaternion.premultiply(q.setFromAxisAngle(right, heels ? 0.12 * lift : -0.92 * lift));
    bones[i + 1].quaternion.multiply(q.setFromAxisAngle(right, (heels ? 1.15 : 1.02) * lift));
  }
}
const right = new T.Vector3(1, 0, 0),
  ahead = new T.Vector3(0, 0, 1);

// -------------------------------------------------------------- the two scenes

export interface Squad {
  models: T.SkinnedMesh[];
  profiles: Identity[];
  /** How far each player's fingers are curled, right then left. */
  grips: (T.Vector2 | undefined)[];
}

const still: Omit<Stride, "x" | "z" | "yaw" | "phase" | "length" | "time" | "dt" | "reset"> = {
  speed: 0, vx: 0, vz: 0, ax: 0, az: 0, pivot: 0, ready: 0, watch: 0, gaze: 0, nod: 0, tired: 0, acts: [],
};

/** Who walks where in a file: the captain first, then the goalkeeper. */
export function fileOrder(captain: number) {
  const rest = Array.from({ length: 11 }, (_, n) => n).filter((n) => n !== captain);
  return captain > 0 && captain < 11 ? [captain, ...rest] : Array.from({ length: 11 }, (_, n) => n);
}

/** Back row and front row for the picture, each from left to right, as slots of one team. */
export function photoRows(heights: readonly number[]) {
  const outfield = heights.map((h, n) => ({ h, n })).slice(1).sort((a, b) => b.h - a.h || a.n - b.n);
  // The tallest stand in the middle of the back row, and the goalkeeper among them.
  const fan = (list: { n: number }[]) => {
    const row: number[] = [];
    list.forEach(({ n }, k) => (k % 2 ? row.push(n) : row.unshift(n)));
    return row;
  };
  return { back: fan([outfield[0], { n: 0 }, ...outfield.slice(1, 5)]), front: fan(outfield.slice(5).reverse()) };
}

export function beforeKickOff(squad: Squad, motion: Motion | undefined, L: number, W: number, clubs: [number, number], { arch, door }: Exit) {
  const { models, profiles, grips } = squad;
  const walkers: { profile?: Identity; mover?: Mover }[] = models.map(() => ({}));
  let last = -1,
    scene = "",
    line = "";
  let ranks: number[] = [],
    ways: [Habit, Habit][] = [],
    rows: ReturnType<typeof photoRows>[] = [];

  function moverFor(i: number) {
    const w = walkers[i],
      p = profiles[i];
    if (w.profile !== p) {
      w.profile = p;
      w.mover = motion && new Mover(motion, p.scale, p.leg, p.seed, false);
    }
    return w.mover;
  }
  /** Work out the order once for each pair of teams. */
  function assemble(slots: readonly number[], captains: readonly number[]) {
    const key = slots.join() + captains.join();
    if (key === line) return;
    line = key;
    ranks = [];
    ways = [];
    rows = [];
    for (const team of [0, 1]) {
      const order = fileOrder(captains[team] - team * 11);
      const wanted = habits(order.map((n) => slots[team * 11 + n] || team * 11 + n + 1));
      order.forEach((n, rank) => {
        ranks[team * 11 + n] = rank;
        ways[team * 11 + n] = wanted[rank];
      });
      rows.push(photoRows(Array.from({ length: 11 }, (_, n) => profiles[team * 11 + n]?.height ?? 1.8)));
    }
  }
  function show(i: number, curl: readonly [number, number]) {
    const mesh = models[i];
    grips[i]?.set(...curl);
    mesh.boundingSphere!.center.copy(mesh.skeleton.bones[0].position);
  }

  function procession(t: number, dt: number, reset: boolean) {
    for (let i = 0; i < models.length; i++) {
      const mesh = models[i],
        p = profiles[i];
      mesh.visible = !!p;
      if (!p) continue;
      const bones = mesh.skeleton.bones,
        official = i >= 22;
      const side = official ? 0 : i < 11 ? -1 : 1;
      const random = randomStream(p.seed ^ 0x2c1b),
        early = random(),
        strong = random() < 0.74 ? -1 : 1;
      const [first, second] = official ? [] : ways[i];
      // Everybody begins as they come through the arch.
      const start = official ? LEAD + 4.1 - (i > 22 ? 0.4 : 0) : LEAD - GAP * ranks[i] + 0.2 * (random() - 0.5);
      const begins = (-0.35 + 0.8 * early - start) / PACE,
        again = begins + (first ? LAST[first] : 0) + 0.25 + 0.5 * random();
      const distance = (at: number) =>
        start + PACE * at + (first === "jump" ? drift(at - begins) : 0) + (second === "jump" ? drift(at - again) : 0);
      const s = distance(t),
        speed = (distance(t + 0.02) - distance(t - 0.02)) / 0.04;
      const spot = placeOut(s, side, L, W + arch);
      if (official) spot.x += [0, -0.86, 0.86][i - 22];
      const { x, z, yaw } = spot;
      mesh.visible = z < W + door + 0.45;
      if (!mesh.visible) continue;
      // Out of the tunnel, heads turn to the stands.
      const out = ease((s - 0.4) / 1.6),
        seedling = p.offset * 6.3;
      const stand = side || (seedling % 2 > 1 ? 1 : -1);
      let watch = 0.1 * out * sin(t * 0.8 + seedling),
        gaze = 0.5 * out * sin(t * 0.72 + seedling * 1.7),
        nod = 0.1 * out * (0.6 + sin(t * 0.5 + seedling));
      const steps = [[first, begins], [second, again]] as const;
      const acts: Leap[] = [];
      for (const [habit, from] of steps) {
        if (!habit) continue;
        const u = t - from,
          w = span(u, LAST[habit]);
        if (w <= 0) continue;
        const c = carriage(habit, u, strong, stand);
        watch = lerp(watch, c.watch, w);
        gaze = lerp(gaze, c.gaze, w);
        nod = lerp(nod, c.nod, w);
        if (habit === "jump" && motion) {
          const { leap } = motion;
          acts.push({ clip: leap, mirror: strong < 0, at: u + leap.marks.off - 0.62, weight: ease(u / 0.26) * (1 - ease((u - 1.22) / 0.42)), lift: 0, yaw });
        }
      }
      const cycle = 1.36 * p.scale * p.leg * p.stride,
        phase = p.movement.phase + s / cycle;
      const mover = moverFor(i);
      if (mover) {
        mover.stride({ ...still, x, z, yaw, speed, vx: sin(yaw) * speed, vz: cos(yaw) * speed, phase, length: cycle, watch, gaze, nod, acts, time: t + seedling, dt, reset });
        mover.wearBody(bones, 1);
        for (const e of [-1, 1]) mover.wearLeg(bones, e, 1);
        for (const e of [-1, 1]) mover.wearArm(bones, e, 1);
        // The recorded stride keeps the ankles a little high for these boots.
        bones[0].position.y -= (SOLE - soleHeight(0)) * p.scale;
      } else {
        followPath(mesh, p, x, z, yaw, s, speed, false);
        bones[2].rotation.x -= nod;
        bones[2].rotation.y += gaze;
      }
      const curl: [number, number] = [0.2, 0.2];
      for (const [habit, from] of steps) {
        if (!habit) continue;
        const u = t - from;
        if (u <= 0 || u >= LAST[habit]) continue;
        if (habit === "knees") prance(bones, phase, span(u, LAST.knees), early > 0.5);
        bones[0].updateMatrixWorld(true);
        gesture(bones, habit, u, strong, stand, bones[0].rotation.y === 0 ? yaw : yawOf(bones[16]), curl);
      }
      show(i, curl);
    }
  }

  function photo(t: number, dt: number, reset: boolean) {
    for (let i = 22; i < models.length; i++) models[i].visible = false;
    for (const team of [0, 1]) {
      const middle = L / 2 + (team ? 1 : -1) * PHOTO.apart,
        z = W - PHOTO.back;
      const row = (list: number[]) => list.map((n) => team * 11 + n).filter((i) => (models[i].visible = !!profiles[i]));
      const back = row(rows[team].back),
        front = row(rows[team].front);
      // The taller they are, the further back: their arms go behind the others.
      const mean = back.reduce((sum, i) => sum + profiles[i].height, 0) / max(1, back.length);
      const places = back.map(() => 0);
      for (let k = 1; k < back.length; k++) places[k] = places[k - 1] + (breadth(profiles[back[k - 1]]) + breadth(profiles[back[k]])) / 2;
      back.forEach((i, k) => {
        const deep = clamp(0.4 * (profiles[i].height - mean), -0.04, 0.04);
        standing(i, middle + places[k] - places[back.length - 1] / 2, z - deep, t, dt, reset, middle);
        // The two at the ends let the other arm hang, clear of the shorts.
        for (const side of [-1, 1]) if (back[k + side] === undefined) armOf(models[i].skeleton.bones, side)[0].quaternion.premultiply(q.setFromAxisAngle(ahead, side * 0.13));
      });
      back.forEach((i, k) => {
        const curl: [number, number] = [0.24, 0.24];
        for (const side of [-1, 1]) {
          const mate = back[k + side];
          if (mate === undefined) continue;
          // The taller of two lays an arm over the shoulders, the other one low across the back.
          const over = (profiles[i].height - profiles[mate].height || k - (k + side)) > 0;
          embrace(models[i].skeleton.bones, models[mate].skeleton.bones, profiles[mate], side, over ? "over" : "under");
          curl[side === 1 ? 1 : 0] = 0.2;
        }
        show(i, curl);
      });
      const seats = frontRow(front.length, clubs[team]);
      const spots = front.map((i, k) => {
        settle(models[i].skeleton.bones, profiles[i], seats[k], middle + seats[k].x, z + 0.8, towardsLens(seats[k].x), t);
        return { bones: models[i].skeleton.bones, build: profiles[i] };
      });
      front.forEach((i, k) => show(i, restArms(spots[k].bones, profiles[i], seats[k], { [-1]: spots[k - 1], 1: spots[k + 1] })));
    }
  }

  /** On their feet in the back row, in a stance of their own. */
  function standing(i: number, x: number, z: number, t: number, dt: number, reset: boolean, middle: number) {
    const mesh = models[i],
      p = profiles[i];
    mesh.visible = !!p;
    if (!p) return;
    const bones = mesh.skeleton.bones;
    const gaze = atan2(middle - x, PHOTO.back + 1.2) + 0.03 * sin(t + p.offset * 6),
      mover = moverFor(i);
    if (mover) {
      mover.stride({ ...still, x, z, yaw: 0, phase: 0, length: 1.36, gaze, nod: 0.03, time: t + p.offset * 9, dt, reset });
      mover.wearBody(bones, 1);
      for (const e of [-1, 1]) mover.wearLeg(bones, e, 1);
      for (const e of [-1, 1]) mover.wearArm(bones, e, 1);
    } else followPath(mesh, p, x, z, 0, 0, 0, false);
    // Chests square and eyes on the camera.
    for (const j of [1, 16, 17, 2]) bones[j].quaternion.slerp(q.identity(), 0.72);
    bones[17].rotation.y += 0.4 * gaze;
    bones[2].rotation.y += 0.5 * gaze;
    standTall(bones, p);
  }

  /** Draw the scene at `t` seconds into the walk-out. */
  return function draw(part: "procession" | "photo", t: number, slots: readonly number[], captains: readonly number[]) {
    assemble(slots, captains);
    const dt = t - last,
      reset = part !== scene || dt < 0 || dt > 0.3;
    scene = part;
    last = t;
    if (part === "procession") procession(t, reset ? 0 : dt, reset);
    else photo(t - WALKOUT_PROCESSION_END, reset ? 0 : dt, reset);
  };
}

function yawOf(bone: T.Bone) {
  const e = bone.matrixWorld.elements;
  return atan2(e[8], e[10]);
}
