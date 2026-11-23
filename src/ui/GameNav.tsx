import { createContext, MouseEvent, ReactNode, useContext } from "react";
import type { Id, Who } from "../types";
import HoverCard from "./HoverCard";
import { EntityCardView } from "./EntityCard";

/** Opens a club, person, or competition profile from anywhere in a career. */
export interface GameNav {
  openClub: (id: Id) => void;
  openPlayer: (id: Id) => void;
  openNpc: (who: Who) => void;
  openCompetition?: (competitionId: Id | null, intlKey?: string | null) => void;
  openChat?: (who: Who) => void;
  openHoliday?: () => void;
  openCompare?: (playerId: Id) => void;
  openApproach?: (playerId: Id) => void;
  openKickfeed?: (author: { kind: "player" | "club"; id: Id }) => void;
  openStudio?: (target: { kind: "player" | "club"; id: Id }) => void;
}

const Ctx = createContext<GameNav | null>(null);

export function GameNavProvider({ value, children }: { value: GameNav; children: ReactNode }) {
  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}

export function useGameNav(): GameNav | null {
  return useContext(Ctx);
}

/**
 * Rule #12: A club's name that opens its club page. Outside a career (or with no id)
 * it is plain text. Clicks do not reach the row underneath.
 */
export function ClubLink({ id, name, className }: { id: Id | null | undefined; name: ReactNode; className?: string }) {
  const nav = useGameNav();
  if (!nav || id === null || id === undefined || id === 0) return <span className={className}>{name}</span>;
  const open = (e: MouseEvent) => {
    e.stopPropagation();
    nav.openClub(id);
  };
  return (
    <HoverCard className="ec-anchor" card={() => <EntityCardView kind="club" id={id} fallback={typeof name === "string" ? { title: name } : undefined} />}>
      <button
        type="button"
        className={`link inline club-link ${className ?? ""}`}
        data-ctx-club={id}
        data-ctx-label={typeof name === "string" ? name : undefined}
        onClick={open}
      >
        {name}
      </button>
    </HoverCard>
  );
}

/** Rule #12: A player's name that opens the player profile. */
export function PlayerLink({ id, name, className }: { id: Id; name: ReactNode; className?: string }) {
  const nav = useGameNav();
  if (!nav) return <span className={className}>{name}</span>;
  return (
    <HoverCard className="ec-anchor" card={() => <EntityCardView kind="player" id={id} fallback={typeof name === "string" ? { title: name } : undefined} />}>
      <button
        type="button"
        className={`link inline player-link ${className ?? ""}`}
        data-ctx-player={id}
        data-ctx-label={typeof name === "string" ? name : undefined}
        onClick={(e) => {
          e.stopPropagation();
          nav.openPlayer(id);
        }}
      >
        {name}
      </button>
    </HoverCard>
  );
}

/**
 * Rule #14: A competition name anywhere in the game opens the unified
 * Competition Details view (table/groups/bracket, fixtures, player stats,
 * rules, and past winners).
 */
export function CompetitionLink({
  id,
  intlKey,
  name,
  className,
}: {
  id?: Id | null;
  intlKey?: string | null;
  name: ReactNode;
  className?: string;
}) {
  const nav = useGameNav();
  const hasClubComp = id !== null && id !== undefined && id > 0;
  const hasIntlComp = !!intlKey && intlKey !== "friendly";
  if (!nav?.openCompetition || (!hasClubComp && !hasIntlComp)) {
    return <span className={className}>{name}</span>;
  }
  return (
    <button
      type="button"
      className={`link inline comp-link ${className ?? ""}`}
      data-ctx-comp={hasClubComp ? id : undefined}
      data-ctx-intl-comp={hasIntlComp ? intlKey : undefined}
      data-ctx-label={typeof name === "string" ? name : undefined}
      data-tip="Competition details: table, fixtures, player stats, rules and past winners"
      onClick={(e) => {
        e.stopPropagation();
        nav.openCompetition?.(hasClubComp ? id! : null, hasIntlComp ? intlKey! : null);
      }}
    >
      {name}
    </button>
  );
}
