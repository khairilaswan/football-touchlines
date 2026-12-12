import { Fragment, useEffect, useMemo, useState } from "react";
import { api, label, niceDate } from "../../api";
import type {
  Catalogue,
  DailyBlocks,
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
  DEFAULT_DAILY_BLOCKS,
  DEFAULT_TRAINING_RULES,
  formatBlockRange,
  validateDailyBlocks,
} from "../../agenda/routineHelpers";
import { clockOf } from "../../agenda/types";

type View = "plan" | "squad" | "coaches" | "report";

const DAY_NAMES = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const SLOT_NAMES = ["Morning", "Afternoon", "Extra"];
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

  return (
    <div className={`training ${isV4 ? "v4-training-screen" : ""}`}>
      {isV4 && (
        <section className="v4-screen-hero v4-training-hero" aria-label="Training Ground broadcast telemetry">
          <div className="v4-hero-top">
            <div>
              <span className="v4-hero-kicker">TRAINING COMPLEX · {view.formation}</span>
              <h1 className="v4-hero-title">{isSubTeam ? `${label(team!)} Training` : "Training Ground"}</h1>
              <p className="muted small" style={{ margin: "2px 0 0" }}>
                {view.delegate ? "Coach-led schedule" : "Manager-led schedule"} · {view.plan_name} · {label(view.intensity)} intensity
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
      <div className="page-head">
        {!isV4 && (
        <div>
          {!isSubTeam && <h1>Training</h1>}
          <p className="muted">
            {view.delegate ? "Your coach is running training" : "You are running training"} · {view.plan_name} · {label(view.intensity)} intensity
          </p>
        </div>
        )}
        <span className="spacer" />
        {error && <span className="error small">{error}</span>}
      </div>
      {!view.editable && <p className="note">Only the manager runs training. This is what the coaching staff have planned; you can look but not change it.</p>}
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
        <div className="card stat" data-tip="An opponent review on the day of or before a match sharpens concentration for it.">
          <span className="muted small">Next opponent</span>
          <strong>{view.prepared ? "Review planned" : "No review planned"}</strong>
        </div>
        {view.drilled && (
          <div
            className="card stat"
            data-tip={`How well drilled the team is in each part of the tactic. Shape, pressing, build-up and transition sessions raise each part; it slowly fades without them. Your tactic asks ${Math.round(view.complexity ?? 0)} things of the players against about ${Math.round(view.capacity ?? 0)} they can take in; learning speed ${Math.round((view.learning ?? 1) * 100)}%.`}
          >
            <span className="muted small">Tactic drilled</span>
            <div className="drill-bars">
              {(
                [
                  ["in_possession", "With the ball"],
                  ["out_of_possession", "Without the ball"],
                  ["pressing", "Pressing"],
                  ["build_up", "Build-up"],
                  ["transition", "Transitions"],
                  ["set_pieces", "Set pieces"],
                ] as const
              ).map(([k, label]) => (
                <div key={k}>
                  <span>{label}</span>
                  <span className="bar">
                    <i style={{ width: `${Math.min(100, Math.max(0, ((view.drilled![k] - 0.5) / 0.5) * 100))}%` }} />
                  </span>
                  <span className="muted">{pct(view.drilled![k])}</span>
                </div>
              ))}
            </div>
          </div>
        )}
        <div className="card stat">
          <span className="muted small">Fitness</span>
          <strong>
            {injured} injured · {atRisk} at risk
          </strong>
        </div>
      </div>

      <Tabs<View> header
        tabs={[
          ["plan", "Weekly plan", undefined, "Sessions for each day of the week and the rules around matches"],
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
  const blocks: DailyBlocks = view.daily_blocks ?? DEFAULT_DAILY_BLOCKS;
  const rules = { ...DEFAULT_TRAINING_RULES, ...view.rules };
  const [blockError, setBlockError] = useState<string | null>(null);

  const dayLoad = (d: number) =>
    view.schedule[d].reduce((a, s, idx) => {
      if (idx === 2 && !blocks.extra_enabled) return a;
      return a + (sessions.get(s)?.load ?? 0);
    }, 0);
  const weekLoad = view.schedule.reduce((a, _, d) => a + dayLoad(d), 0) / 7;
  const maxDay = 9;

  function updateBlocks(next: DailyBlocks) {
    const err = validateDailyBlocks(next);
    setBlockError(err);
    if (!err) {
      change({ kind: "daily_blocks", blocks: next });
    }
  }

  const hours = Array.from({ length: 17 }, (_, i) => (i + 6) * 60); // 06:00 to 22:00
  const slotMeta = [
    { idx: 0, label: SLOT_NAMES[0], range: formatBlockRange(blocks.morning_start, blocks.morning_end), disabled: false },
    { idx: 1, label: SLOT_NAMES[1], range: formatBlockRange(blocks.afternoon_start, blocks.afternoon_end), disabled: false },
    {
      idx: 2,
      label: blocks.extra_enabled ? "Extra" : "Extra (Off)",
      range: formatBlockRange(blocks.extra_start, blocks.extra_end),
      disabled: !blocks.extra_enabled,
    },
  ];

  return (
    <div className="plan-tab">
      <div className="row training-controls">
        <label data-tip="Load a ready-made week. You can change any session afterwards.">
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
          data-tip="Your assistant picks the plan each week to suit the fixtures and tells you when it changes. Changing any session takes training back."
        >
          <input type="checkbox" checked={view.delegate} disabled={locked} onChange={(e) => change({ kind: "delegate", on: e.target.checked })} /> Let my
          assistant plan the week
        </label>
      </div>
      {view.plan && <p className="muted small">{view.presets.find(([k]) => k === view.plan)?.[2]}</p>}

      <section className="training-blocks-card" aria-label="Professional club daily routine">
        <div className="daily-blocks-head">
          <div>
            <strong>Daily club training routine</strong>
            <span className="small muted">
              Default professional-club blocks (customisable). Midday free &amp; easy allows lunch, recovery, and individual meetings.
            </span>
          </div>
          <div className="row" style={{ gap: 10 }}>
            <label className="check small" data-tip="Evening extra slot (18:00–20:00) is optional and off by default for professional clubs.">
              <input
                type="checkbox"
                checked={blocks.extra_enabled}
                disabled={locked}
                onChange={(e) => updateBlocks({ ...blocks, extra_enabled: e.target.checked })}
                aria-label="Enable optional evening extra training session"
              />
              Optional extra session ({formatBlockRange(blocks.extra_start, blocks.extra_end)})
            </label>
            {!locked &&
              (blocks.morning_start !== DEFAULT_DAILY_BLOCKS.morning_start ||
                blocks.morning_end !== DEFAULT_DAILY_BLOCKS.morning_end ||
                blocks.break_start !== DEFAULT_DAILY_BLOCKS.break_start ||
                blocks.break_end !== DEFAULT_DAILY_BLOCKS.break_end ||
                blocks.afternoon_start !== DEFAULT_DAILY_BLOCKS.afternoon_start ||
                blocks.afternoon_end !== DEFAULT_DAILY_BLOCKS.afternoon_end ||
                blocks.extra_start !== DEFAULT_DAILY_BLOCKS.extra_start ||
                blocks.extra_end !== DEFAULT_DAILY_BLOCKS.extra_end ||
                blocks.extra_enabled !== DEFAULT_DAILY_BLOCKS.extra_enabled) && (
                <button
                  type="button"
                  className="ghost small"
                  onClick={() => updateBlocks({ ...DEFAULT_DAILY_BLOCKS })}
                  data-tip="Restore 09:00–12:00 morning, 12:00–14:00 free & easy, 14:00–17:00 afternoon, and optional 18:00–20:00 extra (off)."
                >
                  Reset defaults
                </button>
              )}
          </div>
        </div>

        <div className="training-blocks-grid">
          <div className="training-block-edit">
            <label className="block-title">
              <span>Morning session</span>
              <span className="muted small">{formatBlockRange(blocks.morning_start, blocks.morning_end)}</span>
            </label>
            <div className="training-block-hours">
              <select
                aria-label="Morning start"
                value={blocks.morning_start}
                disabled={locked}
                onChange={(e) => updateBlocks({ ...blocks, morning_start: Number(e.target.value) })}
              >
                {hours.filter((h) => h <= 11 * 60).map((h) => (
                  <option key={h} value={h}>{clockOf(h)}</option>
                ))}
              </select>
              <span>to</span>
              <select
                aria-label="Morning end"
                value={blocks.morning_end}
                disabled={locked}
                onChange={(e) => updateBlocks({ ...blocks, morning_end: Number(e.target.value) })}
              >
                {hours.filter((h) => h >= 10 * 60 && h <= 13 * 60).map((h) => (
                  <option key={h} value={h}>{clockOf(h)}</option>
                ))}
              </select>
            </div>
          </div>

          <div className="training-block-edit">
            <label className="block-title">
              <span>Free &amp; easy (Midday)</span>
              <span className="muted small">{formatBlockRange(blocks.break_start, blocks.break_end)}</span>
            </label>
            <div className="training-block-hours">
              <select
                aria-label="Break start"
                value={blocks.break_start}
                disabled={locked}
                onChange={(e) => updateBlocks({ ...blocks, break_start: Number(e.target.value) })}
              >
                {hours.filter((h) => h >= 11 * 60 && h <= 14 * 60).map((h) => (
                  <option key={h} value={h}>{clockOf(h)}</option>
                ))}
              </select>
              <span>to</span>
              <select
                aria-label="Break end"
                value={blocks.break_end}
                disabled={locked}
                onChange={(e) => updateBlocks({ ...blocks, break_end: Number(e.target.value) })}
              >
                {hours.filter((h) => h >= 12 * 60 && h <= 15 * 60).map((h) => (
                  <option key={h} value={h}>{clockOf(h)}</option>
                ))}
              </select>
            </div>
          </div>

          <div className="training-block-edit">
            <label className="block-title">
              <span>Afternoon session</span>
              <span className="muted small">{formatBlockRange(blocks.afternoon_start, blocks.afternoon_end)}</span>
            </label>
            <div className="training-block-hours">
              <select
                aria-label="Afternoon start"
                value={blocks.afternoon_start}
                disabled={locked}
                onChange={(e) => updateBlocks({ ...blocks, afternoon_start: Number(e.target.value) })}
              >
                {hours.filter((h) => h >= 13 * 60 && h <= 16 * 60).map((h) => (
                  <option key={h} value={h}>{clockOf(h)}</option>
                ))}
              </select>
              <span>to</span>
              <select
                aria-label="Afternoon end"
                value={blocks.afternoon_end}
                disabled={locked}
                onChange={(e) => updateBlocks({ ...blocks, afternoon_end: Number(e.target.value) })}
              >
                {hours.filter((h) => h >= 15 * 60 && h <= 18 * 60).map((h) => (
                  <option key={h} value={h}>{clockOf(h)}</option>
                ))}
              </select>
            </div>
          </div>

          <div className={`training-block-edit ${blocks.extra_enabled ? "" : "dim"}`}>
            <label className="block-title">
              <span>Extra session</span>
              <span className="muted small">{blocks.extra_enabled ? formatBlockRange(blocks.extra_start, blocks.extra_end) : "Optional · Off"}</span>
            </label>
            <div className="training-block-hours">
              <select
                aria-label="Extra start"
                value={blocks.extra_start}
                disabled={locked || !blocks.extra_enabled}
                onChange={(e) => updateBlocks({ ...blocks, extra_start: Number(e.target.value) })}
              >
                {hours.filter((h) => h >= 17 * 60 && h <= 20 * 60).map((h) => (
                  <option key={h} value={h}>{clockOf(h)}</option>
                ))}
              </select>
              <span>to</span>
              <select
                aria-label="Extra end"
                value={blocks.extra_end}
                disabled={locked || !blocks.extra_enabled}
                onChange={(e) => updateBlocks({ ...blocks, extra_end: Number(e.target.value) })}
              >
                {hours.filter((h) => h >= 18 * 60 && h <= 22 * 60).map((h) => (
                  <option key={h} value={h}>{clockOf(h)}</option>
                ))}
              </select>
            </div>
          </div>
        </div>
        {blockError && <p className="error small" style={{ margin: 0 }}>{blockError}</p>}
      </section>

      <table className="plan-grid">
        <thead>
          <tr>
            <th />
            {DAY_NAMES.map((d, i) => (
              <th key={d}>
                {d}
                <div className="day-load" data-tip={`Load ${dayLoad(i).toFixed(1)} before intensity`}>
                  <Meter value={dayLoad(i)} max={maxDay} tone={dayLoad(i) > 6 ? "low" : dayLoad(i) > 3.5 ? "mid" : "high"} />
                </div>
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {slotMeta.map(({ idx: s, label: slotLabel, range, disabled: slotOff }) => (
            <Fragment key={s}>
              {s === 1 && (
                <tr className="break-row">
                  <th>
                    Free &amp; easy
                    <div className="small muted">{formatBlockRange(blocks.break_start, blocks.break_end)}</div>
                  </th>
                  <td colSpan={7}>Midday recovery, lunch, physio checks &amp; 1-on-1 talks</td>
                </tr>
              )}
              <tr className={slotOff ? "extra-off" : ""}>
                <th>
                  {slotLabel}
                  <div className="small muted">{range}</div>
                </th>
                {view.schedule.map((day, d) => {
                  const cur = day[s];
                  return (
                    <td key={d} className={`session f-${family(slotOff ? "rest" : cur)}`} data-tip={slotOff ? "Enable the optional extra session above to schedule evening work." : sessionTip(sessions.get(cur))}>
                      <select
                        value={cur}
                        disabled={locked || slotOff}
                        aria-label={`${DAY_NAMES[d]} ${slotLabel}`}
                        onChange={(e) => change({ kind: "session", day: d, slot: s, session: e.target.value as Session })}
                      >
                        {view.sessions.map((x) => (
                          <option key={x.session} value={x.session}>
                            {x.name}
                          </option>
                        ))}
                      </select>
                    </td>
                  );
                })}
              </tr>
            </Fragment>
          ))}
        </tbody>
      </table>
      <p className="muted small">
        Average daily load {weekLoad.toFixed(1)} (the standard week is {view.baseline.toFixed(1)}). Heavier weeks tire players and, if the jump is sudden, risk
        injuries; lighter weeks keep them fresh but they improve more slowly. Hover a session to see what it works.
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
          <i className="swatch f-easy" /> Light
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
        <label className="check" data-tip="Sessions heavier than 2.0 become team shape / set pieces on -1MD.">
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
        On match days only light sessions (load 1.0 or less) go ahead. Your microcycle adapts automatically around fixture dates while keeping your weekly plan intact.
      </p>

      <h3>The next two weeks</h3>
      <div className="calendar-strip">
        {view.days.map((d) => (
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
            <Meter value={d.load} max={9} tone={d.load > 6 ? "low" : d.load > 3.5 ? "mid" : "high"} tip={`Load ${d.load.toFixed(1)}`} />
          </div>
        ))}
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
