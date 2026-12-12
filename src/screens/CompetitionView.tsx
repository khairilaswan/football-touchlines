import { useEffect, useMemo, useState } from "react";
import { api, money } from "../api";
import type { ClubRow, CompetitionDetail, CompetitionRow, Id } from "../types";
import Crest from "../components/Crest";
import { usePrefs } from "../ui/prefs";
import { V4CompetitionBroadcastHeader } from "../ui/V4EntityHeaders";

export default function CompetitionView({
  competition,
  onClub,
}: {
  competition: CompetitionRow;
  onClub: (id: Id) => void;
}) {
  const [prefs] = usePrefs();
  const isV4 = prefs.uiVersion === "v4";
  const [clubs, setClubs] = useState<ClubRow[] | null>(null);

  useEffect(() => {
    setClubs(null);
    if (competition.kind === "league") api.leagueClubs(competition.id).then(setClubs);
  }, [competition]);

  const v4CompDetail = useMemo<CompetitionDetail | null>(() => {
    if (!isV4) return null;
    const sorted = clubs
      ? [...clubs].sort((a, b) => b.average_ability - a.average_ability || b.reputation - a.reputation)
      : [];
    const avgRep =
      sorted.length > 0
        ? Math.round((sorted.reduce((s, c) => s + c.reputation, 0) / sorted.length) * 2)
        : null;
    return {
      title: competition.name,
      subtitle: `${competition.tier ? `Tier ${competition.tier} · ` : ""}${competition.format}`,
      kind: competition.kind === "cup" ? "cup" : competition.kind === "international" ? "international" : "league",
      nation: competition.nation,
      nation_name: competition.nation_name,
      intl_key: null,
      competition_id: competition.id,
      rules: [
        ...(competition.tier ? [["Tier", String(competition.tier)] as [string, string]] : []),
        ...(avgRep ? [["Reputation", String(avgRep)] as [string, string]] : []),
      ],
      table:
        sorted.length > 0
          ? {
              competition_id: competition.id,
              name: competition.name,
              rows: sorted.map((c, idx) => ({
                position: idx + 1,
                club_id: c.id,
                club: c.name,
                played: 0,
                won: 0,
                drawn: 0,
                lost: 0,
                goals_for: 0,
                goals_against: 0,
                goal_difference: 0,
                points: 0,
                form: "",
                zone: "",
              })),
            }
          : null,
      cup: null,
      fixtures: [],
      intl_groups: [],
      intl_fixtures: [],
      top_scorers: [],
      top_assists: [],
      top_rated: [],
      past_winners: [],
    };
  }, [isV4, competition, clubs]);

  return (
    <>
      {isV4 && v4CompDetail ? (
        <div className="beh-page-wrap">
          <V4CompetitionBroadcastHeader detail={v4CompDetail} />
        </div>
      ) : (
        <header className="page-head">
          <div>
            <h1>{competition.name}</h1>
            <p className="muted">{competition.format}</p>
          </div>
        </header>
      )}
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
