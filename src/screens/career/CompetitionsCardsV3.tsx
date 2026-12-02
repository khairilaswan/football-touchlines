import { useEffect, useMemo, useState } from "react";
import { api, niceDate, ordinal } from "../../api";
import type {
  CareerHeader,
  CompetitionHubEntry,
  CupView,
  Id,
  LeagueStats,
  TableView,
} from "../../types";
import Flag from "../../intl/Flag";
import EuroBadge from "../../ui/EuroBadge";
import { ClubLink, PlayerLink } from "../../ui/GameNav";
import { MatchLink } from "../../ui/MatchLink";

interface CompetitionsCardsV3Props {
  header: CareerHeader;
  entries: CompetitionHubEntry[];
  refresh: number;
  onOpenCompetition: (id: Id | null, intlKey: string | null) => void;
}

function cardTone(cup: CupView, index: number): string {
  if (cup.continental || cup.level > 0) return "continental";
  if (index % 2 === 0) return "crimson";
  return "emerald";
}

function initials(name: string): string {
  const parts = name.trim().split(/\s+/);
  if (parts.length >= 2) return `${parts[0][0]}${parts[parts.length - 1][0]}`.toUpperCase();
  return name.slice(0, 2).toUpperCase();
}

/**
 * Theme V3 Vertical Competition Cards Wall (inspired by 3-3-Cards.png):
 *   Wide primary league card with full standings + adjacent colour-coded cup &
 *   continental cards with live match tie rows and top performer blocks.
 */
export default function CompetitionsCardsV3({
  header,
  entries,
  refresh,
  onOpenCompetition,
}: CompetitionsCardsV3Props) {
  const [table, setTable] = useState<TableView | null>(null);
  const [stats, setStats] = useState<LeagueStats | null>(null);
  const [cups, setCups] = useState<CupView[]>([]);
  const [cupStats, setCupStats] = useState<Record<number, LeagueStats | null>>({});

  useEffect(() => {
    let live = true;
    api.leagueTable(header.competition_id).then((t) => live && setTable(t)).catch(() => live && setTable(null));
    api.leagueStats(header.competition_id).then((s) => live && setStats(s)).catch(() => live && setStats(null));
    api.cups(null).then((c) => live && setCups(c)).catch(() => live && setCups([]));
    return () => {
      live = false;
    };
  }, [refresh, header.competition_id]);

  // Prioritize active user cups + continental competitions (up to 3 alongside the primary league).
  const featuredCups = useMemo(() => {
    const userAlive = cups.filter((c) => c.user_alive);
    const others = cups.filter((c) => !c.user_alive);
    const ordered = [...userAlive, ...others].slice(0, 3);
    return ordered;
  }, [cups]);

  useEffect(() => {
    let live = true;
    for (const c of featuredCups) {
      api
        .leagueStats(c.competition_id)
        .then((s) => {
          if (live) setCupStats((prev) => ({ ...prev, [c.competition_id]: s }));
        })
        .catch(() => {});
    }
    return () => {
      live = false;
    };
  }, [featuredCups]);

  const primaryEntry = useMemo(
    () => entries.find((e) => e.competition_id === header.competition_id) ?? null,
    [entries, header.competition_id],
  );

  const leagueLeaders = useMemo(() => {
    const players = stats?.players ?? [];
    if (!players.length) return null;
    const rating = [...players].filter((p) => p.average_rating !== null && p.apps > 0).sort((a, b) => (b.average_rating ?? 0) - (a.average_rating ?? 0))[0];
    const goals = [...players].filter((p) => p.goals > 0).sort((a, b) => b.goals - a.goals)[0];
    const assists = [...players].filter((p) => p.assists > 0).sort((a, b) => b.assists - a.assists)[0];
    if (!rating && !goals && !assists) return null;
    return { rating, goals, assists };
  }, [stats]);

  const renderTopPerformers = (s: LeagueStats | null | undefined) => {
    const players = s?.players ?? [];
    const rating = [...players].filter((p) => p.average_rating !== null && p.apps > 0).sort((a, b) => (b.average_rating ?? 0) - (a.average_rating ?? 0))[0];
    const goals = [...players].filter((p) => p.goals > 0).sort((a, b) => b.goals - a.goals)[0];
    const assists = [...players].filter((p) => p.assists > 0).sort((a, b) => b.assists - a.assists)[0];
    if (!rating && !goals && !assists) {
      return <p className="muted small" style={{ margin: "4px 0 0" }}>No data available yet</p>;
    }
    return (
      <div className="v3-cc-perf-list">
        {rating && (
          <div className="v3-cc-perf-row">
            <span className="v3-avatar-mini">{initials(rating.name)}</span>
            <div className="v3-cc-perf-info">
              <small className="muted">Highest Average Rating</small>
              <PlayerLink id={rating.player_id} name={rating.name} />
            </div>
            <span className="v3-rating-pill">{(rating.average_rating ?? 0).toFixed(2)}</span>
          </div>
        )}
        {goals && (
          <div className="v3-cc-perf-row">
            <span className="v3-avatar-mini">{initials(goals.name)}</span>
            <div className="v3-cc-perf-info">
              <small className="muted">Most Goals</small>
              <PlayerLink id={goals.player_id} name={goals.name} />
            </div>
            <strong className="v3-perf-num">{goals.goals}</strong>
          </div>
        )}
        {assists && (
          <div className="v3-cc-perf-row">
            <span className="v3-avatar-mini">{initials(assists.name)}</span>
            <div className="v3-cc-perf-info">
              <small className="muted">Most Assists</small>
              <PlayerLink id={assists.player_id} name={assists.name} />
            </div>
            <strong className="v3-perf-num">{assists.assists}</strong>
          </div>
        )}
      </div>
    );
  };

  return (
    <div className="v3-comp-deck">
      {/* ==================== PRIMARY LEAGUE CARD ==================== */}
      <article className="v3-comp-card v3-cc-league">
        <header
          className="v3-cc-banner tone-league"
          role="button"
          tabIndex={0}
          onClick={() => onOpenCompetition(header.competition_id, null)}
          onKeyDown={(e) => e.key === "Enter" && onOpenCompetition(header.competition_id, null)}
        >
          <div className="v3-cc-icon">🏆</div>
          <div className="v3-cc-head-text">
            <h2>{header.competition}</h2>
            <div className="v3-cc-region">
              {primaryEntry?.nation && primaryEntry.nation !== "EUR" && primaryEntry.nation !== "INT" && (
                <Flag code={primaryEntry.nation} size={14} />
              )}
              <span>{primaryEntry?.nation_name ?? "Domestic League"}</span>
            </div>
          </div>
        </header>

        <div className="v3-cc-meta-rows">
          <div className="v3-cc-meta-row">
            <span className="muted">Objective</span>
            <strong>Finish {ordinal(header.expected_position)} or higher</strong>
          </div>
          <div className="v3-cc-meta-row">
            <span className="muted">Status</span>
            <strong>
              {header.position && header.played > 0
                ? `${ordinal(header.position)} · ${header.points} pts`
                : "Season ready"}
            </strong>
          </div>
        </div>

        <div className="v3-cc-body v3-table-wrap">
          <table className="v3-dense-table v3-league-table">
            <thead>
              <tr>
                <th className="num">Pos</th>
                <th>Team</th>
                <th className="num">Pld</th>
                <th className="num">W</th>
                <th className="num">D</th>
                <th className="num">L</th>
                <th className="num">GD</th>
                <th className="num">Pts</th>
                <th>Form</th>
              </tr>
            </thead>
            <tbody>
              {(table?.rows ?? []).map((r) => (
                <tr
                  key={r.club_id}
                  className={`${r.zone ? `v3-zone-${r.zone}` : ""} ${r.club_id === header.club_id ? "v3-me-row" : ""}`}
                >
                  <td className="num v3-pos-cell">{r.position}</td>
                  <td className="v3-team-cell">
                    <ClubLink id={r.club_id} name={r.club} />
                  </td>
                  <td className="num">{r.played}</td>
                  <td className="num">{r.won}</td>
                  <td className="num">{r.drawn}</td>
                  <td className="num">{r.lost}</td>
                  <td className="num">{r.goal_difference > 0 ? `+${r.goal_difference}` : r.goal_difference}</td>
                  <td className="num strong">{r.points}</td>
                  <td className="v3-form-cell">
                    {r.form
                      .slice(-5)
                      .split("")
                      .map((ch, i) => (
                        <span key={i} className={`v3-fdot fd-${ch}`}>
                          {ch}
                        </span>
                      ))}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>

        <div className="v3-zone-legend" style={{ padding: "8px 14px 4px" }}>
          <span><i className="lz-champions" /> Champions / UCL</span>
          <span><i className="lz-playoff" /> Playoff / Euro</span>
          <span><i className="lz-relegation" /> Rel.</span>
        </div>

        <div className="v3-cc-footer-perf">
          <div className="v3-rail-kicker">TOP PERFORMERS</div>
          {leagueLeaders ? renderTopPerformers(stats) : <p className="muted small" style={{ margin: "4px 0 0" }}>No data available</p>}
        </div>

        <div className="v3-cc-actions">
          <button type="button" onClick={() => onOpenCompetition(header.competition_id, null)}>
            Match Rules
          </button>
          <button type="button" onClick={() => onOpenCompetition(header.competition_id, null)}>
            Competition Stats
          </button>
          <button type="button" onClick={() => onOpenCompetition(header.competition_id, null)}>
            Player Stats
          </button>
        </div>
      </article>

      {/* ==================== CUP & CONTINENTAL CARDS ==================== */}
      {featuredCups.map((cup, idx) => {
        const tone = cardTone(cup, idx);
        const latestRound = cup.rounds.length > 0 ? cup.rounds[cup.rounds.length - 1] : null;
        const ties = latestRound?.fixtures.slice(0, 10) ?? [];
        const cStats = cupStats[cup.competition_id];

        return (
          <article key={cup.competition_id} className="v3-comp-card v3-cc-cup">
            <header
              className={`v3-cc-banner tone-${tone}`}
              role="button"
              tabIndex={0}
              onClick={() => onOpenCompetition(cup.competition_id, null)}
              onKeyDown={(e) => e.key === "Enter" && onOpenCompetition(cup.competition_id, null)}
            >
              <div className="v3-cc-icon">
                {cup.level > 0 ? <EuroBadge level={cup.level} size={28} /> : "🏅"}
              </div>
              <div className="v3-cc-head-text">
                <h2>{cup.name}</h2>
                <div className="v3-cc-region">
                  {cup.nation && cup.nation !== "EUR" && cup.nation !== "INT" && <Flag code={cup.nation} size={14} />}
                  <span>{cup.continental ? "Continental" : cup.nation_name}</span>
                </div>
              </div>
            </header>

            <div className="v3-cc-meta-rows">
              <div className="v3-cc-meta-row">
                <span className="muted">Format</span>
                <strong>{cup.format}</strong>
              </div>
              <div className="v3-cc-meta-row">
                <span className="muted">Status</span>
                <strong className={cup.user_alive ? "v3-status-ok" : "muted"}>
                  {cup.winner
                    ? `Winner: ${cup.winner}`
                    : cup.user_alive
                      ? `✓ ${latestRound?.name ?? "In competition"}`
                      : latestRound?.name ?? "Upcoming"}
                </strong>
              </div>
            </div>

            <div className="v3-cc-body v3-cc-ties">
              {ties.length > 0 ? (
                <>
                  {ties.map((f) => {
                    const played = f.home_goals !== null && f.away_goals !== null;
                    const mine = f.home_id === header.club_id || f.away_id === header.club_id;
                    return (
                      <div key={f.id} className={`v3-tie-row ${mine ? "mine" : ""}`}>
                        <span className="v3-tie-team home" title={f.home}>
                          <ClubLink id={f.home_id} name={f.home} />
                        </span>
                        <span className="v3-tie-score">{played ? f.home_goals : ""}</span>
                        <MatchLink fixture={f.id} played={played} className="v3-tie-vs">
                          V
                        </MatchLink>
                        <span className="v3-tie-score">{played ? f.away_goals : ""}</span>
                        <span className="v3-tie-team away" title={f.away}>
                          <ClubLink id={f.away_id} name={f.away} />
                        </span>
                      </div>
                    );
                  })}
                  {latestRound && (
                    <div className="v3-cc-tie-foot muted small">
                      {latestRound.name} · showing {ties.length} of {latestRound.fixtures.length} ties
                    </div>
                  )}
                </>
              ) : (
                <div className="v3-cc-empty-center">
                  <p className="muted small">
                    {latestRound ? `Round scheduled for ${niceDate(latestRound.date)}` : "Next round draw pending."}
                  </p>
                </div>
              )}
            </div>

            <div className="v3-cc-footer-perf">
              <div className="v3-rail-kicker">TOP PERFORMERS</div>
              {renderTopPerformers(cStats)}
            </div>

            <div className="v3-cc-actions compact">
              <button type="button" onClick={() => onOpenCompetition(cup.competition_id, null)} title="Open competition overview">
                Overview
              </button>
              <button type="button" onClick={() => onOpenCompetition(cup.competition_id, null)} title="Bracket & fixtures">
                Fixtures
              </button>
              <button type="button" onClick={() => onOpenCompetition(cup.competition_id, null)} title="Stats">
                Stats
              </button>
            </div>
          </article>
        );
      })}
    </div>
  );
}
