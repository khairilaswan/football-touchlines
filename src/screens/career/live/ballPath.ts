import type { MatchMove, MatchTrack } from "../../../types";
import type { Restarts } from "./deadBall";
import { atStart, moveFrame } from "./tracking";

// The path the ball takes on screen. The recording holds where the ball was
// thirty times a second, and the instant and place of every touch. Played
// back as it stands, the ball stops dead for a tenth of a second before each
// pass, drops to the grass and back up at a high first touch, and is played
// from spots a boot could not reach. Here it runs through the touches as a
// ball does: rolling from boot to boot, in one curve from a kick to the next
// touch, and close enough to the player for the foot to be there.
//
// Everything is in the recording's own metres, before the half-time change
// of ends. Results never read any of this.

export interface Spot {
  x: number;
  y: number;
  z: number;
}

/** One touch, bounce or knock against the frame. */
interface Knot extends Spot {
  /** In recorded frames. */
  at: number;
  /** -1 when it is not somebody's touch. */
  slot: number;
  kind: MatchMove["kind"];
  /** How far the touch is shown from where it was recorded. */
  dx: number;
  dy: number;
  dz: number;
  /** The same player had the ball all the way from the touch before. */
  held: boolean;
  /** Recorded to the millisecond, and not just to its interval. */
  sharp: boolean;
}

const TOUCH = new Set<MatchMove["kind"]>(["control", "touch", "pass", "cross", "shot", "clear", "header", "keeper_touch", "carry", "throw"]);
const STRIKE = new Set<MatchMove["kind"]>(["pass", "cross", "shot", "clear"]);
const IMPACT = new Set<MatchMove["kind"]>(["bounce", "woodwork", "net"]);

const clamp = (n: number, a: number, b: number) => Math.max(a, Math.min(b, n));
const ease = (n: number) => {
  const u = clamp(n, 0, 1);
  return u * u * (3 - 2 * u);
};
/** Bend a value back towards a range, without a corner at its ends. */
function within(n: number, low: number, high: number, give = 0.12) {
  if (n < low) return low - give * (1 - Math.exp((n - low) / give));
  if (n > high) return high + give * (1 - Math.exp((high - n) / give));
  return n;
}

const signed = (n: number) => (n << 24) >> 24;

export class BallPath {
  /** Every touch, bounce and knock, in order. */
  private readonly knots: Knot[] = [];
  /** The touches alone, as places in `knots`. */
  private readonly touches: number[] = [];
  private readonly of = new WeakMap<MatchMove, Knot>();
  private read = 0;
  private scanned = 0;
  /** Samples to show elsewhere, where the recorded ball stops dead by itself and then runs on. */
  private readonly mended = new Map<number, Spot>();

  /** What is shown while the ball is dead. */
  restarts?: Restarts;

  constructor(private readonly fps: number) {}

  private static readonly paths = new WeakMap<MatchMove[], BallPath>();
  /** The path of a recording. A live one grows, and so does its path. */
  static from(track: Partial<MatchTrack> | undefined, frames: number, fps: number) {
    const { fine, moves } = track ?? {};
    if (!fine || !moves || fine.length !== frames * 141) return;
    let path = BallPath.paths.get(moves);
    if (!path) BallPath.paths.set(moves, (path = new BallPath(fps)));
    path.grow(track as MatchTrack);
    return path;
  }

  private grow(track: MatchTrack) {
    const moves = track.moves!;
    const { knots, touches } = this;
    if (moves.length < this.read) {
      this.read = knots.length = touches.length = 0;
    }
    for (; this.read < moves.length; this.read++) {
      const m = moves[this.read];
      const touch = TOUCH.has(m.kind);
      if (!m.contact || (!touch && !IMPACT.has(m.kind))) continue;
      if (touch && m.early_ms === undefined) this.settle(track, m);
      const at = moveFrame(m, this.fps);
      // A catch or a first touch can be recorded twice, for the hands and for the control.
      const same = touch && touches.length ? knots[touches[touches.length - 1]] : undefined;
      if (same && same.slot === m.slot && Math.abs(same.at - at) < 0.02) {
        this.of.set(m, same);
        continue;
      }
      const [x, y, z] = m.contact;
      const knot: Knot = { at, slot: touch ? m.slot : -1, kind: m.kind, x: x / 100, y: y / 100, z: Math.max(0, z / 100), dx: 0, dy: 0, dz: 0, held: false, sharp: m.early_ms !== undefined };
      let i = knots.length;
      while (i > 0 && knots[i - 1].at > at) i--;
      knots.splice(i, 0, knot);
      this.of.set(m, knot);
      if (!touch) {
        for (let k = touches.length - 1; k >= 0 && touches[k] >= i; k--) touches[k]++;
        continue;
      }
      let j = touches.length;
      while (j > 0 && touches[j - 1] >= i) touches[--j]++;
      touches.splice(j, 0, i);
      this.reach(track, knot, j > 0 ? knots[touches[j - 1]] : undefined, m);
    }
    this.mend(track);
  }

  /** Find out whether a touch came at the start of its interval rather than at the end. */
  private settle(track: MatchTrack, m: MatchMove) {
    const { fine, moves } = track;
    const [x, y] = m.contact!;
    const off = (frame: number) => {
      const i = clamp(2 + frame * 3, 0, fine!.length / 47 - 1) * 47;
      return Math.hypot(fine![i] - x, fine![i + 1] - y);
    };
    if (m.frame < 1 || off(m.frame) < 12 || off(m.frame - 1) > 5) return;
    atStart(m, this.fps);
    // The tackle that won the ball is recorded beside the touch.
    for (let k = this.read - 1; k >= 0 && moves![k].frame === m.frame; k--) {
      const o = moves![k];
      if (o.slot === m.slot && o.kind === "tackle" && o.early_ms === undefined) atStart(o, this.fps);
    }
  }

  /** Spread out the tenth of a second in which a rolling ball stands still. */
  private mend(track: MatchTrack) {
    const { fine, ball_state: states } = track;
    if (!fine || !states) return;
    const count = fine.length / 47;
    const step = (a: number, b: number) => Math.hypot(fine[b * 47] - fine[a * 47], fine[b * 47 + 1] - fine[a * 47 + 1]) / 100;
    for (let j = Math.max(4, this.scanned); j < count - 12; this.scanned = ++j) {
      if (step(j, j + 1) || !step(j - 1, j)) continue;
      let end = j + 1;
      while (end < j + 5 && !step(end, end + 1)) end++;
      const a = j - 3,
        b = end + 3;
      const before = step(a, j),
        after = step(end, b);
      if (before < 0.12 || after < 0.12 || before > 2.5 || after > 2.5) continue;
      if ([a, j, end, b].some((k) => (states[Math.floor(k / 3)] & 3) === 2)) continue;
      const i = this.before((b - 2) / 3);
      if (i >= 0 && this.knots[i].at > (a - 2) / 3) continue;
      const length = before + after;
      for (let k = a + 1; k < b; k++) {
        const gone = ((k - a) / (b - a)) * length;
        const [from, to, u] = gone < before ? [a, j, gone / before] : [end, b, (gone - before) / after];
        const mix = (q: number) => (fine[from * 47 + q] + (fine[to * 47 + q] - fine[from * 47 + q]) * u) / 100;
        this.mended.set(k, { x: mix(0), y: mix(1), z: mix(2) });
      }
      j = b;
    }
  }

  /** Bring a touch on the ground to where the player's boot can be. */
  private reach(track: MatchTrack, knot: Knot, last: Knot | undefined, m: MatchMove) {
    const { fine, ball_state: states, motion } = track;
    if (!fine) return;
    const { slot, at } = knot;
    const mid = last ? Math.min(Math.ceil(at) - 1, Math.max(Math.ceil(last.at), Math.floor((last.at + at) / 2))) : 0;
    const having = (f: number) => states && (states[f] & 3) === 0 && (states[f] >> 3 === 0 || (states[f] >> 3) - 1 === slot);
    knot.held = !!last && last.slot === slot && at - last.at < 6 * this.fps && !!having(mid);
    if (knot.kind === "throw" || knot.kind === "keeper_touch") return;
    // Nobody heads a ball that is higher than they can jump.
    if (slot % 11 && knot.z > 2.2) knot.dz = 2.2 + 0.08 * (1 - Math.exp((2.2 - knot.z) / 0.08)) - knot.z;
    if (knot.z > 0.34 || knot.kind === "header") return;
    // A dead ball is played from where it was put.
    for (let f = Math.floor(at); f >= Math.max(0, at - 4); f--) if (states && (states[f] & 3) === 2) return;
    const i = clamp(Math.round(2 + at * 3), 0, fine.length / 47 - 1) * 47 + 3 + 2 * slot;
    if (fine[i] === -1 && fine[i + 1] === -1) return;
    const px = fine[i] / 100,
      py = fine[i + 1] / 100;
    let vx = 0,
      vy = 0,
      face = 0;
    if (motion) {
      const k = Math.min(motion.length / 66 - 1, Math.round(at)) * 66 + slot * 3;
      vx = signed(motion[k + 1]) / 10;
      vy = signed(motion[k + 2]) / 10;
      face = (motion[k] / 128) * Math.PI;
    }
    // Too far off to have been theirs to play.
    if (Math.hypot(knot.x - px, knot.y - py) > 2.5) return;
    const speed = Math.hypot(vx, vy);
    if (speed > 0.8) face = Math.atan2(vy, vx);
    let { x, y } = knot;
    const strike = STRIKE.has(knot.kind);
    if (knot.held && last) {
      const rolled = this.rolling(fine, at);
      if (rolled < 0.04) {
        // A ball that has come to rest stays there until somebody plays it.
        knot.dx = last.dx;
        knot.dy = last.dy;
        return;
      }
      if (strike) {
        // The recording holds the ball still for a moment before a kick. Let it roll on.
        const k = clamp(Math.floor(2 + (at - 1.05) * 3), 1, fine.length / 47 - 1) * 47;
        const rx = (fine[k] - fine[k - 47]) * 0.03,
          ry = (fine[k + 1] - fine[k - 46]) * 0.03;
        const far = Math.hypot(rx, ry);
        const on = far > 0 ? Math.min(1, 0.4 / far) : 0;
        x += rx * on;
        y += ry * on;
      }
    }
    const c = Math.cos(face),
      s = Math.sin(face);
    const ahead = (x - px) * c + (y - py) * s,
      left = (x - px) * s - (y - py) * c;
    const side = m.left === undefined ? 0 : m.left ? 1 : -1;
    const first = knot.kind === "control" || knot.kind === "touch";
    const to = within(ahead, strike ? 0.24 : first ? 0.16 : 0.3 + 0.045 * Math.min(6, speed), (first ? 0.42 : 0.52) + 0.04 * speed);
    // A boot works on its own side of the body; the outside of it, further out.
    const room = first ? 0.42 : strike ? 0.36 : 0.26;
    const own = m.surface === "outside" ? 0.1 : -0.02;
    const across = side ? side * within(left * side, own, room, 0.08) : within(left, -room, room, 0.08);
    let dx = x + (to - ahead) * c + (across - left) * s - knot.x,
      dy = y + (to - ahead) * s - (across - left) * c - knot.y;
    const far = Math.hypot(dx, dy);
    const most = 0.62;
    if (far > most) {
      dx *= most / far;
      dy *= most / far;
    }
    knot.dx = dx;
    knot.dy = dy;
  }

  /** Metres the ball was still rolling in the moments before a touch, leaving out the last tenth of a second. */
  private rolling(fine: Int16Array, at: number) {
    const b = clamp(Math.floor(2 + (at - 1.05) * 3), 0, fine.length / 47 - 1) * 47,
      a = Math.max(0, b - 3 * 47);
    return Math.hypot(fine[b] - fine[a], fine[b + 1] - fine[a + 1]) / 100;
  }

  /** Where a touch is shown. */
  contact(m: MatchMove): Spot | undefined {
    const knot = this.of.get(m);
    return knot && { x: knot.x + knot.dx, y: knot.y + knot.dy, z: knot.z + knot.dz };
  }

  /** The knot at or before a moment. */
  private before(frame: number) {
    const { knots } = this;
    let lo = 0,
      hi = knots.length;
    while (lo < hi) {
      const mid = (lo + hi) >>> 1;
      if (knots[mid].at <= frame) lo = mid + 1;
      else hi = mid;
    }
    return lo - 1;
  }

  at(track: MatchTrack, frame: number, out: Spot) {
    const { knots, fps } = this;
    const fine = track.fine!;
    if (this.restarts?.at(frame, fps)?.place(frame, out)) return out;
    const i = this.before(frame);
    let a: Knot | undefined = knots[i],
      b: Knot | undefined = knots[i + 1];
    let last = i,
      next = i + 1;
    while (last >= 0 && knots[last].slot < 0) last--;
    while (next < knots.length && knots[next].slot < 0) next++;
    const from: Knot | undefined = knots[last],
      to: Knot | undefined = knots[next];
    if (to?.held && from && last === i && next === i + 1 && this.rolled(fine, from, to, frame, out)) return out;
    // The recording's own curve, cut at every touch and bounce.
    if (a && frame - a.at > 30) a = undefined;
    if (b && b.at - frame > 30) b = undefined;
    trace(fine, this.mended, frame, a, b, out);
    if (to?.held && from) {
      const u = ease((frame - from.at) / Math.max(0.01, to.at - from.at));
      out.x += from.dx + (to.dx - from.dx) * u;
      out.y += from.dy + (to.dy - from.dy) * u;
      this.drop(from, to, frame, out);
      return out;
    }
    const gap = from && to ? to.at - from.at : 99;
    if (from && (from.dx || from.dy || from.dz)) {
      const w = 1 - ease((frame - from.at) / Math.min(0.55 * fps, 0.62 * gap));
      out.x += from.dx * w;
      out.y += from.dy * w;
      out.z += from.dz * w;
    }
    if (to && (to.dx || to.dy || to.dz)) {
      const w = ease(1 - (to.at - frame) / Math.min(0.6 * fps, 0.62 * gap));
      out.x += to.dx * w;
      out.y += to.dy * w;
      out.z += to.dz * w;
    }
    out.z = Math.max(0, out.z);
    if (from) this.drop(from, to, frame, out);
    return out;
  }

  /** Straight from one touch to the next by the same player, slowing down on the grass. */
  private rolled(fine: Int16Array, from: Knot, to: Knot, frame: number, out: Spot) {
    const span = to.at - from.at;
    if (span < 0.2) return false;
    const { fps } = this;
    // Only where the recorded ball did roll straight there, without stopping on the way.
    const half = clamp(Math.round(2 + (from.at + 0.45 * span) * 3), 0, fine.length / 47 - 1) * 47;
    const u0 = (half / 47 - 2) / 3;
    const v = clamp((u0 - from.at) / span, 0, 1);
    const far = Math.hypot(to.x - from.x, to.y - from.y);
    if (span > 1.2 * fps || Math.hypot(fine[half] / 100 - from.x - (to.x - from.x) * v, fine[half + 1] / 100 - from.y - (to.y - from.y) * v) > 0.12 + 0.22 * far) return false;
    const u = (frame - from.at) / span;
    const x0 = from.x + from.dx,
      y0 = from.y + from.dy,
      dx = to.x + to.dx - x0,
      dy = to.y + to.dy - y0;
    const seconds = span / fps;
    // A push gets away from the boot and slows until the next one catches it up.
    const slow = Math.min(0.28, (1.6 * seconds * seconds) / Math.max(0.05, Math.hypot(dx, dy)));
    const s = u + slow * u * (1 - u);
    out.x = x0 + dx * s;
    out.y = y0 + dy * s;
    out.z = 0;
    this.drop(from, to, frame, out);
    return true;
  }

  /** The recording puts a ball taken out of the air straight on the grass. Let
   * it fall there from the chest, the thigh or the boot, in time for the next touch. */
  private drop(from: Knot, to: Knot | undefined, frame: number, out: Spot) {
    if (from.z < 0.1 || (from.kind !== "control" && from.kind !== "touch" && from.kind !== "carry")) return;
    const { fps } = this;
    const age = (frame - from.at) / fps;
    const span = to ? (to.at - from.at) / fps : 9;
    const end = to?.held ? Math.min(to.z, from.z) : 0;
    const time = clamp(Math.sqrt((2 * Math.max(0, from.z - end)) / 9.81), 0.08, Math.max(0.1, Math.min(0.55, span)));
    if (age >= time) return;
    const v = (end - from.z) / time + 4.905 * time;
    out.z = Math.max(out.z, from.z + v * age - 4.905 * age * age);
  }
}

const P = [
  { t: 0, x: 0, y: 0, z: 0 },
  { t: 0, x: 0, y: 0, z: 0 },
  { t: 0, x: 0, y: 0, z: 0 },
  { t: 0, x: 0, y: 0, z: 0 },
];

/** The recorded ball between two samples, as one curve that is cut only at `a` and `b`. */
function trace(fine: Int16Array, mended: Map<number, Spot>, frame: number, a: Knot | undefined, b: Knot | undefined, out: Spot) {
  const count = fine.length / 47;
  // A sample on the edge of a touch may already show the ball after it.
  const low = a ? Math.floor(2 + (a.at + 0.06) * 3) + 1 : 0,
    high = b ? Math.ceil(2 + (b.at - (b.slot < 0 || b.sharp ? 0.06 : 0.3)) * 3) - 1 : count - 1;
  const here = clamp(2 + frame * 3, 0, count - 1);
  const k = Math.floor(here);
  const put = (n: number, j: number) => {
    const p = P[n];
    if (j < low || j > high) {
      const knot = j < low ? a : b;
      if (!knot || (j < low ? j < low - 1 : j > high + 1)) return false;
      p.t = 2 + knot.at * 3;
      p.x = knot.x;
      p.y = knot.y;
      p.z = knot.z;
      return true;
    }
    if (j < 0 || j >= count) return false;
    p.t = j;
    const m = mended.get(j);
    p.x = m ? m.x : fine[j * 47] / 100;
    p.y = m ? m.y : fine[j * 47 + 1] / 100;
    p.z = m ? m.z : fine[j * 47 + 2] / 100;
    return true;
  };
  let left = clamp(k, low - 1, Math.max(low - 1, high));
  if (!a) left = Math.max(left, Math.min(k, count - 1));
  const set1 = put(1, left);
  const set2 = put(2, left + 1);
  if (!set1 || !set2) {
    const p = P[set1 ? 1 : 2];
    if (!set1 && !set2) put(1, clamp(k, 0, count - 1));
    out.x = p.x;
    out.y = p.y;
    out.z = Math.max(0, p.z);
    return;
  }
  const [p0, p1, p2, p3] = P;
  const span = Math.max(1e-6, p2.t - p1.t);
  const u = clamp((here - p1.t) / span, 0, 1);
  // A cut in the recording: a new half, or a restart from another spot.
  if (Math.abs(p2.x - p1.x) > 5.5 || Math.abs(p2.y - p1.y) > 5.5) {
    out.x = p1.x;
    out.y = p1.y;
    out.z = Math.max(0, p1.z);
    return;
  }
  const has0 = put(0, left - 1) && Math.abs(p0.x - p1.x) < 5.5 && Math.abs(p0.y - p1.y) < 5.5,
    has3 = put(3, left + 2) && Math.abs(p3.x - p2.x) < 5.5 && Math.abs(p3.y - p2.y) < 5.5;
  const curve = (key: "x" | "y" | "z") => {
    const d = p2[key] - p1[key];
    const m1 = has0 ? ((p2[key] - p0[key]) / (p2.t - p0.t)) * span : has3 ? 2 * d - ((p3[key] - p1[key]) / (p3.t - p1.t)) * span : d;
    const m2 = has3 ? ((p3[key] - p1[key]) / (p3.t - p1.t)) * span : has0 ? 2 * d - m1 : d;
    const u2 = u * u,
      u3 = u2 * u;
    return p1[key] * (2 * u3 - 3 * u2 + 1) + m1 * (u3 - 2 * u2 + u) + p2[key] * (3 * u2 - 2 * u3) + m2 * (u3 - u2);
  };
  out.x = curve("x");
  out.y = curve("y");
  out.z = Math.max(0, curve("z"));
}
