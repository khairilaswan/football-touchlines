import type { Shout, TalkPhase } from "../../../types";

/** A ready-made line: the words, and the tone they set. */
export interface Phrase {
  text: string;
  tone: Shout;
}

const P = (text: string, tone: Shout): Phrase => ({ text, tone });

/**
 * Ready-made lines for a team talk, by when it is and how the game is
 * going (`diff` is goals for minus against). Clicking one puts it in the
 * box, so it can be changed or have a player @named before it is said.
 */
export function teamPhrases(phase: TalkPhase, diff: number, oneToOne: boolean): Phrase[] {
  if (oneToOne) {
    const common = [
      P("I want to see more from you.", "demand_more"),
      P("I believe you can still do it.", "encourage"),
      P("You've been excellent. Keep it up.", "praise"),
      P("Keep your head. No silly challenges.", "calm_down"),
      P("Stay switched on and do your job.", "focus"),
      P("Get stuck in and win your battles.", "fire_up"),
    ];
    if (phase === "pre_match") return [P("Go out and enjoy it. You've earned this.", "encourage"), P("I'm counting on you today.", "fire_up"), ...common.slice(3)];
    if (phase === "full_time") return [P("Proud of you today.", "praise"), P("That wasn't good enough from you.", "demand_more"), P("Chin up, put it right next time.", "encourage"), P("Learn from it and move on.", "focus")];
    return common;
  }
  if (phase === "pre_match") {
    return [
      P("Go out there and enjoy it.", "encourage"),
      P("I believe in every one of you.", "encourage"),
      P("Win your battles and set the tone early.", "fire_up"),
      P("Stick to the plan and stay focused.", "focus"),
      P("Stay calm, no silly fouls.", "calm_down"),
      P("I expect a big performance today.", "demand_more"),
    ];
  }
  if (phase === "full_time") {
    if (diff > 0) return [P("Well done, lads. I'm proud of you.", "praise"), P("Great work. Enjoy it, then we go again.", "focus"), P("Good win, but there's more in us.", "demand_more")];
    if (diff < 0) return [P("Chin up. We go again next week.", "encourage"), P("That's not acceptable. I expect more.", "demand_more"), P("Learn from it and move on.", "focus"), P("You gave everything. Thank you.", "praise")];
    return [P("A fair point. Keep building.", "encourage"), P("We should have won that. Not good enough.", "demand_more"), P("Proud of the effort today.", "praise"), P("Focus on the next one.", "focus")];
  }
  // Half time (and before extra time).
  if (diff < 0) {
    return [
      P("I want to see more from you.", "demand_more"),
      P("I believe you can still do it.", "encourage"),
      P("We're still in this. One goal changes everything.", "encourage"),
      P("That's not good enough. Wake up!", "demand_more"),
      P("Get into them. Win every fifty-fifty.", "fire_up"),
      P("Calm down and play our game.", "calm_down"),
    ];
  }
  if (diff > 0) {
    return [
      P("Brilliant first half. Keep it up.", "praise"),
      P("Don't switch off. Stay focused.", "focus"),
      P("I want to see more from you.", "demand_more"),
      P("Keep your heads. No silly cards.", "calm_down"),
      P("Let's go and finish them off.", "fire_up"),
    ];
  }
  return [
    P("I want to see more from you.", "demand_more"),
    P("I believe you can win this.", "encourage"),
    P("Good effort. Keep doing it.", "praise"),
    P("Up the intensity. Win your battles.", "fire_up"),
    P("Stay focused on the plan.", "focus"),
  ];
}

/** Ready-made words for a substitute before he goes on. */
export const BRIEF_PHRASES: Phrase[] = [
  P("Go out and enjoy it.", "encourage"),
  P("I need a goal from you.", "fire_up"),
  P("I want to see more than last time.", "demand_more"),
  P("Keep it tight. Help us see it out.", "focus"),
  P("Stay calm, no silly cards.", "calm_down"),
  P("You've earned this. Show them.", "praise"),
];

/** Quick questions for the staff on the bench, by role. */
export function staffAsks(role: string): string[] {
  const r = role.toLowerCase();
  if (r.includes("physio")) return ["Anyone carrying a knock?", "Who's tiring?", "Is everyone fit to carry on?"];
  if (r.includes("fitness") || r.includes("science")) return ["Who's tiring?", "Who's fit to come on?", "How are their legs?"];
  if (r.includes("goalkeeping")) return ["How's our keeper doing?", "What are they doing to our keeper?"];
  if (r.includes("analyst")) return ["What are they doing to us?", "Where are we losing it?", "What do you see?"];
  return ["What do you think?", "Who should come on?", "How's our shape?", "What are they doing to us?"];
}

/** Quick lines for a substitute on the bench. */
export const SUB_ASKS: [string, "warm_up" | "sit_down" | "ready" | "chat"][] = [
  ["Start warming up.", "warm_up"],
  ["Are you ready?", "ready"],
  ["Sit back down for now.", "sit_down"],
  ["How are you feeling?", "chat"],
];
