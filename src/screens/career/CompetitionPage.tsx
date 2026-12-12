import { useEffect, useState } from "react";
import { api, niceDate } from "../../api";
import type { CompetitionDetail, FixtureRow, Id, LeagueStats } from "../../types";
import Tabs from "../../ui/Tabs";
import { ClubLink } from "../../ui/GameNav";
import { MatchLink } from "../../ui/MatchLink";
import { NationLink } from "../../intl/NationLink";
import Flag from "../../intl/Flag";
import EuroBadge from "../../ui/EuroBadge";
import { useFollows } from "../../ui/FollowStore";
import CompetitionStatsPanel from "../../ui/CompetitionStatsPanel";
import { usePrefs } from "../../ui/prefs";
import { V4CompetitionBroadcastHeader } from "../../ui/V4EntityHeaders";

type TabKey = "table" | "fixtures" | "stats" | "rules";

function FixturesTable({ rows, intl }: { rows: FixtureRow[]; intl: boolean }) {
  const [filter, setFilter] = useState<"all" | "played" | "upcoming">("all");
  const shown = rows.filter((f) => (filter === "played" ? f.home_goals !== null : filter === "upcoming" ? f.home_goals === null : true));
  return (
    <div>
      <div className="row tight" style={{ marginBottom: 8 }}>
        {(["all", "upcoming", "played"] as const).map((k) => (
          <button key={k} type="button" className={`chip small ${filter === k ? "active" : ""}`} onClick={() => setFilter(k)}>
            {k === "all" ? `All (${rows.length})` : k === "upcoming" ? "Upcoming" : "Results"}
          </button>
        ))}
      </div>
      {shown.length === 0 ? (
        <p className="muted">No fixtures to display.</p>
      ) : (
        <div className="table-scroll">
          <table className="league compact">
            <thead>
              <tr>
                <th>Date</th>
                <th>Round</th>
                <th className="num">Home</th>
                <th className="num">Score</th>
                <th>Away</th>
                <th className="num">Crowd</th>
              </tr>
            </thead>
            <tbody>
              {shown.slice(0, 200).map((f) => {
                const played = f.home_goals !== null;
                const scoreText = played
                  ? `${f.home_goals}–${f.away_goals}${f.penalties ? ` (${f.penalties[0]}–${f.penalties[1]} p)` : f.extra_time ? " aet" : ""}`
                  : "v";
                return (
                  <tr key={f.id}>
                    <td className="muted small">{niceDate(f.date)}</td>
                    <td className="muted small">{f.round_name}</td>
                    <td className="num">
                      {intl ? <NationLink code={f.home_kit.code} name={f.home} /> : <ClubLink id={f.home_id} name={f.home} />}
                    </td>
                    <td className="num strong">
                      <MatchLink fixture={f.id} played={played} intl={intl}>
                        {scoreText}
                      </MatchLink>
                    </td>
                    <td>
                      {intl ? <NationLink code={f.away_kit.code} name={f.away} /> : <ClubLink id={f.away_id} name={f.away} />}
                    </td>
                    <td className="num muted small">
                      {f.attendance
                        ? `${f.attendance.toLocaleString()}${f.away_attendance ? ` (${f.away_attendance.toLocaleString()} away)` : ""}`
                        : ""}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}

/**
 * Full dedicated page for any competition: domestic leagues & cups, Supereuro /
 * Premieuro / Segundoeuro / Supereuro Cup, World Club Championship, Club
 * Friendlies, Globe Cup, Euro Crown, Euro Nations Series, etc.
 */
export default function CompetitionPage({
  competitionId,
  intlKey,
  clubId,
  onBack,
}: {
  competitionId: Id | null;
  intlKey: string | null;
  clubId: Id;
  onBack?: () => void;
}) {
  const [prefs] = usePrefs();
  const isV4 = prefs.uiVersion === "v4";
  const [data, setData] = useState<CompetitionDetail | null>(null);
  const [leagueStats, setLeagueStats] = useState<LeagueStats | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [tab, setTab] = useState<TabKey>("table");
  const follows = useFollows();

  useEffect(() => {
    setData(null);
    setLeagueStats(null);
    setError(null);
    api
      .competitionDetail(competitionId, intlKey)
      .then((d) => {
        setData(d);
        setTab(d.table || d.intl_groups.length > 0 || d.cup ? "table" : "fixtures");
      })
      .catch((e) => setError(String(e)));
    if (isV4 && competitionId !== null) {
      api
        .leagueStats(competitionId)
        .then(setLeagueStats)
        .catch(() => setLeagueStats(null));
    }
  }, [competitionId, intlKey, isV4]);

  const intl = data?.kind === "international";
  const allFixtures = intl ? (data?.intl_fixtures ?? []) : (data?.fixtures ?? []);
  const followId =
    competitionId ?? (intlKey ? Array.from(intlKey).reduce((acc, ch) => acc * 31 + ch.charCodeAt(0), 7) : null);

  if (error) {
    return (
      <div className="stack">
        {onBack && (
          <div>
            <button type="button" className="secondary small" onClick={onBack}>
              ← Back to Competitions
            </button>
          </div>
        )}
        <p className="error">{error}</p>
      </div>
    );
  }

  if (!data) {
    return (
      <div className="stack">
        {onBack && (
          <div>
            <button type="button" className="secondary small" onClick={onBack}>
              ← Back to Competitions
            </button>
          </div>
        )}
        <p className="muted">Loading competition page…</p>
      </div>
    );
  }

  return (
    <div className="stack comp-full-page">
      {isV4 ? (
        <div className="beh-page-wrap">
          <V4CompetitionBroadcastHeader
            detail={data}
            leagueStats={leagueStats}
            actions={
              <>
                {onBack && (
                  <button type="button" className="secondary small" onClick={onBack}>
                    ← Competitions
                  </button>
                )}
                {followId !== null && (
                  <button
                    type="button"
                    className={follows.has("competition", followId) ? "small" : "secondary small"}
                    onClick={() => follows.toggle("competition", followId, data.title)}
                  >
                    {follows.has("competition", followId) ? "★ Following" : "☆ Follow"}
                  </button>
                )}
              </>
            }
          />
        </div>
      ) : (
        <header className="page-head spread">
          <div className="row tight">
            {onBack && (
              <button type="button" className="secondary small" onClick={onBack}>
                ← Competitions
              </button>
            )}
            {data.cup && data.cup.level > 0 && <EuroBadge level={data.cup.level} size={42} />}
            {data.nation && data.nation !== "EUR" && data.nation !== "INT" && <Flag code={data.nation} size={28} />}
            <div>
              <h1>{data.title}</h1>
              <p className="muted small">{data.subtitle}</p>
            </div>
          </div>
          {followId !== null && (
            <button
              type="button"
              className={follows.has("competition", followId) ? "small" : "secondary small"}
              onClick={() => follows.toggle("competition", followId, data.title)}
            >
              {follows.has("competition", followId) ? "★ Following" : "☆ Follow"}
            </button>
          )}
        </header>
      )}

      <Tabs
        tabs={[
          [
            "table",
            data.table
              ? "Table & Standings"
              : data.intl_groups.length > 0
                ? "Groups & Tables"
                : data.cup?.league?.length
                  ? "League Phase & Knockouts"
                  : "Overview & Rounds",
          ],
          ["fixtures", "Fixtures & Results", allFixtures.length],
          ["stats", "Player Stats"],
          ["rules", "Rules & Winners"],
        ]}
        value={tab}
        onChange={(t) => setTab(t as TabKey)}
      />

      {tab === "table" && (
        <div className="comp-detail-body">
          {data.table && (
            <div className="table-scroll">
              <table className="league">
                <thead>
                  <tr>
                    <th className="num">#</th>
                    <th>Club</th>
                    <th className="num">P</th>
                    <th className="num">W</th>
                    <th className="num">D</th>
                    <th className="num">L</th>
                    <th className="num">GF</th>
                    <th className="num">GA</th>
                    <th className="num">GD</th>
                    <th className="num">Pts</th>
                  </tr>
                </thead>
                <tbody>
                  {data.table.rows.map((r) => (
                    <tr key={r.club_id} className={`${r.zone ? `zone-${r.zone}` : ""} ${r.club_id === clubId ? "me" : ""}`}>
                      <td className="num">{r.position}</td>
                      <td>
                        <ClubLink id={r.club_id} name={r.club} />
                      </td>
                      <td className="num">{r.played}</td>
                      <td className="num">{r.won}</td>
                      <td className="num">{r.drawn}</td>
                      <td className="num">{r.lost}</td>
                      <td className="num">{r.goals_for}</td>
                      <td className="num">{r.goals_against}</td>
                      <td className="num">{r.goal_difference > 0 ? `+${r.goal_difference}` : r.goal_difference}</td>
                      <td className="num strong">{r.points}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}

          {data.cup && data.cup.league.length > 0 && (
            <section>
              <h3>League Phase (36 clubs)</h3>
              <div className="table-scroll">
                <table className="league compact">
                  <thead>
                    <tr>
                      <th className="num">#</th>
                      <th>Club</th>
                      <th className="num">P</th>
                      <th className="num">W</th>
                      <th className="num">D</th>
                      <th className="num">L</th>
                      <th className="num">GF</th>
                      <th className="num">GA</th>
                      <th className="num">GD</th>
                      <th className="num">Pts</th>
                    </tr>
                  </thead>
                  <tbody>
                    {data.cup.league.map((r) => (
                      <tr key={r.club_id} className={`${r.zone ? `zone-${r.zone}` : ""} ${r.club_id === clubId ? "me" : ""}`}>
                        <td className="num">{r.position}</td>
                        <td>
                          <ClubLink id={r.club_id} name={r.club} />
                        </td>
                        <td className="num">{r.played}</td>
                        <td className="num">{r.won}</td>
                        <td className="num">{r.drawn}</td>
                        <td className="num">{r.lost}</td>
                        <td className="num">{r.goals_for}</td>
                        <td className="num">{r.goals_against}</td>
                        <td className="num">{r.goal_difference > 0 ? `+${r.goal_difference}` : r.goal_difference}</td>
                        <td className="num strong">{r.points}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </section>
          )}

          {data.cup && data.cup.rounds.length > 0 && (
            <section className="stack">
              <h3>Knockout Rounds</h3>
              {data.cup.rounds.map((rd, idx) => (
                <div key={`${rd.name}-${idx}`} className="card">
                  <h4>
                    {rd.name} <span className="muted small">· {niceDate(rd.date)}</span>
                  </h4>
                  <FixturesTable rows={rd.fixtures} intl={false} />
                </div>
              ))}
            </section>
          )}

          {data.intl_groups.length > 0 && (
            <div className="comp-stats-grid">
              {data.intl_groups.map((g, idx) => (
                <section key={`${g.name}-${idx}`} className="comp-stat-card">
                  <h4>{g.name}</h4>
                  <div className="table-scroll">
                    <table className="league compact">
                      <thead>
                        <tr>
                          <th className="num">#</th>
                          <th>Nation</th>
                          <th className="num">P</th>
                          <th className="num">W</th>
                          <th className="num">D</th>
                          <th className="num">L</th>
                          <th className="num">GD</th>
                          <th className="num">Pts</th>
                        </tr>
                      </thead>
                      <tbody>
                        {g.rows.map((r) => (
                          <tr key={r.code}>
                            <td className="num">{r.position}</td>
                            <td>
                              <NationLink code={r.code} name={r.name} />
                            </td>
                            <td className="num">{r.played}</td>
                            <td className="num">{r.won}</td>
                            <td className="num">{r.drawn}</td>
                            <td className="num">{r.lost}</td>
                            <td className="num">{r.goal_difference > 0 ? `+${r.goal_difference}` : r.goal_difference}</td>
                            <td className="num strong">{r.points}</td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                </section>
              ))}
            </div>
          )}

          {!data.table && (!data.cup || (data.cup.league.length === 0 && data.cup.rounds.length === 0)) && data.intl_groups.length === 0 && (
            <div className="card">
              <p className="muted">This competition has no group or league standings yet — check the Fixtures & Results tab.</p>
            </div>
          )}
        </div>
      )}

      {tab === "fixtures" && <FixturesTable rows={allFixtures} intl={intl} />}

      {tab === "stats" && (
        <CompetitionStatsPanel
          scorers={data.top_scorers}
          assists={data.top_assists}
          rated={data.top_rated}
          clubId={clubId}
        />
      )}

      {tab === "rules" && (
        <div className="stack">
          <div className="comp-rules-grid">
            {data.rules.map(([k, v], idx) => (
              <div key={`${k}-${idx}`} className="card">
                <small className="muted">{k}</small>
                <div>
                  <strong>{v}</strong>
                </div>
              </div>
            ))}
          </div>
          <section className="card">
            <h3>Past Winners</h3>
            {data.past_winners.length === 0 ? (
              <p className="muted small">No past winners recorded yet in this career.</p>
            ) : (
              <table className="league compact">
                <thead>
                  <tr>
                    <th>Season</th>
                    <th>Winner</th>
                  </tr>
                </thead>
                <tbody>
                  {data.past_winners.map((w, i) => (
                    <tr key={`${w.season}-${i}`}>
                      <td>{w.season}</td>
                      <td>
                        {w.club_id ? (
                          <ClubLink id={w.club_id} name={w.winner} />
                        ) : w.nation_code ? (
                          <NationLink code={w.nation_code} name={w.winner} />
                        ) : (
                          w.winner
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
          </section>
        </div>
      )}
    </div>
  );
}
