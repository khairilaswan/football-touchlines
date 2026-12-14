import { useEffect, useMemo, useState } from "react";
import { api, label, money, niceDate } from "../../../api";
import Flag from "../../../intl/Flag";
import { scoutApi } from "../../../scouting/api";
import type { Overview as ScoutOverview, Row as ScoutRow, ScoutCard } from "../../../scouting/types";
import type { CareerHeader, Id, MarketView, SquadRow } from "../../../types";
import { computeTransfersPulse } from "../v4BroadcastHelpers";
import type { Tab } from "../CareerScreen";
import { OverviewBar, OverviewHero, OverviewKpiStrip, OverviewShortcuts, type OverviewKpiItem } from "./OverviewKit";

type TargetTab = "shortlist" | "reports" | "sign";
type ActivityTab = "scouting" | "deals" | "knowledge";

export default function TransfersOverview({
  header,
  refresh,
  onTab,
  onPlayer,
  onDeadlineDay,
}: {
  header: CareerHeader;
  refresh: number;
  onTab: (t: Tab) => void;
  onPlayer: (id: Id) => void;
  onDeadlineDay?: () => void;
}) {
  const [market, setMarket] = useState<MarketView | null>(null);
  const [scouting, setScouting] = useState<ScoutOverview | null>(null);
  const [shortlist, setShortlist] = useState<ScoutRow[]>([]);
  const [reports, setReports] = useState<ScoutRow[]>([]);
  const [scouts, setScouts] = useState<ScoutCard[]>([]);
  const [squad, setSquad] = useState<SquadRow[]>([]);
  const [targetTab, setTargetTab] = useState<TargetTab>("shortlist");
  const [activityTab, setActivityTab] = useState<ActivityTab>("scouting");

  useEffect(() => {
    let live = true;
    api.marketView().then((v) => live && setMarket(v)).catch(() => live && setMarket(null));
    scoutApi.overview().then((v) => live && setScouting(v)).catch(() => live && setScouting(null));
    scoutApi.shortlist().then((v) => live && setShortlist(v)).catch(() => live && setShortlist([]));
    scoutApi.reports().then((v) => live && setReports(v)).catch(() => live && setReports([]));
    scoutApi.scouts().then((v) => live && setScouts(v)).catch(() => live && setScouts([]));
    api.squad().then((v) => live && setSquad(v)).catch(() => live && setSquad([]));
    return () => {
      live = false;
    };
  }, [refresh, header.club_id]);

  const pulse = useMemo(() => (market ? computeTransfersPulse(market) : null), [market]);
  const isDeadline = header.date.endsWith("-08-31") || header.date.endsWith("-01-31");

  const liveDeals = useMemo(
    () => (market?.deals ?? []).filter((d) => d.stage !== "done" && d.stage !== "collapsed"),
    [market],
  );

  const activeScouts = useMemo(() => scouts.filter((s) => s.assignment !== null), [scouts]);

  const topSignRecs = useMemo(
    () => reports.filter((r) => r.rec === "sign" || r.rec === "consider").slice(0, 7),
    [reports],
  );

  const shownTargets = useMemo(() => {
    if (targetTab === "shortlist") return shortlist.slice(0, 7);
    if (targetTab === "sign") return topSignRecs;
    return reports.slice(0, 7);
  }, [targetTab, shortlist, reports, topSignRecs]);

  const expiringContracts = useMemo(() => {
    const yearNow = Number(header.date.slice(0, 4)) || header.season;
    return squad
      .filter((p) => {
        if (!p.contract_expires || p.loan_from) return false;
        const expYear = Number(p.contract_expires.slice(0, 4));
        return Number.isFinite(expYear) && expYear <= yearNow + 1;
      })
      .sort((a, b) => (a.contract_expires ?? "").localeCompare(b.contract_expires ?? ""));
  }, [squad, header.date, header.season]);

  const loanedOut = useMemo(() => squad.filter((p) => !!p.loaned_to), [squad]);
  const loanedIn = useMemo(() => squad.filter((p) => !!p.loan_from), [squad]);

  const topNations = useMemo(
    () => [...(scouting?.nations ?? [])].sort((a, b) => b.knowledge - a.knowledge).slice(0, 6),
    [scouting],
  );

  const kpis: OverviewKpiItem[] = useMemo(() => {
    const shortlistCount = scouting?.counts.shortlist ?? shortlist.length;
    const newReports = scouting?.counts.new_reports ?? reports.filter((r) => r.new).length;
    const assignCount = scouting?.counts.assignments ?? activeScouts.length;
    return [
      {
        id: "budget",
        label: "Transfer Budget",
        value: market ? money(market.transfer_budget) : "—",
        sub: scouting ? `${money(scouting.budget.left)} scouting budget left` : pulse?.windowLabel ?? "Market budget",
        tone: "volt",
        targetTab: "transfers",
      },
      {
        id: "wages",
        label: "Wage Headroom",
        value: market ? `${money(market.wage_room)}/wk` : "—",
        sub: market && pulse ? `${pulse.wageUsedPct}% of ${money(market.wage_budget)}/wk used` : "Weekly wage budget",
        tone: "cyan",
        meterPct: pulse?.wageUsedPct,
        targetTab: "page:contracts",
      },
      {
        id: "shortlist",
        label: "Shortlist & Reports",
        value: `${shortlistCount} tracked`,
        sub: `${newReports} new reports · ${topSignRecs.length} recommended`,
        tone: "gold",
        targetTab: "recruitment",
      },
      {
        id: "activity",
        label: "Scouting & Deals",
        value: `${assignCount} scouts`,
        sub: `${liveDeals.length} active deals · ${scouts.length} total scouts`,
        tone: "crimson",
        targetTab: liveDeals.length > 0 ? "page:deals" : "recruitment",
      },
    ];
  }, [market, scouting, shortlist.length, reports, activeScouts.length, pulse, topSignRecs.length, liveDeals.length, scouts.length]);

  const ribbon = market
    ? market.window_open && market.window_closes
      ? `WINDOW OPEN · CLOSES ${niceDate(market.window_closes, false)}`
      : `WINDOW SHUT · OPENS ${niceDate(market.window_opens, false)}`
    : "TRANSFER DESK";

  return (
    <div className="v4-portal v4-overview-page">
      {/* ==================== 1. TRANSFERS & SCOUTING HERO ==================== */}
      <OverviewHero
        className="v4-transfers-hero"
        ariaLabel="Transfers Overview"
        kicker="RECRUITMENT · SHORTLIST · SCOUTING · DEALS"
        title="Transfers Overview"
        subtitle={
          scouting
            ? `Head of Recruitment: ${scouting.head ?? "Manager-led"} · ${label(scouting.philosophy)} philosophy · ${scouting.partners.length} partner clubs`
            : `Market budgets, shortlisted targets, active scout assignments and ongoing negotiations`
        }
        ribbon={ribbon}
        ribbonLive={!!market?.window_open}
        rightExtra={
          onDeadlineDay && isDeadline ? (
            <button type="button" className="v4-cta-gloss small" onClick={onDeadlineDay}>
              🔥 Enter Deadline Day
            </button>
          ) : undefined
        }
        actions={
          <>
            <button type="button" className="v4-cta-gloss small" onClick={() => onTab("transfers")}>
              Market &amp; Bids
            </button>
            <button type="button" className="secondary v4-sec-gloss small" onClick={() => onTab("recruitment")}>
              Scouting Hub
            </button>
            <button type="button" className="secondary v4-sec-gloss small" onClick={() => onTab("page:deals")}>
              Deal Room ({liveDeals.length})
            </button>
            <button type="button" className="secondary v4-sec-gloss small" onClick={() => onTab("page:contracts")}>
              Contracts
            </button>
          </>
        }
      >
        <OverviewKpiStrip items={kpis} onTab={onTab} ariaLabel="Transfers telemetry KPIs" />
      </OverviewHero>

      {/* ==================== 2. 2-COLUMN SPLIT: SHORTLIST/REPORTS + SCOUTING/DEALS ==================== */}
      <div className="v4-portal-split">
        <section className="v4-glass-panel" aria-label="Shortlist and scout reports">
          <header className="v4-panel-head">
            <div className="v4-panel-title-wrap">
              <h3>Shortlist &amp; Targets</h3>
              <div className="v4-filter-pills" role="tablist" aria-label="Targets filter">
                <button
                  type="button"
                  className={targetTab === "shortlist" ? "active" : ""}
                  onClick={() => setTargetTab("shortlist")}
                >
                  Shortlist ({shortlist.length})
                </button>
                <button
                  type="button"
                  className={targetTab === "reports" ? "active" : ""}
                  onClick={() => setTargetTab("reports")}
                >
                  Reports ({reports.length})
                </button>
                <button
                  type="button"
                  className={targetTab === "sign" ? "active" : ""}
                  onClick={() => setTargetTab("sign")}
                >
                  Recommended ({topSignRecs.length})
                </button>
              </div>
            </div>
            <button type="button" className="link small" onClick={() => onTab("recruitment")}>
              Scouting Desk →
            </button>
          </header>

          {shownTargets.length === 0 ? (
            <p className="muted small">
              {targetTab === "shortlist"
                ? "No players shortlisted yet. Star targets in Player Search or Scouting to track them here."
                : "No scouting reports in this category yet. Assign scouts to uncover targets."}
            </p>
          ) : (
            <div className="v4-ov-list">
              {shownTargets.map((row) => {
                const p = row.player;
                const recTone =
                  row.rec === "sign" ? "tone-volt" : row.rec === "consider" ? "tone-cyan" : row.rec === "avoid" ? "tone-crimson" : "tone-gold";
                return (
                  <button key={p.id} type="button" className="v4-ov-row" onClick={() => onPlayer(p.id)}>
                    <div className="v4-ov-row-main">
                      <span className="v4-ov-pos-badge">{p.position}</span>
                      <div className="v4-ov-row-text">
                        <span className="v4-ov-row-title">{p.name}</span>
                        <span className="v4-ov-row-sub">
                          {p.club} · Age {p.age} · Val {money(p.value)} · {Math.round(row.knowledge * 100)}% known
                        </span>
                      </div>
                    </div>
                    <div className="v4-ov-row-right">
                      {row.graded && <span className="v4-ov-pill tone-gold">Grade {row.grade}</span>}
                      {row.rec_label && <span className={`v4-ov-pill ${recTone}`}>{row.rec_label}</span>}
                    </div>
                  </button>
                );
              })}
            </div>
          )}
        </section>

        <section className="v4-glass-panel" aria-label="Scouting activities and deals">
          <header className="v4-panel-head">
            <div className="v4-panel-title-wrap">
              <h3>Scouting &amp; Deal Activity</h3>
              <div className="v4-filter-pills" role="tablist" aria-label="Activity view">
                <button
                  type="button"
                  className={activityTab === "scouting" ? "active" : ""}
                  onClick={() => setActivityTab("scouting")}
                >
                  Scouts ({activeScouts.length})
                </button>
                <button
                  type="button"
                  className={activityTab === "deals" ? "active" : ""}
                  onClick={() => setActivityTab("deals")}
                >
                  Deals ({liveDeals.length})
                </button>
                <button
                  type="button"
                  className={activityTab === "knowledge" ? "active" : ""}
                  onClick={() => setActivityTab("knowledge")}
                >
                  Knowledge
                </button>
              </div>
            </div>
            <button
              type="button"
              className="link small"
              onClick={() => onTab(activityTab === "deals" ? "page:deals" : "recruitment")}
            >
              Manage →
            </button>
          </header>

          {activityTab === "scouting" && (
            <div className="v4-ov-list">
              {scouts.length === 0 ? (
                <p className="muted small">No scouts employed yet. Hire scouts in Staff to build a network.</p>
              ) : (
                scouts.slice(0, 7).map((sc) => (
                  <button key={sc.id} type="button" className="v4-ov-row" onClick={() => onTab("recruitment")}>
                    <div className="v4-ov-row-main">
                      <Flag code={sc.nationality} size={18} />
                      <div className="v4-ov-row-text">
                        <span className="v4-ov-row-title">{sc.name}</span>
                        <span className="v4-ov-row-sub">
                          {sc.assignment
                            ? `${sc.assignment.focus_text} · ${sc.assignment.watched} watched`
                            : `Available · JA ${sc.judging_ability} / JP ${sc.judging_potential}`}
                        </span>
                      </div>
                    </div>
                    <span className={`v4-ov-pill ${sc.assignment ? "tone-cyan" : "tone-gold"}`}>
                      {sc.assignment ? (sc.assignment.until ? `Until ${niceDate(sc.assignment.until, false)}` : "Active") : "Idle"}
                    </span>
                  </button>
                ))
              )}
            </div>
          )}

          {activityTab === "deals" && (
            <div className="v4-ov-list">
              {liveDeals.length === 0 ? (
                <p className="muted small">No active transfer or loan negotiations right now.</p>
              ) : (
                liveDeals.slice(0, 7).map((d) => (
                  <button key={d.id} type="button" className="v4-ov-row" onClick={() => onTab("transfers")}>
                    <div className="v4-ov-row-main">
                      <span className={`v4-ov-pill ${d.incoming ? "tone-volt" : "tone-gold"}`}>
                        {d.incoming ? "IN" : "OUT"}
                      </span>
                      <div className="v4-ov-row-text">
                        <span className="v4-ov-row-title">{d.player_name}</span>
                        <span className="v4-ov-row-sub">
                          {d.from_name} → {d.to_name} · {money(d.offer.fee)}
                        </span>
                      </div>
                    </div>
                    <span className="v4-ov-pill tone-cyan">{label(d.stage)}</span>
                  </button>
                ))
              )}
            </div>
          )}

          {activityTab === "knowledge" && (
            <div className="v4-ov-bars">
              {topNations.length === 0 ? (
                <p className="muted small">Scouting knowledge map will populate as scouts cover regions.</p>
              ) : (
                topNations.map((n) => (
                  <OverviewBar
                    key={n.code}
                    label={`${n.name} (${n.players_known})`}
                    pct={n.knowledge <= 1 ? n.knowledge * 100 : n.knowledge}
                  />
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
            <h3>Contracts &amp; Loans</h3>
            <button type="button" className="link small" onClick={() => onTab("page:contracts")}>
              Contracts →
            </button>
          </header>
          <div className="v4-ov-stat-grid">
            <div className="v4-ov-stat-box">
              <span>Expiring Soon</span>
              <strong>{expiringContracts.length}</strong>
              <small>Contracts within 12–18m</small>
            </div>
            <div className="v4-ov-stat-box">
              <span>Loan Army</span>
              <strong>{loanedOut.length} out · {loanedIn.length} in</strong>
              <small>Active loan spells</small>
            </div>
          </div>
          {expiringContracts.length > 0 && (
            <div className="v4-ov-list" style={{ marginTop: 8 }}>
              {expiringContracts.slice(0, 2).map((p) => (
                <button key={p.id} type="button" className="v4-ov-row" onClick={() => onPlayer(p.id)}>
                  <span className="v4-ov-row-title">{p.name}</span>
                  <span className="v4-ov-pill tone-gold">{p.contract_expires ? niceDate(p.contract_expires, false) : "Soon"}</span>
                </button>
              ))}
            </div>
          )}
        </section>

        <section className="v4-glass-panel v4-mini-panel">
          <header className="v4-panel-head">
            <h3>Recruitment Performance</h3>
            <button type="button" className="link small" onClick={() => onTab("recruitment")}>
              KPIs →
            </button>
          </header>
          <div className="v4-ov-stat-grid">
            <div className="v4-ov-stat-box">
              <span>Season Signings</span>
              <strong>{scouting?.kpis.signings ?? 0}</strong>
              <small>{scouting?.kpis.verdict || "No signings graded yet"}</small>
            </div>
            <div className="v4-ov-stat-box">
              <span>Net Instalments</span>
              <strong>{pulse ? money(pulse.netInstallments) : "£0"}</strong>
              <small>
                {scouting ? `${scouting.partners.length} partners · ${scouting.school_finds.length} finds` : "Transfer balance"}
              </small>
            </div>
          </div>
        </section>

        <OverviewShortcuts
          title="Transfer Shortcuts"
          actionLabel="Market"
          actionTab="transfers"
          onTab={onTab}
          items={[
            { label: "Market & Bids", sub: market?.window_open ? "Window open" : "Pre-contracts & search", targetTab: "transfers" },
            { label: "Scouting Hub", sub: `${activeScouts.length} active assignments`, targetTab: "recruitment" },
            { label: "Deal Room", sub: `${liveDeals.length} active negotiations`, targetTab: "page:deals" },
            { label: "Loans & Contracts", sub: `${expiringContracts.length} expiring · ${loanedOut.length} loaned`, targetTab: "page:loans" },
          ]}
        />
      </div>
    </div>
  );
}
