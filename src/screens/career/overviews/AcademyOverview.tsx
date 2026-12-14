import { useEffect, useMemo, useState } from "react";
import { academyApi } from "../../../academy/api";
import type { AcademyView } from "../../../academy/types";
import { api, label, money, niceDate } from "../../../api";
import { facilitiesApi } from "../../../facilities/api";
import type { FacilitiesView } from "../../../facilities/types";
import Flag from "../../../intl/Flag";
import type { CareerHeader, Id, SquadRow, YouthTeamConfig } from "../../../types";
import type { Tab } from "../CareerScreen";
import { OverviewBar, OverviewHero, OverviewKpiStrip, OverviewShortcuts, type OverviewKpiItem } from "./OverviewKit";

export default function AcademyOverview({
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
  const [academy, setAcademy] = useState<AcademyView | null>(null);
  const [facilities, setFacilities] = useState<FacilitiesView | null>(null);
  const [u21Squad, setU21Squad] = useState<SquadRow[]>([]);
  const [u18Squad, setU18Squad] = useState<SquadRow[]>([]);
  const [u21Cfg, setU21Cfg] = useState<YouthTeamConfig | null>(null);
  const [u18Cfg, setU18Cfg] = useState<YouthTeamConfig | null>(null);

  useEffect(() => {
    let live = true;
    academyApi.view().then((v) => live && setAcademy(v)).catch(() => live && setAcademy(null));
    facilitiesApi.view().then((v) => live && setFacilities(v)).catch(() => live && setFacilities(null));
    api.squad(undefined, "reserve").then((v) => live && setU21Squad(v)).catch(() => live && setU21Squad([]));
    api.squad(undefined, "youth").then((v) => live && setU18Squad(v)).catch(() => live && setU18Squad([]));
    api.youthTeamConfig("reserve").then((v) => live && setU21Cfg(v)).catch(() => live && setU21Cfg(null));
    api.youthTeamConfig("youth").then((v) => live && setU18Cfg(v)).catch(() => live && setU18Cfg(null));
    return () => {
      live = false;
    };
  }, [refresh, header.club_id]);

  const satellites = facilities?.satellites ?? [];
  const satelliteOptions = facilities?.satellite_options ?? [];
  const totalSatUpkeep = useMemo(
    () => satellites.reduce((sum, s) => sum + s.upkeep_weekly, 0),
    [satellites],
  );

  const topProspects = useMemo(() => {
    const list = academy?.players ?? [];
    return [...list]
      .sort((a, b) => (b.decision_due ? 1 : 0) - (a.decision_due ? 1 : 0) || b.stars - a.stars || b.ability - a.ability)
      .slice(0, 7);
  }, [academy]);

  const decisionsDue = useMemo(
    () => (academy?.players ?? []).filter((p) => p.decision_due).length,
    [academy],
  );

  const firstTeamTrained = useMemo(
    () => (academy?.players ?? []).filter((p) => p.first_team).length,
    [academy],
  );

  const kpis: OverviewKpiItem[] = useMemo(
    () => [
      {
        id: "academy-quality",
        label: "Academy Quality",
        value: academy?.has_academy ? `${Math.round(academy.quality)}/100` : "Not Built",
        sub: academy?.has_academy
          ? `+${Math.round(academy.growth_pct)}% growth · ${academy.players.length} youth prospects`
          : "Build an academy to unlock intake",
        tone: "volt",
        targetTab: "academy",
      },
      {
        id: "u21-squad",
        label: "U21 / Reserves",
        value: `${u21Squad.length} players`,
        sub: u21Cfg
          ? `${u21Cfg.formation} · ${u21Cfg.mirror_tactic ? "Mirrors 1st team" : label(u21Cfg.mentality)}`
          : "Reserves & senior match fitness",
        tone: "cyan",
        targetTab: "page:u21",
      },
      {
        id: "u18-squad",
        label: "U18 Squad",
        value: `${u18Squad.length} players`,
        sub: decisionsDue > 0 ? `${decisionsDue} promotion decisions due` : u18Cfg ? `${u18Cfg.formation} · ${label(u18Cfg.training_intensity)} load` : "Youth scholars & contracts",
        tone: "gold",
        targetTab: "page:u18",
      },
      {
        id: "abroad-academies",
        label: "Abroad Academies",
        value: `${satellites.length} owned`,
        sub:
          satellites.length > 0
            ? `${money(totalSatUpkeep)}/wk upkeep · ${new Set(satellites.map((s) => s.nation)).size} nations`
            : `${satelliteOptions.length} overseas sites available`,
        tone: "crimson",
        targetTab: "facilities",
      },
    ],
    [academy, u21Squad.length, u18Squad.length, u21Cfg, u18Cfg, decisionsDue, satellites, totalSatUpkeep, satelliteOptions.length],
  );

  const ribbon = academy?.preview_label
    ? `INTAKE: ${academy.preview_label.toUpperCase()}`
    : academy?.next_intake
      ? `NEXT INTAKE · ${niceDate(academy.next_intake, false)}`
      : "ACADEMY PIPELINE";

  return (
    <div className="v4-portal v4-overview-page">
      {/* ==================== 1. ACADEMY BROADCAST HERO ==================== */}
      <OverviewHero
        ariaLabel="Academy Overview"
        kicker="YOUTH PATHWAY · U21 · ABROAD ACADEMIES"
        title="Academy Overview"
        subtitle={
          academy?.has_academy
            ? `Head of Youth: ${academy.head?.name ?? "Vacant"} · ${academy.coaches.length} youth coaches · ${firstTeamTrained} training with First Team`
            : `${header.club} youth development pathway, U21/Reserves and overseas satellite academies`
        }
        ribbon={ribbon}
        ribbonLive={decisionsDue > 0}
        actions={
          <>
            <button type="button" className="v4-cta-gloss small" onClick={() => onTab("academy")}>
              Youth Academy
            </button>
            <button type="button" className="secondary v4-sec-gloss small" onClick={() => onTab("page:u21")}>
              U21 / Reserves
            </button>
            <button type="button" className="secondary v4-sec-gloss small" onClick={() => onTab("page:u18")}>
              U18 Squad
            </button>
            <button type="button" className="secondary v4-sec-gloss small" onClick={() => onTab("facilities")}>
              Abroad Academies
            </button>
          </>
        }
      >
        <OverviewKpiStrip items={kpis} onTab={onTab} ariaLabel="Academy summary KPIs" />
      </OverviewHero>

      {/* ==================== 2. 2-COLUMN SPLIT: TOP PROSPECTS + SQUAD PATHWAY ==================== */}
      <div className="v4-portal-split">
        <section className="v4-glass-panel" aria-label="Standout academy prospects">
          <header className="v4-panel-head">
            <div className="v4-panel-title-wrap">
              <h3>Top Prospects &amp; Intake Watch</h3>
              {decisionsDue > 0 && <span className="v4-ov-pill tone-crimson">{decisionsDue} Decision Due</span>}
            </div>
            <button type="button" className="link small" onClick={() => onTab("academy")}>
              Full Academy →
            </button>
          </header>

          {topProspects.length === 0 ? (
            <p className="muted small">
              {academy?.has_academy
                ? "No academy prospects currently listed. Your next youth intake arrives soon."
                : "Build a club Youth Academy to recruit and develop homegrown talent."}
            </p>
          ) : (
            <div className="v4-ov-list">
              {topProspects.map((p) => (
                <button key={p.id} type="button" className="v4-ov-row" onClick={() => onPlayer(p.id)}>
                  <div className="v4-ov-row-main">
                    <span className="v4-ov-pos-badge">{p.position}</span>
                    <Flag code={p.nationality} size={16} />
                    <div className="v4-ov-row-text">
                      <span className="v4-ov-row-title">{p.name}</span>
                      <span className="v4-ov-row-sub">
                        Age {p.age} · CA {p.ability} · {p.view}
                      </span>
                    </div>
                  </div>
                  <div className="v4-ov-row-right">
                    {p.first_team && <span className="v4-ov-pill tone-cyan">1st Team</span>}
                    {p.decision_due && <span className="v4-ov-pill tone-crimson">Decide</span>}
                    <span className="v4-ov-pill tone-gold">{"★".repeat(Math.max(1, Math.min(5, Math.round(p.stars))))}</span>
                  </div>
                </button>
              ))}
            </div>
          )}
        </section>

        <section className="v4-glass-panel" aria-label="U21, U18 and owned abroad academies">
          <header className="v4-panel-head">
            <h3>U21, U18 &amp; Owned Abroad Academies</h3>
            <button type="button" className="link small" onClick={() => onTab("page:youth_comps")}>
              Youth Comps →
            </button>
          </header>

          <div className="v4-ov-subhead">
            <span>Reserve &amp; Youth Squads</span>
          </div>
          <div className="v4-ov-list">
            <button type="button" className="v4-ov-row" onClick={() => onTab("page:u21")}>
              <div className="v4-ov-row-main">
                <span className="v4-ov-pos-badge">U21</span>
                <div className="v4-ov-row-text">
                  <span className="v4-ov-row-title">U21 / Reserves Squad</span>
                  <span className="v4-ov-row-sub">
                    {u21Squad.length} players · {u21Cfg ? `${u21Cfg.formation} · ${u21Cfg.delegated ? "Delegated" : "Manager-led"}` : "Reserve league & match sharpness"}
                  </span>
                </div>
              </div>
              <span className="v4-ov-pill tone-cyan">Open →</span>
            </button>

            <button type="button" className="v4-ov-row" onClick={() => onTab("page:u18")}>
              <div className="v4-ov-row-main">
                <span className="v4-ov-pos-badge">U18</span>
                <div className="v4-ov-row-text">
                  <span className="v4-ov-row-title">U18 Youth Squad</span>
                  <span className="v4-ov-row-sub">
                    {u18Squad.length} players · {u18Cfg ? `${u18Cfg.formation} · ${u18Cfg.mirror_tactic ? "Mirrors 1st team" : label(u18Cfg.training_focus)}` : "U18 League & scholarships"}
                  </span>
                </div>
              </div>
              <span className="v4-ov-pill tone-volt">Open →</span>
            </button>
          </div>

          <div className="v4-ov-subhead">
            <span>Owned Abroad Academies ({satellites.length})</span>
            <button type="button" className="link small" onClick={() => onTab("facilities")}>
              Manage →
            </button>
          </div>
          {satellites.length === 0 ? (
            <div className="v4-ov-row">
              <div className="v4-ov-row-text">
                <span className="v4-ov-row-title">No overseas academies built yet</span>
                <span className="v4-ov-row-sub">
                  Establish foreign satellite academies in Facilities to feed international wonderkids into your yearly intake.
                </span>
              </div>
              <button type="button" className="secondary small" onClick={() => onTab("facilities")}>
                Explore
              </button>
            </div>
          ) : (
            <div className="v4-ov-list">
              {satellites.map((sat) => (
                <button key={sat.id} type="button" className="v4-ov-row" onClick={() => onTab("facilities")}>
                  <div className="v4-ov-row-main">
                    <Flag code={sat.nation} size={20} />
                    <div className="v4-ov-row-text">
                      <span className="v4-ov-row-title">{sat.city}, {sat.nation_name}</span>
                      <span className="v4-ov-row-sub">Opened {niceDate(sat.built_date)}</span>
                    </div>
                  </div>
                  <span className="v4-ov-pill tone-gold">{money(sat.upkeep_weekly)}/wk</span>
                </button>
              ))}
            </div>
          )}
        </section>
      </div>

      {/* ==================== 3. LOWER BROADCAST RAIL ==================== */}
      <div className="v4-lower-grid">
        <section className="v4-glass-panel v4-mini-panel">
          <header className="v4-panel-head">
            <h3>Academy Infrastructure</h3>
            <button type="button" className="link small" onClick={() => onTab("academy")}>
              Upgrades →
            </button>
          </header>
          {academy && academy.facilities.length > 0 ? (
            <div className="v4-ov-bars">
              {academy.facilities.map((f) => (
                <OverviewBar
                  key={f.key}
                  label={f.name}
                  pct={Math.min(100, (f.level / 10) * 100)}
                  valueText={`Lv ${f.level}`}
                />
              ))}
            </div>
          ) : (
            <p className="muted small">Academy infrastructure grades will appear once built.</p>
          )}
          {academy?.project && (
            <p className="muted small" style={{ margin: "10px 0 0" }}>
              Upgrade in progress: <strong>{label(academy.project.facility)}</strong> · {academy.project_days_left}d remaining.
            </p>
          )}
        </section>

        <section className="v4-glass-panel v4-mini-panel">
          <header className="v4-panel-head">
            <h3>Yearly Intake &amp; Coaching</h3>
            <button type="button" className="link small" onClick={() => onTab("academy")}>
              Intake History →
            </button>
          </header>
          <div className="v4-ov-stat-grid">
            <div className="v4-ov-stat-box">
              <span>Next Intake</span>
              <strong>{academy?.next_intake ? niceDate(academy.next_intake, false) : "—"}</strong>
              <small>{academy?.preview_label ?? "Preview pending"}</small>
            </div>
            <div className="v4-ov-stat-box">
              <span>Academy Upkeep</span>
              <strong>{academy ? `${money(academy.upkeep)}/wk` : "—"}</strong>
              <small>{academy ? `${academy.players_per_coach.toFixed(1)} players/coach` : "Coaching ratio"}</small>
            </div>
          </div>
        </section>

        <OverviewShortcuts
          title="Academy Shortcuts"
          actionLabel="Youth Comps"
          actionTab="page:youth_comps"
          onTab={onTab}
          items={[
            { label: "Youth Academy", sub: `${academy?.players.length ?? 0} prospects & intake`, targetTab: "academy" },
            { label: "U21 / Reserves", sub: `${u21Squad.length} reserve players`, targetTab: "page:u21" },
            { label: "U18 Squad", sub: `${u18Squad.length} youth scholars`, targetTab: "page:u18" },
            { label: "Youth Competitions", sub: "Youth Cups & Leagues", targetTab: "page:youth_comps" },
          ]}
        />
      </div>
    </div>
  );
}
