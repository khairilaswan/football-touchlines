import type { Occasion } from "./matchday";

const unit = (x: number) => Math.min(1, Math.max(0, x));

/** Time from the goal to the second wave reaching a section of the crowd. */
export const goalWaveStart = (section: number) => 4.28 + section * 1.9;

/** Freeze the stakes at the goal line. A later equaliser cannot change the
 * way the previous goal felt. The lead and previous deficit include both legs. */
export function goalReaction(
  occasion: Occasion, team: number, second: number, lead: number, previousDeficit: number, minutesLeft: number, belief: number,
) {
  const { leg, derby, importance, expectation } = occasion;
  const stakes = importance[team] - 0.42;
  const surprise = 0.5 - expectation[team];
  const late = unit(1 - minutesLeft / 23) ** 2 * (leg === 1 ? 0.35 : 1);
  const comeback = unit((previousDeficit - 1) / 2);
  const kind = lead < 0 ? (belief < 0.12 ? "consolation" : "pursuit") :
    lead === 0 ? "equaliser" : lead === 1 ? "go_ahead" : lead === 2 ? "insurance" : "rout";

  // One is an ordinary opener. This scale controls participation and timing
  // independently of gain. There is no knowledge of the eventual winner.
  let value: number;
  if (lead < 0) {
    // Pulling one back encourages a restart, even with a whole half left.
    value = 0.15 + 0.6 * belief + (lead === -1 ? 0.17 * Math.sqrt(belief) : 0);
  } else if (lead <= 1) {
    const swing = lead === 1 ? 0.94 : 0.49;
    value = 1 + late * swing + (0.13 + 0.29 * late) * comeback;
    value += late * (0.73 * stakes + (derby ? 0.19 : 0));
  } else {
    value = Math.max(0.36, 0.93 - 0.12 * (lead - 2)) * (1 - 0.12 * late);
  }
  const intensity = Math.min(3, value * (1 + 0.46 * stakes + 0.24 * surprise));
  const surge = unit((intensity - 1) / 1.1);
  const participation = unit(0.04 + 0.83 * intensity - (kind === "consolation" ? 0.1 : 0));
  return {
    second, team, lead, kind, intensity, surge, participation,
    // The initial burst gives way to applause, then to sustained singing.
    peak: 0.7 + 5 * unit(intensity) + 5.5 * surge,
    duration: 1.5 + 13 * unit(intensity) + 12 * surge,
    // Soft compression leaves headroom for the stadium mix on huge goals.
    gain: Math.min(1, intensity) + 0.47 * surge,
  } as const;
}
export type GoalReaction = ReturnType<typeof goalReaction>;
