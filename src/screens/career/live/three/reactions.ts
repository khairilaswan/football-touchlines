import { periodIndexAt } from "../../../../talk/filmHelpers";
import type { Id, MatchEvent, MatchPlayer } from "../../../../types";
import type { MatchActors, MatchFrame } from "../matchFrame";
import { act, hold, pose, span, type Act } from "./celebrations";
import { ease } from "./motion";
import { randomStream } from "./surfaces";

type Response = "appeal" | "innocent" | "flag" | "disbelief" | "slump" | "hips" | "exhale" | "encourage" | "brow" | "question";
const { abs, sin, max, min } = Math;

// Stagger the two hands. The eyes lead, the chest follows and the hands
// release before the player looks up again. All times follow the replay.
export function gesture(style: Response, t: number, side: number, force: number, duration: number) {
  const a = act();
  const w = span(t, 0, 0.3, duration - 0.38, 0.65);
  const hands = span(t, 0.09, 0.39, duration - 0.48, 0.54);
  const other = span(t, 0.19, 0.43, duration - 0.62, 0.54);
  const lead = a.arms[side], follow = a.arms[1 - side];
  const sign = side ? 1 : -1;
  const shake = sin(10 * t) * span(t, 0.38, 0.28, 1.41, 0.5);
  a.upset = force * w;
  switch (style) {
    case "question": {
      // An open palm towards the official, then a cut back to the spot.
      const cut = span(t, 0.84, 0.38, 1.54, 0.48);
      pose(lead, hands, -0.63 - 0.47 * cut, 0.56 - 0.35 * cut, -1.15 + 0.95 * cut);
      lead.palmUp = 1 - cut;
      lead.swivel = 0.68 * (1 - cut);
      hold(follow, "hip", other);
      a.shake = 0.19 * shake;
      a.lean = 0.14 * cut;
      a.nod = -0.08 * w + 0.16 * cut;
      break;
    }
    case "brow":
      hold(lead, "brow", hands);
      a.nod = w * (0.35 * ease((t - 0.33) / 0.57) - 0.03);
      a.lean = w * 0.15;
      a.roll = -sign * 0.065 * w;
      a.shake = 0.09 * shake;
      break;
    case "appeal":
    case "innocent": {
      // First show open hands, then indicate the spot of the challenge.
      const point = style === "appeal" ? span(t, 0.85, 0.33, 1.57, 0.47) : 0;
      pose(lead, hands, -0.53 - 0.65 * point, 0.93 + force * 0.34 - 0.95 * point, -0.81 + 0.67 * point, -0.16 * (1 - point));
      pose(follow, other, -0.39, 0.88 + 0.24 * force, -0.97, -0.18);
      lead.swivel = 0.94 * (1 - point);
      follow.swivel = 0.86;
      lead.palmUp = 1 - point;
      follow.palmUp = 1;
      a.lean = w * (-0.11 + 0.26 * point);
      a.twist = -sign * 0.21 * point;
      a.shake = 0.18 * shake;
      a.nod = -0.11 * w + 0.15 * point;
      break;
    }
    case "flag":
      pose(lead, hands, -1.31, 0.52, -0.17, 0.16);
      pose(follow, other, -0.35, 0.9, -0.58, -0.18);
      follow.swivel = 0.9;
      follow.palmUp = 1;
      a.roll = sign * 0.085 * w;
      a.shake = 0.21 * shake;
      break;
    case "disbelief":
      hold(lead, "crown", hands);
      hold(follow, "crown", other);
      a.lean = w * (-0.09 + 0.34 * ease((t - 0.98) / 0.95));
      a.nod = w * (-0.24 + 0.43 * ease((t - 0.75) / 0.88));
      break;
    case "hips":
      hold(lead, "hip", hands);
      hold(follow, "hip", other);
      a.roll = sign * 0.07 * w;
      a.nod = 0.37 * w;
      a.lean = 0.14 * w;
      a.shake = 0.12 * shake;
      break;
    case "slump": {
      const drop = ease((t - 0.26) / 0.62);
      a.arms.forEach((arm, i) => pose(arm, i === side ? hands : other, -0.57 + 0.33 * drop, 0.69 - 0.51 * drop, -0.18));
      a.lean = 0.22 * drop * w;
      a.nod = w * (0.46 * drop - 0.08);
      a.shake = 0.16 * shake;
      break;
    }
    case "exhale":
      a.lean = -0.13 * w;
      a.nod = w * (-0.34 + 0.45 * ease((t - 0.73) / 0.66));
      a.shake = 0.14 * shake;
      break;
    case "encourage":
      a.upset = 0;
      a.arms.forEach(arm => hold(arm, "clap", hands, abs(sin(t * 7.3))));
      a.nod = 0.085 * sin(t * 7.3) * w;
      break;
  }
  return a;
}

/** Reactions away from the ball. Never infer a miss just from the shot
 * timestamp. It marks the strike, often a second before the outcome. */
export function reactions(f: MatchFrame, actors: MatchActors, events: MatchEvent[], people: Map<Id, MatchPlayer>) {
  const { slots, coords, fps, viewFrame, periods } = f;
  const { officials, recentNotes } = actors;
  const result = new Map<number, Act>();
  const period = periodIndexAt(periods, viewFrame);
  // Allow up to three seconds of flight before the reaction window.
  let start = max(0, viewFrame - 7.5 * fps);
  let shot: MatchEvent | undefined;
  const respond = (slot: number, frame: number, style: Response, duration: number, delay = 0.12) => {
    const p = coords[slot];
    if (!p || frame < start || frame > viewFrame || periodIndexAt(periods, frame) !== period) return;
    if (f.carrierIdx === slot || f.taking?.slot === slot) return;
    const id = slots[slot];
    const traits = people.get(id)?.attributes;
    const random = randomStream(Math.imul(id, 48271) ^ frame);
    const t = (viewFrame - frame) / fps - delay - 0.14 * random();
    if (t < 0 || t >= duration + 0.27) return;
    const force = min(1, max(0.44, 0.79 + ((traits?.aggression ?? 50) - (traits?.composure ?? 50)) / 200));
    // Keep the stride free on the break. A quick glance can continue
    // after the arms have gone back to running.
    const a = gesture(style, t, random() < 0.5 ? 0 : 1, force, duration);
    const free = 1 - ease((p.speed - 2.2) / 3.4);
    for (const arm of a.arms) {
      arm.weight *= free;
      arm.grip *= free;
    }
    a.lean *= free;
    a.nod *= free;
    if (style === "appeal" || style === "innocent" || style === "flag" || style === "question") {
      const right = p.xm > f.L / 2;
      const x = style === "flag" ? (right ? officials.ar1X : officials.ar2X) : officials.refX;
      const z = style === "flag" ? (right ? -1.55 : f.W + 1.55) : officials.refY;
      a.look = Math.atan2(x - p.xm, z - p.ym);
    }
    result.set(slot, a);
  };

  // A goal clears earlier appeals and reactions to rebounds. Choose nearby
  // defenders by their positions at the goal, so jogging away won't swap roles.
  for (const e of events) {
    if (e.frame < start || e.frame > viewFrame) continue;
    const k = e.kind;
    if (k.type === "goal" || k.type === "kickoff" || k.type === "half_time" || k.type === "full_time") {
      start = e.frame;
      shot = undefined;
      result.clear();
      if (k.type !== "goal") continue;
      const keeper = (1 - e.team) * 11;
      respond(keeper, e.frame, "hips", 3.55, 0.68);
      for (let i = keeper + 1; i < keeper + 11; i++) {
        const gap = Math.hypot(f.at(e.frame, 3 + i * 2) - f.at(e.frame, 0), f.at(e.frame, 4 + i * 2) - f.at(e.frame, 1)) / 10;
        if (gap > 18) continue;
        const traits = people.get(slots[i])?.attributes;
        const leader = (traits?.leadership ?? 50) >= 75;
        const reaction = randomStream(Math.imul(slots[i], 48271) ^ e.frame)() + ((traits?.composure ?? 50) - 50) / 180;
        const style = leader ? "encourage" : reaction < 0.17 ? "hips" : reaction < 0.61 ? "slump" : "exhale";
        respond(i, e.frame, style, 2.4 + gap / 18, leader ? 0.94 : 0.28 + gap / 45);
      }
      if (k.own_goal) respond(slots.indexOf(k.scorer), e.frame, "disbelief", 3.8);
    } else if (k.type === "shot") {
      shot = e;
    } else if (k.type === "save" && shot?.kind.type === "shot") {
      // A parry can come straight back to the striker. Keep their hands
      // free and react only after a clear chance was actually saved.
      if (shot.kind.on_target && shot.team !== e.team && e.frame - shot.frame <= 3 * fps && shot.kind.xg >= 0.18) {
        respond(slots.indexOf(shot.kind.player), e.frame, shot.kind.xg >= 0.55 ? "brow" : "exhale", 1.48);
      }
      shot = undefined;
    } else if (k.type === "yellow" || k.type === "red") {
      respond(slots.indexOf(k.player), e.frame, k.type === "red" ? "disbelief" : "appeal", 2.86);
    }
  }
  if (shot?.kind.type === "shot" && !shot.kind.on_target) {
    const big = shot.kind.xg >= 0.25;
    for (let n = shot.frame; n <= min(f.f0, shot.frame + 3 * fps); n++) {
      const x = f.at(n, 0) / 10;
      if (x >= 0 && x <= f.L) continue;
      respond(slots.indexOf(shot.kind.player), n, big ? "disbelief" : "exhale", big ? 2.86 : 1.62);
      break;
    }
  }
  for (const { frame, kind: k } of recentNotes) {
    if (frame < start) continue;
    switch (k.type) {
      case "foul":
      case "shirt_pull":
      case "tactical_foul": {
        const i = slots.indexOf(k.offender);
        if (!result.has(i)) respond(i, frame, k.type === "foul" ? "innocent" : "question", 2.1);
        break;
      }
      case "penalty_waved":
        respond(slots.indexOf(k.victim), frame, "appeal", 2.65);
        break;
      case "offside":
        respond(slots.indexOf(k.player), frame, "flag", k.chance ? 2.55 : 1.64);
        break;
      case "woodwork":
        respond(slots.indexOf(k.player), frame, "disbelief", 2.5);
        break;
      case "var_disallowed":
        respond(slots.indexOf(k.scorer), frame, "disbelief", 3.54);
        break;
    }
  }
  return result;
}
