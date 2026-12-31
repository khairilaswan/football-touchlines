import { expect, test } from "bun:test";
import type { Shout, TalkPhase } from "../../../../types";
import { changes, heard, landed, manner, posture, seconds, spirits } from "./mood";

const at = (phase: TalkPhase, lead = 0) => ({ phase, lead });
const man = { minutes: 45, rating: 6.6, goals: 0, red: false, injured: false };
const all = Array.from({ length: 20 }, (_, i) => i / 20);

test("a talk, the score and his own match move a player, and before the match only the talk and his morale do", () => {
  expect(spirits(at("pre_match"), 0, 0)).toBe(0);
  expect(spirits(at("pre_match"), 0.2, 0)).toBeGreaterThan(0);
  expect(spirits(at("pre_match", 3), 0, -50)).toBe(spirits(at("pre_match"), 0, -50));
  expect(spirits(at("half_time", 2), 0, 0, man)).toBeGreaterThan(spirits(at("half_time", -2), 0, 0, man));
  expect(spirits(at("full_time", -1), 0, 0, man)).toBeLessThan(spirits(at("half_time", -1), 0, 0, man));
  expect(spirits(at("half_time"), 0, 0, { ...man, goals: 1 })).toBeGreaterThan(0);
  expect(spirits(at("half_time"), 0, 0, { ...man, red: true })).toBeLessThan(-0.5);
  // Who sat on the bench has no rating to be proud or ashamed of.
  expect(spirits(at("half_time"), 0, 0, { ...man, minutes: 0, rating: 9 })).toBe(0);
  expect(spirits(at("full_time", 9), 1, 100, man)).toBe(1);
});

test("the way he sits and the word above his head agree", () => {
  const down = ["sunk", "crown", "brow", "low"];
  for (const own of all) {
    expect(down).toContain(posture(-0.9, own));
    expect(["keen", "ready"]).toContain(posture(0.9, own));
    expect(["sunk", "crown", "brow"]).not.toContain(posture(0, own));
  }
  expect([-0.9, -0.3, 0, 0.4, 0.9].map(manner)).toEqual(["Head down", "Flat", "Listening", "Up for it", "Fired up"]);
  expect([-0.9, 0.4, 0.9].map((s) => manner(s, "full_time"))).toEqual(["Gutted", "Pleased", "Buzzing"]);
  // A room in one mood is no row of copies.
  for (const spirit of [-0.9, -0.3, 0, 0.4, 0.9]) expect(new Set(all.map((own) => posture(spirit, own))).size).toBeGreaterThan(1);
});

test("the first reaction shows how it was said, and never that it worked", () => {
  const tones: Shout[] = ["encourage", "praise", "focus", "fire_up", "demand_more", "calm_down", "rage"];
  for (const tone of tones) for (const own of all) expect(["clap", "fist", "shake"]).not.toContain(heard(tone, own));
  expect(heard("rage", 0.2)).toBe("start");
});

test("the second shows what the game says that it did to him", () => {
  for (const own of all) {
    expect(landed(0, own)).toBeUndefined();
    expect(["clap", "fist", "nod"]).toContain(landed(0.3, own)!);
    expect(["nod", "attend"]).toContain(landed(0.08, own)!);
    for (const loss of [-0.3, -0.08]) expect(["shake", "drop"]).toContain(landed(loss, own)!);
  }
});

test("only those who feel different have changed", () => {
  const before = new Map([[1, 0.1], [2, 0.2], [3, 0]]),
    after = new Map([[1, 0.1], [2, -0.1], [4, 0.5]]);
  const found = changes(before, after);
  expect([...found.keys()]).toEqual([2]);
  expect(found.get(2)).toBeCloseTo(-0.3);
});

test("a line takes a believable time", () => {
  expect(seconds("Yes.")).toBe(1.6);
  expect(seconds("word ".repeat(200))).toBe(9);
});
