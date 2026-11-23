import { useEffect, useState } from "react";
import { api, money } from "../api";
import type { ClubRow, CompetitionRow, Id } from "../types";
import Crest from "../components/Crest";

export default function CompetitionView({
  competition,
  onClub,
}: {
  competition: CompetitionRow;
  onClub: (id: Id) => void;
}) {
  const [clubs, setClubs] = useState<ClubRow[] | null>(null);

  useEffect(() => {
    setClubs(null);
    if (competition.kind === "league") api.leagueClubs(competition.id).then(setClubs);
  }, [competition]);

  return (
    <>
      <header className="page-head">
        <div>
          <h1>{competition.name}</h1>
          <p className="muted">{competition.format}</p>
        </div>
      </header>
      {competition.kind !== "league" ? (
        <section className="card">
          <p>{competition.clubs} clubs are eligible. Draws and fixtures arrive with the season calendar in phase 1.</p>
        </section>
      ) : !clubs ? (
        <p className="muted">Loading clubs…</p>
      ) : (
        <table>
          <thead>
            <tr>
              <th />
              <th>Club</th>
              <th>Region</th>
              <th>Stadium</th>
              <th className="num">Capacity</th>
              <th className="num">Reputation</th>
              <th className="num">Squad rating</th>
              <th className="num">Squad value</th>
            </tr>
          </thead>
          <tbody>
            {clubs.map((c) => (
              <tr key={c.id} className="clickable" onClick={() => onClub(c.id)}>
                <td>
                  <Crest seed={c.crest} primary={c.colours[0]} secondary={c.colours[1]} code={c.code} size={22} />
                </td>
                <td>
                  <strong>{c.name}</strong> <span className="code">{c.code}</span>
                </td>
                <td className="muted">{c.region}</td>
                <td>{c.stadium}</td>
                <td className="num">{c.capacity.toLocaleString()}</td>
                <td className="num">{c.reputation}</td>
                <td className="num">{c.average_ability}</td>
                <td className="num">{money(c.squad_value)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </>
  );
}
