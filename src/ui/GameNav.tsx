import { createContext, MouseEvent, ReactNode, useContext } from "react";
import type { Id, Who } from "../types";
import HoverCard from "./HoverCard";
import { EntityCardView } from "./EntityCard";

/** Opens a club or person profile from anywhere in a career. */
export interface GameNav {
  openClub: (id: Id) => void;
  openPlayer: (id: Id) => void;
  openNpc: (who: Who) => void;
}

const Ctx = createContext<GameNav | null>(null);

export function GameNavProvider({ value, children }: { value: GameNav; children: ReactNode }) {
  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}

export function useGameNav(): GameNav | null {
  return useContext(Ctx);
}

/**
 * A club's name that opens its club page. Outside a career (or with no id)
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
      <button type="button" className={`link inline club-link ${className ?? ""}`} onClick={open}>
        {name}
      </button>
    </HoverCard>
  );
}

/** A player's name that opens the player profile. */
export function PlayerLink({ id, name, className }: { id: Id; name: ReactNode; className?: string }) {
  const nav = useGameNav();
  if (!nav) return <span className={className}>{name}</span>;
  return (
    <HoverCard className="ec-anchor" card={() => <EntityCardView kind="player" id={id} fallback={typeof name === "string" ? { title: name } : undefined} />}>
      <button
        type="button"
        className={`link inline player-link ${className ?? ""}`}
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
