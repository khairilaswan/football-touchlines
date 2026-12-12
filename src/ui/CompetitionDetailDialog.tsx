import { useEffect, useState } from "react";
import { api, niceDate } from "../api";
import type { CompetitionDetail, FixtureRow, Id, LeagueStats } from "../types";
import Modal from "./Modal";
import Tabs from "./Tabs";
import { ClubLink } from "./GameNav";
import { MatchLink } from "./MatchLink";
import { NationLink } from "../intl/NationLink";
import Flag from "../intl/Flag";
import EuroBadge from "./EuroBadge";
import { useFollows } from "./FollowStore";
import CompetitionStatsPanel from "./CompetitionStatsPanel";
import { usePrefs } from "./prefs";
import { V4CompetitionBroadcastHeader } from "./V4EntityHeaders";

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
              {shown.slice(0, 120).map((f) => {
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
 * Rule #14: Universal Competition Details modal for domestic leagues, domestic
 * cups, European leagues (Supereuro, Premieuro, Segundoeuro), and international
 * tournaments (Globe Cup, Euro Crown, Euro Nations Series).
 */
export default function CompetitionDetailDialog({
  competitionId,
  intlKey,
  clubId,
  onClose,
  onOpenFullPage,
}: {
  competitionId: Id | null;
  intlKey: string | null;
  clubId: Id;
  onClose: () => void;
  onOpenFullPage?: () => void;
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
        setTab("table");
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
  const followId = competitionId ?? (intlKey ? Array.from(intlKey).reduce((acc, ch) => acc * 31 + ch.charCodeAt(0), 7) : null);

  return (
    <Modal onClose={onClose} size="profile" expandable={!onOpenFullPage} className={isV4 ? "v4-entity-modal" : undefined}>
      {error ? (
        <p className="error">{error}</p>
      ) : !data ? (
        <p className="muted">Loading competition details…</p>
      ) : (
        <>
          {isV4 ? (
            <V4CompetitionBroadcastHeader
              detail={data}
              leagueStats={leagueStats}
              compact
              modalBleed
              actions={
                <>
                  {onOpenFullPage && (
                    <button type="button" className="secondary small" onClick={onOpenFullPage}>
                      Open full page ↗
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
          ) : (
            <header className="page-head spread">
              <div className="row tight">
                {data.cup && data.cup.level > 0 && <EuroBadge level={data.cup.level} size={40} />}
                {data.nation && data.nation !== "EUR" && data.nation !== "INT" && <Flag code={data.nation} size={28} />}
                <div>
                  <h2>{data.title}</h2>
                  <p className="muted small">{data.subtitle}</p>
                </div>
              </div>
              <div className="row tight">
                {onOpenFullPage && (
                  <button type="button" className="secondary small" onClick={onOpenFullPage}>
                    Open full page ↗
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
              </div>
            </header>
          )}

          <Tabs
            tabs={[
              ["table", data.table ? "Table" : data.intl_groups.length > 0 ? "Groups & Tables" : data.cup?.league?.length ? "League Phase" : "Bracket & Rounds"],
              ["fixtures", "Fixtures & Results", allFixtures.length],
              ["stats", "Player Stats"],
              ["rules", "Rules & Winners"],
            ]}
            value={tab}
            onChange={(t) => setTab(t as TabKey)}
            small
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

              {data.cup && data.cup.groups.length > 0 && (
                <div className="groups">
                  {data.cup.groups.map((g) => (
                    <section key={g.name}>
                      <h3>{g.name}</h3>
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
                              <th className="num">GD</th>
                              <th className="num">Pts</th>
                            </tr>
                          </thead>
                          <tbody>
                            {g.rows.map((r) => (
                              <tr key={r.club_id} className={r.club_id === clubId ? "me" : ""}>
                                <td className="num">{r.position}</td>
                                <td>
                                  <ClubLink id={r.club_id} name={r.club} />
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

              {data.cup && data.cup.rounds.length > 0 && (
                <section>
                  <h3>Rounds</h3>
                  {data.cup.rounds.slice().reverse().map((rd) => (
                    <div key={rd.name} style={{ marginBottom: 12 }}>
                      <h4 className="muted small">
                        {rd.name} · {niceDate(rd.date)}
                      </h4>
                      <FixturesTable rows={rd.fixtures} intl={false} />
                    </div>
                  ))}
                </section>
              )}

              {data.intl_groups.length > 0 && (
                <div className="groups">
                  {data.intl_groups.map((g) => (
                    <section key={g.name}>
                      <h3>{g.name}</h3>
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

              {!data.table && (!data.cup || (data.cup.league.length === 0 && data.cup.groups.length === 0 && data.cup.rounds.length === 0)) && data.intl_groups.length === 0 && (
                <FixturesTable rows={allFixtures} intl={intl} />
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
            <div className="comp-rules-grid">
              <section className="card">
                <h3>Competition Details & Rules</h3>
                <dl className="kv">
                  {data.rules.map(([k, v]) => (
                    <div key={k}>
                      <dt>{k}</dt>
                      <dd>{v}</dd>
                    </div>
                  ))}
                </dl>
              </section>
              <section className="card">
                <h3>Past Winners</h3>
                {data.past_winners.length === 0 ? (
                  <p className="muted small">No completed editions recorded yet.</p>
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
                        <tr key={i}>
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
        </>
      )}
    </Modal>
  );
}
