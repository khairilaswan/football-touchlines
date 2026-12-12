import test from "node:test";
import assert from "node:assert/strict";
import { decodeTrack, MatchBuffer, unpack } from "../../../replayCodec";
import type { Replay, MatchTrack, MatchEvent } from "../../../types";
import { presentMatch, commentarySamples } from "./presentation";
import { createOfficialsState } from "./pitchDraw";
import { movesBetween, possessionAt } from "./tracking";
import { interception, release } from "./three/motion";

const pitch = { fps: 10, frame_len: 47, pitch_length: 105, pitch_width: 68, slot_players: Array.from({ length: 22 }, (_, i) => i + 100) };
const frames = Int16Array.from(Array.from({ length: 40 }, () => [300, 340, 0, ...pitch.slot_players.flatMap((_, i) => [300 + i, 340])]).flat());
const track: MatchTrack = {
  frames,
  ball_state: Uint8Array.from({ length: 40 }, (_, i) => [8 * 13 + 4, 5, 2, 8 * 4][Math.floor(i / 10)]),
  motion: new Uint8Array(66 * 40),
  moves: [
    { frame: 10, kind: "pass", slot: 12, left: false, direction: 64, speed: 16 },
    { frame: 12, kind: "dive", slot: 0, direction: 192 },
    { frame: 14, kind: "header", slot: 18, jump: 54 },
    { frame: 20, kind: "contact", slot: 3, opponent: 14 },
    { frame: 32, kind: "throw", slot: 8, direction: 64 },
  ],
};
const sub: MatchEvent = { frame: 28, minute: 1, stoppage: 0, team: 0, kind: { type: "substitution", off: 103, on: 333 } };
const at = (f: number, data = track) => presentMatch(pitch, data, [], [sub], [], f, createOfficialsState(105, 68))!;

test("a close opponent cannot claim a pass, loose ball or stoppage", () => {
  assert.equal(at(9.99).sample.carrierIdx, 12);
  assert.deepEqual(at(10).sample.possession, { phase: "free", team: 1, carrierIdx: -1 });
  assert.equal(at(20).sample.carrierIdx, -1);
  assert.equal(at(30).sample.slots[at(30).sample.carrierIdx], 333);
  assert.deepEqual(
    commentarySamples(pitch, track, [], [sub]).map((s) => s.holder),
    [112, null, null, 333],
  );
  assert.equal(possessionAt(frames, 47, 0, Uint8Array.of(4)).carrierIdx, 11);
  assert.equal(possessionAt(frames, 47, 0, Uint8Array.of(1)).carrierIdx, -1);
});

test("facing takes the shortest arc, and velocity and acceleration rotate with the pitch", () => {
  const motion = track.motion!.slice();
  motion.set([255, 10, 246], 0);
  motion.set([1, 15, 240], 66);
  const half = at(0.5, { ...track, motion }).sample.coords[0]!;
  assert.ok(Math.abs(Math.sin(half.angle)) < 1e-6);
  assert.equal(half.vx, 1.25);
  const periods = [0, 1].map((frame, i) => ({ frame, start_minute: i * 45, length_minutes: 45 }));
  const pos = presentMatch(pitch, { ...track, motion }, periods, [], [], 1, createOfficialsState(105, 68))!.sample.coords[0]!;
  assert.equal(pos.vx, -1.5);
  assert.equal(pos.vy, 1.6);
  assert.equal(pos.ax, -5);
  assert.ok(Math.abs(pos.ay - 6) < 1e-6);
  assert.ok(Math.cos(pos.angle) < -0.99);
});

test("strikes, dives, aerials and collisions replay without proximity guesses", () => {
  const strike = release(at(10).sample)!;
  assert.equal(strike.index, 12);
  assert.equal(strike.left, false);
  assert.equal(strike.yaw, 0);
  assert.equal(interception(at(15).sample, [], 0)?.side, -1);
  assert.equal(interception(at(15).sample, [], 11), undefined);
  assert.equal(at(14).actors.jumps.get(18), 0.54);
  assert.equal(at(15).actors.diveAngles.get(0), Math.PI * 1.5);
  assert.equal(at(32).actors.throws.get(8), 0);
  assert.equal(release(at(32).sample), undefined);
  assert.equal(at(20).actors.poses.get(3), "down");
  assert.equal(at(1).actors.poses.size, 0);
  assert.equal(release(at(1).sample), undefined);
  assert.deepEqual(movesBetween(track.moves, 10, 12), [track.moves![1]]);
  assert.deepEqual(movesBetween(track.moves, 12, 12), []);
});

test("typed live buffers grow across arbitrary chunks and seek like a complete recording", () => {
  const stream = new MatchBuffer(47);
  for (let first = 0; first < 40; first += 5) {
    const end = first + 5;
    stream.push({
      first_frame: first,
      frames: frames.slice(first * 47, end * 47),
      ball_state: track.ball_state!.slice(first, end),
      motion: track.motion!.slice(first * 66, end * 66),
      moves: track.moves!.filter((m) => m.frame >= first && m.frame < end),
    });
    assert.equal(stream.frames.length, end * 47);
  }
  for (const n of [30, 1, 12.5, 9, 13, 0, 39]) {
    const live = at(n, stream),
      replay = at(n);
    assert.deepEqual(live.sample.coords, replay.sample.coords);
    assert.deepEqual(live.sample.possession, replay.sample.possession);
    assert.deepEqual(live.sample.moves, replay.sample.moves);
    assert.deepEqual(live.actors, replay.actors);
  }
  assert.throws(() => stream.push({ first_frame: 0, frames }), /out of order/);
  assert.throws(() => stream.push({ first_frame: 40, frames }), /incomplete/);
});

test("R1 Rust fixtures decode exactly, numeric legacy arrays load, corrupt tracks fail early", () => {
  assert.deepEqual([...unpack("R1:BQAAAHb///cAgK8CAA==", 47, true)], [-1, 0, 32767, -32768, 42]);
  assert.deepEqual([...unpack("R1:CQAAAPf/D/h/f/ABj/D/Bg==", 3, false)], [0, 255, 128, 127, 7, 1, 8, 255, 0]);
  assert.throws(() => unpack("R1:AQAAAA8=", 47, true), /Truncated/);
  assert.throws(() => unpack("R1://///w==", 47, true), /length/);
  const old = decodeTrack<Replay>({ ...pitch, periods: [], frames: Array.from(frames) });
  assert.deepEqual(old.frames, frames);
  assert.equal(at(0, old).sample.carrierIdx, 0);
  assert.throws(() => decodeTrack<Replay>({ ...pitch, periods: [], frames: [1, 2] }), /Misaligned/);
});
