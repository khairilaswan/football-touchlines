import { useEffect, useMemo, useState } from "react";
import { api, money } from "../../../api";
import { boardApi } from "../../../board/api";
import type { BoardView } from "../../../board/types";
import Crest from "../../../components/Crest";
import { facilitiesApi } from "../../../facilities/api";
import type { ClubInfo, FacilitiesView } from "../../../facilities/types";
import type { CommercialView } from "../../../officeTypes";
import { staffApi } from "../../../staffing/api";
import type { StaffView } from "../../../staffing/types";
import type { CareerHeader, FinanceView, HistoryView } from "../../../types";
import type { Tab } from "../CareerScreen";
import { OverviewBar, OverviewHero, OverviewKpiStrip, OverviewShortcuts, type OverviewKpiItem } from "./OverviewKit";

export default function ClubOverview({
  header,
  refresh,
  onTab,
}: {
  header: CareerHeader;
  refresh: number;
  onTab: (t: Tab) => void;
}) {
  const [info, setInfo] = useState<ClubInfo | null>(null);
  const [finances, setFinances] = useState<FinanceView | null>(null);
  const [commercial, setCommercial] = useState<CommercialView | null>(null);
  const [staff, setStaff] = useState<StaffView | null>(null);
  const [facilities, setFacilities] = useState<FacilitiesView | null>(null);
  const [board, setBoard] = useState<BoardView | null>(null);
  const [history, setHistory] = useState<HistoryView[]>([]);

  useEffect(() => {
    let live = true;
    facilitiesApi.info().then((v) => live && setInfo(v)).catch(() => live && setInfo(null));
    api.finances().then((v) => live && setFinances(v)).catch(() => live && setFinances(null));
    api.commercialView().then((v) => live && setCommercial(v)).catch(() => live && setCommercial(null));
    staffApi.view().then((v) => live && setStaff(v)).catch(() => live && setStaff(null));
    facilitiesApi.view().then((v) => live && setFacilities(v)).catch(() => live && setFacilities(null));
    boardApi.view().then((v) => live && setBoard(v)).catch(() => live && setBoard(null));
    api.history().then((v) => live && setHistory(v)).catch(() => live && setHistory([]));
    return () => {
      live = false;
    };
  }, [refresh, header.club_id]);

  const totalStaff = useMemo(
    () => (staff?.departments ?? []).reduce((s, d) => s + d.staff.length, 0),
    [staff],
  );

  const totalStaffLimit = useMemo(
    () => (staff?.slots ?? []).reduce((s, sl) => s + sl.limit, 0),
    [staff],
  );

  const avgFacilityLevel = useMemo(() => {
    const list = facilities?.facilities ?? [];
    if (!list.length) return 0;
    return list.reduce((s, f) => s + f.level, 0) / list.length;
  }, [facilities]);

  const activeSponsors = useMemo(
    () => (commercial?.slots ?? []).filter((s) => s.current !== null),
    [commercial],
  );

  const pendingSponsorOffers = useMemo(
    () => (commercial?.slots ?? []).reduce((sum, s) => sum + s.offers.length, 0),
    [commercial],
  );

  const coreFacilities = useMemo(() => {
    const order = new Set(["stadium", "pitch", "training_ground", "medical_centre", "gym", "locker_room"]);
    return (facilities?.facilities ?? []).filter((f) => order.has(f.kind)).slice(0, 6);
  }, [facilities]);

  const kpis: OverviewKpiItem[] = useMemo(() => {
    const bal = finances?.balance ?? header.balance;
    const weeklyWages = finances ? finances.player_wages_weekly + finances.staff_wages_weekly : 0;
    const situations = facilities?.situations.length ?? 0;
    const projects = facilities?.projects.length ?? 0;
    const conf = Math.round(board?.confidence ?? header.board_confidence);
    return [
      {
        id: "balance",
        label: "Club Balance",
        value: money(bal),
        sub: finances ? `Wages ${money(weeklyWages)}/wk · Budget ${money(finances.transfer_budget)}` : "Bank & budgets",
        tone: "volt",
        targetTab: "club",
      },
      {
        id: "staff-count",
        label: "Backroom Staff",
        value: totalStaffLimit > 0 ? `${totalStaff} / ${totalStaffLimit}` : `${totalStaff} staff`,
        sub: staff ? `${staff.departments.length} depts · ${staff.expiring} expiring` : "Coaching, medical & scouting",
        tone: "cyan",
        targetTab: "staff",
      },
      {
        id: "facilities",
        label: "Facilities",
        value: avgFacilityLevel > 0 ? `Lv ${avgFacilityLevel.toFixed(1)}` : "Inspect",
        sub:
          situations > 0
            ? `${situations} urgent situation${situations > 1 ? "s" : ""} · ${projects} upgrading`
            : `${projects} upgrade${projects === 1 ? "" : "s"} · ${facilities?.satellites?.length ?? 0} abroad`,
        tone: "gold",
        targetTab: "facilities",
      },
      {
        id: "board",
        label: "Board Confidence",
        value: `${conf}%`,
        sub: board ? `${board.security} · ${board.objectives.length} season targets` : `Expected ${header.expected_position}th`,
        tone: "crimson",
        targetTab: "board",
      },
    ];
  }, [finances, header, totalStaff, totalStaffLimit, staff, avgFacilityLevel, facilities, board]);

  const stadiumName = info?.stadium?.name ?? finances?.stadium ?? "Club Stadium";
  const stadiumCap = info?.stadium?.capacity ?? finances?.capacity ?? 0;
  const confRibbon = board ? `BOARD: ${board.security.toUpperCase()} · ${Math.round(board.confidence)}%` : `BOARD CONFIDENCE · ${Math.round(header.board_confidence)}%`;

  return (
    <div className="v4-portal v4-overview-page">
      {/* ==================== 1. CLUB IDENTITY & BOARD HERO ==================== */}
      <OverviewHero
        ariaLabel="Club Overview"
        kicker={`${info?.country ? `${info.country} · ` : ""}${header.competition} · FOUNDED ${info?.founded ?? "—"}`}
        title={info?.name ?? header.club}
        subtitle={`${info?.nickname ? `“${info.nickname}” · ` : ""}${stadiumName}${stadiumCap ? ` (${stadiumCap.toLocaleString()} cap)` : ""}${finances?.owner_name ? ` · Owner: ${finances.owner_name}` : ""}`}
        ribbon={confRibbon}
        ribbonLive={board?.stage === "warned" || board?.stage === "ultimatum"}
        leading={
          <Crest
            club={header.club_id}
            seed={header.kit.crest}
            primary={header.kit.primary}
            secondary={header.kit.secondary}
            code={header.kit.code}
            size={56}
          />
        }
        actions={
          <>
            <button type="button" className="v4-cta-gloss small" onClick={() => onTab("board")}>
              Board &amp; Vision
            </button>
            <button type="button" className="secondary v4-sec-gloss small" onClick={() => onTab("club")}>
              Finances &amp; Sponsors
            </button>
            <button type="button" className="secondary v4-sec-gloss small" onClick={() => onTab("staff")}>
              Staff ({totalStaff})
            </button>
            <button type="button" className="secondary v4-sec-gloss small" onClick={() => onTab("facilities")}>
              Facilities
            </button>
            <button type="button" className="secondary v4-sec-gloss small" onClick={() => onTab("info")}>
              Club Info
            </button>
          </>
        }
      >
        <OverviewKpiStrip items={kpis} onTab={onTab} ariaLabel="Club telemetry KPIs" />
      </OverviewHero>

      {/* ==================== 2. 2-COLUMN SPLIT: FINANCES/COMMERCIAL + STAFF/FACILITIES ==================== */}
      <div className="v4-portal-split is-even">
        <section className="v4-glass-panel" aria-label="Finances and commercial summary">
          <header className="v4-panel-head">
            <div className="v4-panel-title-wrap">
              <h3>Finances &amp; Commercial</h3>
              {pendingSponsorOffers > 0 && (
                <span className="v4-ov-pill tone-volt">{pendingSponsorOffers} Sponsor Offer{pendingSponsorOffers > 1 ? "s" : ""}</span>
              )}
            </div>
            <button type="button" className="link small" onClick={() => onTab("club")}>
              Finances →
            </button>
          </header>

          <div className="v4-ov-stat-grid">
            <div className="v4-ov-stat-box">
              <span>Transfer Budget</span>
              <strong>{finances ? money(finances.transfer_budget) : "—"}</strong>
              <small>Available for deals</small>
            </div>
            <div className="v4-ov-stat-box">
              <span>Weekly Wage Bill</span>
              <strong>{finances ? money(finances.player_wages_weekly + finances.staff_wages_weekly) : "—"}</strong>
              <small>
                {finances ? `Budget ${money(finances.wage_budget_weekly)}/wk` : "Players + Staff"}
              </small>
            </div>
            <div className="v4-ov-stat-box">
              <span>Sponsorship Income</span>
              <strong>{commercial ? `${money(commercial.weekly_sponsorship)}/wk` : "—"}</strong>
              <small>{activeSponsors.length} active deals · Shop {commercial ? `${money(commercial.weekly_shop)}/wk` : "—"}</small>
            </div>
            <div className="v4-ov-stat-box">
              <span>Stadium Attendance</span>
              <strong>{info?.attendance ? `${Math.round(info.attendance.fill_pct)}%` : "—"}</strong>
              <small>
                {info?.attendance && info.attendance.average > 0
                  ? `${Math.round(info.attendance.average).toLocaleString()} avg crowd`
                  : `Ticket ${finances ? money(finances.ticket_price) : "—"}`}
              </small>
            </div>
          </div>

          {finances && (
            <>
              <div className="v4-ov-subhead">
                <span>Weekly Wage Breakdown</span>
              </div>
              <div className="v4-ov-bars">
                <OverviewBar
                  label="Player Wages"
                  pct={finances.wage_budget_weekly > 0 ? (finances.player_wages_weekly / finances.wage_budget_weekly) * 100 : 0}
                  valueText={money(finances.player_wages_weekly)}
                />
                <OverviewBar
                  label="Staff Wages"
                  pct={finances.wage_budget_weekly > 0 ? (finances.staff_wages_weekly / finances.wage_budget_weekly) * 100 : 0}
                  valueText={money(finances.staff_wages_weekly)}
                  tone="gold"
                />
              </div>
            </>
          )}
        </section>

        <section className="v4-glass-panel" aria-label="Staff departments and facilities">
          <header className="v4-panel-head">
            <h3>Staff &amp; Facilities</h3>
            <button type="button" className="link small" onClick={() => onTab("facilities")}>
              Facilities →
            </button>
          </header>

          <div className="v4-ov-subhead">
            <span>Staff by Department ({totalStaff})</span>
            <button type="button" className="link small" onClick={() => onTab("staff")}>
              Staff List →
            </button>
          </div>
          {staff && staff.departments.length > 0 ? (
            <div className="v4-ov-list">
              {staff.departments.map((dept) => (
                <button key={dept.department} type="button" className="v4-ov-row" onClick={() => onTab("staff")}>
                  <div className="v4-ov-row-text">
                    <span className="v4-ov-row-title">{dept.title}</span>
                    <span className="v4-ov-row-sub">Strength {Math.round(dept.strength)} · Ranked #{dept.rank} of {dept.clubs}</span>
                  </div>
                  <span className="v4-ov-pill tone-cyan">{dept.staff.length} staff</span>
                </button>
              ))}
            </div>
          ) : (
            <p className="muted small">Staff roster summary unavailable.</p>
          )}

          <div className="v4-ov-subhead">
            <span>Core Facilities ({facilities?.facilities.length ?? 0})</span>
            {facilities && <span>Upkeep {money(facilities.upkeep_weekly)}/wk</span>}
          </div>
          {coreFacilities.length > 0 ? (
            <div className="v4-ov-bars">
              {coreFacilities.map((f) => (
                <OverviewBar
                  key={f.kind}
                  label={`${f.name} (${f.condition_word})`}
                  pct={Math.min(100, (f.level / 10) * 100)}
                  valueText={`Lv ${f.level}`}
                  tone={f.condition < 0.5 ? "crimson" : f.condition < 0.72 ? "gold" : "default"}
                />
              ))}
            </div>
          ) : (
            <p className="muted small">Facilities details will appear once loaded.</p>
          )}
        </section>
      </div>

      {/* ==================== 3. LOWER BROADCAST RAIL ==================== */}
      <div className="v4-lower-grid">
        <section className="v4-glass-panel v4-mini-panel">
          <header className="v4-panel-head">
            <h3>Board Objectives</h3>
            <button type="button" className="link small" onClick={() => onTab("board")}>
              Board →
            </button>
          </header>
          {board && board.objectives.length > 0 ? (
            <div className="v4-ov-list">
              {board.objectives.slice(0, 4).map((obj) => (
                <button key={obj.id} type="button" className="v4-ov-row" onClick={() => onTab("board")}>
                  <div className="v4-ov-row-text">
                    <span className="v4-ov-row-title">{obj.title}</span>
                    <span className="v4-ov-row-sub">{obj.progress || obj.importance_label}</span>
                  </div>
                  <span
                    className={`v4-ov-pill ${
                      obj.status === "met" || obj.status === "on_course"
                        ? "tone-volt"
                        : obj.status === "failed" || obj.status === "at_risk"
                          ? "tone-crimson"
                          : "tone-gold"
                    }`}
                  >
                    {obj.status_label}
                  </span>
                </button>
              ))}
            </div>
          ) : (
            <p className="muted small">Board objectives will appear once the season starts.</p>
          )}
        </section>

        <section className="v4-glass-panel v4-mini-panel">
          <header className="v4-panel-head">
            <h3>Club Profile &amp; Heritage</h3>
            <button type="button" className="link small" onClick={() => onTab("history")}>
              History →
            </button>
          </header>
          <div className="v4-ov-stat-grid">
            <div className="v4-ov-stat-box">
              <span>Founded</span>
              <strong>{info?.founded ?? "—"}</strong>
              <small>{info ? `${info.town}, ${info.country}` : "Club home"}</small>
            </div>
            <div className="v4-ov-stat-box">
              <span>Trophies &amp; History</span>
              <strong>{info?.trophies ?? 0} trophies</strong>
              <small>{history.length} career seasons logged</small>
            </div>
            <div className="v4-ov-stat-box">
              <span>Training Ground</span>
              <strong style={{ fontSize: 15 }}>{info?.training_ground || facilities?.training_ground || "Club Complex"}</strong>
              <small>{facilities?.statues?.length ?? 0} club statues</small>
            </div>
            <div className="v4-ov-stat-box">
              <span>Fan Base</span>
              <strong>{info ? info.fan_base.toLocaleString() : "—"}</strong>
              <small>Reputation {info ? Math.round(info.reputation) : "—"}</small>
            </div>
          </div>
        </section>

        <OverviewShortcuts
          title="Club Shortcuts"
          actionLabel="Info"
          actionTab="info"
          onTab={onTab}
          items={[
            { label: "Board & Vision", sub: `${Math.round(board?.confidence ?? header.board_confidence)}% confidence`, targetTab: "board" },
            { label: "Finances & FFP", sub: money(finances?.balance ?? header.balance), targetTab: "page:finances" },
            { label: "Staff & Duties", sub: `${totalStaff} staff employed`, targetTab: "duties" },
            { label: "Facilities", sub: `${facilities?.projects.length ?? 0} active projects`, targetTab: "facilities" },
          ]}
        />
      </div>
    </div>
  );
}
