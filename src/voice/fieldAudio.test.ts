import assert from "node:assert/strict";
import test from "node:test";
import { existsSync } from "node:fs";
import type { MatchMove, NoteKind } from "../types";
import { playMatchInterval, type MatchAudio } from "./matchCues";
import { calls, speaker, groundLoops, groundCuts, groundConditions, weatherAt, callLevel, CallSpacing, type FieldCue } from "./fieldAudio";
import { listeningPoints, locate, touchline } from "./stadiumAcoustics";
import { SourceBudget, bufferBytes, db, dynamics, hasRoom, softCeiling } from "./matchMix";
import { DEFAULT_MIX, loadMatchSoundConfig, getSlotConfig } from "./matchSoundConfig";

test("roof, open sides and distance to the field change the balance of rain, wind and traffic", () => {
  const open = groundConditions({ weather: "rain", coveredPct: 0, capacity: 500 });
  const closed = groundConditions({ weather: "rain", coveredPct: 100, capacity: 25000 });
  assert.equal(open.loops.roof, 0);
  assert.ok(closed.loops.roof > 0 && closed.loops.rain < open.loops.rain);
  assert.ok(open.loops.traffic > 0 && closed.loops.traffic === 0);
  assert.ok(groundConditions({ weather: "wind" }).loops.wind > open.loops.wind);
  assert.ok(weatherAt(listeningPoints["Home end"], "roof") > weatherAt(listeningPoints.Aerial, "roof"));
  assert.ok(weatherAt(listeningPoints["Home end"], "rain") < weatherAt(touchline(), "rain"));
  assert.equal(groundConditions({}).loops.rain, 0);
});

test("weather changes contacts on grass, synthetic turf and snow", () => {
  const wet = { weather: "rain", pitchCondition: 25 };
  assert.equal(groundConditions({}).foot, undefined);
  assert.equal(groundConditions(wet).foot, "mud");
  assert.equal(groundConditions({ ...wet, surface: "hybrid" }).foot, "wet");
  assert.equal(groundConditions({ weather: "snow" }).foot, "snow");
  assert.ok(groundConditions(wet).bounce < groundConditions({}).bounce);
  assert.ok(groundConditions({ surface: "artificial" }).bounce > groundConditions({}).bounce);
});

test("all 39 vocal slots and the entire environmental bank are addressed in both formats", () => {
  for (const name of ["grounds", "touchline"])
    for (const ext of ["ogg", "mp3"]) assert.ok(existsSync("public/audio/match/" + name + "." + ext));
  const used = new Set(Object.values(calls).flat());
  assert.deepEqual(
    [...used].sort((a, b) => a - b),
    Array.from({ length: 39 }, (_, i) => i),
  );
  assert.deepEqual([0, 7, 15, 22, 28, 36].map(speaker), ["player", "keeper", "coach", "official", "bench", "breath"]);
  let offset = 0;
  for (const start of Object.values(groundLoops)) {
    assert.equal(start, offset);
    offset += 10;
  }
  for (const [start, width, count] of Object.values(groundCuts)) {
    assert.ok(Math.abs(start - offset) < 0.00001);
    offset += width * count;
  }
  assert.ok(Math.abs(offset - 54.3) < 0.00001);
});

test("short calls have per-role, repeat and interruption gates in real time", () => {
  const spacing = new CallSpacing();
  assert.ok(spacing.accept("pressure", 0, 0));
  assert.ok(!spacing.accept("space", 1, 2));
  assert.ok(!spacing.accept("mark", 10, 2));
  assert.ok(spacing.accept("advantage", 23, 2));
  assert.ok(!spacing.accept("advantage", 23, 3));
  assert.ok(spacing.accept("celebrate", 30, 3));
  assert.ok(!spacing.accept("pressure", 0, 12));
  spacing.reset();
  assert.ok(spacing.accept("pressure", 0, 12));
  assert.ok(callLevel(36, 0) > 0);
  assert.equal(callLevel(36, 9), 0);
  assert.ok(callLevel(12, 35) > callLevel(12, 90));
  assert.equal(callLevel(24, 110), 0);
});

const interval = () => ({
  frames: new Int16Array(47 * 12).fill(-1),
  moves: [] as MatchMove[],
});
type Data = Parameters<typeof playMatchInterval>[1];
function note(kind: NoteKind, team = 0) {
  return { frame: 5, team, kind, minute: 1, stoppage: 0 };
}
function run(data: Partial<Data>) {
  const cues: FieldCue[] = [],
    benches: string[] = [],
    whistles: unknown[] = [];
  let opened = 0;
  const c: MatchAudio = {
    field(cue) {
      cues.push(cue);
    },
    bench(kind, team) {
      benches.push(kind + team);
    },
    whistle(_call, impact) {
      whistles.push(impact);
    },
    moment() {},
    sfx() {},
    opening() {
      opened++;
    },
  };
  playMatchInterval(c, { from: 4, frame: 5, fps: 10, fast: false, notes: [], events: [], ...data });
  return { cues, benches, whistles, opened };
}
const put = (track: ReturnType<typeof interval>, slot: number, x: number, z: number) =>
  track.frames.set([x * 10, z * 10], 5 * 47 + 3 + slot * 2);
test("a real teammate calls from their position and warns of a nearby opponent", () => {
  const track = interval();
  track.moves.push({ kind: "control", frame: 5, slot: 2 });
  put(track, 2, 40, 34);
  put(track, 15, 41, 34);
  assert.deepEqual(run({ track }).cues, []);
  put(track, 4, 61, 32);
  assert.deepEqual(run({ track }).cues, [{ kind: "pressure", team: 0, impact: locate(touchline(), 61, 1.6, 32) }]);
  put(track, 15, 55, 34);
  assert.equal(run({ track }).cues[0].kind, "space");
  const periods = [0, 5].map((frame) => ({ frame, start_minute: 0, length_minutes: 45 }));
  assert.deepEqual(run({ track, periods }).cues[0].impact, locate(touchline(), 44, 1.6, 36));
  track.moves = [{ kind: "carry", control: "sprint", slot: 2, frame: 5 }];
  assert.equal(run({ track }).cues[0].kind, "breath");
  assert.equal(run({ track, fast: true }).cues.length, 0);
  assert.equal(run({ track, from: 5 }).cues.length, 0);
});
test("corners select the defending keeper and throw-ins select the correct coach", () => {
  const track = interval();
  put(track, 11, 103, 36);
  const notes = [note({ type: "corner", taker: 1 }), note({ type: "throw_in", taker: 2, long: true })];
  const { cues, benches } = run({ track, notes });
  assert.equal(cues[0].kind, "flag");
  assert.deepEqual(cues[1], { kind: "mark", team: 1, impact: locate(touchline(), 103, 1.6, 36) });
  assert.deepEqual(benches, ["press1"]);
  assert.equal(run({ track, notes, fast: true }).cues.length, 0);
  track.moves.push({ kind: "keeper_touch", slot: 11, frame: 5, save: "claim" });
  assert.equal(run({ track }).cues[0].kind, "claim");
});
test("officials, whistles and opening gates fire from the same timeline with safe fallback", () => {
  const track = interval();
  track.frames.set([30, 40, 0], 5 * 47);
  const notes = [note({ type: "offside", player: 8, chance: false })];
  const referee = { refX: 49, refY: 54, lastFrame: 4, lastFlip: false };
  const r = run({ notes, track, referee });
  assert.deepEqual(r.cues[0].impact, locate(touchline(), 49, 1.65, 54));
  assert.deepEqual(r.whistles, [r.cues[0].impact]);
  assert.deepEqual(run({ notes, track, referee: { ...referee, lastFrame: -1 } }).cues[0].impact, locate(touchline(), 3, 0, 4));
  const events = [{ kind: { type: "kickoff" as const }, frame: 0, minute: 1, stoppage: 0, team: 2 }];
  assert.equal(run({ events, from: 0 }).opened, 1);
  assert.equal(run({ events, from: 1 }).opened, 0);
  assert.equal(run({ events, from: 0, fast: true }).opened, 0);
});
test("outward balls can hit boards but high balls, goals and restart jumps cannot", () => {
  const track = interval();
  function cross(x: number, z: number, x1: number, z1: number, h = 2) {
    track.frames.set([x, z, 2], 4 * 47);
    track.frames.set([x1, z1, h], 5 * 47);
    return run({ track }).cues;
  }
  assert.equal(cross(420, 664, 425, 681)[0].kind, "board");
  assert.equal(cross(1025, 159, 1050, 160)[0].kind, "board");
  assert.equal(cross(1025, 340, 1051, 340).length, 0);
  assert.equal(cross(420, 664, 425, 681, 14).length, 0);
  assert.equal(cross(420, 615, 425, 681).length, 0);
  assert.equal(cross(420, 677, 425, 681).length, 0);
});
test("peak protection is symmetric, monotone and preserves quiet impacts", () => {
  let last = 0;
  for (let i = 0; i < 600; i++) {
    const s = i / 100,
      output = softCeiling(s);
    assert.ok(output >= last && output <= 0.94);
    assert.ok(Math.abs(output + softCeiling(-s)) < 1e-8);
    if (s < 0.74) assert.equal(output, s);
    last = output;
  }
  assert.equal(db(1), 0);
  assert.equal(db(0), -96);
  assert.ok(dynamics(1).threshold < dynamics(0).threshold);
  assert.ok(dynamics(1).ratio > dynamics(0).ratio);
  assert.equal(bufferBytes({ length: 48000, numberOfChannels: 2 } as AudioBuffer), 384000);
});
test("crowd layers leave space for eight actions and all three whistle blasts, with loop-safe seeking", () => {
  const budget = new SourceBudget();
  const stops: number[] = [];
  for (let i = 0; i < 64; i++) {
    if (i === 44) assert.equal(budget.admit("texture"), false);
    if (i === 52) {
      assert.equal(budget.admit("action"), false);
      assert.ok(budget.admit("whistle", 12));
    }
    assert.ok(budget.admit(i < 44 ? "texture" : i < 52 ? "action" : "whistle"));
    budget.track({
      loop: i < 2,
      stop() {
        stops.push(i);
      },
    } as unknown as AudioScheduledSourceNode);
  }
  assert.equal(hasRoom(64, "whistle"), false);
  assert.deepEqual(budget.read(), { sources: 64, highWater: 64, dropped: 2 });
  budget.stop(true);
  assert.equal(stops.length, 62);
  assert.equal(budget.read().sources, 2);
  budget.stop();
  assert.equal(stops.length, 64);
  assert.equal(budget.read().sources, 0);
});
test("older settings retain the existing mix and default the new channels", () => {
  const previous = Object.getOwnPropertyDescriptor(globalThis, "localStorage");
  try {
    Object.defineProperty(globalThis, "localStorage", {
      configurable: true,
      value: { getItem: () => JSON.stringify({ mix: { sfxGain: 0.7 }, slots: { ambient: { muted: true } } }) },
    });
    const cfg = loadMatchSoundConfig();
    assert.deepEqual(cfg.mix, { ...DEFAULT_MIX, sfxGain: 0.7 });
    assert.equal(getSlotConfig(cfg, "ambient").muted, true);
    assert.equal(getSlotConfig(cfg, "pa").customName, undefined);
  } finally {
    if (previous) Object.defineProperty(globalThis, "localStorage", previous);
    else Reflect.deleteProperty(globalThis, "localStorage");
  }
});
