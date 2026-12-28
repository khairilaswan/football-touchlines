import test from "node:test";
import assert from "node:assert/strict";
import type { MatchMove, MatchTrack } from "../../../types";
import { BallPath } from "./ballPath";

const FPS = 10,
  SLOT = 4,
  MATE = 7;

/** One runs with the ball and passes it to another, recorded the way the engine does: the ball
 * lies up to a metre from the boot at a touch, and stands still for a tenth of a second before the pass. */
function run() {
  const n = 90;
  const fine = new Int16Array(141 * n).fill(-1);
  const states = new Uint8Array(n).fill(((SLOT + 1) << 3) | 0);
  const player = (t: number): [number, number] => [20 + 5 * t, 30];
  const touches = [0.8, 1.35, 1.9, 2.45, 3];
  const wide = [0.35, -0.9, 0.1, 0.85, 0.3];
  const spots = touches.map((t, i): [number, number] => [player(t)[0] + 0.5 + 0.35 * (i % 2), 30 + wide[i]]);
  const pass = 3.6;
  const from: [number, number] = [player(pass)[0] + 0.95, 30.2];
  const to: [number, number] = [58, 41];
  const got = 5.4;
  const key: [number, number, number][] = [[0, 22, 30], ...touches.map((t, i): [number, number, number] => [t, ...spots[i]]), [pass - 0.1, ...from], [pass, ...from], [got, ...to], [9, to[0] + 3, to[1]]];
  const ball = (t: number): [number, number] => {
    let k = 0;
    while (k < key.length - 2 && key[k + 1][0] <= t) k++;
    const [a, x0, y0] = key[k],
      [b, x1, y1] = key[k + 1];
    const u = Math.max(0, Math.min(1, (t - a) / (b - a)));
    return [x0 + (x1 - x0) * u, y0 + (y1 - y0) * u];
  };
  const motion = new Uint8Array(66 * n);
  for (let i = 0; i < n * 3; i++) {
    const t = (i - 2) / 30;
    fine.set([...ball(t), 0].map((v) => Math.round(v * 100)), i * 47);
    fine.set(player(Math.min(t, 6)).map((v) => Math.round(v * 100)), i * 47 + 3 + 2 * SLOT);
    fine.set([5750, 4090], i * 47 + 3 + 2 * MATE);
    if (i % 3 === 2) motion.set([0, 50, 0], ((i - 2) / 3) * 66 + SLOT * 3);
  }
  const move = (kind: MatchMove["kind"], t: number, slot: number, [x, y]: [number, number], more: Partial<MatchMove> = {}) => {
    const frame = Math.ceil(t * FPS - 1e-6);
    return { kind, frame, early_ms: (frame / FPS - t) * 1000, slot, contact: [Math.round(x * 100), Math.round(y * 100), 0], left: false, ...more } as MatchMove;
  };
  states.fill(1, 36, 54);
  states.fill(((MATE + 1) << 3) | 0, 54);
  const moves = [
    ...touches.map((t, i) => move("carry", t, SLOT, spots[i], { surface: "instep" })),
    move("pass", pass, SLOT, from, { surface: "inside", speed: 14 }),
    move("control", got, MATE, to, { surface: "inside" }),
  ];
  return { track: { fine, ball_state: states, moves, motion } as unknown as MatchTrack, n, player, touches, pass, got };
}

test("the ball rolls from boot to boot, without stopping or jumping on the way", () => {
  const { track, n, touches, pass, got } = run();
  const path = BallPath.from(track, n, FPS)!;
  let last = path.at(track, touches[1] * FPS, { x: 0, y: 0, z: 0 });
  for (let t = touches[1] + 1 / 60; t < got - 0.02; t += 1 / 60) {
    const b = path.at(track, t * FPS, { x: 0, y: 0, z: 0 });
    const v = Math.hypot(b.x - last.x, b.y - last.y) * 60;
    assert.ok(v < 16, `${v.toFixed(1)} m/s at ${t.toFixed(2)} s`);
    assert.ok(v > 1.4, `stands still at ${t.toFixed(2)} s, ${v.toFixed(1)} m/s`);
    last = b;
  }
  assert.ok(pass < got);
});

test("every touch is played where a boot can reach it, and the ball is there at that moment", () => {
  const { track, n, player, touches } = run();
  const path = BallPath.from(track, n, FPS)!;
  track.moves!.slice(0, touches.length + 1).forEach((m) => {
    const t = (m.frame - m.early_ms! / 100) / FPS;
    const [px, py] = player(t);
    const c = path.contact(m)!;
    const ahead = c.x - px,
      side = Math.abs(c.y - py);
    assert.ok(ahead > 0.2 && ahead < 0.95, `${m.kind} at ${t.toFixed(2)} s is ${ahead.toFixed(2)} m ahead`);
    assert.ok(side < 0.45, `${m.kind} at ${t.toFixed(2)} s is ${side.toFixed(2)} m to the side`);
    const b = path.at(track, t * FPS, { x: 0, y: 0, z: 0 });
    assert.ok(Math.hypot(b.x - c.x, b.y - c.y) < 0.03, `the ball is ${Math.hypot(b.x - c.x, b.y - c.y).toFixed(2)} m away`);
  });
});

test("a live recording draws the same path as the finished one, and neither is written to", () => {
  const whole = run(),
    live = run();
  const kept = whole.track.fine!.slice(),
    contacts = JSON.stringify(whole.track.moves!.map((m) => m.contact));
  const full = BallPath.from(whole.track, whole.n, FPS)!;
  const moves: MatchMove[] = [];
  for (let f = 40; f <= 80; f += 5) {
    while (moves.length < live.track.moves!.length && live.track.moves![moves.length].frame < f) moves.push(live.track.moves![moves.length]);
    const now = { ...live.track, moves, fine: live.track.fine!.slice(0, f * 141), ball_state: live.track.ball_state!.slice(0, f) };
    const path = BallPath.from(now, f, FPS)!;
    for (let t = 1; t < f / FPS - 1.2; t += 0.13) {
      const a = path.at(now, t * FPS, { x: 0, y: 0, z: 0 }),
        b = full.at(whole.track, t * FPS, { x: 0, y: 0, z: 0 });
      assert.ok(Math.hypot(a.x - b.x, a.y - b.y, a.z - b.z) < 0.02, `${Math.hypot(a.x - b.x, a.y - b.y).toFixed(2)} m apart at ${t.toFixed(2)} s with ${f} frames`);
    }
  }
  assert.deepEqual(whole.track.fine, kept);
  assert.equal(JSON.stringify(whole.track.moves!.map((m) => m.contact)), contacts);
});
