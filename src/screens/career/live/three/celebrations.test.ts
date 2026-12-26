import test from "node:test";
import assert from "node:assert/strict";
import * as T from "three";
import type { MatchEvent, MatchPlayer } from "../../../../types";
import { sampleMatch, type Pitch } from "../matchFrame";
import { skeleton } from "./athlete";
import { celebrationFor, celebrationSeconds, FAVOURITES, party, type Celebration, type GoalContext } from "./celebrations";
import { armbandColour, captains, coldWear } from "./coldWear";
import { kneelHeight, kneelLeg } from "./ik";

const context: GoalContext = { lead: 1, minute: 30, away: false, derby: false, oldClub: false, assisted: true, nth: 1 };
const person = (id: number, attributes: Record<string, number> = {}) => ({ id, attributes }) as MatchPlayer;
const GOAL = 20,
  SCORER = 9,
  MAKER = 4;

const early = (team: number, scorer: number, frame: number): MatchEvent => ({
  minute: 3,
  stoppage: 0,
  team,
  frame,
  kind: { type: "goal", scorer, assist: null, own_goal: false, penalty: false },
});

// A goal at frame 20: the scorer runs to the corner, four team-mates follow.
function match(kind: Partial<Extract<MatchEvent["kind"], { type: "goal" }>> = {}, before: MatchEvent[] = [], minute = 30) {
  const slot_players = Array.from({ length: 22 }, (_, i) => 100 + i);
  const pitch: Pitch = { pitch_length: 105, pitch_width: 68, frame_len: 47, fps: 10, slot_players };
  const him = [92, 24],
    spot = [102, 6];
  const mates = [2, 4, 6, 7].map((slot, k) => ({ slot, at: [80 - k * 3, 20 + k * 7] }));
  let speed = 0;
  const rows: number[] = [];
  const chase = (from: number[], to: number[], step: number) => {
    const d = Math.hypot(to[0] - from[0], to[1] - from[1]);
    if (d < 0.01) return;
    from[0] += ((to[0] - from[0]) / d) * Math.min(d, step);
    from[1] += ((to[1] - from[1]) / d) * Math.min(d, step);
  };
  for (let n = 0; n < 160; n++) {
    if (n > GOAL) {
      const left = Math.hypot(spot[0] - him[0], spot[1] - him[1]);
      speed = Math.min(7.5, speed + 0.6, Math.sqrt(10 * left));
      chase(him, spot, speed / 10);
      for (const { slot, at } of mates) {
        const ring = [him[0] + Math.cos(slot * 0.57) * 1.3, him[1] + Math.sin(slot * 0.57) * 1.3];
        chase(at, ring, Math.min(6.5, Math.max(1.4, Math.hypot(ring[0] - at[0], ring[1] - at[1]) * 1.2)) / 10);
      }
    }
    const spots = Array.from({ length: 22 }, (_, i) =>
      i === SCORER ? him : (mates.find((m) => m.slot === i)?.at ?? (i < 11 ? [6 + i * 4, 34] : [101 - (i - 11) * 5, 40])),
    );
    rows.push(1052, 340, 0, ...spots.flat().map((v) => Math.round(v * 10)));
  }
  const goal: MatchEvent = {
    minute,
    stoppage: 0,
    team: 0,
    frame: GOAL,
    kind: { type: "goal", scorer: 100 + SCORER, assist: 100 + MAKER, own_goal: false, penalty: false, ...kind },
  };
  const events = [...before, goal];
  const people = new Map(pitch.slot_players.map((id) => [id, person(id)]));
  const periods = [
    { frame: -900, start_minute: 0, length_minutes: 45 },
    { frame: 130, start_minute: 45, length_minutes: 45 },
  ];
  const at = (age: number, more = {}) => party(sampleMatch(pitch, rows, periods, events, GOAL + age * 10)!, events, { people, ...more });
  return { at, frame: (age: number) => sampleMatch(pitch, rows, periods, events, GOAL + age * 10)!, people };
}

test("every player keeps a favourite celebration, and a squad shows them all", () => {
  const seen = new Map<Celebration, number>();
  for (let id = 1; id <= 1200; id++) {
    const style = celebrationFor(person(id), { ...context, away: id % 2 === 0, derby: id % 7 === 0 });
    assert.equal(celebrationFor(person(id), { ...context, away: id % 2 === 0, derby: id % 7 === 0 }), style);
    seen.set(style, (seen.get(style) ?? 0) + 1);
  }
  for (const style of FAVOURITES) assert.ok((seen.get(style) ?? 0) > 30, `${style}: ${seen.get(style)}`);
  assert.ok(Math.max(...seen.values()) < 1200 * 0.3);
  // A hat-trick does not repeat the same one three times.
  const hatTrick = [1, 2, 3].map((nth) => celebrationFor(person(7), { ...context, nth }));
  assert.equal(new Set(hatTrick).size, 3);
});

test("character and the goal decide it: old clubs, a deficit, no assist, a hostile ground", () => {
  const fraction = (style: Celebration, attributes: Record<string, number>, goal: Partial<GoalContext> = {}) =>
    Array.from({ length: 400 }, (_, id) => celebrationFor(person(id + 1, attributes), { ...context, ...goal })).filter((s) => s === style)
      .length / 400;
  assert.equal(fraction("quiet", {}, { oldClub: true, lead: -2 }), 1);
  assert.equal(fraction("hurry", {}, { lead: -1 }), 1);
  assert.equal(fraction("point", { teamwork: 95 }, { assisted: false }), 0);
  assert.ok(fraction("point", { teamwork: 95 }) > fraction("point", { teamwork: 20 }) + 0.15);
  assert.ok(fraction("roar", { aggression: 95 }) > fraction("roar", { aggression: 20 }) + 0.15);
  assert.ok(fraction("ear", {}, { away: true, derby: true }) > fraction("ear", {}, { away: true }) + 0.1);
  assert.ok(fraction("ear", {}) < 0.02);
});

test("the party lasts exactly as long as the engine keeps the scorer at the corner", () => {
  const lengths = [[0, 20], [1, 85], [2, 20], [4, 85]].map(([lead, minute]) => celebrationSeconds(lead, minute));
  assert.deepEqual(lengths, [10, 11, 8, 4.8]);
  const m = match();
  assert.equal(m.at(-0.1), undefined);
  assert.ok(m.at(0.1));
  assert.ok(m.at(9.5));
  assert.equal(m.at(10.7), undefined);
  assert.equal(match({ own_goal: true }).at(2), undefined);
  // Four up: a short one, and no arms going up again after it.
  const rout = [1, 2, 3].map((frame) => early(0, 107, frame));
  const spent = match({}, rout).at(6.5)!;
  for (const a of spent.acts.values()) {
    assert.deepEqual([a.joy, a.turn, a.kneel, a.lift], [0, 0, 0, 0]);
    for (const x of a.arms) assert.deepEqual([x.weight, x.grip, x.reach], [0, 0, 0]);
  }
  // Half-time comes at 11 s.
  assert.equal(match({}, [], 85).at(11.05), undefined);
});

test("a pause, a seek and a replay draw the same party, for the scoring side only", () => {
  const m = match();
  for (const age of [0.4, 2.2, 3.17, 5, 8.4]) {
    const once = m.at(age)!;
    m.at(9);
    assert.deepEqual(m.at(age), once);
    assert.ok([...once.acts.keys()].every((slot) => slot < 11));
    for (const act of once.acts.values())
      for (const n of [act.turn, act.kneel, ...act.arms.flatMap((a) => [a.weight, a.grip, a.reach])]) assert.ok(n >= 0 && n <= 1.000001);
  }
});

test("he runs, slides or roars once he slows down, then the first team-mate hugs him", () => {
  const m = match();
  assert.equal(m.at(1.5)!.since, -1);
  const arrival = [...Array(60)].map((_, i) => i / 10).find((age) => m.at(age + 0.01)!.since >= 0)!;
  assert.ok(arrival > 1.5 && arrival < 4.5, String(arrival));
  // Find a player who slides, by standing in for the scorer.
  const slider = Array.from({ length: 500 }, (_, i) => person(i + 1)).find((p) => celebrationFor(p, context) === "slide")!;
  const stand = new Map([[100 + SCORER, { ...slider, id: slider.id } as MatchPlayer]]);
  const on = (age: number) => m.at(age, { people: stand })!;
  assert.equal(on(1).style, "slide");
  assert.equal(on(1.5).acts.get(SCORER)!.kneel, 0);
  assert.ok(on(arrival + 1).acts.get(SCORER)!.kneel > 0.98);
  assert.equal(on(arrival + 4.2).acts.get(SCORER)!.kneel, 0);
  const late = on(arrival + 4.5);
  const f = m.frame(arrival + 4.5);
  const him = f.coords[SCORER]!;
  const gaps = [...late.acts].filter(([slot]) => slot !== SCORER && [2, 4, 6, 7].includes(slot)).map(([slot, a]) => {
    const p = f.coords[slot]!;
    return Math.hypot(p.xm + a.dx - him.xm, p.ym + a.dz - him.ym);
  });
  assert.ok(Math.min(...gaps) > 0.4 && Math.min(...gaps) < 0.55, gaps.join());
  assert.equal(gaps.filter((d) => d < 0.7).length, 1);
  assert.ok(late.acts.get(SCORER)!.arms.every((a) => a.reach > 0.9));
});

test("the camera ahead of the scorer never swings, even when he turns round", () => {
  for (const more of [{}, { returning: [100 + SCORER] }]) {
    const m = match();
    // Every player once, so that every style is filmed.
    for (let id = 1; id < 40; id++) {
      const people = new Map([[100 + SCORER, person(id)]]);
      let last: number | undefined;
      for (let age = 0.8; age < 9; age += 1 / 30) {
        const { view } = m.at(age, { people, ...more })!;
        if (last !== undefined) assert.ok(Math.abs(Math.atan2(Math.sin(view - last), Math.cos(view - last))) < 0.045, `${id} at ${age}`);
        last = view;
      }
    }
  }
});

test("an old club gets raised palms, and a side still behind hurries back", () => {
  const quiet = match().at(5, { returning: [100 + SCORER] })!;
  assert.equal(quiet.style, "quiet");
  assert.ok([...quiet.acts.values()].every((a) => a.lift === 0));
  const conceded = [1, 2].map((frame) => early(1, 115, frame));
  assert.equal(match({}, conceded).at(5)!.style, "hurry");
});

test("kneeling puts both knees and shins on the grass whatever the build", () => {
  for (const [scale, leg] of [[0.94, 1.04], [1, 1], [1.07, 0.96]]) {
    const { bones } = skeleton();
    bones[0].scale.setScalar(scale);
    for (const i of [3, 9]) {
      bones[i].scale.setScalar(leg);
      bones[i + 2].scale.setScalar(1 / leg);
      kneelLeg(bones[i], bones[i + 1], bones[i + 2], i === 9 ? 1 : -1, 1);
    }
    bones[0].position.y = kneelHeight({ leg, scale });
    bones[0].updateMatrixWorld(true);
    for (const i of [3, 9]) {
      const knee = new T.Vector3().setFromMatrixPosition(bones[i + 1].matrixWorld),
        ankle = new T.Vector3().setFromMatrixPosition(bones[i + 2].matrixWorld),
        toe = new T.Vector3(0, -0.086, 0.185).applyMatrix4(bones[i + 2].matrixWorld);
      assert.ok(knee.y > 0.02 && knee.y < 0.09, `knee ${knee.y}`);
      assert.ok(Math.abs(ankle.y - knee.y) < 0.06 && ankle.z < knee.z - 0.35);
      assert.ok(toe.z < ankle.z);
    }
  }
});

test("long sleeves follow the weather, and keepers always wear them", () => {
  const squad = (temperature: number, weather = "clear") => {
    const wear = Array.from({ length: 400 }, (_, id) => coldWear(id + 1, false, false, { temperature, weather }));
    return { sleeves: wear.filter((w) => w.sleeves).length / 400, gloves: wear.filter((w) => w.gloves).length / 400, wear };
  };
  assert.equal(squad(16).sleeves, 0);
  assert.ok(squad(8).sleeves > 0.2 && squad(8).sleeves < 0.5);
  assert.ok(squad(0).sleeves > 0.7 && squad(0).sleeves < 0.95);
  assert.ok(squad(0, "snow").gloves > squad(0).gloves && squad(8).gloves === 0);
  assert.ok(squad(0).wear.every((w) => w.sleeves || !w.gloves));
  assert.deepEqual(coldWear(3, true, false, { temperature: 30, weather: "clear" }), { sleeves: true, gloves: false });
  // Older recordings have no weather details.
  assert.equal(coldWear(3, false, false).sleeves, false);
});

test("the armband stays with the captain and passes to a leader when he goes off", () => {
  const people = new Map(Array.from({ length: 22 }, (_, i) => [100 + i, person(100 + i, { leadership: 40 + i })]));
  const coords = Array.from({ length: 22 }, () => ({}) as never);
  const slots = Array.from({ length: 22 }, (_, i) => 100 + i);
  assert.deepEqual(captains({ slots, coords }, [103, undefined], people), [3, 21]);
  slots[3] = 500;
  assert.deepEqual(captains({ slots, coords }, [103, undefined], people), [10, 21]);
  coords[10] = null as never;
  assert.deepEqual(captains({ slots, coords }, [103, 111], people), [9, 11]);
  for (const [shirt, trim] of [["#f2d22e", "#111111"], ["#ffffff", "#1d4fa8"], ["#c8202f", "#ffffff"], ["#14161a", "#f2d22e"]]) {
    const [band] = armbandColour(shirt, trim);
    assert.notEqual(band.toLowerCase(), shirt);
    assert.notEqual(band.toLowerCase(), trim);
  }
});
