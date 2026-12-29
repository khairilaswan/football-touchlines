import { useEffect, useMemo, useState } from "react";
import { api, niceDate, ordinal, scoreText } from "../../../api";
import Flag from "../../../intl/Flag";
import type {
  CareerHeader,
  CompetitionHubEntry,
  CompetitionsHubView,
  CupView,
  FixtureRow,
  Id,
  LeagueStats,
  TableView,
} from "../../../types";
import EuroBadge from "../../../ui/EuroBadge";
import { MatchLink } from "../../../ui/MatchLink";
import CompetitionPage from "../CompetitionPage";
import type { Tab } from "../CareerScreen";
import { OverviewHero, OverviewKpiStrip, OverviewShortcuts, type OverviewKpiItem } from "./OverviewKit";

function outcomeOf(f: FixtureRow, clubId: number): "W" | "D" | "L" | null {
  if (f.home_goals === null || f.away_goals === null) return null;
  const mine = f.home_id === clubId ? f.home_goals : f.away_goals;
  const theirs = f.home_id === clubId ? f.away_goals : f.home_goals;
  if (mine > theirs) return "W";
  if (mine < theirs) return "L";
  return "D";
}

export default function CompetitionsOverview({
  header,
  refresh,
  onTab,
  onPlayer,
}: {
  header: CareerHeader;
  refresh: number;
  onTab: (t: Tab) => void;
  onPlayer: (id: Id) => void;
}) {
  const [hub, setHub] = useState<CompetitionsHubView | null>(null);
  const [table, setTable] = useState<TableView | null>(null);
  const [cups, setCups] = useState<CupView[]>([]);
  const [fixtures, setFixtures] = useState<FixtureRow[]>([]);
  const [stats, setStats] = useState<LeagueStats | null>(null);
  const [selectedComp, setSelectedComp] = useState<{ id: Id | null; intlKey: string | null } | null>(null);

  useEffect(() => {
    let live = true;
    api.competitionsHub().then((v) => live && setHub(v)).catch(() => live && setHub(null));
    api.leagueTable(header.competition_id).then((v) => live && setTable(v)).catch(() => live && setTable(null));
    api.cups(null).then((v) => live && setCups(v)).catch(() => live && setCups([]));
    api.clubFixtures().then((v) => live && setFixtures(v)).catch(() => live && setFixtures([]));
    api.leagueStats(header.competition_id).then((v) => live && setStats(v)).catch(() => live && setStats(null));
    return () => {
      live = false;
    };
  }, [refresh, header.club_id, header.competition_id]);

  // All competitions the club is currently participating in.
  const clubCompetitions = useMemo<CompetitionHubEntry[]>(() => {
    if (!hub) return [];
    const all = [
      ...hub.club_domestic,
      ...hub.club_continental,
      ...hub.club_global,
      ...hub.club_other,
    ];
    const mine = all.filter((e) => e.user_in || e.competition_id === header.competition_id);
    const seen = new Set<string>();
    return mine.filter((e) => {
      const k = `${e.competition_id ?? ""}:${e.intl_key ?? ""}:${e.name}`;
      if (seen.has(k)) return false;
      seen.add(k);
      return true;
    });
  }, [hub, header.competition_id]);

  const cupById = useMemo(() => new Map(cups.map((c) => [c.competition_id, c])), [cups]);

  const myRow = useMemo(
    () => table?.rows.find((r) => r.club_id === header.club_id) ?? null,
    [table, header.club_id],
  );

  const seasonRecord = useMemo(() => {
    let w = 0;
    let d = 0;
    let l = 0;
    let gf = 0;
    let ga = 0;
    let cs = 0;
    for (const f of fixtures) {
      if (f.home_goals === null || f.away_goals === null) continue;
      const mine = f.home_id === header.club_id ? f.home_goals : f.away_goals;
      const theirs = f.home_id === header.club_id ? f.away_goals : f.home_goals;
      gf += mine;
      ga += theirs;
      if (theirs === 0) cs++;
      if (mine > theirs) w++;
      else if (mine < theirs) l++;
      else d++;
    }
    const played = w + d + l;
    return { played, w, d, l, gf, ga, cs, winPct: played > 0 ? Math.round((w / played) * 100) : 0 };
  }, [fixtures, header.club_id]);

  const activeCups = useMemo(() => cups.filter((c) => c.user_alive), [cups]);

  const recentAndUpcoming = useMemo(() => {
    const played = fixtures.filter((f) => f.home_goals !== null).slice(-3);
    const upcoming = fixtures.filter((f) => f.home_goals === null).slice(0, 5);
    return { played, upcoming };
  }, [fixtures]);

  const clubLeaders = useMemo(() => {
    const mine = (stats?.players ?? []).filter((p) => p.club_id === header.club_id);
    const pool = mine.length > 0 ? mine : stats?.players ?? [];
    const topScorer = [...pool].sort((a, b) => b.goals - a.goals)[0] ?? null;
    const topAssister = [...pool].sort((a, b) => b.assists - a.assists)[0] ?? null;
    const topRated = [...pool].filter((p) => p.apps > 0 && p.average_rating !== null).sort((a, b) => (b.average_rating ?? 0) - (a.average_rating ?? 0))[0] ?? null;
    return { topScorer, topAssister, topRated, isClubOnly: mine.length > 0 };
  }, [stats, header.club_id]);

  const kpis: OverviewKpiItem[] = useMemo(() => {
    const pos = myRow?.position ?? header.position;
    const pts = myRow?.points ?? header.points;
    const gd = myRow?.goal_difference ?? 0;
    return [
      {
        id: "league-pos",
        label: header.competition,
        value: pos ? ordinal(pos) : "Pre-Season",
        sub: pos ? `${pts} pts · ${gd >= 0 ? `+${gd}` : gd} GD · Target ${ordinal(header.expected_position)}` : "Season fixtures upcoming",
        tone: "volt",
        targetTab: "tables",
      },
      {
        id: "active-fronts",
        label: "Club Competitions",
        value: `${clubCompetitions.length || 1} active`,
        sub: activeCups.length > 0 ? `${activeCups.length} cup / continental campaigns alive` : "Domestic league focus",
        tone: "cyan",
        targetTab: "cups",
      },
      {
        id: "season-record",
        label: "All-Comps Record",
        value: `${seasonRecord.w}W-${seasonRecord.d}D-${seasonRecord.l}L`,
        sub: `${seasonRecord.winPct}% win rate across ${seasonRecord.played} matches`,
        tone: "gold",
        targetTab: "fixtures",
      },
      {
        id: "goals-pulse",
        label: "Goals & Clean Sheets",
        value: `${seasonRecord.gf} : ${seasonRecord.ga}`,
        sub: `${seasonRecord.cs} clean sheets this season`,
        tone: "crimson",
        targetTab: "an:dash",
      },
    ];
  }, [myRow, header, clubCompetitions.length, activeCups.length, seasonRecord]);

  if (selectedComp) {
    return (
      <CompetitionPage
        competitionId={selectedComp.id}
        intlKey={selectedComp.intlKey}
        clubId={header.club_id}
        onBack={() => setSelectedComp(null)}
      />
    );
  }

  return (
    <div className="v4-portal v4-overview-page">
      {/* ==================== 1. CLUB COMPETITIONS HERO ==================== */}
      <OverviewHero
        ariaLabel="Competitions Overview"
        kicker={`SEASON ${header.season}/${String((header.season + 1) % 100).padStart(2, "0")} · CLUB CAMPAIGNS`}
        title="Competitions Overview"
        subtitle={
          header.next_fixture
            ? `Next match: ${header.next_fixture.home} vs ${header.next_fixture.away} (${header.next_fixture.competition} · ${niceDate(header.next_fixture.date, false)})`
            : `All active domestic and continental competitions involving ${header.club}`
        }
        ribbon={`${clubCompetitions.length || 1} ACTIVE FRONTS`}
        ribbonLive={header.match_today}
        actions={
          <>
            <button type="button" className="v4-cta-gloss small" onClick={() => onTab("fixtures")}>
              Fixtures &amp; Calendar
            </button>
            <button type="button" className="secondary v4-sec-gloss small" onClick={() => onTab("tables")}>
              League Tables
            </button>
            <button type="button" className="secondary v4-sec-gloss small" onClick={() => onTab("cups")}>
              Cups &amp; Continental
            </button>
            <button type="button" className="secondary v4-sec-gloss small" onClick={() => onTab("data_overview")}>
              Data Overview
            </button>
          </>
        }
      >
        <OverviewKpiStrip items={kpis} onTab={onTab} ariaLabel="Club competition KPIs" />
      </OverviewHero>

      {/* ==================== 2. 2-COLUMN SPLIT: ACTIVE CLUB COMPETITIONS + FIXTURE RUN ==================== */}
      <div className="v4-portal-split">
        <section className="v4-glass-panel" aria-label="Competitions involving club">
          <header className="v4-panel-head">
            <div className="v4-panel-title-wrap">
              <h3>Club Competitions</h3>
              <span className="v4-ov-pill tone-volt">{clubCompetitions.length} Active</span>
            </div>
            <button type="button" className="link small" onClick={() => onTab("competitions")}>
              Full Hub →
            </button>
          </header>

          {clubCompetitions.length === 0 ? (
            <p className="muted small">Competition summaries will appear once season draws are loaded.</p>
          ) : (
            <div className="v4-ov-card-grid">
              {clubCompetitions.map((entry) => {
                const cup = entry.competition_id !== null ? cupById.get(entry.competition_id) : undefined;
                const isMainLeague = entry.competition_id === header.competition_id;
                const statusText = isMainLeague
                  ? myRow
                    ? `${ordinal(myRow.position)} · ${myRow.points} pts`
                    : `${header.points} pts`
                  : cup
                    ? cup.user_path || (cup.user_alive ? cup.rounds[cup.rounds.length - 1]?.name ?? "In contention" : "Eliminated")
                    : entry.subtitle;
                const nextInComp = fixtures.find(
                  (f) => f.home_goals === null && entry.competition_id !== null && f.competition_id === entry.competition_id,
                );
                return (
                  <button
                    key={`${entry.competition_id ?? ""}-${entry.intl_key ?? entry.name}`}
                    type="button"
                    className="v4-ov-comp-card is-mine"
                    onClick={() => setSelectedComp({ id: entry.competition_id, intlKey: entry.intl_key })}
                  >
                    <div className="v4-ov-comp-top">
                      {entry.level > 0 && entry.kind === "continental" ? (
                        <EuroBadge level={entry.level} size={32} />
                      ) : entry.nation && entry.nation !== "EUR" && entry.nation !== "INT" ? (
                        <Flag code={entry.nation} size={22} />
                      ) : (
                        <span aria-hidden="true" style={{ fontSize: 20 }}>🏆</span>
                      )}
                      <div style={{ minWidth: 0 }}>
                        <strong>{entry.name}</strong>
                        <span className="v4-ov-row-sub">{statusText}</span>
                      </div>
                    </div>
                    <div className="v4-ov-comp-meta">
                      <span>
                        {nextInComp
                          ? `Next: ${nextInComp.home_id === header.club_id ? nextInComp.away : nextInComp.home} (${niceDate(nextInComp.date, false)})`
                          : entry.holder
                            ? `Holders: ${entry.holder}`
                            : entry.nation_name}
                      </span>
                      <span className={`v4-ov-pill ${cup && !cup.user_alive ? "tone-crimson" : "tone-volt"}`}>
                        {cup && !cup.user_alive ? "Out" : "Active"}
                      </span>
                    </div>
                  </button>
                );
              })}
            </div>
          )}
        </section>

        <section className="v4-glass-panel" aria-label="Club fixtures and results">
          <header className="v4-panel-head">
            <h3>Fixture Run</h3>
            <button type="button" className="link small" onClick={() => onTab("fixtures")}>
              Full Schedule →
            </button>
          </header>

          {recentAndUpcoming.played.length === 0 && recentAndUpcoming.upcoming.length === 0 ? (
            <p className="muted small">No club fixtures scheduled yet.</p>
          ) : (
            <div className="v4-fixture-list">
              {recentAndUpcoming.played.map((f) => {
                const isHome = f.home_id === header.club_id;
                const opp = isHome ? f.away : f.home;
                const out = outcomeOf(f, header.club_id);
                return (
                  <div key={f.id} className="v4-fix-row">
                    <span className="v4-fix-date">{niceDate(f.date, false)}</span>
                    <span className="v4-fix-venue">{isHome ? "H" : "A"}</span>
                    <span className="v4-fix-opp" title={f.competition}>
                      {opp} <small className="muted">· {f.competition}</small>
                    </span>
                    <span className={`v4-fix-score ${out ? `out-${out.toLowerCase()}` : ""}`}>
                      <MatchLink fixture={f.id}>{scoreText(f)}</MatchLink>
                    </span>
                  </div>
                );
              })}
              {recentAndUpcoming.upcoming.map((f) => {
                const isHome = f.home_id === header.club_id;
                const opp = isHome ? f.away : f.home;
                return (
                  <div key={f.id} className="v4-fix-row">
                    <span className="v4-fix-date">{niceDate(f.date, false)}</span>
                    <span className="v4-fix-venue">{isHome ? "H" : "A"}</span>
                    <span className="v4-fix-opp" title={f.competition}>
                      {opp} <small className="muted">· {f.competition}</small>
                    </span>
                    <span className="v4-fix-score">{f.kickoff_set ? f.kickoff : "TBD"}</span>
                  </div>
                );
              })}
            </div>
          )}
        </section>
      </div>

      {/* ==================== 3. LOWER BROADCAST RAIL ==================== */}
      <div className="v4-lower-grid">
        <section className="v4-glass-panel v4-mini-panel">
          <header className="v4-panel-head">
            <h3>{clubLeaders.isClubOnly ? "Club Leaders" : "League Leaders"}</h3>
            <button type="button" className="link small" onClick={() => onTab("comp_analysis")}>
              Analysis →
            </button>
          </header>
          <div className="v4-ov-list">
            {clubLeaders.topScorer ? (
              <button type="button" className="v4-ov-row" onClick={() => onPlayer(clubLeaders.topScorer!.player_id)}>
                <div className="v4-ov-row-text">
                  <span className="v4-ov-row-title">{clubLeaders.topScorer.name}</span>
                  <span className="v4-ov-row-sub">Top Scorer · {clubLeaders.topScorer.apps} apps</span>
                </div>
                <span className="v4-ov-pill tone-volt">{clubLeaders.topScorer.goals} goals</span>
              </button>
            ) : null}
            {clubLeaders.topAssister ? (
              <button type="button" className="v4-ov-row" onClick={() => onPlayer(clubLeaders.topAssister!.player_id)}>
                <div className="v4-ov-row-text">
                  <span className="v4-ov-row-title">{clubLeaders.topAssister.name}</span>
                  <span className="v4-ov-row-sub">Top Creator · {clubLeaders.topAssister.apps} apps</span>
                </div>
                <span className="v4-ov-pill tone-cyan">{clubLeaders.topAssister.assists} assists</span>
              </button>
            ) : null}
            {clubLeaders.topRated ? (
              <button type="button" className="v4-ov-row" onClick={() => onPlayer(clubLeaders.topRated!.player_id)}>
                <div className="v4-ov-row-text">
                  <span className="v4-ov-row-title">{clubLeaders.topRated.name}</span>
                  <span className="v4-ov-row-sub">Highest Average Rating</span>
                </div>
                <span className="v4-ov-pill tone-gold">{(clubLeaders.topRated.average_rating ?? 0).toFixed(2)}</span>
              </button>
            ) : null}
            {!clubLeaders.topScorer && !clubLeaders.topAssister && !clubLeaders.topRated && (
              <p className="muted small">Leaderboards will appear once competitive matches are played.</p>
            )}
          </div>
        </section>

        <section className="v4-glass-panel v4-mini-panel">
          <header className="v4-panel-head">
            <h3>Data Hub &amp; Form</h3>
            <button type="button" className="link small" onClick={() => onTab("an:dash")}>
              Data Hub →
            </button>
          </header>
          <div className="v4-ov-stat-grid">
            <div className="v4-ov-stat-box">
              <span>Goals / Match</span>
              <strong>{seasonRecord.played > 0 ? (seasonRecord.gf / seasonRecord.played).toFixed(2) : "0.00"}</strong>
              <small>{seasonRecord.gf} scored</small>
            </div>
            <div className="v4-ov-stat-box">
              <span>Conceded / Match</span>
              <strong>{seasonRecord.played > 0 ? (seasonRecord.ga / seasonRecord.played).toFixed(2) : "0.00"}</strong>
              <small>{seasonRecord.ga} conceded</small>
            </div>
            <div className="v4-ov-stat-box">
              <span>Upcoming Matches</span>
              <strong>{fixtures.filter((f) => f.home_goals === null).length}</strong>
              <small>Remaining scheduled</small>
            </div>
            <div className="v4-ov-stat-box">
              <span>World Competitions</span>
              <strong>Atlas</strong>
              <small>Browse foreign leagues in World</small>
            </div>
          </div>
        </section>

        <OverviewShortcuts
          title="Competition Shortcuts"
          actionLabel="World Atlas"
          actionTab="world_overview"
          onTab={onTab}
          items={[
            { label: "Fixtures & Calendar", sub: "Full season schedule", targetTab: "fixtures" },
            { label: "League Tables", sub: header.competition, targetTab: "tables" },
            { label: "Cups & Continental", sub: `${activeCups.length} active knockouts`, targetTab: "cups" },
            { label: "Data Hub", sub: "xG, opposition & stats", targetTab: "an:dash" },
          ]}
        />
      </div>
    </div>
  );
}
