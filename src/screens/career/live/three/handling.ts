import * as T from "three";
import type { MatchFrame } from "../matchFrame";
import { moveFrame } from "../tracking";
import type { MatchMove } from "../../../../types";
import { ease } from "./motion";

const { clamp, lerp } = T.MathUtils;
const { sin, cos, PI } = Math;
const takes = {
  quick:    { gather: 0.70, load: 0.18, arc: 2.02, release: 0.97, stagger: 0.055, flex: 0.15 },
  standing: { gather: 0.87, load: 0.23, arc: 2.15, release: 1.04, stagger: 0.095, flex: 0.21 },
  driven:   { gather: 0.91, load: 0.21, arc: 2.24, release: 0.87, stagger: 0.138, flex: 0.27 },
  long:     { gather: 1.00, load: 0.26, arc: 2.36, release: 1.09, stagger: 0.165, flex: 0.34 },
};

// Clock every phase from the recorded release, including on a replay seek.
// The player can aim along the line but must face into the field.
export function throwIn(f: MatchFrame, slot: number, preferred: number, scale: number) {
  const move = f.moves.find(m => m.kind === "throw" && m.slot === slot);
  if (!move) return;
  const age = (f.viewFrame - moveFrame(move, f.fps)) / f.fps;
  const speed = move.speed ?? 12;
  const style = speed < 10 ? "quick" : speed < 13 ? "standing" : speed < 16 ? "driven" : "long";
  const take = takes[style];
  if (age < -take.gather || age > 0.68) return;
  const x = f.fx(move.contact ? move.contact[0] / 100 : f.at(move.frame, 0) / 10);
  const z = f.fy(move.contact ? move.contact[1] / 100 : f.at(move.frame, 1) / 10);
  const inward = z < f.W / 2 ? 1 : -1;
  const bearing = move.direction === undefined ? 0 : PI / 2 - move.direction * PI / 128 + (f.flip ? PI : 0);
  const yaw = (inward === 1 ? 0 : PI) + clamp(Math.asin(sin(bearing) * inward), -1.19, 1.19);
  const lead = (move.frame % 3 === 0 ? -1 : 1) * preferred;
  const set = ease((age + take.gather) / (take.gather - 0.36));
  const plant = set * (1 - ease((age - 0.09) / 0.36));
  const grip = ease((age + take.gather) / 0.23) * (1 - ease((age - 0.07) / 0.28));
  const lift = ease((age + take.gather - 0.15) / (take.gather - take.load - 0.15));
  // Accelerate through release, then decelerate with the hands in front.
  const u = clamp((age + take.load) / take.load, 0, 1);
  const drive = u * u * (1.55 - 0.55 * u);
  const follow = clamp(age / 0.22, 0, 1);
  const angle = lerp(-0.28, take.arc, lift) - (take.arc - take.release) * drive - 1.12 * (2 - follow) * follow;
  const load = lift * (1 - drive);
  const lean = -take.flex * load + (take.flex + 0.12) * ease((age + 0.055) / 0.22);
  // Move the pelvis between stationary ankles. Even at an oblique angle
  // the nearer heel is on or outside the line at release.
  const depth = 0.045 + 0.146 * Math.abs(sin(yaw)) + take.stagger * Math.abs(cos(yaw));
  return {
    style, take, move, age, x, z, yaw, plant, grip, angle, lean, load,
    anchor: (inward > 0 ? 0 : f.W) - inward * depth * scale,
    stagger: lead * take.stagger, transfer: take.stagger * (0.58 * drive - 0.52 * load),
    radius: 0.43 + 0.105 * drive + 0.045 * lift * (1 - drive),
  };
}

type Delivery = NonNullable<ReturnType<typeof throwIn>>;

// The simulation often launches a restart at ground height. Carry just
// the offset at release into the flight and remove it before the next
// touch. It is a display transform, never a new pass or a changed clock.
export function throwBall(f: MatchFrame, p: Delivery, scale: number, hips: number, out: T.Vector3) {
  const take = p.take;
  const angle = p.age <= 0 ? p.angle : take.release;
  const reach = p.age <= 0 ? p.radius : 0.535;
  const forward = (cos(angle) * reach + (p.age <= 0 ? p.transfer : take.stagger * 0.58)) * scale;
  out.set(p.x + sin(p.yaw) * forward,
    (hips - 0.056 - 0.065 * p.load + 0.45 + sin(angle) * reach) * scale,
    p.anchor + cos(p.yaw) * forward);
  if (p.age <= 0) {
    // Someone who already has it in hand brings it up from there.
    if (p.grip < 1 && !f.taking?.hands) out.lerp(recorded.set(f.bm, f.bz + 0.119, f.bym), 1 - p.grip);
    return;
  }
  const release = moveFrame(p.move, f.fps);
  let duration = 0.68;
  for (const m of f.moves) {
    if (!m.contact || m === p.move) continue;
    const until = (moveFrame(m, f.fps) - release) / f.fps;
    if (until > 0) duration = Math.min(duration, until);
  }
  const h = (p.move.contact ? p.move.contact[2] / 100 : f.at(p.move.frame, 2) / 10) + 0.119;
  out.sub(recorded.set(p.x, h, p.z)).multiplyScalar(1 - ease(p.age / duration));
  out.add(recorded.set(f.bm, f.bz + 0.119, f.bym));
}
const recorded = new T.Vector3();

// Blend between an upright set, a close-range crouch and a closing run.
// The arms lead the shuffle slightly and open in a one-on-one.
export function guardArm(side: number, phase: number, close: number, across: number, rush: number, spread: number) {
  const lead = side * across;
  const rock = side * sin(phase);
  return {
    pitch: -0.02 - 0.26 * close + 0.18 * rush * rock - 0.09 * lead - 0.27 * spread,
    open: 0.24 + 0.18 * close + 0.08 * lead + 0.038 * rock + 0.69 * spread,
    bend: -1.06 + 0.12 * close - 0.06 * rock + 0.035 * lead + 0.62 * spread,
  };
}

// A low collect that does not have a dive marker still needs a proper
// barrier behind the ball. Stay over it after contact, then rise with it.
export function collect(move: MatchMove, age: number) {
  const height = (move.contact?.[2] ?? 100) / 100;
  const low = move.save === "smother" ? 1 : ease((0.96 - height) / 0.76);
  const depth = ease((age + 0.34) / 0.32) * (1 - ease((age - 0.31) / 0.59));
  const cover = ease(age / 0.24) * (1 - ease((age - 0.34) / 0.48));
  return { depth: low * depth, cover: low * cover, tuck: ease(age / (low > 0.5 ? 0.33 : 0.26)) };
}
