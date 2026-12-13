import { Fragment, useEffect, useMemo, useState } from "react";
import { api, label, niceDate } from "../../api";
import type {
  Catalogue,
  HourConflict,
  Id,
  PlayerLoad,
  Position,
  Session,
  SessionInfo,
  TeamIntensity,
  TrainingCategory,
  TrainingChange,
  TrainingPlayer,
  TrainingUnit,
  TrainingView,
} from "../../types";
import Tabs from "../../ui/Tabs";
import Modal from "../../ui/Modal";
import "./tactics/analysis.css";
import "../../agenda/agenda.css";
import { COLUMNS, KEEPING, TIPS } from "./PlayerProfile";
import { FreshnessTag } from "./SquadPanel";
import { usePrefs } from "../../ui/prefs";
import { computeTrainingReadiness } from "./v4BroadcastHelpers";
import {
  DEFAULT_TRAINING_RULES,
  HOURLY_PRESETS,
  HOUR_STARTS,
  collapseHourlyRuns,
  computeHourlyDayLoad,
  computePresenceSummary,
  isMeetingSession,
  repeatWeight,
} from "../../agenda/routineHelpers";
import { clockOf } from "../../agenda/types";

type View = "plan" | "squad" | "coaches" | "report";

const DAY_NAMES = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const POSITIONS: Position[] = ["GK", "LB", "CB", "RB", "DM", "CM", "LW", "AM", "RW", "ST"];
const UNIT_NAMES: Record<TrainingUnit, string> = { keepers: "Keepers", back_line: "Back line", front_line: "Front line" };
const CATEGORY_NAMES: Record<TrainingCategory, string> = { fitness: "Fitness", technical: "Ball work", tactical: "Tactical", goalkeeping: "Goalkeeping" };
const LOADS: [PlayerLoad, string, string][] = [
  ["rest", "Rest", "Recovery only. He keeps fresh but does not improve."],
  ["light", "Light", "Three-fifths of the work: slower growth, less fatigue."],
  ["normal", "Normal", "The full plan."],
  ["extra", "Extra", "A quarter more work: a little faster growth, more fatigue and some injury risk."],
];
const INTENSITIES: [TeamIntensity, string, string][] = [
  ["light", "Light", "Three-quarters of the load. Players stay fresh and grow a little slower."],
  ["normal", "Normal", "The plan as written."],
  ["hard", "Hard", "A fifth more load and a little more growth, with some injury risk for everyone."],
];

/** Colour family of a session, for the plan grid. */
function family(s: Session): string {
  if (s === "rest") return "rest";
  if (s === "free_easy") return "free";
  if (isMeetingSession(s)) return "meeting";
  if (s === "recovery" || s === "team_bonding") return "easy";
  if (s === "endurance" || s === "power" || s === "speed") return "fitness";
  if (s === "ball_mastery" || s === "finishing" || s === "attacking_play" || s === "set_pieces") return "technical";
  return "tactical";
}

function pct(v: number) {
  return `${Math.round(v * 100)}%`;
}

function Meter({ value, max = 1, tone, tip }: { value: number; max?: number; tone?: "low" | "mid" | "high"; tip?: string }) {
  const w = Math.max(0, Math.min(1, value / max));
  const t = tone ?? (w < 0.6 ? "low" : w < 0.85 ? "mid" : "high");
  return (
    <span className="track meter" data-tip={tip}>
      <span className={`fill ${t}`} style={{ width: `${w * 100}%` }} />
    </span>
  );
}

function Stars({ value }: { value: number }) {
  const n = Math.round(value / 10) / 2; // 0 to 5 in halves
  return (
    <span className="stars" data-tip={`Coaching quality ${Math.round(value)} of 100`}>
      {[1, 2, 3, 4, 5].map((i) => (
        <i key={i} className={n >= i ? "on" : n >= i - 0.5 ? "half" : ""} />
      ))}
    </span>
  );
}

function riskTag(p: TrainingPlayer) {
  if (p.injury_days > 0) return <span className="tag bad">Injured {p.injury_days}d</span>;
  const tip = `About ${(p.risk_week * 100).toFixed(1)}% chance of a training knock this week. Workload ratio ${p.ratio.toFixed(2)} (this week against the last month); above 1.3 is a spike.`;
  if (p.risk === "High")
    return (
      <span className="tag bad" data-tip={tip}>
        High
      </span>
    );
  if (p.risk === "Raised")
    return (
      <span className="tag warn" data-tip={tip}>
        Raised
      </span>
    );
  return (
    <span className="tag good" data-tip={tip}>
      Low
    </span>
  );
}

function ratioTone(r: number): "low" | "mid" | "high" {
  return r > 1.3 || r < 0.6 ? "low" : r > 1.15 ? "mid" : "high";
}

export default function TrainingPanel({
  refresh,
  onPlayer,
  team,
  previewView,
  onPreviewChange,
}: {
  refresh: number;
  onPlayer?: (id: Id) => void;
  team?: "senior" | "reserve" | "youth";
  previewView?: TrainingView;
  onPreviewChange?: (c: TrainingChange) => void;
}) {
  const [prefs] = usePrefs();
  const isV4 = prefs.uiVersion === "v4";
  const [fetchedView, setFetchedView] = useState<TrainingView | null>(null);
  const [catalogue, setCatalogue] = useState<Catalogue | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [tab, setTab] = useState<View>("plan");
  const [picked, setPicked] = useState<Id | null>(null);
  const [pending, setPending] = useState(false);

  const view = previewView ?? fetchedView;

  useEffect(() => {
    if (previewView) return;
    api
      .trainingView(team)
      .then(setFetchedView)
      .catch((e) => setError(String(e)));
  }, [refresh, team, previewView]);
  useEffect(() => {
    if (previewView) return;
    api.tacticsCatalogue().then(setCatalogue);
  }, [previewView]);

  const sessions = useMemo(() => new Map((view?.sessions ?? []).map((s) => [s.session, s])), [view]);

  if (!view) return <p className="muted">{error ?? "Loading training…"}</p>;

  async function change(c: TrainingChange) {
    if (onPreviewChange) {
      setError(null);
      onPreviewChange(c);
      return;
    }
    setPending(true);
    setError(null);
    try {
      setFetchedView(await api.trainingChange(c, team));
    } catch (e) {
      setError(String(e));
    } finally {
      setPending(false);
    }
  }

  const locked = !view.editable || pending;
  const injured = view.players.filter((p) => p.injury_days > 0).length;
  const atRisk = view.players.filter((p) => p.risk === "High" || p.risk === "Raised").length;
  const fam = view.familiarity.find(([f]) => f === view.formation)?.[1] ?? 0;
  const player = view.players.find((p) => p.id === picked) ?? null;

  const isSubTeam = !!team && team !== "senior";
  const readiness = computeTrainingReadiness(view);
  const presence =
    view.presence ??
    computePresenceSummary({
      scheduledHours: 0,
      presentHours: 0,
      excusedHours: 0,
      unexcusedHours: 0,
      assistantName: "Assistant manager",
      assistantRating: 75,
      delegateSchedule: view.delegate,
    });
  const presenceStatusClass = presence.trust_risk
    ? "is-warn"
    : presence.excused_hours > 0 || presence.unexcused_hours > 0
      ? "is-excused"
      : "is-ok";
  const presenceStatusLabel = presence.trust_risk
    ? "Trust at risk"
    : presence.unexcused_hours > 0
      ? `${presence.unexcused_hours}h absent`
      : presence.excused_hours > 0
        ? `Asst. covered ${presence.excused_hours}h (excused)`
        : "Pitch-side · 100%";

  return (
    <div className={`training ${isV4 ? "v4-training-screen" : ""}`}>
      {isV4 && (
        <section className="v4-screen-hero v4-training-hero" aria-label="Squad Schedule overview">
          <div className="v4-hero-top">
            <div>
              <span className="v4-hero-kicker">SQUAD SCHEDULE · {view.formation}</span>
              <h1 className="v4-hero-title">{isSubTeam ? `${label(team!)} Schedule` : "Squad Schedule"}</h1>
              <p className="muted small" style={{ margin: "2px 0 0" }}>
                {view.delegate ? "Assistant-planned timetable" : "Manager-planned timetable"} · {view.plan_name} · {label(view.intensity)} intensity
              </p>
            </div>
            <span className={`v4-hero-ribbon ${readiness.statusTone === "crimson" ? "is-live" : ""}`}>
              <span>{readiness.statusLabel}</span>
            </span>
          </div>

          <div className="v4-kpi-grid">
            <div className="v4-kpi-card tone-volt">
              <span className="v4-kpi-label">Tactical Familiarity</span>
              <strong className="v4-kpi-val">{readiness.familiarityPct}%</strong>
              <span className="v4-kpi-sub">{view.formation} shape drill</span>
            </div>
            <div className="v4-kpi-card tone-cyan">
              <span className="v4-kpi-label">Squad Cohesion</span>
              <strong className="v4-kpi-val">{readiness.cohesionPct}%</strong>
              <span className="v4-kpi-sub">Dressing room chemistry</span>
            </div>
            <div className="v4-kpi-card tone-gold">
              <span className="v4-kpi-label">Match Sharpness</span>
              <strong className="v4-kpi-val">{readiness.avgSharpnessPct}%</strong>
              <span className="v4-kpi-sub">Condition {readiness.avgConditionPct}% avg</span>
            </div>
            <div className="v4-kpi-card tone-crimson">
              <span className="v4-kpi-label">Load &amp; Injuries</span>
              <strong className="v4-kpi-val">{readiness.atRiskCount} risk</strong>
              <span className="v4-kpi-sub">{readiness.injuredCount} currently injured</span>
            </div>
          </div>
        </section>
      )}

      {isV4 ? (
        <section className="v4-schedule-strip" aria-label="Manager presence and tactical drilling">
          <div className="v4-strip-block">
            <span className="v4-strip-label">Manager Pitch Presence</span>
            <div className="v4-strip-headline">
              <strong>{Math.round(presence.efficiency * 100)}%</strong>
              <span className={`presence-status ${presenceStatusClass}`}>{presenceStatusLabel}</span>
            </div>
            <div className="v4-strip-meta">{presence.note}</div>
          </div>

          <div className="v4-strip-block">
            <span className="v4-strip-label">Match Preparation</span>
            <div className="v4-prep-rows">
              <div className="v4-prep-item">
                <span className="muted">Set pieces</span>
                <strong>
                  {view.set_pieces_drilled >= 2 ? "Drilled" : "Not drilled"} ({view.set_pieces_drilled}/7d)
                </strong>
              </div>
              <div className="v4-prep-item">
                <span className="muted">Next opponent</span>
                <strong>{view.prepared ? "Review planned" : "No review yet"}</strong>
              </div>
              <div className="v4-prep-item">
                <span className="muted">Assistant cover</span>
                <strong>{presence.assistant_name}</strong>
              </div>
            </div>
          </div>

          {view.drilled && (
            <div
              className="v4-strip-block"
              data-tip={`Your tactic asks ${Math.round(view.complexity ?? 0)} things against ~${Math.round(view.capacity ?? 0)} squad capacity; learning speed ${Math.round((view.learning ?? 1) * 100)}%.`}
            >
              <span className="v4-strip-label">Tactic Drilled</span>
              <div className="v4-drill-compact">
                {(
                  [
                    ["in_possession", "With ball"],
                    ["out_of_possession", "Without ball"],
                    ["pressing", "Pressing"],
                    ["build_up", "Build-up"],
                    ["transition", "Transitions"],
                    ["set_pieces", "Set pieces"],
                  ] as const
                ).map(([k, lbl]) => (
                  <div key={k} className="v4-drill-row">
                    <span>{lbl}</span>
                    <span className="bar">
                      <i style={{ width: `${Math.min(100, Math.max(0, ((view.drilled![k] - 0.5) / 0.5) * 100))}%` }} />
                    </span>
                    <span className="pct">{pct(view.drilled![k])}</span>
                  </div>
                ))}
              </div>
            </div>
          )}
        </section>
      ) : (
        <>
          <div className="page-head">
            <div>
              {!isSubTeam && <h1>Squad Schedule</h1>}
              <p className="muted">
                {view.delegate ? "Your assistant plans the weekly schedule" : "You plan the weekly schedule"} · {view.plan_name} · {label(view.intensity)} intensity
              </p>
            </div>
            <span className="spacer" />
            {error && <span className="error small">{error}</span>}
          </div>
          <div className="cards training-summary">
            <div
              className="card stat"
              data-tip="How well the squad knows the formation in your tactic. Below 85% players lose some positioning and teamwork in matches."
            >
              <span className="muted small">Familiarity with {view.formation}</span>
              <strong>{pct(fam)}</strong>
              <Meter value={fam} />
            </div>
            <div
              className="card stat"
              data-tip="How well the squad gets on. Below 50% teamwork suffers. Team bonding and wins raise it; new signings lower it a little."
            >
              <span className="muted small">Squad cohesion</span>
              <strong>{pct(view.cohesion)}</strong>
              <Meter value={view.cohesion} />
            </div>
            <div className="card stat" data-tip="Two or more set-piece sessions in the last seven days drill the team for the next match.">
              <span className="muted small">Set pieces</span>
              <strong>{view.set_pieces_drilled >= 2 ? "Drilled" : "Not drilled"}</strong>
              <span className="muted small">{view.set_pieces_drilled} {view.set_pieces_drilled === 1 ? "session" : "sessions"} in the last 7 days</span>
            </div>
            <div className="card stat" data-tip="An opponent review or game-plan meeting before a match sharpens concentration for it.">
              <span className="muted small">Next opponent</span>
              <strong>{view.prepared ? "Review planned" : "No review planned"}</strong>
            </div>
            <div className="card stat" data-tip={presence.note}>
              <span className="muted small">Manager presence</span>
              <strong>{Math.round(presence.efficiency * 100)}%</strong>
              <span className="muted small">{presenceStatusLabel}</span>
            </div>
            <div className="card stat">
              <span className="muted small">Fitness</span>
              <strong>
                {injured} injured · {atRisk} at risk
              </strong>
            </div>
          </div>
        </>
      )}

      {isV4 && error && <p className="error small" style={{ margin: "0 0 8px" }}>{error}</p>}
      {!view.editable && <p className="note">Only the manager runs the squad schedule. This is what the coaching staff have planned; you can look but not change it.</p>}

      <Tabs<View> header
        tabs={[
          ["plan", "Weekly timetable", undefined, "1-hour stackable training & meeting slots for each day of the week"],
          ["squad", "Players", atRisk > 0 ? atRisk : undefined, "Workload, injury risk and each player's own programme"],
          ["coaches", "Coaches", undefined, "Who takes which sessions, and how good the coaching is"],
          ["report", "Reports", undefined, "What changed each week"],
        ]}
        value={tab}
        onChange={setTab}
      />

      {tab === "plan" && <PlanTab view={view} sessions={sessions} locked={locked} change={change} />}
      {tab === "squad" && <SquadTab view={view} locked={locked} change={change} onPick={setPicked} />}
      {tab === "coaches" && <CoachesTab view={view} locked={locked} change={change} />}
      {tab === "report" && <ReportTab view={view} onPlayer={onPlayer} />}

      {player && (
        <PlayerTraining
          p={player}
          view={view}
          catalogue={catalogue}
          locked={locked}
          change={change}
          onClose={() => setPicked(null)}
          onProfile={onPlayer ? () => onPlayer(player.id) : undefined}
        />
      )}
    </div>
  );
}

function sessionTip(info: SessionInfo | undefined) {
  if (!info) return undefined;
  const units = info.units
    .filter(([, , attrs]) => attrs.length > 0)
    .map(([u, , attrs]) => `${UNIT_NAMES[u]}: ${attrs.map(label).join(", ")}`)
    .join(". ");
  return `${info.name} (load ${info.load.toFixed(1)}). ${info.description}${units ? ` Works ${units}.` : ""}`;
}

function weekdayOfIso(iso: string): number {
  const [y, m, d] = iso.split("-").map(Number);
  return (new Date(Date.UTC(y, m - 1, d)).getUTCDay() + 6) % 7; // 0=Mon..6=Sun
}

function PlanTab({
  view,
  sessions,
  locked,
  change,
}: {
  view: TrainingView;
  sessions: Map<Session, SessionInfo>;
  locked: boolean;
  change: (c: TrainingChange) => void;
}) {
  const rules = { ...DEFAULT_TRAINING_RULES, ...view.rules };
  const hourly: Session[][] = view.hourly ?? HOURLY_PRESETS.standard;
  const hourStarts: number[] = view.hour_starts ?? HOUR_STARTS;

  const dayLoads = useMemo(
    () => hourly.map((day) => computeHourlyDayLoad(day)),
    [hourly],
  );
  const weekLoad = dayLoads.reduce((a, d) => a + d.load, 0) / 7;
  const standardHourlyBaseline = useMemo(
    () => HOURLY_PRESETS.standard.reduce((a, d) => a + computeHourlyDayLoad(d).load, 0) / 7,
    [],
  );
  const maxDay = 7;

  // Map upcoming 7-day manager conflicts onto the weekly timetable cells.
  const weekConflicts = useMemo(() => {
    const map = new Map<string, HourConflict>();
    for (const d of view.days.slice(0, 7)) {
      if (!d.conflicts || d.conflicts.length === 0) continue;
      const wd = weekdayOfIso(d.date);
      for (const c of d.conflicts) {
        const key = `${wd}-${c.hour_idx}`;
        if (!map.has(key)) map.set(key, c);
      }
    }
    return map;
  }, [view.days]);

  const assistantTweakSet = useMemo(() => {
    const set = new Set<string>();
    for (const [d, h] of view.assistant_tweaks ?? []) {
      set.add(`${d}-${h}`);
    }
    return set;
  }, [view.assistant_tweaks]);

  const managerOverrideSet = useMemo(() => {
    const set = new Set<string>();
    for (const [d, h] of view.manager_overrides ?? []) {
      set.add(`${d}-${h}`);
    }
    return set;
  }, [view.manager_overrides]);

  // Precompute occurrence counts per day so stacked repeats show 75% / 55% badges cleanly.
  const occurrenceGrid = useMemo(
    () =>
      hourly.map((day) => {
        const seen = new Map<Session, number>();
        return day.map((s) => {
          if (s === "rest" || s === "free_easy") return 0;
          const occ = seen.get(s) ?? 0;
          seen.set(s, occ + 1);
          return occ;
        });
      }),
    [hourly],
  );

  // Group session options into Training drills, Meetings, and Break & Rest.
  const { drillOptions, meetingOptions, breakOptions } = useMemo(() => {
    const drills: SessionInfo[] = [];
    const meetings: SessionInfo[] = [];
    const breaks: SessionInfo[] = [];
    for (const s of view.sessions) {
      if (s.session === "rest" || s.session === "free_easy") breaks.push(s);
      else if (isMeetingSession(s.session)) meetings.push(s);
      else drills.push(s);
    }
    return { drillOptions: drills, meetingOptions: meetings, breakOptions: breaks };
  }, [view.sessions]);

  const visibleHours = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];

  const bandBefore: Record<number, string> = {
    0: "Morning · 09:00–12:00",
    3: "Midday Free & Easy · 12:00–14:00",
    5: "Afternoon · 14:00–18:00",
    9: "Extra hours · 18:00–22:00",
  };

  return (
    <div className="plan-tab">
      <div className="row training-controls">
        <label data-tip="Load a ready-made weekly schedule. You can stack or change any 1-hour slot afterwards.">
          Plan{" "}
          <select value={view.plan ?? ""} disabled={locked} onChange={(e) => e.target.value && change({ kind: "preset", key: e.target.value })}>
            {view.plan === null && <option value="">Custom plan</option>}
            {view.presets.map(([k, n]) => (
              <option key={k} value={k}>
                {n}
              </option>
            ))}
          </select>
        </label>
        <span className="seg" role="group" aria-label="Intensity">
          {INTENSITIES.map(([k, n, tip]) => (
            <button
              key={k}
              type="button"
              className={view.intensity === k ? "on" : ""}
              disabled={locked}
              data-tip={tip}
              onClick={() => change({ kind: "intensity", intensity: k })}
            >
              {n}
            </button>
          ))}
        </span>
        <label
          className="check"
          data-tip="Your assistant immediately drafts and adapts the weekly timetable around fixtures, squad needs, and their coaching style. Editing an hour overrides only that slot while keeping delegation on."
        >
          <input type="checkbox" checked={view.delegate} disabled={locked} onChange={(e) => change({ kind: "delegate", on: e.target.checked })} />{" "}
          Delegate schedule planning to assistant
        </label>
        {view.delegate && (() => {
          const hasOverrides = managerOverrideSet.size > 0;
          return (
            <button
              type="button"
              className="ghost small btn-reset-asst"
              disabled={locked || !hasOverrides}
              data-tip={
                hasOverrides
                  ? "Revert your manual slot overrides and restore your assistant's tailored weekly plan."
                  : "Already matches your assistant's deterministic plan for this week's fixture and squad state. Edit any hour to create an override."
              }
              onClick={() => change({ kind: "replan_week" })}
            >
              {hasOverrides ? "Reset to assistant plan" : "Matches assistant plan"}
            </button>
          );
        })()}
      </div>
      {view.delegate && view.assistant_note ? (
        <div className="assistant-plan-bar" role="status" aria-label="Assistant weekly plan summary">
          <div className="assistant-plan-copy">
            <strong>Assistant Plan</strong>
            <span>{view.assistant_note}</span>
          </div>
          <span className="assistant-plan-hint">
            {managerOverrideSet.size > 0
              ? `${managerOverrideSet.size} manual ${managerOverrideSet.size === 1 ? "override" : "overrides"} · assistant keeps future weeks`
              : "Edit any hour to override without turning delegation off"}
          </span>
        </div>
      ) : (
        view.plan && <p className="muted small">{view.presets.find(([k]) => k === view.plan)?.[2]}</p>
      )}

      <div className="squad-routine-bar" aria-label="Weekly training template structure">
        <div className="squad-routine-rhythm">
          <strong>Weekly Training Template</strong>
          <span>·</span>
          <span>1-Hour Stackable Modules</span>
          <span>·</span>
          <span>Morning 09:00–12:00</span>
          <span>·</span>
          <span>Free &amp; Easy 12:00–14:00</span>
          <span>·</span>
          <span>Afternoon 14:00–18:00</span>
          <span>·</span>
          <span>Extra 18:00–22:00</span>
        </div>
        <span className="squad-template-sub">
          Repeating Mon–Sun blueprint · auto-adapts around matchdays in “The next two weeks”
        </span>
      </div>

      <table className="plan-grid hourly-grid">
        <thead>
          <tr>
            <th>Time</th>
            {DAY_NAMES.map((d, i) => {
              const dl = dayLoads[i]?.load ?? 0;
              return (
                <th key={d}>
                  <div className="day-col-head">
                    <span>{d}</span>
                    <span className="day-col-load" data-tip={`Daily load ${dl.toFixed(1)} before intensity`}>
                      {dl.toFixed(1)}
                    </span>
                  </div>
                  <div className="day-load" data-tip={`Load ${dl.toFixed(1)} before intensity`}>
                    <Meter value={dl} max={maxDay} tone={dl > 5 ? "low" : dl > 3.2 ? "mid" : "high"} />
                  </div>
                </th>
              );
            })}
          </tr>
        </thead>
        <tbody>
          {visibleHours.map((h) => {
            const startMin = hourStarts[h] ?? (9 + h) * 60;
            const timeLabel = clockOf(startMin);
            const bandTitle = bandBefore[h];
            return (
              <Fragment key={h}>
                {bandTitle && (
                  <tr className="band-divider">
                    <td colSpan={8}>{bandTitle}</td>
                  </tr>
                )}
                <tr>
                  <th>{timeLabel}</th>
                  {hourly.map((day, d) => {
                    const cur = day[h] ?? "rest";
                    const prev = h > 0 ? day[h - 1] : null;
                    const occ = occurrenceGrid[d]?.[h] ?? 0;
                    const stacked = occ > 0 && cur !== "rest" && cur !== "free_easy";
                    const contiguousStack = stacked && prev === cur;
                    const heavyStack = dayLoads[d]?.heavyStackIndices.includes(h) ?? false;
                    const lateNight = dayLoads[d]?.lateNightIndices.includes(h) ?? false;
                    const isExtraRest = h >= 9 && cur === "rest";
                    const conflict = weekConflicts.get(`${d}-${h}`);
                    const isAsstTweak = view.delegate && assistantTweakSet.has(`${d}-${h}`);
                    const isMgrOverride = view.delegate && managerOverrideSet.has(`${d}-${h}`);
                    const effPct = Math.round(repeatWeight(occ) * 100);
                    const cellClasses = [
                      "hourly-cell",
                      "session",
                      `f-${family(cur)}`,
                      isExtraRest ? "is-extra-rest" : "",
                      contiguousStack ? "is-stacked" : "",
                      heavyStack ? "is-heavy-stack" : "",
                      lateNight ? "is-late-night" : "",
                      isAsstTweak ? "is-asst-tweak" : "",
                      isMgrOverride ? "is-mgr-override" : "",
                      conflict ? (conflict.excused ? "has-conflict-excused" : "has-conflict-unexcused") : "",
                    ]
                      .filter(Boolean)
                      .join(" ");

                    const tipParts: string[] = [];
                    const baseTip = sessionTip(sessions.get(cur));
                    if (baseTip) tipParts.push(baseTip);
                    if (isAsstTweak) tipParts.push("Tailored by your assistant for this week's fixture and squad needs.");
                    if (isMgrOverride) tipParts.push("Manual manager override for this week — assistant delegation remains active for future weeks.");
                    if (stacked) tipParts.push(`Stacked repeat #${occ + 1}: ${effPct}% efficiency.`);
                    if (heavyStack) tipParts.push("Back-to-back heavy physical drills: +0.25 fatigue strain surcharge.");
                    if (lateNight) {
                      tipParts.push(
                        "Late-night heavy physical drill (20:00–21:00): +0.25 load, extra jadedness, condition drain & slight morale dip. Meetings, video & team bonding have no penalty.",
                      );
                    }
                    if (conflict) {
                      tipParts.push(
                        conflict.excused
                          ? `Excused duty (${conflict.reason}): assistant covers at reduced pitch efficiency with no trust penalty.`
                          : `Unexcused absence (${conflict.reason}): lower session effect and squad trust risk if repeated.`,
                      );
                    }

                    return (
                      <td key={d} className={cellClasses} data-tip={tipParts.join(" ")}>
                        <select
                          value={cur}
                          disabled={locked}
                          aria-label={`${DAY_NAMES[d]} ${timeLabel}`}
                          onChange={(e) => change({ kind: "hourly_session", day: d, hour_idx: h, session: e.target.value as Session })}
                        >
                          <optgroup label="Training drills">
                            {drillOptions.map((x) => (
                              <option key={x.session} value={x.session}>
                                {x.name}
                              </option>
                            ))}
                          </optgroup>
                          <optgroup label="Meetings">
                            {meetingOptions.map((x) => (
                              <option key={x.session} value={x.session}>
                                {x.name}
                              </option>
                            ))}
                          </optgroup>
                          <optgroup label="Break & Rest">
                            {breakOptions.map((x) => (
                              <option key={x.session} value={x.session}>
                                {x.name}
                              </option>
                            ))}
                          </optgroup>
                        </select>
                        {(stacked || heavyStack || lateNight || isAsstTweak || isMgrOverride) && (
                          <div className="hourly-meta-row">
                            <span>
                              {stacked && <span className="hourly-stack-note">×{occ + 1} · {effPct}%</span>}
                              {!stacked && isAsstTweak && <span className="hourly-asst-note">Asst.</span>}
                              {!stacked && isMgrOverride && <span className="hourly-override-note">Override</span>}
                            </span>
                            <span>
                              {lateNight && <span className="hourly-late-note">Late night</span>}
                              {!lateNight && heavyStack && <span className="hourly-heavy-note">Heavy stack</span>}
                              {stacked && isAsstTweak && !heavyStack && !lateNight && <span className="hourly-asst-note">Asst.</span>}
                              {stacked && isMgrOverride && !heavyStack && !lateNight && <span className="hourly-override-note">Override</span>}
                            </span>
                          </div>
                        )}
                        {conflict && (
                          <span className={`hourly-conflict-note ${conflict.excused ? "excused" : "unexcused"}`}>
                            {conflict.excused ? "Asst. covering" : "Absent"} · {conflict.reason}
                          </span>
                        )}
                      </td>
                    );
                  })}
                </tr>
              </Fragment>
            );
          })}
        </tbody>
      </table>

      <p className="muted small">
        Average daily load {weekLoad.toFixed(1)} (standard week {standardHourlyBaseline.toFixed(1)}). Stacking the same 1-hour module in one day tapers returns (100% → 75% → 55%). Back-to-back heavy drills and late-night heavy physical drills (20:00–21:00) add a +0.25 fatigue strain surcharge.
      </p>
      <div className="legend small">
        <span>
          <i className="swatch f-fitness" /> Fitness
        </span>
        <span>
          <i className="swatch f-technical" /> Ball work
        </span>
        <span>
          <i className="swatch f-tactical" /> Tactical
        </span>
        <span>
          <i className="swatch f-meeting" /> Meetings
        </span>
        <span>
          <i className="swatch f-easy" /> Light
        </span>
        <span>
          <i className="swatch f-free" /> Free &amp; easy
        </span>
        <span>
          <i className="swatch f-rest" /> Rest
        </span>
      </div>

      <h3>Matchday microcycle &amp; load rules</h3>
      <div className="training-rules-grid">
        <label className="check" data-tip="Automatically adapts each week around matchdays (-2MD opponent prep, -1MD sharpness, +1MD recovery/top-up, +2MD rest day).">
          <input
            type="checkbox"
            checked={rules.microcycle_auto}
            disabled={locked}
            onChange={(e) => change({ kind: "rules", rules: { ...rules, microcycle_auto: e.target.checked } })}
          />{" "}
          Auto-adapt microcycle to matchdays
        </label>
        <label className="check" data-tip="Players who played 45 minutes or more do recovery on +1MD.">
          <input
            type="checkbox"
            checked={rules.recover_after_match}
            disabled={locked}
            onChange={(e) => change({ kind: "rules", rules: { ...rules, recover_after_match: e.target.checked } })}
          />{" "}
          Starters recover (+1MD)
        </label>
        <label className="check" data-tip="On +1MD, fit non-starters (<45 min) run a ball mastery & match practice sharpness top-up while starters recover.">
          <input
            type="checkbox"
            checked={rules.non_starter_topup}
            disabled={locked || !rules.microcycle_auto}
            onChange={(e) => change({ kind: "rules", rules: { ...rules, non_starter_topup: e.target.checked } })}
          />{" "}
          Non-starters sharpness top-up (+1MD)
        </label>
        <label className="check" data-tip="On +2MD (when next match is 4+ days away), give the squad a full rest day to clear jadedness.">
          <input
            type="checkbox"
            checked={rules.auto_rest_day}
            disabled={locked || !rules.microcycle_auto}
            onChange={(e) => change({ kind: "rules", rules: { ...rules, auto_rest_day: e.target.checked } })}
          />{" "}
          Auto squad rest day (+2MD)
        </label>
        <label className="check" data-tip="Heavy hourly sessions become team shape / set pieces on -1MD.">
          <input
            type="checkbox"
            checked={rules.ease_before_match}
            disabled={locked}
            onChange={(e) => change({ kind: "rules", rules: { ...rules, ease_before_match: e.target.checked } })}
          />{" "}
          Ease off before match (-1MD)
        </label>
        <label className="check" data-tip="In 2+ match weeks, automatically lighten heavy afternoon fitness work to recovery.">
          <input
            type="checkbox"
            checked={rules.auto_trim_congested}
            disabled={locked || !rules.microcycle_auto}
            onChange={(e) => change({ kind: "rules", rules: { ...rules, auto_trim_congested: e.target.checked } })}
          />{" "}
          Auto-trim heavy work in congested weeks
        </label>
        <label data-tip="Players below this condition only do recovery. Set to Off to train everyone.">
          Rest players below{" "}
          <select
            value={rules.rest_below}
            disabled={locked}
            onChange={(e) => change({ kind: "rules", rules: { ...rules, rest_below: Number(e.target.value) } })}
          >
            {[0, 60, 65, 70, 75, 80, 85, 90].map((v) => (
              <option key={v} value={v}>
                {v === 0 ? "Off" : `${v}%`}
              </option>
            ))}
          </select>
        </label>
      </div>
      <p className="muted small">
        On match days only light morning activation or briefings go ahead. Your microcycle adapts automatically around fixture dates while keeping your weekly timetable intact.
      </p>

      <h3>The next two weeks</h3>
      <div className="calendar-strip">
        {view.days.map((d) => {
          const runs = d.hourly ? collapseHourlyRuns(d.hourly, hourStarts) : null;
          return (
            <div key={d.date} className={`cal-day ${d.match_today ? "match" : ""} ${d.rest_day ? "rest-day" : ""}`}>
              <div className="cal-date">
                <strong>{niceDate(d.date, false)}</strong>
                <span className="row tight" style={{ gap: 4 }}>
                  {d.md_tag && (
                    <span className={`md-tag ${d.md_tag === "MD" ? "is-md" : d.rest_day ? "is-rest" : ""}`}>{d.md_tag}</span>
                  )}
                  {d.match_today && <span className="tag warn">v {d.match_today}</span>}
                </span>
              </div>
              {d.rest_day ? (
                <div className="cal-session f-easy changed" data-tip="Full squad rest day on +2MD to clear jadedness">
                  Squad rest day (+2MD)
                </div>
              ) : runs ? (
                runs.length > 0 ? (
                  runs.map((run) => {
                    const why = run.indices
                      .map((idx) => d.hourly_changed?.find(([k]) => k === idx)?.[1])
                      .find(Boolean);
                    const timeRange =
                      run.count > 1 ? `${clockOf(run.startMin)}–${clockOf(run.endMin)}` : clockOf(run.startMin);
                    return (
                      <div
                        key={`${run.startMin}-${run.session}`}
                        className={`cal-session cal-run f-${family(run.session)} ${why ? "changed" : ""}`}
                        data-tip={why ? `${why}: adapted from the weekly timetable` : sessionTip(sessions.get(run.session))}
                      >
                        <span>
                          {sessions.get(run.session)?.name ?? label(run.session)}
                          {run.count > 1 ? ` ×${run.count}` : ""}
                        </span>
                        <span className="cal-run-time">{timeRange}</span>
                      </div>
                    );
                  })
                ) : (
                  <div className="cal-session f-rest">{d.match_today ? "Matchday focus" : "Rest / Free"}</div>
                )
              ) : (
                d.sessions.map((s, i) => {
                  const why = d.changed.find(([k]) => k === i)?.[1];
                  if (s === "rest" && !why) return null;
                  if (s === "rest" && why === "Optional extra block off") return null;
                  return (
                    <div
                      key={i}
                      className={`cal-session f-${family(s)} ${why ? "changed" : ""}`}
                      data-tip={why ? `${why}: adapted from the weekly plan` : sessionTip(sessions.get(s))}
                    >
                      {why && s === "rest" ? (d.match_today ? "Match" : "Off") : sessions.get(s)?.name}
                    </div>
                  );
                })
              )}
              {d.conflicts &&
                d.conflicts.map((c) => (
                  <div
                    key={`${c.hour_idx}-${c.reason}`}
                    className={`cal-conflict-note ${c.excused ? "" : "unexcused"}`}
                    data-tip={
                      c.excused
                        ? `Excused duty at ${clockOf(hourStarts[c.hour_idx] ?? 9 * 60)} — assistant covers with no trust penalty.`
                        : `Unexcused absence at ${clockOf(hourStarts[c.hour_idx] ?? 9 * 60)} — reduced effect & trust risk.`
                    }
                  >
                    {c.excused ? "Asst. covering" : "Absent"} · {c.reason}
                  </div>
                ))}
              {d.after_match && (
                <div className="cal-session f-easy changed" data-tip="Players who played 45+ mins yesterday do recovery">
                  Starters recover
                </div>
              )}
              {d.non_starter_topup && (
                <div className="cal-session f-technical changed" data-tip="Fit non-starters (<45 mins) run a ball mastery & match practice sharpness top-up">
                  Non-starters top-up
                </div>
              )}
              {d.congested && !d.match_today && (
                <div className="small muted" style={{ fontSize: 10 }}>
                  Congested week
                </div>
              )}
              <Meter value={d.load} max={maxDay} tone={d.load > 5 ? "low" : d.load > 3.2 ? "mid" : "high"} tip={`Load ${d.load.toFixed(1)}`} />
            </div>
          );
        })}
      </div>
    </div>
  );
}

function SquadTab({ view, locked, change, onPick }: { view: TrainingView; locked: boolean; change: (c: TrainingChange) => void; onPick: (id: Id) => void }) {
  const [unit, setUnit] = useState<TrainingUnit | "all">("all");
  const rows = view.players.filter((p) => unit === "all" || p.unit === unit);
  return (
    <>
      <Tabs<TrainingUnit | "all">
        small
        tabs={[
          ["all", "Everyone", view.players.length],
          ["keepers", "Keepers", view.players.filter((p) => p.unit === "keepers").length],
          ["back_line", "Back line", view.players.filter((p) => p.unit === "back_line").length],
          ["front_line", "Front line", view.players.filter((p) => p.unit === "front_line").length],
        ]}
        value={unit}
        onChange={setUnit}
      />
      <table className="training-squad">
        <thead>
          <tr>
            <th>Player</th>
            <th>Pos</th>
            <th data-tip="Condition now">Condition</th>
            <th data-tip="Match sharpness: kept up by playing and by practice matches. Below 75% a player is rusty.">Sharpness</th>
            <th data-tip="This week's workload against the last month's. Around 1.0 is steady; above 1.3 is a spike that raises injury risk.">Workload</th>
            <th data-tip="Chance of a training injury this week">Risk</th>
            <th>Training</th>
            <th>Focus</th>
            <th data-tip="Attribute points gained minus lost this season">Season</th>
            <th>Coach says</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((p) => (
            <tr key={p.id} className="clickable" data-ctx-player={p.id} data-ctx-label={p.name} data-ctx-own="1" onClick={() => onPick(p.id)}>
              <td>
                <strong>{p.name}</strong> <span className="muted small">{p.age}</span>
                {p.learn && (
                  <span className="tag" data-tip={`Learning ${p.learn[0]}: ${pct(p.learn[1])}`}>
                    → {p.learn[0]}
                  </span>
                )}
                {p.mentor && (
                  <span className="tag" data-tip="Has a mentor">
                    Mentored
                  </span>
                )}
                <FreshnessTag f={p.freshness} />
              </td>
              <td>
                <span className={`pos pos-${p.position}`}>{p.position}</span>
              </td>
              <td className="meter-cell" data-tip={pct(p.condition)}>
                <Meter value={p.condition} />
              </td>
              <td className="meter-cell" data-tip={pct(p.sharpness)}>
                <Meter value={p.sharpness} />
              </td>
              <td className="meter-cell">
                <Meter value={p.ratio} max={2} tone={ratioTone(p.ratio)} tip={`Ratio ${p.ratio.toFixed(2)}`} />{" "}
                <span className="small muted">{p.ratio.toFixed(2)}</span>
              </td>
              <td>{riskTag(p)}</td>
              <td onClick={(e) => e.stopPropagation()}>
                <select value={p.load} disabled={locked} onChange={(e) => change({ kind: "player_load", player: p.id, load: e.target.value as PlayerLoad })}>
                  {LOADS.map(([k, n]) => (
                    <option key={k} value={k}>
                      {n}
                    </option>
                  ))}
                </select>
              </td>
              <td className="small">{p.focus ? label(p.focus) : <span className="muted">None</span>}</td>
              <td className={`num ${p.season_change > 0 ? "good" : p.season_change < 0 ? "danger" : ""}`}>
                {p.season_change > 0 ? "+" : ""}
                {p.season_change}
              </td>
              <td className="small">{p.verdict}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="muted small">Click a player to set his focus, the role he trains for, a new position to learn, or a mentor.</p>
    </>
  );
}

function PlayerTraining({
  p,
  view,
  catalogue,
  locked,
  change,
  onClose,
  onProfile,
}: {
  p: TrainingPlayer;
  view: TrainingView;
  catalogue: Catalogue | null;
  locked: boolean;
  change: (c: TrainingChange) => void;
  onClose: () => void;
  onProfile?: () => void;
}) {
  const attrs = new Map(p.attributes.map(([n, v, pr]) => [n, { v, pr }]));
  const keeper = p.position === "GK";
  const groups: [string, string[]][] = keeper ? [["Goalkeeping", KEEPING], ...COLUMNS.filter(([g]) => g !== "Technical")] : COLUMNS;
  const focusOptions = groups.flatMap(([, list]) => list);
  const roles = (catalogue?.roles ?? []).filter((r) => [p.position, ...p.other_positions].some((pos) => r.positions.includes(pos)));
  const roleName = (r: string) => catalogue?.roles.find((x) => x.role === r)?.name ?? label(r);
  const roleKey = catalogue?.roles.find((x) => x.role === p.role)?.key ?? [];
  const mentors = view.players.filter((m) => m.id !== p.id && m.age >= 26);
  const canLearn = POSITIONS.filter((pos) => pos !== p.position && !p.other_positions.includes(pos) && (pos === "GK") === keeper);
  return (
    <Modal
      title={p.name}
      size="wide"
      onClose={onClose}
      footer={
        onProfile && (
          <button className="secondary" onClick={onProfile}>
            Full profile
          </button>
        )
      }
    >
      <p className="muted">
        {p.position} {p.other_positions.join(" ")} · age {p.age} · trains with the {UNIT_NAMES[p.unit].toLowerCase()} · {p.verdict.toLowerCase()} (
        {p.season_change >= 0 ? "+" : ""}
        {p.season_change} this season)
      </p>
      <div className="form-grid training-form">
        <label data-tip="Extra work on one attribute. Adds a little load every training day.">
          Focus
          <select value={p.focus ?? ""} disabled={locked} onChange={(e) => change({ kind: "focus", player: p.id, attribute: e.target.value || null })}>
            <option value="">None</option>
            {focusOptions.map((a) => (
              <option key={a} value={a}>
                {label(a)}
              </option>
            ))}
          </select>
        </label>
        <label data-tip="The key attributes of this role get a share of his work. By default he trains for the role he plays in your tactic.">
          Role
          <select value={p.role_set ? p.role : ""} disabled={locked} onChange={(e) => change({ kind: "role", player: p.id, role: e.target.value || null })}>
            <option value="">As in the tactic ({roleName(p.role)})</option>
            {roles.map((r) => (
              <option key={r.role} value={r.role}>
                {r.name}
              </option>
            ))}
          </select>
        </label>
        <label data-tip="How much of the plan he does">
          Training
          <select value={p.load} disabled={locked} onChange={(e) => change({ kind: "player_load", player: p.id, load: e.target.value as PlayerLoad })}>
            {LOADS.map(([k, n, tip]) => (
              <option key={k} value={k} title={tip}>
                {n}
              </option>
            ))}
          </select>
        </label>
        {!keeper && (
          <label data-tip="Which group he trains with. Each group works different attributes in the same session.">
            Unit
            <select
              value={p.unit_set ? p.unit : ""}
              disabled={locked}
              onChange={(e) => change({ kind: "unit", player: p.id, unit: (e.target.value || null) as TrainingUnit | null })}
            >
              <option value="">By position ({UNIT_NAMES[p.unit]})</option>
              <option value="back_line">Back line</option>
              <option value="front_line">Front line</option>
            </select>
          </label>
        )}
        {canLearn.length > 0 && (
          <label data-tip="Learning a new position takes most of a season; quicker for a position near his own.">
            Learn a position
            <select
              value={p.learn?.[0] ?? ""}
              disabled={locked}
              onChange={(e) => change({ kind: "learn", player: p.id, position: (e.target.value || null) as Position | null })}
            >
              <option value="">None</option>
              {canLearn.map((pos) => (
                <option key={pos} value={pos}>
                  {pos}
                </option>
              ))}
            </select>
          </label>
        )}
        {p.age <= 23 && (
          <label data-tip="A senior player who shows him the ropes. He develops a little faster and can pick up the mentor's professional habits.">
            Mentor
            <select
              value={p.mentor ?? ""}
              disabled={locked}
              onChange={(e) => change({ kind: "mentor", player: p.id, mentor: e.target.value ? Number(e.target.value) : null })}
            >
              <option value="">None</option>
              {mentors.map((m) => (
                <option key={m.id} value={m.id}>
                  {m.name} ({m.age})
                </option>
              ))}
            </select>
          </label>
        )}
      </div>
      {p.learn && (
        <div className="bar">
          <span>Learning {p.learn[0]}</span>
          <Meter value={p.learn[1]} />
          <span className="num small">{pct(p.learn[1])}</span>
        </div>
      )}
      <div className="cards training-player-stats">
        <div className="card stat">
          <span className="muted small">Condition</span>
          <strong>{pct(p.condition)}</strong>
        </div>
        <div className="card stat">
          <span className="muted small">Sharpness</span>
          <strong>{pct(p.sharpness)}</strong>
        </div>
        <div className="card stat">
          <span className="muted small">Workload ratio</span>
          <strong>{p.ratio.toFixed(2)}</strong>
        </div>
        <div className="card stat">
          <span className="muted small">Injury risk</span>
          <strong>{riskTag(p)}</strong>
        </div>
      </div>
      <h3>Progress to the next point</h3>
      <p className="muted small">
        The bar fills as he trains; when it is full the attribute goes up by one. A bar that empties into red means the attribute is about to drop.
        {roleKey.length > 0 && <> Role work goes to {roleKey.map(label).join(", ")}.</>}
      </p>
      <div className="attr-cols training-attrs">
        {groups.map(([g, list]) => (
          <div key={g} className="attr-col">
            <h4>{g}</h4>
            {list.map((a) => {
              const x = attrs.get(a);
              if (!x) return null;
              const neg = x.pr < 0;
              return (
                <div
                  key={a}
                  className={`attr-row progress-row ${p.focus === a ? "focus" : ""} ${roleKey.includes(a) ? "role-key" : ""}`}
                  data-tip={`${TIPS[a] ?? label(a)}. ${neg ? "Slipping" : "Progress"} ${pct(Math.abs(x.pr))}`}
                >
                  <span>{label(a)}</span>
                  <span className="track">
                    <span className={`fill ${neg ? "neg" : "mid"}`} style={{ width: `${Math.min(1, Math.abs(x.pr)) * 100}%` }} />
                  </span>
                  <strong className="num">{x.v}</strong>
                </div>
              );
            })}
          </div>
        ))}
      </div>
    </Modal>
  );
}

function CoachesTab({ view, locked, change }: { view: TrainingView; locked: boolean; change: (c: TrainingChange) => void }) {
  const quality = new Map(view.quality);
  const name = (id: Id) => view.coaches.find((c) => c.id === id)?.name ?? "?";
  return (
    <>
      <p className="muted">
        Each kind of session is led by the coaches named here. Better coaching makes the same session worth more. A coach who covers several areas is spread
        thin and gives each one less. Leave an area on automatic to let the staff sort it out.
      </p>
      <table>
        <thead>
          <tr>
            <th>Area</th>
            <th>Quality</th>
            <th>Coaches</th>
            <th />
          </tr>
        </thead>
        <tbody>
          {view.assignments.map(([cat, ids, manual]) => (
            <tr key={cat}>
              <td>{CATEGORY_NAMES[cat]}</td>
              <td>
                <Stars value={quality.get(cat) ?? 0} />
              </td>
              <td>{ids.length ? ids.map(name).join(", ") : <span className="muted">Nobody (the basics only)</span>}</td>
              <td>
                <select
                  value={manual ? "manual" : "auto"}
                  disabled={locked}
                  onChange={(e) => e.target.value === "auto" && change({ kind: "coaches", category: cat, staff: null })}
                >
                  <option value="auto">Automatic</option>
                  {manual && <option value="manual">Chosen by you</option>}
                </select>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      <h3>Coaching staff</h3>
      {view.coaches.length === 0 && <p className="muted">The club has no coaches. Hire some from the Club screen.</p>}
      <table>
        <thead>
          <tr>
            <th>Coach</th>
            <th>Job</th>
            {view.assignments.map(([cat]) => (
              <th key={cat} data-tip={`Tick to have this coach lead ${CATEGORY_NAMES[cat].toLowerCase()} sessions`}>
                {CATEGORY_NAMES[cat]}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {view.coaches.map((c) => (
            <tr key={c.id}>
              <td>
                <strong>{c.name}</strong>
                {c.covering.length > 1 && (
                  <span className="tag warn" data-tip="Covering several areas lowers his effect in each">
                    {c.covering.length} areas
                  </span>
                )}
              </td>
              <td className="small">{label(c.role)}</td>
              {c.ratings.map(([cat, r]) => {
                const assigned = view.assignments.find(([k]) => k === cat)?.[1] ?? [];
                const on = assigned.includes(c.id);
                return (
                  <td key={cat}>
                    <label className="check">
                      <input
                        type="checkbox"
                        checked={on}
                        disabled={locked}
                        onChange={() => change({ kind: "coaches", category: cat, staff: on ? assigned.filter((x) => x !== c.id) : [...assigned, c.id] })}
                      />
                      <Stars value={r} />
                    </label>
                  </td>
                );
              })}
            </tr>
          ))}
        </tbody>
      </table>
    </>
  );
}

function ReportTab({ view, onPlayer }: { view: TrainingView; onPlayer?: (id: Id) => void }) {
  return (
    <div className="two-col">
      <div>
        <h3>Weekly reports</h3>
        {view.reports.length === 0 && <p className="muted">The first report arrives at the end of the week.</p>}
        {view.reports.map((r, i) => {
          const ups = r.changes.filter(([, , d]) => d > 0);
          const downs = r.changes.filter(([, , d]) => d < 0);
          const by = (list: [Id, string, number][]) => {
            const m = new Map<Id, string[]>();
            for (const [id, a] of list) m.set(id, [...(m.get(id) ?? []), label(a)]);
            return [...m.entries()];
          };
          const who = (id: Id) => r.names[String(id)] ?? "A former player";
          return (
            <div key={i} className="card report-card">
              <div className="row tight">
                <strong>Week ending {r.week_ending ? niceDate(r.week_ending) : "?"}</strong>
                <span className="spacer" />
                <span className="muted small">
                  {r.plan} · average load {r.average_load.toFixed(1)}
                </span>
              </div>
              {ups.length === 0 && downs.length === 0 && r.injuries.length === 0 && r.learned.length === 0 && (
                <p className="muted small">A quiet week: nobody gained or lost a point.</p>
              )}
              {ups.length > 0 && (
                <ul className="plain small">
                  {by(ups).map(([id, list]) => (
                    <li key={id}>
                      <button className="link" data-ctx-player={id} data-ctx-label={who(id)} data-ctx-own="1" onClick={() => onPlayer?.(id)}>
                        {who(id)}
                      </button>{" "}
                      <span className="good">+ {list.join(", ")}</span>
                    </li>
                  ))}
                </ul>
              )}
              {downs.length > 0 && (
                <ul className="plain small">
                  {by(downs).map(([id, list]) => (
                    <li key={id}>
                      {who(id)} <span className="danger">− {list.join(", ")}</span>
                    </li>
                  ))}
                </ul>
              )}
              {r.injuries.map(([id, days]) => (
                <div key={id} className="small danger">
                  {who(id)} hurt in training, out about {days} days
                </div>
              ))}
              {r.learned.map(([id, pos]) => (
                <div key={id} className="small good">
                  {who(id)} can now play {pos}
                </div>
              ))}
            </div>
          );
        })}
      </div>
      <div>
        <h3>Formations</h3>
        <p className="muted small">
          Familiarity rises with team shape, practice matches and playing the formation, and fades slowly for formations you stop using.
        </p>
        {view.familiarity.map(([f, v]) => (
          <div key={f} className="bar">
            <span>
              {f}
              {f === view.formation && <span className="tag good">Current</span>}
            </span>
            <Meter value={v} />
            <span className="num small">{pct(v)}</span>
          </div>
        ))}
        <h3>Biggest improvers this season</h3>
        <ul className="plain small">
          {[...view.players]
            .sort((a, b) => b.season_change - a.season_change)
            .slice(0, 8)
            .map((p) => (
              <li key={p.id}>
                {p.name} <span className={p.season_change > 0 ? "good" : "muted"}>{p.season_change > 0 ? `+${p.season_change}` : p.season_change}</span>
              </li>
            ))}
        </ul>
      </div>
    </div>
  );
}
