import { MatchBuffer } from "../../../../replayCodec";
import test from "node:test";
import assert from "node:assert/strict";
import { anticipation, attention, bodyFacing } from "./awareness";
import { stridePlan } from "./locomotion";
import { sampleMatch } from "../matchFrame";

const pitch = { frame_len: 47, fps: 10, pitch_length: 105, pitch_width: 68, slot_players: Array.from({ length: 22 }, (_, i) => i + 1) };
const profile = { awareness: 0, offset: 1 };
function scene(frame = 6, flip = false) {
  const frames = new Int16Array(47 * 12).fill(-1);
  const motion = new Uint8Array(66 * 12);
  for (let k = 0; k < 12; k++) {
    // A midfielder last ran right, the ball is arriving from his left.
    frames.set([400 + k * 10, 230, 0], k * 47);
    frames.set([500, 230], k * 47 + 3 + 2 * 6);
    frames.set([500, 255], k * 47 + 3 + 2 * 12);
  }
  const periods = flip ? [0, 1].map((frame) => ({ frame, length_minutes: 45, start_minute: frame * 45 })) : [];
  return sampleMatch(pitch, frames, periods, [], frame, {
    motion,
    ball_state: new Uint8Array(12).fill(1),
    moves: [{ slot: 6, frame: 10, kind: "control", left: true, early_ms: 50 }],
  })!;
}
const delta = (x: number, y: number) => Math.atan2(Math.sin(x - y), Math.cos(x - y));

test("open hips to a pass from behind, mirror after half-time and keep the replay immutable", () => {
  const a = scene(8),
    b = scene(8, true);
  const before = JSON.stringify(a);
  const plan = stridePlan(a, 6, -1)!;
  const mirrored = stridePlan(b, 6, -1)!;
  assert.ok(plan.receive > 0.99);
  assert.ok(Math.abs(delta(plan.yaw, -Math.PI / 2)) < 1);
  assert.ok(Math.cos(plan.yaw) > 0.1);
  assert.ok(Math.abs(Math.cos(plan.yaw - mirrored.yaw) + 1) < 1e-6);
  assert.equal(JSON.stringify(a), before);
});
test("a defender can backpedal, then opens into a sprint without the old 5 m/s snap", () => {
  const f = scene();
  const p = f.coords[12]!;
  p.speed = p.vx = 2;
  assert.ok(Math.sin(bodyFacing(f, 12, 0)) < -0.7);
  for (let k = 21; k <= 70; k++) {
    const prev = bodyFacing(f, 12, 0);
    p.speed = p.vx = k / 10;
    assert.ok(Math.abs(delta(bodyFacing(f, 12, 0), prev)) < 0.15);
  }
  assert.ok(Math.abs(delta(bodyFacing(f, 12, 0), Math.PI / 2)) < 1e-6);
});
test("a pass approaching at the live edge prompts a shoulder check, then gaze returns for control", () => {
  const early = scene(3);
  assert.equal(early.moves.length, 0);
  const a = attention(early, 6, -Math.PI / 2, profile, 0);
  assert.ok(a.chest > 0.3 && a.head > 0.8);
  const close = scene(8);
  const b = attention(close, 6, -Math.PI / 2, profile, anticipation(close, 6));
  assert.ok(Math.abs(b.head) < 0.001 && b.pressure > 0);
  assert.deepEqual(a, attention(early, 6, -Math.PI / 2, profile, 0));
  assert.equal(anticipation(close, 12), 0);
  assert.equal(anticipation(scene(9.6), 6), 0);
});
test("no pre-control pose on a restart, high ball, absent player or a carry", () => {
  const f = scene(8);
  assert.equal(stridePlan(f, 4, -1), undefined);
  f.bz = 2;
  assert.equal(anticipation(f, 6), 0);
  f.bz = 0;
  f.moves[0].kind = "carry";
  assert.equal(anticipation(f, 6), 0);
  f.moves[0].kind = "control";
  f.possession = { phase: "dead", team: 0, carrierIdx: -1 };
  assert.equal(anticipation(f, 6), 0);
  assert.equal(bodyFacing(f, 6, 0), Math.PI / 2);
});
test("a carrier keeps the ball beside his boot and tracks travel at pace", () => {
  const f = scene(9);
  f.carrierIdx = 6;
  f.possession = { phase: "held", team: 0, carrierIdx: 6 };
  f.bm = 49.3;
  assert.ok(Math.abs(delta(bodyFacing(f, 6, 0), -Math.PI / 2)) < 1);
  f.coords[6]!.speed = 6;
  assert.equal(bodyFacing(f, 6, 0), Math.PI / 2);
});

test("a glancing defender checks a nearby opponent, and ignores removed slots", () => {
  const f = scene(3);
  const p = f.coords[12]!;
  const yaw = Math.atan2(f.bm - p.xm, f.bym - p.ym);
  const checking = { offset: 0, awareness: 0 };
  const look = attention(f, 12, yaw, checking, 0);
  assert.ok(look.pressure > 0 && Math.abs(look.head) > 0.5);
  f.coords[6] = null;
  const clear = attention(f, 12, yaw, checking, 0);
  assert.ok(clear.pressure === 0 && Math.abs(clear.head) < 0.01);
});

test("a half-turn keeps the chosen shoulder when the travel angle straddles pi", () => {
  const f = scene();
  const p = f.coords[12]!;
  f.bym = p.ym;
  p.speed = 3.5;
  p.angle = 0.01;
  const a = bodyFacing(f, 12, 0);
  p.angle = -0.01;
  const b = bodyFacing(f, 12, 0, a);
  assert.ok(Math.abs(delta(a, b)) < 0.03);
});

test("a fast receiver opens a shoulder without reversing his run on controls or first-time strikes", () => {
  for (const kind of ["control", "pass", "shot", "cross"] as const) {
    const f = scene(8);
    const p = f.coords[6]!;
    p.speed = p.vx = 6;
    f.bym = p.ym;
    f.moves[0].kind = kind;
    const { yaw, receive } = stridePlan(f, 6, -1)!;
    const look = attention(f, 6, yaw, profile, receive);
    assert.ok(receive > 0.99);
    assert.ok(Math.sin(yaw) > 0.75 && Math.sin(yaw) < 0.9);
    assert.ok(Math.sin(yaw + look.head + look.chest) < 0, "the pass is in the forward visual field");
  }
});

test("a fast live receiver can prepare without a future move", () => {
  const f = scene(8);
  f.total = 9;
  f.moves = [];
  const p = f.coords[6]!;
  p.vx = p.speed = 6;
  f.bm = 47.5;
  f.bym = p.ym;
  assert.equal(anticipation(f, 6), 0, "ball cannot catch the player");
  f.bm = 48.7;
  assert.ok(anticipation(f, 6) > 0);
});

test("a recorded shoulder check uses the target and time on the replay", () => {
  const f = scene(3);
  f.recordedScans = true;
  const yaw = -Math.PI / 2;
  assert.equal(attention(f, 6, yaw, profile, 0).head, 0);
  f.looks.set(6, { target: 12, age: 0.2 });
  assert.ok(attention(f, 6, yaw, profile, 0).head > 0.8);
  assert.equal(attention(f, 6, yaw, profile, 1).head, 0);
  f.looks.set(6, { target: 12, age: 0.55 });
  assert.equal(attention(f, 6, yaw, profile, 0).head, 0);
});

test("shoulder checks survive chunk boundaries and disappear after a turnover", () => {
  const stream = new MatchBuffer(47);
  for (const first of [0, 4]) {
    stream.push({
      first_frame: first,
      frames: new Int16Array(47 * 4),
      ball_state: new Uint8Array(first ? [1, 1, 5, 5] : [1, 1, 1, 1]),
      scans: first ? [[7, 12, 6]] : [[3, 6, 12]],
    });
  }
  const at = (frame: number) => sampleMatch(pitch, stream.frames, [], [], frame, stream)!;
  assert.equal(at(2).looks.size, 0);
  assert.deepEqual(at(5).looks.get(6), { target: 12, age: 0.2 });
  assert.equal(at(6).looks.size, 0);
  assert.equal(at(7).looks.get(12)?.target, 6);
});
