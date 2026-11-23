import { useState } from "react";
import { koText, niceDate, scoreText } from "../../api";
import type { FixtureRow, Id } from "../../types";
import { ClubLink, CompetitionLink } from "../../ui/GameNav";
import MatchDetailsDialog from "./MatchDetails";

/** A fixture's score (or "v") that opens the match details. */
export function ScoreLink({ f, onOpen }: { f: FixtureRow; onOpen: (id: number) => void }) {
  const played = f.home_goals !== null;
  return (
    <button
      type="button"
      className="score-link"
      data-tip={played ? "Match details: goals, cards, team stats, line-ups and ratings" : "Match preview: kick-off, venue, form, earlier meetings and who is missing"}
      onClick={(e) => {
        e.stopPropagation();
        onOpen(f.id);
      }}
    >
      {scoreText(f)}
    </button>
  );
}

/** A plain fixture list; when `clubId` is given, rows are coloured by result for that club. */
export default function FixtureList({ rows, clubId, showCompetition = true }: { rows: FixtureRow[]; clubId?: Id; showCompetition?: boolean }) {
  const [open, setOpen] = useState<number | null>(null);
  if (rows.length === 0) return <p className="muted">No fixtures.</p>;
  return (
    <>
    {open !== null && <MatchDetailsDialog fixture={open} onClose={() => setOpen(null)} />}
    <div className="table-scroll">
    <table className="fixtures">
      <thead>
        <tr>
          <th>Date</th>
          {showCompetition && <th>Competition</th>}
          <th>Round</th>
          <th className="num">Home</th>
          <th className="score">Score</th>
          <th>Away</th>
          <th className="num">Crowd</th>
        </tr>
      </thead>
      <tbody>
        {rows.map((f) => {
          let res = "";
          if (clubId !== undefined && f.home_goals !== null && f.away_goals !== null) {
            const us = f.home_id === clubId ? f.home_goals : f.away_goals;
            const them = f.home_id === clubId ? f.away_goals : f.home_goals;
            let outcome = us > them ? "w" : us < them ? "l" : "d";
            if (f.aggregate) {
              // A second leg is won or lost on aggregate.
              const [ah, aa] = f.aggregate;
              const aus = f.home_id === clubId ? ah : aa;
              const athem = f.home_id === clubId ? aa : ah;
              if (aus !== athem) outcome = aus > athem ? "w" : "l";
            }
            if (f.penalties) {
              const [ph, pa] = f.penalties;
              const won = f.home_id === clubId ? ph > pa : pa > ph;
              outcome = won ? "w" : "l";
            }
            res = `res-${outcome}`;
          }
          return (
            <tr key={f.id} className={res}>
              <td className="muted">
                {niceDate(f.date, false)}
                {f.home_goals === null && koText(f) && (
                  <small className="muted" data-tip={f.kickoff_set ? "Kick-off confirmed" : "Kick-off still to be confirmed: the broadcasters pick their matches about five weeks ahead"}>
                    {" "}
                    · {koText(f)}
                  </small>
                )}
              </td>
              {showCompetition && (
                <td className="muted">
                  <CompetitionLink id={f.competition_id} name={f.competition} />
                </td>
              )}
              <td className="muted">{f.round_name}</td>
              <td className={`num ${f.home_id === clubId ? "strong" : ""}`}>
                <ClubLink id={f.home_id} name={f.home} />
              </td>
              <td className="score">
                <ScoreLink f={f} onOpen={setOpen} />
                {f.aggregate && <small className="muted agg">agg {f.aggregate[0]}–{f.aggregate[1]}</small>}
              </td>
              <td className={f.away_id === clubId ? "strong" : ""}>
                <ClubLink id={f.away_id} name={f.away} />
                {f.neutral && <small className="muted"> at {f.venue}</small>}
              </td>
              <td className="num muted">
                {f.attendance != null
                  ? `${f.attendance.toLocaleString()}${f.away_attendance ? ` (${f.away_attendance.toLocaleString()} away)` : ""}`
                  : ""}
              </td>
            </tr>
          );
        })}
      </tbody>
    </table>
    </div>
    </>
  );
}
