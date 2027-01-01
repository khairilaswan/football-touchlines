import assert from "node:assert/strict";
import test from "node:test";
import type { MatchdayFacts, MatchEvent, PeriodMark } from "./types";
import { matchdayAt, matchOccasion, occasion, type Matchday } from "./matchday";
import { endEnergy, freshMood, react } from "./voice/supporterMood";
import { spirits } from "./screens/career/live/dressing/mood";
import { matchPulse } from "./screens/career/live/three/atmosphere";
import { perEnd, reaction, temperament } from "./screens/career/live/three/crowdPoses";
import { touchlineResponse } from "./screens/career/live/three/technicalArea";

const fixture = (overrides: Partial<MatchdayFacts> = {}): MatchdayFacts => ({
  kind: "league", round: "Matchday 24", leg: 0, neutral: true, knockout: false, continental: false,
  carried: [0, 0], reputation: [50, 50], races: [null, null], ...overrides,
});
const fps = 10;
const event = (minute: number, team: number, kind: MatchEvent["kind"]): MatchEvent =>
  ({ frame: Math.round(minute * 60 * fps), minute: Math.floor(minute), stoppage: 0, team, kind });
const goal = (minute: number, team = 0) =>
  event(minute, team, { type: "goal", scorer: 8, assist: null, penalty: false, own_goal: false });
const shot = (minute: number, team = 0) => event(minute, team, { type: "shot", player: 8, on_target: true, xg: 0.38 });
const at = (minute: number, events: MatchEvent[], facts = fixture()) =>
  matchdayAt(occasion(facts), events, minute * 60 * fps, fps, []);

test("fixture stakes distinguish a final, semi, quarter, rivalry, first leg and a run-in for one side", () => {
  const importance = (round: string) => occasion(fixture({ round, kind: "cup", knockout: true })).importance[0];
  assert.ok(importance("Final") > importance("Semi-final"));
  assert.ok(importance("Semi-final") > importance("Quarter-final"));
  const normal = occasion(fixture()).importance[0];
  assert.ok(occasion(fixture({ kind: "friendly" })).importance[0] < normal);
  assert.ok(occasion(fixture(), true).importance[0] > normal);
  assert.ok(occasion(fixture({ leg: 2 })).importance[0] > occasion(fixture({ leg: 1 })).importance[0]);
  for (const prize of ["title", "survival", "promotion", "playoff"] as const) {
    const race = occasion(fixture({ races: [{ prize, remaining: 1, gap: -1 }, null] }));
    assert.ok(race.importance[0] > 0.9 && race.importance[1] === normal);
  }
  assert.deepEqual(matchOccasion(), occasion());
});

test("expectation changes disappointment and surprise without changing the score", () => {
  assert.deepEqual(occasion(fixture()).expectation, [0.5, 0.5]);
  assert.ok(occasion(fixture({ neutral: false })).expectation[0] > 0.5);
  const upset = fixture({ reputation: [25, 80] }), expected = fixture({ reputation: [80, 25] });
  const events = [goal(81), event(90, 2, { type: "full_time" })];
  const a = at(90, events, upset), b = at(90, events, expected);
  assert.deepEqual(a.score, b.score);
  assert.ok(a.teams[0].euphoria > b.teams[0].euphoria);
  assert.ok(a.teams[1].frustration > b.teams[1].frustration);
  assert.equal(a.teams[1].comeback, 0);
  assert.equal(a.teams[0].anxiety, 0);
});

test("belief responds to clock, deficit, momentum, manpower and fading chances", () => {
  const losing = [goal(10, 1)], push = [...losing, shot(79), shot(80)];
  const quiet = at(80, losing).teams[0], pressing = at(80, push).teams[0];
  assert.ok(quiet.hope < at(35, losing).teams[0].hope);
  assert.ok(quiet.hope > at(80, [...losing, goal(50, 1)]).teams[0].hope);
  assert.ok(pressing.hope > quiet.hope && pressing.excitement > quiet.excitement);
  assert.ok(at(89, push).teams[0].momentum < pressing.momentum);
  const ten = at(80, [...losing, event(79, 0, { type: "red", player: 3 })]).teams[0];
  assert.ok(ten.anger > quiet.anger && ten.hope < quiet.hope);
  assert.ok(at(80, [...losing, event(79, 1, { type: "red", player: 3 })]).teams[0].hope > quiet.hope);
  assert.ok(at(80, [event(79, 0, { type: "save", keeper: 1 })]).teams[0].relief > 0);
});

test("a 1–4 consolation, a stoppage-time winner and a 1–4 aggregate win reach the same consumers", () => {
  const four = [12, 30, 54, 71].map(m => goal(m, 1));
  const consolation = [...four, goal(92)];
  const tie = fixture({ kind: "cup", knockout: true, round: "Semi-final", leg: 2, carried: [4, 0] });
  const loss = at(92, consolation), winner = at(92, [goal(92)]), qualified = at(92, consolation, tie);
  assert.deepEqual(qualified.score, [1, 4]);
  assert.deepEqual(qualified.aggregate, [5, 4]);
  assert.ok(loss.teams[0].hope < 0.02 && loss.teams[0].euphoria < 0.12);
  assert.ok(winner.teams[0].euphoria > 0.7 && qualified.teams[0].euphoria > 0.9);
  assert.equal(qualified.teams[0].comeback, null);
  const roar = (day: Matchday) => react([freshMood(), freshMood()], "goal_home", 0, 90, day.teams[0].lead, day.teams).intensity;
  assert.ok(roar(winner) > 4 * roar(loss) && roar(qualified) > 4 * roar(loss));
  const fans = Array.from({ length: perEnd }, (_, i) => temperament(i));
  const standing = (day: Matchday) => fans.filter(fan =>
    reaction(fan, 2, [{ team: 0, type: "goal", release: 1, age: 2 }], 0, day.teams).up > 0.8).length;
  assert.ok(standing(loss) > 0 && standing(loss) < perEnd * 0.12);
  assert.ok(standing(winner) > perEnd * 0.9);
  assert.ok(standing(qualified) > 3 * standing(loss));
  const whistle = [...consolation, event(93, 2, { type: "full_time" })];
  const room = (day: Matchday) => spirits({ phase: "full_time", lead: -3, emotion: day.teams[0] }, 0, 0);
  assert.ok(room(at(93, whistle)) < -0.6 && room(at(93, whistle, tie)) > 0.5);
  const cue = { kind: "goal" as const, team: 0, frame: 42, age: 1, comeback: loss.teams[0].comeback! };
  assert.equal(touchlineResponse(cue, 0, "manager", 1)?.body.joy, 0);
  assert.equal(touchlineResponse(cue, 0, "physio", 5), undefined);
});

test("revived pressure keeps people in seats without undoing earlier departures", () => {
  const defeat = [goal(23, 1), goal(63, 1)];
  const revival = [...defeat, shot(82), shot(83), shot(84), goal(86)];
  const earlier = at(82, defeat), all = at(89, defeat), revived = at(89, revival);
  assert.ok(earlier.departures[0] > 0 && earlier.departures[0] <= revived.departures[0]);
  assert.ok(revived.departures[0] < all.departures[0]);
  assert.ok(at(89, revival.slice(0, -1)).departures[0] < all.departures[0]);
  assert.ok(at(89, defeat, fixture({ leg: 1 })).departures[0] < all.departures[0]);
  const bed = (day: Matchday) => endEnergy(freshMood(), 89, day.teams[0].lead, day.teams[0]).bed;
  assert.ok(bed(revived) > bed(all));
});

test("a comeback and a lost lead leave different emotions at the same score", () => {
  const day = at(89, [goal(6, 1), goal(15, 1), goal(81), goal(89)]);
  const [home, away] = day.teams;
  assert.equal(home.lead, away.lead);
  assert.ok(home.relief > away.relief && home.euphoria > away.euphoria);
  assert.ok(away.frustration > home.frustration && away.anxiety > home.anxiety);
});

test("no future score, extra time or shootout leaks into a seek or an earlier period", () => {
  const marks: PeriodMark[] = [0, 45, 90, 105].map((start_minute, i) => ({
    frame: [0, 48, 96, 112][i] * 600, start_minute, length_minutes: i < 2 ? 45 : 15,
  }));
  const regulation = [goal(30, 1), goal(94)];
  const events = [...regulation, event(96, 2, { type: "extra_time" }), event(128, 2, { type: "full_time" }),
    event(128, 2, { type: "penalties", home: 3, away: 4 })];
  const context = occasion(fixture({ kind: "cup", round: "Final" }));
  const view = (frame: number) => matchdayAt(context, events, frame, fps, marks, 128 * 600 - 1);
  const earlier = view(91 * 600);
  assert.deepEqual(earlier, matchdayAt(context, [regulation[0]], 91 * 600, fps, marks.slice(0, 2)));
  assert.equal(earlier.remaining, 5);
  assert.equal(earlier.extraTime, false);
  assert.equal(view(96 * 600).remaining, 33);
  assert.equal(view(128 * 600 - 2).teams[0].result, 0);
  const end = view(128 * 600 - 1);
  assert.ok(end.finished && end.teams[1].result === 1 && end.teams[0].result === -1);
  assert.deepEqual(end.score, [1, 1]);
  assert.deepEqual(earlier, view(91 * 600));
  assert.deepEqual(matchPulse(events, 91 * 600, fps, marks, context).matchday, earlier);
});

test("repeated events stay bounded, deterministic and independent of track rate", () => {
  const events = Array.from({ length: 90 }, (_, i) => i % 5 === 0 ? goal(i, i % 2) : shot(i, i % 2));
  const sample = at(90, events);
  assert.deepEqual(sample, matchdayAt(occasion(fixture()), events.map(e => ({ ...e, frame: e.frame * 3 })), 90 * 1800, 30, []));
  for (const team of sample.teams) {
    for (const key of ["hope", "excitement", "anxiety", "frustration", "anger", "relief", "euphoria"] as const) {
      assert.ok(team[key] >= 0 && team[key] <= 1, key);
    }
  }
});
