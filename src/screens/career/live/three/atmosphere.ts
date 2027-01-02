import type { MatchEvent, PeriodMark } from "../../../../types";
import { matchdayAt, occasion, type Matchday, type Occasion } from "../../../../matchday";
import type { PlayView } from "../../../../anticipation";

/** A short history lets a stand finish reacting to a shot while the save or goal arrives. */
export interface CrowdCue {
  type: MatchEvent["kind"]["type"];
  team: number;
  age: number;
  /** Remaining reaction weight. A restart releases over 1.35 seconds. */
  release: number;
  /** Keep spectators on their feet between a shot and the first response. */
  leadIn?: Matchday["teams"];
}

// Only events already shown to the viewer may influence presentation.
export function matchPulse(events: MatchEvent[], frame: number, fps: number, clock: readonly PeriodMark[] | number,
  context: Occasion = occasion(), lastFrame?: number, play?: PlayView) {
  const matchday = matchdayAt(context, events, frame, fps, clock, lastFrame, play);
  const { score, departures } = matchday;
  const crowd: CrowdCue[] = [];
  const shots = [0, 0],
    onTarget = [0, 0],
    xg = [0, 0],
    used = new Set<number>(),
    returns = new Map<number, { id: number; frame: number; injured: boolean }>(),
    injuries = new Set<number>();
  let event: MatchEvent | undefined, goal: MatchEvent | undefined;
  let reaction = -1, strength = 0;
  for (const e of events) {
    if (e.frame > frame) break;
    const t = e.team,
      k = e.kind;
    if (k.type === "kickoff" || k.type === "half_time" || k.type === "full_time" || k.type === "extra_time") {
      for (const cue of crowd) {
        // A big goal can still be ringing around the ground at the restart.
        const surge = cue.type === "goal" && k.type !== "half_time" ? matchday.goal?.surge ?? 0 : 0;
        const progress = Math.min(1, (frame - e.frame) / (fps * (1.35 + 8 * surge)));
        cue.release = Math.min(cue.release, 1 - progress * progress * (3 - 2 * progress));
      }
      goal = undefined;
      event = e;
      reaction = -1;
      strength = 0;
      continue;
    }
    if (t !== 0 && t !== 1) continue;
    switch (k.type) {
      case "goal":
        goal = e;
        strength = matchday.goal?.gain ?? 1;
        break;
      case "shot":
        shots[t]++;
        onTarget[t] += Number(k.on_target);
        xg[t] += k.xg;
        strength = play?.ball_state?.length ? 0.45 : k.on_target ? 0.57 : 0.35;
        break;
      case "save":
        strength = 0.72;
        break;
      case "red":
        strength = 0.48;
        break;
      case "yellow":
        strength = 0.26;
        break;
      case "substitution":
        used.add(k.on);
        returns.set(k.on, { id: k.off, frame: e.frame, injured: injuries.has(k.off) });
        strength = 0.34;
        break;
      case "injury":
        injuries.add(k.player);
        strength = 0;
        break;
      default:
        continue;
    }
    if (k.type === "shot" || k.type === "save") goal = undefined;
    event = e;
    reaction = k.type === "yellow" || k.type === "red" ? 1 - t : t;
    const since = (frame - e.frame) / fps;
    const latest = matchday.goal;
    const activeGoal = k.type === "goal" && latest?.second === e.frame / fps && since < latest.duration + 3;
    if (strength && (k.type === "goal" ? activeGoal : since < 5)) {
      const cue: CrowdCue = { type: k.type, team: reaction, age: since, release: 1 };
      if (play?.ball_state?.length && (k.type === "goal" || k.type === "save") && since < 1.6 && e.frame > 0) {
        cue.leadIn = matchdayAt(context, events, e.frame - 0.001, fps, clock, undefined, play).teams;
      }
      crowd.push(cue);
    }
  }
  const goalAge = goal ? (frame - goal.frame) / fps : Infinity;
  const age = event ? (frame - event.frame) / fps : Infinity;
  const peak = event?.kind.type === "goal" ? matchday.goal?.peak : undefined;
  const energy =
    strength *
    Math.min(1, age / 0.34) *
    Math.max(0, Math.min(1, peak ? (peak - age) / (peak * 0.5) : (2.35 - age) / 1.3));
  return { used, returns, score, shots, onTarget, xg, event, goal, goalAge, age, reaction, energy, departures, crowd, matchday };
}
export type Pulse = ReturnType<typeof matchPulse> & {
  /** Ball positions in the displayed orientation, for the spectators' gaze. */
  sightline?: { now: { x: number; z: number }; past: { x: number; z: number } };
};
