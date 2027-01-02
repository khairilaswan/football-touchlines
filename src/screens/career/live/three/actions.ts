import * as T from "three";
import type { MatchMove } from "../../../../types";
import type { MatchFrame } from "../matchFrame";
import { isBallImpact, isDive, moveFrame } from "../tracking";
import { extendHeader, headOf, hipsAt, Pose, type Clip, type Motion } from "./capture";
import { isControl, stopReach, touchIntensity } from "./dribble";
import { contactPoint } from "./ik";
import { crossing, keeperTouch, precedingDive } from "./keeper";
import { controlTravel } from "./kicks";
import { ease } from "./motion";
import { tackleStep, tackleStyle, type TackleStep } from "./tackles";

// Whole-body actions: what a player does with a header, a challenge or a
// fall. The match records the instant and the place of each contact. A plan
// picks a take, times it so its own contact falls on that instant, and works
// out how far the body has to stray from the recorded track to be there.

const { clamp } = T.MathUtils;
const { sin, cos, PI } = Math;
const wrap = (a: number) => Math.atan2(sin(a), cos(a));
const GRAVITY = 9.81;

/** What a player is doing at one moment, over and above running about. */
export interface Act {
  clip: Clip;
  mirror: boolean;
  /** Seconds into the take. */
  at: number;
  weight: number;
  /** Metres to raise the body, or to sink the hips when below nought. */
  lift: number;
  /** Which way the take faces, in the world. */
  yaw: number;
  /** A second take running in step with the first, and how much of it to use. */
  also?: Clip;
  blend?: number;
  /** The plan already moves the body along the take's own path. */
  placed?: boolean;
  /** Turn of the chest against the hips. */
  twist?: number;
  /** Bring one boot onto the ball. */
  guide?: Guide;
  /** Pelvis height in clip space and extension through an aerial challenge. */
  flight?: { height: number; reach: number };
  tackle?: TackleStep;
  /** Bottom arm, flight and weight on the palm during a diving save. */
  dive?: { side: number; stretch: number; brace: number; tuck: number; support: number; height?: number };
}

export interface Guide {
  /** 1 the left boot, -1 the right. */
  side: number;
  /** The ball, and how far the take's own swing misses it. */
  x: number;
  z: number;
  dx: number;
  dy: number;
  dz: number;
  /** Swing along the line the ball leaves on, where the hips face another way. */
  angle: number;
  weight: number;
}

/** One boot on the ball between strides, as when dribbling. */
export interface Reach {
  weight: number;
  /** The ball. */
  x: number;
  y: number;
  z: number;
  /** Where it sits against the boot, from the ankle: towards the other foot, up, ahead. */
  inside: number;
  up: number;
  ahead: number;
  /** How far the toes turn out. */
  open: number;
  /** Downward angle of the boot on a running touch. */
  pitch: number;
  share: number;
}

const newReach = (): Reach => ({ share: 0, weight: 0, x: 0, y: 0, z: 0, inside: 0, up: 0, ahead: 0, open: 0, pitch: 0 });
const blank = newReach();
/** inside, up, ahead, open */
const SPOTS: Record<string, readonly [number, number, number, number]> = {
  inside: [0.15, -0.03, 0.085, 0.62],
  outside: [-0.14, -0.03, 0.115, -0.4],
  sole: [0, -0.2, 0.1, 0.1],
  instep: [0.02, -0.03, 0.29, -0.05],
};

export interface Plan {
  move: MatchMove;
  /** The moment of contact, in seconds of match time. */
  time: number;
  /** When the take starts and stops mattering, against that moment. */
  from: number;
  to: number;
  yaw: number;
  /** How far the body is from the recorded track, at a time against contact. */
  offset(age: number, out: { x: number; z: number }): void;
  /** How much the player turns to face the action, at a time against contact. */
  face(age: number): number;
  act(age: number): Act;
}

interface Body {
  scale: number;
  leg: number;
  seed: number;
  /** The stronger foot: 1 left, -1 right. */
  preferred: number;
}

const head = new T.Vector3(),
  ball = new T.Vector3(),
  before = new T.Vector3(),
  after = new T.Vector3(),
  place = new T.Vector3(),
  other = new T.Vector3();
const pose = new Pose();

/** Follow the track, slow down to a rest on the grass, and catch up again after rising.
 * `own`: how the take itself carries the body on from there. */
function settle(
  f: MatchFrame, slot: number, time: number, dx: number, dz: number, early: number, down: number, up: number,
  own?: (age: number) => { x: number; z: number },
) {
  const now = new T.Vector3(),
    rest = new T.Vector3();
  const slide = 0.3;
  return (age: number, out: { x: number; z: number }) => {
    const rise = ease((age + early) / early);
    out.x = dx * rise;
    out.z = dz * rise;
    if (own && age > 0) {
      const step = own(age);
      out.x += step.x;
      out.z += step.z;
    }
    if (age > down) {
      // The track runs on without the body: hold the body where it came to rest.
      const held = down + slide * (1 - Math.exp(-(age - down) / slide));
      const at = Math.min(age, up + 2.6);
      if (f.placeAt(slot, (time + held) * f.fps, rest) && f.placeAt(slot, (time + at) * f.fps, now)) {
        out.x += rest.x - now.x;
        out.z += rest.z - now.z;
      }
      const home = 1 - ease((age - up) / 2.6);
      out.x *= home;
      out.z *= home;
    }
  };
}

/** Stray from the track in time for the contact, land, and drift back to it. */
export function stray(age: number, back: number) {
  const early = 0.95,
    late = 0.3,
    over = 0.09;
  if (age <= -early || age >= back) return 0;
  // Two cubic pieces that meet at the contact with the same speed.
  const speed = 0.55;
  if (age < 0) {
    const u = 1 + age / early;
    return u * u * (3 - 2 * u) + u * u * (u - 1) * speed * early;
  }
  if (age < late) {
    const u = age / late;
    const u2 = u * u,
      u3 = u2 * u;
    return 2 * u3 - 3 * u2 + 1 + (u3 - 2 * u2 + u) * speed * late + (3 * u2 - 2 * u3) * (1 + over);
  }
  return (1 + over) * (1 - ease((age - late) / (back - late)));
}

/** The direction the ball was sent off in by a touch, and how hard. */
function push(f: MatchFrame, time: number) {
  const at = (t: number, out: T.Vector3) => f.placeAt(-1, (time + t) * f.fps, out);
  at(-0.14, before);
  at(-0.02, after);
  const inX = (after.x - before.x) / 0.12,
    inZ = (after.z - before.z) / 0.12;
  at(0.03, before);
  at(0.15, after);
  const x = (after.x - before.x) / 0.12 - inX,
    z = (after.z - before.z) / 0.12 - inZ;
  const force = Math.hypot(x, z);
  return force > 2.5 ? Math.atan2(x, z) : Math.hypot(inX, inZ) > 1 ? Math.atan2(-inX, -inZ) : undefined;
}

function nextTouch(f: MatchFrame, slot: number, time: number, within: number) {
  const next = f
    .movesFrom((time + 0.05) * f.fps, (time + within) * f.fps)
    .find((m) => m.slot === slot && !isBallImpact(m) && (m.contact || m.kind === "tackle" || m.kind === "contact"));
  return next ? moveFrame(next, f.fps) / f.fps - time : within;
}

/** Meet a ball in the air with the forehead. */
function heading(motion: Motion, f: MatchFrame, move: MatchMove, body: Body, residue: { x: number; z: number }): Plan | undefined {
  const time = moveFrame(move, f.fps) / f.fps;
  if (!f.placeAt(move.slot, time * f.fps, place)) return;
  const winner = move.kind !== "jump";
  // Planning the other player's header also uses the shared place vector.
  const trackX = place.x, trackZ = place.z;
  const run = f.motionAt(move.slot, time * f.fps - 0.35 * f.fps);
  const facing = run ? (run.speed > 1.2 ? Math.atan2(run.vx, run.vy) : PI / 2 - run.angle) : 0;
  let yaw = facing,
    lift = 0,
    x = trackX + residue.x,
    z = trackZ + residue.z;
  let clip = motion.headStand;
  let pace = run?.speed ?? 0;
  const mirror = !!((body.seed ^ move.frame) & 1);
  if (winner) {
    contactPoint(f, move, ball);
    const sent = push(f, time);
    // The forehead pushes the ball the way it leaves. The neck does the rest.
    yaw = sent === undefined ? Math.atan2(ball.x - place.x, ball.z - place.z) : sent;
    yaw = facing + clamp(wrap(yaw - facing), -2.5, 2.5);
    pace += Math.hypot(ball.x - x, ball.z - z) * 0.9;
    // Meet it with the brow, or the top of the head when it is as high as they can get.
    const meet = (c: Clip, rise: number) => {
      pose.read(c, c.marks.hit);
      if (c.marks.off !== undefined) extendHeader(pose, c === motion.headRun, 1);
      headOf(pose, body.leg, head).multiplyScalar(body.scale);
      const need = (angle: number) => ball.y - sin(angle) * REACH - head.y;
      let angle = 0.55;
      while (angle < 1.2 && need(angle) + rise > 0.62) angle += 0.05;
      const out = REACH * cos(angle),
        aside = mirror ? -head.x : head.x;
      x = ball.x - sin(yaw) * (out + head.z) - cos(yaw) * aside;
      z = ball.z - cos(yaw) * (out + head.z) + sin(yaw) * aside;
      return need(angle);
    };
    if (ball.y < 1.28 * body.scale && pace > 2.6 && winner && nextTouch(f, move.slot, time, 3) > 2.4) return plunging(motion, f, move, body, time, facing, sent ?? yaw, x, z);
    lift = meet(clip, 0);
    // On a low ball a short pop off the toes keeps the legs under the
    // player. Squeezing the full aerial tuck into that time whips the feet.
    if (lift > 0.21 * body.scale) {
      clip = pace > 2.3 ? motion.headRun : motion.headTwo;
      lift = meet(clip, clip.marks.rise * body.scale * body.leg);
    }
  } else {
    const won = f.movesFrom((time - 0.25) * f.fps, (time + 0.25) * f.fps).find((m) => m.kind === "header" && m.slot === move.opponent);
    if (!won) return;
    const rival = heading(motion, f, won, body, { x: 0, z: 0 });
    if (!rival || !f.placeAt(won.slot, time * f.fps, other)) return;
    // Beside the winner, close enough to lean on them.
    rival.offset(0, gone);
    const ox = other.x + gone.x,
      oz = other.z + gone.z;
    const apart = Math.hypot(x - ox, z - oz);
    const a = apart > 0.12 ? Math.atan2(x - ox, z - oz) : rival.yaw + PI * 0.7;
    const gap = clamp(apart, 0.5, 0.72);
    x = ox + sin(a) * gap;
    z = oz + cos(a) * gap;
    contactPoint(f, won, ball);
    yaw = Math.atan2(ball.x - x, ball.z - z);
    clip = motion.leap;
    lift = clamp(((move.jump ?? 20) / 100) * 0.95, 0.12, 0.6) - clip.marks.rise * body.scale * body.leg;
  }
  const { hit, off = hit - 0.16, land = hit + 0.16 } = clip.marks;
  const jumping = clip !== motion.headStand || lift > 0.035;
  // Solve one parabola through the measured contact. The take already
  // contains a jump, and its landing hip height differs from takeoff.
  const metres = body.scale * body.leg;
  const peak = pose.read(clip, hit).hips[1] + lift / metres;
  const flightTime = (at: number) => Math.sqrt(2 * Math.max(0.025, (peak - pose.read(clip, at).hips[1]) * metres) / GRAVITY);
  const rise = jumping ? flightTime(off) : 0;
  const fall = jumping ? flightTime(land) : 0;
  const wind = jumping ? 0.36 : 0.42;
  const back = Math.max(0.7, nextTouch(f, move.slot, time, 2));
  const dx = x - trackX - residue.x, dz = z - trackZ - residue.z;
  // The track can stop or change direction on the contact tick. Carry
  // momentum through it until a foot can change the direction on grass.
  const start = (time - rise) * f.fps, end = (time + fall) * f.fps;
  const travel = jumping && f.motionAt(move.slot, start) && f.motionAt(move.slot, end)
    && f.placeAt(move.slot, start, before) && f.placeAt(move.slot, end, after);
  const vx = travel ? (after.x - before.x) / (rise + fall) : 0;
  const vz = travel ? (after.z - before.z) / (rise + fall) : 0;
  return {
    move,
    time,
    from: -rise - wind,
    to: jumping ? fall + 0.62 : 0.75,
    yaw,
    offset(age, out) {
      const s = stray(age, back);
      out.x = dx * s;
      out.z = dz * s;
      if (!travel || age <= -0.95 || age >= back) return;
      // Let the last step and the landing absorb the change in speed,
      // then shed the remaining offset over the recovery strides.
      const edge = clamp(age, -rise, fall);
      const beyond = Math.abs(age - edge);
      const at = edge + Math.sign(age) * 0.075 * (1 - Math.exp(-beyond / 0.075));
      const blend = 1 - ease(beyond / (age < 0 ? 0.95 - rise : back - fall));
      if (!f.placeAt(move.slot, (time + at) * f.fps, place)) return;
      out.x += (trackX + vx * at - place.x) * blend;
      out.z += (trackZ + vz * at - place.z) * blend;
    },
    face: (age) => ease((age + 1.0) / 0.55) * (1 - ease((age - 0.3) / 0.5)),
    act(age) {
      let at = hit + age,
        up = 0;
      let flight;
      if (jumping) {
        if (age < -rise) at = off + age + rise;
        else if (age > fall) at = land + age - fall;
        else {
          const duration = age < 0 ? rise : fall;
          const span = age < 0 ? hit - off : land - hit;
          const u = Math.abs(age) / duration;
          // Stretch the approach, keeping the nod itself close to real time.
          const rate = span / duration;
          at = hit + age * (rate + (1 - rate) * (1 - u) ** 2);
          flight = { height: peak - 0.5 * GRAVITY * age * age / metres, reach: clip === motion.headStand ? 0 : 1 - ease(u) };
        }
      } else up = lift * ease(1 + age / 0.4) * (1 - ease((age - 0.1) / 0.45));
      const weight = ease((age + rise + wind) / 0.2) * (1 - ease((age - fall - 0.16) / (jumping ? 0.42 : 0.5)));
      return { clip, mirror, at, weight, lift: up, yaw, flight };
    },
  };
}

/** Throw the whole body at a ball too low to head standing up. */
function plunging(motion: Motion, f: MatchFrame, move: MatchMove, body: Body, time: number, facing: number, sent: number, x: number, z: number): Plan {
  const clip = motion.plunge;
  const { hit, down, up } = clip.marks;
  const yaw = facing + clamp(wrap(sent - facing), -0.8, 0.8);
  const mirror = !!((body.seed ^ move.frame) & 1);
  headOf(pose.read(clip, hit), body.leg, head).multiplyScalar(body.scale);
  const hx = mirror ? -head.x : head.x,
    hz = head.z + REACH * cos(0.15);
  const dx = ball.x - (cos(yaw) * hx + sin(yaw) * hz) - x,
    dz = ball.z - (cos(yaw) * hz - sin(yaw) * hx) - z;
  const lift = clamp(ball.y - sin(0.15) * REACH - head.y, -0.4, 0.4);
  return {
    move, time, yaw,
    from: -hit,
    to: clip.frames / clip.fps - hit,
    offset: settle(f, move.slot, time, dx, dz, 0.6, down - hit, up - hit),
    face: (age) => ease((age + 0.75) / 0.4) * (1 - ease((age - up + hit) / 0.6)),
    act: (age) => ({
      clip, mirror, yaw, at: hit + age,
      lift: lift * ease(1 + age / 0.26) * (1 - ease(age / 0.3)),
      weight: ease((age + hit) / 0.16) * (1 - ease((age - up + hit) / 0.45)),
    }),
  };
}

/** Bring down a ball in the air: on the chest, the thigh or a raised boot. */
function taking(motion: Motion, f: MatchFrame, move: MatchMove, body: Body, residue: { x: number; z: number }): Plan | undefined {
  // Keepers use their hands. A ball that flies on was only in the way: the
  // body still gets in front of it, but without the time to cushion it.
  if (!move.contact || move.slot % 11 === 0) return;
  const time = moveFrame(move, f.fps) / f.fps;
  if (!f.placeAt(move.slot, time * f.fps, place)) return;
  contactPoint(f, move, ball);
  const { scale } = body;
  const height = ball.y / scale;
  if (height < 0.34) return stepping(motion, f, move, body, residue, time);
  if (height > 1.54) return heading(motion, f, move, body, residue);
  const clip = motion[height > 1.18 ? "chest" : height > 0.8 ? "thigh" : "cushion"];
  const x0 = place.x + residue.x,
    z0 = place.z + residue.z;
  f.placeAt(-1, (time - 0.14) * f.fps, before);
  const bearing = Math.atan2(before.x - ball.x, before.z - ball.z);
  const run = speedAt(f, move.slot, time - 0.3) ?? speedAt(f, move.slot, time);
  const facing = run && run.speed > 1.4 ? Math.atan2(run.vx, run.vy) : bearing;
  const yaw = facing + clamp(wrap(bearing - facing), -1.25, 1.25);
  const toLeft = (ball.x - x0) * cos(yaw) - (ball.z - z0) * sin(yaw);
  const mirror = move.left ?? (Math.abs(toLeft) > 0.1 ? toLeft > 0 : body.preferred > 0);
  const { marks } = clip;
  const { hit } = marks;
  const mx = (mirror ? -1 : 1) * marks.x * scale,
    mz = marks.z * scale;
  let dx = ball.x - (cos(yaw) * mx + sin(yaw) * mz) - x0,
    dz = ball.z - (cos(yaw) * mz - sin(yaw) * mx) - z0;
  const short = Math.min(1, 0.95 / Math.max(0.01, Math.hypot(dx, dz)));
  dx *= short;
  dz *= short;
  const miss = ball.y - marks.y * scale;
  const boot = clip === motion.cushion;
  const lift = boot ? 0 : clamp(miss, -0.24, 0.16);
  const back = clamp(nextTouch(f, move.slot, time + 0.1, 0.8) + 0.1, 0.35, 0.8);
  const { x, z } = ball;
  return {
    move, time, yaw,
    from: -hit,
    to: 0.55,
    offset(age, o) {
      const w = age < 0 ? ease(1 + age / 0.6) : 1 - ease((age - 0.04) / back);
      o.x = dx * w;
      o.z = dz * w;
    },
    face: (age) => ease((age + 0.8) / 0.45) * (1 - ease((age - 0.1) / 0.4)),
    act(age) {
      const near = age < 0 ? ease(1 + age / 0.2) : 1 - ease(age / 0.22);
      return {
        clip, mirror, yaw, at: hit + age,
        lift: lift * (age < 0 ? ease(1 + age / 0.24) : 1 - ease(age / 0.26)),
        weight: ease((age + hit) / 0.2) * (1 - ease((age - 0.1) / 0.34)),
        guide: boot ? { side: mirror ? 1 : -1, x, z, dx: 0, dy: miss, dz: 0, angle: 0, weight: near } : undefined,
      };
    },
  };
}

/** Step across to a ball on the ground that is wider than a boot can reach. */
function stepping(motion: Motion, f: MatchFrame, move: MatchMove, body: Body, residue: { x: number; z: number }, time: number): Plan | undefined {
  const run = speedAt(f, move.slot, time);
  if (!run) return;
  const yaw = run.speed > 0.8 ? Math.atan2(run.vx, run.vy) : PI / 2 - run.angle;
  const bx = ball.x - place.x - residue.x,
    bz = ball.z - place.z - residue.z;
  // A leg reaches further ahead than out to the side.
  const ahead = bx * sin(yaw) + bz * cos(yaw),
    left = bx * cos(yaw) - bz * sin(yaw);
  const onward = ahead - clamp(ahead, -0.12 * body.scale, 0.46 * body.scale),
    over = left - clamp(left, -0.3 * body.scale, 0.3 * body.scale);
  const far = Math.hypot(onward, over);
  if (far <= 0.02) return;
  const w = Math.min(0.75, far) / far;
  const x = (onward * sin(yaw) + over * cos(yaw)) * w,
    z = (onward * cos(yaw) - over * sin(yaw)) * w;
  const back = clamp(nextTouch(f, move.slot, time, 0.9), 0.3, 0.7);
  return {
    move, time, yaw: 0,
    from: Infinity,
    to: 0,
    offset(age, o) {
      const s = age < 0 ? ease(1 + age / 0.55) : 1 - ease(age / back);
      o.x = x * s;
      o.z = z * s;
    },
    face: () => 0,
    act: () => ({ clip: motion.stand, mirror: false, at: 0, weight: 0, lift: 0, yaw: 0 }),
  };
}

const speedAt = (f: MatchFrame, slot: number, time: number) => f.motionAt(slot, time * f.fps);

/** Keep a tackler off the player they have just brought down. */
function beside(f: MatchFrame, slot: number, foul: MatchMove, time: number) {
  const at = moveFrame(foul, f.fps) / f.fps;
  const run = speedAt(f, foul.slot, at - 0.1) ?? speedAt(f, foul.slot, at);
  const lying = new T.Vector3(),
    now = new T.Vector3();
  if (!run || !f.placeAt(foul.slot, (at + 0.55) * f.fps, lying) || !f.placeAt(slot, (time + 0.5) * f.fps, now)) return;
  const yaw = run.speed > 0.8 ? Math.atan2(run.vx, run.vy) : PI / 2 - run.angle;
  const ax = sin(yaw),
    az = cos(yaw);
  const across = (now.x - lying.x) * az - (now.z - lying.z) * ax;
  const side = Math.sign(across) || 1;
  return (age: number, out: { x: number; z: number }) => {
    const w = ease((age - 0.05) / 0.5) * (1 - ease((age - 2.6) / 1.2));
    if (w <= 0 || !f.placeAt(slot, (time + age) * f.fps, now)) return;
    const x = now.x + out.x - lying.x,
      z = now.z + out.z - lying.z;
    const along = Math.abs(x * ax + z * az);
    const gap = Math.max(0, 0.72 - (x * az - z * ax) * side) * (1 - ease((along - 0.95) / 0.5)) * w * side;
    out.x += gap * az;
    out.z -= gap * ax;
  };
}

/** Win the ball, or try to: slide in, stretch a toe at it, or block it square on. */
function challenge(motion: Motion, f: MatchFrame, move: MatchMove, body: Body, residue: { x: number; z: number }): Plan | undefined {
  const time = moveFrame(move, f.fps) / f.fps;
  if (!f.placeAt(move.slot, time * f.fps, place) || !f.placeAt(-1, time * f.fps, ball)) return;
  const before = speedAt(f, move.slot, time - 0.3) ?? speedAt(f, move.slot, time);
  if (!before) return;
  const after = speedAt(f, move.slot, time + 1)?.speed ?? before.speed;
  const next = nextTouch(f, move.slot, time, 3);
  const foul = f.movesFrom((time - 0.3) * f.fps, (time + 0.5) * f.fps).find((m) => m.kind === "contact" && m.opponent === move.slot);
  const aside = foul && beside(f, move.slot, foul, time);
  const x = place.x + residue.x,
    z = place.z + residue.z;
  const far = Math.hypot(ball.x - x, ball.z - z);
  const travel = before.speed > 1 ? Math.atan2(before.vx, before.vy) : PI / 2 - before.angle;
  const across = (ball.x - x) * cos(travel) - (ball.z - z) * sin(travel);
  const ahead = (ball.x - x) * sin(travel) + (ball.z - z) * cos(travel);
  // Do not slide into a ball already behind the hips, or leave a player
  // on the grass while the track is sprinting away or playing the ball.
  const slide = before.speed > 3.8 && next > 2.1 && after < 2.9 && far > 0.79 && ahead > 0.42 && ball.y < 0.22;
  const kind = tackleStyle(across, far, before.speed, next, slide);
  const clip = slide ? motion.slide : kind === "poke" || kind === "lunge" ? motion.poke : motion.block;
  const { hit } = clip.marks;
  const side = move.left !== undefined ? (move.left ? 1 : -1) : Math.abs(across) > 0.09 ? Math.sign(across) : body.preferred;
  const mirror = side > 0;
  const step = tackleStep(kind, 0);
  const reach = body.scale * (0.35 + 0.65 * body.leg);
  const rx = side * step.x * reach, rz = step.z * reach;
  const bearing = Math.atan2(ball.x - x, ball.z - z) - Math.atan2(rx, rz);
  const yaw = travel + clamp(wrap(bearing - travel), -1.25, 1.25) * ease(far / 0.35);
  let dx = ball.x - (cos(yaw) * rx + sin(yaw) * rz) - x,
    dz = ball.z - (cos(yaw) * rz - sin(yaw) * rx) - z;
  // An attempt can miss. Limit the adjustment on a stretch, especially
  // across the runner, instead of dragging the hips through the opponent.
  if (move.opponent !== undefined && f.placeAt(move.opponent, time * f.fps, other)) {
    const ox = x - other.x, oz = z - other.z;
    const gap = Math.hypot(ox, oz);
    if (gap > 0.01) {
      // Keep the approach on its original side of the runner's hips.
      const room = Math.max(0, 0.54 - gap - (ox * dx + oz * dz) / gap);
      dx += room * ox / gap;
      dz += room * oz / gap;
    }
  }
  const most = slide ? 0.48 : 0.33;
  const short = Math.min(1, most / Math.max(0.01, Math.hypot(dx, dz)));
  dx *= short;
  dz *= short;
  const length = clip.frames / clip.fps;
  const base = { move, time, yaw, from: -hit, face: (age: number) => ease((age + 0.7) / 0.4) * (1 - ease((age - 0.2) / 0.5)) };
  if (slide) {
    const up = clip.marks.up - hit;
    const rest = settle(f, move.slot, time, dx, dz, 0.7, 0.32, up - 0.35);
    return {
      ...base,
      to: length - hit,
      offset(age, o) {
        rest(age, o);
        aside?.(age, o);
      },
      face: (age) => ease((age + 0.7) / 0.4) * (1 - ease((age - up) / 0.6)),
      act: (age) => ({ clip, mirror, at: hit + age, yaw, tackle: tackleStep(kind, age), lift: 0, weight: ease((age + hit) / 0.18) * (1 - ease((age - up + 0.05) / 0.36)) }),
    };
  }
  // A tackler who comes away with the ball gets straight back into stride.
  const quick = next < 0.6;
  const until = quick ? Math.min(0.08, next * 0.25) : 0.24;
  const back = clamp(next, 0.45, 1.3);
  return {
    ...base,
    to: length - hit,
    offset(age, out) {
      const s = age < 0 ? ease((age + 0.6) / 0.6) : 1 - ease((age - 0.05) / back);
      out.x = dx * s;
      out.z = dz * s;
      aside?.(age, out);
    },
    act: (age) => ({
      clip, mirror, at: hit + age, yaw, lift: 0, tackle: tackleStep(kind, age),
      weight: ease((age + hit) / 0.2) * (1 - ease((age - until) / (quick ? clamp(next - until, 0.13, 0.24) : 0.34))),
    }),
  };
}

/** Pass, cross, clear or shoot. The swing grows with the pace on the ball. */
function kicking(motion: Motion, f: MatchFrame, move: MatchMove, body: Body, residue: { x: number; z: number }): Plan | undefined {
  if (move.left === undefined || !move.contact || move.surface === "heel" || move.surface === "sole") return;
  const time = moveFrame(move, f.fps) / f.fps;
  if (!f.placeAt(move.slot, time * f.fps, place)) return;
  contactPoint(f, move, ball);
  const power = move.speed ?? 12;
  const high = ball.y > 0.5;
  const swing = clamp((power - 11) / (move.surface === "inside" ? 16 : 9), 0, move.surface === "inside" && move.kind !== "shot" ? 0.6 : 1);
  const clip = motion[high ? "volley" : "pass"];
  const also = high ? undefined : motion.shot;
  const mark = (k: string) => (also ? clip.marks[k] + (also.marks[k] - clip.marks[k]) * swing : clip.marks[k]);
  const side = move.left ? 1 : -1;
  const mirror = move.left;
  const sent = PI / 2 - ((move.direction ?? 0) / 128 + Number(f.flip)) * PI;
  const run = speedAt(f, move.slot, time - 0.35) ?? speedAt(f, move.slot, time);
  const facing = !run ? sent : run.speed > 1.4 ? Math.atan2(run.vx, run.vy) : Math.atan2(ball.x - place.x, ball.z - place.z);
  // A pass across the body leaves the hips behind; one to the other side needs them round.
  const off = wrap(sent - facing);
  const across = off * side < 0;
  const lag = Math.sign(off) * Math.min(Math.abs(off), across ? 0.7 - 0.35 * swing : 0.34 - 0.2 * swing);
  const yaw = sent - lag;
  const twist = -Math.sign(off) * Math.min(Math.max(0, Math.abs(off) - Math.abs(lag)) * 0.35, 0.35);
  const { scale } = body;
  const mx = (mirror ? -1 : 1) * mark("x") * scale,
    mz = mark("z") * scale;
  const wantX = ball.x - (cos(yaw) * mx + sin(yaw) * mz),
    wantZ = ball.z - (cos(yaw) * mz - sin(yaw) * mx);
  let dx = wantX - place.x - residue.x,
    dz = wantZ - place.z - residue.z;
  const most = 0.6;
  const short = Math.min(1, most / Math.max(0.01, Math.hypot(dx, dz)));
  const missX = dx * (1 - short),
    missZ = dz * (1 - short);
  dx *= short;
  dz *= short;
  const last = f
    .movesFrom((time - 0.6) * f.fps, (time - 0.02) * f.fps)
    .filter((m) => m.slot === move.slot && m.contact && !isBallImpact(m))
    .pop();
  const since = last ? time - moveFrame(last, f.fps) / f.fps : 1;
  const next = nextTouch(f, move.slot, time, 1.2);
  const { hit } = clip.marks;
  const wind = clamp(since - 0.02, 0.14, 0.36);
  const lead = clamp(since, 0.2, 0.55);
  const after = 0.12 + 0.1 * swing;
  const back = clamp(next, 0.4, 0.75);
  const x = ball.x,
    y = ball.y,
    z = ball.z;
  return {
    move, time, yaw,
    from: -wind,
    to: 0.62,
    offset(age, o) {
      const w = age < 0 ? ease(1 + age / lead) : 1 - ease(age / back);
      o.x = dx * w;
      o.z = dz * w;
    },
    face: (age) => ease((age + 0.75) / 0.5) * (1 - ease((age - 0.12) / 0.4)),
    act(age) {
      const near = age < 0 ? ease(1 + age / 0.17) : 1 - ease(age / 0.2);
      return {
        clip, also, blend: swing, mirror, at: hit + age, yaw, lift: 0, twist,
        weight: ease((age + wind) / Math.min(0.16, wind * 0.8)) * (1 - ease((age - after) / 0.32)),
        guide: { side, x, z, dx: missX, dy: y - mark("y") * scale, dz: missZ, angle: lag, weight: near },
      };
    },
  };
}

/** Brought down by a foul: over the shoulder, flat on the front, or bundled over sideways. */
function fall(motion: Motion, f: MatchFrame, move: MatchMove, body: Body, residue: { x: number; z: number }): Plan | undefined {
  const time = moveFrame(move, f.fps) / f.fps;
  const run = speedAt(f, move.slot, time - 0.1) ?? speedAt(f, move.slot, time);
  if (!run || !f.placeAt(move.slot, time * f.fps, place)) return;
  const luck = (Math.imul(body.seed ^ (move.frame * 5779), 0x9e3779b1) >>> 0) / 2 ** 32;
  const clip = run.speed > 3 ? (luck < 0.4 ? motion.tumble : luck < 0.85 ? motion.trip : motion.knock) : luck < 0.8 ? motion.knock : motion.trip;
  const { hit, down, up } = clip.marks;
  const yaw = run.speed > 0.8 ? Math.atan2(run.vx, run.vy) : PI / 2 - run.angle;
  // Fall away from whoever did it.
  let mirror = luck * 8 - Math.floor(luck * 8) < 0.5;
  if (move.opponent !== undefined && f.placeAt(move.opponent, time * f.fps, other)) {
    const side = (other.x - place.x) * cos(yaw) - (other.z - place.z) * sin(yaw);
    if (Math.abs(side) > 0.12) mirror = side > 0;
  }
  const length = clip.frames / clip.fps;
  const early = Math.min(hit, 0.22);
  // Preserve the impact, roll and slide. Shorten only the long pause and
  // recovery in the grounded takes, especially if play is running on.
  const ground = down - hit;
  const roll = ground + 0.18;
  const pace = up - down > 2 ? 1.26 + 0.22 * ease(run.speed / 5) : 1;
  const rise = roll + (up - hit - roll) / pace;
  const release = Math.min(0.55, (length - up) / pace);
  const at = (age: number) => hit + age + Math.max(0, age - roll) * (pace - 1);
  const p = new T.Vector3();
  const own = (age: number) => {
    hipsAt(clip, at(age), p).multiplyScalar(body.scale);
    const x = mirror ? -p.x : p.x;
    return p.set(cos(yaw) * x + sin(yaw) * p.z, 0, cos(yaw) * p.z - sin(yaw) * x);
  };
  return {
    move,
    time,
    from: -early,
    to: rise + release,
    yaw,
    offset: settle(f, move.slot, time, -residue.x, -residue.z, 0.3, ground, rise, own),
    face: (age) => ease((age + 0.2) / 0.2) * (1 - ease((age - rise) / 0.8)),
    act: (age) => ({ clip, mirror, at: at(age), yaw, lift: 0, placed: true, weight: ease((age + early) / 0.2) * (1 - ease((age - rise) / release)) }),
  };
}
const gone = { x: 0, z: 0 };

const DIVES = ["dive0", "dive1", "dive2"] as const;
/** Hands and hips of a dive that meets the ball at this height, at full stretch. */
function stretch(motion: Motion, height: number, scale: number) {
  const [low, mid, high] = DIVES.map((name) => motion[name]);
  const h = height / scale;
  const [a, b] = h < mid.marks.y ? [low, mid] : [mid, high];
  const u = clamp((h - a.marks.y) / (b.marks.y - a.marks.y), 0, 1);
  const at = (k: string) => a.marks[k] + (b.marks[k] - a.marks[k]) * u;
  return { a, b, u, at };
}

/** A keeper's save: a dive timed so the gloves reach the ball on the instant
 * the match recorded, or a claim, a gather or a big spread for the rest. */
function saving(motion: Motion, f: MatchFrame, move: MatchMove, body: Body, residue: { x: number; z: number }): Plan | undefined {
  const start = moveFrame(move, f.fps) / f.fps;
  const slot = move.slot;
  const touch = move.kind === "keeper_touch" ? move : keeperTouch(f, move);
  if (move.kind === "keeper_touch") {
    // The dive or the spread that led to this touch already has it covered.
    const led = precedingDive(f, move);
    if (led && (isDive(led) || led.save === "spread")) return;
  } else if (!isDive(move) && move.save !== "spread") return;
  if (!f.placeAt(slot, start * f.fps, place)) return;
  const x0 = place.x + residue.x,
    z0 = place.z + residue.z;
  const out = x0 < f.L / 2 ? 1 : -1;
  const upfield = (out * PI) / 2;
  let time = touch ? moveFrame(touch, f.fps) / f.fps : 0;
  if (touch) contactPoint(f, touch, ball);
  const { scale } = body;
  const next = touch ? nextTouch(f, slot, time, 5) : 5;

  if (!touch) {
    const at = crossing(f, move, x0, ball);
    const across = sin((move.direction ?? 0) * (PI / 128)) * (f.flip ? -1 : 1);
    time = at ?? start + (move.save === "spread" ? 0.3 : 0.6);
    if (at === undefined || (Math.abs(across) > 0.2 && (ball.z - z0) * across < -0.15)) {
      // Preserve a wrong-way guess, even when the ball goes to the other side.
      ball.set(x0 + out * 0.5, move.save === "high" ? 1.9 : move.save === "extension" ? 0.95 : 0.24, z0 + Math.sign(across || 1) * 2.4);
    } else {
      // The glove must fall short on a miss. Reach underneath a high shot
      // and inside a wide one, without changing the ball or the result.
      const side = ball.z - z0;
      const high = ease((ball.y - 1.45) / 0.65);
      ball.z = z0 + Math.sign(side) * clamp(Math.abs(side) - (0.36 - 0.18 * high), 0, 2.85);
      ball.y = clamp(ball.y - high * 0.3, 0.14, 2.3);
    }
  }

  // On a ball just above the head, spring upwards. Starting a sideways
  // dive here would first slide the keeper away from the shot.
  const overhead = move.save === "high" && Math.abs(ball.z - z0) < 0.85 && ball.y > 1.65;
  if (move.kind === "keeper_touch" || overhead) {
    const save = touch?.save;
    const height = ball.y;
    const side = (ball.z - z0) * -out;
    const low = height < 0.62;
    if (!low || Math.abs(side) < 0.4 || save === "catch") {
      const high = height > 1.98;
      const clip = high ? motion.claim : low ? motion.scoop : motion.guard;
      const bearing = Math.atan2(ball.x - x0, ball.z - z0);
      const yaw = upfield + clamp(wrap(bearing - upfield), -0.8, 0.8) * (Math.hypot(ball.x - x0, ball.z - z0) > 0.5 ? 1 : 0);
      const { marks } = clip;
      const mirror = high && (Math.abs(side) > 0.18 ? side < 0 : !!(body.seed & 1));
      const hx = high ? (mirror ? -1 : 1) * marks.x * scale : 0,
        hz = (high || low ? marks.z : 0.5) * scale;
      const dx = ball.x - (cos(yaw) * hx + sin(yaw) * hz) - x0,
        dz = ball.z - (cos(yaw) * hz - sin(yaw) * hx) - z0;
      const face = (age: number) => ease((age + 0.8) / 0.4) * (1 - ease((age - 0.7) / 0.6));
      const back = clamp(next, 0.6, 2);
      const offset = (age: number, o: { x: number; z: number }) => {
        const s = stray(age, back);
        o.x = dx * s;
        o.z = dz * s;
      };
      if (high) {
        const lift = clamp(ball.y - marks.y * scale, -0.45, 0.35);
        const rise = Math.max(0.05, marks.rise * scale + lift);
        const hang = Math.sqrt((2 * rise) / GRAVITY);
        const { hit, off, land } = marks;
        return {
          move, time, yaw, offset, face,
          from: -hang - off,
          to: hang + 1.0,
          act(age) {
            const at =
              age < -hang ? off + age + hang : age < 0 ? hit + (age * (hit - off)) / hang : age < hang ? hit + (age * (land - hit)) / hang : land + age - hang;
            const weight = ease((age + hang + 0.42) / 0.24) * (1 - ease((age - hang - 0.3) / 0.5));
            // Turn the striking shoulder through a clearance and unwind on landing.
            const twist = save === "punch" ? (mirror ? -1 : 1) *
              (0.21 - 0.47 * ease((age + 0.15) / 0.22)) * Math.max(0, 1 - (age / hang) ** 2) : 0;
            return { clip, mirror, at, yaw, weight, twist, lift: lift * Math.max(0, 1 - (age / hang) ** 2) };
          },
        };
      }
      const sink = low ? 0 : clamp((height - 1.2) * 0.42, -0.24, 0.02);
      const { hit = 0, up = 0 } = marks;
      return {
        move, time, yaw, offset, face,
        from: low ? -hit : -0.4,
        to: low ? clip.frames / clip.fps - hit : 0.7,
        act: (age) => ({
          clip, mirror: low && !!(body.seed & 1), yaw,
          at: low ? hit + age : 0,
          lift: sink * ease((age + 0.35) / 0.3) * (1 - ease((age - 0.15) / 0.4)),
          weight: low ? ease((age + hit) / 0.18) * (1 - ease((age - up + hit) / 0.4)) : ease((age + 0.4) / 0.3) * (1 - ease((age - 0.2) / 0.45)),
        }),
      };
    }
    // Wide and along the ground: go down to it, close to the body.
  }

  if (move.save === "spread") {
    const clip = motion.spread;
    const { hit, up } = clip.marks;
    const side = (ball.z - z0) * -out;
    // Stay square to the shooter. Turning straight at the contact point
    // takes the extended leg out of the line of the shot.
    f.placeAt(-1, (time - 0.18) * f.fps, before);
    const yaw = upfield + clamp(wrap(Math.atan2(before.x - x0, before.z - z0) - upfield), -0.75, 0.75);
    const length = clip.frames / clip.fps;
    const fast = next < 1 ? 1.35 : 1;
    const at = (age: number) => (age < 0 ? hit + age : hit + age * fast);
    return {
      move, time, yaw,
      from: -hit,
      to: (length - hit) / fast,
      offset(_, o) {
        o.x = o.z = 0;
      },
      face: (age) => ease((age + 0.5) / 0.3) * (1 - ease((age - 0.6) / 0.5)),
      act: (age) => ({
        clip, mirror: side < 0, at: at(age), yaw,
        lift: 0,
        weight: ease((age + hit) / 0.12) * (1 - ease((at(age) - up) / 0.35)),
      }),
    };
  }

  // A fingertip save uses the top hand at full reach, underneath the ball.
  if (touch?.save === "tip") {
    ball.y -= 0.13;
    ball.z -= Math.sign(ball.z - z0) * 0.09;
  }
  const reachAt = stretch(motion, ball.y, scale);
  const { a: clip, b: also, u: blend, at: mark } = reachAt;
  const vx = ball.x - x0,
    vz = ball.z - z0;
  const left = cos(upfield) * vx - sin(upfield) * vz;
  const mirror = left < 0;
  const m = mirror ? -1 : 1;
  // The dive as keyed: hips travel, then arms beyond them.
  const hipsX = mark("hx") * scale,
    hipsZ = mark("hz") * scale,
    armX = mark("x") * scale - hipsX,
    armZ = mark("z") * scale - hipsZ;
  const wide = Math.hypot(vx, vz);
  const travel = clamp((wide - Math.hypot(armX, armZ)) / Math.hypot(hipsX, hipsZ), 0.42, 1);
  const hx = m * (hipsX * travel + armX),
    hz = hipsZ * travel + armZ;
  const yaw = upfield + clamp(wrap(Math.atan2(vx, vz) - Math.atan2(hx, hz) - upfield), -0.6, 0.6);
  // Where the feet have to push off from, for the gloves to get there.
  const fromX = ball.x - (cos(yaw) * hx + sin(yaw) * hz),
    fromZ = ball.z - (cos(yaw) * hz - sin(yaw) * hx);
  const { hit } = clip.marks;
  const lead = time - start;
  // The marker can be the first read of a slow cross. Spend the spare
  // time on the feet. A collapse has much less push-off than a high tip.
  const elevation = ease((mark("y") - 0.25) / 1.68);
  const wind = clamp(lead + 0.12, 0.29, 0.30 + 0.085 * travel + 0.062 * elevation);
  const rush = hit / wind;
  const down = mark("down") - hit,
    rest = mark("up") - hit;
  // Straight back up for a second save; no hurry when the danger is over.
  const caught = touch && (touch.save === "catch" || touch.save === "claim" || touch.save === "smother");
  const chased = next < rest + 0.4 || (!caught && f.placeAt(-1, (time + 1.6) * f.fps, other) &&
    f.placeAt(slot, (time + 1.6) * f.fps, before) && Math.hypot(other.x - before.x, other.z - before.z) < 9);
  const hurry = chased ? clamp((rest - down) / Math.max(0.3, next - down - 0.6), 1.72, 2.3) : caught ? 1.26 : 1.48;
  // Ease out of the drive before impact. The pose and sideways travel use
  // the same clock, at normal speed through the impact and the fall.
  const roll = down + (caught ? 0.2 : 0.08);
  const recovery = (t: number) => roll + (t - roll) / hurry;
  const inTake = (age: number) => {
    if (age < 0) return hit + age * (rush - (rush - 1) * ease(1 + age / (wind * 0.38)));
    if (age <= roll) return hit + age;
    return hit + roll + (age - roll) * hurry;
  };
  const up = Math.max(down + 0.1, Math.min(recovery(rest), next - 0.42));
  const steps = lead > wind + 0.3;
  const setOff = steps ? -lead : -wind - 0.3;
  const length = clip.frames / clip.fps;
  const lift = clamp(ball.y - mark("y") * scale, -0.1, 0.4);
  const contact = T.MathUtils.lerp(pose.read(clip, hit).hips[1], pose.read(also, hit).hips[1], blend);
  // The three takes were floor-corrected separately. Blending them can
  // introduce a second rise during the plant, even on a ground save.
  // Load once, then drive through the recorded height at glove contact.
  const height = (age: number) => {
    if (age >= 0) return undefined;
    const t = 1 + age / wind;
    const crouch = 0.62 + 0.105 * ease((contact - 0.3) / 0.7);
    if (t < 0.33) return T.MathUtils.lerp(0.8, crouch, ease(t / 0.33));
    const u = (t - 0.33) / 0.67;
    // Keep accelerating down into a low save. For a spring, the rising
    // hips decelerate once the push foot has left the turf.
    const drive = u * u * (2 - u);
    return T.MathUtils.lerp(crouch, contact, T.MathUtils.lerp(drive, ease(u), elevation));
  };
  const p = new T.Vector3(),
    q = new T.Vector3();
  const path = (age: number) => {
    const at = inTake(age);
    hipsAt(clip, at, p);
    hipsAt(also, at, q);
    p.lerp(q, blend).multiplyScalar(scale * travel);
    return p;
  };
  return {
    move, time, yaw,
    from: -wind,
    to: recovery(length - hit),
    offset(age, o) {
      o.x = o.z = 0;
      const now = clamp(age, setOff, up + 2.2);
      if (age <= setOff || age >= up + 2.2 || !f.placeAt(slot, (time + now) * f.fps, q)) return;
      const tx = q.x,
        tz = q.z;
      const w = age < -wind ? ease((age - setOff) / (-wind - setOff)) : 1 - ease((age - up) / 2.2);
      const h = path(Math.max(-wind, age));
      const px = fromX + cos(yaw) * m * h.x + sin(yaw) * h.z,
        pz = fromZ + cos(yaw) * h.z - sin(yaw) * m * h.x;
      // Spread the approach over the available steps. The simulation can
      // already be at the end of its dive before this take even pushes off.
      const approach = age < -wind && steps;
      o.x = approach ? x0 + (px - x0) * w - tx : (px - tx) * w;
      o.z = approach ? z0 + (pz - z0) * w - tz : (pz - tz) * w;
    },
    face: (age) => ease((age + wind + 0.35) / 0.3) * (1 - ease((age - up) / 0.7)),
    act: (age) => ({
      clip, also, blend, mirror, yaw, placed: true,
      at: inTake(age),
      dive: {
        side: m,
        height: height(age),
        // The recovery take pushes off a hand. A keeper cradling a save
        // instead bears that weight on the hip, knee and then the boot.
        support: caught ? ease((age - down - 0.1) / 0.22) * (1 - ease((age - up) / 0.28)) : 0,
        stretch: ease((age + wind * 0.55) / (wind * 0.5)) * (1 - ease((age - 0.025) / (down + 0.12))),
        brace: caught ? 0 : ease((age - down * 0.5) / 0.23) * (1 - ease((inTake(age) - hit - down - 0.48) / 0.36)),
        tuck: caught ? ease(age / 0.28) * (1 - ease((inTake(age) - hit - down - 0.6) / 0.45)) : 0,
      },
      lift: lift * Math.max(0, 1 - (age / (age < 0 ? wind * 0.4 : Math.max(0.2, down))) ** 2),
      weight: ease((age + wind) / (wind * 0.28)) * (1 - ease((age - up) / 0.36)),
    }),
  };
}

/** From the middle of the head to the middle of a ball on the forehead. */
const REACH = 0.215;

/** One player's actions around now. Keeps each plan it has made, since a
 * plan looks at the match well before and after its own contact. */
export class Actions {
  private plans = new Map<MatchMove, Plan | null>();
  private recorded = 0;
  /** How far the body is from the recorded track, and what it is doing. */
  x = 0;
  z = 0;
  acts: Act[] = [];
  /** Where the action wants the player to face, and how much. */
  yaw = 0;
  face = 0;
  /** What the left and the right boot do with the ball on the ground. */
  readonly reaches = [newReach(), newReach()];

  constructor(
    private motion: Motion,
    private body: Body,
  ) {}

  update(f: MatchFrame, slot: number) {
    const now = f.viewFrame / f.fps;
    this.x = this.z = this.face = 0;
    this.acts.length = 0;
    // A distant shot can have two seconds of flight before the dive and
    // another five for the landing, get-up and return to the track.
    const history = slot % 11 === 0 ? 8 : 4.5;
    const near = f.movesFrom(f.viewFrame - history * f.fps, f.viewFrame + 1.25 * f.fps);
    // A live chunk can end while a shot is still in flight. Re-plan once
    // the continuation, including any glove contact, becomes available.
    if (this.plans.size > 24 || (slot % 11 === 0 && this.recorded !== f.total)) this.plans.clear();
    this.recorded = f.total;
    for (const move of near) {
      if (move.slot !== slot) continue;
      let plan = this.plans.get(move);
      if (plan === undefined) this.plans.set(move, (plan = this.make(f, move, near) ?? null));
      if (!plan) continue;
      const age = now - plan.time;
      plan.offset(age, gone);
      this.x += gone.x;
      this.z += gone.z;
      const face = plan.face(age);
      if (face > 0) {
        this.yaw = this.face > 0 ? this.yaw + wrap(plan.yaw - this.yaw) * face : plan.yaw;
        this.face = Math.max(this.face, face);
      }
      if (age > plan.from && age < plan.to) this.acts.push(plan.act(age));
    }
    this.dribble(f, slot, near, now);
    if (f.taking?.slot === slot) this.restart(f, f.taking, now);
    return this;
  }

  /** Down to the ball and up again, to put it on its mark, or a boot on top of it. */
  private restart(f: MatchFrame, taking: NonNullable<MatchFrame["taking"]>, now: number) {
    const { scale } = this.body;
    const angle = f.coords[taking.slot]?.angle;
    if (angle === undefined) return;
    const yaw = PI / 2 - angle;
    for (const b of taking.bends) {
      const clip = this.motion[b.hand ? "place1" : "place"];
      const { hit, up, x, z } = clip.marks;
      if (now < b.down - hit || now > b.up + up - hit) continue;
      const at = now < b.down ? hit + now - b.down : now < b.up ? hit : hit + now - b.up;
      const weight = ease((now - b.down + hit) / 0.3) * (1 - ease((now - b.up - up + hit + 0.4) / 0.4));
      const mirror = b.hand > 0;
      // Close enough for the hands to be round the ball.
      if (f.placeAt(-1, b.down * f.fps, ball) && f.placeAt(taking.slot, b.down * f.fps, place)) {
        const mx = (mirror ? -x : x) * scale,
          mz = z * scale;
        const dx = ball.x - place.x - (cos(yaw) * mx + sin(yaw) * mz),
          dz = ball.z - place.z - (cos(yaw) * mz - sin(yaw) * mx);
        const near = Math.min(1, 0.35 / Math.max(0.01, Math.hypot(dx, dz)));
        const w = ease((now - b.down + 0.6) / 0.55) * (1 - ease((now - b.up - 0.1) / 0.65)) * near;
        this.x += dx * w;
        this.z += dz * w;
      }
      this.acts.push({ clip, mirror, at, yaw, weight, lift: 0 });
    }
    if (taking.foot > 0) {
      const r = this.reaches[taking.side > 0 ? 0 : 1];
      const [inside, up, ahead, open] = SPOTS.sole;
      Object.assign(r, { x: f.bm, y: f.bz + 0.119, z: f.bym, inside, up, ahead, open, share: 1, weight: taking.foot });
    }
  }

  /** Each boot goes to the ball for its own touches. Touches that follow
   * close on each other share the boot, so it never jumps between them. */
  private dribble(f: MatchFrame, slot: number, near: MatchMove[], now: number) {
    for (const r of this.reaches) Object.assign(r, blank);
    const speed = f.coords[slot]?.speed ?? 0;
    const last = [-Infinity, -Infinity];
    for (const m of near) {
      if (m.slot !== slot || !isControl(m) || !m.contact || m.contact[2] > 34) continue;
      const frame = moveFrame(m, f.fps);
      const at = frame / f.fps;
      const left = m.left ?? this.nearer(f, slot, m, at);
      if (left === undefined) continue;
      const age = now - at;
      const gap = at - last[Number(left)];
      last[Number(left)] = at;
      if (age < -0.3 || age > 0.16) continue;
      // Use the velocity at impact throughout the swing, including on a turn.
      const travel = m.kind === "carry" && m.surface !== "sole" ? f.motionAt(slot, frame) : undefined;
      const run = travel ? ease((travel.speed - 1.1) / 2) : 0;
      const early = clamp(gap - 0.02, 0.17, 0.3 - 0.12 * run);
      // At pace the foot needs to be back under the runner for the next plant.
      const release = 0.16 - run * (0.05 + 0.025 * ease((speed - 3) / 4));
      const w = (age < 0 ? ease(1 + age / early) : 1 - ease(age / release)) * Math.max(touchIntensity(m, speed), stopReach(f, m));
      if (w <= 0.001) continue;
      const r = this.reaches[left ? 0 : 1];
      contactPoint(f, m, ball);
      if (run && travel) {
        // A running boot swings through the point of impact. Holding that
        // point in pitch space pulls the heel out of recovery a stride early
        // and leaves the foot standing still as the ball rolls past.
        const stroke = controlTravel(m.control, age, left ? 1 : -1);
        const follow = age < 0 ? age : 0.032 * (1 - Math.exp(-age / 0.032));
        const load = Math.max(0, -age / early) ** 2;
        const along = follow + (0.65 * stroke.forward - 0.34 * load) / travel.speed;
        const across = stroke.across / travel.speed;
        ball.x += run * (travel.vx * along + travel.vy * across);
        ball.z += run * (travel.vy * along - travel.vx * across);
        ball.y += run * (0.24 * load - 0.07 * ease(age / release));
      }
      const [inside, up, ahead, open] = SPOTS[m.surface ?? "instep"] ?? SPOTS.instep;
      // A running average, with the nearest touch counting the most.
      const share = w ** 2 / (r.share += w ** 2);
      r.x += (ball.x - r.x) * share;
      r.y += (ball.y - r.y) * share;
      r.z += (ball.z - r.z) * share;
      r.inside += (inside - r.inside) * share;
      r.up += (up - r.up) * share;
      r.ahead += (ahead - r.ahead) * share;
      r.open += (open - r.open) * share;
      r.pitch += (run * (m.surface === "instep" ? 0.22 : 0.1) - r.pitch) * share;
      r.weight = 1 - (1 - r.weight) * (1 - w);
    }
  }

  /** The boot on the ball's side, for a touch that does not say which it was. */
  private nearer(f: MatchFrame, slot: number, m: MatchMove, at: number) {
    if (m.kind === "control" || slot % 11 === 0 || !f.placeAt(slot, at * f.fps, place)) return;
    // A challenge brings its own boot.
    for (const [o, p] of this.plans) if (p && o.kind === "tackle" && Math.abs(p.time - at) < 0.05) return;
    const run = f.motionAt(slot, at * f.fps);
    if (!run) return;
    const yaw = run.speed > 0.8 ? Math.atan2(run.vx, run.vy) : PI / 2 - run.angle;
    contactPoint(f, m, ball);
    const side = (ball.x - place.x) * cos(yaw) - (ball.z - place.z) * sin(yaw);
    return Math.abs(side) < 0.06 ? this.body.preferred > 0 : side > 0;
  }

  /** Whether an action here already shows this move. */
  covers(move: MatchMove | undefined) {
    return !!move && !!this.plans.get(move);
  }

  private make(f: MatchFrame, move: MatchMove, near: MatchMove[]) {
    const kind = { header: heading, jump: heading, tackle: challenge, contact: fall, dive: saving, keeper_touch: saving, pass: kicking, cross: kicking, shot: kicking, clear: kicking, control: taking, touch: taking }[move.kind as string];
    if (!kind) return;
    // A second action starts from wherever the first has left the body.
    const time = moveFrame(move, f.fps) / f.fps;
    const residue = { x: 0, z: 0 };
    for (const [m, p] of this.plans) {
      if (!p || !near.includes(m) || p.time >= time) continue;
      p.offset(time - p.time, gone);
      residue.x += gone.x;
      residue.z += gone.z;
    }
    const plan = kind(this.motion, f, move, this.body, residue);
    // Nobody gets ready for the next ball while still playing the last one.
    const last = plan && f.movesFrom((time - 0.9) * f.fps, (time - 0.02) * f.fps).filter((m) => m.slot === move.slot && m.contact && !isBallImpact(m)).pop();
    if (!plan || !last || kind === fall) return plan;
    const since = time - moveFrame(last, f.fps) / f.fps;
    const free = (age: number) => (age >= 0 ? 1 : ease((age + since) / Math.min(0.16, since * 0.7)));
    return {
      ...plan,
      from: Math.max(plan.from, -since),
      offset(age: number, out: { x: number; z: number }) {
        plan.offset(age, out);
        const w = age >= 0 ? 1 : ease((age + since) / since);
        out.x *= w;
        out.z *= w;
      },
      act(age: number) {
        const act = plan.act(age);
        act.weight *= free(age);
        return act;
      },
    };
  }
}
