import type { MatchMove } from "../../../types";

/** Low bits identify held/free/dead and side. High bits encode slot + 1.
 * Only older recordings need the distance fallback, restricted to the
 * recorded side when that information exists. */
export function possessionAt(data: ArrayLike<number>, stride: number, f: number, states?: Uint8Array) {
  const state = states?.[f];
  const phase = state === undefined ? "unknown" : (state & 3) === 0 ? "held" : (state & 3) === 1 ? "free" : "dead";
  const team = state === undefined ? null : (state >> 2) & 1;
  const base = f * stride;
  const present = (k: number) => !(data[k] < 0 && data[k + 1] < 0);
  let carrierIdx = -1;
  const encoded = (state ?? 0) >> 3;
  if (phase === "held" && encoded) {
    const i = encoded - 1;
    if (i < 22 && present(base + 3 + 2 * i)) carrierIdx = i;
  } else if (phase === "held" || (phase === "unknown" && data[base + 2] <= 12)) {
    let nearest = 26 ** 2;
    for (let i = 0; i < 22; i++) {
      const k = base + 3 + 2 * i;
      if (!present(k) || (team !== null && (i < 11 ? 0 : 1) !== team)) continue;
      const d = (data[k] - data[base]) ** 2 + (data[k + 1] - data[base + 1]) ** 2;
      if (d <= nearest) {
        nearest = d;
        carrierIdx = i;
      }
    }
  }
  return { phase, carrierIdx, team: team ?? (carrierIdx < 0 ? null : carrierIdx < 11 ? 0 : 1) } as const;
}

// Keep the integer frame for state lookups. Poses and sound follow the
// fractional instant of contact within that decision interval.
export function moveFrame(move: MatchMove, fps = 10) {
  return Math.max(0, move.frame - ((move.early_ms ?? early.get(move) ?? 0) * fps) / 1000);
}
const early = new WeakMap<MatchMove, number>();
/** A touch at the very start of its interval is recorded without its own
 * time, and would be shown a tenth of a second after the ball had left. */
export function atStart(move: MatchMove, fps: number) {
  early.set(move, 990 / fps);
}

/** The interval is open on the left so a paused clock never repeats contact. */
export function movesBetween(moves: MatchMove[] | undefined, from: number, to: number, fps = 10) {
  if (!moves || from >= to) return [];
  let lo = 0,
    hi = moves.length;
  while (lo < hi) {
    const mid = (lo + hi) >>> 1;
    if (moves[mid].frame <= from) lo = mid + 1;
    else hi = mid;
  }
  let end = lo;
  while (end < moves.length && moves[end].frame <= Math.ceil(to)) end++;
  return moves.slice(lo, end).filter((move) => {
    const frame = moveFrame(move, fps);
    return frame > from && frame <= to;
  });
}

export function trackedMotion(data: Uint8Array, i: number, f: number, t: number, fps: number, flip: boolean, continuous: boolean) {
  const a = f * 66 + i * 3;
  const b = a + 66 < data.length ? a + 66 : a;
  const prev = continuous && f > 0 ? a - 66 : a;
  const signed = (n: number) => (n << 24) >> 24;
  const sign = flip ? -1 : 1;
  const angle = ((data[a] + t * signed(data[b] - data[a])) / 128 + Number(flip)) * Math.PI;
  const v = (k: number) => (signed(data[k]) * sign) / 10;
  const velocity = (axis: number) => v(a + axis) * (1 - t) + v(b + axis) * t;
  const vx = velocity(1),
    vy = velocity(2);
  const ax = (v(a + 1) - v(prev + 1)) * fps;
  const ay = (v(a + 2) - v(prev + 2)) * fps;
  return { angle, vx, vy, ax, ay, speed: Math.hypot(vx, vy) };
}

export function isStrike(m: MatchMove) {
  return m.kind === "pass" || m.kind === "cross" || m.kind === "shot" || m.kind === "clear";
}
export function isBallImpact(m: MatchMove) {
  return m.kind === "net" || m.kind === "woodwork" || m.kind === "bounce";
}
export function isDive(m: MatchMove) {
  return m.kind === "dive" && m.save !== "set" && m.save !== "step" && m.save !== "spread";
}
