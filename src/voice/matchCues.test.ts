import assert from "node:assert/strict";
import { readFileSync, readdirSync, existsSync } from "node:fs";
import test from "node:test";
import type { EventKind, MatchMove, NoteKind } from "../types";
import { playMatchInterval, type MatchAudio } from "./matchCues";
import { neutralStyle, pressureAt, sections, styleFor, styles, supportLevels } from "./supporters";
import type { Impact } from "./pitchSounds";

function event(kind: EventKind, team = 0, frame = 5) {
  return { team, frame, minute: 1, stoppage: 0, kind };
}
function note(kind: NoteKind, team = 0, frame = 5) {
  return { team, frame, minute: 1, stoppage: 0, kind };
}
const goal = event({ type: "goal", scorer: 4, assist: null, penalty: false, own_goal: false }, 1);
const track = (moves: MatchMove[]) => ({ frames: new Int16Array(47 * 20), moves, ball_state: new Uint8Array(20) });
function run(data: Partial<Parameters<typeof playMatchInterval>[1]>) {
  const calls: string[] = [];
  const impacts: Impact[] = [];
  const audio: MatchAudio = {
    sfx(kind, impact) {
      calls.push(kind);
      impacts.push(impact ?? {});
    },
    whistle(call) {
      calls.push(call);
    },
    moment(id, _fast, team) {
      calls.push(id + (team == null ? "" : "/" + team));
    },
  };
  playMatchInterval(audio, { events: [], notes: [], fps: 10, fast: false, from: 4, frame: 5, ...data });
  return { calls, impacts };
}

test("each bundled league resolves independently, with aliases and a safe fallback for old matches", () => {
  for (const dir of readdirSync("data/packs")) {
    const path = `data/packs/${dir}/pack.json`;
    if (!existsSync(path)) continue;
    const { nation_code } = JSON.parse(readFileSync(path, "utf8"));
    assert.notEqual(styleFor(nation_code), neutralStyle, dir);
  }
  assert.equal(new Set(styles.map((s) => s.lead + "/" + s.answer)).size, styles.length);
  assert.equal(styleFor("DEU"), styleFor("GER"));
  assert.equal(styleFor("Malaysia"), styleFor("MAS"));
  assert.notEqual(styleFor("ENG"), styleFor("ITA"));
  assert.notEqual(styleFor("ESP"), styleFor("TUR"));
  assert.equal(styleFor(), neutralStyle);
  assert.equal(styleFor("unknown"), neutralStyle);
  for (const stem of [...Object.keys(sections), "groan", "boots", "murmur", "eruption"]) {
    for (const ext of ["ogg", "mp3"]) assert.ok(existsSync(`public/audio/match/${stem}.${ext}`));
  }
});

test("attendance changes the balance without inventing a travelling allocation", () => {
  assert.equal(supportLevels({ attendance: 2000, awayAttendance: 0 }).levels[1], 0);
  assert.ok(supportLevels({ attendance: 2000, awayAttendance: 600 }).levels[1] > supportLevels({}).levels[1]);
  assert.equal(supportLevels({ attendance: 0 }).crowd, 0);
  assert.ok(supportLevels({ attendance: 1200, capacity: 24000 }).crowd < 1);
  assert.equal(supportLevels({ neutral: true }).away, 0.5);
});

test("pressure follows the attacking end and settles at restarts and on legacy tracks", () => {
  const t = track([]);
  t.frames[0] = 970;
  assert.equal(pressureAt(t, 0, 105), 1);
  t.ball_state[0] = 5;
  t.frames[0] = 100;
  assert.equal(pressureAt(t, 0, 105), -1);
  t.ball_state[0] = 6;
  assert.equal(pressureAt(t, 0, 105), 0);
  assert.equal(pressureAt(undefined, 0, 105), 0);
});

test("fractional contacts play once and the event-only fallback respects bar versus post", () => {
  const notes = [note({ type: "woodwork", bar: true, player: 3 })];
  const t = track([{ kind: "woodwork", slot: 4, frame: 5, early_ms: 42, surface: "bar" }]);
  const first = run({ frame: 4.6, track: t, notes });
  assert.deepEqual(first.calls, ["post"]);
  assert.equal(first.impacts[0].surface, "bar");
  assert.deepEqual(run({ from: 4.6, track: t, notes }).calls, ["woodwork/0"]);
  const old = run({ notes });
  assert.deepEqual(old.calls, ["post", "woodwork/0"]);
  assert.equal(old.impacts[0].surface, "bar");
});

test("a delayed net impact follows the goal instead of playing twice", () => {
  const t = track([{ kind: "net", slot: 17, frame: 7, speed: 25 }]);
  assert.deepEqual(run({ events: [goal], track: t }).calls, ["goal_away/1"]);
  assert.deepEqual(run({ from: 5, frame: 7, events: [goal], track: t }).calls, ["net"]);
  assert.deepEqual(run({ events: [goal] }).calls, ["net", "goal_away/1"]);
});

test("impact strength, pan, end swaps and keeper contacts follow the track", () => {
  const t = track([
    { kind: "pass", slot: 3, frame: 5, speed: 9, contact: [1500, 200, 0] },
    { kind: "shot", slot: 4, frame: 6, speed: 29, contact: [9100, 200, 0] },
    { kind: "keeper_touch", slot: 11, frame: 7, save: "parry" },
    { kind: "header", slot: 8, frame: 8 },
    { kind: "bounce", slot: 8, frame: 9, speed: 12 },
    { kind: "bounce", slot: 8, frame: 10, speed: 2 },
    { kind: "tackle", slot: 6, frame: 11 },
  ]);
  const events = [event({ type: "save", keeper: 14 }, 1, 7)];
  const { calls, impacts } = run({ frame: 11, events, track: t });
  assert.deepEqual(calls, ["kick", "kick", "glove", "header", "bounce", "tackle", "save/1"]);
  assert.ok(impacts[0].gain! < impacts[1].gain!);
  assert.ok(impacts[0].pan! < 0 && impacts[1].pan! > 0);
  const periods = [0, 5].map((frame) => ({ frame, start_minute: 0, length_minutes: 45 }));
  assert.ok(run({ track: t, periods }).impacts[0].pan! > 0);
});

test("away set pieces, skills, calls and last-ditch defending reach the correct end", () => {
  const notes = [
    note({ type: "corner", taker: 4 }, 1),
    note({ type: "nutmeg", attacker: 4, defender: 2 }, 1),
    note({ type: "offside", player: 8, chance: true }, 1),
    note({ type: "goal_line_clearance", defender: 6 }),
    note({ type: "advantage", offender: 3, victim: 4 }),
  ];
  assert.deepEqual(run({ notes }).calls, ["set_piece_away/1", "steal_away/1", "offside", "decision_against_away/1", "rescue/0"]);
  const t = track([{ frame: 5, slot: 15, kind: "control" }]);
  t.ball_state[5] = (16 << 3) + 4;
  assert.deepEqual(run({ track: t }).calls, ["steal_away/1"]);
});

test("normal play, fast-forward, rewinds and period boundaries", () => {
  const events = [event({ type: "shot", player: 8, on_target: false, xg: 0.5 }, 1)];
  assert.deepEqual(run({ events }).calls, ["kick", "miss/1"]);
  const notes = [note({ type: "free_kick", taker: 6 })];
  assert.deepEqual(run({ events, notes, fast: true }).calls, []);
  assert.deepEqual(run({ events, notes, frame: 3 }).calls, []);
  assert.deepEqual(run({ events, notes, frame: 80 }).calls, []);
  assert.deepEqual(run({ events: [event({ type: "full_time" }, 0, 6)], lastFrame: 5 }).calls, ["full_time"]);
  assert.deepEqual(run({ from: 0, frame: 0.5, events: [event({ type: "kickoff" }, 0, 0)] }).calls, ["kickoff"]);
});

test("a tactical foul, regular foul and resulting card share a single whistle", () => {
  const notes = [note({ type: "tactical_foul", offender: 4, victim: 7 }, 1), note({ type: "foul", offender: 4, victim: 7 }, 1)];
  assert.deepEqual(run({ notes }).calls, ["foul", "decision_against_away/1"]);
  const events = [event({ type: "yellow", player: 4 }, 1)];
  assert.deepEqual(run({ events, notes }).calls, ["booking", "card/1"]);
});
