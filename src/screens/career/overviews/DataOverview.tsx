import { useEffect, useMemo, useState } from "react";
import { anApi } from "../../../analytics/api";
import { AskBox, PanelCard } from "../../../analytics/AnalyticsScreen";
import type { Dashboard, SectionView } from "../../../analytics/types";
import "../../../analytics/analytics.css";
import { api, niceDate, scoreText } from "../../../api";
import { statApi } from "../../../statlab/api";
import type { StatLabView } from "../../../statlab/types";
import "../../../statlab/statlab.css";
import type { CareerHeader, FixtureRow, Id, LeagueStats, OppositionReport } from "../../../types";
import type { Tab } from "../CareerScreen";
import { OverviewHero, OverviewKpiStrip, OverviewShortcuts, type OverviewKpiItem } from "./OverviewKit";

type ChartTab = "latest" | "team" | "pins";
type IntelTab = "insights" | "opposition" | "alerts";

export default function DataOverview({
  header,
  refresh,
  onTab,
  onPlayer,
  onOpenAnalytics,
}: {
  header: CareerHeader;
  refresh: number;
  onTab: (t: Tab) => void;
  onPlayer: (id: Id) => void;
  onOpenAnalytics: (section: string, tab: string, args: Record<string, unknown>) => void;
}) {
  const [dashboard, setDashboard] = useState<Dashboard | null>(null);
  const [teamSection, setTeamSection] = useState<SectionView | null>(null);
  const [statLab, setStatLab] = useState<StatLabView | null>(null);
  const [fixtures, setFixtures] = useState<FixtureRow[]>([]);
  const [leagueStats, setLeagueStats] = useState<LeagueStats | null>(null);
  const [oppReport, setOppReport] = useState<OppositionReport | null>(null);

  const [chartTab, setChartTab] = useState<ChartTab>("latest");
  const [intelTab, setIntelTab] = useState<IntelTab>("insights");

  const next = header.next_fixture;
  const oppId = next ? (next.home_id === header.club_id ? next.away_id : next.home_id) : null;

  useEffect(() => {
    let live = true;
    anApi.dashboard().then((v) => live && setDashboard(v)).catch(() => live && setDashboard(null));
    anApi.section("team", "", {}).then((v) => live && setTeamSection(v)).catch(() => live && setTeamSection(null));
    statApi.view().then((v) => live && setStatLab(v)).catch(() => live && setStatLab(null));
    api.clubFixtures().then((v) => live && setFixtures(v)).catch(() => live && setFixtures([]));
    api.leagueStats(header.competition_id).then((v) => live && setLeagueStats(v)).catch(() => live && setLeagueStats(null));
    if (oppId) {
      api.oppositionReport(oppId).then((v) => live && setOppReport(v)).catch(() => live && setOppReport(null));
    } else {
      setOppReport(null);
    }
    return () => {
      live = false;
    };
  }, [refresh, header.club_id, header.competition_id, oppId]);

  const seasonStats = useMemo(() => {
    let played = 0;
    let w = 0;
    let d = 0;
    let l = 0;
    let gf = 0;
    let ga = 0;
    let cs = 0;
    let last: FixtureRow | null = null;
    for (const f of fixtures) {
      if (f.home_goals === null || f.away_goals === null) continue;
      played++;
      last = f;
      const mine = f.home_id === header.club_id ? f.home_goals : f.away_goals;
      const theirs = f.home_id === header.club_id ? f.away_goals : f.home_goals;
      gf += mine;
      ga += theirs;
      if (theirs === 0) cs++;
      if (mine > theirs) w++;
      else if (mine < theirs) l++;
      else d++;
    }
    const pts = w * 3 + d;
    return {
      played,
      w,
      d,
      l,
      gf,
      ga,
      cs,
      ppg: played > 0 ? (pts / played).toFixed(2) : "0.00",
      gfPerGame: played > 0 ? (gf / played).toFixed(2) : "0.00",
      gaPerGame: played > 0 ? (ga / played).toFixed(2) : "0.00",
      last,
    };
  }, [fixtures, header.club_id]);

  const alerts = dashboard?.alerts ?? [];
  const triggeredAlerts = useMemo(() => alerts.filter((a) => a.on), [alerts]);
  const pins = dashboard?.pins ?? [];
  const insights = useMemo(() => (statLab?.insights ?? []).slice(0, 6), [statLab]);

  const summaryPanels = useMemo(() => (dashboard?.summary ?? []).slice(0, 2), [dashboard]);
  const teamPanels = useMemo(() => (teamSection?.panels ?? []).slice(0, 2), [teamSection]);

  const firstSummaryTile = useMemo(() => {
    for (const p of dashboard?.summary ?? []) {
      if (p.chart.type === "tiles" && p.chart.tiles.length > 0) {
        return p.chart.tiles[0];
      }
    }
    return null;
  }, [dashboard]);

  const clubPerformers = useMemo(() => {
    const mine = (leagueStats?.players ?? []).filter((p) => p.club_id === header.club_id);
    const pool = mine.length > 0 ? mine : leagueStats?.players ?? [];
    const rated = [...pool]
      .filter((p) => p.apps > 0 && p.average_rating !== null)
      .sort((a, b) => (b.average_rating ?? 0) - (a.average_rating ?? 0))[0] ?? null;
    const scorer = [...pool].sort((a, b) => b.goals - a.goals)[0] ?? null;
    const creator = [...pool].sort((a, b) => b.assists - a.assists)[0] ?? null;
    return { rated, scorer, creator, isClubOnly: mine.length > 0 };
  }, [leagueStats, header.club_id]);

  const kpis: OverviewKpiItem[] = useMemo(() => {
    const analyst = dashboard?.analyst;
    const last = seasonStats.last;
    const lastOpp = last ? (last.home_id === header.club_id ? last.away : last.home) : null;
    return [
      {
        id: "season-output",
        label: "Scoring & PPG",
        value: `${seasonStats.ppg} PPG`,
        sub: `${seasonStats.gfPerGame} GF/G · ${seasonStats.gaPerGame} GA/G · ${seasonStats.cs} clean sheets`,
        tone: "volt",
        targetTab: "an:team",
      },
      {
        id: "latest-match",
        label: firstSummaryTile ? firstSummaryTile.label : "Latest Match",
        value: firstSummaryTile ? firstSummaryTile.value : last ? scoreText(last) : "Pre-Season",
        sub: firstSummaryTile?.detail ?? (last && lastOpp ? `vs ${lastOpp} (${niceDate(last.date, false)})` : "Awaiting match data"),
        tone: "cyan",
        targetTab: "an:match",
      },
      {
        id: "analyst-dept",
        label: "Analytics Depth",
        value: analyst ? `Lv ${analyst.level}` : `${statLab?.this_season ?? seasonStats.played} games`,
        sub: analyst ? `${analyst.tier} · ${pins.length} pinned · ${insights.length} insights` : "Tracked match dataset",
        tone: "gold",
        targetTab: "stats",
      },
      {
        id: "alerts",
        label: "Analyst Alerts",
        value: `${triggeredAlerts.length} active`,
        sub: alerts.length > 0 ? `${alerts.length} watches monitored after matches` : "Configure automated watches",
        tone: "crimson",
        targetTab: "an:dash",
      },
    ];
  }, [dashboard, seasonStats, firstSummaryTile, header.club_id, statLab, pins.length, insights.length, triggeredAlerts.length, alerts.length]);

  const analyst = dashboard?.analyst;
  const ribbon =
    triggeredAlerts.length > 0
      ? `⚠ ${triggeredAlerts.length} ALERT${triggeredAlerts.length > 1 ? "S" : ""} TRIGGERED`
      : analyst
        ? `${analyst.tier.toUpperCase()} · LV ${analyst.level}`
        : "DATA LAB LIVE";

  return (
    <div className="v4-portal v4-overview-page">
      {/* ==================== 1. DATA & ANALYTICS BROADCAST HERO ==================== */}
      <OverviewHero
        ariaLabel="Data Overview"
        kicker={`DATA & ANALYTICS · ${analyst ? `${analyst.analysts} ANALYST${analyst.analysts === 1 ? "" : "S"}` : "PERFORMANCE LAB"}`}
        title="Data Overview"
        subtitle={
          analyst
            ? `Head Analyst: ${analyst.head ?? "Unassigned"} · ${statLab?.this_season ?? seasonStats.played} matches logged this season${analyst.next ? ` · ${analyst.next}` : ""}`
            : `Match xG telemetry, tactical fingerprints, player radars, opposition briefs and automated analyst alerts`
        }
        ribbon={ribbon}
        ribbonLive={triggeredAlerts.length > 0}
        actions={
          <>
            <button type="button" className="v4-cta-gloss small" onClick={() => onTab("an:match")}>
              Match Analysis
            </button>
            <button type="button" className="secondary v4-sec-gloss small" onClick={() => onTab("an:team")}>
              Team &amp; xG
            </button>
            <button type="button" className="secondary v4-sec-gloss small" onClick={() => onTab("an:player")}>
              Player Radars
            </button>
            <button type="button" className="secondary v4-sec-gloss small" onClick={() => onTab("comp_analysis")}>
              Competition Analysis
            </button>
            <button type="button" className="secondary v4-sec-gloss small" onClick={() => onTab("stats")}>
              Stat Finder
            </button>
          </>
        }
      >
        <OverviewKpiStrip items={kpis} onTab={onTab} ariaLabel="Data analytics KPIs" />
        <div className="v4-ov-ask-wrap">
          <AskBox compact onPlayer={onPlayer} onOpen={onOpenAnalytics} />
        </div>
      </OverviewHero>

      {/* ==================== 2. 2-COLUMN SPLIT: LIVE CHARTS + INTELLIGENCE BRIEF ==================== */}
      <div className="v4-portal-split">
        <section className="v4-glass-panel" aria-label="Live visual analytics">
          <header className="v4-panel-head">
            <div className="v4-panel-title-wrap">
              <h3>Visual Analytics</h3>
              <div className="v4-filter-pills" role="tablist" aria-label="Analytics charts">
                <button
                  type="button"
                  className={chartTab === "latest" ? "active" : ""}
                  onClick={() => setChartTab("latest")}
                >
                  Summary ({summaryPanels.length})
                </button>
                <button
                  type="button"
                  className={chartTab === "team" ? "active" : ""}
                  onClick={() => setChartTab("team")}
                >
                  Team &amp; xG ({teamPanels.length})
                </button>
                <button
                  type="button"
                  className={chartTab === "pins" ? "active" : ""}
                  onClick={() => setChartTab("pins")}
                >
                  Pinned ({pins.length})
                </button>
              </div>
            </div>
            <button
              type="button"
              className="link small"
              onClick={() => onTab(chartTab === "team" ? "an:team" : chartTab === "pins" ? "an:dash" : "an:match")}
            >
              Full Report →
            </button>
          </header>

          <div className="v4-ov-charts">
            {chartTab === "latest" &&
              (summaryPanels.length === 0 ? (
                <p className="muted small">Play matches to generate live xG, shot map, and summary analytics charts.</p>
              ) : (
                summaryPanels.map((p) => (
                  <PanelCard key={`sum-${p.key}`} p={{ ...p, size: "xl" }} onPlayer={onPlayer} />
                ))
              ))}

            {chartTab === "team" &&
              (teamPanels.length === 0 ? (
                <p className="muted small">Team xG tables and style fingerprints will populate once fixtures are played.</p>
              ) : (
                teamPanels.map((p) => (
                  <PanelCard key={`team-${p.key}`} p={{ ...p, size: "xl" }} onPlayer={onPlayer} />
                ))
              ))}

            {chartTab === "pins" &&
              (pins.length === 0 ? (
                <p className="muted small">
                  No panels pinned yet. Click 📌 on any chart in Match, Team, Player, or FSW Insights to keep it live here.
                </p>
              ) : (
                pins.slice(0, 2).map(([pin, p]) => (
                  <PanelCard
                    key={`pin-${pin.id}`}
                    p={{ ...p, size: "xl" }}
                    onPlayer={onPlayer}
                    extra={
                      <button
                        type="button"
                        className="an-icon"
                        data-tip="Open source report"
                        onClick={() => onOpenAnalytics(pin.section, pin.tab, (pin.args as Record<string, unknown>) ?? {})}
                      >
                        ↗
                      </button>
                    }
                  />
                ))
              ))}
          </div>
        </section>

        <section className="v4-glass-panel" aria-label="Insights, opposition report and alerts">
          <header className="v4-panel-head">
            <div className="v4-panel-title-wrap">
              <h3>Intelligence Brief</h3>
              <div className="v4-filter-pills" role="tablist" aria-label="Intelligence tabs">
                <button
                  type="button"
                  className={intelTab === "insights" ? "active" : ""}
                  onClick={() => setIntelTab("insights")}
                >
                  Insights ({insights.length})
                </button>
                <button
                  type="button"
                  className={intelTab === "opposition" ? "active" : ""}
                  onClick={() => setIntelTab("opposition")}
                >
                  Opposition
                </button>
                <button
                  type="button"
                  className={intelTab === "alerts" ? "active" : ""}
                  onClick={() => setIntelTab("alerts")}
                >
                  Alerts ({triggeredAlerts.length}/{alerts.length})
                </button>
              </div>
            </div>
            <button
              type="button"
              className="link small"
              onClick={() => onTab(intelTab === "opposition" ? "an:opposition" : intelTab === "alerts" ? "an:dash" : "stats")}
            >
              Open →
            </button>
          </header>

          {intelTab === "insights" && (
            <div className="v4-ov-list">
              {insights.length === 0 ? (
                <p className="muted small">Notable streaks, tactical patterns, and stat anomalies will appear as matches accumulate.</p>
              ) : (
                insights.map((ins) => (
                  <button key={ins.id} type="button" className="v4-ov-row" onClick={() => onTab("stats")}>
                    <div className="v4-ov-row-text">
                      <span className="v4-ov-row-title">{ins.headline}</span>
                      <span className="v4-ov-row-sub">{ins.detail}</span>
                    </div>
                    <span className={`v4-ov-pill ${ins.tone === "good" ? "tone-volt" : "tone-crimson"}`}>
                      {ins.n}m
                    </span>
                  </button>
                ))
              )}
            </div>
          )}

          {intelTab === "opposition" && (
            <div className="v4-ov-list">
              {!oppReport ? (
                <p className="muted small">No upcoming opponent analyst report available yet.</p>
              ) : (
                <>
                  <div className="v4-ov-stat-grid">
                    <div className="v4-ov-stat-box">
                      <span>Next Opponent</span>
                      <strong>{oppReport.name}</strong>
                      <small>{oppReport.formation}{oppReport.style ? ` · ${oppReport.style}` : ""}</small>
                    </div>
                    <div className="v4-ov-stat-box">
                      <span>Approach &amp; Press</span>
                      <strong>{oppReport.mentality}</strong>
                      <small>{oppReport.pressing || oppReport.form}</small>
                    </div>
                  </div>
                  {oppReport.weaknesses.slice(0, 3).map((w, idx) => (
                    <div key={`w-${idx}`} className="v4-ov-row">
                      <div className="v4-ov-row-text">
                        <span className="v4-ov-row-title">{w}</span>
                        <span className="v4-ov-row-sub">Exploitable weakness</span>
                      </div>
                      <span className="v4-ov-pill tone-volt">Edge</span>
                    </div>
                  ))}
                  {oppReport.strengths.slice(0, 2).map((s, idx) => (
                    <div key={`s-${idx}`} className="v4-ov-row">
                      <div className="v4-ov-row-text">
                        <span className="v4-ov-row-title">{s}</span>
                        <span className="v4-ov-row-sub">Key opposition threat</span>
                      </div>
                      <span className="v4-ov-pill tone-crimson">Threat</span>
                    </div>
                  ))}
                  {oppReport.advice[0] && (
                    <p className="muted small" style={{ margin: "4px 0 0" }}>
                      <strong>Analyst note:</strong> {oppReport.advice[0]}
                    </p>
                  )}
                </>
              )}
            </div>
          )}

          {intelTab === "alerts" && (
            <div className="v4-ov-list">
              {alerts.length === 0 ? (
                <p className="muted small">No automated watches set. Open the Analyst Dashboard to monitor form drops, xG dips, or workload spikes.</p>
              ) : (
                alerts.map((a) => (
                  <button key={a.id} type="button" className="v4-ov-row" onClick={() => onTab("an:dash")}>
                    <div className="v4-ov-row-text">
                      <span className="v4-ov-row-title">{a.text}</span>
                      <span className="v4-ov-row-sub">{a.status}</span>
                    </div>
                    <span className={`v4-ov-pill ${a.on ? "tone-crimson" : "tone-cyan"}`}>
                      {a.on ? "Triggered" : "Watching"}
                    </span>
                  </button>
                ))
              )}
            </div>
          )}
        </section>
      </div>

      {/* ==================== 3. LOWER BROADCAST RAIL ==================== */}
      <div className="v4-lower-grid">
        <section className="v4-glass-panel v4-mini-panel">
          <header className="v4-panel-head">
            <h3>{clubPerformers.isClubOnly ? "Top Club Performers" : "Competition Standouts"}</h3>
            <button type="button" className="link small" onClick={() => onTab("an:player")}>
              Player Data →
            </button>
          </header>
          <div className="v4-ov-list">
            {clubPerformers.rated && (
              <button type="button" className="v4-ov-row" onClick={() => onPlayer(clubPerformers.rated!.player_id)}>
                <div className="v4-ov-row-text">
                  <span className="v4-ov-row-title">{clubPerformers.rated.name}</span>
                  <span className="v4-ov-row-sub">Highest Avg Rating · {clubPerformers.rated.apps} apps</span>
                </div>
                <span className="v4-ov-pill tone-volt">{(clubPerformers.rated.average_rating ?? 0).toFixed(2)}</span>
              </button>
            )}
            {clubPerformers.scorer && (
              <button type="button" className="v4-ov-row" onClick={() => onPlayer(clubPerformers.scorer!.player_id)}>
                <div className="v4-ov-row-text">
                  <span className="v4-ov-row-title">{clubPerformers.scorer.name}</span>
                  <span className="v4-ov-row-sub">Leading Goalscorer</span>
                </div>
                <span className="v4-ov-pill tone-cyan">{clubPerformers.scorer.goals} G</span>
              </button>
            )}
            {clubPerformers.creator && (
              <button type="button" className="v4-ov-row" onClick={() => onPlayer(clubPerformers.creator!.player_id)}>
                <div className="v4-ov-row-text">
                  <span className="v4-ov-row-title">{clubPerformers.creator.name}</span>
                  <span className="v4-ov-row-sub">Leading Creator</span>
                </div>
                <span className="v4-ov-pill tone-gold">{clubPerformers.creator.assists} A</span>
              </button>
            )}
            {!clubPerformers.rated && !clubPerformers.scorer && !clubPerformers.creator && (
              <p className="muted small">Player statistical leaders will appear once competitive fixtures are played.</p>
            )}
          </div>
        </section>

        <section className="v4-glass-panel v4-mini-panel">
          <header className="v4-panel-head">
            <h3>Dataset &amp; Saved Queries</h3>
            <button type="button" className="link small" onClick={() => onTab("page:analytics")}>
              Season Review →
            </button>
          </header>
          <div className="v4-ov-stat-grid">
            <div className="v4-ov-stat-box">
              <span>This Season</span>
              <strong>{statLab?.this_season ?? seasonStats.played}</strong>
              <small>Matches analysed</small>
            </div>
            <div className="v4-ov-stat-box">
              <span>Career Dataset</span>
              <strong>{statLab?.total ?? seasonStats.played}</strong>
              <small>{statLab?.saved.length ?? 0} saved Stat Finder queries</small>
            </div>
          </div>
          {statLab && statLab.saved.length > 0 && (
            <div className="v4-ov-list" style={{ marginTop: 8 }}>
              {statLab.saved.slice(0, 2).map((sq) => (
                <button key={sq.id} type="button" className="v4-ov-row" onClick={() => onTab("stats")}>
                  <span className="v4-ov-row-title">{sq.name}</span>
                  <span className="v4-ov-pill tone-cyan">{sq.n}m</span>
                </button>
              ))}
            </div>
          )}
        </section>

        <OverviewShortcuts
          title="Data Shortcuts"
          actionLabel="Dashboard"
          actionTab="an:dash"
          onTab={onTab}
          items={[
            { label: "Competition Analysis", sub: "Opta-style league & cup stats", targetTab: "comp_analysis" },
            { label: "Club & Squad Data", sub: "Age, wages, ROI & injuries", targetTab: "an:club" },
            { label: "FSW Insights", sub: "States, morale & talk impact", targetTab: "an:fsw" },
            { label: "Alerts & Pinboard", sub: `${alerts.length} watches · ${pins.length} pins`, targetTab: "an:dash" },
          ]}
        />
      </div>
    </div>
  );
}
