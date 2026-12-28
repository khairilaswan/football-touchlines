import assert from "node:assert/strict";
import test from "node:test";
import type { MatchEvent } from "../../../../types";
import { athleteGeometry } from "./athlete";
import { matchPulse } from "./atmosphere";
import { selectAngle, lead, followSlot } from "./director";
import { apertureFor, gradeFor, occlusionSamples } from "./lens";
import { playerLevel, presets } from "./quality";
import { teamCodes, tvClock } from "./television";
import { trafficMap } from "./wear";
import { ballMesh } from "./pitch";
import { WALKOUT_LINEUP_END, WALKOUT_PROCESSION_END } from "../walkoutBeats";
import { readFileSync } from "node:fs";

test("close-up through economical meshes share morph order and valid skinning", () => {
  let morphs: string[] | undefined;
  for (const [level, min, max] of [
    [-1, 80000, 120000],
    [0, 35000, 60000],
    [1, 12000, 25000],
    [2, 3000, 8000],
    [3, 800, 2200],
  ]) {
    const g = athleteGeometry(level);
    const triangles = g.index!.count / 3;
    assert.ok(triangles >= min && triangles <= max);
    const names = g.morphAttributes.position!.map((a) => a.name);
    morphs ??= names;
    assert.deepEqual(morphs, names);
    assert.equal(g.attributes.region.count, g.attributes.position.count);
    assert.ok(g.index!.array.every((i) => i < g.attributes.position.count));
    assert.ok(g.attributes.skinIndex.array.every((i) => i < 23));
    g.dispose();
  }
  assert.equal(playerLevel(300, 2, 0), -1);
  assert.equal(playerLevel(242, 2, -1), -1);
  assert.equal(playerLevel(242, 2, 0), 0);
  assert.equal(playerLevel(300, 1, 0), 0);
  assert.equal(playerLevel(12, 0, 2), 3);
});
test("match cameras keep deep focus and every preset and weather gets a grade", () => {
  // A blurred crowd reads as a model stadium; only close shots of people blur.
  for (const mode of ["broadcast", "touchline", "follow", "end", "goalLine", "aerial", "crowd"] as const) assert.equal(apertureFor(mode), 0);
  assert.equal(apertureFor("managerPov"), 0);
  assert.equal(apertureFor("managerPov", 12), 0);
  assert.ok(apertureFor("managerPov", 1.8) > apertureFor("managerPov", 3.5));
  // A free camera blurs the stands only right in front of a player.
  assert.equal(apertureFor("freeDrone"), 0);
  assert.equal(apertureFor("freeDrone", 9), 0);
  assert.ok(apertureFor("freeDrone", 3) > 1 && apertureFor("freeDrone", 3) < apertureFor("portrait"));
  assert.ok(apertureFor("portrait") > 0 && apertureFor("dugout") > 0);
  assert.deepEqual(
    (Object.keys(presets) as (keyof typeof presets)[]).map((q) => occlusionSamples(presets[q])),
    [0, 8, 12, 16],
  );
  for (const night of [false, true])
    for (const weather of ["clear", "overcast", "rain", "snow"]) {
      const g = gradeFor(night, weather);
      assert.ok(g.exposure > 0.9 && g.exposure < 1.1 && g.saturation > 0.8 && g.saturation < 1.1);
      for (let c = 0; c < 3; c++) assert.ok(g.lift[c] >= 0 && g.lift[c] < 0.02 && Math.abs(g.gain[c] - 1) < 0.05);
    }
  assert.ok(gradeFor(false, "rain").saturation < gradeFor(false, "clear").saturation);
});
const periods = [
  { frame: 0, start_minute: 0, length_minutes: 45 },
  { frame: 28200, start_minute: 45, length_minutes: 45 },
];
test("turf traffic is idempotent, follows changes of ends and rewinds exactly", () => {
  const traffic = trafficMap(105, 68);
  const frame = { periods, fps: 10, f0: 0, at: (_: number, k: number) => (k === 3 ? 104 : k === 4 ? 400 : -1) };
  const data = traffic.map.image.data;
  traffic.advance(frame);
  const initial = data.slice();
  assert.equal(initial.filter((v) => v > 0).length, 9);
  traffic.advance(frame);
  assert.deepEqual(data, initial);
  traffic.advance({ ...frame, f0: 28200 });
  assert.equal(data.filter((v) => v > 0).length, 18);
  traffic.advance(frame);
  assert.deepEqual(data, initial);
  traffic.map.dispose();
});
const e = (frame: number, team: number, kind: MatchEvent["kind"]): MatchEvent => ({ frame, team, kind, minute: 1, stoppage: 0 });
const goal = e(60, 1, { type: "goal", scorer: 13, penalty: false, own_goal: false, assist: null });
test("stats, substitutions and reactions cannot reveal later play", () => {
  const events = [
    e(10, 0, { type: "shot", player: 5, xg: 0.27, on_target: true }),
    e(12, 1, { type: "save", keeper: 12 }),
    goal,
    e(90, 0, { type: "yellow", player: 3 }),
    e(92, 1, { type: "substitution", off: 13, on: 55 }),
    e(120, 2, { type: "kickoff" }),
  ];
  const early = matchPulse(events, 14, 10, 1);
  assert.deepEqual(early.score, [0, 0]);
  assert.deepEqual(early.xg, [0.27, 0]);
  assert.equal(early.reaction, 1);
  assert.equal(early.used.size, 0);
  const late = matchPulse(events, 100, 10, 1);
  assert.deepEqual(late.score, [0, 1]);
  assert.equal(late.used.has(55), true);
  assert.equal(matchPulse(events, 130, 10, 1).goal, undefined);
  assert.deepEqual(matchPulse(events, 14, 10, 1), early);
});
test("late departures accrue to the losing end and never change recorded attendance", () => {
  const events = [goal, { ...goal, frame: 600 }, { ...goal, frame: 980 }];
  assert.deepEqual(matchPulse(events, 42000, 10, 70).departures, [0, 0]);
  const late = matchPulse(events, 53400, 10, 89);
  assert.ok(late.departures[0] > 0.2 && late.departures[1] < 0.02);
});
test("TV reactions require a goal stoppage, respect empty stands and release immediately", () => {
  const shot = (viewFrame: number, bm = -1, fans = true) =>
    selectAngle("director", { viewFrame, bm, L: 105, fps: 10 }, matchPulse([goal], viewFrame, 10, 1), {}, fans);
  assert.equal(shot(55), "broadcast");
  assert.equal(shot(78), "portrait");
  assert.equal(shot(110), "portrait"); // the celebration at the corner
  assert.equal(shot(124), "dugout");
  assert.equal(shot(138), "crowd");
  assert.equal(shot(138, -1, false), "broadcast");
  assert.equal(shot(98, 52.5), "broadcast");
  assert.equal(shot(150), "broadcast");
});
test("offside review overrides the clip editor and manual camera choices stay fixed", () => {
  const f = { viewFrame: 20, bm: 10, L: 105, fps: 10 };
  const p = matchPulse([], 0, 10, 1);
  const opts = { clip: { from: 0, to: 100 } };
  assert.equal(selectAngle("director", f, p, opts), "broadcast");
  assert.equal(selectAngle("director", { ...f, viewFrame: 50 }, p, opts), "touchline");
  assert.equal(selectAngle("director", { ...f, viewFrame: 86 }, p, opts), "goalLine");
  const review = { ...opts, offside: { line: 92, pass: 25, player: 5 } };
  assert.equal(selectAngle("director", f, p, review), "aerial");
  assert.equal(selectAngle("end", f, p, review), "end");
  assert.equal(selectAngle("director", f, p, { intro: 0 }), "procession");
  assert.equal(selectAngle("director", f, p, { intro: WALKOUT_PROCESSION_END }), "photo");
  assert.equal(selectAngle("director", f, p, { intro: WALKOUT_LINEUP_END }), "broadcast");
  assert.equal(selectAngle("broadcast", f, p, { introMode: "stadium_pan", intro: 2 }), "stadium_pan");
  assert.equal(selectAngle("broadcast", f, p, { introMode: "walkout", intro: 1.5 }), "procession");
  assert.equal(selectAngle("broadcast", f, p, { introMode: "walkout", intro: WALKOUT_PROCESSION_END + 0.5 }), "photo");
  assert.equal(selectAngle("broadcast", f, p, { introMode: "walkout", intro: WALKOUT_LINEUP_END + 0.5 }), "huddle");
});
test("predictive pan ignores resets, bounds the lead and never looks ahead", () => {
  const f = {
    fps: 10,
    f0: 56,
    viewFrame: 56.2,
    bm: 12,
    bym: 15,
    fx: (x: number) => x,
    fy: (z: number) => z,
    at: (frame: number, k: number) => {
      assert.ok(frame < 56);
      return k ? 150 : 40;
    },
  };
  assert.equal(lead(f).x, 4);
  assert.equal(lead({ ...f, bm: 75 }).x, 0);
  assert.equal(followSlot({ slots: [1], coords: [null], bm: 0, bym: 0, carrierIdx: 0 }, 1), -1);
});
test("broadcast time honours stoppage and resets to the next period", () => {
  const clock = (viewFrame: number) => tvClock({ viewFrame, fps: 10, periods });
  assert.equal(clock(0), "00:00");
  assert.equal(clock(26999), "44:59");
  assert.equal(clock(27640), "45+01:04");
  assert.equal(clock(28200), "45:00");
  assert.deepEqual(teamCodes("Manchester Town", "Manchester City"), ["MAT", "MAC"]);
});

test("each competition keeps one ball design, and a snow ball is orange", () => {
  const design = (ball: ReturnType<typeof ballMesh>) => {
    const { ballAccent, ballSecond, ballStyle } = ball.userData.design;
    return [ballAccent.value.getHexString(), ballSecond.value.getHexString(), ballStyle.value.x, ballStyle.value.y];
  };
  assert.deepEqual(design(ballMesh(false, 14)), design(ballMesh(false, 14)));
  const designs = new Set([1, 2, 3, 4, 5, 6, 7, 8].map((id) => design(ballMesh(false, id)).join()));
  assert.ok(designs.size >= 4, "competitions should not all share a ball");
  assert.equal((ballMesh(true, 14).material as { color: { getHexString(): string } }).color.getHexString(), "ff6a10");
});

test("the front-row fan sheet holds twelve fans in five poses", () => {
  // WebP extended header: canvas width and height minus one, 24-bit little endian.
  const bytes = readFileSync(new URL("./maps/fans.webp", import.meta.url));
  assert.equal(bytes.toString("ascii", 12, 16), "VP8X");
  const size = (at: number) => 1 + (bytes[at] | (bytes[at + 1] << 8) | (bytes[at + 2] << 16));
  assert.deepEqual([size(24), size(27)], [12 * 192, 5 * 340]);
});
