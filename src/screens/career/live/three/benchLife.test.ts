import assert from "node:assert/strict";
import test from "node:test";
import type { MatchEvent } from "../../../../types";
import { goalReaction } from "../../../../goalReaction";
import { occasion } from "../../../../matchday";
import { matchPulse } from "./atmosphere";
import { benchResponse, benchState, type Cue } from "./technicalArea";

const periods = [
  { frame: 0, start_minute: 0, length_minutes: 45 },
  { frame: 28200, start_minute: 45, length_minutes: 45 },
  { frame: 57000, start_minute: 90, length_minutes: 15 },
];
const clock = (viewFrame: number) => ({ periods, viewFrame, fps: 10 });
const pulse = (frame: number, events: MatchEvent[] = []) => matchPulse(events, frame, 10, periods);
const still = { tension: 0, start: 0, watch: 0 };
const lineup = Array.from({ length: 15 }, (_, n) => 101 + n);

test("attack builds in waves, without celebrating a strike or learning a later goal", () => {
  const scene = pulse(500);
  scene.matchday.teams[0].anticipation = 0.57;
  const state = benchState(clock(500), scene, 0);
  const men = lineup.map((id) => benchResponse(undefined, 0, "sub", id, state)!);
  assert.ok(men.some((r) => r.stand > 0.95));
  assert.ok(men.some((r) => r.stand < 0.1));
  assert.ok(men.every((r) => r.body.lean > 0 && !r.body.joy));
  assert.equal(benchResponse(undefined, 0, "sub", 101, still), undefined);
  assert.deepEqual(benchState(clock(500), pulse(500, [{ team: 1, frame: 620, minute: 2, stoppage: 0,
    kind: { type: "goal", scorer: 32, own_goal: false, penalty: false, assist: null } }]), 0), still);
});

test("the lead-in keeps spectators on the bench upright until they can see the outcome", () => {
  const prior = pulse(30), now = pulse(31);
  prior.matchday.teams[1].anticipation = 0.94;
  now.crowd.push({ age: 0.15, type: "save", team: 0, release: 1, leadIn: prior.matchday.teams });
  assert.equal(benchState(clock(31), now, 1).tension, 0.94);
  now.crowd[0].age = 1.6;
  assert.equal(benchState(clock(46), now, 1).tension, 0);
});

test("a manager glances at his watch only in a close, quiet stoppage-time moment, including extra time", () => {
  for (const frame of [27024, 55224, 66024]) {
    const p = pulse(frame);
    const read = () => benchState(clock(frame), p, 0);
    assert.ok(read().watch > 0.9);
    assert.ok(benchResponse(undefined, 0, "manager", -100, read())!.body.nod > 0.4);
    assert.equal(benchResponse(undefined, 0, "sub", 1, read()), undefined);
    p.matchday.teams[0].dread = 0.8;
    assert.equal(read().watch, 0);
    p.matchday.teams[0].dread = 0;
    p.matchday.teams[0].lead = 3;
    assert.equal(read().watch, 0);
  }
  assert.equal(benchState(clock(26999), pulse(26999), 0).watch, 0);
  assert.equal(benchState(clock(28201), pulse(28201), 0).watch, 0);
});

test("the second wave is reserved for a decisive goal, and the losing manager is stunned", () => {
  const late = goalReaction(occasion(undefined, true), 0, 5514, 1, 1, 0, 0);
  const cue: Cue = { kind: "goal", team: 0, age: 3.5, frame: 55140, goal: late };
  const win = benchResponse(cue, 0, "sub", 101, still)!;
  assert.ok(win.stand > 0.99 && win.body.joy > 0.9);
  assert.ok(Math.abs(win.body.twist ?? 0) > 0.2);
  const lost = benchResponse(cue, 1, "manager", -101, still)!;
  assert.equal(lost.body.joy, 0);
  assert.ok(!lost.body.arms.some((arm) => arm.hold === "clap"));
  const lone = { ...cue, goal: goalReaction(occasion(), 0, 5514, -3, 4, 0, 0) };
  assert.ok(lineup.every((id) => !benchResponse(lone, 0, "sub", id, still)));
});

test("the correct seat changes hands on a double substitution, a substitute coming off, and a rewind", () => {
  const sub = (frame: number, off: number, on: number): MatchEvent =>
    ({ frame, minute: 60, stoppage: 0, team: 0, kind: { type: "substitution", on, off } });
  const events: MatchEvent[] = [
    { frame: 30194, minute: 60, stoppage: 0, team: 0, kind: { type: "injury", player: 4 } },
    sub(30200, 4, 14), sub(30200, 5, 15), sub(36000, 15, 16),
  ];
  assert.equal(pulse(30199, events).returns.size, 0);
  const last = pulse(36300, events);
  assert.deepEqual(last.returns.get(14), { id: 4, frame: 30200, injured: true });
  assert.equal(last.returns.get(15)?.id, 5);
  assert.equal(last.returns.get(16)?.id, 15);
  assert.equal(pulse(30200, events).returns.has(16), false);
  assert.equal(pulse(30199, events).returns.size, 0);
  assert.ok(benchResponse(undefined, 0, "sub", 5, still, 2)!.body.upset! > 0.7);
  assert.equal(benchResponse(undefined, 0, "sub", 5, still, 15), undefined);
});

test("busy staff hands are protected while the play is building", () => {
  for (const team of [0, 1]) {
    for (const role of ["assistant", "analyst", "physio"] as const) {
      const r = benchResponse(undefined, team, role, 41, { ...still, tension: 0.9 })!;
      assert.ok(r.body.lean > 0);
      assert.ok(r.body.arms.every((a) => a.weight === 0 && a.grip === 0));
    }
  }
});
