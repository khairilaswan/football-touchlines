import type { MatchFrame } from "../matchFrame";
import { isStrike, moveFrame } from "../tracking";
import { ease } from "./motion";

const { atan2, sin, cos, PI, abs, hypot, min, max } = Math;
const wrap = (a: number) => atan2(sin(a), cos(a));
const limit = (a: number, range: number) => min(range, max(-range, a));

// A first-time strike can be the reception itself. At the live edge,
// use only the observed flight until the contact becomes available.
export function anticipation(f: MatchFrame, i: number) {
  if (f.possession.phase !== "free" || f.bz > 1.4) return 0;
  for (const m of f.moves) {
    if (m.slot !== i || (m.kind !== "control" && !isStrike(m))) continue;
    if (m.contact && m.contact[2] > 140) continue;
    const until = (moveFrame(m, f.fps) - f.viewFrame) / f.fps;
    if (until >= 0 && until <= 0.4) return ease((0.4 - until) / 0.23);
  }
  const p = f.coords[i];
  if (p && f.total - 1 < f.viewFrame + 0.4 * f.fps && !f.moves.some((m) => m.frame >= f.f0 && m.slot === i)) {
    return incomingCheck(f, i, f.bm - p.xm, f.bym - p.ym, true);
  }
  return 0;
}

// Pelvis in pitch space (+z forward). Supporting players open towards the field.
// As they accelerate through the turn they take lateral steps, then run
// in their direction of travel. A carrier keeps his recorded stride.
export function bodyFacing(f: MatchFrame, i: number, receive: number, previousYaw?: number) {
  const p = f.coords[i]!;
  const travel = PI / 2 - p.angle;
  const dx = f.bm - p.xm,
    dz = f.bym - p.ym;
  const distance = hypot(dx, dz);
  const defending = f.possession.team !== null && f.possession.team !== p.team;
  if (p.gk) return defending && p.speed < 5 && distance < 24 ? atan2(dx, dz) : travel;
  if (distance < 0.05 || f.possession.phase === "dead") return travel;
  const ball = atan2(dx, dz);
  if (f.carrierIdx === i) {
    // At walking pace a settled ball can be alongside either boot. Turn
    // just enough to keep it within reach without chasing tiny taps.
    const error = wrap(ball - travel);
    const align = ease((1.7 - p.speed) / 1.3) * ease((distance - 0.25) / 0.4);
    return travel + (error - limit(error, 0.9)) * align;
  }

  const attack = (p.team === 0) !== f.flip ? 1 : -1;
  const goal = atan2((attack * f.L) / 2, f.W / 2 - p.ym);
  const open = defending ? 0 : 0.68 + 0.21 * receive;
  // Bias the half-turn infield where a pass arrives from directly behind.
  const shape = ball + open * sin(goal - ball);
  if (p.speed <= 1.1 && distance > 0.8) return shape;
  const jockey = defending ? ease((15 - distance) / 7) : 0;
  const follow = 1 - ease((p.speed - 1.1 - 1.1 * jockey) / (3.6 + 0.6 * receive));
  let turn = wrap(shape - travel);
  // Both directions around a half-turn are possible. Keep the same
  // shoulder as the previous step when the incoming angle crosses +/-pi.
  if (previousYaw !== undefined && abs(turn) > 2.7) {
    const last = wrap(previousYaw - travel);
    if (abs(last) > 0.3 && last * turn < 0) turn -= Math.sign(turn) * 2 * PI;
  }
  // Run through the pass. Give the hips a small share of the turn
  // at speed, leaving the rest to the chest and neck. Keep the feet
  // driving downfield even when a pass is coming from directly behind.
  const openStride = limit(turn, 0.63) * receive;
  return travel + (turn * follow + openStride * (1 - follow)) * ease(distance / 0.8);
}

// An approaching ground pass gives time for a last check. Measure the
// closing speed and miss distance from the samples already on screen.
// This also works at the end of a live buffer, before a contact exists.
function incomingCheck(f: MatchFrame, i: number, dx: number, dz: number, receiving = false) {
  if (f.possession.phase !== "free" || f.f0 < 1 || f.bz > 1.4) return 0;
  const p = f.coords[i]!;
  const dt = (1 + f.viewFrame - f.f0) / f.fps;
  const vx = (f.bm - f.fx(f.at(f.f0 - 1, 0) / 10)) / dt - p.vx;
  const vz = (f.bym - f.fy(f.at(f.f0 - 1, 1) / 10)) / dt - p.vy;
  const speed2 = vx * vx + vz * vz;
  if (speed2 < 9 || speed2 > 1600) return 0;
  const arrival = -(dx * vx + dz * vz) / speed2;
  const miss = hypot(dx + vx * arrival, dz + vz * arrival);
  if (receiving) return arrival < 0 ? 0 : ease((1.2 - miss) / 0.6) * ease((0.4 - arrival) / 0.23);
  if (arrival < 0.34 || arrival > 1.05) return 0;
  return ease((2.7 - miss) / 2) * ease((arrival - 0.34) / 0.23) * ease((1.05 - arrival) / 0.28);
}

type Profile = { offset: number; awareness: number };

// Look across the shoulder towards an actual marker or outlet. Scan
// timing comes from match time so pausing, seeking and camera changes
// cannot start new glances. The head returns before the receiving touch.
export function attention(f: MatchFrame, i: number, yaw: number, profile: Profile, receive: number) {
  const p = f.coords[i]!;
  const dx = f.bm - p.xm,
    dz = f.bym - p.ym;
  const distance = hypot(dx, dz);
  const ball = wrap(atan2(dx, dz) - yaw);
  const carrying = f.carrierIdx === i;
  const defending = f.possession.team !== null && f.possession.team !== p.team;
  const check = (f.viewFrame / f.fps + profile.offset) / (2.25 - 0.48 * profile.awareness);
  const phase = check - Math.floor(check);
  // Only the team in possession records reads. Retain the geometric
  // fallback for defenders and recordings predating the scan track.
  const seen = f.looks.get(i);
  const recorded = f.recordedScans && !defending;
  const glance = recorded
    ? seen
      ? ease(seen.age / 0.15) * ease((0.55 - seen.age) / 0.22)
      : 0
    : ease(phase / 0.11) * ease((0.32 - phase) / 0.14);
  const available = carrying ? 1 - ease((p.speed - 2) / 4) : ease((distance - 2) / 4);
  const scan = (recorded ? glance : max(glance * available, incomingCheck(f, i, dx, dz))) * (1 - receive);
  // A runner can't hold his head at the end of its range to see behind.
  // Look ahead between checks, then turn shoulders and head together.
  const behind = ease((abs(ball) - 1.45) / 1.2);
  const focus = carrying ? 0 : limit(ball, 1.46) * (1 - behind * (1 - max(glance, receive)));
  let look = focus,
    pressure = 0;
  if (f.possession.phase !== "dead" && (scan > 0 || receive > 0)) {
    let best = 0;
    for (let j = 0; j < f.coords.length; j++) {
      const q = f.coords[j];
      if (!q || i === j || j === f.carrierIdx) continue;
      const x = q.xm - p.xm,
        z = q.ym - p.ym;
      const d = x * x + z * z;
      const opponent = q.team !== p.team;
      if (opponent) pressure = max(pressure, ease((16 - d) / 14));
      if (!scan || (recorded && j !== seen?.target) || d < 0.25 || d > 625 || (defending && !opponent)) continue;
      const angle = wrap(atan2(x, z) - yaw);
      const visible = 1 - ease((abs(angle) - 1.8) / 1.1);
      const score = recorded ? 1 : (visible * min(abs(wrap(angle - focus)), 1.6) * (opponent && d < 25 ? 2 : 1)) / (1 + d * 0.018);
      if (score > best) {
        best = score;
        look = focus + (limit(angle, 1.46) - focus) * scan;
      }
    }
  }
  const chest = limit(look * 0.34, 0.44);
  return { chest, head: limit(look - chest, 1.05), pressure };
}
