import assert from "node:assert/strict";
import test from "node:test";
import type { MatchMove } from "../../../../types";
import type { MatchFrame } from "../matchFrame";
import { duelPose, duelLeg, saveLimb } from "./duels";

const tackle: MatchMove = { kind: "tackle", slot: 4, opponent: 19, frame: 10 };
const contact: MatchMove = { kind: "contact", slot: 19, opponent: 4, frame: 10 };

function sample(age: number, pace: number, width: number, moves = [tackle]) {
  return {
    viewFrame: 10 + age * 10,
    fps: 10,
    moves,
    at: (frame: number, k: number) => {
      const away = k >= 41;
      return k % 2 === 0 ? 300 + (away ? width : 0) : 410 + (away ? 8 : 0) + (frame - 10) * pace;
    },
  } as MatchFrame;
}

test("the pressing leg hooks across a side challenge, then recovers on the same side", () => {
  const a = duelPose(sample(0, 4, 16), 4, 1, 8)!;
  const b = duelPose(sample(0.16, 4, 16), 4, 1, 8)!;
  assert.equal(a.kind, "hook");
  assert.equal(a.side, -1);
  assert.equal(b.side, a.side);
  assert.ok(duelLeg(a, -1)!.wide > duelLeg(b, -1)!.wide);
  assert.ok(duelLeg(a, -1)!.reach > 0 && duelLeg(a, 1)!.reach < 0);
  assert.equal(duelPose(sample(0.5, 4, 16), 4, 1, 8), undefined);
  assert.equal(duelPose(sample(0, 4, -16), 4, 1, 8)!.side, 1);
});

test("a runner can skip a lunge without a fall, but a recorded foul triggers a directional landing", () => {
  const f = sample(0.11, 5, 0);
  assert.equal(duelPose(f, 4, 1, 8)!.kind, "lunge");
  const runner = duelPose(f, 19, 1, 8)!;
  assert.equal(runner.kind, "skip");
  assert.equal(runner.fall, false);
  assert.ok(duelLeg(runner, runner.side)!.lift > 0.15);
  assert.equal(duelPose(sample(0.11, 5, 0, [tackle, contact]), 19, 1, 8)!.kind, "trip");
  assert.equal(duelPose(sample(0.25, 5, 16, [contact, tackle]), 19, 1, 8)!.kind, "side");
  assert.equal(duelPose(sample(0.25, 5, 16, [contact, tackle]), 11, 1, 8), undefined);
});

test("standing tackles, rides and braced falls vary deterministically", () => {
  const kinds = new Set<string>();
  for (let seed = 0; seed < 80; seed++) {
    for (const [slot, moves] of [
      [4, [tackle]],
      [19, [tackle]],
      [19, [contact]],
    ] as const) {
      const f = sample(0.08, 1, 0, [...moves]);
      const first = duelPose(f, slot, 1, seed)!;
      assert.deepEqual(first, duelPose(f, slot, 1, seed));
      kinds.add(first.kind);
    }
  }
  assert.deepEqual(kinds, new Set(["poke", "block", "ride", "check", "brace", "fold"]));
});

test("collapse, extension and high dive have different leg scissors and gather on landing", () => {
  const ready = saveLimb("extension", true, 0);
  assert.ok(saveLimb("collapse", true, 0).knee > ready.knee);
  assert.ok(saveLimb("high", true, 0).arm > ready.arm);
  for (const style of ["collapse", "extension", "high"] as const) {
    const push = saveLimb(style, false, 0);
    const land = saveLimb(style, false, 1);
    assert.ok(push.knee < land.knee && push.arm > land.arm);
    assert.notDeepEqual(push, saveLimb(style, true, 0));
  }
});

test("a foul settles before recovery and blends out before the contact expires", () => {
  const fall = (time: number) => {
    const d = duelPose(sample(time, 5, 12, [contact]), 19, 1, 8);
    assert.ok(d?.fall);
    return d.grounded;
  };
  assert.equal(fall(0), 0);
  assert.equal(fall(0.5), 1);
  assert.ok(fall(0.15) < fall(0.25));
  assert.ok(fall(1.1) > fall(1.4));
  assert.equal(fall(1.8), 0);
});
