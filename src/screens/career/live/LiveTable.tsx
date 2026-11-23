import type { Id, TableRowView, TableView } from "../../../types";
import { ClubLink } from "../../../ui/GameNav";

/** A result that is still being played, as it stands. */
export interface LiveResult {
  home: Id;
  away: Id;
  hg: number;
  ag: number;
}

/** The league table as it would be if every match today ended now. */
export function liveTable(base: TableView, results: LiveResult[]): { rows: (TableRowView & { move: number; live: boolean })[] } {
  const rows = base.rows.map((r) => ({ ...r }));
  const by = new Map(rows.map((r) => [r.club_id, r]));
  const playing = new Set<Id>();
  for (const m of results) {
    const h = by.get(m.home),
      a = by.get(m.away);
    if (!h || !a) continue;
    playing.add(m.home);
    playing.add(m.away);
    for (const [r, gf, ga] of [
      [h, m.hg, m.ag],
      [a, m.ag, m.hg],
    ] as const) {
      r.played += 1;
      r.goals_for += gf;
      r.goals_against += ga;
      r.goal_difference += gf - ga;
      if (gf > ga) {
        r.won += 1;
        r.points += 3;
      } else if (gf === ga) {
        r.drawn += 1;
        r.points += 1;
      } else r.lost += 1;
    }
  }
  const before = new Map(base.rows.map((r) => [r.club_id, r.position]));
  rows.sort((x, y) => y.points - x.points || y.goal_difference - x.goal_difference || y.goals_for - x.goals_for || x.club.localeCompare(y.club));
  return {
    rows: rows.map((r, i) => ({
      ...r,
      position: i + 1,
      // Zones belong to the places, not the clubs.
      zone: base.rows[i]?.zone ?? "",
      move: (before.get(r.club_id) ?? i + 1) - (i + 1),
      live: playing.has(r.club_id),
    })),
  };
}

export default function LiveTableView({ base, results, highlight, around }: { base: TableView; results: LiveResult[]; highlight: Id; around?: number }) {
  const all = liveTable(base, results).rows;
  // Around you: a few places either side of your club.
  const at = all.findIndex((r) => r.club_id === highlight);
  const rows = around !== undefined && at >= 0 ? all.slice(Math.max(0, Math.min(at - around, all.length - 2 * around - 1)), Math.max(0, Math.min(at - around, all.length - 2 * around - 1)) + 2 * around + 1) : all;
  return (
    <table className="league live-table">
      <thead>
        <tr>
          <th className="num">#</th>
          <th></th>
          <th>Club</th>
          <th className="num">P</th>
          <th className="num">GD</th>
          <th className="num">Pts</th>
        </tr>
      </thead>
      <tbody>
        {rows.map((r) => (
          <tr key={r.club_id} className={`${r.zone ? `zone-${r.zone}` : ""} ${r.club_id === highlight ? "me" : ""}`}>
            <td className="num">{r.position}</td>
            <td className={`move ${r.move > 0 ? "up" : r.move < 0 ? "down" : ""}`} data-tip={r.move ? `${r.move > 0 ? "Up" : "Down"} ${Math.abs(r.move)} as it stands` : undefined}>
              {r.move > 0 ? "▲" : r.move < 0 ? "▼" : ""}
            </td>
            <td>
              <ClubLink id={r.club_id} name={r.club} />
              {r.live && <span className="live-dot" data-tip="Playing now" />}
            </td>
            <td className="num">{r.played}</td>
            <td className="num">{r.goal_difference > 0 ? `+${r.goal_difference}` : r.goal_difference}</td>
            <td className="num strong">{r.points}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}
