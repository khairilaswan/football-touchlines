import type { Id, TableView } from "../../types";
import { ClubLink } from "../../ui/GameNav";

export default function LeagueTable({ table, highlight, compact = false }: { table: TableView; highlight?: Id; compact?: boolean }) {
  return (
    <table className="league">
      <thead>
        <tr>
          <th className="num">#</th>
          <th>Club</th>
          <th className="num">P</th>
          {!compact && (
            <>
              <th className="num">W</th>
              <th className="num">D</th>
              <th className="num">L</th>
              <th className="num">F</th>
              <th className="num">A</th>
            </>
          )}
          <th className="num">GD</th>
          <th className="num">Pts</th>
          {!compact && <th>Form</th>}
        </tr>
      </thead>
      <tbody>
        {table.rows.map((r) => (
          <tr key={r.club_id} className={`${r.zone ? `zone-${r.zone}` : ""} ${r.club_id === highlight ? "me" : ""}`}>
            <td className="num">{r.position}</td>
            <td>
              <ClubLink id={r.club_id} name={r.club} />
            </td>
            <td className="num">{r.played}</td>
            {!compact && (
              <>
                <td className="num">{r.won}</td>
                <td className="num">{r.drawn}</td>
                <td className="num">{r.lost}</td>
                <td className="num">{r.goals_for}</td>
                <td className="num">{r.goals_against}</td>
              </>
            )}
            <td className="num">{r.goal_difference > 0 ? `+${r.goal_difference}` : r.goal_difference}</td>
            <td className="num strong">{r.points}</td>
            {!compact && (
              <td className="form">
                {r.form.split("").map((c, i) => (
                  <span key={i} className={`f-${c}`}>{c}</span>
                ))}
              </td>
            )}
          </tr>
        ))}
      </tbody>
    </table>
  );
}
