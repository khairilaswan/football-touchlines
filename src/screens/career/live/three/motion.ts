import { isDive, isStrike, moveFrame } from "../tracking";
import type { MatchFrame } from "../matchFrame";
import type { MatchEvent, MatchMove } from "../../../../types";
import { stepPose, strideShape, movementStyle } from "./gait";
import { crossing, keeperTouch } from "./keeper";
export { strikePose } from "./kicks";

const clamp = (x: number) => Math.max(0, Math.min(1, x));
export function ease(x: number) {
  x = clamp(x);
  return x * x * (3 - 2 * x);
}
const mix = (a: number, b: number, t: number) => a + (b - a) * t;

const defaultStyle = movementStyle(0, { gait: "steady", run_style: "upright" });
export function footCycle(phase: number, length: number, run: number) {
  return stepPose(phase, length, strideShape(defaultStyle, run));
}

const legLength = 0.87;
export const contactReach = 0.852;
const fullExtension = legLength * 0.9995;
const margin = fullExtension - contactReach;
export function legAngles(z: number, y: number, pitch: number) {
  // Ease into extension over the last 18 mm. A hard stop here gives
  // the knee very high angular velocity just before it locks.
  const length = Math.hypot(z, y);
  const extension = length < contactReach ? length : fullExtension - margin * Math.exp((contactReach - length) / margin);
  const bend = 2 * Math.acos(Math.max(0.09, extension / legLength));
  const hip = -Math.atan2(z, y) - bend / 2;
  return { hip, knee: bend, ankle: pitch - hip - bend };
}

// New games record strikes, including passes without commentary. Keep trajectory detection for legacy footage.
export function release(f: MatchFrame, slot?: number) {
  const { fps, f0, total, at } = f;
  const speed = (k: number) => (Math.hypot(at(k + 1, 0) - at(k, 0), at(k + 1, 1) - at(k, 1)) * fps) / 10;
  let best = Infinity;
  let strike: { index: number; age: number; yaw: number; power: number; left?: boolean; move?: MatchMove } | undefined;
  if (f.tracked) {
    for (const m of f.moves) {
      const age = (f.viewFrame - moveFrame(m, fps)) / fps;
      if (
        (slot !== undefined && m.slot !== slot) ||
        !isStrike(m) ||
        m.left === undefined ||
        age < -0.32 ||
        age > 0.46 ||
        Math.abs(age) >= best ||
        !f.coords[m.slot]
      )
        continue;
      best = Math.abs(age);
      const yaw = Math.PI / 2 - ((m.direction ?? 0) / 128 + Number(f.flip)) * Math.PI;
      strike = { index: m.slot, age, yaw, power: clamp((m.speed ?? 0) / 24), left: m.left, move: m };
    }
    return strike;
  }
  for (let k = Math.max(1, f0 - Math.ceil(0.46 * fps)); k <= Math.min(total - 2, f0 + Math.ceil(0.32 * fps)); k++) {
    const age = (f.viewFrame - k) / fps;
    if (age < -0.32 || age > 0.46 || Math.abs(age) >= best || at(k, 2) > 5) continue;
    const v = speed(k);
    if (v < 7.5 || v > 45 || v - speed(k - 1) < 3) continue;
    let nearest = 12,
      index = -1;
    for (let j = 0; j < 22; j++) {
      const dist = Math.hypot(at(k, 3 + j * 2) - at(k, 0), at(k, 4 + j * 2) - at(k, 1));
      if (dist < nearest && f.coords[j]) {
        nearest = dist;
        index = j;
      }
    }
    if (index < 0) continue;
    best = Math.abs(age);
    const sign = f.flip ? -1 : 1;
    strike = { index, age, yaw: Math.atan2((at(k + 1, 0) - at(k, 0)) * sign, (at(k + 1, 1) - at(k, 1)) * sign), power: clamp(v / 24) };
  }
  return strike;
}

const savePoint = { x: 0, y: 0, z: 0 };
export function interception(f: MatchFrame, events: MatchEvent[], i: number) {
  const { at, viewFrame, fps, slots } = f;
  if (f.tracked) {
    let dive;
    for (const m of f.moves) {
      const age = (viewFrame - moveFrame(m, fps)) / fps;
      if (m.slot !== i || age < 0) continue;
      if (m.kind === "keeper_set") dive = undefined;
      if (isDive(m)) dive = m;
    }
    if (!dive) return;
    const start = moveFrame(dive, fps) / fps;
    const age = viewFrame / fps - start;
    const across = Math.sin(((dive.direction ?? 0) * Math.PI) / 128) * (f.flip ? -1 : 1);
    const high = dive.save === "high", collapse = dive.save === "collapse";
    const touch = keeperTouch(f, dive);
    const x = f.fx(at(dive.frame, 3 + i * 2) / 10);
    const atGoal = touch ? moveFrame(touch, fps) / fps : crossing(f, dive, x, savePoint);
    const peak = atGoal === undefined ? 0.26 : Math.max(0, atGoal - start);
    const wind = Math.min(Math.max(peak, 0.001), collapse ? 0.21 : 0.29);
    const launch = ease((age - peak + wind) / wind);
    const landing = ease((age - peak) / (collapse ? 0.14 : high ? 0.31 : 0.24));
    const recover = ease((age - peak - (collapse ? 0.29 : 0.39)) / 0.56);
    if (recover >= 1) return;
    const weight = launch * (1 - recover);
    const stretch = 0.48 + Math.abs(across) * 0.52;
    const height = touch?.contact ? touch.contact[2] / 100 : atGoal !== undefined && !touch ? savePoint.y : at(dive.frame, 2) / 10;
    const low = 1 - ease(height / 1.75);
    const lean = high ? 0.43 + 0.36 * low : collapse ? 1.12 : 0.84 + 0.39 * low;
    const drop = high ? -0.21 : collapse ? 0.36 + 0.11 * low : 0.04 + 0.25 * low;
    return {
      weight,
      style: dive.save,
      landing,
      side: across < 0 ? -1 : 1,
      lean: weight * stretch * mix(lean, 1.49, landing),
      drop: weight * stretch * mix(drop, 0.76, landing) + 0.095 * Math.sin(Math.PI * recover),
    };
  }
  const e = events.find(
    (e) =>
      e.frame >= viewFrame - fps * 1.55 &&
      e.frame <= viewFrame + fps * 1.15 &&
      ((e.kind.type === "save" && e.kind.keeper === slots[i]) || (e.kind.type === "goal" && e.team !== i / 11 && !e.kind.own_goal)),
  );
  if (!e) return;
  let best = Infinity,
    tick = -1;
  // A goal is recorded at the line. The keeper attempts to intercept
  // the shot several frames earlier, before the ball crosses the line.
  for (let k = Math.max(0, e.frame - Math.ceil(fps * 0.62)); k <= Math.min(f.total - 1, e.frame); k++) {
    const dist = Math.hypot(at(k, 0) - at(k, 3 + i * 2), at(k, 1) - at(k, 4 + i * 2));
    if (dist < best) {
      best = dist;
      tick = k;
    }
  }
  if (tick < 0 || best > 85) return;
  const age = (viewFrame - tick) / fps;
  if (age < -0.35 || age > 1.18) return;
  const side = f.fy(at(tick, 1) / 10) - f.fy(at(tick, 4 + i * 2) / 10) || 0.02;
  const low = 1 - clamp(at(tick, 2) / 23);
  const wind = 0.35 - 0.1 * low;
  const weight = ease(1 + age / wind) * (1 - ease((age - 0.51) / 0.67));
  const stretch = clamp(Math.abs(side) * 0.86 + 0.26 + low * 0.39);
  const landing = ease(age / (0.31 - 0.13 * low));
  return {
    weight,
    landing,
    style: undefined,
    side: Math.sign(side),
    lean: weight * mix(stretch * (0.92 + 0.37 * low), 1.56 * ease(stretch / 0.76), landing),
    drop: weight * mix(stretch * 0.32 * low, 0.74 * ease(stretch / 0.76), landing),
  };
}
