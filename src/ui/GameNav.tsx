import { createContext, MouseEvent, ReactNode, useContext } from "react";
import type { Id, OfferDraft, ScreenContext, SuggestedOffer, SuggestedTactic, TalkKind, TalkView, Who } from "../types";
import HoverCard from "./HoverCard";
import { EntityCardView } from "./EntityCard";
import { usePlayerHighlight } from "./PlayerHighlightStore";

/** Request from ChatDialog to pull up a screen/profile/compare beside the conversation. */
export interface ChatPresentRequest {
  /** Target key: career tab, "player:<id>", "club:<id>", "compare:<idA>:<idB>", "prospect:<id>", "deal:<id>", or null to dock in place. */
  target?: string | null;
  /** When true, hand off a child-mounted chat into CareerScreen's top-level docked slot. */
  handoff?: {
    convId: number;
    kind: TalkKind;
    view: TalkView;
  };
}

/** Opens a club, person, or competition profile from anywhere in a career. */
export interface GameNav {
  openClub: (id: Id) => void;
  openPlayer: (id: Id) => void;
  openScoutReport?: (playerId: Id) => void;
  openNpc: (who: Who) => void;
  openCompetition?: (competitionId: Id | null, intlKey?: string | null) => void;
  openMatch?: (fixtureId: number, played?: boolean) => void;
  openChat?: (who: Who) => void;
  /** Opens a TalkKind docked side-by-side in CareerScreen (e.g. from the Transfer Room). */
  openDockedChat?: (kind: TalkKind) => void;
  openHoliday?: () => void;
  openCompare?: (playerId: Id, secondPlayerId?: Id | null) => void;
  openApproach?: (playerId: Id) => void;
  openKickfeed?: (author: { kind: "player" | "club"; id: Id }) => void;
  openStudio?: (target: { kind: "player" | "club"; id: Id }) => void;
  /** Pull up a screen/profile/comparison beside a conversation (optionally handing off into CareerScreen). */
  presentFromChat?: (req: ChatPresentRequest) => void;
  /** Return to the screen the manager was on before an NPC switched screens. */
  returnFromChat?: () => void;
  /** Human label for the saved return screen, if any. */
  chatReturnLabel?: string | null;
  /** Live snapshot of what is currently visible beside the chat (for two-way sharing & live diffs). */
  activeScreenCtx?: ScreenContext;
  /** Human label for what is currently visible beside the chat. */
  activeScreenLabel?: string;
  /** Toggle docked layout reflow on the career shell while a chat drawer is pinned. */
  setChatDockedLayout?: (docked: boolean) => void;
  /** True while a conversation drawer is currently docked beside the career workspace. */
  chatDocked?: boolean;
  /** Keeps the open Transfer Room player & live offer draft visible to docked conversations. */
  setTransferContext?: (ctx: { prospect_id: Id | null; prospect_name?: string | null; offer_draft?: OfferDraft | null }) => void;
  /** Keeps the selected/edited pitch slot on the Tactics board visible to docked conversations. */
  setTacticsFocusSlot?: (slot: number | null) => void;
  /** Loads a chat-suggested transfer or loan offer straight into the Transfer Room OfferForm. */
  applySuggestedOffer?: (offer: SuggestedOffer) => void;
  /** Applies a staff-suggested tactical tweak directly to the club tactic and refreshes the board. */
  applySuggestedTactic?: (convId: number | null, tactic: SuggestedTactic) => Promise<{ message: string; view?: TalkView | null }>;
  /** Jumps straight to today's match or next due scheduled event (same flow as Continue). */
  proceedSchedule?: () => void;
  /** Surfaces a toast notification in the career shell (e.g. schedule conflict/late alerts). */
  notify?: (message: string) => void;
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
  const hl = usePlayerHighlight(id, true);
  const trackedCls = hl.kind ? "player-tracked" : "";
  if (!nav) return <span className={`${trackedCls} ${className ?? ""}`}>{name}</span>;
  return (
    <HoverCard className="ec-anchor" card={() => <EntityCardView kind="player" id={id} fallback={typeof name === "string" ? { title: name } : undefined} />}>
      <button
        type="button"
        className={`link inline player-link ${trackedCls} ${className ?? ""}`}
        data-ctx-player={id}
        data-ctx-label={typeof name === "string" ? name : undefined}
        title={hl.title}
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
