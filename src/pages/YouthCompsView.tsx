import { useEffect, useMemo, useState } from "react";
import Crest from "../components/Crest";
import Flag from "../intl/Flag";
import { ClubLink, PlayerLink } from "../ui/GameNav";
import { pagesApi } from "./api";
import {
  filterYouthFixtures,
  findMyStanding,
  formatScoreline,
  getRecentResults,
  getUniqueRounds,
  getUpcomingFixtures,
  isPlayedFixture,
  type FixtureStatusFilter,
  type YouthCompDetailView,
  type YouthCompsHubView,
  type YouthFixtureView,
  type YouthGroupTableView,
  type YouthIntlEditionView,
  type YouthStatLeaderView,
} from "./youthCompsHelpers";
import "./youthcomps.css";

export type YouthCompsMode = "mine" | "all" | "intl" | "roll";
type CompSubTab = "overview" | "standings" | "fixtures" | "stats" | "knockouts";
type StatsBoardMode = "scorers" | "assists" | "ratings" | "ours";

export interface YouthCompsViewProps {
  refresh?: number;
  mode: YouthCompsMode;
  initialData?: YouthCompsHubView;
}

function ordinal(pos: number): string {
  const m100 = pos % 100;
  if (m100 >= 11 && m100 <= 13) return `${pos}th`;
  switch (pos % 10) {
    case 1:
      return `${pos}st`;
    case 2:
      return `${pos}nd`;
    case 3:
      return `${pos}rd`;
    default:
      return `${pos}th`;
  }
}

function FormDots({ form }: { form: string[] }) {
  if (!form || form.length === 0) {
    return (
      <span className="yc-form yc-form-empty" aria-label="No matches played">
        <i />
        <i />
        <i />
        <i />
        <i />
      </span>
    );
  }
  return (
    <span className="yc-form" title={`Recent form: ${form.slice(-5).join("-")}`} aria-label={`Form ${form.slice(-5).join(" ")}`}>
      {form.slice(-5).map((ch, idx) => {
        const up = ch.toUpperCase();
        const cls = up === "W" ? "is-w" : up === "L" ? "is-l" : "is-d";
        return <i key={idx} className={cls} />;
      })}
    </span>
  );
}

function FixtureRow({ f, compact = false }: { f: YouthFixtureView; compact?: boolean }) {
  const played = isPlayedFixture(f);
  const score = formatScoreline(f);
  return (
    <div className={`yc-fix-row ${f.involves_mine ? "is-mine" : ""} ${compact ? "is-compact" : ""}`}>
      <span className="yc-fix-date">{f.date}</span>
      {!compact && <span className="yc-fix-round">{f.round_label}</span>}
      <span className="yc-fix-side yc-fix-home">
        <ClubLink id={f.home_id} name={f.home_name} />
        <Crest seed={f.home_kit.crest} primary={f.home_kit.primary} secondary={f.home_kit.secondary} code={f.home_kit.code} size={17} />
      </span>
      <span className={`yc-fix-score ${played ? "is-played" : "is-upcoming"}`}>{score}</span>
      <span className="yc-fix-side yc-fix-away">
        <Crest seed={f.away_kit.crest} primary={f.away_kit.primary} secondary={f.away_kit.secondary} code={f.away_kit.code} size={17} />
        <ClubLink id={f.away_id} name={f.away_name} />
      </span>
    </div>
  );
}

function StandingsTable({
  group,
  playoffCutoff,
  compact = false,
}: {
  group: YouthGroupTableView;
  playoffCutoff: number;
  compact?: boolean;
}) {
  return (
    <div className="yc-table-wrap">
      <table className={`yc-table ${compact ? "is-compact" : ""}`}>
        <thead>
          <tr>
            <th className="yc-num yc-col-pos">#</th>
            <th>Team</th>
            <th className="yc-num">P</th>
            {!compact && <th className="yc-num">W</th>}
            {!compact && <th className="yc-num">D</th>}
            {!compact && <th className="yc-num">L</th>}
            {!compact && <th className="yc-num">GF</th>}
            {!compact && <th className="yc-num">GA</th>}
            <th className="yc-num">GD</th>
            <th className="yc-num">Pts</th>
            <th className="yc-col-form">Form</th>
          </tr>
        </thead>
        <tbody>
          {group.rows.map((r) => {
            const isCutoff = playoffCutoff > 0 && r.position === playoffCutoff && r.position < group.rows.length;
            return (
              <tr
                key={r.club_id}
                className={`yc-tr ${r.is_mine ? "is-mine" : ""} ${r.in_playoff ? "is-playoff" : ""} ${isCutoff ? "is-cutoff" : ""}`}
              >
                <td className="yc-num yc-pos-cell">
                  <span className="yc-pos-num">{r.position}</span>
                </td>
                <td className="yc-team-cell">
                  <span className="yc-team-wrap">
                    <Crest seed={r.kit.crest} primary={r.kit.primary} secondary={r.kit.secondary} code={r.kit.code} size={18} />
                    <ClubLink id={r.club_id} name={r.team} />
                  </span>
                </td>
                <td className="yc-num">{r.played}</td>
                {!compact && <td className="yc-num">{r.won}</td>}
                {!compact && <td className="yc-num">{r.drawn}</td>}
                {!compact && <td className="yc-num">{r.lost}</td>}
                {!compact && <td className="yc-num">{r.goals_for}</td>}
                {!compact && <td className="yc-num">{r.goals_against}</td>}
                <td className={`yc-num ${r.gd > 0 ? "tone-pos" : r.gd < 0 ? "tone-neg" : ""}`}>
                  {r.gd > 0 ? `+${r.gd}` : r.gd}
                </td>
                <td className="yc-num yc-pts">{r.points}</td>
                <td className="yc-col-form">
                  <FormDots form={r.form} />
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}

function LeaderMiniList({
  title,
  items,
  metric,
  onMore,
}: {
  title: string;
  items: YouthStatLeaderView[];
  metric: "goals" | "rating";
  onMore: () => void;
}) {
  return (
    <div className="yc-card">
      <div className="yc-card-head">
        <h4>{title}</h4>
        <button type="button" className="yc-link-btn" onClick={onMore}>
          All stats →
        </button>
      </div>
      {items.length === 0 ? (
        <p className="yc-empty">Season statistics will populate once matches are played.</p>
      ) : (
        <ol className="yc-leader-list">
          {items.slice(0, 5).map((p, i) => (
            <li key={`${metric}-${p.player_id}`} className={`yc-leader-row ${p.is_mine ? "is-mine" : ""}`}>
              <span className="yc-leader-rank">{i + 1}</span>
              <span className="yc-leader-main">
                <PlayerLink id={p.player_id} name={p.player_name} />
                <span className="yc-leader-sub">
                  {p.position} · <ClubLink id={p.club_id} name={p.club_name} />
                </span>
              </span>
              <strong className="yc-leader-val">
                {metric === "goals" ? p.goals : p.avg_rating !== null ? p.avg_rating.toFixed(2) : "—"}
              </strong>
            </li>
          ))}
        </ol>
      )}
    </div>
  );
}

function CompWorkspace({
  comp,
  data,
}: {
  comp: YouthCompDetailView;
  data: YouthCompsHubView;
}) {
  const [subTab, setSubTab] = useState<CompSubTab>("overview");
  const [groupIdx, setGroupIdx] = useState(0);
  const [myClubOnly, setMyClubOnly] = useState(false);
  const [roundFilter, setRoundFilter] = useState("");
  const [statusFilter, setStatusFilter] = useState<FixtureStatusFilter>("all");
  const [statsMode, setStatsMode] = useState<StatsBoardMode>("scorers");

  // Reset local filters when switching competition
  useEffect(() => {
    const mineGroup = comp.groups.findIndex((g) => g.rows.some((r) => r.is_mine));
    setGroupIdx(mineGroup >= 0 ? mineGroup : 0);
    setRoundFilter("");
    setStatusFilter("all");
    setMyClubOnly(false);
  }, [comp.id, comp.groups]);

  const myStanding = useMemo(() => findMyStanding(comp), [comp]);
  const activeGroup = comp.groups[groupIdx] ?? comp.groups[0] ?? null;
  const upcoming = useMemo(() => getUpcomingFixtures(comp.fixtures, comp.is_mine, 5), [comp.fixtures, comp.is_mine]);
  const recent = useMemo(() => getRecentResults(comp.fixtures, comp.is_mine, 5), [comp.fixtures, comp.is_mine]);
  const rounds = useMemo(() => getUniqueRounds(comp.fixtures), [comp.fixtures]);
  const filteredFixtures = useMemo(
    () => filterYouthFixtures(comp.fixtures, { myClubOnly, roundLabel: roundFilter, status: statusFilter }),
    [comp.fixtures, myClubOnly, roundFilter, statusFilter],
  );
  const compHonours = useMemo(() => data.club_honours.filter((h) => h.comp_id === comp.id), [data.club_honours, comp.id]);
  const ourPlayersInComp = useMemo(
    () => data.our_players.filter((p) => p.comp_id === comp.id),
    [data.our_players, comp.id],
  );

  // Pick rows for Overview standings: show top 12 or window around user's club if table is huge
  const overviewGroup: YouthGroupTableView | null = useMemo(() => {
    if (!activeGroup) return null;
    if (activeGroup.rows.length <= 14) return activeGroup;
    const myIdx = activeGroup.rows.findIndex((r) => r.is_mine);
    if (myIdx < 0 || myIdx < 12) {
      return { name: activeGroup.name, rows: activeGroup.rows.slice(0, 12) };
    }
    const top = activeGroup.rows.slice(0, 6);
    const around = activeGroup.rows.slice(Math.max(6, myIdx - 2), myIdx + 4);
    return { name: activeGroup.name, rows: [...top, ...around] };
  }, [activeGroup]);

  const statLeaders: YouthStatLeaderView[] =
    statsMode === "scorers"
      ? comp.top_scorers
      : statsMode === "assists"
        ? comp.top_assists
        : comp.top_ratings;

  return (
    <div className="yc-workspace">
      <header className="yc-comp-header">
        <div className="yc-comp-identity">
          <span className="yc-comp-flag">
            <Flag code={comp.nation} size={22} title={comp.nation_name} />
          </span>
          <div className="yc-comp-titles">
            <div className="yc-comp-title-row">
              <h3>{comp.name}</h3>
              <span className="yc-age-tag">{comp.age}</span>
            </div>
            <p className="yc-comp-meta">
              <span>{comp.nation_name}</span>
              <span aria-hidden="true">·</span>
              <span>{comp.format_text}</span>
              <span aria-hidden="true">·</span>
              <span className="yc-stage-text">{comp.stage_label}</span>
            </p>
          </div>
        </div>
        <div className="yc-comp-kpis">
          {myStanding ? (
            <>
              <div className="yc-kpi">
                <span className="yc-kpi-label">{data.my_club_name}</span>
                <strong className="yc-kpi-val">
                  {ordinal(myStanding.position)} · {myStanding.points} pts
                </strong>
                <span className={`yc-kpi-sub ${myStanding.in_playoff ? "tone-pos" : ""}`}>
                  {myStanding.played === 0
                    ? "Season yet to start"
                    : myStanding.in_playoff
                      ? "In play-off spot"
                      : `${myStanding.won}W ${myStanding.drawn}D ${myStanding.lost}L`}
                </span>
              </div>
            </>
          ) : (
            <div className="yc-kpi">
              <span className="yc-kpi-label">Season {data.season}/{String(data.season + 1).slice(-2)}</span>
              <strong className="yc-kpi-val">{comp.winner_name ?? comp.stage_label}</strong>
              <span className="yc-kpi-sub">
                {comp.groups.reduce((sum, g) => sum + g.rows.length, 0)} youth sides
              </span>
            </div>
          )}
        </div>
      </header>

      <nav className="yc-subtabs" aria-label={`${comp.name} sections`}>
        {(
          [
            ["overview", "Overview"],
            ["standings", "Standings"],
            ["fixtures", "Fixtures & Results"],
            ["stats", "Stats & Leaders"],
            ["knockouts", "Knockouts & History"],
          ] as [CompSubTab, string][]
        ).map(([key, label]) => (
          <button
            key={key}
            type="button"
            className={`yc-subtab ${subTab === key ? "is-active" : ""}`}
            onClick={() => setSubTab(key)}
          >
            {label}
          </button>
        ))}
      </nav>

      {subTab === "overview" && (
        <div className="yc-overview-grid">
          <div className="yc-card yc-overview-table">
            <div className="yc-card-head">
              <div>
                <h4>{activeGroup?.name || "League Standings"}</h4>
                {comp.playoff > 0 && (
                  <span className="yc-card-hint">Top {comp.playoff} qualify for play-offs</span>
                )}
              </div>
              <button type="button" className="yc-link-btn" onClick={() => setSubTab("standings")}>
                Full table →
              </button>
            </div>
            {comp.groups.length > 1 && (
              <div className="yc-group-tabs">
                {comp.groups.map((g, idx) => (
                  <button
                    key={g.name}
                    type="button"
                    className={`yc-group-btn ${idx === groupIdx ? "is-active" : ""}`}
                    onClick={() => setGroupIdx(idx)}
                  >
                    {g.name}
                  </button>
                ))}
              </div>
            )}
            {overviewGroup ? (
              <StandingsTable group={overviewGroup} playoffCutoff={comp.playoff} compact />
            ) : (
              <p className="yc-empty">No standings table available.</p>
            )}
          </div>

          <div className="yc-overview-rail">
            <div className="yc-card">
              <div className="yc-card-head">
                <h4>{comp.is_mine ? "Upcoming Fixtures" : "Next Fixtures"}</h4>
                <button type="button" className="yc-link-btn" onClick={() => setSubTab("fixtures")}>
                  All fixtures →
                </button>
              </div>
              {upcoming.length === 0 ? (
                <p className="yc-empty">No upcoming fixtures scheduled in this phase.</p>
              ) : (
                <div className="yc-fix-list">
                  {upcoming.map((f) => (
                    <FixtureRow key={f.id} f={f} compact />
                  ))}
                </div>
              )}
            </div>

            <div className="yc-card">
              <div className="yc-card-head">
                <h4>Recent Results</h4>
                <button
                  type="button"
                  className="yc-link-btn"
                  onClick={() => {
                    setStatusFilter("results");
                    setSubTab("fixtures");
                  }}
                >
                  All results →
                </button>
              </div>
              {recent.length === 0 ? (
                <p className="yc-empty">No completed results yet this season.</p>
              ) : (
                <div className="yc-fix-list">
                  {recent.map((f) => (
                    <FixtureRow key={f.id} f={f} compact />
                  ))}
                </div>
              )}
            </div>

            <div className="yc-leaders-pair">
              <LeaderMiniList
                title="Top Scorers"
                items={comp.top_scorers}
                metric="goals"
                onMore={() => {
                  setStatsMode("scorers");
                  setSubTab("stats");
                }}
              />
              <LeaderMiniList
                title="Best Ratings"
                items={comp.top_ratings}
                metric="rating"
                onMore={() => {
                  setStatsMode("ratings");
                  setSubTab("stats");
                }}
              />
            </div>
          </div>
        </div>
      )}

      {subTab === "standings" && (
        <div className="yc-card">
          <div className="yc-card-head">
            <div>
              <h4>{activeGroup?.name || comp.name} — Full Standings</h4>
              {comp.playoff > 0 && (
                <span className="yc-card-hint">Dashed cutoff marks top {comp.playoff} play-off qualification</span>
              )}
            </div>
            {comp.groups.length > 1 && (
              <div className="yc-group-tabs">
                {comp.groups.map((g, idx) => (
                  <button
                    key={g.name}
                    type="button"
                    className={`yc-group-btn ${idx === groupIdx ? "is-active" : ""}`}
                    onClick={() => setGroupIdx(idx)}
                  >
                    {g.name}
                  </button>
                ))}
              </div>
            )}
          </div>
          {activeGroup ? (
            <StandingsTable group={activeGroup} playoffCutoff={comp.playoff} />
          ) : (
            <p className="yc-empty">No standings table available.</p>
          )}
        </div>
      )}

      {subTab === "fixtures" && (
        <div className="yc-card">
          <div className="yc-fix-toolbar">
            <div className="yc-seg" role="group" aria-label="Fixture status filter">
              {(
                [
                  ["all", "All"],
                  ["upcoming", "Upcoming"],
                  ["results", "Results"],
                ] as [FixtureStatusFilter, string][]
              ).map(([k, label]) => (
                <button
                  key={k}
                  type="button"
                  className={statusFilter === k ? "is-active" : ""}
                  onClick={() => setStatusFilter(k)}
                >
                  {label}
                </button>
              ))}
            </div>
            <select
              className="yc-select"
              aria-label="Filter by matchday or round"
              value={roundFilter}
              onChange={(e) => setRoundFilter(e.target.value)}
            >
              <option value="">All rounds ({rounds.length})</option>
              {rounds.map((r) => (
                <option key={r} value={r}>
                  {r}
                </option>
              ))}
            </select>
            {comp.is_mine && (
              <label className="yc-check">
                <input
                  type="checkbox"
                  checked={myClubOnly}
                  onChange={(e) => setMyClubOnly(e.target.checked)}
                />
                <span>My club only</span>
              </label>
            )}
            <span className="yc-fix-count">{filteredFixtures.length} matches</span>
          </div>
          {filteredFixtures.length === 0 ? (
            <p className="yc-empty">No fixtures match the selected filters.</p>
          ) : (
            <div className="yc-fix-list yc-fix-list-full">
              {filteredFixtures.map((f) => (
                <FixtureRow key={f.id} f={f} />
              ))}
            </div>
          )}
        </div>
      )}

      {subTab === "stats" && (
        <div className="yc-card">
          <div className="yc-fix-toolbar">
            <div className="yc-seg" role="group" aria-label="Leaderboard metric">
              <button
                type="button"
                className={statsMode === "scorers" ? "is-active" : ""}
                onClick={() => setStatsMode("scorers")}
              >
                Top Scorers
              </button>
              <button
                type="button"
                className={statsMode === "assists" ? "is-active" : ""}
                onClick={() => setStatsMode("assists")}
              >
                Top Assists
              </button>
              <button
                type="button"
                className={statsMode === "ratings" ? "is-active" : ""}
                onClick={() => setStatsMode("ratings")}
              >
                Best Ratings
              </button>
              {comp.is_mine && (
                <button
                  type="button"
                  className={statsMode === "ours" ? "is-active" : ""}
                  onClick={() => setStatsMode("ours")}
                >
                  Our Academy Players ({ourPlayersInComp.length})
                </button>
              )}
            </div>
          </div>

          {statsMode === "ours" ? (
            ourPlayersInComp.length === 0 ? (
              <p className="yc-empty">None of your academy players have featured in {comp.name} yet.</p>
            ) : (
              <div className="yc-table-wrap">
                <table className="yc-table">
                  <thead>
                    <tr>
                      <th>Player</th>
                      <th>Pos</th>
                      <th className="yc-num">Age</th>
                      <th className="yc-num">Apps</th>
                      <th className="yc-num">Mins</th>
                      <th className="yc-num">G</th>
                      <th className="yc-num">A</th>
                      <th className="yc-num">Avg Rat</th>
                    </tr>
                  </thead>
                  <tbody>
                    {ourPlayersInComp.map((p) => (
                      <tr key={p.player_id} className="yc-tr is-mine">
                        <td className="yc-team-cell">
                          <PlayerLink id={p.player_id} name={p.player_name} />
                          {p.trialist && <span className="yc-trial-note">Trialist</span>}
                        </td>
                        <td>{p.position}</td>
                        <td className="yc-num">{p.age}</td>
                        <td className="yc-num">{p.apps}</td>
                        <td className="yc-num">{p.minutes}</td>
                        <td className="yc-num yc-pts">{p.goals}</td>
                        <td className="yc-num">{p.assists}</td>
                        <td className="yc-num">{p.avg_rating !== null ? p.avg_rating.toFixed(2) : "—"}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )
          ) : statLeaders.length === 0 ? (
            <p className="yc-empty">No player statistics recorded in {comp.name} yet.</p>
          ) : (
            <div className="yc-table-wrap">
              <table className="yc-table">
                <thead>
                  <tr>
                    <th className="yc-num yc-col-pos">#</th>
                    <th>Player</th>
                    <th>Club</th>
                    <th>Pos</th>
                    <th className="yc-num">Age</th>
                    <th className="yc-num">Apps</th>
                    <th className="yc-num">Mins</th>
                    <th className="yc-num">G</th>
                    <th className="yc-num">A</th>
                    <th className="yc-num">Avg Rat</th>
                  </tr>
                </thead>
                <tbody>
                  {statLeaders.map((p, idx) => (
                    <tr key={p.player_id} className={`yc-tr ${p.is_mine ? "is-mine" : ""}`}>
                      <td className="yc-num yc-pos-cell">{idx + 1}</td>
                      <td className="yc-team-cell">
                        <PlayerLink id={p.player_id} name={p.player_name} />
                      </td>
                      <td>
                        <ClubLink id={p.club_id} name={p.club_name} />
                      </td>
                      <td>{p.position}</td>
                      <td className="yc-num">{p.age}</td>
                      <td className="yc-num">{p.apps}</td>
                      <td className="yc-num">{p.minutes}</td>
                      <td className={`yc-num ${statsMode === "scorers" ? "yc-pts" : ""}`}>{p.goals}</td>
                      <td className={`yc-num ${statsMode === "assists" ? "yc-pts" : ""}`}>{p.assists}</td>
                      <td className={`yc-num ${statsMode === "ratings" ? "yc-pts" : ""}`}>
                        {p.avg_rating !== null ? p.avg_rating.toFixed(2) : "—"}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </div>
      )}

      {subTab === "knockouts" && (
        <div className="yc-ko-layout">
          <div className="yc-card">
            <div className="yc-card-head">
              <h4>Play-Offs &amp; Knockout Bracket</h4>
              <span className="yc-card-hint">{comp.stage_label}</span>
            </div>
            {comp.knockouts.length === 0 ? (
              <p className="yc-empty">Knockout ties are drawn once the league phase concludes.</p>
            ) : (
              <div className="yc-ko-rounds">
                {comp.knockouts.map((rd) => (
                  <div key={rd.key} className="yc-ko-round">
                    <h5>{rd.name}</h5>
                    <div className="yc-fix-list">
                      {rd.fixtures.map((f) => (
                        <FixtureRow key={f.id} f={f} compact />
                      ))}
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>

          <div className="yc-card">
            <div className="yc-card-head">
              <h4>Recent Champions</h4>
            </div>
            {compHonours.length === 0 ? (
              <p className="yc-empty">No past winners recorded yet for {comp.name}.</p>
            ) : (
              <div className="yc-table-wrap">
                <table className="yc-table">
                  <thead>
                    <tr>
                      <th className="yc-num">Year</th>
                      <th>Champions</th>
                      <th>Runners-up</th>
                    </tr>
                  </thead>
                  <tbody>
                    {compHonours.map((h, i) => (
                      <tr key={`${h.year}-${i}`} className="yc-tr">
                        <td className="yc-num">{h.year}</td>
                        <td className="yc-pts">
                          <ClubLink id={h.winner_id} name={h.winner} />
                        </td>
                        <td>{h.runner_up}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
}

function InternationalsPanel({ data }: { data: YouthCompsHubView }) {
  const [selectedKey, setSelectedKey] = useState<string>(data.internationals[0]?.key ?? "");

  useEffect(() => {
    if (!data.internationals.some((e) => e.key === selectedKey)) {
      setSelectedKey(data.internationals[0]?.key ?? "");
    }
  }, [data.internationals, selectedKey]);

  const edition: YouthIntlEditionView | null =
    data.internationals.find((e) => e.key === selectedKey) ?? data.internationals[0] ?? null;

  return (
    <div className="yc-intl-wrap">
      {data.internationals.length > 0 && (
        <div className="yc-selector-bar">
          {data.internationals.map((ed) => (
            <button
              key={ed.key}
              type="button"
              className={`yc-comp-pill ${ed.key === edition?.key ? "is-active" : ""}`}
              onClick={() => setSelectedKey(ed.key)}
            >
              <span>{ed.name}</span>
              <span className="yc-pill-meta">{ed.year}</span>
            </button>
          ))}
        </div>
      )}

      {edition ? (
        <>
          <header className="yc-comp-header">
            <div className="yc-comp-identity">
              <div className="yc-comp-titles">
                <div className="yc-comp-title-row">
                  <h3>{edition.name}</h3>
                  <span className="yc-age-tag">{edition.year}</span>
                </div>
                <p className="yc-comp-meta">
                  <span>Hosts: {edition.hosts}</span>
                  <span aria-hidden="true">·</span>
                  <span>{edition.size} nations</span>
                  <span aria-hidden="true">·</span>
                  <span className="yc-stage-text">{edition.stage_label}</span>
                </p>
              </div>
            </div>
            {edition.winner && (
              <div className="yc-comp-kpis">
                <div className="yc-kpi">
                  <span className="yc-kpi-label">Champions</span>
                  <strong className="yc-kpi-val">{edition.winner}</strong>
                </div>
              </div>
            )}
          </header>

          <div className="yc-overview-grid">
            <div className="yc-card">
              <div className="yc-card-head">
                <h4>Tournament Groups</h4>
              </div>
              {edition.groups.length === 0 ? (
                <p className="yc-empty">Groups will be drawn ahead of the finals.</p>
              ) : (
                <div className="yc-intl-groups">
                  {edition.groups.map((g) => (
                    <div key={g.name} className="yc-intl-group">
                      <h5>{g.name}</h5>
                      <table className="yc-table is-compact">
                        <thead>
                          <tr>
                            <th className="yc-num yc-col-pos">#</th>
                            <th>Nation</th>
                            <th className="yc-num">P</th>
                            <th className="yc-num">GD</th>
                            <th className="yc-num">Pts</th>
                          </tr>
                        </thead>
                        <tbody>
                          {g.rows.map((r) => (
                            <tr key={r.code} className="yc-tr">
                              <td className="yc-num">{r.position}</td>
                              <td className="yc-team-cell">
                                <span className="yc-team-wrap">
                                  <Flag code={r.code} size={15} title={r.name} />
                                  <span>{r.name}</span>
                                </span>
                              </td>
                              <td className="yc-num">{r.played}</td>
                              <td className="yc-num">{r.gf - r.ga >= 0 ? `+${r.gf - r.ga}` : r.gf - r.ga}</td>
                              <td className="yc-num yc-pts">{r.points}</td>
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    </div>
                  ))}
                </div>
              )}
            </div>

            <div className="yc-overview-rail">
              <div className="yc-card">
                <div className="yc-card-head">
                  <h4>Tournament Matches</h4>
                </div>
                {edition.matches.length === 0 ? (
                  <p className="yc-empty">Matches have not been drawn yet.</p>
                ) : (
                  <div className="yc-fix-list">
                    {edition.matches.slice(0, 16).map((m, i) => (
                      <div key={i} className="yc-fix-row is-compact">
                        <span className="yc-fix-date">{m.date}</span>
                        <span className="yc-fix-side yc-fix-home">
                          <span>{m.home_name}</span>
                          <Flag code={m.home_code} size={14} title={m.home_name} />
                        </span>
                        <span className={`yc-fix-score ${m.score !== "v" ? "is-played" : "is-upcoming"}`}>{m.score}</span>
                        <span className="yc-fix-side yc-fix-away">
                          <Flag code={m.away_code} size={14} title={m.away_name} />
                          <span>{m.away_name}</span>
                        </span>
                      </div>
                    ))}
                  </div>
                )}
              </div>

              <div className="yc-card">
                <div className="yc-card-head">
                  <h4>Our Youth Internationals</h4>
                </div>
                {data.our_youth_caps.length === 0 ? (
                  <p className="yc-empty">No academy players have earned youth international caps yet.</p>
                ) : (
                  <table className="yc-table is-compact">
                    <thead>
                      <tr>
                        <th>Player</th>
                        <th>Nation</th>
                        <th className="yc-num">Caps</th>
                        <th className="yc-num">Goals</th>
                      </tr>
                    </thead>
                    <tbody>
                      {data.our_youth_caps.map((c) => (
                        <tr key={c.player_id} className="yc-tr is-mine">
                          <td>
                            <PlayerLink id={c.player_id} name={c.player_name} />
                          </td>
                          <td>
                            <span className="yc-team-wrap">
                              <Flag code={c.nation} size={14} title={c.nation_name} />
                              <span>{c.nation_name}</span>
                            </span>
                          </td>
                          <td className="yc-num yc-pts">{c.caps}</td>
                          <td className="yc-num">{c.goals}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                )}
              </div>
            </div>
          </div>
        </>
      ) : (
        <div className="yc-card">
          <p className="yc-empty">No international youth tournaments are active in the calendar right now.</p>
        </div>
      )}
    </div>
  );
}

function RollOfHonourPanel({ data }: { data: YouthCompsHubView }) {
  return (
    <div className="yc-ko-layout">
      <div className="yc-card">
        <div className="yc-card-head">
          <h4>Club Youth Competitions Roll of Honour</h4>
        </div>
        {data.club_honours.length === 0 ? (
          <p className="yc-empty">No club youth honours recorded yet.</p>
        ) : (
          <div className="yc-table-wrap">
            <table className="yc-table">
              <thead>
                <tr>
                  <th className="yc-num">Year</th>
                  <th>Competition</th>
                  <th>Champions</th>
                  <th>Runners-up</th>
                </tr>
              </thead>
              <tbody>
                {data.club_honours.map((h, i) => (
                  <tr key={`${h.year}-${h.comp_id}-${i}`} className="yc-tr">
                    <td className="yc-num">{h.year}</td>
                    <td>{h.competition}</td>
                    <td className="yc-pts">
                      <ClubLink id={h.winner_id} name={h.winner} />
                    </td>
                    <td>{h.runner_up}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>

      <div className="yc-card">
        <div className="yc-card-head">
          <h4>International Youth Honours</h4>
        </div>
        {data.intl_honours.length === 0 ? (
          <p className="yc-empty">No youth international tournament winners recorded yet.</p>
        ) : (
          <div className="yc-table-wrap">
            <table className="yc-table">
              <thead>
                <tr>
                  <th className="yc-num">Year</th>
                  <th>Tournament</th>
                  <th>Champions</th>
                  <th>Runners-up</th>
                </tr>
              </thead>
              <tbody>
                {data.intl_honours.map((h, i) => (
                  <tr key={`${h.year}-${h.tournament}-${i}`} className="yc-tr">
                    <td className="yc-num">{h.year}</td>
                    <td>{h.tournament}</td>
                    <td className="yc-pts">
                      <span className="yc-team-wrap">
                        <Flag code={h.winner_code} size={14} title={h.winner} />
                        <span>{h.winner}</span>
                      </span>
                    </td>
                    <td>{h.runner_up}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>
    </div>
  );
}

export default function YouthCompsView({ refresh = 0, mode, initialData }: YouthCompsViewProps) {
  const [data, setData] = useState<YouthCompsHubView | null>(initialData ?? null);
  const [error, setError] = useState<string | null>(null);
  const [selectedCompId, setSelectedCompId] = useState<number | null>(null);
  const [nationFilter, setNationFilter] = useState<string>("");

  useEffect(() => {
    if (initialData) {
      setData(initialData);
      return;
    }
    let live = true;
    pagesApi
      .youthCompsHub()
      .then((res) => {
        if (live) {
          setData(res);
          setError(null);
        }
      })
      .catch((e) => {
        if (live) setError(String(e));
      });
    return () => {
      live = false;
    };
  }, [refresh, initialData]);

  const myComps = useMemo(() => (data ? data.comps.filter((c) => c.is_mine) : []), [data]);
  const nations = useMemo(() => {
    if (!data) return [] as { code: string; name: string }[];
    const seen = new Map<string, string>();
    for (const c of data.comps) {
      if (!seen.has(c.nation)) seen.set(c.nation, c.nation_name);
    }
    return [...seen.entries()]
      .map(([code, name]) => ({ code, name }))
      .sort((a, b) => a.name.localeCompare(b.name));
  }, [data]);

  const visibleComps = useMemo(() => {
    if (!data) return [] as YouthCompDetailView[];
    if (mode === "mine") return myComps;
    return nationFilter ? data.comps.filter((c) => c.nation === nationFilter) : data.comps;
  }, [data, mode, myComps, nationFilter]);

  const activeComp = useMemo(() => {
    if (visibleComps.length === 0) return null;
    return visibleComps.find((c) => c.id === selectedCompId) ?? visibleComps[0];
  }, [visibleComps, selectedCompId]);

  if (error && !data) return <p className="error">{error}</p>;
  if (!data) return <p className="muted">Loading youth competitions…</p>;

  if (mode === "intl") {
    return (
      <section className="yc-hub" aria-label="Youth Internationals">
        <InternationalsPanel data={data} />
      </section>
    );
  }

  if (mode === "roll") {
    return (
      <section className="yc-hub" aria-label="Youth Roll of Honour">
        <RollOfHonourPanel data={data} />
      </section>
    );
  }

  return (
    <section className="yc-hub" aria-label="Youth Competitions Hub">
      {mode === "mine" ? (
        visibleComps.length > 0 && (
          <div className="yc-selector-bar" role="tablist" aria-label="Your club's youth competitions">
            {visibleComps.map((c) => (
              <button
                key={c.id}
                type="button"
                role="tab"
                aria-selected={c.id === activeComp?.id}
                className={`yc-comp-pill ${c.id === activeComp?.id ? "is-active" : ""}`}
                onClick={() => setSelectedCompId(c.id)}
              >
                <span className="yc-pill-age">{c.age}</span>
                <span>{c.name}</span>
              </button>
            ))}
          </div>
        )
      ) : (
        <div className="yc-all-bar">
          <label className="yc-all-field">
            <span>Nation</span>
            <select
              className="yc-select"
              value={nationFilter}
              onChange={(e) => {
                setNationFilter(e.target.value);
                setSelectedCompId(null);
              }}
            >
              <option value="">All nations ({nations.length})</option>
              {nations.map((n) => (
                <option key={n.code} value={n.code}>
                  {n.name}
                </option>
              ))}
            </select>
          </label>
          <label className="yc-all-field yc-all-comp">
            <span>Competition</span>
            <select
              className="yc-select"
              value={activeComp?.id ?? ""}
              onChange={(e) => setSelectedCompId(Number(e.target.value))}
            >
              {visibleComps.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.name} ({c.age} · {c.nation})
                </option>
              ))}
            </select>
          </label>
          <span className="yc-fix-count">{visibleComps.length} competitions</span>
        </div>
      )}

      {activeComp ? (
        <CompWorkspace comp={activeComp} data={data} />
      ) : (
        <div className="yc-card">
          <p className="yc-empty">
            {mode === "mine"
              ? "Your club does not currently enter any domestic youth leagues."
              : "No youth competitions match the selected nation."}
          </p>
        </div>
      )}
    </section>
  );
}
