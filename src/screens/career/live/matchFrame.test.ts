import test from "node:test";
import assert from "node:assert/strict";
import type { MatchEvent, Note } from "../../../types";
import { sampleMatch, stageMatch, tacticalFrame, type Pitch } from "./matchFrame";
import { createOfficialsState } from "./pitchDraw";

const pitch: Pitch = {
  pitch_length: 101,
  pitch_width: 65,
  frame_len: 47,
  fps: 10,
  slot_players: Array.from({ length: 22 }, (_, i) => 100 + i),
};
const periods = [0, 2, 4, 6].map((frame, i) => ({ frame, start_minute: i * 45, length_minutes: 45 }));
function row(n: number) {
  const players = pitch.slot_players.flatMap((_, i) => [i * 40 + 10 + n * 6, 100 + i * 5]);
  return [95 + n * 6, 110, 10 + n * 4, ...players];
}
const frames = Array.from({ length: 8 }, (_, i) => row(i)).flat();
const event = (frame: number, kind: MatchEvent["kind"]): MatchEvent => ({ frame, team: 0, minute: 1, stoppage: 0, kind });

test("a growing live chunk matches the recording at fractional frames", () => {
  const streamed = Int16Array.from(frames.slice(0, 47 * 2));
  const live = sampleMatch(pitch, streamed, periods, [], 0.5)!;
  const replay = sampleMatch(pitch, frames, periods, [], 0.5)!;
  assert.deepEqual(live.coords, replay.coords);
  assert.deepEqual([live.bm, live.bym, live.bz], [9.8, 11, 1.2]);
  assert.equal(live.coords[2]?.xm, 9.3);
  assert.equal(live.carrierIdx, 2);
  assert.equal(live.coords[11]?.gk, true);
  assert.equal(live.coords[12]?.team, 1);
  assert.equal(sampleMatch(pitch, [], periods, [], 0), null);
  assert.equal(sampleMatch(pitch, frames.slice(0, 50), periods, [], 5)?.bm, 9.5);
});

test("change ends in both halves of extra time, keeping height and the engine coordinates intact", () => {
  for (const n of [0, 2, 4, 6]) {
    const frame = sampleMatch(pitch, frames, periods, [], n)!;
    const flip = n === 2 || n === 6;
    assert.equal(frame.flip, flip);
    assert.equal(frame.bm, flip ? 101 - row(n)[0] / 10 : row(n)[0] / 10);
    assert.equal(frame.coords[0]?.ym, flip ? 55 : 10);
    assert.equal(frame.bz, row(n)[2] / 10);
    assert.equal(frame.at(n, 0), row(n)[0]);
  }
});

test("seeking back through substitutes restores the correct shirt, and dismissed players never run towards -1", () => {
  const events = [event(1, { type: "substitution", off: 102, on: 222 }), event(2, { type: "substitution", off: 222, on: 333 })];
  const data = [...frames];
  data.fill(-1, 3 * 47 + 7, 3 * 47 + 9);
  const at = (n: number) => sampleMatch(pitch, data, periods, events, n)!;
  assert.equal(at(3).coords[2], null);
  assert.equal(at(2.9).coords[2]?.xm, at(2).coords[2]?.xm);
  assert.equal(at(2).slots[2], 333);
  assert.equal(at(1.9).slots[2], 222);
  assert.equal(at(0.9).slots[2], 102);
  assert.equal(pitch.slot_players[2], 102);
});

test("the same events drive goals, offside flags, poses and officials during pause and seek", () => {
  const events = [event(2, { type: "goal", scorer: 102, assist: 103, own_goal: false, penalty: false })];
  const notes: Note[] = [{ frame: 2, team: 0, minute: 1, stoppage: 0, kind: { type: "offside", player: 102, chance: true } }];
  const sample = sampleMatch(pitch, frames, periods, events, 2)!;
  assert.deepEqual(sample.nets, [{ side: 1, amp: 1 }]);
  const state = createOfficialsState(101, 65);
  const cast = stageMatch(sample, events, notes, state);
  assert.equal(cast.offsideSide, "right");
  assert.equal(cast.poses.get(2), "arms_up");
  assert.equal(cast.poses.get(11), "hands_head");
  const paused = { ...state };
  stageMatch(sample, events, notes, state);
  assert.deepEqual(state, paused);
  const before = sampleMatch(pitch, frames, periods, events, 1)!;
  assert.equal(before.nets.length, 0);
  assert.equal(stageMatch(before, events, notes, state).poses.size, 0);
  assert.deepEqual(state, stageMatch(before, events, notes, createOfficialsState(101, 65)).officials);
});

test("tactical lines and player orders follow the displayed end and slot", () => {
  const frame = sampleMatch(pitch, frames, periods, [], 2)!;
  const kits = ["#abc", "#fff"];
  const mark = { player: 101, team: 0, minute: 1, order: { kind: "man_mark" as const, target: 120 } };
  const mine = tacticalFrame(frame, "mine", 0, kits, [mark]);
  assert.deepEqual(mine.lines, [frame.coords[1]?.xm, null]);
  assert.equal(mine.blocks[0].shape.defendsLeft, false);
  assert.equal(mine.blocks[0].shape.pts.length, 10);
  assert.equal(mine.links[0].to, frame.coords[20]);
  const reset = tacticalFrame(frame, "lines", 0, kits, [mark, { ...mark, order: { kind: "clear" } }]);
  assert.equal(reset.links.length, 0);
  assert.equal(reset.blocks.length, 0);
  assert.ok(reset.lines.every((x) => x !== null));
});
