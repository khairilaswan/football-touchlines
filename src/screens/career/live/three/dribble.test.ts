import assert from "node:assert/strict";
import test from "node:test";
import * as T from "three";
import type { MatchMove } from "../../../../types";
import { sampleMatch } from "../matchFrame";
import { moveFrame } from "../tracking";
import { carryPhase, contactWeight, dribblePose, dribbles, oppositeControl, touchIntensity } from "./dribble";
import { clipFor } from "./clips";
import { bootTarget, closestTouch } from "./ik";

const tap: MatchMove = {
  kind: "carry",
  frame: 5,
  early_ms: 33,
  left: true,
  slot: 8,
  control: "close",
  surface: "inside",
  contact: [3000, 2000, 0],
  speed: 4,
};
const pitch = { frame_len: 47, pitch_length: 105, pitch_width: 68, slot_players: Array.from({ length: 22 }, (_, k) => k + 1), fps: 10 };
function sample(moves: MatchMove[], frame = moveFrame(tap)) {
  return sampleMatch(pitch, new Int16Array(47 * 12), [], [], frame, { moves })!;
}

test("every control has at least three distinct foot paths, mirrored and repeatable on replay", () => {
  const names = new Set<string>();
  for (const [control, takes] of Object.entries(dribbles)) {
    const m = { ...tap, control } as MatchMove;
    const f = sample([m]);
    const paths = new Set<string>();
    for (const form of takes) names.add(form.name);
    for (let seed = 0; seed < 80; seed++) {
      const at = (t: number, side = 1) => dribblePose(f, m, seed, t, side, 4);
      const hit = at(0);
      assert.equal(hit.boot, 1);
      assert.equal(Math.hypot(hit.forward, hit.across, hit.lift), 0);
      assert.equal(at(-0.3).boot + at(0.3).boot, 0);
      const a = at(-0.075);
      const b = at(-0.075, -1);
      assert.deepEqual(a, at(-0.075));
      assert.equal(a.forward, b.forward);
      assert.equal(a.across, -b.across);
      assert.equal(a.twist, -b.twist);
      assert.equal(a.lift, b.lift);
      paths.add(JSON.stringify([a.lift, a.across, at(0.075).across]));
    }
    assert.ok(paths.size >= 3, control);
    assert.equal(paths.size, takes.length, control);
  }
  assert.equal(names.size, 29);
});

test("nearby alternating taps overlap at the boots with no jump in the hips", () => {
  const next = { ...tap, left: false, frame: 8, early_ms: 67 };
  const mid = (moveFrame(tap) + moveFrame(next)) / 2;
  const samplePair = (t: number) => {
    const f = sample([tap, next], t);
    const m = closestTouch(f, 8)!;
    const side = m.left ? 1 : -1;
    const pose = dribblePose(f, m, 42, (t - moveFrame(m)) / 10, side, 4);
    const other = oppositeControl(f, m, 42, side, 4)!;
    return side > 0 ? [pose, other] : [other, pose];
  };
  const before = samplePair(mid - 0.0001);
  const after = samplePair(mid + 0.0001);
  for (let k = 0; k < 2; k++) {
    assert.ok(before[k].boot > 0 && before[k].boot < 1);
    assert.ok(Math.abs(before[k].boot - after[k].boot) < 0.001);
    assert.ok(before[k].weight + after[k].weight < 1e-6);
    assert.equal(before[k].move, after[k].move);
  }
});

test("same-foot taps and a control into a quick pass release fully at the handover", () => {
  for (const next of [
    { ...tap, frame: 7 },
    { ...tap, frame: 6, left: false, kind: "pass" as const, control: undefined },
  ]) {
    const f = sample([tap, next]);
    const gap = (moveFrame(next) - moveFrame(tap)) / 10;
    assert.equal(oppositeControl(f, tap, 68, 1, 4), undefined);
    for (const [m, sign] of [
      [tap, 1],
      [next, -1],
    ] as const) {
      assert.equal(contactWeight(f, m, (sign * gap) / 2, 0.17, true), 0);
      assert.equal(contactWeight(f, m, 0, 0.17), 1);
      assert.ok(contactWeight(f, m, sign * (gap / 2 - 0.00001), 0.17) < 1e-6);
    }
  }
});

test("cadence steers the correct leg into contact without reversing or skipping on a repeated touch", () => {
  for (const hz of [30, 60, 120]) {
    for (const left of [false, true]) {
      const m = { ...tap, left };
      let phase = 0.9;
      const dt = 1 / hz;
      const rate = 1.85;
      const expected = left ? 0.9 : 0.4;
      for (let j = Math.round(0.4 * hz); j >= 0; j--) {
        const f = sample([m], moveFrame(m) - 10 * j * dt);
        const natural = (phase + rate * dt) % 1;
        const next = carryPhase(f, 8, natural, rate, dt);
        const step = (1 + next - phase) % 1;
        assert.ok(step >= 0.5 * rate * dt && step <= 1.5 * rate * dt);
        assert.equal(carryPhase(f, 7, natural, rate, dt), natural);
        phase = next;
      }
      assert.ok(Math.abs(phase - expected) < 0.05, String(phase));
      assert.equal(carryPhase(sample([m]), 8, 0.1, rate, -1), expected);
    }
  }
});

test("stationary possession stays quiet, real receptions and straight knock-ons retain their own motion", () => {
  const rest = { ...tap, speed: 0 };
  assert.equal(touchIntensity(rest, 0), 0);
  assert.equal(touchIntensity({ ...rest, kind: "control", control: "cushion" }, 0), 1);
  assert.equal(clipFor(sample([]), { ...tap, control: "sprint" }, 7), "knockOn");
  assert.equal(carryPhase(sample([]), 8, 0.25, 2, 1 / 60), 0.25);
  assert.equal(carryPhase(sample([tap]), 8, 0.25, 0, 1 / 60), 0.25);
});

test("a cross-body carry clears the support leg and never moves the ball or a strike target", () => {
  const root = new T.Bone(),
    hip = new T.Bone(),
    target = new T.Vector3();
  for (const side of [-1, 1]) {
    const impact = new T.Vector3(-side * 0.12, 0.119, 0.58);
    const at = impact.clone();
    bootTarget(root, hip, impact, 0, side, 0, false, target, "outside", true);
    assert.ok(side * target.x > 0 && target.z < impact.z);
    assert.deepEqual(at, impact);
    bootTarget(root, hip, impact, 0, side, 0, true, target, "instep");
    assert.equal(target.x, impact.x);
  }
});
