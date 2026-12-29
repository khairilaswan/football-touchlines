import type { MatchMove } from "../../../../types";
import type { MatchFrame } from "../matchFrame";
import { moveFrame } from "../tracking";

// A dive marker records the keeper's first reaction. A long free kick can
// still have most of its flight left at this point.
const FLIGHT = 2.5;

/** Link one attempt to its own touch, stopping at a rebound or a new shot. */
export function keeperTouch(f: MatchFrame, dive: MatchMove) {
  const start = moveFrame(dive, f.fps);
  const moves = f.movesFrom(start - 0.001, start + FLIGHT * f.fps);
  for (const m of moves.length ? moves : f.moves) {
    if (m.slot !== dive.slot || m === dive) continue;
    if (moveFrame(m, f.fps) < start) continue;
    if (m.kind === "keeper_touch") return m;
    if (m.kind === "dive" || (m.kind === "keeper_set" && moveFrame(m, f.fps) > start)) break;
  }
}

export function precedingDive(f: MatchFrame, touch: MatchMove) {
  const end = moveFrame(touch, f.fps);
  const moves = f.movesFrom(end - FLIGHT * f.fps - 0.001, end);
  for (let i = moves.length - 1; i >= 0; i--) {
    const m = moves[i];
    if (m.slot !== touch.slot || m === touch) continue;
    if (m.kind === "dive") return m;
    if (m.kind === "keeper_set" || m.kind === "keeper_touch") break;
  }
}

/** On a miss there is no contact marker. Find the instant the *shown* ball
 * passes the gloves, interpolating between fine samples on either end. */
export function crossing(f: MatchFrame, dive: MatchMove, x: number, ball: { x: number; y: number; z: number }) {
  const out = x < f.L / 2 ? 1 : -1;
  const line = x + out * 0.4;
  const start = moveFrame(dive, f.fps);
  const limit = Math.min(start + FLIGHT * f.fps, f.total - 1);
  const next = f.movesFrom(start, limit).find(m => (m.slot === dive.slot && m.kind === "keeper_set") || m.kind === "shot");
  const end = next ? moveFrame(next, f.fps) : limit;
  if (!f.placeAt(-1, start, ball)) return;
  for (let a = start; a < end;) {
    const b = Math.min(a + 1 / 3, end);
    const before = (ball.x - line) * out;
    if (!f.placeAt(-1, b, ball)) return;
    const after = (ball.x - line) * out;
    if (before > 0 && after <= 0 && before - after < 4) {
      const at = a + (b - a) * before / (before - after);
      f.placeAt(-1, at, ball);
      ball.y += 0.119;
      return at / f.fps;
    }
    a = b;
  }
}
