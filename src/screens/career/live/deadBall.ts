import { periodIndexAt } from "../../../talk/filmHelpers";
import type { MatchMove, MatchTrack, PeriodMark } from "../../../types";
import { isStrike, moveFrame } from "./tracking";
import type { Spot } from "./ballPath";

// What happens between the whistle and the restart. The recording stops the
// ball where it went out, puts it on the spot three seconds later and walks
// the taker over it. Here the ball runs on off the pitch, a ball boy sends on
// another, and the taker puts it down, steps back, waits and runs up.
//
// All of it is for show. The restart comes at the recorded moment, from the
// recorded spot, by the recorded player, and nothing here is ever read back.
// Everything is in the recording's own metres, before the change of ends.

export type RestartKind = "throw" | "goal" | "corner" | "free" | "penalty" | "kickoff";

/** Bending down to a ball on the grass with one hand or two. */
export interface Bend {
  /** Seconds of match time: the hands reach the ball, and leave it. */
  down: number;
  up: number;
  /** 0 for both hands, 1 the left, -1 the right. */
  hand: number;
}

/** What a restart asks of the taker's body at one moment. */
export interface Taking {
  slot: number;
  kind: RestartKind;
  bends: Bend[];
  /** How much the hands are on the ball, and how much it goes with the chest. */
  hands: number;
  grip: number;
  hand: number;
  /** An arm up, to say it is coming. */
  arm: number;
  /** A boot on top of the ball or beside it: 1 the left, -1 the right. */
  foot: number;
  side: number;
  /** A long wait: eyes up and round the pitch, and now and then team-mates waved forward. */
  scan: number;
  wave: number;
}

export interface HelperView {
  /** Which ball boy, and the seconds since the throw (below nought before it). */
  index: number;
  age: number;
  rolled: boolean;
  /** Who it is for. */
  x: number;
  y: number;
}

interface Leg {
  from: number;
  to: number;
  x0: number;
  y0: number;
  x1: number;
  y1: number;
  /** Where to look on the way. */
  look?: { x: number; y: number };
}

interface Piece {
  from: number;
  at(time: number, out: Spot): void;
}

const { hypot, atan2, sin, cos, min, max, PI, sign, abs } = Math;
const clamp = (n: number, a: number, b: number) => max(a, min(b, n));
const ease = (n: number) => {
  const u = clamp(n, 0, 1);
  return u * u * (3 - 2 * u);
};
const G = 9.81;
/** The boards round the pitch, and the hands of whoever holds a ball. */
const BOARDS = 5.05;
const HANDS = 1.02;
/** How far ahead of the body the hands reach the grass. */
export const BEND_REACH = 0.5;

/** Where the ball boys and girls wait, in world metres. The two nearest the dugouts sit on stools. */
export function helperSpots(L: number, W: number) {
  const spots = [0.24, 0.76].map((u) => ({ x: L * u, z: W + 4.25, seated: true }));
  for (const u of [0.05, 0.95]) spots.push({ x: L * u, z: W + 4.1, seated: false });
  for (const u of [0.05, 0.3, 0.5, 0.7, 0.95]) spots.push({ x: L * u, z: -4.1, seated: false });
  for (const x of [-4.3, L + 4.3]) for (const u of [0.1, 0.36, 0.64, 0.9]) spots.push({ x, z: W * u, seated: false });
  return spots;
}

/** Steady pace with a soft start and stop. `ramp` in seconds. */
function walked(u: number, span: number, ramp = 0.45) {
  const r = min(0.45, ramp / max(0.1, span));
  const top = 1 / (1 - r);
  if (u <= 0) return 0;
  if (u >= 1) return 1;
  const near = (v: number) => (top * v * v) / (2 * r);
  return u < r ? near(u) : u > 1 - r ? 1 - near(1 - u) : top * (u - r / 2);
}

/** A ball left to itself: it flies, bounces, rolls and comes back off the boards, never as far as the pitch. */
export function runOff(p: Spot, vx: number, vy: number, vz: number, L: number, W: number, drag = 2.4) {
  const step = 1 / 60;
  const path = [{ ...p }];
  let { x, y, z } = p;
  let lost = false;
  for (let k = 0; k < 60 * 7; k++) {
    if (z > 0 || vz > 0) {
      vz -= G * step;
      z += vz * step;
      if (z <= 0) {
        z = 0;
        vz = vz < -1.1 ? -0.52 * vz : 0;
        vx *= 0.82;
        vy *= 0.82;
      }
    } else {
      const v = hypot(vx, vy);
      const keep = v > 0 ? max(0, v - drag * step) / v : 0;
      vx *= keep;
      vy *= keep;
    }
    x += vx * step;
    y += vy * step;
    if (!lost && z < 0.95) {
      if (x < -BOARDS || x > L + BOARDS) {
        x = clamp(x, -BOARDS, L + BOARDS);
        vx = -sign(vx) * min(0.34 * abs(vx), 3.4);
      }
      if (y < -BOARDS || y > W + BOARDS) {
        y = clamp(y, -BOARDS, W + BOARDS);
        vy = -sign(vy) * min(0.34 * abs(vy), 3.4);
      }
    } else if (x < -BOARDS - 0.4 || x > L + BOARDS + 0.4 || y < -BOARDS - 0.4 || y > W + BOARDS + 0.4) lost = true;
    path.push({ x, y, z });
    if (lost ? z < 0.9 : !vx && !vy && z === 0 && !vz) break;
  }
  return { path, lost };
}

/** A stable number from 0 to 1 for a moment and a player. */
const chance = (a: number, b: number) => ((Math.imul(Math.imul(a ^ 0x2f6b, 0x9e3779b1) ^ b, 0x85ebca6b) >>> 9) % 4096) / 4096;

/** One stoppage, from the whistle to the first strides after the restart. */
export class Spell {
  spot?: { x: number; y: number };
  kind?: RestartKind;
  taker = -1;
  kick?: MatchMove;
  /** The moment the ball is played, in seconds. */
  time = Infinity;
  /** The first live frame after it, once recorded. */
  end = Infinity;
  /** A new half begins here instead. */
  until = Infinity;
  private planned = false;
  private readonly start: number;
  private outFrom = 0;
  private out: Spot[] = [];
  private lost = false;
  private readonly balls: Piece[] = [];
  private readonly legs: Leg[] = [];
  private readonly bends: Bend[] = [];
  /** When the hands are on the ball. */
  private held: { from: number; to: number; hand: number }[] = [];
  private rolls: { from: number; to: number; side: number }[] = [];
  private thrown?: { index: number; at: number; rolled: boolean; x: number; y: number };
  private back?: { x: number; y: number };
  private joined = 0;
  private free = Infinity;
  private calls = false;

  constructor(
    readonly frame: number,
    private readonly fps: number,
    private readonly L: number,
    private readonly W: number,
    private readonly flip: boolean,
  ) {
    this.start = frame / fps;
  }

  /** Take in whatever has been recorded since. A step already shown never changes. */
  grow(track: MatchTrack, frames: number) {
    const states = track.ball_state!;
    if (this.end === Infinity) {
      for (let f = this.frame; f < min(frames, this.until); f++) if ((states[f] & 3) !== 2) { this.end = f; break; }
    }
    if (!this.out.length && frames > this.frame + 1) this.leave(track);
    if (!this.spot) this.find(track, frames);
    if (this.spot && !this.kick && this.end < frames) {
      const near = (m: MatchMove) => !!m.contact && hypot(m.contact[0] / 100 - this.spot!.x, m.contact[1] / 100 - this.spot!.y) < 1.2;
      for (const m of between(track.moves!, this.end - 1, this.end + 6)) {
        if (!(isStrike(m) || m.kind === "throw") || !near(m)) continue;
        this.kick = m;
        this.time = moveFrame(m, this.fps) / this.fps;
        break;
      }
      if (this.kick && this.taker >= 0 && this.taker !== this.kick.slot && this.kind !== "kickoff") this.reset();
    }
    if (this.taker < 0 && this.spot) this.taker = this.kick ? this.kick.slot : this.guess(track, frames);
    if (!this.planned && this.spot && (this.taker >= 0 || this.kind === "kickoff")) this.plan(track, frames);
  }

  /** Somebody else takes it after all. */
  private reset() {
    this.taker = -1;
    this.planned = false;
    this.legs.length = this.bends.length = this.held.length = this.rolls.length = 0;
    this.balls.length = min(this.balls.length, 1);
    this.thrown = this.back = undefined;
  }

  private ball(track: MatchTrack, frame: number) {
    const k = (2 + frame * 3) * 47;
    const { fine } = track;
    return { x: fine![k] / 100, y: fine![k + 1] / 100, z: fine![k + 2] / 100 };
  }

  private player(track: MatchTrack, slot: number, time: number, out = { x: 0, y: 0 }) {
    const fine = track.fine!;
    const at = clamp(2 + time * this.fps * 3, 0, fine.length / 47 - 1);
    const a = Math.floor(at) * 47,
      b = min(a + 47, fine.length - 47),
      k = 3 + 2 * slot,
      u = at - Math.floor(at);
    if (fine[a + k] === -1 && fine[a + k + 1] === -1) return;
    out.x = (fine[a + k] + (fine[b + k] - fine[a + k]) * u) / 100;
    out.y = (fine[a + k + 1] + (fine[b + k + 1] - fine[a + k + 1]) * u) / 100;
    return out;
  }

  /** The ball runs on over the line, or a few steps after the whistle. */
  private leave(track: MatchTrack) {
    const { frame, L, W, fps } = this;
    const fine = track.fine!;
    const first = 2 + frame * 3;
    const at = (k: number) => ({ x: fine[k * 47] / 100, y: fine[k * 47 + 1] / 100, z: fine[k * 47 + 2] / 100 });
    const gap = (k: number) => hypot(fine[k * 47] - fine[k * 47 - 47], fine[k * 47 + 1] - fine[k * 47 - 46]) / 100;
    const inside = (p: Spot) => p.x > -0.12 && p.x < L + 0.12 && p.y > -0.12 && p.y < W + 0.12;
    const stopped = at(first);
    const over = !inside(stopped);
    this.net =
      between(track.moves!, frame - 12, frame + 12).some((m) => m.kind === "net") ||
      this.netted(track);
    let k = first;
    if (over) while (k > max(3, first - 4) && !inside(at(k))) k--;
    else while (k > max(3, first - 4) && gap(k) < 0.005) k--;
    const p = at(k);
    const back = max(0, k - 3);
    const q = at(back);
    const secs = max(1, k - back) / (3 * fps);
    let vx = (p.x - q.x) / secs,
      vy = (p.y - q.y) / secs,
      vz = (p.z - q.z) / secs - (G * secs) / 2;
    // Off a boot, a glove or a post in the very last moment.
    const from = (k - 2) / 3;
    const last = between(track.moves!, from - 1.4, frame).filter((m) => m.contact && moveFrame(m, fps) <= frame && moveFrame(m, fps) > (back - 2) / 3).pop();
    if (over && last) {
      const hit = moveFrame(last, fps);
      const [cx, cy, cz] = last.contact!;
      const t = max(0.05, (frame - hit) / fps);
      const dx = stopped.x - cx / 100,
        dy = stopped.y - cy / 100;
      const far = max(0.01, hypot(dx, dy));
      const v = clamp(far / t, 4, last.speed ?? 14);
      this.outFrom = hit / fps;
      vx = (dx / far) * v;
      vy = (dy / far) * v;
      vz = cz > 30 ? 1 : 0.4;
      const run = runOff({ x: cx / 100, y: cy / 100, z: cz / 100 }, vx, vy, vz, L, W);
      this.out = run.path;
      this.lost = run.lost;
      return;
    }
    this.outFrom = from / fps;
    if (p.z < 0.03) vz = 0;
    if (!over) {
      // The whistle has gone, and nobody plays on.
      const v = hypot(vx, vy);
      const slow = v > 0 ? min(1, 6 / v) * 0.8 : 0;
      vx *= slow;
      vy *= slow;
    }
    const run = runOff(p, vx, vy, clamp(vz, -14, 9), L, W, over ? 2.4 : 6.5);
    this.out = run.path;
    this.lost = run.lost;
  }

  /** Over the line between the posts, and held there by the net. */
  private netted(track: MatchTrack) {
    const { L, W, frame } = this;
    const count = track.fine!.length / 141;
    for (let f = frame; f < min(frame + 14, count); f++) {
      const p = this.ball(track, f);
      if (min(p.x, L - p.x) < -1.3 || abs(p.y - W / 2) > 3.7 || min(p.x, L - p.x) > -0.1 || p.z > 2.5) return false;
    }
    return min(this.ball(track, frame).x, L - this.ball(track, frame).x) < -0.1 && hypot(this.ball(track, min(count - 1, frame + 3)).x - this.ball(track, frame).x, this.ball(track, min(count - 1, frame + 3)).z - this.ball(track, frame).z) > 0.05;
  }

  private rest() {
    return this.out[this.out.length - 1];
  }

  /** The spot the ball is played from, and what kind of restart that makes it. */
  private find(track: MatchTrack, frames: number) {
    const { frame, L, W } = this;
    const a = this.ball(track, frame);
    if (this.net) {
      if (frames < frame + 95) return;
      this.spot = { x: L / 2, y: W / 2 };
      this.kind = "kickoff";
      return;
    }
    const until = min(frames, this.end);
    let moved = -1;
    for (let f = frame + 1; f < until; f++) {
      const p = this.ball(track, f),
        q = this.ball(track, f - 1);
      if (hypot(p.x - q.x, p.y - q.y) > 0.3 && f > frame + 8 && inPlay(p, L, W)) {
        moved = f;
        break;
      }
    }
    if (moved < 0 && this.end === Infinity && frames < frame + 33) return;
    const p = this.ball(track, moved < 0 ? until - 1 : moved);
    if (!inPlay(p, L, W)) return;
    this.spot = { x: p.x, y: p.y };
    const end = min(p.x, L - p.x),
      side = min(p.y, W - p.y);
    this.kind =
      abs(p.x - L / 2) < 0.1 && abs(p.y - W / 2) < 0.1
        ? "kickoff"
        : side < 0.4 && end > 0.55 - 0.2
          ? "throw"
          : end < 0.8 && side < 0.8
            ? "corner"
            : abs(end - 11) < 0.15 && abs(p.y - W / 2) < 0.15
              ? "penalty"
              : abs(end - 5.5) < 0.1 && !inPlay(a, L, W)
                ? "goal"
                : "free";
  }

  /** Before the kick is recorded: whoever is on the ball, or on a straight way to it. */
  private guess(track: MatchTrack, frames: number) {
    const team = (track.ball_state![this.frame] >> 2) & 1;
    const { x, y } = this.spot!;
    if (this.kind === "goal") return team * 11;
    if (this.kind === "kickoff") return -1;
    const now = (frames - 1) / this.fps;
    let best = -1,
      least = 1.6;
    for (let i = team * 11; i < team * 11 + 11; i++) {
      if (this.kind === "throw" && i % 11 === 0) continue;
      const p = this.player(track, i, now, { x: 0, y: 0 }),
        q = this.player(track, i, now - 1, { x: 0, y: 0 });
      if (!p || !q) continue;
      const far = hypot(x - p.x, y - p.y),
        pace = hypot(p.x - q.x, p.y - q.y);
      if (far > 0.8 && pace < 0.7) continue;
      // How wide of the spot this walk would pass.
      const miss = far < 0.8 ? far * 0.2 : ((p.x - q.x) * (x - p.x) + (p.y - q.y) * (y - p.y) <= 0 ? 9 : abs((p.x - q.x) * (y - p.y) - (p.y - q.y) * (x - p.x)) / pace) + 0.01 * far;
      if (miss < least) {
        least = miss;
        best = i;
      }
    }
    return best;
  }

  /** A ball boy near the spot, in the recording's metres. */
  private helper(x: number, y: number) {
    const { L, W, flip } = this;
    let index = 0,
      best = Infinity,
      hx = 0,
      hy = 0;
    helperSpots(L, W).forEach((s, i) => {
      const sx = flip ? L - s.x : s.x,
        sy = flip ? W - s.z : s.z;
      const d = hypot(sx - x, sy - y) + (s.seated ? 3 : 0);
      if (d < best) {
        best = d;
        index = i;
        hx = sx;
        hy = sy;
      }
    });
    return { index, x: hx, y: hy };
  }

  /** The new ball leaves a ball boy's hands to arrive at `to`: in the air at `height`, or along the ground. */
  private send(at: number, to: { x: number; y: number }, height: number, rolled: boolean) {
    const from = this.helper(to.x, to.y);
    const dx = to.x - from.x,
      dy = to.y - from.y,
      far = max(0.5, hypot(dx, dy));
    const secs = rolled ? 0.35 + far / 5.5 : clamp(0.42 + far / 14, 0.55, 1.7);
    const leave = max(this.start + 1.1, at - secs);
    const span = max(0.4, at - leave);
    // Out of the hands, a little in front of the body.
    const x = from.x + (dx / far) * 0.45,
      y = from.y + (dy / far) * 0.45,
      z = rolled ? 0.4 : 0.98;
    this.thrown = { index: from.index, at: leave, rolled, x: to.x, y: to.y };
    this.balls.push({
      from: leave,
      at: (t, out) => {
        const u = clamp((t - leave) / span, 0, 1);
        if (rolled) {
          // Dropped to roll, and slowing down on the grass.
          const s = u + 0.42 * u * (1 - u);
          out.x = x + (to.x - x) * s;
          out.y = y + (to.y - y) * s;
          const fall = max(0, t - leave);
          out.z = max(0, z - 0.6 * fall - (G * fall * fall) / 2);
        } else {
          out.x = x + (to.x - x) * u;
          out.y = y + (to.y - y) * u;
          out.z = z + (height - z) * u + (G / 2) * span * span * u * (1 - u);
        }
      },
    });
    return leave;
  }

  /** The ball by the plan so far. */
  private so(time: number): Spot {
    const out = { x: 0, y: 0, z: 0 };
    const last = this.balls[this.balls.length - 1];
    if (last) last.at(time, out);
    else this.gone(time, out);
    return out;
  }

  private still(from: number, x: number, y: number) {
    this.balls.push({ from, at: (_, out) => void ((out.x = x), (out.y = y), (out.z = 0)) });
  }

  /** The ball goes where the hands take it. */
  private carry(from: number, to: number, hand: number) {
    this.held.push({ from, to, hand });
    const x = this.so(from);
    const me = { x: 0, y: 0 };
    this.balls.push({
      from,
      at: (t, out) => {
        if (!this.stand(t, me)) return void Object.assign(out, x);
        // It comes round with the body, and not at once.
        let ax = 0,
          ay = 0;
        for (let k = 0; k < 7; k++) {
          const a = this.facing(t - 0.5 + 0.1 * k);
          ax += cos(a) / 7;
          ay += sin(a) / 7;
        }
        const w = ease((t - from) / 0.5);
        out.x = x.x + (me.x + ax * 0.32 - x.x) * w;
        out.y = x.y + (me.y + ay * 0.32 - x.y) * w;
        out.z = x.z + (HANDS - x.z) * w;
      },
    });
  }

  /** From the hands or from under the boot to a place on the grass. */
  private lay(from: number, to: number, x: number, y: number) {
    const last = this.balls[this.balls.length - 1];
    const p = this.so(from);
    this.balls.push({
      from,
      at: (t, out) => {
        last?.at(t, p);
        const w = ease((t - from) / (to - from));
        out.x = p.x + (x - p.x) * w;
        out.y = p.y + (y - p.y) * w;
        out.z = p.z * (1 - w);
      },
    });
    this.still(to, x, y);
  }

  private plan(track: MatchTrack, frames: number) {
    this.planned = true;
    const { kind, spot, start, taker, L, W, fps } = this;
    const { x, y } = spot!;
    const luck = chance(this.frame, taker);
    const more = chance(this.frame + 77, taker);
    const seen = this.balls.length === 0;
    if (!seen) this.balls.length = 0;
    const known = (frames - 1) / fps;
    const p = { x: 0, y: 0 };

    if (kind === "throw") {
      // They walk there as recorded, and get the ball on the way.
      let at = start + 2.4;
      const stop = min(known, this.time - 2.1);
      while (at < stop && !(this.player(track, taker, at, p) && hypot(p.x - x, p.y - y) < 3.2)) at += 0.1;
      if (at >= stop && this.time === Infinity) {
        this.planned = false;
        return;
      }
      at = max(start + 2, min(at, this.time - 2.1));
      this.player(track, taker, at, p);
      const boy = this.helper(p.x, p.y);
      const a = atan2(boy.y - p.y, boy.x - p.x);
      this.send(at, { x: p.x + cos(a) * 0.42, y: p.y + sin(a) * 0.42 }, 1.22, false);
      this.looks.push({ from: at - 1.3, to: at + 0.35, x: boy.x, y: boy.y });
      this.carry(at, Infinity, 0);
      return;
    }
    if (kind === "kickoff") {
      this.retrieve(track, frames);
      return;
    }

    // The way the ball goes, or most likely will.
    const team = taker < 11 ? 0 : 1;
    const goalX = team === 0 ? L : 0;
    const aim = this.kick?.direction !== undefined ? (this.kick.direction / 128) * PI : kind === "corner" ? atan2(W / 2 - y, (x < L / 2 ? 7 : L - 7) - x) : atan2(W / 2 - y, goalX - x);
    const left = this.kick?.left ? 1 : -1;
    const dead = kind === "penalty" ? 5.2 : kind === "goal" ? 4 : kind === "corner" ? 3.3 : this.kick && (this.kick.kind === "shot" || this.kick.kind === "cross") ? 4.2 : 2.6 + 0.8 * more;
    // From the side of the standing foot. At a corner always from the field, clear of the flag.
    let slant = -left * (kind === "goal" ? 0.6 : 0.5);
    if (kind === "corner") slant = sign(sin(aim) * (L / 2 - x)) * 0.42;
    const rx = x - cos(aim + slant) * dead,
      ry = y - sin(aim + slant) * dead;
    this.back = { x: clamp(rx, -4.2, L + 4.2), y: clamp(ry, -4.2, W + 4.2) };

    // When they set off, and how fast they have to be.
    const tripped = between(track.moves!, this.frame - 8, this.frame + 4).some((m) => m.kind === "contact" && m.slot === taker);
    let t = start + (tripped ? 5.2 : kind === "free" ? 1.4 : kind === "goal" ? 1.2 + 2.6 * chance(this.frame, 7) : 0.9);
    // A stoppage joined late begins with them already on the way.
    if (!this.player(track, taker, t, p)) return;
    // The quickest that each kind comes round, for as long as this one is not recorded yet.
    const shortest = kind === "free" && hypot(p.x - x, p.y - y) > 9 ? 21 : { goal: 18.9, corner: 21, free: 12.6, penalty: 31 }[kind as "goal"];
    const last = (this.time < Infinity ? this.time : start + shortest) - 1.7;
    const stillness = kind === "corner" ? 0.1 : 0;
    const walk = (to: { x: number; y: number }, pace: number, look?: { x: number; y: number }) => {
      const from = this.legs.length ? this.legs[this.legs.length - 1] : undefined;
      const x0 = from ? from.x1 : p.x,
        y0 = from ? from.y1 : p.y;
      const far = hypot(to.x - x0, to.y - y0);
      const secs = far < 0.05 ? 0.05 : far / pace + 0.45;
      this.legs.push({ from: t, to: t + secs, x0, y0, x1: to.x, y1: to.y, look });
      t += secs + stillness;
    };
    const ball = this.rest();
    const boy = this.helper(x, y);
    const near = kind === "free" || kind === "penalty";
    const loose = near ? hypot(ball.x - x, ball.y - y) : 99;
    // Standing behind a ball on the grass, ready to bend down to it.
    const behind = (bx: number, by: number, reach = BEND_REACH) => ({ x: bx - cos(aim) * reach, y: by - sin(aim) * reach });
    const retreat = dead / (kind === "goal" ? 1.15 : 1.35) + 0.5;
    const way = near ? hypot(ball.x - p.x, ball.y - p.y) : hypot(x - p.x, y - p.y);
    const pace = clamp(way / max(1.5, last - t - retreat - 4.4), kind === "corner" ? 2.4 : 1.75, 6);

    if (near && loose < 6.5) {
      const foot = loose < 1.5 && luck < 0.42;
      if (foot) {
        walk(behind(ball.x, ball.y, 0.36), pace);
        const secs = 0.7 + 0.45 * loose;
        this.roll(t + 0.1, t + 0.1 + secs, x, y, ball, left);
        // They go along with it.
        const from = this.legs[this.legs.length - 1];
        const { x: x1, y: y1 } = behind(x, y, 0.36);
        this.legs.push({ from: t + 0.1, to: t + 0.1 + secs, x0: from.x1, y0: from.y1, x1, y1, look: { x: x + cos(aim) * 2, y: y + sin(aim) * 2 } });
        t += secs + 0.25;
      } else if (loose < 0.7) {
        // Turned over on the spot until it sits right.
        walk(behind(ball.x, ball.y), pace);
        const hand = luck < 0.7 ? 0 : -1;
        this.set(t + 0.55, t + 1.2, x, y, hand);
        t += 1.85;
      } else {
        const a = atan2(ball.y - p.y, ball.x - p.x);
        const o = { x: ball.x - cos(a) * BEND_REACH, y: ball.y - sin(a) * BEND_REACH };
        walk(o, pace, ball);
        this.pick(t + 0.5, 0);
        t += 1.15;
        walk(behind(x, y), 1.7);
        t += 0.1;
        this.put(t + 0.55, x, y, more < 0.5 ? 0 : -1);
        t += 1.2;
      }
    } else if (near) {
      // Too far to fetch: a ball boy sends on another.
      walk(behind(x, y), pace);
      this.receive(t, boy, 0);
      t += 0.5;
      this.put(t + 0.55, x, y, 0);
      t += 1.2;
    } else if (luck < (kind === "corner" ? 0.42 : 0.62)) {
      // Caught, carried and put down.
      const a = atan2(boy.y - y, boy.x - x);
      const meet = kind === "corner" ? 0.9 : 1.9;
      walk({ x: x + cos(a) * meet, y: y + sin(a) * meet }, pace);
      t = max(t, start + 2.6);
      this.receive(t, boy, 0);
      t += 0.45;
      walk(behind(x, y), 1.6);
      t += 0.1;
      this.put(t + 0.55, x, y, more < 0.55 ? 0 : -1);
      t += 1.2;
    } else {
      // The ball is there first. It only has to be put right.
      const spare = 0.42 + 0.3 * more;
      const off = kind === "corner" ? atan2(W / 2 - y, L / 2 - x) : aim + PI * 0.75;
      const lies = { x: x + cos(off) * spare, y: y + sin(off) * spare };
      const landed = max(start + 3, t + way / pace - 1.6);
      this.send(landed, lies, 0, true);
      this.still(landed, lies.x, lies.y);
      const foot = luck > 0.72;
      walk(behind(lies.x, lies.y, foot ? 0.36 : BEND_REACH), pace);
      t = max(t, landed + 0.2);
      if (foot) {
        this.roll(t + 0.1, t + 0.8, x, y, lies, left);
        t += 0.95;
      } else {
        this.set(t + 0.55, t + 1.25, x, y, more < 0.5 ? 0 : -1);
        t += 1.9;
      }
    }
    // Back a few steps, with the eyes on the ball and then on the target.
    walk(this.back, kind === "goal" ? 1.15 : 1.35, { x: x + cos(aim) * 3, y: y + sin(aim) * 3 });
    this.free = t;
    this.calls = kind === "corner" || (kind === "free" && this.kick?.kind === "cross");
    this.joined = this.legs[0].from;
  }

  private looks: { from: number; to: number; x: number; y: number }[] = [];

  private receive(at: number, boy: { x: number; y: number }, hand: number) {
    const leg = this.legs[this.legs.length - 1];
    const a = atan2(boy.y - leg.y1, boy.x - leg.x1);
    this.send(at, { x: leg.x1 + cos(a) * 0.42, y: leg.y1 + sin(a) * 0.42 }, 1.2, false);
    this.looks.push({ from: at - 1.2, to: at + 0.3, x: boy.x, y: boy.y });
    this.carry(at, Infinity, hand);
  }

  private pick(at: number, hand: number) {
    this.bends.push({ down: at, up: at + 0.08, hand });
    this.carry(at, Infinity, hand);
  }

  private put(at: number, x: number, y: number, hand: number) {
    const held = this.held[this.held.length - 1];
    held.to = at + 0.12;
    this.bends.push({ down: at, up: at + 0.16, hand });
    this.lay(at - 0.6, at, x, y);
  }

  /** Down to a ball on the grass, turn it, and leave it on the mark. */
  private set(from: number, to: number, x: number, y: number, hand: number) {
    const p = this.so(from);
    this.bends.push({ down: from, up: to, hand });
    this.held.push({ from, to, hand });
    this.balls.push({
      from,
      at: (t, out) => {
        const u = clamp((t - from) / (to - from), 0, 1);
        out.x = p.x + (x - p.x) * ease(u);
        out.y = p.y + (y - p.y) * ease(u);
        out.z = 0.16 * sin(PI * u);
      },
    });
    this.still(to, x, y);
  }

  /** Rolled onto the mark under the sole. */
  private roll(from: number, to: number, x: number, y: number, p: { x: number; y: number }, side: number) {
    this.rolls.push({ from, to, side });
    this.balls.push({
      from,
      at: (t, out) => {
        const u = ease((t - from) / (to - from));
        out.x = p.x + (x - p.x) * u;
        out.y = p.y + (y - p.y) * u;
        out.z = 0;
      },
    });
    this.still(to, x, y);
  }

  /** After a goal the keeper who let it in fetches the ball and sends it back to the middle. */
  private retrieve(track: MatchTrack, frames: number) {
    const { spot, start, L, W, fps } = this;
    const { x, y } = spot!;
    const lies = this.ball(track, min(frames - 1, this.frame + 90));
    if (inPlay(lies, L, W) || abs(lies.y - W / 2) > 3.6) return;
    const end = lies.x > L / 2 ? L : 0;
    // The first team defends the low end in the recording.
    this.fetcher = end ? 11 : 0;
    const p = { x: 0, y: 0 };
    let t = start + 12.5;
    if (!this.player(track, this.fetcher, t, p)) return;
    const leg = (bx: number, by: number, pace: number) => {
      const from = this.legs[this.legs.length - 1];
      const x0 = from ? from.x1 : p.x,
        y0 = from ? from.y1 : p.y;
      const secs = hypot(bx - x0, by - y0) / pace + 0.45;
      this.legs.push({ from: t, to: t + secs, x0, y0, x1: bx, y1: by });
      t += secs;
    };
    const inward = end ? -1 : 1;
    const gy = clamp(lies.y, W / 2 - 3, W / 2 + 3);
    // In between the posts, whichever side he comes from.
    leg(end + inward * 0.9, gy, 1.7);
    leg(lies.x + inward * BEND_REACH, lies.y, 1.4);
    this.still(start + 9, lies.x, lies.y);
    this.pick(t + 0.5, 0);
    t += 1.2;
    leg(end + inward * 1.2, gy, 1.7);
    const kx = end + inward * 6.5,
      ky = W / 2 + (lies.y - W / 2) * 0.5;
    leg(kx - inward * 0.4, ky, 1.9);
    t += 0.35;
    // Bowled out low along the ground to the centre circle.
    const held = this.held[this.held.length - 1];
    held.to = t;
    const far = hypot(x - kx, y - ky);
    const secs = 5.2;
    this.balls.push({
      from: t,
      at: ((from: number) => (now: number, out: Spot) => {
        const u = clamp((now - from) / secs, 0, 1);
        const s = 1 - (1 - u) ** 1.9;
        out.x = kx + (x - kx) * s;
        out.y = ky + (y - ky) * s;
        const air = (now - from) / 1.9;
        // A long kick that comes down, bounces twice and runs to the spot.
        out.z = air < 1 ? 0.35 * (1 - air) + 17 * air * (1 - air) : air < 1.5 ? 6.4 * (air - 1) * (1.5 - air) : air < 1.75 ? 4 * (air - 1.5) * (1.75 - air) : 0;
      })(t),
    });
    this.punt = {
      kind: "clear", frame: Math.ceil(t * fps), early_ms: (Math.ceil(t * fps) / fps - t) * 1000, slot: this.fetcher,
      contact: [kx * 100, ky * 100, 32], left: chance(this.frame, 5) < 0.25, surface: "instep", speed: 21 + far * 0.05,
      direction: (atan2(y - ky, x - kx) / PI) * 128,
    } as MatchMove;
    this.still(t + secs, x, y);
    this.free = t + 0.6;
    this.joined = this.legs[0].from;
  }

  private fetcher = -1;
  punt?: MatchMove;

  /** Who moves by this plan rather than by the recording. */
  get mover() {
    return this.kind === "kickoff" ? this.fetcher : this.legs.length ? this.taker : -1;
  }

  /** Where the taker stands; false when the recording says so. */
  private stand(time: number, out: { x: number; y: number }) {
    const p = this.track && this.player(this.track, this.kind === "kickoff" ? this.fetcher : this.taker, time, recorded);
    if (!p) return false;
    out.x = p.x;
    out.y = p.y;
    if (!this.legs.length || time < this.joined) return true;
    const first = this.legs[0];
    let leg = first;
    for (const l of this.legs) if (l.from <= time) leg = l;
    const u = walked((time - leg.from) / (leg.to - leg.from), leg.to - leg.from);
    let x = leg.x0 + (leg.x1 - leg.x0) * u,
      y = leg.y0 + (leg.y1 - leg.y0) * u;
    if (this.kind === "kickoff") {
      // Back to wherever the recording has him by then.
      const w = 1 - ease((time - this.free) / 7);
      out.x += (x - out.x) * w * ease((time - this.joined) / 0.8);
      out.y += (y - out.y) * w * ease((time - this.joined) / 0.8);
      return true;
    }
    const { back, spot } = this;
    if (back && this.time < Infinity) {
      // The run-up: slow, then quicker, onto the ball as it is played.
      const run = this.runUp();
      const age = time - this.time;
      if (age > -run) {
        const v = clamp((age + run) / run, 0, 1);
        const k = 1.5;
        const s = v * v * (3 - k) + v * v * v * (k - 2);
        const far = 1 - s;
        x = spot!.x + (x - spot!.x) * far;
        y = spot!.y + (y - spot!.y) * far;
        if (age > 0) {
          const fade = 1 - ease((age - 0.35) / 1.5);
          const pace = (k / run) * 0.2 * (1 - Math.exp(-age / 0.2)) * fade;
          const was = this.player(this.track!, this.taker, this.time, kicked) ?? spot!;
          out.x += (spot!.x - leg.x1) * pace + (spot!.x - was.x) * fade;
          out.y += (spot!.y - leg.y1) * pace + (spot!.y - was.y) * fade;
          return true;
        }
      }
    }
    const w = ease((time - this.joined) / 0.9);
    out.x += (x - out.x) * w;
    out.y += (y - out.y) * w;
    return true;
  }

  private runUp() {
    const { back, spot } = this;
    const far = hypot(back!.x - spot!.x, back!.y - spot!.y);
    return min(0.55 + far * 0.24, max(0.5, this.time - this.free));
  }

  /** Which way the body faces, as an angle in the recording's plane. */
  private facing(time: number) {
    const s = this.spot!;
    for (const l of this.looks) if (time > l.from && time < l.to && this.stand(time, here)) return atan2(l.y - here.y, l.x - here.x);
    let leg: Leg | undefined;
    for (const l of this.legs) if (l.from <= time) leg = l;
    if (this.kind === "throw") return s.y < this.W / 2 ? PI / 2 : -PI / 2;
    if (!leg) return 0;
    const moving = time < leg.to - 0.35 && hypot(leg.x1 - leg.x0, leg.y1 - leg.y0) > 0.5;
    if (moving && !leg.look) return atan2(leg.y1 - leg.y0, leg.x1 - leg.x0);
    if (leg.look) return atan2(leg.look.y - leg.y1, leg.look.x - leg.x1);
    if (this.kind === "kickoff") {
      const { x1, y1 } = leg;
      const next = this.legs[this.legs.indexOf(leg) + 1];
      return next ? (this.legs.indexOf(leg) === 1 ? atan2(leg.y1 - leg.y0, leg.x1 - leg.x0) : atan2(next.y1 - y1, next.x1 - x1)) : atan2(s.y - y1, s.x - x1);
    }
    return atan2(s.y - leg.y1, s.x - leg.x1);
  }

  track?: MatchTrack;

  /** Turned to whoever has the ball for them; undefined when the recording knows best. */
  turned(slot: number, frame: number) {
    const time = frame / this.fps;
    if (slot === this.taker && this.looks.some((l) => time > l.from && time < l.to)) return this.facing(time);
  }

  /** Whether this plan moves a player at a moment, and where to. */
  person(slot: number, frame: number, out: Person) {
    if (slot !== this.mover || !this.track) return false;
    const time = frame / this.fps;
    if (time <= this.joined || time > (this.kind === "kickoff" ? this.free + 7 : this.time + 1.85)) return false;
    const d = 0.06;
    if (!this.stand(time - d, before) || !this.stand(time + d, after) || !this.stand(time, out)) return false;
    out.vx = (after.x - before.x) / (2 * d);
    out.vy = (after.y - before.y) / (2 * d);
    out.ax = (after.x - 2 * out.x + before.x) / (d * d);
    out.ay = (after.y - 2 * out.y + before.y) / (d * d);
    out.speed = hypot(out.vx, out.vy);
    // Running up, and after the ball has gone, the legs decide.
    const going = this.kind !== "kickoff" && this.back && time > this.time - this.runUp();
    out.angle = going ? (out.speed > 0.6 ? atan2(out.vy, out.vx) : undefined) : this.facing(time);
    if (going && out.angle === undefined && time < this.time) out.angle = this.facing(time);
    return true;
  }

  /** The ball at a moment of the stoppage; false once it is back in play. */
  place(frame: number, out: Spot) {
    const time = frame / this.fps;
    if (time < this.outFrom || time >= this.time || !this.out.length) return false;
    if (this.time === Infinity && frame >= this.end) return false;
    let piece: Piece | undefined;
    for (const b of this.balls) if (b.from <= time) piece = b;
    if (piece) {
      piece.at(time, out);
      return true;
    }
    if (this.net) return false;
    this.gone(time, out);
    return true;
  }

  /** A goal: the ball is in the net and stays as recorded. */
  net = false;

  private gone(time: number, out: Spot) {
    const at = clamp((time - this.outFrom) * 60, 0, this.out.length - 1);
    const a = this.out[Math.floor(at)],
      b = this.out[Math.ceil(at)],
      u = at - Math.floor(at);
    out.x = a.x + (b.x - a.x) * u;
    out.y = a.y + (b.y - a.y) * u;
    out.z = a.z + (b.z - a.z) * u;
  }

  /** The ball that went out, while a second one is in hand. */
  loose(frame: number, out: Spot) {
    const time = frame / this.fps;
    const { thrown } = this;
    if (!thrown || time < thrown.at || time > this.time + 1) return false;
    if (this.lost && (time - this.outFrom) * 60 >= this.out.length) return false;
    this.gone(time, out);
    return true;
  }

  helping(frame: number): HelperView | undefined {
    const { thrown } = this;
    const time = frame / this.fps;
    if (!thrown || time < thrown.at - 1.4 || time > thrown.at + 9) return;
    const { index, rolled, x, y } = thrown;
    return { index, age: time - thrown.at, rolled, x, y };
  }

  /** What the taker's hands, arms and feet do now. */
  taking(frame: number): Taking | undefined {
    const slot = this.kind === "kickoff" ? this.fetcher : this.taker;
    if (slot < 0 || !this.planned) return;
    const time = frame / this.fps;
    if (time < this.start || time > this.time + 0.3 || (this.kind === "kickoff" && time > this.free)) return;
    let hands = 0,
      grip = 0,
      hand = 0;
    for (const h of this.held) {
      const w = ease((time - h.from + 0.42) / 0.36) * (1 - ease((time - h.to) / 0.26));
      if (w > hands) {
        hands = w;
        hand = h.hand;
      }
      if (time >= h.from && time <= h.to) {
        const next = this.bends.find((b) => b.down > h.from + 0.2 && b.down <= h.to);
        const low = this.bends.some((b) => b.down === h.from && b.up === h.to);
        grip = low ? 0 : ease((time - h.from) / 0.45) * (next ? 1 - ease((time - next.down + 0.6) / 0.52) : 1);
      }
    }
    if (this.kind === "throw") {
      // The throw itself has its own way of gathering the ball.
      hands *= 1 - ease((time - this.time + 0.5) / 0.2);
    }
    let foot = 0,
      side = 0;
    for (const r of this.rolls) {
      const w = ease((time - r.from + 0.32) / 0.3) * (1 - ease((time - r.to) / 0.28));
      if (w > foot) {
        foot = w;
        side = r.side;
      }
    }
    const arm = this.calls && this.time < Infinity ? ease((time - this.time + 3) / 0.5) * (1 - ease((time - this.time + 1.75) / 0.5)) * Number(this.free < this.time - 2.6) : 0;
    // Waiting behind the ball, they look up and round until the run-up.
    const go = this.time - (this.back ? this.runUp() : 0);
    const over = (from: number, to: number) => ease((time - from) / 0.5) * (1 - ease((time - to + 0.5) / 0.5)) * Number(to > from + 1);
    const waits = this.kind !== "throw" && this.kind !== "kickoff" && this.free < Infinity;
    const scan = waits ? over(this.free - 1, go - 0.9) : 0;
    const first = this.free + 0.6 + 2 * chance(this.frame, 9);
    const wave = waits && this.kind === "goal" && go > first + 3.2 ? over(first, first + 2.6) : 0;
    return { slot, kind: this.kind!, bends: this.bends, hands, grip, hand, arm, foot, side, scan, wave };
  }

  /** Match seconds at which this plan stops mattering. */
  get over() {
    return this.time + 1.85;
  }
}

export interface Person {
  x: number;
  y: number;
  vx: number;
  vy: number;
  ax: number;
  ay: number;
  speed: number;
  angle?: number;
}
export const person = (): Person => ({ x: 0, y: 0, vx: 0, vy: 0, ax: 0, ay: 0, speed: 0 });

const recorded = { x: 0, y: 0 },
  kicked = { x: 0, y: 0 },
  before = { x: 0, y: 0 },
  after = { x: 0, y: 0 },
  here = { x: 0, y: 0 };

const inPlay = (p: { x: number; y: number }, L: number, W: number) => p.x >= 0 && p.x <= L && p.y >= 0 && p.y <= W;

function between(moves: MatchMove[], from: number, to: number) {
  let lo = 0,
    hi = moves.length;
  while (lo < hi) {
    const mid = (lo + hi) >>> 1;
    if (moves[mid].frame < from) lo = mid + 1;
    else hi = mid;
  }
  const out: MatchMove[] = [];
  for (; lo < moves.length && moves[lo].frame <= to; lo++) out.push(moves[lo]);
  return out;
}

/** Every stoppage of a recording, found as it grows. */
export class Restarts {
  readonly spells: Spell[] = [];
  private scanned = 1;
  private size = 0;

  grow(track: MatchTrack, frames: number, fps: number, L: number, W: number, periods: PeriodMark[]) {
    const states = track.ball_state;
    if (!states || states.length < frames) return;
    if (frames < this.size) {
      this.spells.length = 0;
      this.scanned = 1;
    }
    if (frames !== this.size) {
      for (; this.scanned < frames; this.scanned++) {
        const f = this.scanned;
        const open = this.spells[this.spells.length - 1];
        if (open?.end === Infinity && open.until === Infinity && periods.some((p) => p.frame === f)) open.until = f;
        if ((states[f] & 3) !== 2 || (states[f - 1] & 3) === 2) continue;
        // The first kick-off of a half has nothing before it to show.
        if (periods.some((p) => abs(p.frame - f) < 3)) continue;
        this.spells.push(new Spell(f, fps, L, W, periodIndexAt(periods, f) % 2 === 1));
      }
      for (const s of this.spells) {
        s.track = track;
        if (s.until === Infinity && !s.kick) s.grow(track, frames);
      }
      this.size = frames;
    } else for (const s of this.spells) s.track = track;
  }

  /** The stoppage that a moment belongs to, or the last one if its restart has only just been taken. */
  at(frame: number, fps: number): Spell | undefined {
    const { spells } = this;
    let lo = 0,
      hi = spells.length;
    while (lo < hi) {
      const mid = (lo + hi) >>> 1;
      if (spells[mid].frame - 1.5 <= frame) lo = mid + 1;
      else hi = mid;
    }
    const s = spells[lo - 1];
    if (!s || frame >= s.until) return;
    if (s.time === Infinity ? frame <= s.end + 1 : frame <= s.over * fps) return s;
  }
}
