import test from "node:test";
import assert from "node:assert/strict";
import {
  DEFAULT_REPLAY_TRIGGERS,
  REPLAY_PRESETS,
  REPLAY_TRIGGERS,
  collectReplayCandidates,
  normalizeReplaySpeed,
  normalizeReplayTriggers,
  pickBestReplay,
} from "./replayTriggers";
import type { MatchEvent, Note } from "../../../types";

const names: Record<number, string> = {
  1: "Cole Palmer",
  2: "Declan Rice",
  3: "Danny Welbeck",
  4: "David Raya",
};
const name = (id: number) => names[id] ?? `Player ${id}`;
const teamName = (t: number) => (t === 0 ? "Home FC" : "Away FC");

test("normalizeReplayTriggers respects saved list, legacy boolean, and deduplicates", () => {
  assert.deepEqual(normalizeReplayTriggers(undefined, true), DEFAULT_REPLAY_TRIGGERS);
  assert.deepEqual(normalizeReplayTriggers(undefined, false), []);
  assert.deepEqual(normalizeReplayTriggers(["goal", "foul", "goal", "bogus"]), ["goal", "foul"]);
  assert.deepEqual(normalizeReplayTriggers([]), []);
});

test("normalizeReplaySpeed validates allowed playback rates", () => {
  assert.equal(normalizeReplaySpeed(0.5), 0.5);
  assert.equal(normalizeReplaySpeed(0.75), 0.75);
  assert.equal(normalizeReplaySpeed(1), 1);
  assert.equal(normalizeReplaySpeed(2), 1);
  assert.equal(normalizeReplaySpeed(undefined), 1);
});

test("presets include injury, free_kick, and corner in Everything", () => {
  const all = REPLAY_PRESETS.all.triggers;
  assert.equal(all.length, REPLAY_TRIGGERS.length);
  assert.ok(all.includes("injury"));
  assert.ok(all.includes("free_kick"));
  assert.ok(all.includes("corner"));
  assert.ok(all.includes("foul"));
  assert.deepEqual(REPLAY_PRESETS.off.triggers, []);
  assert.deepEqual(REPLAY_PRESETS.goals.triggers, ["goal"]);
});

test("collectReplayCandidates matches goals, injuries, free kicks, corners, and fouls only when enabled", () => {
  const events: MatchEvent[] = [
    { frame: 500, minute: 20, team: 0, kind: { type: "injury", player: 2 } } as unknown as MatchEvent,
    { frame: 600, minute: 24, team: 0, kind: { type: "goal", scorer: 1, own_goal: false } } as unknown as MatchEvent,
  ];
  const notes: Note[] = [
    { frame: 520, team: 0, kind: { type: "foul", offender: 3, victim: 2 } } as unknown as Note,
    { frame: 560, team: 0, kind: { type: "free_kick", taker: 1 } } as unknown as Note,
    { frame: 580, team: 0, kind: { type: "corner", taker: 1 } } as unknown as Note,
  ];

  const onlySetPieces = collectReplayCandidates({
    freshEvents: events,
    freshNotes: notes,
    enabled: ["free_kick", "corner", "injury"],
    fps: 10,
    name,
    teamName,
  });
  assert.deepEqual(
    onlySetPieces.map((c) => c.trigger),
    ["injury", "free_kick", "corner"],
  );
  assert.equal(onlySetPieces[0].label, "Replay: Declan Rice injury");
  assert.equal(onlySetPieces[1].label, "Replay: Cole Palmer free kick");
  assert.equal(onlySetPieces[2].label, "Replay: Cole Palmer corner");

  const withAll = collectReplayCandidates({
    freshEvents: events,
    freshNotes: notes,
    enabled: REPLAY_PRESETS.all.triggers,
    fps: 10,
    name,
    teamName,
  });
  assert.equal(withAll.length, 5);
});

test("pickBestReplay upgrades foul to higher-priority penalty/goal and suppresses low-priority cooldown spam", () => {
  const foul = { trigger: "foul" as const, priority: 45, at: 500, from: 445, to: 510, label: "Foul" };
  const penalty = { trigger: "penalty" as const, priority: 95, at: 505, from: 435, to: 515, label: "Penalty" };
  const corner = { trigger: "corner" as const, priority: 50, at: 520, from: 505, to: 565, label: "Corner" };
  const goal = { trigger: "goal" as const, priority: 100, at: 525, from: 435, to: 540, label: "Goal" };

  // Foul + Penalty -> upgrades to Penalty
  const picked = pickBestReplay(null, [foul, penalty], -100, 40);
  assert.equal(picked?.trigger, "penalty");

  // Inside cooldown (lastPlayed=505, cooldown=40 -> 520-505=15 < 40): corner suppressed, goal still allowed!
  const suppressed = pickBestReplay(null, [corner], 505, 40);
  assert.equal(suppressed, null);

  const urgent = pickBestReplay(null, [corner, goal], 505, 40);
  assert.equal(urgent?.trigger, "goal");
});
