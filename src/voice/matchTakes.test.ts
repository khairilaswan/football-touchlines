import assert from "node:assert/strict";
import test from "node:test";
import { SOUND_SLOTS } from "./matchSoundConfig";
import { bankCut, responses } from "./crowdBanks";
import { existsSync } from "node:fs";
import { reactions, TakeRotation, type StemKey } from "./matchTakes";
import { contactTake, distanceMix, effects, whistlePattern } from "./pitchSounds";

test("every match sound has three or more distinct takes", () => {
  const all = { ...reactions, ...effects };
  assert.deepEqual(Object.keys(all).sort(), SOUND_SLOTS.map((s) => s.id).sort());
  for (const [id, takes] of Object.entries(all)) {
    assert.ok(takes.length >= 3, id);
    assert.equal(new Set(takes.map(({ name, ...sound }) => JSON.stringify(sound))).size, takes.length, id);
  }
});
test("every layer falls inside the audible part of its source", () => {
  const end: Record<StemKey, number> = { ambient: 18, groan: 7, ovation: 11, terrace: 11, eruption: 10, protest: 12, applause: 4.2 };
  for (const variants of Object.values(reactions))
    for (const take of variants) {
      assert.ok(take.layers.length);
      for (const l of take.layers) {
        assert.ok(l.offset >= 0 && l.length > 0 && l.offset + l.length <= end[l.stem] + 0.001, take.name);
        assert.ok(l.gain > 0 && l.rate > 0 && l.delay >= 0 && l.attack < l.length / l.rate, take.name);
      }
    }
});
test("rotation exhausts every choice without repeating across a reshuffle or mixing occasions", () => {
  for (const rand of [() => 0, () => 0.999, Math.random]) {
    const rotation = new TakeRotation(rand);
    for (const n of [3, 4]) {
      let previous = -1;
      for (let round = 0; round < 120; round++) {
        const picks = new Set<number>();
        for (let i = 0; i < n; i++) {
          const draw = rotation.next("test" + n, n);
          assert.notEqual(draw, previous);
          assert.ok(draw >= 0 && draw < n);
          previous = draw;
          rotation.next("other", 4);
          picks.add(draw);
        }
        assert.equal(picks.size, n);
      }
    }
  }
});
test("whistle cadences preserve the double and triple signals, with a held last blast", () => {
  for (const i of effects.sfx_whistle.keys()) {
    const foul = whistlePattern("foul", i)[0].length;
    assert.ok(whistlePattern("offside", i)[0].length < foul);
    assert.ok(whistlePattern("booking", i)[0].length > foul);
    for (const call of ["half_time", "full_time"] as const) {
      const blasts = whistlePattern(call, i);
      assert.equal(blasts.length, call === "half_time" ? 2 : 3);
      assert.ok(blasts[blasts.length - 1].length > foul * 2);
      for (let j = 1; j < blasts.length; j++) assert.ok(blasts[j].delay > blasts[j - 1].delay + blasts[j - 1].length);
    }
  }
});

test("recorded takes stay in their own slots and rotate independently by contact type", () => {
  const rotation = new TakeRotation();
  const clips = [
    effects.sfx_kick,
    effects.sfx_glove,
    effects.sfx_header,
    effects.sfx_bounce,
    effects.sfx_net,
    effects.sfx_post,
    effects.sfx_tackle,
  ]
    .flat()
    .sort((a, b) => a.offset - b.offset);
  assert.equal(clips.length, 46);
  for (const [i, clip] of clips.entries()) {
    assert.ok(clip.offset >= 0 && clip.offset + clip.length < (clips[i + 1]?.offset ?? 18.56));
  }
  for (const strike of ["pass", "drive", "touch"] as const) {
    const picks = Array.from({ length: strike === "touch" ? 7 : 6 }, () => contactTake("kick", { strike }, rotation).name);
    assert.equal(new Set(picks).size, picks.length);
    assert.ok(picks.every((n) => n.toLowerCase().startsWith(strike)));
  }
  for (let i = 0; i < 50; i++) {
    assert.ok(contactTake("post", {}, rotation));
    assert.match(contactTake("post", { surface: "post" }, rotation).name, /^Post/);
    assert.match(contactTake("post", { surface: "bar" }, rotation).name, /^Crossbar/);
  }
  assert.match(contactTake("post", { surface: "post" }, rotation).name, /^Post/);
  assert.equal(contactTake("kick", {}, rotation, 18), effects.sfx_kick[18]);
});

test("all crowd cues have local reactions and never read the next cut", () => {
  assert.deepEqual(
    Object.keys(responses).sort(),
    Object.keys(reactions)
      .filter((id) => id !== "ambient")
      .sort(),
  );
  for (const bank of ["sideline", "local", "stand"] as const) {
    for (const ext of ["ogg", "mp3"]) assert.ok(existsSync(`public/audio/match/${bank}.${ext}`));
    let end = bank === "sideline" ? 0 : 18;
    for (const key of ["cheer", "gasp", "clap", "appeal"] as const) {
      for (let i = 0; i < 2; i++) {
        const { offset, length } = bankCut(bank, key, i);
        assert.ok(offset >= end);
        end = offset + length;
      }
    }
    assert.ok(end < (bank === "sideline" ? 12 : 40));
  }
});

test("far impacts are quieter, darker and later with bounded latency", () => {
  const near = distanceMix(9);
  const far = distanceMix(76);
  assert.ok(near.gain > far.gain * 2.8);
  assert.ok(near.cutoff > far.cutoff * 3);
  assert.ok(near.delay < far.delay && distanceMix(200).delay < 0.1);
});
