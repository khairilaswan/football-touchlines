import type { Note } from "../../../../types";
import { periodIndexAt } from "../../../../talk/filmHelpers";
import type { MatchFrame } from "../matchFrame";
import type { Pulse } from "./atmosphere";
import type { GoalReaction } from "../../../../goalReaction";
import { act, hold, pose, span, type Act } from "./celebrations";
import { gesture } from "./reactions";
import { randomStream } from "./surfaces";

type Incident = "goal" | "miss" | "save" | "decision" | "disallowed";
export type Role = "manager" | "assistant" | "analyst" | "physio" | "coach" | "sub";
export interface Cue {
  kind: Incident;
  /** The scoring side's belief that it can still recover the tie. */
  comeback?: number;
  goal?: GoalReaction;
  /** Scoring, shooting, saving or aggrieved team. */
  team: number;
  frame: number;
  age: number;
}

// The crowd pulse favours the other side on a booking. The bench needs
// the actual decision, its recipient and the time at which it became known.
export function technicalCue(f: MatchFrame, pulse: Pulse, notes: readonly Note[]): Cue | undefined {
  const { viewFrame, fps, periods } = f;
  const event = pulse.event;
  const current = periodIndexAt(periods, viewFrame);
  let cue: Cue | undefined;
  function offer(kind: Incident, team: number, frame: number) {
    if (team !== 0 && team !== 1) return;
    if (frame > viewFrame || (cue && frame <= cue.frame) || periodIndexAt(periods, frame) !== current) return;
    const age = (viewFrame - frame) / fps;
    const goal = kind === "goal" ? pulse.matchday.goal : undefined;
    if (age < (kind === "goal" ? 6.5 + (goal?.surge ?? 0) * 2 : 4.5)) {
      cue = { kind, team, frame, age };
      if (goal) cue.goal = goal;
      const belief = pulse.matchday.teams[team].comeback;
      if (kind === "goal" && belief !== null) cue.comeback = belief;
    }
  }
  if (event && event.frame <= viewFrame) {
    const { kind, team, frame } = event;
    switch (kind.type) {
      case "goal": offer("goal", team, frame); break;
      case "save": offer("save", team, frame); break;
      case "yellow":
      case "red": offer("decision", team, frame); break;
      case "shot":
        // Never celebrate the strike itself, or mourn a live rebound.
        if (kind.on_target || pulse.age > 7.5) break;
        for (let n = frame; n <= Math.min(f.f0, frame + 3 * fps); n++) {
          const x = f.at(n, 0) / 10;
          if (x < 0 || x > f.L) {
            offer("miss", team, n);
            break;
          }
        }
        break;
    }
  }
  for (const { frame, kind, team } of notes) {
    if (event && frame < event.frame) continue;
    switch (kind.type) {
      case "var_disallowed": offer("disallowed", team, frame); break;
      case "woodwork": offer("miss", team, frame); break;
      case "offside":
      case "foul":
      case "shirt_pull":
      case "tactical_foul":
      case "penalty_waved": offer("decision", team, frame); break;
    }
  }
  return cue;
}

export interface Response {
  body: Act;
  stand: number;
  /** Look across to the fourth official, then back into play. */
  appeal: number;
  /** Progress into a short split stance at the edge of the technical area. */
  step: number;
}

const { abs, sin } = Math;
export function touchlineResponse(cue: Cue | undefined, team: number, role: Role, id: number): Response | undefined {
  if (!cue) return;
  const ours = cue.team === team;
  const manager = role === "manager";
  const bench = role === "sub" || role === "coach";
  const staff = !manager && !bench;
  const random = randomStream(Math.imul(id, 48271) ^ Math.imul(cue.frame, 7919));
  const variety = random(), delay = random(), style = random();
  const surge = cue.goal?.surge ?? 0;
  const t = cue.age - (manager ? 0.13 : 0.19 + delay * (bench ? 0.59 : 0.32)) * (1 - 0.45 * surge);
  const goal = cue.kind === "goal";
  const happy = goal && ours;
  const dispute = ours && (cue.kind === "decision" || cue.kind === "disallowed");
  const goodSave = cue.kind === "save" && ours;
  const unlucky = (cue.kind === "miss" && ours) || (cue.kind === "save" && !ours);
  if (t <= 0 || (!ours && cue.kind === "decision")) return;
  if (cue.goal?.kind === "consolation") {
    if (!ours || !manager || t > 2.4) return;
    return { body: gesture("exhale", t, team, 0.4, 2), stand: 0, appeal: 0, step: 0 };
  }
  if (goal && cue.comeback !== undefined) {
    if (!ours || staff || t > 2.8 || (!manager && variety > 0.18 + 0.7 * cue.comeback)) return;
    const body = gesture("encourage", t, team, 1, 2.5);
    return { body, stand: 0, appeal: 0, step: 0 };
  }
  if (!goal && bench && variety < 0.24) return;
  if (cue.goal?.kind === "rout" && !manager && variety > cue.goal.participation) return;
  const length = goal ? (4.06 + 0.92 * variety) * Math.min(1, cue.goal?.intensity ?? 1) + 2.1 * surge : 2.54 + 0.59 * variety;
  if (t >= length + 0.54) return;
  const w = span(t, 0, 0.39, length - 0.11, 0.54);
  const hands = span(t, 0.12, 0.45, length - 0.36, 0.56);
  const side = random() < 0.5 ? 0 : 1;
  const rises = happy || ((dispute || unlucky || goodSave) && (role === "coach" || variety > 0.74));
  const stand = bench && rises ? span(t, 0.08, 0.57 + 0.12 * delay, length - 0.17, 0.71) : 0;
  const step = manager && (happy || dispute) ? span(t, 0.04, 0.45, length - 0.33, 0.59) : 0;
  const appeal = dispute && (manager || role === "assistant") ? span(t, 0.12, 0.48, 1.66, 0.63) : 0;
  let body = act();

  if (staff) {
    // Clipboard, tablet and medical pouch stay in the other hand.
    const free = role === "assistant" ? 1 - team : team;
    const hand = body.arms[free];
    const emphatic = role === "assistant";
    if (happy || goodSave) {
      const drive = span(t, 0.34, 0.28, 0.69, 0.34) + 0.7 * span(t, 1.15, 0.22, 1.48, 0.36);
      const raise = drive * (emphatic ? 1 : role === "physio" ? 0.62 : 0.42);
      pose(hand, hands, -0.17 - 1.56 * raise, 0.33, -1.35 + 0.18 * raise);
      hand.swivel = 0.75 * raise;
      hand.fingers = 0.95;
      body.nod = 0.15 * drive - 0.08 * w;
      body.joy = w;
    } else if (dispute && emphatic) {
      pose(hand, hands, -0.78 - 0.49 * appeal, 0.32, -1.02 + 0.81 * appeal);
      hand.palmUp = 1 - appeal;
      body.shake = 0.14 * sin(8 * t) * hands;
      body.upset = w;
    } else if (unlucky || dispute || goal) {
      if (role === "analyst") hold(hand, "brow", hands);
      else hold(hand, "hip", hands);
      body.lean = 0.12 * w;
      body.nod = 0.24 * w;
      body.upset = 0.72 * w;
    } else body.nod = 0.09 * w;
  } else if (happy) {
    // The manager drives both fists down then applauds. The row behind
    // answers with staggered punches, a raised arm or quick clapping.
    const clap = manager ? span(t, 2.08, 0.49, length - 0.44, 0.5) : style < 0.36 ? hands : 0;
    const pump = span(t, 0.42, 0.27, 0.81, 0.41) + 0.76 * span(t, 1.28, 0.27, 1.62, 0.38);
    for (const [i, arm] of body.arms.entries()) {
      const lead = side === i;
      const punch = lead || manager || style > 0.76;
      const lift = !punch ? 0 : manager ? (lead ? 1 - pump : 0.65 * (1 - pump)) :
        style < 0.76 ? span(t, 0.26, 0.4, 1.84 + variety, 0.65) : pump;
      const up = span(t, lead ? 0.04 : 0.17, 0.46, manager ? 1.9 : length - 0.9, 0.61);
      // Bring the elbows back to the ribs between drives. Take high
      // punches past the face, keeping the elbows inside a bench seat.
      const rest = manager ? 0.35 : 0.14;
      pose(arm, up * (1 - clap), rest - (rest + 2.58) * lift, manager ? 0.47 - 0.55 * lift : 0.07 - 0.1 * lift, -1.66 + 1.25 * lift);
      arm.swivel = (manager ? 0.5 : 0.11) * lift;
      arm.fingers = 0.98 - 0.91 * clap;
      hold(arm, "clap", clap, abs(sin((6.4 + variety * 1.5) * t)));
    }
    body.dip = (manager ? 0.078 : 0.041 * stand) * pump;
    body.lean = manager ? 0.22 * pump - 0.07 * w : -0.085 * stand;
    body.twist = (side ? 1 : -1) * 0.14 * pump;
    body.nod = -0.105 * w + 0.09 * pump;
    body.joy = w;
  } else if (dispute) {
    if (manager) body = gesture(cue.kind === "disallowed" ? "question" : "appeal", t, team, 1, length);
    else if (variety > 0.55) {
      const hand = body.arms[side];
      pose(hand, hands, -1.22, 0.11, -0.66, -0.12);
      hand.palmUp = 1;
      body.lean = 0.13 * w;
      body.upset = w;
    } else body = gesture("exhale", t, side, 0.6, length);
  } else if (goal || unlucky) {
    if (manager) {
      body = gesture(goal ? "hips" : "disbelief", t, side, 0.96, goal ? 2.65 : length);
      if (goal) {
        const clap = span(t, 2.76, 0.38, length - 0.27, 0.5);
        body.arms.forEach(arm => hold(arm, "clap", clap, abs(sin(t * 6.9))));
        body.nod += 0.08 * sin(6.9 * t) * clap;
      }
    } else {
      body = gesture(style > 0.62 ? "brow" : "exhale", t, side, 0.83, length);
      if (style < 0.38) {
        body.lean = 0.27 * w;
        body.nod = 0.24 * w;
      }
    }
  } else if (goodSave || cue.kind === "disallowed") {
    body = gesture("encourage", t, side, 0.7, length);
    body.joy = 0.53 * w;
  } else {
    body.lean = -0.11 * w;
    body.nod = -0.12 * w;
  }
  return { body, stand, appeal, step };
}
