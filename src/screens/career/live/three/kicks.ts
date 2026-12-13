import type { MatchMove } from "../../../../types";
import { curve } from "./gait";

// Timings relative to impact in seconds. Reach and height are in rig metres.
// Out is the swing arc away from the supporting leg. Turn opens the instep.
function kick(
  load: number,
  follow: number,
  back: number,
  heel: number,
  reach: number,
  rise: number,
  out: number,
  turn: number,
  counter: number,
  pitch: number,
) {
  return { load, follow, back, heel, reach, rise, out, turn, counter, pitch };
}

export const techniques = {
  redirect: kick(0.11, 0.22, -0.12, 0.075, 0.22, 0.072, 0.035, 0.69, 0.16, 0.01),
  sidefoot: kick(0.22, 0.32, -0.28, 0.144, 0.37, 0.118, 0.084, 0.76, 0.32, 0.02),
  sweep: kick(0.25, 0.34, -0.34, 0.194, 0.46, 0.158, 0.154, 0.57, 0.47, 0.05),
  outside: kick(0.19, 0.3, -0.26, 0.169, 0.33, 0.113, -0.082, -0.37, 0.29, 0.14),
  heel: kick(0.16, 0.26, 0.24, 0.119, -0.39, 0.23, 0.047, 0.06, 0.24, 0.28),
  poke: kick(0.13, 0.23, -0.17, 0.105, 0.32, 0.068, 0.017, 0.03, 0.13, 0.06),
  drive: kick(0.27, 0.4, -0.45, 0.295, 0.49, 0.224, 0.042, 0.08, 0.53, 0.22),
  loft: kick(0.31, 0.41, -0.42, 0.266, 0.49, 0.365, 0.106, 0.27, 0.62, 0.06),
  volley: kick(0.28, 0.43, -0.36, 0.285, 0.53, 0.465, 0.139, 0.19, 0.69, 0.19),
  shot: kick(0.32, 0.46, -0.51, 0.383, 0.58, 0.376, 0.073, 0.09, 0.74, 0.24),
};

export function techniqueFor(move: MatchMove, seed: number): keyof typeof techniques {
  const { kind, surface, speed = 0 } = move;
  if (surface === "heel") return "heel";
  if ((move.contact?.[2] ?? 0) > 35) return "volley";
  if (surface === "outside") return "outside";
  if (surface === "toe") return "poke";
  if (kind === "shot") return speed >= 22 ? "shot" : "sweep";
  if (kind === "clear" || (kind === "cross" && speed >= 15)) return "loft";
  if (surface === "instep" || speed >= 18) return "drive";
  if (speed < 10) return "redirect";
  // Use another compatible inside-foot technique for some passes. Never
  // change the recorded foot, surface, direction or timing to get variety.
  const variation = Math.imul(seed ^ Math.imul(move.frame, 0x45d9f3b), 0x9e3779b1) >>> 30;
  return kind === "cross" || variation === 0 || (speed >= 15 && variation === 1) ? "sweep" : "sidefoot";
}

function smooth(t: number) {
  return curve(0, 1, 0, 0, Math.min(1, Math.max(0, t)));
}

export function strikePose(age: number, power: number, style: keyof typeof techniques = "shot") {
  const k = techniques[style];
  const load = smooth((age + k.load) / (k.load * 0.51));
  const through = smooth(age / (k.follow * 0.39));
  const contact = smooth(1 + age / (k.load * 0.49));
  const recover = smooth((age / k.follow - 0.34) / 0.66);
  const strength = 0.81 + 0.19 * power;
  const backheel = style === "heel";
  // The leg sweeps through the strike instead of pausing on a contact key.
  const arc = smooth((age + k.load * 0.49) / (k.load * 0.49 + k.follow * 0.39));
  return {
    blend: load * (1 - recover),
    reach: strength * (k.back + (k.reach - k.back) * arc),
    lift: strength * (k.heel * (1 - contact) + k.rise * through) + 0.028,
    pitch: k.pitch + (backheel ? -0.32 : 0.72) * (1 - contact) + (backheel ? 0.51 : -0.37) * through,
    turn: k.turn * (0.46 + 0.54 * contact - 0.33 * through),
    out: k.out * (1 - 1.56 * through),
    counter: k.counter * (1 - through * 0.46),
    twist: k.counter * (arc - 0.4),
  };
}
