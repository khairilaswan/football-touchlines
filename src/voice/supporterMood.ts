import type { CrowdMoment } from "./matchTakes";
import type { End } from "./supporters";
import type { Matchday, TeamEmotion } from "../matchday";

export const sides = [0, 1] as const;
export function eventEnd(m: CrowdMoment, team?: End): End | undefined {
  // VAR verdicts are home-relative. Saves and decisions carry the keeper's
  // or offending team's ID in the live feed.
  if (m === "var_roar" || m === "var_boo" || m.endsWith("_home")) return 0;
  if (m.endsWith("_away")) return 1;
  return team;
}
const unit = (n: number) => Math.max(0, Math.min(1, n));
export function freshMood() {
  return { anticipation: 0, celebration: 0, frustration: 0, shock: 0 };
}
export type Mood = ReturnType<typeof freshMood>;
function stakes(minute: number, difference: number) {
  return unit((minute - 55) / 35) * (Math.abs(difference) <= 1 ? 1 : 0);
}

/** Use elapsed audio time so playback speed does not shorten reactions. */
export function evolve(m: Mood, dt: number, pressure: number) {
  const target = Math.max(0, pressure) + Math.max(0, -pressure) * 0.48;
  m.anticipation += (target - m.anticipation) * (1 - Math.exp(-dt / (target > m.anticipation ? 1.2 : 3.5)));
  m.celebration *= Math.exp(-dt / 6.4);
  m.frustration *= Math.exp(-dt / 21);
  m.shock *= Math.exp(-dt / 4.2);
}
export function endEnergy(m: Mood, minute: number, lead: number, feeling?: TeamEmotion) {
  // Match-time mood underlies short real-time sounds (a gasp, a chant, a roar).
  const fading = feeling ? (1 - (feeling.comeback ?? 1)) ** 2 * 0.55 : lead <= -2 ? 0.29 * unit((minute - 65) / 25) : 0;
  const tension = feeling ? 0.42 * feeling.excitement + 0.25 * feeling.anxiety : stakes(minute, lead) * 0.33;
  const watching = feeling?.dread ?? 0, build = feeling?.anticipation ?? 0;
  const excitement = unit(Math.max(build, m.anticipation) + m.celebration * 0.82 + tension);
  return {
    bed: (0.34 + excitement * 0.36 + m.frustration * 0.075) * (1 - 0.81 * m.shock) * (1 - fading) * (1 - 0.53 * watching),
    interval: (1.09 - excitement * 0.44) * (1 + m.shock + fading + watching),
    dissent: unit(m.frustration * 0.88 + fading + (feeling?.anger ?? 0) * 0.45),
  };
}
export type Reply = "cheer" | "gasp" | "clap" | "boo";
interface Answer {
  side: End;
  response: Reply;
  gain: number;
  delay: number;
}

/** Each answer has its own source stand, even if the scoring side brought no fans. */
export function react(moods: [Mood, Mood], event: CrowdMoment, team: End | undefined, minute: number, difference: number, teams?: Matchday["teams"]) {
  const answers: Answer[] = [];
  const side = eventEnd(event, team);
  let intensity = 1;
  if (event === "half_time" || event === "full_time") {
    for (const end of sides) {
      moods[end].anticipation = 0;
      if (event === "full_time" && difference !== 0) {
        const won = end === 0 ? difference > 0 : difference < 0;
        answers.push({
          side: end,
          response: won ? "cheer" : moods[end].frustration > 0.58 ? "boo" : "clap",
          gain: won ? 0.83 : 0.26,
          delay: 0.36,
        });
      }
    }
  }
  if (side === undefined) return { side, intensity, answers };
  const opposite = side ? 0 : 1,
    ours = moods[side],
    theirs = moods[opposite];
  const lead = side === 0 ? difference : -difference;
  const answer = (response: Reply, gain: number, delay: number) => answers.push({ side: opposite, response, gain, delay });
  switch (event) {
    case "goal_home":
    case "goal_away":
    case "var_roar":
    case "var_boo": {
      const win = event !== "var_boo",
        up = win ? ours : theirs,
        down = win ? theirs : ours;
      const feeling = event.startsWith("goal_") ? teams?.[side] : undefined;
      const goal = feeling?.goal;
      if (feeling) intensity = goal?.gain ?? 0.13 + 1.27 * feeling.euphoria;
      else if (event.startsWith("goal_"))
        intensity = lead === 0 || lead === 1 ? 1 + 0.26 * stakes(minute, lead) + up.frustration * 0.14 : lead >= 3 ? 0.78 : 0.95;
      up.celebration = goal ? intensity : Math.min(1, intensity);
      up.frustration *= 1 - 0.82 * unit(up.celebration);
      up.shock = 0;
      down.shock = unit(up.celebration);
      down.celebration = 0;
      down.frustration = unit(down.frustration + 0.4 * up.celebration);
      theirs.anticipation = ours.anticipation = 0;
      if (goal?.kind !== "consolation") answer(win ? "gasp" : "cheer", win ? 0.48 * up.celebration : 0.9, win ? 0.15 : 0.07);
      break;
    }
    case "chance_home":
    case "chance_away":
    case "set_piece_home":
    case "set_piece_away":
      ours.anticipation = unit(ours.anticipation + 0.48);
      theirs.anticipation = unit(theirs.anticipation + 0.25);
      if (event.startsWith("chance")) answer("gasp", 0.4, 0.09);
      break;
    case "miss":
    case "woodwork":
      ours.frustration = unit(ours.frustration + 0.24 + ours.anticipation * 0.16);
      ours.anticipation *= 0.2;
      theirs.anticipation = 0;
      intensity += ours.frustration * 0.24;
      answer("clap", 0.42, 0.55);
      break;
    case "save":
    case "rescue":
      theirs.frustration = unit(theirs.frustration + 0.2);
      theirs.anticipation *= 0.33;
      ours.celebration = Math.max(ours.celebration, event === "rescue" ? 0.78 : 0.34);
      answer("gasp", event === "rescue" ? 0.86 : 0.54, 0.04);
      break;
    case "card":
    case "red":
    case "decision_against_home":
    case "decision_against_away":
      ours.frustration = unit(ours.frustration + (event === "red" ? 0.64 : 0.25));
      intensity += ours.frustration * 0.3;
      answer("clap", event === "red" ? 0.68 : 0.25, 0.29);
      break;
    case "penalty_home":
    case "penalty_away":
      theirs.frustration = unit(theirs.frustration + 0.47);
      ours.anticipation = 1;
      theirs.anticipation = 0.82;
      answer("boo", 0.8, 0.22);
      break;
    case "steal_home":
    case "steal_away":
      ours.anticipation = unit(ours.anticipation + 0.23);
      theirs.anticipation *= 0.42;
      break;
  }
  return { side, intensity, answers };
}
