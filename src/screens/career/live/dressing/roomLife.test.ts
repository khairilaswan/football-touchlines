import assert from "node:assert/strict";
import test from "node:test";
import { goalReaction } from "../../../../goalReaction";
import { occasion } from "../../../../matchday";
import { roomLevels } from "./roomAudio";
import { loadMatchSoundConfig } from "../../../../voice/matchSoundConfig";
import { atmosphere, Attention, cast, movement, type Entry, type Mood, type Part } from "./roomLife";
import { seating } from "./seats";

const team = (): Entry[] => seating(Array.from({ length: 11 }, (_, i) => i + 1), [12, 13, 14, 15, 16, 17, 18, 19]).map((s) => ({
  ...s, starter: s.id <= 11, captain: s.id === 8, keeper: s.id === 1, age: s.id === 9 ? 19 : 27,
  player: { minutes: s.id > 11 ? 0 : 45, fitness: 0.85, energy: 0.8, goals: 0, assists: 0, rating: 6.6, red: false, injured: false },
}));
const roles = (mood: Mood) => Array.from(cast(team(), mood, 111).values());

test("preparation comes from the team sheet and age, never a guess at who is young", () => {
  const squad = team();
  const parts = cast(squad, "prepare", 11);
  assert.equal(parts.get(8)?.activity, "lead");
  assert.equal(parts.get(1)?.activity, "gloves");
  assert.equal(parts.get(9)?.activity, "nerves");
  for (const a of ["stretch", "boots", "pads", "phones", "chat"]) assert.ok([...parts.values()].some((p) => p.activity === a));
  assert.equal([...cast(squad.map((s) => ({ ...s, age: undefined })), "prepare", 11).values()].some((p) => p.activity === "nerves"), false);
  assert.deepEqual(cast(squad, "prepare", 11), parts);
  assert.notDeepEqual(cast(squad, "prepare", 12), parts);
  assert.equal(cast([], "interval", 8).size, 0);
});

test("half-time allows players to recover and unused substitutes to warm up", () => {
  const squad = team();
  squad[4].player!.energy = 0.08;
  squad[4].player!.fitness = 0.5;
  const parts = cast(squad, "interval", 19);
  assert.equal(parts.get(5)?.activity, "massage");
  assert.ok(parts.get(5)!.strain > parts.get(4)!.strain);
  for (const a of ["drink", "shirt", "wipe", "recover", "lead", "chat"]) assert.ok([...parts.values()].some((p) => p.activity === a));
  assert.ok(squad.some((s) => !s.starter && parts.get(s.id)?.activity === "stretch" && parts.get(s.id)?.standing));
  assert.equal(parts.get(16)?.strain, 0);
  assert.equal(roles("prepare").some((p) => p.strain), false);
});

test("one physio prioritises the injured player, even after a substitution or an important win", () => {
  const squad = team();
  squad[13].player!.injured = true;
  squad[13].player!.minutes = 8;
  squad[6].player!.red = true;
  for (const mood of ["interval", "wild", "hurt"] as const) {
    const parts = cast(squad, mood, 42);
    assert.equal(parts.get(14)?.activity, "ice");
    assert.equal(parts.get(7)?.activity, "disbelief");
    assert.equal([...parts.values()].filter((p) => p.activity === "massage" || p.activity === "ice").length, 1);
  }
});

test("one-to-one exchanges use real neighbours and keep the pair through camera changes", () => {
  for (const mood of ["prepare", "interval", "relaxed", "wild", "hurt", "crushed"] as const) {
    const squad = team(), parts = cast(squad, mood, 10);
    const pair = squad.filter((s) => parts.get(s.id)?.partner !== undefined);
    assert.equal(pair.length, 2);
    const [a, b] = pair;
    assert.equal(a.yaw, b.yaw);
    assert.ok(Math.hypot(a.x - b.x, a.z - b.z) <= 1.25);
    assert.equal(parts.get(a.id)?.partner, b.id);
    assert.equal(parts.get(b.id)?.partner, a.id);
    assert.equal(parts.get(a.id)?.turn, -parts.get(b.id)!.turn);
    assert.equal(parts.get(a.id)?.standing, parts.get(b.id)?.standing);
  }
});

test("players stop drinking one after another, stay quiet through a reply and resume afterwards", () => {
  const attention = new Attention();
  const drinker = roles("interval").find((p) => p.activity === "drink")!;
  const treatment = roles("interval").find((p) => p.activity === "massage")!;
  assert.equal(attention.at(0, 0.2), 0);
  assert.ok(movement(drinker, 0, 0) > 0.9);
  attention.update(0, true);
  assert.ok(attention.at(0.5, 0.05) > attention.at(0.5, 0.8));
  attention.update(0.15, false);
  assert.equal(attention.at(1.5, 0.89), 1);
  assert.equal(movement(drinker, 0, 1), 0);
  assert.ok(movement(treatment, 0, 1) > 0);
  attention.update(2, true);
  attention.update(9, true);
  assert.equal(attention.at(9, 0.15), 1);
  attention.update(9.1, false);
  assert.equal(attention.at(13, 0.9), 0);
});

test("late winner, derby, cup final and first leg are distinct from routine and consolation goals", () => {
  const day = { phase: "full_time" as const, lead: 1 };
  const emotion = { lead: 1, result: 1, euphoria: 0.45, importance: 0.42, goal: goalReaction(occasion(), 0, 91 * 60, 1, 1, 1, 0) };
  assert.equal(atmosphere(day), "relaxed");
  assert.equal(atmosphere({ ...day, emotion }), "wild");
  assert.equal(atmosphere({ ...day, emotion, leg: 1 }), "relaxed");
  assert.equal(atmosphere({ ...day, derby: true }), "wild");
  assert.equal(atmosphere({ ...day, round: "FA Cup Final" }), "wild");
  assert.equal(atmosphere({ ...day, round: "Semi-final" }), "relaxed");
  assert.equal(atmosphere({ ...day, round: "Quarter final" }), "relaxed");
  const consolation = goalReaction(occasion(), 0, 92 * 60, -3, 4, 0, 0);
  assert.equal(atmosphere({ ...day, lead: -3, emotion: { ...emotion, result: -1, lead: -3, goal: consolation } }), "crushed");
  assert.equal(atmosphere({ ...day, lead: 0 }), "flat");
  assert.equal(atmosphere({ ...day, lead: -1 }), "hurt");
  assert.equal(atmosphere({ ...day, emotion, phase: "half_time" }), "interval");
});

test("the tie and penalties take precedence over tonight's score", () => {
  const day = { phase: "full_time" as const, lead: 2, round: "Final" };
  const emotion = { lead: -1, result: -1, importance: 0.95, euphoria: 0, goal: undefined };
  assert.equal(atmosphere({ ...day, emotion }), "hurt");
  assert.equal(atmosphere({ ...day, lead: 0, emotion: { ...emotion, lead: 0, result: 1 } }), "wild");
  assert.equal(atmosphere({ ...day, emotion: { ...emotion, lead: 0, result: 0 } }), "flat");
});

test("losses, ordinary wins and important wins have different ensembles", () => {
  const has = (mood: Mood, activity: Part["activity"]) => roles(mood).some((p) => p.activity === activity);
  for (const mood of ["hurt", "crushed"] as const) {
    assert.ok(has(mood, "comfort") && has(mood, "disbelief") && has(mood, "angry"));
    assert.ok(!has(mood, "roar") && !has(mood, "applaud"));
  }
  assert.ok(has("wild", "roar") && has("wild", "pump") && has("wild", "congratulate"));
  assert.ok(has("relaxed", "rest") && !has("relaxed", "roar"));
  assert.ok(roles("wild").filter((p) => p.standing).length > roles("relaxed").filter((p) => p.standing).length);
});

test("indoor audio honours mute, attendance, slot volume, voice ducking and defeated silence", () => {
  const config = loadMatchSoundConfig();
  const mix = (mood: Mood) => roomLevels(mood, 30000, 0.6, false, config);
  const muted = roomLevels("wild", 30000, 0.6, true, config);
  assert.equal(muted.crowd + muted.effects + muted.voices + muted.conversation, 0);
  assert.equal(roomLevels("wild", 0, 1, false, config).crowd, 0);
  assert.ok(mix("crushed").conversation < mix("hurt").conversation);
  assert.ok(mix("hurt").conversation < mix("prepare").conversation);
  assert.ok(mix("wild").crowd > mix("relaxed").crowd);
  assert.ok(mix("wild").duck < 0.4);
  config.slots.ambient = { muted: true };
  assert.equal(mix("wild").crowd, 0);
  config.mix.sfxGain = 0;
  assert.equal(mix("interval").effects, 0);
});
