import { MathUtils } from "three";
import { goalWaveStart, type GoalReaction } from "../../../../goalReaction";
import type { Person } from "./crowdPoses";

const { smoothstep: ease } = MathUtils;
const { sin, cos, floor, max, min } = Math;
const fract = (x: number) => x - floor(x);
const window = (t: number, start: number, stop: number, fade: number) =>
  ease(t, start, start + fade) * (1 - ease(t, stop - fade, stop));

// One two-footed jump, including the dip before take-off and absorption
// after landing. Keep the ankle and pelvis on the same flight trajectory.
function jump(t: number, duration: number, weight: number) {
  const flight = max(0, 4.905 * t * (duration - t));
  const load = window(t, -0.19, 0, 0.095) + window(t - duration, 0, 0.24, 0.12);
  return {
    flight: flight * weight,
    compression: 0.084 * load * weight,
    toe: window(t, -0.095, duration + 0.095, 0.095) * weight,
  };
}

/** Everything is measured from the goal, including the second wave. No
 * timers or per-seat simulation to advance on a cut, seek or slow replay. */
export function goalMovement(fan: Person, goal: GoalReaction, age: number, weight: number, scored: boolean) {
  if (weight <= 0) return;
  const { delay, tempo, phase, section, style, enthusiasm, partner } = fan;
  const { surge, intensity, kind, second } = goal;
  const t = age - delay;
  const seed = fract(0.75487766 * second + phase * 0.39 + style);
  // Neighbours share a clock even though their individual startle times,
  // dominant hands, build and idle motions differ.
  const block = fract(section * 0.51 + second * 0.381966);
  const shared = scored && kind !== "pursuit" && partner !== 0 && goal.participation > 0.73;
  const together = age - 1.18 - 0.93 * block;
  const five = shared && fan.highFive ? weight * window(together, 0, 1.67, 0.52) : 0;
  const contact = ease(together, 0.42, 0.77) * (1 - ease(together, 0.85, 1.17));
  const link = shared && !fan.highFive ? weight * window(together, 0, 2.85 + 1.3 * surge, 0.61) : 0;
  const paired = link + five;
  const sharedBeat = (together - 0.55) * 10.2;
  const scarf = scored && kind !== "pursuit" && fan.scarf && intensity > 0.73
    ? weight * window(t, 0.58 + 0.87 * tempo, goal.peak + 1.7 + 1.6 * tempo, 0.74) : 0;
  const wave = age - goalWaveStart(block);
  const chorus = scored ? weight * surge * window(wave, 0, 5.2 + 2.6 * surge, 0.82) : 0;
  // The organised section keeps the beat. Other fans join a fraction apart.
  const beat = wave * (9.1 + 0.44 * block) + phase * (fan.kind === "organised" ? 0.13 : 0.42);
  const beatLift = (1 - cos(beat)) * 0.5;
  const feel = scored ? weight * (1 - paired) * (1 - scarf) : 0;
  const burst = feel * window(t, 0.23, 3.6 + tempo, 0.58);
  const high = seed < 0.29 ? feel * window(t, 1.45 + tempo, goal.peak + 2.4, 0.58) : 0;
  const spread = seed >= 0.29 && seed < 0.56 ? burst : 0;
  const drive = seed >= 0.56 ? burst : 0;
  const shout = weight * (1 - ease(t, goal.peak * 0.8, goal.peak + 1.1));
  // The first hops are individual. Later a section can bounce together
  // behind a chant. Keep neighbours' feet down while they turn to meet.
  const jumpers = scored && kind !== "pursuit" && kind !== "rout" &&
    seed < 0.16 + 0.51 * surge && intensity >= 0.83;
  const airborne = ease(weight, 0.88, 1);
  const start = t - (0.87 - 0.19 * surge + 0.28 * tempo);
  const period = 0.84 + 0.12 * tempo;
  const count = shared ? 1 : 1 + floor(surge * (1.5 + 2 * enthusiasm));
  const n = max(0, min(count - 1, floor((start + 0.19) / period)));
  const launch = jump(start - n * period, (0.26 + 0.106 * surge + 0.03 * enthusiasm) * (1 - n * 0.071),
    jumpers ? airborne * (1 - paired) : 0);
  const chantJump = jump(fract((wave - 0.08 * tempo) / 0.69) * 0.69 - 0.195, 0.246,
    seed < 0.46 && surge > 0.35 ? airborne * chorus * (1 - paired) : 0);
  const turn = scored ? feel * window(t, 1.06 + tempo, 2.91 + tempo * 1.6, 0.61) : 0;
  const shock = scored ? 0 : weight * window(t, 0.05 + 0.49 * tempo, 2.8 + 4.5 * style + surge, 0.67);
  return {
    link, five, contact, paired, sharedBeat, scarf, high, spread, drive, chorus, beatLift,
    flight: launch.flight + chantJump.flight,
    compression: launch.compression + chantJump.compression,
    toe: launch.toe + chantJump.toe,
    turn: turn * fan.lead * (0.22 + 0.46 * seed),
    punch: t * (8.6 + 2.1 * tempo) + 0.44 * sin(t * 4.6 + phase),
    // Alternate disbelief, both hands over the face and a slow head shake.
    cover: seed < 0.21 ? shock : 0,
    crown: seed >= 0.21 && seed < 0.47 ? shock : 0,
    temple: seed >= 0.47 && seed < 0.67 ? shock : 0,
    shake: seed >= 0.67 ? shock * sin(t * 6.8 + phase) * (1 - ease(t, 2.5, 4.2)) : 0,
    voice: scored ? shout * (0.78 + 0.22 * cos(t * 5.3 + phase)) : 0,
    sway: 0.057 * chorus * sin(beat / 2) + 0.055 * link * sin(sharedBeat / 2),
  };
}
