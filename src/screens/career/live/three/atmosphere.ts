import type { MatchEvent } from "../../../../types";

/** A short history lets a stand finish reacting to a shot while the save or goal arrives. */
export interface CrowdCue {
  type: MatchEvent["kind"]["type"];
  team: number;
  age: number;
  /** Remaining reaction weight. A restart releases over 1.35 seconds. */
  release: number;
}

// Only events already shown to the viewer may influence presentation.
export function matchPulse(events: MatchEvent[], frame: number, fps: number, minute: number) {
  const crowd: CrowdCue[] = [];
  const score = [0, 0],
    shots = [0, 0],
    onTarget = [0, 0],
    xg = [0, 0],
    used = new Set<number>();
  let event: MatchEvent | undefined, goal: MatchEvent | undefined;
  let reaction = -1,
    strength = 0,
    lastFrame = 0;
  const departures = [0, 0];
  function leave(until: number) {
    const elapsed = Math.max(0, until - Math.max(lastFrame, frame - (minute - 80) * 60 * fps)) / (600 * fps);
    for (const team of [0, 1]) {
      const behind = score[1 - team] - score[team];
      departures[team] = Math.min(0.35, departures[team] + elapsed * (behind >= 3 ? 0.32 : behind === 2 ? 0.17 : 0.012));
    }
    lastFrame = until;
  }
  for (const e of events) {
    if (e.frame > frame) break;
    const t = e.team,
      k = e.kind;
    if (k.type === "kickoff" || k.type === "half_time" || k.type === "full_time" || k.type === "extra_time") {
      const progress = Math.min(1, (frame - e.frame) / (fps * 1.35));
      const weight = 1 - progress * progress * (3 - 2 * progress);
      for (const cue of crowd) cue.release = Math.min(cue.release, weight);
      goal = undefined;
      event = e;
      reaction = -1;
      strength = 0;
      continue;
    }
    if (t !== 0 && t !== 1) continue;
    switch (k.type) {
      case "goal":
        leave(e.frame);
        score[t]++;
        goal = e;
        strength = 1;
        break;
      case "shot":
        shots[t]++;
        onTarget[t] += Number(k.on_target);
        xg[t] += k.xg;
        strength = k.on_target ? 0.57 : 0.35;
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
        strength = 0.34;
        break;
      case "injury":
        strength = 0;
        break;
      default:
        continue;
    }
    if (k.type === "shot" || k.type === "save") goal = undefined;
    event = e;
    reaction = k.type === "yellow" || k.type === "red" ? 1 - t : t;
    const since = (frame - e.frame) / fps;
    if (strength && since < (k.type === "goal" ? 21 : 5)) {
      crowd.push({ type: k.type, team: reaction, age: since, release: 1 });
    }
  }
  leave(frame);
  const goalAge = goal ? (frame - goal.frame) / fps : Infinity;
  const age = event ? (frame - event.frame) / fps : Infinity;
  const energy =
    strength *
    Math.min(1, age / 0.34) *
    Math.max(0, Math.min(1, (event?.kind.type === "goal" ? 6 - age : 2.35 - age) / (strength === 1 ? 3 : 1.3)));
  return { used, score, shots, onTarget, xg, event, goal, goalAge, age, reaction, energy, departures, crowd };
}
export type Pulse = ReturnType<typeof matchPulse>;
