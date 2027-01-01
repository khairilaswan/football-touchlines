import { conditionInterval } from "../../../replayCodec";
import { BallPath } from "./ballPath";
import { person, Restarts } from "./deadBall";
import { netHit, type NetHit } from "./impacts";
import { isDive, moveFrame, movesBetween, possessionAt, trackedMotion } from "./tracking";
import type { MatchMove, MatchTrack } from "../../../types";
import { teamShape, type Pt, type TeamShape } from "./teamShape";
import type { Id, MatchEvent, Note, OrderMark, PeriodMark, Replay } from "../../../types";
import { periodIndexAt } from "../../../talk/filmHelpers";
import { goalPulses, stepOfficials, type OfficialsState, type PlayerPose } from "./pitchDraw";

export type Pitch = Pick<Replay, "frame_len" | "fps" | "pitch_length" | "pitch_width" | "slot_players">;

/** The Rust replay buffer is also the live stream. Keep both views in pitch
 * metres until the final projection. No second clock or simulation runs here. */
export function sampleMatch(
  pitch: Pitch,
  data: ArrayLike<number>,
  periods: PeriodMark[],
  events: MatchEvent[],
  frame: number,
  track?: Partial<MatchTrack>,
) {
  const { frame_len: fl, fps, pitch_length: L, pitch_width: W } = pitch;
  const total = Math.floor(data.length / fl);
  if (total < 1 || fl < 47 || !(fps > 0)) return null;
  const viewFrame = Math.max(0, Math.min(total - 1, frame));
  const flip = periodIndexAt(periods, viewFrame) % 2 === 1;
  const fx = (x: number) => (flip ? L - x : x);
  const fy = (y: number) => (flip ? W - y : y);
  const f0 = Math.floor(viewFrame);
  const f1 = Math.min(total - 1, f0 + 1);
  const t = viewFrame - f0;
  const at = (f: number, k: number) => data[f * fl + k];
  const absent = (f: number, k: number) => at(f, k) < 0 && at(f, k + 1) < 0;
  // Each 10 Hz frame is the endpoint of three movement samples. Seek by
  // the existing clock so every event and legacy replay keeps its index.
  const fine = track?.fine;
  const hasFine = fine && fine.length === total * 141;
  const sub = 2 + viewFrame * 3;
  const index = Math.floor(sub);
  const touches = hasFine ? movesBetween(track?.moves, f0, f1, fps).filter((m) => m.contact && m.early_ms) : [];
  // Monotone tangents on the 30 Hz player track. Don't borrow a
  // derivative across a missing player or a restart on either axis.
  const connected = (a: number, b: number, pair: number) =>
    !!fine && a >= 0 && b < fine.length &&
    !(fine[a + pair] === -1 && fine[a + pair + 1] === -1) &&
    !(fine[b + pair] === -1 && fine[b + pair + 1] === -1) &&
    Math.abs(fine[b + pair] - fine[a + pair]) <= 155 &&
    Math.abs(fine[b + pair + 1] - fine[a + pair + 1]) <= 155;
  const lerp = (k: number) => {
    if (hasFine && k < 47) {
      const i = index * 47;
      const j = Math.min(i + 47, fine.length - 47);
      let x = fine[i + k],
        y = fine[j + k];
      const pair = k - ((k - 3) % 2);
      if (k >= 3) {
        const u = sub - index;
        const d = y - x;
        if (!u || !d || !connected(i, j, pair)) return x / 100;
        const before = connected(i - 47, i, pair) ? x - fine[i - 47 + k] : d;
        const after = connected(j, j + 47, pair) ? fine[j + 47 + k] - y : d;
        const inSlope = before * d > 0 ? (2 * before * d) / (before + d) : 0;
        const outSlope = after * d > 0 ? (2 * after * d) / (after + d) : 0;
        return (x + d * u + u * (1 - u) * ((1 - u) * (inSlope - d) + u * (d - outSlope))) / 100;
      }
      if (Math.abs(y - x) > 550) return x / 100;
      let left = index,
        right = index + 1;
      // Preserve the contact point between samples on both sides of a deflection.
      for (const move of touches) {
        const hit = 2 + moveFrame(move, fps) * 3;
        if (hit < left || hit > right) continue;
        if (hit <= sub) {
          left = hit;
          x = move.contact![k];
        } else {
          right = hit;
          y = move.contact![k];
        }
      }
      return (x + ((y - x) * (sub - left)) / Math.max(1e-8, right - left)) / 100;
    }
    const a = at(f0, k);
    const pair = k - ((k - 3) % 2);
    // A dismissal is a pair of sentinels, not a run to the corner flag.
    if (k >= 3 && absent(f1, pair)) return a / 10;
    const b = at(f1, k);
    const delta = b - a;
    if (!delta || !t) return a / 10;
    // Monotone cubic Hermite interpolation rounds the 10 Hz track without
    // overshooting a turn, a rebound or the height of a shot. Keep the
    // observed positions exactly at each tick. Cut between restarts.
    const limit = k >= 3 ? 16 : 55;
    if (Math.abs(delta) > limit) return a / 10;
    const tangent = (i: number, step: number) => {
      if (i < 0 || i >= total || (k >= 3 && absent(i, pair))) return delta;
      const adjacent = step < 0 ? a - at(i, k) : at(i, k) - b;
      if (Math.abs(adjacent) > limit || adjacent * delta <= 0) return 0;
      return (2 * adjacent * delta) / (adjacent + delta);
    };
    const m0 = tangent(f0 - 1, -1),
      m1 = tangent(f1 + 1, 1);
    return (a + delta * t + t * (1 - t) * ((1 - t) * (m0 - delta) + t * (delta - m1))) / 10;
  };
  // Whole tracks run through every touch. Older recordings keep their own curve.
  const path = BallPath.from(track, total, fps);
  if (path) {
    path.restarts ??= new Restarts();
    path.restarts.grow(track as MatchTrack, total, fps, L, W, periods);
  }
  const spell = path?.restarts?.at(viewFrame, fps);
  const spot = path?.at(track as MatchTrack, viewFrame, { x: 0, y: 0, z: 0 });
  const bm = fx(spot ? spot.x : lerp(0)),
    bym = fy(spot ? spot.y : lerp(1)),
    bz = spot ? spot.z : Math.max(0, lerp(2), broughtDown(track?.moves, viewFrame, fps, hasFine ? fine[index * 47 + 2] / 100 : 0));
  const ballAt = (f: number) => data[Math.max(0, Math.min(total - 1, Math.floor(f))) * fl] / 10;
  const hits: NetHit[] = [];
  for (const m of movesBetween(track?.moves, viewFrame - 2 * fps, viewFrame, fps)) {
    const hit = netHit(m, viewFrame, fps, L, W, flip);
    if (hit) hits.push(hit);
  }
  const contactTrack = track?.moves?.slice(0, 24).some((m) => m.surface || m.kind === "keeper_set");
  const nets =
    hits.length || contactTrack
      ? hits
      : goalPulses(
          events.filter((e) => e.kind.type === "goal"),
          ballAt,
          L,
          fps,
          viewFrame,
        ).map((n) => (flip ? { ...n, side: (1 - n.side) as 0 | 1 } : n));
  const slots = [...pitch.slot_players];
  const sample = Math.floor(f0 / conditionInterval);
  const entered = new Map<number, number>();
  const leaving = new Map<number, number>();
  for (const e of events) {
    if (e.frame > viewFrame + 0.4 * fps) break;
    if (e.kind.type === "substitution") {
      const i = slots.indexOf(e.kind.off);
      if (i < 0) continue;
      if (e.frame > viewFrame) leaving.set(i, e.frame);
      else {
        slots[i] = e.kind.on;
        entered.set(i, e.frame);
      }
    }
  }

  const possession = possessionAt(data, fl, f0, track?.ball_state);
  const motion = track?.motion;
  const tracked = !!motion && motion.length >= total * 66;
  // A two-handed restart needs time to gather and take the ball overhead.
  // Preserve the shorter anticipation window for all other actions.
  const moves = movesBetween(track?.moves, viewFrame - 2 * fps, viewFrame + fps, fps).filter(
    (m) => (m.kind === "throw" || moveFrame(m, fps) <= viewFrame + 0.4 * fps) &&
      m.frame >= (entered.get(m.slot) ?? 0) && m.frame < (leaving.get(m.slot) ?? total),
  );
  // Find recent observations in the ordered replay without scanning
  // the entire match at render frequency. Substitutes start fresh.
  const looks = new Map<number, { target: number; age: number }>();
  const scans = track?.scans;
  if (scans) {
    let low = 0, high = scans.length;
    while (low < high) {
      const mid = (low + high) >>> 1;
      if (scans[mid][0] <= viewFrame) low = mid + 1;
      else high = mid;
    }
    for (let j = low - 1; j >= 0; j--) {
      const [at, slot, target] = scans[j];
      const age = (viewFrame - at) / fps;
      if (age > 0.55) break;
      if (at < (entered.get(slot) ?? 0) || at < (entered.get(target) ?? 0) || looks.has(slot)) continue;
      if (track?.ball_state && ((track.ball_state[at] >> 2) & 1) !== possession.team) continue;
      looks.set(slot, { target, age });
    }
  }
  const carrierIdx = possession.carrierIdx;
  const continuous = (k: number, a: number, b: number) =>
    a >= 0 && b < total && !absent(a, k) && !absent(b, k) &&
    Math.abs(at(a, k) - at(b, k)) <= 16 && Math.abs(at(a, k + 1) - at(b, k + 1)) <= 16;
  // Around a restart the taker moves as `deadBall.ts` has it.
  const mover = spell?.mover ?? -1;
  const sign = flip ? -1 : 1;
  const shown = (i: number, frame: number) => {
    if (i !== mover || i < 0 || !spell!.person(i, frame, taker)) return;
    const { vx, vy, ax, ay, speed } = taker;
    const angle = taker.angle === undefined ? 0 : taker.angle + Number(flip) * Math.PI;
    return { angle, vx: vx * sign, vy: vy * sign, ax: ax * sign, ay: ay * sign, speed };
  };
  // Use recorded velocity for anticipation and action selection. A 10 cm
  // rounding error in a short position chord can look like a sudden stop.
  const motionAt = (i: number, frame: number) => {
    const plan = shown(i, frame);
    if (plan) return plan;
    if (!tracked || frame < (entered.get(i) ?? 0) || frame >= (leaving.get(i) ?? total)) return;
    const k = 3 + 2 * i;
    const tick = Math.floor(frame);
    if (absent(tick, k)) return;
    for (let a = Math.min(f0, tick); a < Math.max(f0, tick); a++) if (!continuous(k, a, a + 1)) return;
    const fraction = tick + 1 !== leaving.get(i) && continuous(k, tick, tick + 1) ? frame - tick : 0;
    return trackedMotion(motion, i, tick, fraction, fps, flip, continuous(k, tick - 1, tick));
  };
  // Where the ball (-1) or a player was, or will be, at another moment.
  // Whole-body actions start before the contact they are timed to.
  const seen = { x: 0, y: 0, z: 0 };
  const placeAt = (i: number, frame: number, out: { x: number; y: number; z: number }) => {
    const k = 3 + 2 * i;
    const moment = Math.max(0, Math.min(total - 1, frame));
    const tick = Math.floor(moment);
    if (i >= 0 && (frame < (entered.get(i) ?? 0) || frame >= (leaving.get(i) ?? total) || absent(tick, k))) return false;
    if (i === mover && i >= 0 && spell!.person(i, frame, taker)) {
      out.x = fx(taker.x);
      out.z = fy(taker.y);
      out.y = 0;
      return true;
    }
    const ball = i < 0;
    if (ball && path) {
      path.at(track as MatchTrack, moment, seen);
      out.x = fx(seen.x);
      out.z = fy(seen.y);
      out.y = seen.z;
      return true;
    }
    const [ax, ay] = ball ? [0, 1] : [k, k + 1];
    let a = tick * fl,
      b = Math.min(total - 1, tick + 1) * fl,
      u = moment - tick,
      from: ArrayLike<number> = data,
      unit = 10;
    if (hasFine) {
      const at = 2 + moment * 3;
      a = Math.floor(at) * 47;
      b = Math.min(a + 47, fine.length - 47);
      u = at - Math.floor(at);
      from = fine;
      unit = 100;
    }
    if (Math.abs(from[b + ax] - from[a + ax]) > 5.5 * unit || (from[b + ax] < 0 && from[b + ay] < 0)) u = 0;
    out.x = fx((from[a + ax] + (from[b + ax] - from[a + ax]) * u) / unit);
    out.z = fy((from[a + ay] + (from[b + ay] - from[a + ay]) * u) / unit);
    out.y = ball ? Math.max(0, (from[a + 2] + (from[b + 2] - from[a + 2]) * u) / unit) : 0;
    return true;
  };
  /** Recorded moves between two moments, either side of now. */
  const movesFrom = (from: number, to: number) => {
    const found = movesBetween(track?.moves, from, to, fps).filter(
      (m) => m.frame >= (entered.get(m.slot) ?? 0) && m.frame < (leaving.get(m.slot) ?? total),
    );
    const punt = spell?.punt;
    if (punt && moveFrame(punt, fps) > from && moveFrame(punt, fps) <= to) found.push(punt);
    return found;
  };
  const prev = Math.max(0, f0 - 2);
  const coords = Array.from({ length: 22 }, (_, i) => {
    const k = 3 + i * 2;
    if (absent(f0, k)) return null;
    const xm = fx(lerp(k)),
      ym = fy(lerp(k + 1));
    const offset = (sample * 22 + i) * 2;
    const bytes = track?.condition;
    const condition =
      bytes && offset + 1 < bytes.length && (entered.get(i) ?? 0) <= sample * conditionInterval
        ? { fitness: bytes[offset] / 100, reserve: (bytes[offset + 1] & 127) / 100, overdrafting: !!(bytes[offset + 1] & 128) }
        : undefined;
    const player = { condition, xm, ym, team: i < 11 ? 0 : 1, gk: i % 11 === 0 };
    const plan = shown(i, viewFrame);
    if (plan) return { ...player, xm: fx(taker.x), ym: fy(taker.y), ...plan };
    if (tracked) {
      const moving = trackedMotion(motion, i, f0, continuous(k, f0, f1) ? t : 0, fps, flip, continuous(k, f0 - 1, f0));
      const turned = spell?.turned(i, viewFrame);
      if (turned !== undefined) moving.angle = turned + Number(flip) * Math.PI;
      return { ...player, ...moving };
    }
    const dx = xm - fx(at(prev, k) / 10),
      dy = ym - fy(at(prev, k + 1) / 10);
    const dist = Math.hypot(dx, dy);
    const speed = (dist * fps) / Math.max(1, viewFrame - prev);
    const running = speed < 13 && !absent(prev, k);
    const angle = running && dist > 0.2 ? Math.atan2(dy, dx) : Math.atan2(bym - ym, bm - xm);
    const pace = running ? speed : 0;
    return { ...player, angle, speed: pace, vx: Math.cos(angle) * pace, vy: Math.sin(angle) * pace, ax: 0, ay: 0 };
  });
  const loose = { x: 0, y: 0, z: 0 };
  const helping = spell?.helping(viewFrame);
  const other = spell?.loose(viewFrame, loose) ? { x: fx(loose.x), y: loose.z, z: fy(loose.y) } : undefined;
  return {
    // Spectators see the same recorded play as the audio, before any camera
    // flip or interpolated contact correction.
    play: { frames: data, ball_state: track?.ball_state, frame_len: fl, pitch_length: L, pitch_width: W },
    L,
    W,
    viewFrame,
    /** At a restart: what the taker does with the ball, who throws it to them, and the ball that went out. */
    taking: spell?.taking(viewFrame),
    helping: helping && { ...helping, to: { x: fx(helping.x), z: fy(helping.y) } },
    loose: other,
    periods,
    fps,
    flip,
    fx,
    fy,
    total,
    f0,
    at,
    lerp,
    ballAt,
    bm,
    bym,
    bz,
    nets,
    slots,
    coords,
    carrierIdx,
    possession,
    tracked,
    motionAt,
    looks,
    recordedScans: !!scans,
    moves,
    placeAt,
    movesFrom,
    /** Where a touch is shown, in metres. */
    contactOf: (m: MatchMove) => {
      const c = path?.contact(m);
      return c && { x: fx(c.x), y: c.z, z: fy(c.y) };
    },
  };
}

const taker = person();

/** The recording puts a ball taken out of the air straight on the grass. Let
 * it drop there from the chest, the thigh or the boot, in time for the next touch.
 * `last`: its height in the sample before now, for the way in to the contact. */
export function broughtDown(moves: MatchMove[] | undefined, frame: number, fps: number, last = 0) {
  let height = 0;
  for (const m of movesBetween(moves, frame - 0.6 * fps, frame + 0.4, fps)) {
    if ((m.kind !== "control" && m.kind !== "touch") || !m.contact || m.contact[2] < 15) continue;
    const hit = moveFrame(m, fps);
    const from = m.contact[2] / 100,
      age = (frame - hit) / fps;
    if (age < 0) {
      // The sample at the contact may already be down on the grass.
      const sample = Math.floor(2 + frame * 3 + 1e-6);
      const gap = 2 + hit * 3 - sample;
      if (gap < 1.05) height = last + ((from - last) * (2 + frame * 3 - sample)) / gap;
      continue;
    }
    let time = Math.min(0.55, Math.sqrt((2 * from) / 9.81));
    for (const next of movesBetween(moves, hit + 0.1 * fps, hit + time * fps, fps)) {
      const gap = (moveFrame(next, fps) - hit) / fps;
      if (next.contact && gap > 0.1) time = Math.min(time, gap);
    }
    height = age < time ? from - (from / time - 4.905 * time) * age - 4.905 * age * age : 0;
  }
  return height;
}

export type MatchFrame = NonNullable<ReturnType<typeof sampleMatch>>;

/** Referee positions, incident signals and player reactions shared with pitchDraw. */
export function stageMatch(frame: MatchFrame, events: MatchEvent[], notes: Note[], state: OfficialsState) {
  const { L, W, flip, viewFrame, fps, slots, coords, bm, bym } = frame;
  // Compute real 2nd-last defender X positions (screen-oriented metres) for both halves
  // so both Assistant Referees genuinely track the live offside lines.
  const leftDefTeam = flip ? 1 : 0;
  const rightDefTeam = 1 - leftDefTeam;
  const leftDefs = coords
    .filter((c): c is NonNullable<typeof c> => c !== null && c.team === leftDefTeam)
    .map((c) => c.xm)
    .sort((a, b) => a - b);
  const rightDefs = coords
    .filter((c): c is NonNullable<typeof c> => c !== null && c.team === rightDefTeam)
    .map((c) => c.xm)
    .sort((a, b) => b - a);
  const leftOffsideLineX = leftDefs.length >= 2 ? leftDefs[1] : L * 0.25;
  const rightOffsideLineX = rightDefs.length >= 2 ? rightDefs[1] : L * 0.75;

  // Check recent foul/card/penalty so the referee jogs toward the incident & blows whistle ring.
  const recentCallNote = notes.find(
    (n) =>
      (n.kind.type === "foul" || n.kind.type === "tactical_foul" || n.kind.type === "penalty") &&
      viewFrame >= n.frame &&
      viewFrame <= n.frame + fps * 2.2,
  );
  const recentCardEv = events.find(
    (e) => (e.kind.type === "yellow" || e.kind.type === "red") && viewFrame >= e.frame && viewFrame <= e.frame + fps * 2.8,
  );
  let incidentSpot: { x: number; y: number } | null = null;
  if (recentCardEv && (recentCardEv.kind.type === "yellow" || recentCardEv.kind.type === "red")) {
    const ci = slots.indexOf(recentCardEv.kind.player);
    const cp = ci >= 0 ? coords[ci] : null;
    if (cp) incidentSpot = { x: cp.xm, y: cp.ym };
  } else if (recentCallNote) {
    incidentSpot = { x: bm, y: bym };
  }
  const whistleRefFrame = recentCardEv ? recentCardEv.frame : recentCallNote ? recentCallNote.frame : -1;
  const whistlePulse =
    whistleRefFrame >= 0 && viewFrame - whistleRefFrame <= fps * 1.15 ? Math.max(0, 1 - (viewFrame - whistleRefFrame) / (fps * 1.15)) : 0;
  const recentOffsideNote = notes.find((n) => n.kind.type === "offside" && viewFrame >= n.frame && viewFrame <= n.frame + fps * 3.8);
  const offsideSide: "right" | "left" | null = recentOffsideNote ? (bm >= L * 0.5 ? "right" : "left") : null;
  const recentSetPieceNote = notes.find(
    (n) =>
      (n.kind.type === "corner" || n.kind.type === "free_kick" || n.kind.type === "penalty" || n.kind.type === "goal_kick") &&
      viewFrame >= n.frame &&
      viewFrame <= n.frame + fps * 3.2,
  );
  const setPiece = recentSetPieceNote
    ? (recentSetPieceNote.kind.type as "corner" | "free_kick" | "penalty" | "goal_kick")
    : viewFrame < fps * 1.5
      ? "kickoff"
      : null;

  const officials = stepOfficials(state, {
    bxM: bm,
    byM: bym,
    L,
    W,
    viewFrame,
    fps,
    flip,
    rightOffsideLineX,
    leftOffsideLineX,
    incidentSpot,
    setPiece,
  });
  // Body language for the moment: the scorer's arms up and team-mates
  // jumping with him, the beaten keeper's hands on his head, a booked
  // player's hands on his head, a fouled player down on the grass, a
  // diving header stretched out full length.
  const poses = new Map<number, PlayerPose>();
  const dives = new Set<number>();
  const diveAngles = new Map<number, number>();
  const throws = new Map<number, number>();
  const jumps = new Map<number, number>();
  const challenges = new Map<number, number>();
  const recentNotes: Note[] = [];
  for (const move of frame.moves) {
    const age = (viewFrame - moveFrame(move, fps)) / fps;
    if (move.kind === "keeper_set" && age >= 0) {
      dives.delete(move.slot);
      diveAngles.delete(move.slot);
    }
    if (isDive(move) && age >= 0 && age < 1.35) {
      dives.add(move.slot);
      diveAngles.set(move.slot, Math.PI * ((move.direction ?? 0) / 128 + Number(flip)));
    }
    if (move.kind === "throw" && age >= -0.4 && age < 0.35) {
      throws.set(move.slot, age);
      poses.set(move.slot, "arms_up");
    }
    if ((move.kind === "header" || move.kind === "jump") && Math.abs(age) < 0.32) {
      jumps.set(move.slot, ((move.jump ?? 0) / 100) * (1 - (age / 0.32) ** 2));
    }
    if (move.kind === "tackle" && age >= 0 && age < 0.48) challenges.set(move.slot, Math.sin((Math.PI * age) / 0.48));
    if (move.kind === "contact" && age >= 0 && age < 1) poses.set(move.slot, "down");
  }
  if (!frame.tracked) {
    for (const e of events) {
      if (e.kind.type === "save" && viewFrame >= e.frame && viewFrame <= e.frame + fps * 1.1) dives.add(slots.indexOf(e.kind.keeper));
    }
  }
  {
    const since = (f: number) => (viewFrame - f) / fps;
    const fresh = (f: number, secs: number) => f <= viewFrame && since(f) <= secs;
    for (const n of notes) {
      if (fresh(n.frame, 4.5)) recentNotes.push(n);
      if (n.kind.type === "foul" && fresh(n.frame, 2)) {
        const vi = slots.indexOf(n.kind.victim);
        if (vi >= 0) poses.set(vi, "down");
      }
      if (n.kind.type === "diving_header" && fresh(n.frame, 1.2)) {
        const di = slots.indexOf(n.kind.player);
        if (di >= 0) poses.set(di, "dive");
      }
    }
    for (const e of events) {
      if ((e.kind.type === "yellow" || e.kind.type === "red") && fresh(e.frame, 3)) {
        const ci = slots.indexOf(e.kind.player);
        if (ci >= 0) poses.set(ci, "hands_head");
      }
    }
    for (const e of events) {
      if (e.kind.type !== "goal" || !fresh(e.frame, 10)) continue;
      const si = slots.indexOf(e.kind.scorer);
      if (e.kind.own_goal) {
        if (si >= 0) poses.set(si, "hands_head");
        continue;
      }
      const keeper = (1 - e.team) * 11;
      if (since(e.frame) <= 6) poses.set(keeper, "hands_head");
      const sc = si >= 0 ? coords[si] : null;
      if (si >= 0) poses.set(si, "arms_up");
      if (!sc) continue;
      for (let k = e.team * 11 + 1; k < e.team * 11 + 11; k++) {
        const c = coords[k];
        if (k !== si && c && (c.xm - sc.xm) ** 2 + (c.ym - sc.ym) ** 2 < 4.5 ** 2) poses.set(k, "jump");
      }
    }
  }

  return {
    officials,
    recentNotes,
    offsideSide,
    whistlePulse,
    recentCardEv,
    setPiece,
    leftDefTeam,
    rightDefTeam,
    leftOffsideLineX,
    rightOffsideLineX,
    poses,
    jumps,
    challenges,
    dives,
    diveAngles,
    throws,
  };
}
export type MatchActors = ReturnType<typeof stageMatch>;

/** What the Block view shows: nothing, both defensive lines, or one or both blocks. */
export type BlockView = "off" | "lines" | "mine" | "theirs" | "both";

/** Calculate once in metres so changing camera cannot change the analysis. */
export function tacticalFrame(frame: MatchFrame, view: BlockView, side: number, colours: string[], orders: OrderMark[] = []) {
  const { coords, slots, flip, L } = frame;
  const blocks: { team: 0 | 1; shape: TeamShape; colour: string }[] = [];
  const lines: (number | null)[] = [null, null];
  type Position = NonNullable<(typeof coords)[number]>;
  const links: { from: Position; to: Position; colour: string }[] = [];
  if (view === "off") return { blocks, lines, links };
  for (const team of [0, 1] as const) {
    if ((view === "mine" && team !== side) || (view === "theirs" && team === side)) continue;
    const pts: Pt[] = [];
    for (const p of coords) if (p && p.team === team && !p.gk) pts.push([p.xm, p.ym]);
    const shape = teamShape(pts, (team === 0) !== flip, L);
    if (!shape) continue;
    lines[team] = shape.line;
    if (view !== "lines") blocks.push({ team, shape, colour: colours[team] });
  }
  const targets = new Map<Id, { target: Id; kind: string }>();
  for (const { player, order } of orders) {
    if (order.kind === "clear") targets.delete(player);
    else if ("target" in order) targets.set(player, order);
  }
  for (const [player, { target, kind }] of targets) {
    const from = coords[slots.indexOf(player)],
      to = coords[slots.indexOf(target)];
    if (!from || !to) continue;
    const colour =
      kind === "reckless" || kind === "rough_up" ? "rgba(239,68,68,.85)" : kind === "provoke" ? "rgba(250,204,21,.88)" : "rgba(56,189,248,.85)";
    links.push({ from, to, colour });
  }
  return { blocks, lines, links };
}
