import test from "node:test";
import assert from "node:assert/strict";
import { matchdayAt, occasion } from "./matchday";
import { protest, terrace } from "./terrace";
import type { MatchEvent, TerraceFacts } from "./types";
import { bannerText } from "./screens/career/live/three/terraceBanners";
import { playMatchInterval, type MatchAudio } from "./voice/matchCues";
import { reaction, temperament } from "./screens/career/live/three/crowdPoses";
import { aisleTraffic, rowAisles, walkToExit } from "./screens/career/live/three/crowdExits";
import * as T from "three";

const fans: TerraceFacts = {
  confidence: 50, sentiment: 0, loyalty: 50, passion: 65, patience: 50, credit: 0,
  organised: false, board_grievance: 0, players: [],
};
const angry = { ...fans, confidence: 8, credit: -29, sentiment: -84, organised: true, board_grievance: 81 };
const player = { id: 17, name: "A. Lima", favourite: false, resented: false, former: false, academy_debut: false,
  struggling: false, returning: false };
const event = (second: number, team: number, kind: MatchEvent["kind"]): MatchEvent =>
  ({ frame: second * 10, minute: Math.floor(second / 60), stoppage: 0, team, kind });
const goal = (second: number, team = 1) => event(second, team,
  { type: "goal", scorer: 9, assist: null, penalty: false, own_goal: false });
const sub = event(4100, 0, { type: "substitution", off: 10, on: 17 });
const at = (second: number, events: MatchEvent[], home = fans, away = fans) => matchdayAt(
  { ...occasion(), terraces: [terrace(home), terrace(away)] }, events, second * 10, 10, []);
const down = [goal(1230), goal(2300), goal(3310)];

test("all five groups share the stand but react differently to a singing section", () => {
  const group = Array.from({length: 24}, (_, i) => temperament(i));
  assert.equal(new Set(group.map(p => p.kind)).size, 5);
  const activity = (kind: string) => group.filter(p => p.kind === kind)
    .map(p => reaction(p, 5, [], 0)).reduce((n, r) => n + r.pump + r.clap, 0);
  assert.ok(activity("organised") > activity("family") && activity("diehard") > activity("casual"));
});

test("late traffic respects loyalty and a comeback can recall only supporters still walking", () => {
  const last = 87 * 60;
  const low = at(last, down, { ...fans, loyalty: 5 });
  const loyal = at(last, down, { ...fans, loyalty: 96 });
  assert.ok(low.departures[0] > loyal.departures[0]);
  assert.equal(low.departures[1], 0);
  const revival = [...down, goal(last, 0), goal(last + 10, 0)];
  assert.deepEqual(at(last - 1, revival), at(last - 1, down));
  const trips = at(last + 11, revival).journeys[0];
  assert.ok(trips.some(t => t.recall === last + 10));
  assert.equal(trips[0].recall, undefined);
  const route = { across: 4.6, steps: 5, rise: 0.36, turn: 0 };
  const middle = walkToExit(route, 3)!;
  const hold = walkToExit(route, 3.5, 3)!;
  assert.ok(!middle.gone && !hold.gone && middle.x > 1 && Math.abs(middle.x - hold.x) < 0.01);
  assert.equal(walkToExit(route, 9, 3), undefined);
  assert.ok(walkToExit(route, 26, 19)?.gone);
  const stairs = walkToExit(route, 8)!;
  assert.ok(!stairs.gone && stairs.y > 0 && stairs.z < 0);
});

test("an aisle journey survives replay scrubbing and a fresh visit to the same frame", () => {
  const places = Array.from({ length: 10 }, (_, i) => new T.Matrix4().makeScale(0.6, 1, 1).setPosition(i * 0.56, 0, 0));
  const routes = rowAisles(places);
  assert.ok(routes[2].across < 0 && routes[7].across > 0);
  const seat = new T.InstancedBufferAttribute(new Float32Array([20, 0, 0.001, 1]), 4);
  const traffic = aisleTraffic(seat, places, routes);
  const late = at(5300, down);
  const rank = seat.getZ(0) * 83.23 + 0.0001;
  const leg = late.journeys[0].find(t => t.to >= rank)!;
  const when = leg.start + (rank - leg.from) / (leg.to - leg.from) * (leg.end - leg.start) + 1.5;
  traffic.sample(at(when, down));
  const position = traffic.travel.array.slice();
  assert.ok(traffic.stride.getX(0) > 0);
  traffic.sample(late);
  assert.equal(traffic.stride.getX(0), -1);
  traffic.sample(at(2000, down));
  assert.equal(traffic.stride.getX(0), 0);
  traffic.sample(at(when, down));
  assert.deepEqual(traffic.travel.array, position);
});

test("a supporter crosses the landing and enters the actual tunnel from either direction", () => {
  for (const steps of [-4, 4]) {
    const route = { across: 5, steps, rise: 0.36, turn: 0, tunnel: true };
    const landing = 0.92 + 5 / 0.94 + 4 * 0.93;
    const inside = walkToExit(route, landing + 3.55)!;
    assert.ok(!inside.gone && Math.abs(inside.x - 3.09) < 0.001);
    assert.ok(inside.size === 1 && Math.cos(inside.yaw) < -0.99);
    assert.ok(inside.z < -steps * 0.8 - 1);
    assert.ok(walkToExit(route, landing + 4)?.gone);
  }
});

test("terrace sound starts only in a live forward interval at normal speed", () => {
  const calls: number[][] = [];
  const audio: MatchAudio = {
    sfx() {}, whistle() {}, moment() {},
    supporters(from, to) { calls.push([from, to]); },
  };
  const interval = { events: [], notes: [], fps: 10, from: 40, frame: 45, fast: false };
  playMatchInterval(audio, interval);
  playMatchInterval(audio, { ...interval, fast: true });
  playMatchInterval(audio, { ...interval, frame: 39 });
  playMatchInterval(audio, { ...interval, frame: 180 });
  assert.deepEqual(calls, [[4, 4.5]]);
});

test("a favourite's ovation gives way to encouragement for the academy debutant", () => {
  const home = { ...fans, players: [{ ...player, academy_debut: true }, { ...player, id: 10, favourite: true }] };
  assert.equal(at(4099, [sub], home).teams[0].response, undefined);
  const early = at(4102, [sub], home);
  assert.equal(early.teams[0].response?.kind, "ovation");
  assert.ok(reaction(temperament(18), 4102, [], 0, early.teams).up > 0.9);
  const debut = at(4108, [sub], home).teams[0].response;
  assert.equal(debut?.kind, "encourage");
  assert.equal(debut?.player, 17);
  assert.equal(at(4115, [sub], home).teams[0].response, undefined);
});

test("the old club and current supporters can have opposite reactions to a return", () => {
  const home = { ...fans, players: [{ ...player, returning: true, former: true, resented: true }] };
  const day = at(4101, [sub], home);
  assert.equal(day.teams[0].response?.kind, "welcome");
  assert.equal(day.teams[1].response?.kind, "boo");
  assert.match(bannerText(day.teams[0])!, /LIMA/);
  const injury = event(4102, 0, { type: "injury", player: 17 });
  assert.ok(at(4103, [sub, injury], home).teams.every(end => end.response?.kind === "sympathy"));
});

test("personal chants, frustrated groans and objection to a substitution use player history", () => {
  const chant = at(4102, [sub], { ...fans, players: [{ ...player, favourite: true }] }).teams[0].response;
  assert.equal(chant?.kind, "chant");
  const miss = event(4100, 0, { type: "shot", player: 17, xg: 0.43, on_target: false });
  assert.equal(at(4101, [miss]).teams[0].response, undefined);
  assert.equal(at(4101, [miss], { ...fans, players: [{ ...player, struggling: true }] }).teams[0].response?.kind, "groan");
  const home = { ...angry, players: [{ ...player, id: 10, favourite: true }] };
  assert.equal(at(4102, [...down, sub], home).teams[0].response?.kind, "sub_boos");
});

test("supporters cannot groan at a missed chance while the shot is still in flight", () => {
  const home = { ...fans, players: [{ ...player, struggling: true }] };
  const context = { ...occasion(), terraces: [terrace(home), terrace()] };
  const shot = event(1, 0, { type: "shot", player: 17, xg: 0.5, on_target: false });
  const play = { frames: new Int16Array(30 * 47), ball_state: new Uint8Array(30).fill(1),
    frame_len: 47, pitch_length: 105, pitch_width: 68 };
  play.ball_state[19] = 2;
  const response = (frame: number) => matchdayAt(context, [shot], frame, 10, [], undefined, play).teams[0].response;
  assert.equal(response(18), undefined);
  assert.equal(response(19)?.start, 1.9);
  assert.equal(response(20)?.kind, "groan");
});

test("protest targets and walkouts reflect accumulated grievances, and a goal interrupts them", () => {
  const end = terrace(angry);
  const t = 17 * 263 - 71;
  assert.equal(protest(terrace(), t, -4, 0, 90), undefined);
  assert.equal(protest(end, t, 1, 1, 90), undefined);
  assert.equal(protest(end, t, -3, 0, 5), undefined);
  assert.equal(protest(terrace({ ...angry, board_grievance: 0 }), t + 71, -3, 0, 90)?.target, "manager");
  for (const [age, kind] of [[3, "chant"], [67, "silence"], [112, "backs"], [156, "sarcasm"], [203, "walkout"]] as const) {
    const day = at(t + age, down, angry);
    assert.equal(day.teams[0].campaign?.kind, kind);
    assert.equal(day.teams[1].campaign, undefined);
    assert.equal(bannerText(day.teams[0]), "BOARD OUT");
    if (kind === "backs") assert.ok(reaction(temperament(6), t + age, [], 0, day.teams).turn > 3);
  }
  assert.ok(at(t + 216, down, angry).departures[0] > 0);
  assert.equal(at(t + 216, down).departures[0], 0);
});
