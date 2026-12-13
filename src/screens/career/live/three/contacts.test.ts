import assert from "node:assert/strict";
import test from "node:test";
import type { MatchMove } from "../../../../types";
import { sampleMatch } from "../matchFrame";
import { netHit, netStretch, ballResponse } from "../impacts";
import { isStrike } from "../tracking";
import { selectStride, stridePlan } from "./locomotion";
import { clipFor, keeperCatch } from "./clips";
import { closestTouch } from "./ik";
import { release, interception } from "./motion";

function sample(moves: MatchMove[], frame = 5) {
  const pitch = { frame_len: 47, pitch_length: 105, pitch_width: 68, slot_players: Array.from({ length: 22 }, (_, i) => i + 1), fps: 10 };
  return sampleMatch(pitch, new Int16Array(470), [], [], frame, { moves, motion: new Uint8Array(660) })!;
}

test("stride search covers every heading, uses future pace and tolerates a live chunk boundary", () => {
  for (let i = 0; i < 8; i++) {
    const a = (i * Math.PI) / 4,
      x = 3.4 * Math.sin(a),
      z = 3.4 * Math.cos(a);
    assert.equal(selectStride(x, z, x, z).direction, i);
  }
  assert.ok(selectStride(0, 3.4, 0, 7.6).pace > selectStride(0, 3.4, 0, 0).pace);
  const p = stridePlan(sample([], 9), 2, -1)!;
  assert.ok(Number.isFinite(p.length) && Number.isFinite(p.yaw));
});

test("a sole roll is a foot target but does not launch a strike or kick sound", () => {
  const m: MatchMove = { kind: "carry", control: "roll", left: true, surface: "sole", slot: 9, frame: 5, contact: [3200, 2200, 0] };
  const f = sample([m]);
  assert.equal(isStrike(m), false);
  assert.equal(release(f, 9), undefined);
  assert.equal(closestTouch(f, 9), m);
  assert.equal(clipFor(f, m, 1), "soleRoll");
  assert.equal(clipFor(f, { ...m, control: "drag" }, 1), "dragBack");
});

test("a keeper can reset after a dive, take a step, or punch without catching", () => {
  const dive: MatchMove = { slot: 0, kind: "dive", save: "extension", frame: 2 };
  const set: MatchMove = { slot: 0, kind: "keeper_set", save: "step", frame: 4 };
  const step: MatchMove = { ...dive, save: "step", frame: 5 };
  const punch: MatchMove = { ...step, kind: "keeper_touch", save: "punch", surface: "glove" };
  assert.ok(interception(sample([dive]), [], 0));
  const f = sample([dive, set, step, punch]);
  assert.equal(interception(f, [], 0), undefined);
  assert.equal(clipFor(f, set, 0), "splitStep");
  assert.equal(clipFor(f, punch, 2), "punch");
  assert.equal(keeperCatch(f, punch), false);
  assert.equal(keeperCatch(f, { ...punch, save: "smother" }), true);
});

test("net displacement travels out from the impact point, mirrors after half-time and respects ties", () => {
  const m: MatchMove = { kind: "net", frame: 5, slot: 8, early_ms: 50, contact: [10710, 3600, 130], speed: 26 };
  assert.equal(netHit(m, 4, 10, 105, 68, false), undefined);
  const hit = netHit(m, 5, 10, 105, 68, false)!;
  const flip = netHit(m, 5, 10, 105, 68, true)!;
  assert.equal(hit.side, 1);
  assert.equal(flip.side, 0);
  assert.equal(hit.across, -flip.across);
  assert.ok(netStretch(hit, hit.depth, hit.height, hit.across) > 0.4);
  assert.equal(netStretch(hit, hit.depth, hit.height, 0), 0);
  assert.notEqual(netStretch({ ...hit, age: 0.19 }, hit.depth, hit.height, 0), 0);
  assert.equal(netStretch({ ...hit, age: 0.4 }, 0, hit.height, hit.across), 0);
  assert.equal(closestTouch(sample([m]), 8), undefined);
});

test("ball squash is transient and spin changes only after the impact", () => {
  const m: MatchMove = {
    kind: "bounce",
    slot: 6,
    frame: 5,
    early_ms: 50,
    speed: 24,
    spin: [1, 9, 4],
    surface: "grass",
    contact: [1300, 3400, 0],
  };
  assert.equal(ballResponse([m], 4.4, 10).omega, undefined);
  const hit = ballResponse([m], 4.5, 10);
  assert.equal(hit.squash, 0.16);
  assert.equal(hit.axis, "y");
  assert.deepEqual(hit.omega, m.spin);
  assert.equal(ballResponse([m], 5, 10).squash, 0);
});
