import type { Id, LivePlayer, Shout, TalkPhase } from "../../../../types";
import type { TeamEmotion } from "../../../../matchday";

// How a player carries himself in the dressing room, and how he takes what he
// hears. All of it follows from what the game knows: his morale, the match so
// far and what the talk really did to him.

const clamp = (v: number, a = -1, b = 1) => Math.min(b, Math.max(a, v));

export interface Situation {
  phase: TalkPhase;
  /** Goals ahead. */
  lead: number;
  emotion?: TeamEmotion;
}

/** From -1, shattered, to 1, ready for anything. `feels` is what the talks and the match have done to him, `morale` his mood in the career from -100 to 100. */
export function spirits(
  { phase, lead, emotion }: Situation,
  feels: number,
  morale: number,
  p?: Pick<LivePlayer, "minutes" | "rating" | "goals" | "red" | "injured">,
): number {
  let s = feels + 0.4 * clamp(morale / 100);
  // Individual morale and the manager's actual words still matter. The shared
  // feeling in the room follows the tie, including a shootout if it happened.
  const margin = emotion?.lead ?? lead;
  if (phase === "half_time") s += 0.17 * clamp(margin, -3, 3);
  if (phase === "full_time") s += 0.32 * (emotion?.result ?? Math.sign(lead)) + 0.11 * clamp(margin, -3, 3);
  if (emotion && phase !== "pre_match") {
    const lift = emotion.euphoria + 0.4 * emotion.relief + 0.35 * emotion.momentum;
    const hurt = emotion.frustration + 0.5 * emotion.anger;
    s += (phase === "full_time" ? 0.24 : 0.13) * (lift - hurt);
  }
  if (p && phase !== "pre_match") {
    if (p.minutes > 0) s += 0.16 * clamp(p.rating - 6.6, -1.5, 1.5) + 0.14 * Math.min(2, p.goals);
    if (p.red) s -= 0.6;
    if (p.injured) s -= 0.25;
  }
  return clamp(s);
}

export type Posture =
  /** Elbows on the knees and the head down. */
  | "sunk"
  /** The same with both hands on the head. */
  | "crown"
  /** A hand on the forehead. */
  | "brow"
  /** Bent forward, with a look at the floor now and then. */
  | "low"
  /** Leans back against the locker. */
  | "back"
  /** Hands on the thighs, eyes on the manager. */
  | "calm"
  /** On the edge of the seat. */
  | "ready"
  /** Upright, with a hint of a smile. */
  | "keen";

/** `own` is a number from 0 to 1 that stays the same for one man. */
export function posture(spirit: number, own: number): Posture {
  const one = (...all: Posture[]) => all[Math.min(all.length - 1, Math.floor(own * all.length))];
  if (spirit < -0.5) return one("sunk", "crown", "sunk", "brow", "low");
  if (spirit < -0.18) return one("low", "brow", "low", "back");
  if (spirit < 0.22) return one("calm", "back", "ready", "calm");
  if (spirit < 0.55) return one("ready", "calm", "keen");
  return one("keen", "ready", "keen");
}

/** The same in a word, for the name above his head. After the match nobody is up for anything more. */
export function manner(spirit: number, phase: TalkPhase = "pre_match"): string {
  const over = phase === "full_time";
  if (spirit < -0.5) return over ? "Gutted" : "Head down";
  if (spirit < -0.18) return "Flat";
  if (spirit < 0.22) return "Listening";
  if (spirit < 0.55) return over ? "Pleased" : "Up for it";
  return over ? "Buzzing" : "Fired up";
}

export type Reaction =
  /** He starts, and sits up. */
  | "start"
  | "nod"
  /** He sits up and listens. */
  | "attend"
  | "clap"
  /** A clenched fist. */
  | "fist"
  /** He lets out his breath, and his shoulders drop. */
  | "ease"
  /** He looks away and shakes his head. */
  | "shake"
  /** He looks at the floor. */
  | "drop";

/**
 * What everybody does the moment he hears the words. It shows how they were said and nothing about how they landed:
 * that follows with the answer of the game.
 */
export function heard(tone: Shout, own: number): Reaction {
  switch (tone) {
    case "rage":
      return own < 0.75 ? "start" : "drop";
    case "praise":
    case "encourage":
      return own < 0.6 ? "nod" : "attend";
    case "calm_down":
      return own < 0.6 ? "ease" : "nod";
    default:
      return "attend";
  }
}

/** What he does once he feels better or worse by `change`. Undefined when the words did nothing to him. */
export function landed(change: number, own: number): Reaction | undefined {
  if (change > 0.16) return own < 0.4 ? "clap" : own < 0.7 ? "fist" : "nod";
  if (change > 0.035) return own < 0.8 ? "nod" : "attend";
  if (change < -0.14) return own < 0.5 ? "shake" : "drop";
  if (change < -0.035) return own < 0.6 ? "drop" : "shake";
}

/** How much each man changed between two reports of the game. Whoever is missing from either did not change. */
export function changes(before: ReadonlyMap<Id, number>, after: ReadonlyMap<Id, number>): Map<Id, number> {
  const out = new Map<Id, number>();
  for (const [id, v] of after) {
    const was = before.get(id);
    if (was !== undefined && was !== v) out.set(id, v - was);
  }
  return out;
}

/** Seconds that a line takes to say, when no voice reads it. */
export const seconds = (text: string) => clamp(text.split(/\s+/).length / 2.7, 1.6, 9);
