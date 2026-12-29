import assert from "node:assert/strict";
import test from "node:test";
import type { MatchEvent, Note } from "../../../../types";
import { sampleMatch } from "../matchFrame";
import { matchPulse } from "./atmosphere";
import { technicalCue, touchlineResponse, type Cue } from "./technicalArea";

const pitch = { frame_len: 47, fps: 10, pitch_length: 105, pitch_width: 68, slot_players: Array.from({ length: 22 }, (_, i) => i + 1) };
const rows = Array.from({ length: 110 }, (_, n) => [n < 28 ? 980 : 1060, 300, 0, ...Array(44).fill(320)]).flat();
const periods = [{ frame: 0, start_minute: 0, length_minutes: 45 }, { frame: 90, start_minute: 45, length_minutes: 45 }];
const at = (frame: number, events: MatchEvent[], notes: Note[] = []) =>
  technicalCue(sampleMatch(pitch, rows, periods, events, frame)!, matchPulse(events, frame, pitch.fps, 34), notes);
const when = { team: 0, minute: 34, stoppage: 0, frame: 20 };
const goal: MatchEvent = { ...when, kind: { type: "goal", scorer: 7, assist: null, penalty: false, own_goal: false } };

test("the bench waits for the outcome, observes period boundaries and follows the booked side", () => {
  const shot: MatchEvent = { ...when, kind: { type: "shot", player: 7, xg: 0.18, on_target: false } };
  assert.equal(at(27.9, [shot]), undefined);
  assert.deepEqual(at(33, [shot]), { kind: "miss", frame: 28, team: 0, age: 0.5 });
  const booked: MatchEvent = { ...when, kind: { type: "yellow", player: 7 } };
  const cue = at(33, [booked])!;
  assert.ok(touchlineResponse(cue, 0, "manager", 1)!.appeal > 0.9);
  assert.equal(touchlineResponse(cue, 1, "manager", 2), undefined);
  assert.equal(at(19, [goal]), undefined);
  assert.equal(at(90, [{ ...goal, frame: 82 }]), undefined);
  assert.equal(at(35, [goal], [{ ...when, frame: 19, kind: { type: "woodwork", player: 7, bar: true } }])?.kind, "goal");
  assert.equal(at(35, [], [{ ...when, kind: { type: "penalty_waved", victim: 7 } }])?.kind, "decision");
  assert.equal(at(35, [], [{ ...when, kind: { type: "var_disallowed", scorer: 7, reason: "Offside" } }])?.kind, "disallowed");
});

test("the scoring bench rises in waves, the other side stays seated and a seek reproduces the same reaction", () => {
  const ids = Array.from({ length: 15 }, (_, i) => 501 + i);
  const row = (team: number, frame: number) => ids.map(id => touchlineResponse(at(frame, [goal]), team, "sub", id));
  const early = row(0, 27).map(r => r?.stand ?? 0);
  assert.ok(Math.max(...early) - Math.min(...early) > 0.5);
  const celebrating = row(0, 37);
  assert.ok(celebrating.every(r => r?.stand === 1 && r.body.joy > 0.9));
  assert.ok(celebrating.some(r => r?.body.arms.some(a => a.hold === "clap")));
  assert.ok(celebrating.some(r => r?.body.arms.some(a => a.fingers! > 0.9)));
  assert.ok(row(1, 37).every(r => r?.stand === 0 && r.body.joy === 0));
  assert.ok(row(0, 84).every(r => !r));
  assert.deepEqual(row(0, 37), celebrating);
});

test("clipboard, tablet and bag hands are never assigned a competing gesture", () => {
  for (const team of [0, 1]) for (const role of ["assistant", "analyst", "physio"] as const) {
    for (const kind of ["goal", "save", "decision", "miss", "disallowed"] as const) {
      const cue: Cue = { team, kind, age: 1.3, frame: 20 };
      const arms = touchlineResponse(cue, team, role, 41)!.body.arms;
      const busy = role === "assistant" ? team : 1 - team;
      assert.equal(arms[busy].weight + arms[busy].grip + arms[busy].reach, 0);
      assert.ok(arms[1 - busy].weight + arms[1 - busy].grip > 0.9);
    }
  }
});

test("the manager recovers from conceding and urges the team on, without celebrating", () => {
  const play = (age: number) => touchlineResponse({ team: 1, frame: 20, kind: "goal", age }, 0, "manager", 11)!;
  assert.ok(play(1.2).body.arms.every(a => a.hold === "hip"));
  assert.ok(play(3.4).body.arms.every(a => a.hold === "clap"));
  assert.equal(play(3.4).body.joy, 0);
  assert.equal(play(6), undefined);
});
