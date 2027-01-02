import assert from "node:assert/strict";
import test from "node:test";
import { entrance } from "../../../../facilities/estate/dressingRoom";
import { entrants, latch, progress, roomStart, route, visit, walkSeconds } from "./arrival";
import { seating } from "./seats";

const men = seating(Array.from({ length: 11 }, (_, i) => i + 1), [12, 13, 14, 15]).map((seat) => ({ seat }));
const roster = men.map(({ seat }) => ({ id: seat.id, minutes: seat.id <= 11 ? 45 : 0, on_pitch: seat.id <= 11, injured: false, red: false }));

test("room revisits cannot replay the walk but a later break or another match can", () => {
  const match = {};
  const first = visit(match, 0, "half_time", 1);
  assert.equal(visit(match, 0, "pre_match", 0).fresh(), false);
  assert.equal(visit(match, 0, "in_play", 1).fresh(), false);
  assert.ok(first.fresh());
  first.entered();
  assert.equal(visit(match, 0, "half_time", 1).fresh(), false);
  assert.ok(visit(match, 0, "half_time", 2).fresh());
  assert.ok(visit(match, 0, "full_time", 2).fresh());
  assert.ok(visit(match, 1, "half_time", 1).fresh());
  assert.ok(visit({}, 0, "half_time", 1).fresh());
});

test("the escort comes from players still on the pitch, excluding patients and existing pairs", () => {
  const players = roster.map((p) => ({ ...p, red: p.id === 11, injured: p.id === 10 }));
  const lineup = entrants(men, players, new Set([8]));
  assert.ok(lineup.length > 0 && lineup.length <= 3);
  assert.ok(lineup.every((m) => ![8, 10, 11, 12, 13, 14, 15].includes(m.seat.id)));
  assert.equal(entrants(men, players.map((p) => ({ ...p, on_pitch: false })), new Set()).length, 0);
});

test("the manager crosses the real threshold with headroom and no camera jumps", () => {
  let last = progress(0);
  for (let i = 1; i <= 60 * walkSeconds; i++) {
    const p = progress(i / 60);
    assert.ok(Math.hypot(p.x - last.x, p.y - last.y, p.z - last.z) < 0.05);
    if (Math.abs(p.z - entrance.z) < 0.33) {
      assert.ok(p.open > 0.99);
      assert.ok(Math.abs(p.x - entrance.x) < 0.09);
      assert.ok(entrance.height - p.y > 0.38);
    }
    last = p;
  }
  assert.equal(last.x, 0);
  assert.ok(Math.abs(last.z - 3.1) < 1e-6);
  assert.equal(last.settle, 1);
  assert.equal(last.open, 0);
});

test("players take turns at the door, arrive before the walk ends and seek to the same pose", () => {
  for (const n of [1, 2, 3]) {
    const routes = entrants(men, roster, new Set()).slice(0, n).map((m, i) => route(m.seat, i, n));
    for (let i = 0; i <= walkSeconds * 60; i++) {
      const t = i / 60, positions = routes.map((at) => at(t));
      const crossing = positions.filter((p) => Math.abs(p.z - entrance.z) < 0.38);
      assert.ok(crossing.length <= 1, "single file");
      for (const p of crossing) {
        assert.ok(progress(t).open > 0.99);
        assert.ok(Math.abs(p.x - entrance.x) < 0.12);
      }
      for (const p of positions) {
        assert.ok(p.speed >= 0 && p.speed < 1.6);
        assert.ok(Number.isFinite(p.yaw));
      }
    }
    for (const at of routes) {
      const start = at(0);
      assert.equal(at(walkSeconds - 0.01).arrive, 1);
      assert.deepEqual(at(0), start);
    }
  }
});

test("the door cuts off the stadium before room conversation returns", () => {
  assert.equal(progress(0).outside, 1);
  assert.ok(progress(5).outside < progress(2).outside);
  for (let i = 0; i <= 120; i++) {
    const t = latch + (roomStart - latch) * i / 120;
    const p = progress(t);
    assert.equal(p.open, 0);
    assert.equal(p.outside, 0);
    assert.equal(p.inside, 0);
  }
  assert.equal(progress(walkSeconds).inside, 1);
});
