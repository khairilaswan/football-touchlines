import { niceDate } from "../../api";
import type { FixtureRow, Id } from "../../types";
import { MatchLink } from "../../ui/MatchLink";

/** Whole days from one ISO date to another. */
export function daysBetween(from: string, to: string): number {
  const ms = (iso: string) => {
    const [y, m, d] = iso.split("-").map(Number);
    return Date.UTC(y, m - 1, d);
  };
  return Math.round((ms(to) - ms(from)) / 86_400_000);
}

export function whenWord(days: number): string {
  if (days <= 0) return "Today";
  if (days === 1) return "Tomorrow";
  return `In ${days}d`;
}

/** League, cup, play-off or friendly: what kind of game is next. */
export function matchType(f: FixtureRow): string {
  if (f.kind === "friendly") return "Friendly";
  const round = f.kind === "league" ? "" : f.round_name ? ` · ${f.round_name}` : "";
  return `${f.competition}${round}`;
}

/**
 * The top bar's next match: what kind of game it is (friendly, league or
 * cup), the opponent and a crisp countdown pill. Click it for the preview.
 */
export default function NextMatch({ f, clubId, today }: { f: FixtureRow; clubId: Id; today: string }) {
  const home = f.home_id === clubId;
  const opp = home ? f.away : f.home;
  const ha = home ? "H" : f.neutral ? "N" : "A";
  const days = daysBetween(today, f.date);
  const urgent = days <= 1;
  return (
    <small className={`next next-match nm-${f.kind}`}>
      <MatchLink fixture={f.id} played={false} className="nm-link">
        <span className="nm-type">{matchType(f)}</span>
        <span className="nm-sep">·</span>
        <span className="nm-opp">
          {opp} ({ha})
        </span>
        <span className={`nm-pill ${urgent ? "urgent" : ""}`} title={niceDate(f.date, false)}>
          {whenWord(days)}
        </span>
      </MatchLink>
    </small>
  );
}
