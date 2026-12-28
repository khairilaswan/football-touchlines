import test from "node:test";
import assert from "node:assert/strict";
import type { MatchMove, MatchTrack, PeriodMark } from "../../../types";
import { BEND_REACH, helperSpots, person, Restarts, runOff, type RestartKind } from "./deadBall";
import { sampleMatch } from "./matchFrame";

const L = 105,
  W = 68,
  FPS = 10;
const half: PeriodMark = { frame: 0, start_minute: 0, length_minutes: 45 } as PeriodMark;

interface Case {
  /** Where the ball crosses the line or the whistle goes, and its way there in metres a second. */
  out: [number, number];
  way: [number, number];
  spot: [number, number];
  secs: number;
  taker: number;
  kick: Partial<MatchMove>;
  /** In the goal, not past it. */
  net?: boolean;
}

/** A recording as the engine writes one: play, a dead ball that is put on its spot, and the kick. */
function record(c: Case, tail = 40) {
  const stop = 60,
    live = stop + c.secs * FPS,
    n = live + tail;
  const fine = new Int16Array(141 * n).fill(-1);
  const states = new Uint8Array(n).fill(1);
  states.fill(c.taker < 11 ? 2 : 6, stop, live);
  const hit = live + (c.kick.kind === "pass" || c.kick.kind === "throw" ? 3 : 0);
  const lies: [number, number] = c.net ? [c.out[0] + (c.out[0] > L / 2 ? 1 : -1), c.out[1]] : c.out;
  const at = Array.from({ length: 22 }, (_, i): [number, number] => (i === 0 ? [4, W / 2] : i === 11 ? [L - 4, W / 2] : [20 + (i % 11) * 6, i < 11 ? 14 + (i % 4) * 9 : 18 + (i % 4) * 9]));
  for (let i = 0; i < n * 3; i++) {
    const f = (i - 2) / 3,
      t = (f - stop) / FPS;
    let b: [number, number] = [c.out[0] + c.way[0] * t, c.out[1] + c.way[1] * t];
    if (t > 0) b = f < stop + (c.net ? 340 : 30) ? lies : c.spot;
    if (f > hit) b = [c.spot[0] + (52 - c.spot[0]) * 0.02 * (f - hit), c.spot[1] + (34 - c.spot[1]) * 0.02 * (f - hit)];
    fine.set([Math.round(b[0] * 100), Math.round(b[1] * 100), 0], i * 47);
    at.forEach(([x, y], slot) => {
      // The one who takes it walks over and waits there.
      const far = Math.hypot(c.spot[0] - x, c.spot[1] - y);
      const u = slot === c.taker && !c.net ? Math.max(0, Math.min(1, (t * Math.max(1.8, far / (c.secs - 3))) / far)) : 0;
      fine.set([Math.round((x + (c.spot[0] - x) * u) * 100), Math.round((y + (c.spot[1] - y) * u) * 100)], i * 47 + 3 + 2 * slot);
    });
  }
  const moves: MatchMove[] = [{ kind: "carry", frame: 20, slot: 5, contact: [4000, 3000, 0] } as MatchMove];
  if (c.net) moves.push({ kind: "net", frame: stop + 1, slot: 0, contact: [lies[0] * 100, lies[1] * 100, 40] } as MatchMove);
  moves.push({ frame: hit, early_ms: 30, slot: c.taker, contact: [c.spot[0] * 100, c.spot[1] * 100, 0], speed: 18, surface: "instep", left: false, ...c.kick } as MatchMove);
  const track = { fine, ball_state: states, moves, motion: new Uint8Array(66 * n) } as unknown as MatchTrack;
  return { track, frames: n, stop, live, hit };
}

const CASES: Record<string, Case & { kind: RestartKind }> = {
  "goal kick": { kind: "goal", out: [L + 1, 45], way: [18, 1], spot: [99.5, 39], secs: 27, taker: 11, kick: { kind: "pass", direction: 128 } },
  "short goal kick": { kind: "goal", out: [-1, 20], way: [-14, -2], spot: [5.5, 29], secs: 19, taker: 0, kick: { kind: "pass", direction: 0 } },
  corner: { kind: "corner", out: [L + 1, 60], way: [12, 3], spot: [104.6, 67.6], secs: 30, taker: 7, kick: { kind: "cross", direction: -100 } },
  "corner from the other flag": { kind: "corner", out: [-1, 6], way: [-9, 0], spot: [0.4, 0.4], secs: 21, taker: 16, kick: { kind: "cross", direction: 60 } },
  "throw-in": { kind: "throw", out: [40, -1], way: [3, -11], spot: [40, 0], secs: 15, taker: 3, kick: { kind: "throw", contact: [4000, 0, 200] } },
  "free kick": { kind: "free", out: [70, 30], way: [3, 0], spot: [70.6, 30.2], secs: 26, taker: 8, kick: { kind: "shot", direction: 4 } },
  "far free kick": { kind: "free", out: [70, 30], way: [3, 0], spot: [74, 34], secs: 26, taker: 8, kick: { kind: "pass", direction: 4 } },
  penalty: { kind: "penalty", out: [92, 31], way: [5, 0], spot: [94, 34], secs: 45, taker: 9, kick: { kind: "shot", direction: 0 } },
};

const spot = () => ({ x: 0, y: 0, z: 0 });
function whole(c: Case) {
  const r = record(c);
  const all = new Restarts();
  all.grow(r.track, r.frames, FPS, L, W, [half]);
  return { ...r, spell: all.spells[0], all };
}

for (const [name, c] of Object.entries(CASES)) {
  test(`${name}: the ball gets to its spot without a jump, and is played there when the match says`, () => {
    const { spell, stop, hit } = whole(c);
    assert.equal(spell.kind, c.kind);
    assert.equal(spell.taker, c.taker);
    assert.ok(spell.planned);
    const kick = (hit - 0.3) / FPS;
    assert.ok(Math.abs(spell.time - kick) < 0.001, `kicked at ${spell.time}`);
    const swap = spell.thrown ? spell.thrown.at : -1;
    let last: ReturnType<typeof spot> | undefined;
    for (let t = stop / FPS; t < kick; t += 1 / 60) {
      const b = spot();
      assert.ok(spell.place(t * FPS, b), `no ball at ${t}`);
      assert.ok(b.z > -0.001 && b.z < 9, `at ${b.z.toFixed(2)} m`);
      // Only another ball, out of a ball boy's hands, starts from somewhere else.
      if (last && !(t - 1 / 60 < swap && t >= swap)) {
        const v = Math.hypot(b.x - last.x, b.y - last.y, b.z - last.z) * 60;
        assert.ok(v < 20, `${v.toFixed(0)} m/s at ${(t - stop / FPS).toFixed(2)} s`);
      }
      last = b;
    }
    if (c.kind === "throw") return assert.ok(last!.z > 0.5, "in the hands for the throw");
    assert.ok(Math.hypot(last!.x - c.spot[0], last!.y - c.spot[1]) < 0.02 && last!.z < 0.01, `left at ${last!.x}, ${last!.y}, ${last!.z}`);
  });
}

test("takers stand over the ball to set it down, stay human in pace, and arrive as it is kicked", () => {
  for (const [name, c] of Object.entries(CASES)) {
    if (c.kind === "throw") continue;
    const { spell, stop, hit } = whole(c);
    const me = person(),
      b = spot();
    assert.ok(spell.bends.length + spell.rolls.length > 0, `${name}: nobody places it`);
    for (const bend of spell.bends) {
      if (!spell.person(c.taker, bend.down * FPS, me)) continue;
      spell.place(bend.down * FPS, b);
      const far = Math.hypot(b.x - me.x, b.y - me.y);
      assert.ok(far > 0.2 && far < BEND_REACH + 0.35, `${name}: bends ${far.toFixed(2)} m from the ball`);
      assert.ok(me.speed < 0.7, `${name}: bends at ${me.speed.toFixed(1)} m/s`);
    }
    let quickest = 0;
    for (let f = stop + 1; f < hit - 0.3; f += 0.2) if (spell.person(c.taker, f, me)) quickest = Math.max(quickest, me.speed);
    assert.ok(quickest < 7.5, `${name}: ${quickest.toFixed(1)} m/s`);
    assert.ok(spell.person(c.taker, hit - 0.4, me), name);
    assert.ok(Math.hypot(me.x - c.spot[0], me.y - c.spot[1]) < 0.75, `${name}: kicks from ${Math.hypot(me.x - c.spot[0], me.y - c.spot[1]).toFixed(2)} m`);
  }
});

test("a live match ten seconds ahead never takes back what it has shown, and the ball never jumps in it", () => {
  for (const [name, c] of Object.entries(CASES)) {
    const { track, frames, stop, hit } = record(c);
    const live = new Restarts();
    const shown: { f: number; b: ReturnType<typeof spot> }[] = [];
    let swap = -1;
    for (let f = stop + 1; f < hit - 0.3; f += 0.5) {
      const ready = Math.min(frames, Math.floor(f) + 100);
      live.grow({ ...track, ball_state: track.ball_state!.subarray(0, ready), moves: track.moves!.filter((m) => m.frame < ready) }, ready, FPS, L, W, [half]);
      const s = live.at(f, FPS)!;
      const b = spot();
      // Nobody may be on the way yet, but it is never somebody else.
      assert.ok(s.taker === c.taker || (s.taker < 0 && f < stop + 40), `${name}: ${s.taker} at ${((f - stop) / FPS).toFixed(1)} s`);
      assert.ok(s.place(f, b), name);
      const last = shown[shown.length - 1];
      swap = s.thrown ? s.thrown.at * FPS : -1;
      if (last && !(last.f < swap && f >= swap)) {
        const v = Math.hypot(b.x - last.b.x, b.y - last.b.y, b.z - last.b.z) * 20;
        assert.ok(v < 20, `${name}: ${v.toFixed(0)} m/s at ${((f - stop) / FPS).toFixed(1)} s`);
      }
      shown.push({ f, b });
    }
    const [spell] = live.spells;
    assert.ok(Math.abs(spell.time - (hit - 0.3) / FPS) < 0.001, `${name}: kicked at ${spell.time}`);
    for (const { f, b } of shown) {
      const now = spot();
      spell.place(f, now);
      assert.ok(Math.hypot(now.x - b.x, now.y - b.y, now.z - b.z) < 0.01, `${name}: another place for ${((f - stop) / FPS).toFixed(1)} s`);
    }
  }
});

test("after a goal the keeper who let it in fetches the ball and sends it back to the middle", () => {
  const c: Case = { out: [L + 0.6, 35], way: [16, 0.5], spot: [52.5, 34], secs: 55, taker: 20, kick: { kind: "pass" }, net: true };
  const { spell, stop } = whole(c);
  assert.equal(spell.kind, "kickoff");
  assert.equal(spell.mover, 11);
  const b = spot(),
    me = person();
  const [pick] = spell.bends;
  spell.place(pick.down * FPS, b);
  assert.ok(spell.person(11, pick.down * FPS, me));
  assert.ok(Math.hypot(b.x - me.x, b.y - me.y) < 0.9, "picks it out of the net");
  assert.equal(spell.punt?.slot, 11);
  spell.place(stop + 40 * FPS, b);
  assert.ok(Math.hypot(b.x - 52.5, b.y - 34) < 0.05 && b.z === 0);
});

test("a half that ends on a dead ball leaves nothing behind in the next one", () => {
  const r = record(CASES.corner);
  const next = { ...half, frame: 200, start_minute: 45 } as PeriodMark;
  const all = new Restarts();
  all.grow(r.track, r.frames, FPS, L, W, [half, next]);
  assert.ok(all.at(150, FPS));
  assert.equal(all.at(200, FPS), undefined);
  assert.equal(all.at(230, FPS), undefined);
});

test("a ball runs on over the line and stops at the boards", () => {
  const { path, lost } = runOff({ x: L + 0.1, y: 40, z: 0 }, 20, 2, 0, L, W);
  assert.equal(lost, false);
  assert.ok(path.every((p) => p.x < L + 5.3), "through the boards");
  const end = path[path.length - 1];
  assert.ok(end.x > L + 1, "back on the pitch");
  assert.ok(Math.hypot(end.x - path[path.length - 5].x, end.y - path[path.length - 5].y) < 0.05, "still rolling");
});

test("ball boys wait outside the pitch, on every side of it", () => {
  const spots = helperSpots(L, W);
  for (const s of spots) assert.ok(s.x < 0 || s.x > L || s.z < 0 || s.z > W);
  assert.ok(spots.some((s) => s.x < 0) && spots.some((s) => s.x > L) && spots.some((s) => s.z < 0) && spots.some((s) => s.z > W));
});

test("dead-ball moves change the picture and never the record of the match", () => {
  const c = CASES["goal kick"];
  const { track, frames, stop } = record(c);
  const pitch = { frame_len: 47, fps: FPS, pitch_length: L, pitch_width: W, slot_players: Array.from({ length: 22 }, (_, i) => 100 + i) };
  const data = new Int16Array(47 * frames);
  for (let f = 0; f < frames; f++) for (let k = 0; k < 47; k++) data[f * 47 + k] = Math.round(track.fine![(f * 3 + 2) * 47 + k] / 10);
  const kept = { data: data.slice(), fine: track.fine!.slice(), states: track.ball_state!.slice(), moves: JSON.stringify(track.moves!.filter((m) => m.kind !== "carry")) };
  let moved = 0;
  for (let f = stop; f < frames; f += 3) {
    const seen = sampleMatch(pitch, data, [half], [], f, track)!;
    moved = Math.max(moved, Math.hypot(seen.bm - seen.at(f, 0) / 10, seen.bym - seen.at(f, 1) / 10));
  }
  assert.ok(moved > 1, "the ball is shown somewhere else on its way");
  assert.deepEqual(data, kept.data);
  assert.deepEqual(track.fine, kept.fine);
  assert.deepEqual(track.ball_state, kept.states);
  assert.equal(JSON.stringify(track.moves!.filter((m) => m.kind !== "carry")), kept.moves);
});
