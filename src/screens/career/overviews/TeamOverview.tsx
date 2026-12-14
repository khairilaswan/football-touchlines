import { useEffect, useMemo, useState } from "react";
import { api, label } from "../../../api";
import { dynamicsApi } from "../../../dynamics/api";
import type { DynamicsView } from "../../../dynamics/types";
import { pdsApi } from "../../../pds/api";
import type { PdsOverview } from "../../../pds/types";
import type { CareerHeader, Id, SquadRow, TacticView, TrainingView } from "../../../types";
import { mentalityName } from "../tactics/controls";
import { computeTrainingReadiness } from "../v4BroadcastHelpers";
import type { Tab } from "../CareerScreen";
import { OverviewBar, OverviewHero, OverviewKpiStrip, OverviewShortcuts, type OverviewKpiItem } from "./OverviewKit";

type PulseTab = "medical" | "states" | "dynamics";

const DAY_SHORT = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

function surname(name: string): string {
  const parts = name.trim().split(/\s+/);
  return parts.length > 1 ? parts[parts.length - 1] : name;
}

export default function TeamOverview({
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
  const [training, setTraining] = useState<TrainingView | null>(null);
  const [squad, setSquad] = useState<SquadRow[]>([]);
  const [tacticView, setTacticView] = useState<TacticView | null>(null);
  const [dynamics, setDynamics] = useState<DynamicsView | null>(null);
  const [pds, setPds] = useState<PdsOverview | null>(null);
  const [pulseTab, setPulseTab] = useState<PulseTab>("medical");

  useEffect(() => {
    let live = true;
    api.trainingView("senior").then((v) => live && setTraining(v)).catch(() => live && setTraining(null));
    api.squad(undefined, "senior").then((v) => live && setSquad(v)).catch(() => live && setSquad([]));
    api.tacticView("senior").then((v) => live && setTacticView(v)).catch(() => live && setTacticView(null));
    dynamicsApi.view().then((v) => live && setDynamics(v)).catch(() => live && setDynamics(null));
    pdsApi.overview().then((v) => live && setPds(v)).catch(() => live && setPds(null));
    return () => {
      live = false;
    };
  }, [refresh, header.club_id]);

  const readiness = useMemo(() => (training ? computeTrainingReadiness(training) : null), [training]);

  const formation = training?.formation ?? tacticView?.tactic.formation ?? "4-3-3";

  const kpis: OverviewKpiItem[] = useMemo(() => {
    const fam = readiness?.familiarityPct ?? Math.round((tacticView?.familiarity ?? 0) * 100);
    const cohesion = readiness?.cohesionPct ?? Math.round((dynamics?.cohesion ?? 0.7) * 100);
    const sharpness = readiness?.avgSharpnessPct ?? 0;
    const condition = readiness?.avgConditionPct ?? (squad.length ? Math.round((squad.reduce((s, p) => s + p.condition, 0) / squad.length) * 100) : 100);
    const atRisk = readiness?.atRiskCount ?? 0;
    const injured = readiness?.injuredCount ?? squad.filter((p) => p.injury_days > 0).length;
    return [
      {
        id: "familiarity",
        label: "Tactical Familiarity",
        value: `${fam}%`,
        sub: `${formation} shape drill`,
        tone: "volt",
        targetTab: "tactics",
      },
      {
        id: "cohesion",
        label: "Squad Cohesion",
        value: `${cohesion}%`,
        sub: dynamics?.cohesion_word ? `${dynamics.cohesion_word} chemistry` : "Dressing room chemistry",
        tone: "cyan",
        targetTab: "dynamics",
      },
      {
        id: "sharpness",
        label: "Match Sharpness",
        value: `${sharpness}%`,
        sub: `Condition ${condition}% avg`,
        tone: "gold",
        targetTab: "training",
      },
      {
        id: "load",
        label: "Load & Injuries",
        value: `${atRisk} risk`,
        sub: `${injured} currently injured`,
        tone: "crimson",
        targetTab: "page:medical",
      },
    ];
  }, [readiness, tacticView, dynamics, squad, formation]);

  const squadById = useMemo(() => new Map(squad.map((p) => [p.id, p])), [squad]);

  const injuredPlayers = useMemo(
    () => squad.filter((p) => p.injury_days > 0).sort((a, b) => b.injury_days - a.injury_days),
    [squad],
  );

  const highRiskPlayers = useMemo(
    () =>
      (training?.players ?? [])
        .filter((p) => p.injury_days === 0 && (p.risk === "High" || p.risk === "Raised"))
        .sort((a, b) => b.risk_week - a.risk_week)
        .slice(0, 6),
    [training],
  );

  const suspendedPlayers = useMemo(() => squad.filter((p) => p.suspended > 0), [squad]);

  const activeStates = useMemo(
    () => (pds?.players ?? []).filter((p) => p.states.length > 0).slice(0, 7),
    [pds],
  );

  const teamLeaders = useMemo(
    () =>
      (dynamics?.players ?? [])
        .filter((p) => p.captain || p.tier === "team_leader" || p.tier === "highly_influential")
        .sort((a, b) => (b.captain ? 1 : 0) - (a.captain ? 1 : 0) || b.influence - a.influence)
        .slice(0, 6),
    [dynamics],
  );

  const openPromises = useMemo(
    () => (dynamics?.promises ?? []).filter((pr) => pr.status === "open").slice(0, 4),
    [dynamics],
  );

  const avgAge = useMemo(
    () => (squad.length ? (squad.reduce((s, p) => s + p.age, 0) / squad.length).toFixed(1) : "—"),
    [squad],
  );

  const yellowRisks = useMemo(() => squad.filter((p) => p.yellows >= 4).length, [squad]);

  const weekSummary = useMemo(() => {
    if (!training) return [];
    return DAY_SHORT.map((day, idx) => {
      const slots = (training.hourly?.[idx] ?? training.schedule?.[idx] ?? []).filter((s) => s !== "rest" && s !== "free_easy");
      const top = slots[0] ? label(slots[0]) : "Rest";
      return {
        day,
        count: slots.length,
        label: slots.length === 0 ? "Rest" : top,
      };
    });
  }, [training]);

  const subtitle = training
    ? `${training.delegate ? "Assistant-planned timetable" : "Manager-planned timetable"} · ${training.plan_name} · ${label(training.intensity)} intensity`
    : `${header.club} first-team readiness, tactical shape, medical room and dressing-room pulse`;

  return (
    <div className="v4-portal v4-overview-page">
      {/* ==================== 1. TEAM BROADCAST HERO (with Squad Schedule KPI strip) ==================== */}
      <OverviewHero
        className="v4-training-hero"
        ariaLabel="Team Overview"
        kicker={`SQUAD SCHEDULE · ${formation}`}
        title="Team Overview"
        subtitle={subtitle}
        ribbon={readiness?.statusLabel ?? "SQUAD READY"}
        ribbonLive={readiness?.statusTone === "crimson"}
        actions={
          <>
            <button type="button" className="v4-cta-gloss small" onClick={() => onTab("squad")}>
              First Team Squad
            </button>
            <button type="button" className="secondary v4-sec-gloss small" onClick={() => onTab("tactics")}>
              Tactics ({formation})
            </button>
            <button type="button" className="secondary v4-sec-gloss small" onClick={() => onTab("training")}>
              Weekly Timetable
            </button>
            <button type="button" className="secondary v4-sec-gloss small" onClick={() => onTab("dynamics")}>
              Dynamics
            </button>
          </>
        }
      >
        <OverviewKpiStrip items={kpis} onTab={onTab} ariaLabel="Team readiness KPIs" />
      </OverviewHero>

      {/* ==================== 2. 2-COLUMN SPLIT: SHAPE & PREP + SQUAD PULSE ==================== */}
      <div className="v4-portal-split">
        <section className="v4-glass-panel" aria-label="Tactical shape and preparation">
          <header className="v4-panel-head">
            <div className="v4-panel-title-wrap">
              <h3>Starting XI &amp; Tactical Prep</h3>
              <span className="v4-ov-pill tone-cyan">{formation}</span>
              {tacticView?.tactic.instructions?.mentality !== undefined && (
                <span className="v4-ov-pill">{mentalityName(tacticView.tactic.instructions.mentality)}</span>
              )}
            </div>
            <button type="button" className="link small" onClick={() => onTab("tactics")}>
              Open Tactics →
            </button>
          </header>

          {tacticView && tacticView.slots.length > 0 ? (
            <div className="v4-ov-pitch" aria-label={`Formation ${formation}`}>
              {tacticView.slots.map((slot, idx) => {
                const pid = tacticView.lineup[idx] ?? null;
                const p = pid !== null ? squadById.get(pid) : null;
                const leftPct = Math.max(8, Math.min(92, slot.x * 100));
                const topPct = Math.max(10, Math.min(90, slot.y * 100));
                return (
                  <button
                    key={`${slot.position}-${idx}`}
                    type="button"
                    className="v4-ov-pitch-dot"
                    style={{ left: `${leftPct}%`, top: `${topPct}%` }}
                    onClick={() => (p ? onPlayer(p.id) : onTab("tactics"))}
                    title={p ? `${p.name} (${slot.position})` : slot.position}
                  >
                    <i>{slot.position}</i>
                    <span>{p ? surname(p.name) : "Open"}</span>
                  </button>
                );
              })}
            </div>
          ) : (
            <p className="muted small">Tactical shape will load with your first-team lineup.</p>
          )}

          {training?.drilled && (
            <>
              <div className="v4-ov-subhead">
                <span>Tactic Drilled</span>
                {training.presence && (
                  <span>Manager Presence {Math.round(training.presence.efficiency * 100)}%</span>
                )}
              </div>
              <div className="v4-ov-bars">
                {(
                  [
                    ["in_possession", "With ball"],
                    ["out_of_possession", "Without ball"],
                    ["pressing", "Pressing"],
                    ["build_up", "Build-up"],
                    ["transition", "Transitions"],
                    ["set_pieces", "Set pieces"],
                  ] as const
                ).map(([key, lbl]) => {
                  const raw = training.drilled![key];
                  const pct = Math.round(raw * 100);
                  return (
                    <OverviewBar
                      key={key}
                      label={lbl}
                      pct={pct}
                      tone={pct < 65 ? "crimson" : pct < 80 ? "gold" : "default"}
                    />
                  );
                })}
              </div>
            </>
          )}
        </section>

        <section className="v4-glass-panel" aria-label="Squad pulse">
          <header className="v4-panel-head">
            <div className="v4-panel-title-wrap">
              <h3>Squad Pulse</h3>
              <div className="v4-filter-pills" role="tablist" aria-label="Squad pulse view">
                <button
                  type="button"
                  className={pulseTab === "medical" ? "active" : ""}
                  onClick={() => setPulseTab("medical")}
                >
                  Medical ({injuredPlayers.length + highRiskPlayers.length})
                </button>
                <button
                  type="button"
                  className={pulseTab === "states" ? "active" : ""}
                  onClick={() => setPulseTab("states")}
                >
                  States ({activeStates.length})
                </button>
                <button
                  type="button"
                  className={pulseTab === "dynamics" ? "active" : ""}
                  onClick={() => setPulseTab("dynamics")}
                >
                  Dynamics
                </button>
              </div>
            </div>
            <button
              type="button"
              className="link small"
              onClick={() => onTab(pulseTab === "medical" ? "page:medical" : pulseTab === "states" ? "states" : "dynamics")}
            >
              View All →
            </button>
          </header>

          {pulseTab === "medical" && (
            <div className="v4-ov-list">
              {injuredPlayers.length === 0 && highRiskPlayers.length === 0 && suspendedPlayers.length === 0 ? (
                <p className="muted small">Clean bill of health — no active injuries, suspensions, or fatigue spikes.</p>
              ) : (
                <>
                  {injuredPlayers.slice(0, 4).map((p) => (
                    <button key={`inj-${p.id}`} type="button" className="v4-ov-row" onClick={() => onPlayer(p.id)}>
                      <div className="v4-ov-row-main">
                        <span className="v4-ov-pos-badge">{p.position}</span>
                        <div className="v4-ov-row-text">
                          <span className="v4-ov-row-title">{p.name}</span>
                          <span className="v4-ov-row-sub">Medical room · Cond {Math.round(p.condition * 100)}%</span>
                        </div>
                      </div>
                      <span className="v4-ov-pill tone-crimson">Out {p.injury_days}d</span>
                    </button>
                  ))}
                  {suspendedPlayers.slice(0, 2).map((p) => (
                    <button key={`sus-${p.id}`} type="button" className="v4-ov-row" onClick={() => onPlayer(p.id)}>
                      <div className="v4-ov-row-main">
                        <span className="v4-ov-pos-badge">{p.position}</span>
                        <div className="v4-ov-row-text">
                          <span className="v4-ov-row-title">{p.name}</span>
                          <span className="v4-ov-row-sub">Disciplinary suspension</span>
                        </div>
                      </div>
                      <span className="v4-ov-pill tone-gold">Banned {p.suspended}m</span>
                    </button>
                  ))}
                  {highRiskPlayers.slice(0, 4).map((p) => (
                    <button key={`risk-${p.id}`} type="button" className="v4-ov-row" onClick={() => onPlayer(p.id)}>
                      <div className="v4-ov-row-main">
                        <span className="v4-ov-pos-badge">{p.position}</span>
                        <div className="v4-ov-row-text">
                          <span className="v4-ov-row-title">{p.name}</span>
                          <span className="v4-ov-row-sub">Load ratio {p.ratio.toFixed(2)} · Sharp {Math.round(p.sharpness * 100)}%</span>
                        </div>
                      </div>
                      <span className={`v4-ov-pill ${p.risk === "High" ? "tone-crimson" : "tone-gold"}`}>
                        {p.risk} risk
                      </span>
                    </button>
                  ))}
                </>
              )}
            </div>
          )}

          {pulseTab === "states" && (
            <div className="v4-ov-list">
              {activeStates.length === 0 ? (
                <p className="muted small">No notable performance dynamic states active right now.</p>
              ) : (
                activeStates.map((pl) => {
                  const first = pl.states[0];
                  return (
                    <button key={pl.id} type="button" className="v4-ov-row" onClick={() => onPlayer(pl.id)}>
                      <div className="v4-ov-row-main">
                        <span className="v4-ov-pos-badge">{pl.position}</span>
                        <div className="v4-ov-row-text">
                          <span className="v4-ov-row-title">{pl.name}</span>
                          <span className="v4-ov-row-sub">{first.cause || first.effect}</span>
                        </div>
                      </div>
                      <span className={`v4-ov-pill ${first.good ? "tone-volt" : "tone-crimson"}`}>
                        {first.name}
                      </span>
                    </button>
                  );
                })
              )}
            </div>
          )}

          {pulseTab === "dynamics" && (
            <div className="v4-ov-list">
              {dynamics && (
                <div className="v4-ov-stat-grid" style={{ marginBottom: 4 }}>
                  <div className="v4-ov-stat-box">
                    <span>Dressing Room Mood</span>
                    <strong>{dynamics.mood_word}</strong>
                    <small>{Math.round(dynamics.happiness * 100)}% overall happiness</small>
                  </div>
                  <div className="v4-ov-stat-box">
                    <span>Open Promises</span>
                    <strong>{openPromises.length}</strong>
                    <small>{dynamics.cliques.length} social groups</small>
                  </div>
                </div>
              )}
              {teamLeaders.length === 0 ? (
                <p className="muted small">Dressing-room hierarchy will populate once squad data loads.</p>
              ) : (
                teamLeaders.map((p) => (
                  <button key={p.id} type="button" className="v4-ov-row" onClick={() => onPlayer(p.id)}>
                    <div className="v4-ov-row-main">
                      <span className="v4-ov-pos-badge">{p.position}</span>
                      <div className="v4-ov-row-text">
                        <span className="v4-ov-row-title">
                          {p.name} {p.captain ? "· (C)" : ""}
                        </span>
                        <span className="v4-ov-row-sub">{label(p.tier)} · {p.mood_word}</span>
                      </div>
                    </div>
                    <span className={`v4-ov-pill ${p.happiness >= 0.65 ? "tone-volt" : p.happiness < 0.45 ? "tone-crimson" : "tone-gold"}`}>
                      {Math.round(p.happiness * 100)}%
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
            <h3>Weekly Schedule</h3>
            <button type="button" className="link small" onClick={() => onTab("training")}>
              Timetable →
            </button>
          </header>
          {weekSummary.length === 0 ? (
            <p className="muted small">Weekly training schedule unavailable.</p>
          ) : (
            <>
              <div className="v4-ov-week-grid">
                {weekSummary.map((d) => (
                  <div key={d.day} className="v4-ov-day-cell" title={`${d.day}: ${d.label} (${d.count} sessions)`}>
                    <strong>{d.day}</strong>
                    <span>{d.count > 0 ? `${d.count}h` : "Off"}</span>
                  </div>
                ))}
              </div>
              {training && (
                <div className="v4-ov-stat-grid" style={{ marginTop: 10 }}>
                  <div className="v4-ov-stat-box">
                    <span>Set Pieces</span>
                    <strong>{training.set_pieces_drilled >= 2 ? "Drilled" : "Due"}</strong>
                    <small>{training.set_pieces_drilled} sessions / 7d</small>
                  </div>
                  <div className="v4-ov-stat-box">
                    <span>Opponent Prep</span>
                    <strong>{training.prepared ? "Ready" : "Pending"}</strong>
                    <small>{training.plan_name}</small>
                  </div>
                </div>
              )}
            </>
          )}
        </section>

        <section className="v4-glass-panel v4-mini-panel">
          <header className="v4-panel-head">
            <h3>Squad Snapshot</h3>
            <button type="button" className="link small" onClick={() => onTab("squad")}>
              Full Squad →
            </button>
          </header>
          <div className="v4-ov-stat-grid">
            <div className="v4-ov-stat-box">
              <span>First Team Size</span>
              <strong>{squad.length}</strong>
              <small>Avg age {avgAge} yrs</small>
            </div>
            <div className="v4-ov-stat-box">
              <span>Available Fit</span>
              <strong>{squad.length - injuredPlayers.length - suspendedPlayers.length}</strong>
              <small>{injuredPlayers.length} inj · {suspendedPlayers.length} banned</small>
            </div>
            <div className="v4-ov-stat-box">
              <span>Discipline Watch</span>
              <strong>{yellowRisks}</strong>
              <small>Players on 4+ yellows</small>
            </div>
            <div className="v4-ov-stat-box">
              <span>Open Promises</span>
              <strong>{openPromises.length}</strong>
              <small>{dynamics?.mood_word ?? "Dressing room"}</small>
            </div>
          </div>
        </section>

        <OverviewShortcuts
          title="Team Shortcuts"
          actionLabel="Squad"
          actionTab="squad"
          onTab={onTab}
          items={[
            { label: "First Team", sub: `${squad.length} players & roles`, targetTab: "squad" },
            { label: "Tactics", sub: `${formation} shape & style`, targetTab: "tactics" },
            { label: "Squad Schedule", sub: training?.plan_name ?? "Weekly timetable", targetTab: "training" },
            { label: "Medical & States", sub: `${injuredPlayers.length} injured · ${activeStates.length} states`, targetTab: "page:medical" },
          ]}
        />
      </div>
    </div>
  );
}
