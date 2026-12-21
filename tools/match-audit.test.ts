import { test } from "node:test";
import assert from "node:assert/strict";
import type { Replay } from "../src/types";
import { audit } from "./match-audit";

function scene(n: number, owner = 6): Replay {
  const frames = new Int16Array(n * 47).fill(-1);
  for (let k = 0; k < n; k++) {
    frames.set([400, 340, 0], k * 47);
    frames.set([400, 340], k * 47 + 3 + owner * 2);
  }
  return {
    frame_len: 47,
    fps: 10,
    pitch_length: 105,
    pitch_width: 68,
    periods: [],
    slot_players: Array.from({ length: 22 }, (_, i) => i + 1),
    frames,
    fine: new Int16Array(n * 141),
    motion: new Uint8Array(n * 66),
    ball_state: new Uint8Array(n).fill(((owner + 1) << 3) | (owner < 11 ? 0 : 4)),
    moves: [],
  };
}

test("separate a long hold, a frozen ball and stationary contact events", () => {
  const t = scene(210);
  t.moves!.push({ frame: 42, slot: 6, kind: "carry" });
  const a = audit(t);
  assert.equal(a.longHolds, 1);
  assert.equal(a.frozen, 1);
  assert.equal(a.stillContacts, 1);
  t.frames[100 * 47]++;
  t.fine![42 * 141 + 2 * 47]++;
  const b = audit(t);
  assert.equal(b.longHolds, 1);
  assert.equal(b.frozen, 0);
  assert.equal(b.stillContacts, 0);
});

test("count a six-pass spell once and split it on a restart", () => {
  const t = scene(42);
  for (let i = 0; i < 8; i++) t.moves!.push({ frame: 2 + i * 5, slot: i % 2 ? 7 : 6, kind: "pass" });
  assert.equal(audit(t).alternatingSix, 1);
  t.ball_state![15] = 2;
  assert.equal(audit(t).alternatingSix, 0);
});

test("check the same beaten defender in both directions and stop at loss of possession", () => {
  for (const c of [6, 17]) {
    const t = scene(24, c);
    const sign = c === 6 ? 1 : -1,
      opponent = c === 6 ? 12 : 2;
    for (let k = 0; k < 24; k++) {
      t.frames.set([400 + sign * k * 5, 340], k * 47 + 3 + 2 * c);
      t.frames.set([400 + sign * 20, 340], k * 47 + 3 + opponent * 2);
    }
    const a = audit(t);
    assert.equal(a.escapes, 1);
    assert.equal(a.beaten, 1);
    assert.equal(a.quickProgress, 1);
    assert.equal(a.progressSeconds, 0.8);
    t.ball_state!.fill(2, 13);
    assert.equal(audit(t).quickProgress, 0);
  }
});

test("a player in the passing lane closes an otherwise open option", () => {
  const t = scene(1);
  t.frames.set([490, 340], 3 + 2 * 8);
  assert.equal(audit(t).openForward, 1);
  t.frames.set([450, 340], 3 + 2 * 13);
  assert.equal(audit(t).openForward, 0);
  delete t.motion;
  assert.throws(() => audit(t), /motion/);
});

test("fast receptions and first-time kicks have separate preparation measures", () => {
  const t = scene(30);
  t.scans = [[2, 6, 12]];
  t.ball_state!.fill(1);
  for (let k = 0; k < 30; k++) t.motion![66 * k + 19] = 60;
  t.moves!.push(
    { frame: 10, slot: 6, kind: "control", contact: [4000, 3400, 0] },
    { frame: 20, slot: 6, kind: "pass", contact: [4000, 3400, 0] },
  );
  const a = audit(t);
  assert.equal(a.fastControls, 1);
  assert.equal(a.firstTimeStrikes, 1);
  assert.equal(a.preparingFirstTime, 1);
  assert.equal(a.observedLooks, 1);
});

test("an incoming pass starts the new pair even when receivers control before returning it", () => {
  for (const control of [true, false]) {
    const t = scene(110);
    t.ball_state!.fill(1);
    for (const [n, slot] of [6, 7, 8, 7, 8, 7, 8].entries()) {
      const frame = 9 + n * 13;
      if (control) {
        t.moves!.push({ kind: "control", slot, frame: frame - 4 });
        t.ball_state!.fill((slot + 1) << 3, frame - 4, frame);
      }
      t.moves!.push({ kind: "pass", slot, frame });
    }
    assert.equal(audit(t).alternatingSix, 1);
    t.ball_state![40] = 2;
    assert.equal(audit(t).alternatingSix, 0);
  }
});

test("a teammate recovering a heavy touch owns the next turnover", () => {
  const t = scene(36);
  t.moves!.push({ frame: 5, slot: 6, kind: "control", control: "heavy" });
  t.ball_state!.fill(1, 8);
  t.ball_state!.fill((13 << 3) | 4, 23);
  assert.equal(audit(t).lostAfterHeavy, 1);
  t.moves!.push({ frame: 15, slot: 7, kind: "pass" });
  assert.equal(audit(t).lostAfterHeavy, 0);
  t.moves!.pop();
  t.ball_state!.fill(8 << 3, 12, 15);
  assert.equal(audit(t).lostAfterHeavy, 0);
});
