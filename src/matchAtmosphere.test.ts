import assert from "node:assert/strict";
import test from "node:test";
import { anticipation } from "./anticipation";
import { matchdayAt, occasion } from "./matchday";
import { matchPulse } from "./screens/career/live/three/atmosphere";
import { perEnd, reaction, temperament } from "./screens/career/live/three/crowdPoses";
import { selectAngle } from "./screens/career/live/three/director";
import { touchlineResponse } from "./screens/career/live/three/technicalArea";
import type { MatchdayFacts, MatchEvent } from "./types";
import { endEnergy, freshMood, react } from "./voice/supporterMood";

const facts: MatchdayFacts = {
  kind: "league", round: "Week 12", leg: 0, neutral: true, knockout: false,
  continental: false, carried: [0, 0], reputation: [50, 50], races: [null, null],
};
const normal = occasion(facts);
const goal = (minute: number, team = 0): MatchEvent => ({
  team, minute: Math.min(90, minute), stoppage: Math.max(0, minute - 90), frame: minute * 600,
  kind: { type: "goal", scorer: 8, assist: null, penalty: false, own_goal: false },
});
const fourDown = [11, 32, 56, 71].map(m => goal(m, 1));
const profile = (events: MatchEvent[], fixture = normal) => matchdayAt(fixture, events, 95 * 600, 10, []).goal!;

test("a goal is valued at the moment it happens, from the scoring end's perspective", () => {
  const consolation = profile([...fourDown, goal(94)]);
  const pursuit = profile([goal(10, 1), goal(32, 1), goal(80)]);
  const opener = profile([goal(12)]);
  const equaliser = profile([goal(11, 1), goal(94)]);
  const winner = profile([goal(94)]);
  const comeback = profile([...fourDown, goal(75), goal(78), goal(81), goal(89), goal(94)]);
  const insurance = profile([goal(16), goal(87)]);
  const rout = profile([12, 24, 32, 51, 75, 94].map(m => goal(m)));
  assert.deepEqual([consolation, pursuit, opener, equaliser, winner, insurance, rout].map(g => g.kind),
    ["consolation", "pursuit", "go_ahead", "equaliser", "go_ahead", "insurance", "rout"]);
  assert.equal(opener.intensity, 1);
  assert.ok(consolation.intensity < pursuit.intensity && pursuit.intensity < opener.intensity);
  assert.ok(rout.intensity < insurance.intensity && insurance.intensity < opener.intensity);
  assert.ok(opener.intensity < equaliser.intensity && equaliser.intensity < winner.intensity);
  assert.ok(winner.intensity < comeback.intensity && winner.duration > opener.duration);
  assert.ok(winner.peak > equaliser.peak && winner.gain < 1.5);
  assert.equal(profile([goal(94, 1)]).intensity, winner.intensity);
  assert.deepEqual(matchdayAt(normal, [goal(94), goal(95, 1)], 94 * 600, 10, []).goal, winner);
  assert.equal(matchdayAt(normal, [goal(94)], 94 * 600 - 1, 10, []).goal, undefined);
});

test("derby, expectations, aggregate and time remaining change the response", () => {
  const ordinary = profile([goal(94)]);
  assert.ok(profile([goal(94)], occasion(facts, true)).surge > ordinary.surge);
  assert.ok(profile([goal(94)], occasion({ ...facts, reputation: [27, 80] })).intensity > ordinary.intensity);
  assert.ok(profile([goal(94)], occasion({ ...facts, leg: 1 })).intensity < ordinary.intensity);
  const second = occasion({ ...facts, kind: "cup", leg: 2, carried: [4, 0] });
  const aggregate = profile([...fourDown, goal(94)], second);
  assert.equal(aggregate.kind, "go_ahead");
  assert.ok(aggregate.intensity > ordinary.intensity);
  const extra = (m: number) => matchdayAt(normal, [{ ...goal(m), minute: m, stoppage: 0 }], m * 600, 10,
    [{ frame: 90 * 600, start_minute: 90, length_minutes: 15 }]).goal!;
  assert.ok(extra(119).intensity > extra(92).intensity);
});

test("a late winner has a sustained roar, a consolation gets scattered applause and a quiet bench", () => {
  const sample = (events: MatchEvent[], age: number) => {
    const pulse = matchPulse(events, 94 * 600 + age * 10, 10, [], normal);
    const { teams, goal: moment } = pulse.matchday;
    const fans = Array.from({ length: perEnd }, (_, i) => reaction(temperament(i), age, pulse.crowd, 0, teams));
    const sound = react([freshMood(), freshMood()], "goal_home", 0, 94, moment!.lead, teams);
    const bench = touchlineResponse({ kind: "goal", team: 0, age, frame: 94 * 600, goal: moment }, 0, "manager", 1);
    return { fans, sound, bench };
  };
  const loss = sample([...fourDown, goal(94)], 1.5), win = sample([goal(94)], 1.5);
  assert.ok(loss.fans.every(p => p.roar === 0) && loss.fans.some(p => p.clap > 0.7));
  assert.equal(loss.bench?.body.joy, 0);
  assert.equal(loss.sound.answers.length, 0);
  assert.ok(win.sound.intensity > 5 * loss.sound.intensity && win.sound.answers[0].side === 1);
  assert.ok(win.fans.filter(p => p.roar > 0.8).length > perEnd * 0.8);
  assert.ok(sample([goal(94)], 9).fans.filter(p => p.roar > 0.5).length > perEnd * 0.5);
  assert.ok(sample([goal(94)], 31).fans.every(p => p.roar === 0));
});

// The ball and all slots use the raw engine coordinates, before camera flips.
function track(x: (t: number) => number, state = 0, y = (_t: number) => 34, slots: [number, number][] = [], fps = 10) {
  const frame_len = 47, length = fps * 4;
  const frames = new Int16Array(length * frame_len).fill(-1);
  const ball_state = new Uint8Array(length).fill(state);
  for (let i = 0; i < length; i++) {
    const row = i * frame_len, bx = x(i / fps), by = y(i / fps);
    frames.set([Math.round(10 * bx), Math.round(10 * by), 0], row);
    for (const [slot, ahead] of slots) frames.set([Math.round(10 * (bx + ahead)), Math.round(10 * by)], row + 3 + slot * 2);
  }
  return { frames, ball_state, frame_len, pitch_length: 105, pitch_width: 68 };
}
const run = (t: number) => 68 + 8 * t;
const threat = (p: ReturnType<typeof track>) => anticipation(p, 30, 10, 0)[0];

test("anticipation distinguishes a break, a blocked lane, a retreat, a cross and a runner in behind", () => {
  const clear = threat(track(run));
  const crowded = threat(track(run, 0, undefined, [[12, 2], [13, 6]]));
  assert.ok(clear > 0.9 && clear > crowded + 0.32);
  assert.ok(clear > threat(track(t => 104 - 4 * t)) + 0.5);
  assert.ok(clear > threat(track(run, 0, () => 3)) + 0.5);
  assert.ok(threat(track(() => 88, 1, t => 4 + 9 * t)) > threat(track(() => 88, 1, () => 31)) + 0.2);
  const pass = (t: number) => 53 + 10 * t;
  assert.ok(threat(track(pass, 1, undefined, [[8, 6]])) > threat(track(pass, 1)) + 0.1);
  assert.ok(Math.abs(clear - anticipation(track(t => 105 - run(t), 4), 30, 10, 0)[1]) < 1e-6);
  assert.ok(Math.abs(clear - anticipation(track(run, 0, undefined, [], 30), 90, 30, 0)[0]) < 0.04);
});

test("the TV director stays for a decisive goal, skips the consolation cutaway and always yields to live play", () => {
  const angle = (events: MatchEvent[], age: number, bm = 106) => {
    const viewFrame = 94 * 600 + age * 10;
    const pulse = matchPulse(events, viewFrame, 10, [], normal);
    return selectAngle("director", { viewFrame, bm, L: 105, fps: 10 }, pulse, {});
  };
  assert.equal(angle([...fourDown, goal(94)], 2), "portrait");
  assert.equal(angle([...fourDown, goal(94)], 7.5), "broadcast");
  assert.equal(angle([goal(94)], 9.4), "crowd");
  assert.equal(angle([goal(94)], 9.4, 52), "broadcast");
});

test("the crowd cannot tell the outcome of a recorded strike in flight", () => {
  const p = track(run, 1);
  const sample = (on_target: boolean) => matchdayAt(normal, [{
    frame: 27, team: 0, minute: 89, stoppage: 0, kind: { type: "shot", player: 8, xg: 0.4, on_target },
  }], 30, 10, 89, undefined, p);
  assert.deepEqual(sample(false), sample(true));
  p.ball_state[30] = 2;
  assert.ok(sample(false).teams[1].relief > sample(true).teams[1].relief);
});

test("a risky back-pass excites the pressing end only when an opponent is close", () => {
  const back = (t: number) => 39 - 9 * t;
  assert.deepEqual(anticipation(track(back, 1), 30, 10, 0), [0, 0]);
  const risk = anticipation(track(back, 1, undefined, [[13, 1]]), 30, 10, 0);
  assert.ok(risk[1] > 0.6 && risk[0] === 0);
});

test("the build is causal across seeks and cuts, decays after a stoppage and resets at a period boundary", () => {
  const p = track(run);
  const before = anticipation(p, 24.5, 10, 0);
  p.frames.fill(-1, 25 * p.frame_len);
  p.ball_state.fill(2, 25);
  assert.deepEqual(anticipation(p, 24.5, 10, 0), before);
  assert.ok(anticipation(p, 27, 10, 0)[0] < before[0] && anticipation(p, 27, 10, 0)[0] > 0);
  assert.deepEqual(anticipation(p, 38, 10, 0), [0, 0]);
  assert.deepEqual(anticipation(p, 27, 10, 25), [0, 0]);
  assert.deepEqual(anticipation({ ...p, ball_state: undefined }, 24, 10, 0), [0, 0]);
  assert.ok(Math.abs(anticipation(p, 27.999, 10, 0)[0] - anticipation(p, 28, 10, 0)[0]) < 0.001);
});

test("a close late attack brings supporters up in stages and hushes the defending end before any goal", () => {
  const p = track(run);
  const at = (minute: number, play = p) => matchdayAt(normal, [], 30, 10, minute, undefined, play).teams;
  const late = at(89), quiet = at(89, track(() => 53));
  assert.ok(late[0].anticipation > at(5)[0].anticipation && late[1].anxiety > quiet[1].anxiety);
  assert.ok(late[1].dread > 0.85 && late[1].anticipation === 0);
  const bed = (team: typeof late[number]) => endEnergy(freshMood(), 89, 0, team).bed;
  assert.ok(bed(late[0]) > bed(quiet[0]) && bed(late[1]) < bed(quiet[1]));
  const end = (team: number, teams = late) => Array.from({ length: perEnd }, (_, i) =>
    reaction(temperament(i + team * perEnd), 3, [], 0, teams));
  const standing = (people: ReturnType<typeof end>) => people.filter(f => f.up > 0.7).length;
  const partial = standing(end(0, at(89, track(() => 84))));
  assert.ok(standing(end(0)) > partial && partial > standing(end(0, quiet)));
  assert.ok(standing(end(0)) > standing(end(1)));
  assert.ok([...end(0), ...end(1)].every(f => f.roar === 0 && f.tense > 0.8));
});

test("fans on their feet keep their stance until their individual goal or save reaction starts", () => {
  const p = track(run);
  const fans = Array.from({ length: perEnd }, (_, i) => temperament(i));
  for (const event of [goal(89), { ...goal(89, 1), kind: { type: "save" as const, keeper: 11 } }]) {
    event.frame = 30;
    const sample = (frame: number) => {
      const pulse = matchPulse([event], frame, 10, 89, normal, undefined, p);
      return fans.map(fan => reaction(fan, frame / 10, pulse.crowd, 0, pulse.matchday.teams));
    };
    const before = sample(29.99), after = sample(30.1);
    assert.ok(before.filter(pose => pose.up > 0.9).length > perEnd * 0.7);
    assert.ok(after.every((pose, i) => pose.up >= before[i].up - 0.02 && pose.roar === 0));
  }
});
