import type { Id, SquadRow } from "../../../types";

export interface AcademyPromptCandidate {
  id: Id;
  name: string;
  position: string;
}

/**
 * Returns a prompt candidate when manually adding a youth-squad player to the
 * senior matchday squad if they are not already training with the first team.
 */
export function academyTrainingCandidate(
  player: SquadRow | undefined,
  opts: {
    team?: "senior" | "reserve" | "youth";
    editable: boolean;
    dismissedIds: ReadonlySet<Id>;
  },
): AcademyPromptCandidate | null {
  if (!opts.editable) return null;
  if (opts.team && opts.team !== "senior") return null;
  if (!player) return null;
  if (!player.youth || player.with_first_team || player.loaned_to) return null;
  if (opts.dismissedIds.has(player.id)) return null;
  return { id: player.id, name: player.name, position: player.position };
}

/** Immutably updates `with_first_team` on a player in the Tactics squad cache. */
export function markPlayerWithFirstTeam(squad: SquadRow[], playerId: Id, on: boolean): SquadRow[] {
  return squad.map((p) => (p.id === playerId ? { ...p, with_first_team: on } : p));
}
