import type { MatchMove } from "../../../../types";
import type { MatchFrame } from "../matchFrame";
import { moveFrame } from "../tracking";
import { ease } from "./motion";
import { eventIndex } from "./swingLibrary";

// A jab extends towards the ball. A hook reaches across it before
// retracting. A block stays square and puts the inside of the boot across
// the line of travel. Metres, radians and seconds relative to contact.
const challenges = {
  poke: { reach: 0.43, wide: 0.015, lift: 0.052, open: 0.15, sink: 0.095, sweep: -0.05, turn: 0.12, recover: 0.27 },
  hook: { reach: 0.36, wide: 0.19, lift: 0.085, open: 0.67, sink: 0.14, sweep: -0.2, turn: 0.35, recover: 0.39 },
  block: { reach: 0.29, wide: 0.12, lift: 0.025, open: 0.95, sink: 0.11, sweep: 0.07, turn: -0.12, recover: 0.32 },
  lunge: { reach: 0.56, wide: 0.065, lift: 0.035, open: 0.26, sink: 0.19, sweep: -0.08, turn: 0.29, recover: 0.48 },
};

// The runner may ride a challenge without going down. Only a recorded
// contact can trigger a fall. Snapshot geometry before impact so the
// chosen technique and side survive a camera change, seek or deflection.
export function duelPose(f: MatchFrame, slot: number, preferred: number, seed: number) {
  let move: MatchMove | undefined;
  for (const m of f.moves) {
    if (m.kind !== "tackle" && m.kind !== "contact") continue;
    if (m.slot !== slot && !(m.kind === "tackle" && m.opponent === slot)) continue;
    const age = (f.viewFrame - moveFrame(m, f.fps)) / f.fps;
    if (age < (m.kind === "contact" ? 0 : -0.18) || age >= (m.kind === "contact" ? 2 : 0.5)) continue;
    if (m.kind === "contact" || !move || move.kind !== "contact") move = m;
  }
  if (!move) return;
  const other = move.slot === slot ? move.opponent : move.slot;
  const age = (f.viewFrame - moveFrame(move, f.fps)) / f.fps;
  const tick = move.frame,
    prev = Math.max(0, tick - 2);
  const k = 3 + 2 * slot,
    j = other === undefined ? 0 : 3 + 2 * other;
  const vx = f.at(tick, k) - f.at(prev, k),
    vy = f.at(tick, k + 1) - f.at(prev, k + 1);
  const dx = f.at(tick, j) - f.at(tick, k),
    dy = f.at(tick, j + 1) - f.at(tick, k + 1);
  const cross = (vy * dx - vx * dy) / Math.max(1, Math.hypot(vx, vy) * Math.hypot(dx, dy));
  const side = Math.abs(cross) > 0.12 ? Math.sign(cross) : preferred;
  const pace = (Math.hypot(vx, vy) * f.fps) / (10 * Math.max(1, tick - prev));
  const pick = eventIndex(move, seed, 2);
  if (move.kind === "contact") {
    const kind = Math.abs(cross) > 0.65 ? "side" : pace > 3 ? "trip" : pick ? "fold" : "brace";
    const roll = ease((age - 0.14) / 0.32);
    const sideways = kind === "side" ? 1.23 : kind === "fold" ? 0.6 : kind === "trip" ? 0.28 : 0.09;
    return {
      kind,
      side,
      age,
      fall: true,
      // Catch with the hands or hip, settle, then push up through a
      // bent knee. Finish before the recorded contact leaves the window.
      grounded: ease(age / 0.36) * (1 - ease((age - 0.85) / 0.7)),
      weight: 0,
      sink: 0,
      twist: 0,
      pitch: (kind === "fold" ? -0.94 : kind === "side" ? 0.36 : 1.26) + (kind === "trip" ? 0.2 * roll : 0),
      roll: side * sideways * (0.4 + 0.8 * roll),
      bend: kind === "fold" ? 1.07 : kind === "brace" ? 0.71 : 0.38,
      brace: ease(age / 0.18) * (1 - 0.52 * roll),
    } as const;
  }
  if (move.slot !== slot) {
    const kind = pace > 3 ? "skip" : pick ? "check" : "ride";
    const weight = ease((age + 0.09) / 0.19) * (1 - ease((age - 0.1) / 0.33));
    return {
      kind,
      side,
      age,
      fall: false,
      weight,
      sink: weight * (kind === "skip" ? -0.045 : kind === "ride" ? 0.046 : 0.08),
      twist: side * weight * (kind === "ride" ? -0.31 : 0.16),
      roll: side * weight * (kind === "skip" ? 0.09 : 0.2),
    } as const;
  }
  const kind = Math.abs(cross) > 0.63 ? "hook" : pace > 3.6 ? "lunge" : pick ? "poke" : "block";
  const form = challenges[kind];
  const recover = ease(age / form.recover);
  const weight = ease((age + 0.18) / 0.18) * (1 - recover);
  return {
    kind,
    side,
    age,
    fall: false,
    weight,
    form,
    sink: form.sink * weight,
    twist: -side * form.turn * weight,
    roll: side * weight * (kind === "hook" ? -0.14 : 0.07),
  } as const;
}

export type Duel = NonNullable<ReturnType<typeof duelPose>>;

export function duelLeg(d: Duel, side: number) {
  if (d.fall) return;
  const active = side === d.side;
  if (!d.form) {
    if (!active) return;
    const lift = d.kind === "skip" ? 0.21 : d.kind === "ride" ? 0.105 : 0.04;
    return { reach: d.kind === "check" ? -0.16 : 0.16, lift, wide: 0.055, open: 0.12 };
  }
  if (!active) return { reach: -0.15, lift: 0, wide: 0.025, open: 0.08 };
  const follow = ease(d.age / (d.form.recover * 0.52));
  return {
    reach: d.form.reach - follow * 0.17,
    lift: d.form.lift + follow * 0.045,
    wide: d.form.wide + d.form.sweep * follow,
    open: d.form.open,
  };
}

// A keeper pushes off the far leg. The leading knee folds into a
// collapse, trails during extension and gathers again on landing.
export function saveLimb(style: MatchMove["save"], lead: boolean, landing: number) {
  const fold = style === "collapse" || style === "smother";
  const high = style === "high";
  const knee = fold ? (lead ? 1.32 : 0.65) : high ? (lead ? 0.76 : 0.24) : lead ? 0.3 : 0.61;
  const gather = landing * (lead ? 0.25 : 0.76);
  return {
    hip: (fold ? -0.57 : high ? -0.23 : -0.06) + (lead ? -0.19 : 0.24) - gather,
    knee: knee + gather,
    spread: (fold ? 0.18 : high ? 0.34 : 0.22) * (1 - 0.7 * landing),
    arm: (fold ? (lead ? 1.52 : 0.74) : high ? (lead ? 2.81 : 1.26) : lead ? 2.48 : 0.93) - landing * (lead ? 0.94 : 0.57),
    curl: -(lead ? (fold ? 0.49 : 0.14) : high ? 0.84 : 0.99) - (lead ? 0.18 : 0.26) * landing,
  };
}
