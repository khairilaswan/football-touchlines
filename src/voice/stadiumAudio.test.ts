import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import test from "node:test";
import { supporterCuts } from "./crowdBanks";
import { pitchLocation } from "./matchCues";
import { clubStyle, styleFor, styles, type StadiumSound } from "./supporters";
import { endEnergy, evolve, freshMood, react, type Mood } from "./supporterMood";
import { diffuseTail, groundAcoustics, listeningPoints, locate, perspective, sectionPosition, touchline } from "./stadiumAcoustics";

test("cover, stand closures and occupancy affect the stadium independently", () => {
  const stadium: StadiumSound = { capacity: 20000, attendance: 18000, coveredPct: 0 };
  const open = groundAcoustics(stadium);
  const closed = groundAcoustics({ ...stadium, coveredPct: 100 });
  const empty = groundAcoustics({ ...stadium, attendance: 0 });
  assert.ok(open.decay < closed.decay && open.tail < closed.tail);
  assert.ok(empty.decay > open.decay && empty.cutoff > open.cutoff);
  const bowl = {
    closed: [false, true, false, false],
    design: {
      sides: [100, 100, 0, 100].map((cover, i) => ({
        name: "",
        capacity: 5000,
        tiers: i === 0 ? 3 : 1,
        cover,
        hospitality: false,
        colour: "",
      })),
      corners: [true, true, true, true],
      style: "arena" as const,
      screens: 0,
      towers: false,
      tunnel: true,
      dugouts: true,
      digital: false,
    },
  };
  const { walls, decay } = groundAcoustics({ ...stadium, bowl });
  assert.equal(walls[1].gain, walls[3].gain * 0.5);
  assert.ok(walls[0].delay > walls[2].delay);
  assert.ok(walls[3].gain > walls[2].gain);
  assert.ok(walls.every((w) => w.delay > 0 && w.delay < 0.4));
  bowl.design.corners.fill(false);
  assert.ok(decay > groundAcoustics({ ...stadium, bowl }).decay);
  assert.ok(Number.isFinite(groundAcoustics({ attendance: 0, capacity: 0 }).decay));
});

test("stereo reverb is deterministic, energy-normalised and leaves direct sound clear", () => {
  const energy = (a: Float32Array) => a.reduce((sum, v) => sum + v * v, 0);
  for (const rate of [44100, 48000]) {
    const left = diffuseTail(rate, 1.8, 0);
    assert.deepEqual(left, diffuseTail(rate, 1.8, 0));
    assert.notDeepEqual(left, diffuseTail(rate, 1.8, 1));
    assert.ok(Math.abs(energy(left) - 1) < 1e-6);
    assert.equal(energy(left.slice(0, Math.floor(0.055 * rate))), 0);
    assert.ok(energy(left.slice(rate)) < 0.001);
  }
});

test("a head turn reverses the pitch and stands, a half-time switch only reverses the pitch", () => {
  const ear = touchline();
  const data = { from: 0, frame: 4, events: [], notes: [], fast: false, fps: 10, listener: ear };
  const ball = () => pitchLocation(data, 4, [8900, 3400, 0]);
  const visitors = () => sectionPosition(ear, 1, 105, 68);
  const first = ball(),
    right = visitors();
  assert.ok(first.pan! > 0 && right.pan > 0);
  ear.rightX = -1;
  assert.equal(ball().pan, -first.pan!);
  assert.equal(visitors().pan, -right.pan);
  const periods = [0, 4].map((frame) => ({ frame, start_minute: 0, length_minutes: 45 }));
  const swapped = pitchLocation({ ...data, periods }, 4, [8900, 3400, 0]);
  assert.equal(swapped.pan, first.pan);
  assert.equal(visitors().pan, -right.pan);
  assert.ok(locate(listeningPoints["Home end"], 10, 0, 55).pan > 0);
  assert.ok(locate(listeningPoints["Away end"], 10, 0, 55).pan < 0);
});

test("fan, manager and aerial perspectives change balance and distance", () => {
  const fan = listeningPoints["Home end"],
    manager = listeningPoints.Manager,
    aerial = listeningPoints.Aerial;
  assert.ok(perspective(fan).crowd > perspective(manager).crowd);
  assert.ok(perspective(manager).pitch > perspective(fan).pitch);
  assert.ok(perspective(aerial).cutoff < perspective(manager).cutoff);
  const home = sectionPosition(fan, 0, 105, 68),
    away = sectionPosition(fan, 1, 105, 68);
  assert.ok(home.gain > away.gain && home.cutoff > away.cutoff);
  assert.ok(sectionPosition({ ...aerial, y: 500 }, 1, 105, 68).gain > 0);
});

const pair = (): [Mood, Mood] => [freshMood(), freshMood()];
test("sustained pressure builds anticipation and real-time decay is frame-rate independent", () => {
  const [ours, theirs] = pair();
  evolve(ours, 3, 1);
  evolve(theirs, 3, -1);
  assert.ok(ours.anticipation > theirs.anticipation && theirs.anticipation > 0);
  const split = { ...ours };
  evolve(ours, 5, 0);
  for (let i = 0; i < 50; i++) evolve(split, 0.1, 0);
  assert.ok(Math.abs(ours.anticipation - split.anticipation) < 1e-8);
  assert.ok(endEnergy(ours, 90, -3).bed < endEnergy(ours, 90, 0).bed);
});

test("a late equaliser releases frustration, quiets the other end and then settles", () => {
  const moods = pair();
  const a = react(moods, "miss", 1, 80, 1);
  const b = react(moods, "woodwork", 1, 82, 1);
  assert.ok(b.intensity > a.intensity);
  const goal = react(moods, "goal_away", undefined, 90, 0);
  assert.equal(goal.side, 1);
  assert.equal(goal.answers[0].side, 0);
  assert.equal(goal.answers[0].response, "gasp");
  assert.ok(goal.intensity > react(pair(), "goal_away", 1, 90, 0).intensity);
  assert.ok(goal.intensity > react(pair(), "goal_away", 1, 90, -4).intensity);
  const [home, away] = moods;
  assert.ok(endEnergy(away, 90, 0).bed > 4 * endEnergy(home, 90, 0).bed);
  evolve(home, 28, 0);
  evolve(away, 28, 0);
  assert.ok(home.shock < 0.01 && away.celebration < 0.02);
});

test("the two ends answer saves, penalties, cards, VAR and the final whistle independently", () => {
  const moods = pair();
  assert.equal(react(moods, "save", 0, 45, 0).answers[0].side, 1);
  assert.equal(react(moods, "penalty_away", undefined, 51, 0).answers[0].response, "boo");
  assert.equal(react(moods, "red", 0, 52, 0).answers[0].response, "clap");
  assert.equal(moods[0].frustration, 1);
  react(moods, "goal_home", 0, 65, 1);
  const reversed = react(moods, "var_boo", undefined, 66, 0);
  assert.equal(reversed.answers[0].response, "cheer");
  assert.equal(moods[0].celebration, 0);
  assert.equal(moods[1].celebration, 1);
  const whistle = react(moods, "full_time", undefined, 90, -1);
  assert.equal(whistle.answers.find((a) => a.side === 1)?.response, "cheer");
});

test("regional applause and club timing travel consistently with the club", () => {
  assert.equal(new Set(styles.map((s) => s.claps.join("/"))).size, styles.length);
  for (const style of styles) {
    assert.deepEqual(clubStyle(style), style);
    const a = clubStyle(style, 26),
      b = clubStyle(style, 27);
    assert.notDeepEqual(a.claps, b.claps);
    assert.ok(a.claps.every((t, i) => (i === 0 ? t === 0 : t > a.claps[i - 1])));
    assert.ok(a.replyDelay > 0 && a.interval > a.replyDelay);
  }
  assert.deepEqual(clubStyle(styleFor("Malaysia"), 3), clubStyle(styleFor("MAS"), 3));
  assert.notDeepEqual(clubStyle(styleFor("ITA"), 3), clubStyle(styleFor("MAS"), 3));
});

test("supporter replies have non-overlapping cuts and ship in both offline formats", () => {
  let end = 0;
  for (const [start, width, count] of Object.values(supporterCuts)) {
    assert.ok(start >= end - 1e-6 && width > 0 && count > 0);
    end = start + count * width;
  }
  assert.equal(end, 20.2);
  for (const ext of ["mp3", "ogg"]) assert.ok(existsSync("public/audio/match/support." + ext));
});
