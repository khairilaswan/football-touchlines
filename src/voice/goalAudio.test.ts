import assert from "node:assert/strict";
import test from "node:test";
import { goalReaction, goalWaveStart, type GoalReaction } from "../goalReaction";
import { matchdayAt, occasion } from "../matchday";
import type { MatchEvent } from "../types";
import { goalAudio, GoalReview, goalTakeCount } from "./goalAudio";
import { hasRoom } from "./matchMix";
import { freshMood, react } from "./supporterMood";
import { population, styles, supportLevels } from "./supporters";

const score = (minute: number, team: number): MatchEvent => ({
  frame: minute * 600, minute: Math.min(90, minute), stoppage: Math.max(0, minute - 90), team,
  kind: { type: "goal", scorer: 8, assist: null, penalty: false, own_goal: false },
});
const lateGoal = (against: number, team = 0) => {
  const events = Array.from({ length: against }, (_, i) => score(10 + i * 16, 1 - team));
  return matchdayAt(occasion(), [...events, score(94, team)], 94 * 600, 10, []);
};
const winner = lateGoal(0).goal!;
const equaliser = lateGoal(1).goal!;
const consolation = lateGoal(4).goal!;
const opener = goalReaction(occasion(), 0, 600, 1, 0, 80, 1);
const pursuit = goalReaction(occasion(), 0, 3600, -1, 2, 30, 0.75);
const rout = goalReaction(occasion(), 0, 4200, 5, 0, 20, 1);
const plan = (goal: GoalReaction, count = 40000, take = 0) => goalAudio(goal, population(count), styles[0], take, false);
const finish = (goal: GoalReaction) => Math.max(...plan(goal).map(l => l.delay + l.length / l.rate));

test("a 94th-minute 1–4 brings isolated claps without a roar or an opposing gasp", () => {
  const day = lateGoal(4);
  assert.equal(day.goal?.kind, "consolation");
  assert.ok(day.departures[0] > 0);
  const response = react([freshMood(), freshMood()], "goal_home", 0, 94, -3, day.teams);
  assert.deepEqual(response.answers, []);
  for (const count of [8, 350, 3000, 40000]) {
    const claps = plan(consolation, count);
    assert.ok(claps.length >= 2 && claps.length <= 4);
    assert.ok(claps.every(l => l.stem === "support" && l.offset < 1.6 && l.length < 0.4));
    assert.ok(claps.every(l => l.gain * response.intensity < 0.25));
  }
});

test("an equaliser sustains applause, a late winner sends a second roar through the visible wave", () => {
  assert.equal(equaliser.kind, "equaliser");
  assert.equal(winner.kind, "go_ahead");
  for (const goal of [opener, pursuit, rout, equaliser]) {
    assert.equal(plan(goal).filter(l => l.stem === "eruption").length, 1);
  }
  assert.ok(plan(equaliser).some(l => l.stem === "support" && l.length > 3));
  assert.ok(finish(pursuit) < finish(opener) && finish(rout) < finish(opener));
  assert.ok(finish(opener) < finish(equaliser) && finish(equaliser) + 5 < finish(winner));
  for (let i = 0; i < goalTakeCount; i++) {
    const roars = plan(winner, 40000, i).filter(l => l.stem === "eruption");
    assert.ok(roars[0].delay < 0.1 && roars[0].attack < 0.05);
    assert.ok(roars.some(l => l.delay >= goalWaveStart(0) && l.delay <= goalWaveStart(1) && l.pan * roars[0].pan < 0));
  }
});

test("a late away goal uses the travelling end only, including sparse or empty sections", () => {
  const day = lateGoal(0, 1);
  const moods = [freshMood(), freshMood()] as const;
  const reaction = react([moods[0], moods[1]], "goal_away", 1, 94, -1, day.teams);
  assert.equal(reaction.side, 1);
  assert.ok(moods[0].shock > 0.9 && moods[0].celebration === 0);
  assert.deepEqual(reaction.answers.map(a => [a.side, a.response]), [[0, "gasp"]]);
  for (const [awayAttendance, bank] of [[0, ""], [10, "sideline"], [400, "local"], [3100, "stand"]] as const) {
    const crowd = supportLevels({ attendance: 50000, awayAttendance });
    const away = goalAudio(day.goal!, crowd.ends[1], styles[1], 2, false);
    assert.equal(away.length === 0, awayAttendance === 0);
    assert.ok(away.every(l => l.stem === bank));
    if (awayAttendance) assert.ok(away.some(l => l.delay >= goalWaveStart(0)));
  }
});

test("the winner keeps each club's call and reply without using hostile chants", () => {
  for (const style of styles) {
    const calls = goalAudio(winner, population(22000), style, 1, false).filter(l => l.supporter);
    assert.deepEqual(calls.map(l => l.stem), [style.lead, style.answer === "protest" ? style.lead : style.answer]);
    assert.ok(calls[1].delay > calls[0].delay);
  }
});

test("VAR confirmation keeps the actual goal mix on either side, including a consolation", () => {
  for (const goal of [winner, equaliser, consolation, lateGoal(0, 1).goal!]) {
    const review = new GoalReview();
    const verdict = goal.team === 0 ? "var_roar" : "var_boo";
    review.onMoment(goal.team === 0 ? "goal_home" : "goal_away", goal);
    assert.equal(review.onMoment("var_check"), goal);
    review.nextFrame();
    assert.equal(review.onMoment(verdict), goal);
    assert.equal(review.onMoment(verdict), undefined);
  }
});

test("a reversal, a later card check or a different goal cannot restore an old roar", () => {
  const review = new GoalReview();
  review.onMoment("goal_home", winner);
  review.onMoment("var_check");
  assert.equal(review.onMoment("var_boo"), undefined);
  review.onMoment("goal_home", winner);
  review.nextFrame();
  review.onMoment("red");
  assert.equal(review.onMoment("var_check"), undefined);
  assert.equal(review.onMoment("var_roar"), undefined);
  review.onMoment("goal_home", winner);
  review.onMoment("var_check");
  review.onMoment("goal_away", lateGoal(0, 1).goal!);
  assert.equal(review.onMoment("var_roar"), undefined);
});

test("fast playback cuts the reaction short even for a late derby winner", () => {
  const goal = goalReaction(occasion(undefined, true), 1, 5680, 1, 3, 0, 1);
  for (const count of [30, 1200, 10000, 81000]) {
    for (const moment of [goal, consolation, equaliser]) {
      const layers = goalAudio(moment, population(count), styles[0], 0, true);
      assert.ok(layers.length > 0 && layers.length <= 2);
      assert.ok(layers.every(l => l.delay + l.length / l.rate < 1.6));
    }
  }
});

test("rotating goal mixes fit the recordings and reserve space for pitch and whistle sounds", () => {
  const end = { support: 20.2, eruption: 10, applause: 4.2, terrace: 11, ovation: 11, curva: 11, bateria: 11,
    protest: 12, sideline: 12, stand: 40, local: 40 };
  for (const count of [14, 65, 400, 1300, 3100, 9400, 24000]) {
    for (const goal of [consolation, pursuit, opener, rout, equaliser, winner]) {
      const mixes = new Set<string>();
      for (let i = 0; i < goalTakeCount; i++) {
        const layers = plan(goal, count, i);
        mixes.add(JSON.stringify(layers));
        assert.ok(hasRoom(42, "action", layers.length));
        for (const l of layers) {
          assert.ok(l.offset >= 0 && l.length > 0 && l.offset + l.length <= end[l.stem] + 0.001);
          assert.ok(l.gain > 0 && l.rate > 0 && l.delay >= 0 && Math.abs(l.pan) <= 1);
          assert.ok(l.attack > 0 && l.release > 0 && l.attack < l.length / l.rate);
        }
      }
      assert.equal(mixes.size, goalTakeCount);
    }
  }
});
