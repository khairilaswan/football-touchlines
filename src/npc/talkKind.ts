import type { TalkKind, Who } from "../types";

/** The conversation to open with someone, if the player can talk to them at all. */
export function talkKindFor(who: Who): TalkKind | null {
  switch (who.kind) {
    case "player":
      return { kind: "player", player: who.id };
    case "staff":
      return { kind: "staff", staff: who.id };
    case "owner":
      return { kind: "owner", owner: who.id };
    default:
      // Agents need the player they represent, and reporters and referees have no talk yet.
      return null;
  }
}
