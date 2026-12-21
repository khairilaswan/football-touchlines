// Read-only diagnostics. These are replay observations, never inputs to a decision or a realism gate.
import { readdirSync } from "node:fs";
import { join } from "node:path";
import { decodeTrack } from "../src/replayCodec";
import type { Replay, MatchMove } from "../src/types";
import { sampleMatch } from "../src/screens/career/live/matchFrame";
import { moveFrame } from "../src/screens/career/live/tracking";
import { bodyFacing, anticipation } from "../src/screens/career/live/three/awareness";

function counters() {
  return {
    matches: 0,
    carryEvents: 0,
    stillContacts: 0,
    longHolds: 0,
    keeperHolds: 0,
    frozen: 0,
    retreats: 0,
    slowNearby: 0,
    facingAway: 0,
    groundControls: 0,
    preparing: 0,
    fastControls: 0,
    fastFacingAway: 0,
    firstTimeStrikes: 0,
    preparingFirstTime: 0,
    observedLooks: 0,
    stillShields: 0,
    stillFeints: 0,
    outfieldSamples: 0,
    pressed: 0,
    covered: 0,
    openOptions: 0,
    openForward: 0,
    backwardPasses: 0,
    backwardWithForwardOption: 0,
    alternatingSix: 0,
    littleProgress: 0,
    runningWindows: 0,
    reversals: 0,
    escapes: 0,
    beaten: 0,
    supported: 0,
    quickProgress: 0,
    progressSeconds: 0,
    heavy: 0,
    lostAfterHeavy: 0,
    through: 0,
    throughWithShot: 0,
  };
}
type Counts = ReturnType<typeof counters>;
const team = (i: number) => (i < 11 ? 0 : 1);
const direction = (i: number) => (i < 11 ? 1 : -1);
const goalward = (m: MatchMove) => m.direction !== undefined && Math.cos((m.direction * Math.PI) / 128) * direction(m.slot) > 0.01;

export function audit(t: Replay) {
  const { frames: f, fine, motion, ball_state: b, moves, fps, frame_len: w, pitch_length: L } = t;
  if (
    fps !== 10 ||
    w !== 47 ||
    !b?.length ||
    f.length !== b.length * w ||
    fine?.length !== f.length * 3 ||
    motion?.length !== b.length * 66 ||
    !moves
  )
    throw Error("Expected a full 10 Hz match with motion, contacts and 30 Hz tracking");
  const m = counters();
  m.matches = 1;
  m.observedLooks = t.scans?.length ?? 0;
  const holder = (k: number) => ((b[k] & 3) === 0 ? (b[k] >> 3) - 1 : -1);
  const x = (k: number, i: number) => f[k * w + 3 + i * 2] / 10;
  const y = (k: number, i: number) => f[k * w + 4 + i * 2] / 10;
  const present = (k: number, i: number) => !(x(k, i) < 0 && y(k, i) < 0);
  const sample = (k: number) => sampleMatch(t, f, t.periods, [], k, t)!;
  const until = (k: number) => Math.min(k + 2 * fps, b.length - 1);
  const strikes = new Map<number, MatchMove>();
  for (const event of moves) if (["pass", "cross", "shot", "clear"].includes(event.kind)) strikes.set(event.frame, event);

  // Count clear short lanes and the position of pressure around the ball.
  // Work in original pitch coordinates. Only the viewer mirrors the second half.
  function lanes(k: number, c: number) {
    const sign = direction(c),
      cx = x(k, c),
      cy = y(k, c),
      start = team(c) * 11,
      opp = 11 - start;
    let last = -Infinity,
      second = -Infinity,
      press = false,
      cover = false;
    for (let j = opp; j < opp + 11; j++) {
      if (!present(k, j)) continue;
      const line = sign * x(k, j);
      if (line > last) {
        second = last;
        last = line;
      } else second = Math.max(second, line);
      if (j === opp) continue;
      const dx = sign * (x(k, j) - cx),
        dy = y(k, j) - cy;
      if (dx * dx + dy * dy < 9) press = true;
      if (dx > 3 && dx < 10 && Math.abs(dy) < 6) cover = true;
    }
    let open = 0,
      forward = 0;
    for (let i = start + 1; i < start + 11; i++) {
      if (i === c || !present(k, i) || sign * x(k, i) > Math.max(second, sign * cx, (sign * L) / 2)) continue;
      const dx = x(k, i) - cx,
        dy = y(k, i) - cy,
        dd = dx * dx + dy * dy;
      if (dd < 16 || dd > 625) continue;
      let blocked = false;
      for (let j = opp; j < opp + 11; j++) {
        if (!present(k, j)) continue;
        const a = x(k, j) - cx,
          z = y(k, j) - cy,
          u = (a * dx + z * dy) / dd;
        if ((a - dx) ** 2 + (z - dy) ** 2 < 9 || (u > 0 && u < 1 && (a - u * dx) ** 2 + (z - u * dy) ** 2 < 1.5 ** 2)) {
          blocked = true;
          break;
        }
      }
      if (!blocked) {
        open++;
        if (sign * dx >= 5) forward++;
      }
    }
    return { open, forward, press, cover };
  }

  // Require uninterrupted team possession, distinct passers and no
  // intervening third player. Count one spell when it reaches six passes.
  let pair: MatchMove[] = [];
  let controlledBy: number | undefined;
  for (const event of moves) {
    const { slot: i, frame: k, kind } = event;
    if (
      ["pass", "cross", "shot", "clear"].includes(kind) &&
      i % 11 &&
      k >= 3 &&
      (b[k - 1] & 3) === 1 &&
      event.contact &&
      event.contact[2] <= 140
    ) {
      const frame = sample(moveFrame(event, fps) - 2);
      if (frame.coords[i]) {
        m.firstTimeStrikes++;
        if (anticipation(frame, i) > 0) m.preparingFirstTime++;
      }
    }
    if (kind === "pass") {
      if (
        i % 11 &&
        event.direction !== undefined &&
        direction(i) * Math.cos((event.direction * Math.PI) / 128) < -0.01 &&
        k > 0 &&
        holder(k - 1) === i
      ) {
        m.backwardPasses++;
        if (lanes(k - 1, i).forward) m.backwardWithForwardOption++;
      }
      if (controlledBy !== undefined && controlledBy !== i) pair = [];
      controlledBy = undefined;
      const prev = pair.at(-1);
      if (prev) {
        if (team(prev.slot) !== team(i) || prev.slot === i) pair = [];
        else
          for (let q = prev.frame; q < k; q++)
            if ((b[q] & 3) === 2 || ((b[q] >> 2) & 1) !== team(i)) {
              pair = [];
              break;
            }
      }
      if (pair.length >= 2 && pair.at(-2)!.slot !== i) pair = pair.slice(-1);
      pair.push(event);
      if (pair.length === 6) {
        m.alternatingSix++;
        if (direction(i) * (x(k, i) - x(pair[0].frame, pair[0].slot)) < 5) m.littleProgress++;
      }
    } else if (kind === "control") {
      // In A → B → C → B the B → C pass starts the new exchange.
      // Keep that pass when C controls it, just as for a first-time return.
      if (controlledBy !== undefined && controlledBy !== i) pair = [];
      controlledBy = i;
      if (pair.length >= 2 && pair.at(-2)!.slot !== i) pair = pair.slice(-1);
      const when = moveFrame(event, fps) - 2;
      // Include short flight times. Conditioning on an already free
      // ball here would exclude precisely the rushed receptions.
      if (when >= 0 && i % 11 && event.contact && event.contact[2] <= 140 && (b[k - 1] & 3) === 1) {
        const frame = sample(when);
        if (frame.coords[i]) {
          m.groundControls++;
          const receive = anticipation(frame, i);
          if (receive > 0) m.preparing++;
          const p = frame.coords[i]!;
          if (p.speed > 3) {
            m.fastControls++;
            const yaw = bodyFacing(frame, i, receive);
            if ((frame.bm - p.xm) * Math.sin(yaw) + (frame.bym - p.ym) * Math.cos(yaw) < 0) m.fastFacingAway++;
          }
        }
      }
    } else if (["clear", "cross", "header", "shot", "throw", "keeper_touch", "tackle", "touch"].includes(kind)) pair = [];
    if (event.control === "heavy") {
      m.heavy++;
      for (let q = k; q <= until(k); q++) {
        if ((b[q] & 3) === 2) break;
        // A teammate collecting or playing the loose ball ends this
        // player's exposure, even if that teammate then loses it.
        const owner = holder(q);
        if (owner >= 0 && owner !== i) {
          if (team(owner) !== team(i)) m.lostAfterHeavy++;
          break;
        }
        const strike = strikes.get(q);
        if (strike && team(strike.slot) === team(i)) break;
      }
    }
    if (kind !== "carry") continue;
    m.carryEvents++;
    const j = Math.round(2 + moveFrame(event, fps) * 3) * w;
    if (j >= w && j + w < fine.length && [0, 1].every((a) => fine[j + a] === fine[j + a - w] && fine[j + a] === fine[j + a + w])) {
      m.stillContacts++;
      if (event.control === "shield") m.stillShields++;
      if (event.control === "feint") m.stillFeints++;
    }
  }

  let start = 0,
    flat = 0,
    escaped = false,
    through = false,
    retreated = false;
  for (let k = 0; k < b.length; k++) {
    const i = holder(k);
    if (i < 0) continue;
    const sign = direction(i),
      first = 11 * team(i),
      opp = 11 - first;
    if (k === 0 || holder(k - 1) !== i) {
      start = k;
      escaped = through = retreated = false;
    }
    const age = k - start,
      cx = x(k, i),
      cy = y(k, i);
    const forward = sign * (cx - x(start, i));
    if (age === 20 * fps) {
      m.longHolds++;
      if (i % 11 === 0) m.keeperHolds++;
    }
    if (!retreated && forward <= -20) {
      m.retreats++;
      retreated = true;
    }
    if (i % 11 === 0) continue;
    flat = age && f[k * w] === f[(k - 1) * w] && f[k * w + 1] === f[(k - 1) * w + 1] ? flat + 1 : 0;
    if (flat === 20 * fps) m.frozen++;
    if (k % 5 === 0) {
      const view = lanes(k, i);
      m.outfieldSamples++;
      m.openOptions += view.open;
      m.openForward += view.forward;
      if (view.press) {
        m.pressed++;
        if (view.cover) m.covered++;
      }
      if (age >= fps)
        for (let j = first + 1; j < first + 11; j++) {
          if (j === i || !present(k, j) || !present(k - 10, j) || !present(k - 5, j)) continue;
          const dx = x(k - 5, j) - x(k - 10, j),
            dy = y(k - 5, j) - y(k - 10, j);
          const ex = x(k, j) - x(k - 5, j),
            ey = y(k, j) - y(k - 5, j);
          const a = dx * dx + dy * dy,
            d = ex * ex + ey * ey;
          if (a <= 1 || d <= 1 || a > 5.5 ** 2 || d > 5.5 ** 2) continue;
          m.runningWindows++;
          if (dx * ex + dy * ey < -0.5 * Math.sqrt(a * d)) m.reversals++;
        }
    }
    if (k % fps === 0) {
      // Evaluate the viewer's actual target yaw, not just the engine's
      // travel vector. This doesn't include rendered head turns or damping.
      const frame = sample(k);
      for (let j = 0; j < 22; j++) {
        const p = frame.coords[j];
        if (!p || p.gk || j === i || p.speed > 3) continue;
        const dx = frame.bm - p.xm,
          dy = frame.bym - p.ym;
        const d = Math.hypot(dx, dy);
        if (d < 1 || d > 15) continue;
        const yaw = bodyFacing(frame, j, 0);
        m.slowNearby++;
        if (dx * Math.sin(yaw) + dy * Math.cos(yaw) < 0) m.facingAway++;
      }
    }
    // Use the same opponent at both ends of the carry. A defender
    // moving past a stationary ball is not a dribble.
    if (!escaped && forward >= 5) {
      let beaten = 0,
        nearest = Infinity;
      for (let j = opp + 1; j < opp + 11; j++) {
        if (!present(start, j) || !present(k, j)) continue;
        nearest = Math.min(nearest, Math.hypot(cx - x(k, j), cy - y(k, j)));
        if (
          sign * (x(start, j) - x(start, i)) > 0 &&
          sign * (cx - x(k, j)) > 0 &&
          Math.abs(y(start, j) - y(start, i)) < 6 &&
          Math.abs(cy - y(k, j)) < 6
        )
          beaten++;
      }
      if (beaten && nearest >= 3.5) {
        escaped = true;
        m.escapes++;
        m.beaten += beaten;
        let support = false,
          followingCarrier = true;
        for (let q = k + 1; q <= until(k); q++) {
          if ((b[q] & 3) === 2 || ((b[q] >> 2) & 1) !== team(i)) break;
          for (let j = first + 1; j < first + 11; j++) {
            if (i !== j && present(k, j) && present(q, j) && Math.hypot(cx - x(q, j), cy - y(q, j)) < 25 && sign * (x(q, j) - x(k, j)) >= 3)
              support = true;
          }
          if (!followingCarrier) continue;
          const hit = strikes.get(q);
          const release = hit?.slot === i && (hit.kind === "shot" || hit.kind === "cross" || (hit.kind === "pass" && goalward(hit)));
          if (release || (holder(q) === i && sign * (x(q, i) - cx) >= 4)) {
            m.quickProgress++;
            m.progressSeconds += (q - k) / fps;
            followingCarrier = false;
          }
          if (holder(q) !== i) followingCarrier = false;
        }
        if (support) m.supported++;
      }
    }
    if (!through && (sign === 1 ? L - cx : cx) < 30 && Math.abs(cy - t.pitch_width / 2) < 16.5) {
      let clear = true;
      for (let j = opp + 1; j < opp + 11; j++) {
        if (present(k, j) && sign * (x(k, j) - cx) > 0 && Math.abs(y(k, j) - cy) < 10) {
          clear = false;
          break;
        }
      }
      if (clear) {
        through = true;
        m.through++;
        for (let q = k; q < b.length; q++) {
          const shot = strikes.get(q);
          if (shot?.kind === "shot" && shot.slot === i) {
            m.throughWithShot++;
            break;
          }
          if (holder(q) !== i) break;
        }
      }
    }
  }
  return m;
}

export async function auditDirectory(dir: string, matches: number) {
  const files = readdirSync(dir).filter((name) => name.endsWith(".json"));
  if (!Number.isSafeInteger(matches) || matches < 1 || files.length !== matches) throw Error("Unexpected match count");
  const result = counters();
  for (let i = 0; i < matches; i++) {
    const replay = await Bun.file(join(dir, i * 7919 + 1 + ".json")).json();
    const row = audit(decodeTrack<Replay>(replay));
    for (const key of Object.keys(result) as (keyof Counts)[]) result[key] += row[key];
  }
  return result;
}
if (import.meta.main) {
  const [dir, n] = Bun.argv.slice(2);
  if (!dir || !n) throw Error("Usage: bun tools/match-audit.ts REPLAY_DIR MATCH_COUNT");
  console.log(JSON.stringify(await auditDirectory(dir, Number(n)), null, 2));
}
