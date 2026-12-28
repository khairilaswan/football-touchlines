import type { MatchMove } from "../../../../types";
import type { MatchFrame } from "../matchFrame";
import { moveFrame, isBallImpact } from "../tracking";
import { ease } from "./motion";
import { controlTravel } from "./kicks";
import { eventIndex } from "./swingLibrary";

type Control = NonNullable<MatchMove["control"]>;
const rad = Math.PI / 180;
const clamp = (x: number, limit: number) => Math.max(-limit, Math.min(x, limit));

// Secondary motion around the recorded touch. Signed out is away from
// the midline. The boot arcs into the ball, then folds into recovery.
// Durations in ms, clearances in cm, angles in degrees.
function take(name: string, load: number, release: number, arc: number, lift: number, exit: number, toe: number, hip: number, arm: number) {
  return {
    name,
    load: load / 1000,
    release: release / 1000,
    arc: arc / 100,
    lift: lift / 100,
    exit: exit / 100,
    toe: toe * rad,
    hip: hip * rad,
    arm: arm * rad,
  };
}
export const dribbles = {
  close: [
    take("Late toe tap", 137, 141, 1, 4, -2, 14, 2, 4),
    take("Inward guide", 181, 192, 7, 3, -9, -2, 10, 12),
    take("Short nudge", 164, 146, 3, 3, 1, 7, 4, 5),
    take("Hook and guide", 196, 169, 9, 5, -5, -5, 8, 10),
    take("Quick brush", 152, 158, -3, 2, 6, 10, -4, 7),
    take("Bent-knee push", 205, 183, 5, 9, 3, 3, 6, 13),
  ],
  sprint: [
    take("Early release", 163, 207, 4, 6, 4, 11, 5, 15),
    take("Low skimming tap", 194, 154, -1, 2, -4, 6, -3, 6),
    take("Laces push", 202, 170, 2, 5, 1, 13, 3, 7),
    take("Long knock-on", 226, 196, 6, 10, -3, 9, 7, 12),
    take("Clipped stride", 179, 148, -2, 4, 5, 15, -4, 5),
    take("Sweeping push", 219, 187, 8, 7, -6, 5, 9, 10),
  ],
  roll: [
    take("Delayed sole sweep", 235, 221, 13, 6, -8, -4, 15, 21),
    take("Check and slide", 181, 201, -3, 3, -5, 2, -5, 12),
    take("Sole glide", 199, 195, 10, 2, -7, 0, 9, 15),
    take("Lift and roll", 223, 174, 6, 7, -4, -7, 5, 9),
    take("Tight sole switch", 169, 156, 2, 4, -10, 4, 12, 18),
  ],
  drag: [
    take("Short recoil", 160, 151, 3, 4, -3, 7, 7, 9),
    take("Wide pullback", 224, 232, 12, 8, 3, -5, 14, 20),
    take("Straight pull", 209, 208, 1, 3, 1, -3, 5, 13),
    take("Hook behind", 182, 193, 8, 5, -8, 5, 13, 18),
    take("Open drag", 217, 186, -4, 7, 9, -6, -8, 11),
  ],
  feint: [
    take("Inside shoulder dip", 203, 159, -9, 6, 9, 1, -16, 16),
    take("Quick step around", 181, 191, 11, 9, -7, 8, 10, 12),
    take("Shoulder fake", 226, 183, -6, 4, 7, 6, -13, 20),
    take("Half circle", 225, 212, 13, 11, -3, -5, 15, 16),
    take("Stutter touch", 152, 177, 5, 7, 6, 10, -6, 9),
  ],
  shield: [
    take("Low hip check", 193, 221, 3, 3, -8, 1, 14, 22),
    take("Foot across", 229, 176, -6, 7, 6, -2, -12, 15),
    take("Wide guard", 223, 222, 7, 2, 8, 3, 9, 21),
    take("Tuck away", 190, 202, -4, 4, -5, -5, 4, 14),
    take("Brace and turn", 214, 183, 10, 6, -2, 7, -10, 24),
  ],
  cushion: [
    take("Kill underfoot", 173, 222, -3, 6, 2, -11, 3, 11),
    take("Turn out", 221, 168, 8, 3, 12, 1, 13, 18),
    take("Soft check", 223, 227, 2, 4, 1, -8, 4, 8),
    take("Open ankle", 205, 198, 10, 6, 7, -4, 11, 13),
    take("Withdraw foot", 196, 234, 5, 9, -6, 4, -8, 16),
  ],
  across: [
    take("Flat transfer", 211, 196, 4, 2, -9, -3, 8, 13),
    take("Hook inside", 176, 214, 10, 7, -13, 9, 15, 16),
    take("Open and sweep", 236, 215, 12, 5, -9, -6, 13, 14),
    take("Short redirect", 188, 164, 3, 3, -4, 6, 6, 8),
    take("Lift across", 218, 229, 7, 10, -11, 2, 10, 20),
  ],
  heavy: [
    take("Stretch out", 231, 219, 12, 5, 7, 12, 14, 24),
    take("Toe recovery", 157, 178, -2, 6, -5, 16, -7, 12),
    take("Reaching touch", 222, 214, 1, 7, 5, 10, 7, 19),
    take("Off-balance poke", 165, 203, -6, 4, 9, 13, -12, 24),
    take("Late check", 189, 231, 9, 9, -4, -4, 11, 16),
  ],
} satisfies Record<Control, ReturnType<typeof take>[]>;

export function isControl(m: MatchMove) {
  return m.kind === "carry" || m.kind === "control" || m.kind === "touch";
}

function independentBoot(a: MatchMove, b: MatchMove) {
  return (
    a.left !== undefined &&
    b.left !== undefined &&
    a.left !== b.left &&
    isControl(a) &&
    isControl(b) &&
    !!a.contact &&
    !!b.contact &&
    a.contact[2] < 40 &&
    b.contact[2] < 40
  );
}

// The pelvis can only follow one contact. Its weight and slope must
// vanish at the midpoint, including between a control and a strike.
// Opposite boots may keep swinging independently across that midpoint.
export function contactWeight(f: MatchFrame, m: MatchMove, age: number, duration: number, singleBoot = false) {
  if (Math.abs(age) >= duration) return 0;
  const frame = moveFrame(m, f.fps);
  for (const other of f.moves) {
    if (other.slot !== m.slot || other === m || !other.contact || isBallImpact(other) || other.kind === "throw") continue;
    const gap = (moveFrame(other, f.fps) - frame) / f.fps;
    if (gap * age > 0) {
      const fraction = singleBoot && independentBoot(m, other) ? 0.9 : 0.5;
      duration = Math.min(duration, Math.abs(gap) * fraction);
    }
  }
  return 1 - ease(Math.abs(age) / duration);
}

// Repeated close taps alternate every half stride. Shorten the steps
// before the touch rather than making a long stride and pulling the
// planted boot forward to meet it. Do not double-step for a feint, a
// switch in possession or consecutive touches with the same boot.
export function closeStride(f: MatchFrame, slot: number, speed: number, natural: number) {
  let previous: MatchMove | undefined;
  let cycle = Infinity;
  for (const m of f.moves) {
    if (m.slot !== slot || !m.contact) continue;
    if (m.kind === "carry" && m.control === "close" && previous?.control === "close" && independentBoot(m, previous)) {
      const when = moveFrame(m, f.fps);
      const gap = (when - moveFrame(previous, f.fps)) / f.fps;
      if (gap >= 0.22 && gap <= 0.39 && Math.abs(when - f.viewFrame) < 0.4 * f.fps) cycle = 2 * gap;
    }
    previous = m;
  }
  if (!Number.isFinite(cycle)) return natural;
  return natural + (Math.min(natural, speed * cycle) - natural) * ease((speed - 0.6) / 0.75);
}

// Steer the swing leg toward late recovery *before* a touch. Never
// reverse the gait clock, skip a step, or fire a new stride at rest.
// A repeated tap with the same foot need not fit a whole stride.
export function carryPhase(f: MatchFrame, slot: number, phase: number, rate: number, dt: number) {
  let until = 0.4,
    side = 0,
    continuing = false;
  for (const m of f.moves) {
    if (m.slot !== slot || !isControl(m) || m.left === undefined || !m.contact || m.contact[2] > 40) continue;
    const gap = (moveFrame(m, f.fps) - f.viewFrame) / f.fps;
    if (gap < 0 && gap > -0.55) continuing = true;
    if (gap >= 0 && gap <= until) {
      until = gap;
      side = m.left ? 1 : -1;
    }
  }
  if (!side) return phase;
  // Meet a running touch late in the swing, just before the boot lands.
  // Touch intervals and step intervals need not agree. Chasing every
  // touch with the gait clock can almost halve the running cadence.
  const lead = continuing ? 0.87 : 0.9;
  const expected = lead - (side === 1 ? 0 : 0.5) - rate * until;
  const error = expected - phase - Math.round(expected - phase);
  if (dt < 0) return expected - Math.floor(expected);
  const correction = continuing
    ? clamp(error / Math.max(0.18, until + dt), rate * 0.25)
    : clamp(error / Math.max(0.065, until + dt), Math.min(0.95, rate * 0.49));
  return (phase + dt * correction + 1) % 1;
}

// Give a resting ball a quiet guard. Repeated zero-speed possession
// samples aren't new tricks. Keep a genuine first reception expressive.
export function touchIntensity(m: MatchMove, speed: number) {
  if (m.kind !== "carry") return 1;
  // Older replays can contain repeated stationary feints. Preserve
  // moving body feints, real touches, and the first control.
  if (m.control === "feint" && m.speed === 0) return ease(speed / 1.55);
  if (m.control !== "close" && m.control !== "shield") return 1;
  // A rolling ball can be faster than a nearly stationary carrier.
  // Only a meaningful redirection calls for a full swing at a standstill.
  return ease(Math.max(speed, (m.speed ?? 0) - 1) / 1.55);
}

// The recorded speed is outgoing. When a player kills an incoming
// roll, bring his boot to the ball without adding a kick to his torso.
// Use raw pitch coordinates on both sides of the half-time flip.
export function stopReach(f: MatchFrame, m: MatchMove) {
  if (m.kind !== "carry" || m.control !== "close" || m.speed !== 0 || !m.contact) return 0;
  const at = moveFrame(m, f.fps);
  const from = Math.floor(at) - 1;
  if (from < 0 || from >= f.total) return 0;
  const distance = Math.hypot(m.contact[0] / 100 - f.at(from, 0) / 10, m.contact[1] / 100 - f.at(from, 1) / 10);
  const dt = (at - from) / f.fps;
  // Allow for decimetre rounding on older recordings and cuts at restarts.
  return distance > 11 * dt ? 0 : ease((distance - 0.075) / (dt * 0.85));
}

export function dribblePose(f: MatchFrame, m: MatchMove, seed: number, age: number, side: number, speed: number) {
  const set = dribbles[m.control ?? "close"];
  const form = set[eventIndex(m, seed, set.length)];
  const duration = age < 0 ? 0.102 + form.load * 0.68 : 0.056 + form.release * 0.75;
  const weight = contactWeight(f, m, age, duration);
  const amount = touchIntensity(m, speed);
  const routine = m.kind === "carry" && (m.control === "sprint" || m.control === "close" || m.control === "shield");
  const balance = routine ? 0.26 : 0.8;
  const t = Math.min(1, Math.abs(age) / duration);
  const arc = Math.sin(t * Math.PI * 0.5) ** 2;
  const travel = controlTravel(m.control, age, side);
  const load = age < 0 ? form.arc : form.exit;
  return {
    move: m,
    age,
    weight: weight * amount * balance,
    boot: contactWeight(f, m, age, duration, true) * Math.max(amount, stopReach(f, m)),
    forward: travel.forward * amount * (routine ? 0.52 : 1),
    across: (travel.across + side * load * arc * 2) * amount,
    lift: form.lift * arc * (age < 0 ? 2 : 1.25) * amount,
    pitch: m.surface === "sole" ? form.toe * arc : form.toe,
    twist: side * form.hip * weight * amount * balance,
    freeArm: form.arm * weight * amount * balance,
  };
}

// Let the outgoing foot complete its follow-through while the other
// starts a touch. No secondary target on strikes, aerials or old tracks
// without foot information.
export function oppositeControl(f: MatchFrame, current: MatchMove, seed: number, side: number, speed: number) {
  let closest: MatchMove | undefined;
  let age = Infinity;
  for (const move of f.moves) {
    if (move.slot !== current.slot || !independentBoot(current, move)) continue;
    const time = (f.viewFrame - moveFrame(move, f.fps)) / f.fps;
    if (Math.abs(time) < Math.abs(age)) {
      closest = move;
      age = time;
    }
  }
  if (!closest) return;
  const pose = dribblePose(f, closest, seed, age, -side, speed);
  return pose.boot ? pose : undefined;
}
