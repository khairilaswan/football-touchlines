import type { MatchListener } from "../../../types";

// A substitute keeps the same conversation when he takes the field.
// Staff IDs can overlap player IDs.
export function listenerKey(who: MatchListener): string {
  if (!("id" in who)) return who.kind;
  return (who.kind === "staff" ? "staff-" : "player-") + who.id;
}

export const suggestions: Record<MatchListener["kind"], string[]> = {
  player: ["How are your legs?", "Keep it simple", "I trust you"],
  sub: ["Go warm up", "Feeling ready?", "Take a seat"],
  staff: ["How’s our shape?", "Who needs a rest?", "Where can we hurt them?"],
  referee: ["What did you see there?", "Please watch the challenges"],
  fourth_official: ["Can you explain that call?", "Thanks for the explanation"],
  supporters: ["Let’s hear you!", "Stay with us!", "Thank you!"],
};
