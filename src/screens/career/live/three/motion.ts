import { isDive, isStrike, moveFrame } from "../tracking";
import type { MatchFrame } from "../matchFrame";
import type { MatchEvent } from "../../../../types";
const clamp = (x: number) => Math.max(0, Math.min(1, x));
export function ease(x: number) {
  x = clamp(x);
  return x * x * (3 - 2 * x);
}
const mix = (a: number, b: number, t: number) => a + (b - a) * t;

// Phase is a whole left/right cycle measured in strides. In support the
// ankle moves back exactly as far as the pelvis advances. During recovery
// the heel folds up behind the thigh before travelling to the next plant.
export function footCycle(phase: number, length: number, run: number) {
  const p = phase - Math.floor(phase);
  const reach = Math.min(0.36, length * 0.274);
  const support = (2 * reach) / length;
  const swing = clamp((p - support) / (1 - support));
  const peak = 0.095 + 0.39 * run;
  const push = ease((p / support - 0.74) / 0.32) * (1 - ease(swing / 0.58));
  const forward =
    p <= support
      ? reach - p * length
      : -reach +
        (2 * reach + 0.092 + 0.05 * run) * ease((swing - 0.21) / 0.67) -
        (0.092 + 0.05 * run) * ease((swing - 0.88) / 0.12) -
        (0.064 + 0.147 * run) * Math.sin(Math.PI * clamp(swing / 0.57)) ** 2;
  const lift = peak * ease(swing / 0.31) * (1 - ease((swing - 0.31) / 0.68)) + 0.058 * push;
  const pitch =
    0.28 * push +
    (0.49 + run * 0.76) * ease(swing / 0.28) * (1 - ease((swing - 0.28) / 0.56)) -
    0.12 * ease((swing - 0.8) / 0.15) * (1 - ease((swing - 0.95) / 0.05));
  return { forward, lift, pitch };
}
export function legAngles(z: number, y: number, pitch: number) {
  const bend = 2 * Math.acos(Math.max(0.09, Math.min(0.9995, Math.hypot(z, y) / 0.87)));
  const hip = -Math.atan2(z, y) - bend / 2;
  return { hip, knee: bend, ankle: pitch - hip - bend };
}

// New games record strikes, including passes without commentary. Keep trajectory detection for legacy footage.
export function release(f: MatchFrame, slot?: number) {
  const { fps, f0, total, at } = f;
  const speed = (k: number) => (Math.hypot(at(k + 1, 0) - at(k, 0), at(k + 1, 1) - at(k, 1)) * fps) / 10;
  let best = Infinity;
  let strike: { index: number; age: number; yaw: number; power: number; left?: boolean } | undefined;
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
      strike = { index: m.slot, age, yaw, power: clamp((m.speed ?? 0) / 24), left: m.left };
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

export function strikePose(age: number, power: number) {
  const wind = ease((age + 0.32) / 0.185),
    contact = ease((age + 0.135) / 0.14),
    through = ease(age / 0.132);
  return {
    blend: wind * (1 - ease((age - 0.15) / 0.31)),
    reach: mix(-0.44 - 0.13 * power, -0.07, contact) + (0.51 + 0.2 * power) * through,
    lift: mix(0.22 + 0.28 * power, 0.047, contact) + (0.13 + 0.27 * power) * through,
    pitch: mix(1.1, 0.27, contact) - 0.72 * through,
  };
}

export function interception(f: MatchFrame, events: MatchEvent[], i: number) {
  const { at, viewFrame, fps, slots } = f;
  if (f.tracked) {
    let dive;
    for (const m of f.moves) {
      const age = (viewFrame - moveFrame(m, fps)) / fps;
      if (m.slot !== i || age < 0 || age >= 1.35) continue;
      if (m.kind === "keeper_set") dive = undefined;
      if (isDive(m)) dive = m;
    }
    if (!dive) return;
    const age = (viewFrame - moveFrame(dive, fps)) / fps;
    const across = Math.sin(((dive.direction ?? 0) * Math.PI) / 128) * (f.flip ? -1 : 1);
    const weight = ease(age / (dive.save === "collapse" ? 0.16 : 0.25)) * (1 - ease((age - 0.62) / 0.73));
    const stretch = 0.48 + Math.abs(across) * 0.52;
    const landing = ease((age - 0.24) / 0.32);
    const low = 1 - clamp(at(dive.frame, 2) / 23);
    return {
      weight,
      side: across < 0 ? -1 : 1,
      lean: weight * stretch * mix(0.9 + low * 0.4, 1.53, landing),
      drop: weight * stretch * mix(dive.save === "high" ? -0.24 : dive.save === "collapse" ? 0.4 : low * 0.3, 0.75, landing),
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
  if (age < -0.45 || age > 1.49) return;
  const side = f.fy(at(tick, 1) / 10) - f.fy(at(tick, 4 + i * 2) / 10) || 0.02;
  const weight = ease((age + 0.45) / 0.43) * (1 - ease((age - 0.63) / 0.86));
  const low = 1 - clamp(at(tick, 2) / 23);
  const stretch = clamp(Math.abs(side) * 0.86 + 0.26 + low * 0.39);
  const landing = ease((age + 0.05) / 0.36);
  return {
    weight,
    side: Math.sign(side),
    lean: weight * mix(stretch * (0.92 + 0.37 * low), 1.56 * ease(stretch / 0.76), landing),
    drop: weight * mix(stretch * 0.32 * low, 0.74 * ease(stretch / 0.76), landing),
  };
}
