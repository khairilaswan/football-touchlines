import { ReactNode, useState } from "react";
import MatchDetailsDialog from "../screens/career/MatchDetails";
import { useGameNav } from "./GameNav";

/**
 * Rule #13: a score (or a fixture) anywhere in the game opens the match
 * details. Played games show stats, line-ups and ratings; games still to
 * come show the preview. Keeps its own dialog, so any screen can use it.
 */
export function MatchLink({
  fixture,
  children,
  played,
  className,
  intl,
  ariaLabel,
}: {
  fixture: number | null | undefined;
  children: ReactNode;
  played?: boolean;
  className?: string;
  /** An international match (national teams). */
  intl?: boolean;
  ariaLabel?: string;
}) {
  const nav = useGameNav();
  const [open, setOpen] = useState(false);
  if (fixture === null || fixture === undefined) return <>{children}</>;
  return (
    <>
      <button
        type="button"
        className={`score-link ${className ?? ""}`}
        aria-label={ariaLabel}
        data-tip={played === false ? "Match preview: kick-off, venue, form, earlier meetings and who is missing" : "Match details: goals, cards, team stats, line-ups and ratings"}
        onClick={(e) => {
          e.stopPropagation();
          if (nav?.openMatch && !intl) {
            nav.openMatch(fixture, played);
          } else {
            setOpen(true);
          }
        }}
      >
        {children}
      </button>
      {open && (
        // Clicks in the dialog must not reach a clickable row behind the link.
        <span className="match-link-dialog" onClick={(e) => e.stopPropagation()}>
          <MatchDetailsDialog fixture={fixture} intl={intl} onClose={() => setOpen(false)} />
        </span>
      )}
    </>
  );
}
