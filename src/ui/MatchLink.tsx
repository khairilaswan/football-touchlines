import { ReactNode, useState } from "react";
import MatchDetailsDialog from "../screens/career/MatchDetails";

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
}: {
  fixture: number | null | undefined;
  children: ReactNode;
  played?: boolean;
  className?: string;
  /** An international match (national teams). */
  intl?: boolean;
}) {
  const [open, setOpen] = useState(false);
  if (fixture === null || fixture === undefined) return <>{children}</>;
  return (
    <>
      <button
        type="button"
        className={`score-link ${className ?? ""}`}
        data-tip={played === false ? "Match preview: kick-off, venue, form, earlier meetings and who is missing" : "Match details: goals, cards, team stats, line-ups and ratings"}
        onClick={(e) => {
          e.stopPropagation();
          setOpen(true);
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
