// Many matches at once: a series (100 or more, or until stopped, taking
// changes mid-run), an A/B test, a sweep of one number or attribute, or an
// attribute impact report; with progress, the live dashboard over the run,
// reports, every match replayable from its seed, and CSV exports.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { Knob } from "../types";
import Dashboard, { DashConfig } from "./Dashboard";
import { fmtMetric, GroupSummary, labApi, scoped } from "./labApi";
import type { LabSceneSettings } from "./labScene";
import type { Curve, Difference, Gate, Impact, LabCatalogue, LabView, Poll, RunMark, RunRow, RunSpec, Scope, Setup, Stat, Values } from "./labTypes";
import ReplayPanel from "./ReplayPanel";

type Mode = "series" | "ab" | "sweep" | "impact";
type ResultTab = "summary" | "gates" | "ab" | "curve" | "impact" | "spread" | "matches" | "moments";

export interface Remembered {
  name: string;
  setup: Setup;
}

function pm(s: Stat | undefined, dp = 2) {
  if (!s || !s.n) return "–";
  return `${s.mean.toFixed(dp)} ± ${s.se.toFixed(dp)}`;
}

function range(from: number, to: number, steps: number): number[] {
  const n = Math.max(2, Math.min(40, Math.round(steps)));
  return Array.from({ length: n }, (_, i) => Number((from + ((to - from) * i) / (n - 1)).toPrecision(6)));
}

export default function RunPanel({
  lab,
  cat,
  knobs,
  remembered,
  dash,
  onDash,
  onError,
  width,
  runSpec,
  scene,
  onScene,
  today,
}: {
  lab: LabView;
  cat: LabCatalogue;
  knobs: Knob[];
  remembered: Remembered[];
  dash: DashConfig;
  onDash: (c: DashConfig) => void;
  onError: (e: string | null) => void;
  width: number;
  /** Run settings loaded from a settings file. */
  runSpec?: Partial<RunSpec> | null;
  scene?: LabSceneSettings;
  onScene?: (s: LabSceneSettings) => void;
  today?: string;
}) {
  const [mode, setMode] = useState<Mode>("series");
  const [matches, setMatches] = useState<number | "">(100);
  const [sim, setSim] = useState<"engine" | "quick">("engine");
  const [threads, setThreads] = useState(cat.threads);
  const [seedBase, setSeedBase] = useState(1);
  const [sameSeed, setSameSeed] = useState(false);
  const [maxMinutes, setMaxMinutes] = useState<number | "">("");
  const [settle, setSettle] = useState<{ on: boolean; metric: string; error: number }>({ on: false, metric: "goals", error: 0.05 });
  const [stopOn, setStopOn] = useState<string[]>([]);
  const [carry, setCarry] = useState<number | null>(null);
  // A/B
  const [bKind, setBKind] = useState<"remembered" | "knob" | "switches">(remembered.length ? "remembered" : "knob");
  const [bRemembered, setBRemembered] = useState(0);
  const [bKnob, setBKnob] = useState<{ key: string; value: number }>({ key: knobs.find((k) => k.affects_match)?.key ?? "", value: 0 });
  const [bSwitches, setBSwitches] = useState<string[]>([]);
  // Sweep
  const [sweepOf, setSweepOf] = useState<"knob" | "attribute" | "temperature" | "strictness" | "pitch">("knob");
  const [sweepKnob, setSweepKnob] = useState(knobs.find((k) => k.affects_match)?.key ?? "");
  const [sweepAttr, setSweepAttr] = useState({ team: 0, attr: "passing", players: "lineup" });
  const [sweep, setSweep] = useState({ from: 50, to: 150, steps: 6 });
  // Impact
  const [impact, setImpact] = useState({ team: 0, pct: 10, attrs: ["technical", "mental", "physical", "goalkeeping"], metric: "goal_diff" });
  // Progress and results
  const [poll, setPoll] = useState<Poll | null>(null);
  const [rows, setRows] = useState<RunRow[]>([]);
  const [marks, setMarks] = useState<RunMark[]>([]);
  const [tab, setTab] = useState<ResultTab>("summary");
  const [summary, setSummary] = useState<GroupSummary[] | null>(null);
  const [gates, setGates] = useState<[number, Gate[]][] | null>(null);
  const [diffs, setDiffs] = useState<Difference[] | null>(null);
  const [curve, setCurve] = useState<Curve | null>(null);
  const [impacts, setImpacts] = useState<Impact[] | null>(null);
  const [hist, setHist] = useState<{ lo: number; width: number; counts: number[] } | null>(null);
  const [reportMetric, setReportMetric] = useState("goals");
  const [reportScope, setReportScope] = useState<Scope>("match");
  const [summaryMetrics, setSummaryMetrics] = useState<string[]>(["goals", "xg", "shots", "passes", "pass_pct", "possession", "fouls", "distance"]);
  const [replay, setReplay] = useState<{ seed: number; group: number; frame?: number } | null>(null);
  const polling = useRef<number | null>(null);
  const defs = cat.metrics;
  const index = useMemo(() => new Map(defs.map((d, i) => [d.id, i])), [defs]);

  useEffect(() => {
    if (!runSpec) return;
    if (runSpec.mode) setMode(runSpec.mode as Mode);
    if (runSpec.matches !== undefined) setMatches(runSpec.matches ?? "");
    if (runSpec.sim) setSim(runSpec.sim);
    if (runSpec.seeds?.kind === "each") setSeedBase(runSpec.seeds.base);
    if (runSpec.seeds?.kind === "same") (setSameSeed(true), setSeedBase(runSpec.seeds.seed));
  }, [runSpec]);

  const running = !!poll && !poll.finished;

  const spec = (): RunSpec => {
    const base = {
      matches: matches === "" ? null : Math.max(1, Math.min(cat.max_matches, matches)),
      seeds: sameSeed ? ({ kind: "same", seed: seedBase } as const) : ({ kind: "each", base: seedBase } as const),
      sim,
      threads,
      stop: {
        max_seconds: maxMinutes === "" ? null : maxMinutes * 60,
        settle: settle.on ? { metric: settle.metric, scope: "match" as Scope, error: settle.error, min_matches: 30 } : null,
        on_marks: stopOn,
      },
      carry: carry === null ? null : { recovery: carry },
    };
    if (mode === "ab") {
      const b =
        bKind === "remembered" && remembered[bRemembered]
          ? { label: remembered[bRemembered].name, setup: remembered[bRemembered].setup }
          : bKind === "knob"
            ? { label: `${bKnob.key} = ${bKnob.value}`, knobs: { [bKnob.key]: bKnob.value } }
            : { label: `Without ${bSwitches.join(", ")}`, switches: [...lab.setup.switches, ...bSwitches] };
      return { ...base, mode: "ab", b };
    }
    if (mode === "sweep") {
      const values = range(sweep.from, sweep.to, sweep.steps);
      const of =
        sweepOf === "knob"
          ? ({ kind: "knob", key: sweepKnob } as const)
          : sweepOf === "attribute"
            ? ({
                kind: "attribute",
                team: sweepAttr.team,
                attr: ["technical", "mental", "physical", "goalkeeping"].includes(sweepAttr.attr) ? { kind: "group", group: sweepAttr.attr } : { kind: "one", name: sweepAttr.attr },
                players: sweepAttr.players === "all" ? { kind: "all" } : { kind: "lineup" },
              } as const)
            : ({ kind: sweepOf } as const);
      return { ...base, mode: "sweep", of, values } as RunSpec;
    }
    if (mode === "impact") return { ...base, mode: "impact", team: impact.team, attrs: impact.attrs, pct: impact.pct, players: { kind: "lineup" } };
    return { ...base, mode: "series" };
  };

  const startRun = async () => {
    onError(null);
    setRows([]);
    setMarks([]);
    setSummary(null);
    setGates(null);
    setDiffs(null);
    setCurve(null);
    setImpacts(null);
    setHist(null);
    setReplay(null);
    try {
      await labApi.runStart(spec());
      setTab(mode === "ab" ? "ab" : mode === "sweep" ? "curve" : mode === "impact" ? "impact" : "summary");
      setPoll({ rows: [], marks: [], done: 0, total: null, elapsed: 0, finished: false, reason: null, minutes_per_second: 0, eta: null, groups: [], layout: mode === "series" ? "series" : "grid" });
    } catch (e) {
      onError(String(e));
    }
  };

  const loadReports = useCallback(async () => {
    try {
      const [s, g] = await Promise.all([labApi.summary(), labApi.gates()]);
      setSummary(s);
      setGates(g);
      if (mode === "ab") setDiffs(await labApi.compare(0, 1, reportScope));
      if (mode === "sweep") setCurve(await labApi.curve(reportMetric, reportScope));
      if (mode === "impact") setImpacts(await labApi.impact(impact.metric, impact.team === 0 ? "home" : "away"));
      setHist(await labApi.histogram(reportMetric, 0, reportScope));
    } catch (e) {
      onError(String(e));
    }
  }, [mode, reportMetric, reportScope, impact.metric, impact.team, onError]);

  // Poll while running; reports refresh every few seconds and at the end.
  useEffect(() => {
    if (!poll || poll.finished) return;
    let alive = true;
    let ticks = 0;
    const loop = async () => {
      if (!alive) return;
      try {
        const p = await labApi.runPoll(rowsRef.current.length, marksRef.current.length);
        if (p && alive) {
          if (p.rows.length) setRows((r) => (rowsRef.current = [...r, ...p.rows]));
          if (p.marks.length) setMarks((m) => (marksRef.current = [...m, ...p.marks]));
          setPoll(p);
          ticks++;
          if (p.finished || ticks % 6 === 0) loadReports();
          if (p.finished) return;
        }
      } catch (e) {
        onError(String(e));
        return;
      }
      polling.current = window.setTimeout(loop, 500);
    };
    loop();
    return () => {
      alive = false;
      if (polling.current) window.clearTimeout(polling.current);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [poll?.finished, poll === null]);
  const rowsRef = useRef<RunRow[]>([]);
  const marksRef = useRef<RunMark[]>([]);
  useEffect(() => {
    rowsRef.current = rows;
  }, [rows]);
  useEffect(() => {
    marksRef.current = marks;
  }, [marks]);
  useEffect(() => {
    if (poll?.finished) loadReports();
  }, [reportMetric, reportScope, poll?.finished, loadReports]);

  // The live dashboard over a run: the running mean of the latest group.
  const latestGroup = poll?.groups.length ? poll.groups[poll.groups.length - 1].id : 0;
  const { meanValues, meanHistory } = useMemo(() => {
    const rs = rows.filter((r) => r.group === latestGroup);
    if (!rs.length) return { meanValues: undefined as Values | undefined, meanHistory: [] as Values[] };
    const n = defs.length;
    const sum: Values = Array.from({ length: n }, () => [0, 0]);
    const hist: Values[] = [];
    rs.forEach((r, k) => {
      for (let i = 0; i < n; i++) {
        const v = r.metrics[i] ?? [0, 0];
        sum[i][0] += v[0];
        sum[i][1] += v[1];
      }
      if (k % Math.max(1, Math.floor(rs.length / 60)) === 0 || k === rs.length - 1) hist.push(sum.map(([a, b]) => [a / (k + 1), b / (k + 1)]) as Values);
    });
    return { meanValues: sum.map(([a, b]) => [a / rs.length, b / rs.length]) as Values, meanHistory: hist };
  }, [rows, latestGroup, defs.length]);

  const groupName = (g: number) => poll?.groups.find((x) => x.id === g)?.label ?? String(g);
  const metricDef = (id: string) => defs[index.get(id) ?? 0];
  const allAttrs = cat.attributes.map((a) => a[0]);

  return (
    <div className="lab-run">
      <div className="lab-runbar wrap">
        <div className="ds-segment">
          {(
            [
              ["series", "Series"],
              ["ab", "A/B test"],
              ["sweep", "Sweep"],
              ["impact", "Attribute impact"],
            ] as [Mode, string][]
          ).map(([m, l]) => (
            <button key={m} className={mode === m ? "active" : ""} onClick={() => setMode(m)} disabled={running}>
              {l}
            </button>
          ))}
        </div>
        <label className="lab-inline">
          Matches{mode !== "series" ? " each" : ""}
          <input type="number" min={1} max={cat.max_matches} value={matches} placeholder="no limit" onChange={(e) => setMatches(e.target.value === "" ? "" : Number(e.target.value))} style={{ width: 80 }} />
        </label>
        <select value={sim} onChange={(e) => setSim(e.target.value as "engine" | "quick")} title="The 2D engine measures everything; the quick result only the match stats">
          <option value="engine">2D engine</option>
          <option value="quick">Quick result</option>
        </select>
        <label className="lab-inline">
          Threads
          <input type="number" min={1} max={64} value={threads} onChange={(e) => setThreads(Number(e.target.value))} style={{ width: 56 }} />
        </label>
        <label className="lab-inline" title="Match i plays seed base + i, so every match can be replayed">
          Seeds from
          <input type="number" value={seedBase} onChange={(e) => setSeedBase(Number(e.target.value))} style={{ width: 90 }} />
        </label>
        <label className="lab-check" title="Every match on one seed: they should all come out the same">
          <input type="checkbox" checked={sameSeed} onChange={(e) => setSameSeed(e.target.checked)} /> Same seed
        </label>
        <span className="ds-status-fill" />
        {running ? (
          <>
            {mode === "series" && (
              <button className="secondary small" onClick={() => labApi.runChange("Changed set-up").catch((e) => onError(String(e)))} title="Matches from the next one on use the current set-up">
                Use my changes from the next match
              </button>
            )}
            <button className="danger" onClick={() => labApi.runStop()}>
              Stop
            </button>
          </>
        ) : (
          <button onClick={startRun}>Run</button>
        )}
      </div>

      <details className="lab-block">
        <summary>Stop early, fixtures and mode settings</summary>
        <div className="lab-row wrap">
          <label className="lab-inline">
            Time limit (min)
            <input type="number" min={1} value={maxMinutes} placeholder="none" onChange={(e) => setMaxMinutes(e.target.value === "" ? "" : Number(e.target.value))} style={{ width: 70 }} />
          </label>
          <label className="lab-check">
            <input type="checkbox" checked={settle.on} onChange={(e) => setSettle({ ...settle, on: e.target.checked })} /> Stop when
          </label>
          <select value={settle.metric} onChange={(e) => setSettle({ ...settle, metric: e.target.value })}>
            {defs.map((d) => (
              <option key={d.id} value={d.id}>
                {d.label}
              </option>
            ))}
          </select>
          <label className="lab-inline">
            settles to ±
            <input type="number" step={0.01} value={settle.error} onChange={(e) => setSettle({ ...settle, error: Number(e.target.value) })} style={{ width: 64 }} />
          </label>
          <label className="lab-check" title="Carry match fitness from each match into the next, as in a run of fixtures (one thread)">
            <input type="checkbox" checked={carry !== null} onChange={(e) => setCarry(e.target.checked ? 0.15 : null)} /> Fixtures in a row
          </label>
          {carry !== null && (
            <label className="lab-inline">
              recovery
              <input type="number" step={0.05} min={0} max={1} value={carry} onChange={(e) => setCarry(Number(e.target.value))} style={{ width: 60 }} />
            </label>
          )}
        </div>
        <div className="lab-row wrap">
          <span className="small">Stop at the first:</span>
          {cat.rules
            .filter((r) => r.severity !== "info")
            .map((r) => (
              <label key={r.id} className="lab-check small" title={r.doc}>
                <input type="checkbox" checked={stopOn.includes(r.id)} onChange={(e) => setStopOn(e.target.checked ? [...stopOn, r.id] : stopOn.filter((x) => x !== r.id))} /> {r.label}
              </label>
            ))}
        </div>
        {mode === "ab" && (
          <div className="lab-row wrap">
            <span>B is</span>
            <select value={bKind} onChange={(e) => setBKind(e.target.value as typeof bKind)}>
              <option value="remembered" disabled={!remembered.length}>
                a remembered set-up
              </option>
              <option value="knob">the current set-up with one number changed</option>
              <option value="switches">the current set-up with systems switched off</option>
            </select>
            {bKind === "remembered" && (
              <select value={bRemembered} onChange={(e) => setBRemembered(Number(e.target.value))}>
                {remembered.map((r, i) => (
                  <option key={i} value={i}>
                    {r.name}
                  </option>
                ))}
              </select>
            )}
            {bKind === "knob" && <KnobPick knobs={knobs} value={bKnob.key} onChange={(key) => setBKnob({ key, value: knobs.find((k) => k.key === key)?.value ?? 0 })} />}
            {bKind === "knob" && <input type="number" step="any" value={bKnob.value} onChange={(e) => setBKnob({ ...bKnob, value: Number(e.target.value) })} style={{ width: 90 }} />}
            {bKind === "switches" &&
              cat.switches.map((s) => (
                <label key={s.id} className="lab-check small" title={s.doc}>
                  <input type="checkbox" checked={bSwitches.includes(s.id)} onChange={(e) => setBSwitches(e.target.checked ? [...bSwitches, s.id] : bSwitches.filter((x) => x !== s.id))} /> {s.label}
                </label>
              ))}
            <span className="muted small">A is the current set-up. Both play the same seeds, so the difference is paired match by match.</span>
          </div>
        )}
        {mode === "sweep" && (
          <div className="lab-row wrap">
            <select value={sweepOf} onChange={(e) => setSweepOf(e.target.value as typeof sweepOf)}>
              <option value="knob">An engine number</option>
              <option value="attribute">An attribute</option>
              <option value="temperature">Temperature</option>
              <option value="strictness">Referee strictness</option>
              <option value="pitch">Pitch condition</option>
            </select>
            {sweepOf === "knob" && <KnobPick knobs={knobs} value={sweepKnob} onChange={setSweepKnob} />}
            {sweepOf === "attribute" && (
              <>
                <select value={sweepAttr.team} onChange={(e) => setSweepAttr({ ...sweepAttr, team: Number(e.target.value) })}>
                  <option value={0}>Home</option>
                  <option value={1}>Away</option>
                </select>
                <select value={sweepAttr.attr} onChange={(e) => setSweepAttr({ ...sweepAttr, attr: e.target.value })}>
                  {["technical", "mental", "physical", "goalkeeping"].map((g) => (
                    <option key={g} value={g}>
                      All {g}
                    </option>
                  ))}
                  {allAttrs.map((a) => (
                    <option key={a} value={a}>
                      {a.replace(/_/g, " ")}
                    </option>
                  ))}
                </select>
                <select value={sweepAttr.players} onChange={(e) => setSweepAttr({ ...sweepAttr, players: e.target.value })}>
                  <option value="lineup">for the XI</option>
                  <option value="all">for everyone</option>
                </select>
              </>
            )}
            <label className="lab-inline">
              from
              <input type="number" step="any" value={sweep.from} onChange={(e) => setSweep({ ...sweep, from: Number(e.target.value) })} style={{ width: 70 }} />
            </label>
            <label className="lab-inline">
              to
              <input type="number" step="any" value={sweep.to} onChange={(e) => setSweep({ ...sweep, to: Number(e.target.value) })} style={{ width: 70 }} />
            </label>
            <label className="lab-inline">
              in
              <input type="number" min={2} max={40} value={sweep.steps} onChange={(e) => setSweep({ ...sweep, steps: Number(e.target.value) })} style={{ width: 56 }} />
              steps
            </label>
            <span className="muted small">{range(sweep.from, sweep.to, sweep.steps).join(", ")}</span>
          </div>
        )}
        {mode === "impact" && (
          <div className="lab-row wrap">
            <select value={impact.team} onChange={(e) => setImpact({ ...impact, team: Number(e.target.value) })}>
              <option value={0}>Home XI</option>
              <option value={1}>Away XI</option>
            </select>
            <label className="lab-inline">
              each raised by
              <input type="number" min={1} max={100} value={impact.pct} onChange={(e) => setImpact({ ...impact, pct: Number(e.target.value) })} style={{ width: 56 }} />%
            </label>
            <select
              value={impact.attrs.length > 4 ? "each" : "groups"}
              onChange={(e) => setImpact({ ...impact, attrs: e.target.value === "each" ? allAttrs : ["technical", "mental", "physical", "goalkeeping"] })}
            >
              <option value="groups">Attribute groups (4 variants)</option>
              <option value="each">Every attribute ({allAttrs.length} variants)</option>
            </select>
            <label className="lab-inline">
              ranked by
              <select value={impact.metric} onChange={(e) => setImpact({ ...impact, metric: e.target.value })}>
                {defs.map((d) => (
                  <option key={d.id} value={d.id}>
                    {d.label}
                  </option>
                ))}
              </select>
            </label>
          </div>
        )}
      </details>

      {poll && (
        <div className="lab-progress">
          <progress max={poll.total ?? Math.max(poll.done, 1)} value={poll.done} />
          <span>
            <strong>{poll.done}</strong>
            {poll.total ? ` of ${poll.total}` : ""} matches · {poll.elapsed.toFixed(0)} s · {poll.minutes_per_second.toFixed(0)} match minutes a second
            {poll.eta !== null && ` · about ${Math.ceil(poll.eta)} s to go`}
          </span>
          {poll.reason && <span className="muted">{poll.reason}</span>}
          <span className="ds-status-fill" />
          <button className="link small" disabled={!rows.length} onClick={() => labApi.runExport(false, true).catch((e) => onError(String(e)))}>
            Export matches (CSV)
          </button>
          <button className="link small" disabled={!rows.length} onClick={() => labApi.runExport(true).catch((e) => onError(String(e)))}>
            Export summary (CSV)
          </button>
        </div>
      )}

      {rows.length > 0 && <Dashboard defs={defs} values={meanValues} history={meanHistory} config={dash} onConfig={onDash} names={[lab.sides[0]?.name ?? "Home", lab.sides[1]?.name ?? "Away"]} />}

      {rows.length > 0 && (
        <div className="lab-results">
          <div className="lab-row wrap">
            <div className="ds-segment">
              {(
                [
                  ["summary", "Summary"],
                  ["gates", "Realism gates"],
                  ...(mode === "ab" ? [["ab", "A/B"]] : []),
                  ...(mode === "sweep" ? [["curve", "Sweep curve"]] : []),
                  ...(mode === "impact" ? [["impact", "Impact"]] : []),
                  ["spread", "Spread"],
                  ["matches", `Matches (${rows.length})`],
                  ["moments", `Moments (${marks.length})`],
                ] as [ResultTab, string][]
              ).map(([k, l]) => (
                <button key={k} className={tab === k ? "active" : ""} onClick={() => setTab(k)}>
                  {l}
                </button>
              ))}
            </div>
            {(tab === "curve" || tab === "spread" || tab === "ab") && (
              <>
                {tab !== "ab" && (
                  <select value={reportMetric} onChange={(e) => setReportMetric(e.target.value)}>
                    {defs.map((d) => (
                      <option key={d.id} value={d.id}>
                        {d.label}
                      </option>
                    ))}
                  </select>
                )}
                <select value={reportScope} onChange={(e) => setReportScope(e.target.value as Scope)}>
                  <option value="match">Match</option>
                  <option value="home">Home</option>
                  <option value="away">Away</option>
                  <option value="diff">Home − away</option>
                </select>
              </>
            )}
            <button className="link small" onClick={loadReports}>
              Refresh
            </button>
          </div>

          {tab === "summary" && summary && <SummaryTable summary={summary} metrics={summaryMetrics} setMetrics={setSummaryMetrics} defs={defs} />}
          {tab === "gates" && gates && <GatesTable gates={gates} groupName={groupName} />}
          {tab === "ab" && diffs && <DiffTable diffs={diffs} defs={defs} index={index} names={[groupName(0), groupName(1)]} />}
          {tab === "curve" && curve && <CurveChart curve={curve} def={metricDef(curve.id)} width={Math.min(width, 760)} />}
          {tab === "impact" && impacts && <ImpactTable impacts={impacts} def={metricDef(impact.metric)} />}
          {tab === "spread" && hist && <Histogram hist={hist} def={metricDef(reportMetric)} width={Math.min(width, 760)} />}
          {tab === "matches" && (
            <div className="lab-scroll">
              <table className="lab-table">
                <thead>
                  <tr>
                    <th>#</th>
                    <th>Variant</th>
                    <th>Seed</th>
                    <th>Score</th>
                    <th>xG</th>
                    <th>Marks</th>
                    <th>ms</th>
                    <th />
                  </tr>
                </thead>
                <tbody>
                  {rows
                    .slice()
                    .reverse()
                    .slice(0, 500)
                    .map((r) => (
                      <tr key={r.n}>
                        <td>{r.index + 1}</td>
                        <td>{groupName(r.group)}</td>
                        <td>{r.seed}</td>
                        <td>
                          {r.score[0]}–{r.score[1]}
                          {r.penalties && ` (${r.penalties[0]}–${r.penalties[1]} pens)`}
                        </td>
                        <td>
                          {index.has("xg") && `${(r.metrics[index.get("xg")!]?.[0] ?? 0).toFixed(2)}–${(r.metrics[index.get("xg")!]?.[1] ?? 0).toFixed(2)}`}
                        </td>
                        <td>{r.marks || ""}</td>
                        <td className="muted">{r.ms}</td>
                        <td>
                          <button className="link small" disabled={sim === "quick"} onClick={() => setReplay({ seed: r.seed, group: r.group })}>
                            Replay
                          </button>
                        </td>
                      </tr>
                    ))}
                </tbody>
              </table>
            </div>
          )}
          {tab === "moments" && (
            <div className="lab-scroll">
              <table className="lab-table">
                <thead>
                  <tr>
                    <th>Moment</th>
                    <th>Variant</th>
                    <th>Match</th>
                    <th>Minute</th>
                    <th>What</th>
                    <th />
                  </tr>
                </thead>
                <tbody>
                  {marks
                    .slice()
                    .sort((a, b) => (a.severity === b.severity ? 0 : a.severity === "impossible" ? -1 : b.severity === "impossible" ? 1 : a.severity === "odd" ? -1 : 1))
                    .slice(0, 500)
                    .map((m, i) => (
                      <tr key={i} className={`sev-${m.severity}`}>
                        <td>{m.label}</td>
                        <td>{groupName(m.group)}</td>
                        <td>{m.index + 1}</td>
                        <td>{m.minute}'</td>
                        <td className="small">{m.text}</td>
                        <td>
                          <button className="link small" onClick={() => setReplay({ seed: m.seed, group: m.group, frame: m.frame })}>
                            Replay
                          </button>
                        </td>
                      </tr>
                    ))}
                </tbody>
              </table>
            </div>
          )}
        </div>
      )}

      {replay && (
        <ReplayPanel
          seed={replay.seed}
          group={replay.group}
          startFrame={replay.frame}
          onClose={() => setReplay(null)}
          width={width}
          onError={onError}
          lab={lab}
          scene={scene}
          onScene={onScene}
          today={today}
        />
      )}
      {rows.length === 0 && !poll && (
        <p className="muted small">
          A series plays the current set-up again and again: 100 matches by default, or leave Matches empty to run until you press Stop. Change anything while it runs and press "Use my changes" to carry on with them.
          Every match keeps its seed, so any one can be replayed in full.
        </p>
      )}
      {poll?.finished && rows.length > 0 && meanValues && (
        <p className="muted small">
          Over {rows.filter((r) => r.group === latestGroup).length} matches of "{groupName(latestGroup)}":{" "}
          {["goals", "xg", "shots"]
            .filter((id) => index.has(id))
            .map((id) => `${metricDef(id).label.toLowerCase()} ${fmtMetric(scoped(meanValues, index.get(id)!, "match", defs, index), metricDef(id).unit, 2)}`)
            .join(", ")}
          .
        </p>
      )}
    </div>
  );
}

function KnobPick({ knobs, value, onChange }: { knobs: Knob[]; value: string; onChange: (key: string) => void }) {
  const [q, setQ] = useState("");
  const list = knobs.filter((k) => k.affects_match && (!q || k.label.toLowerCase().includes(q.toLowerCase()) || k.key.includes(q.toLowerCase()))).slice(0, 200);
  return (
    <span className="lab-knobpick">
      <input placeholder="Find a number" value={q} onChange={(e) => setQ(e.target.value)} style={{ width: 130 }} />
      <select value={value} onChange={(e) => onChange(e.target.value)}>
        {!list.some((k) => k.key === value) && <option value={value}>{value}</option>}
        {list.map((k) => (
          <option key={k.key} value={k.key} title={k.doc}>
            {k.section}: {k.label}
          </option>
        ))}
      </select>
    </span>
  );
}

function SummaryTable({ summary, metrics, setMetrics, defs }: { summary: GroupSummary[]; metrics: string[]; setMetrics: (m: string[]) => void; defs: LabCatalogue["metrics"] }) {
  const [add, setAdd] = useState("");
  return (
    <div className="lab-scroll">
      <table className="lab-table">
        <thead>
          <tr>
            <th>Variant</th>
            <th>Matches</th>
            <th>Home W / D / Away W</th>
            {metrics.map((id) => (
              <th key={id}>
                {defs.find((d) => d.id === id)?.label ?? id}{" "}
                <button className="link small" onClick={() => setMetrics(metrics.filter((m) => m !== id))} aria-label="Remove column">
                  ×
                </button>
              </th>
            ))}
            <th>
              <select value={add} onChange={(e) => (e.target.value && setMetrics([...metrics, e.target.value]), setAdd(""))}>
                <option value="">+ column</option>
                {defs
                  .filter((d) => !metrics.includes(d.id))
                  .map((d) => (
                    <option key={d.id} value={d.id}>
                      {d.label}
                    </option>
                  ))}
              </select>
            </th>
          </tr>
        </thead>
        <tbody>
          {summary.map((g) => (
            <tr key={g.group}>
              <td>{g.label}</td>
              <td>{g.matches}</td>
              <td>
                {g.results[0]} / {g.results[1]} / {g.results[2]}
              </td>
              {metrics.map((id) => {
                const m = g.metrics.find((x) => x.id === id);
                const d = defs.find((x) => x.id === id);
                return (
                  <td key={id} className={m?.verdict ? `v-${m.verdict}` : ""} title={m?.band ? `Real football: ${m.band[0]} to ${m.band[1]}` : undefined}>
                    {pm(m?.match, d?.dp ?? 2)}
                  </td>
                );
              })}
              <td />
            </tr>
          ))}
        </tbody>
      </table>
      {summary[0] && (
        <p className="muted small">
          Most common scores: {summary[0].scores.slice(0, 8).map(([s, n]) => `${s[0]}–${s[1]} (${n})`).join(", ")}
        </p>
      )}
    </div>
  );
}

function GatesTable({ gates, groupName }: { gates: [number, Gate[]][]; groupName: (g: number) => string }) {
  return (
    <div className="lab-scroll">
      {gates.map(([g, list]) => (
        <div key={g}>
          <h4>
            {groupName(g)}: {list.filter((x) => x.verdict === "in").length} of {list.length} in band
          </h4>
          <table className="lab-table">
            <thead>
              <tr>
                <th>Metric</th>
                <th>Lab</th>
                <th>Real football</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {list.map((x) => (
                <tr key={x.id} className={`v-${x.verdict}`}>
                  <td>{x.label}</td>
                  <td>{pm(x.stat)}</td>
                  <td>
                    {x.band[0]} to {x.band[1]}
                  </td>
                  <td>{x.verdict === "in" ? "in band" : `${x.verdict}${x.clear_miss ? " (clear miss)" : ""}`}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      ))}
    </div>
  );
}

function DiffTable({ diffs, defs, index, names }: { diffs: Difference[]; defs: LabCatalogue["metrics"]; index: Map<string, number>; names: [string, string] }) {
  const [onlyReal, setOnlyReal] = useState(true);
  const list = diffs.filter((d) => !onlyReal || d.real);
  return (
    <div className="lab-scroll">
      <label className="lab-check small">
        <input type="checkbox" checked={onlyReal} onChange={(e) => setOnlyReal(e.target.checked)} /> Only differences that are probably real (more than twice their error)
      </label>
      <table className="lab-table">
        <thead>
          <tr>
            <th>Metric</th>
            <th>{names[0]}</th>
            <th>{names[1]}</th>
            <th>Difference</th>
            <th>Pairs</th>
          </tr>
        </thead>
        <tbody>
          {list.map((d) => {
            const def = defs[index.get(d.id) ?? 0];
            return (
              <tr key={d.id} className={d.real ? "real" : "muted"}>
                <td title={def.doc}>{def.label}</td>
                <td>{pm(d.a, def.dp)}</td>
                <td>{pm(d.b, def.dp)}</td>
                <td>
                  <strong>
                    {d.diff.mean > 0 ? "+" : ""}
                    {d.diff.mean.toFixed(def.dp)}
                  </strong>{" "}
                  ± {d.diff.se.toFixed(def.dp)}
                </td>
                <td>{d.pairs}</td>
              </tr>
            );
          })}
        </tbody>
      </table>
      {list.length === 0 && <p className="muted small">Nothing differs by more than chance yet. More matches narrow the error.</p>}
    </div>
  );
}

function CurveChart({ curve, def, width }: { curve: Curve; def: LabCatalogue["metrics"][number]; width: number }) {
  const h = 260;
  const pad = 42;
  const pts = curve.points;
  if (pts.length === 0) return <p className="muted">No points yet.</p>;
  const xs = pts.map((p) => p.x);
  const lo = Math.min(...pts.map((p) => p.stat.mean - 2 * p.stat.se));
  const hi = Math.max(...pts.map((p) => p.stat.mean + 2 * p.stat.se));
  const x0 = Math.min(...xs),
    x1 = Math.max(...xs);
  const X = (x: number) => pad + ((x - x0) / (x1 - x0 || 1)) * (width - pad * 1.5);
  const Y = (y: number) => h - pad + 10 - ((y - lo) / (hi - lo || 1)) * (h - pad * 1.5);
  return (
    <div>
      <svg width={width} height={h} className="lab-chart">
        {def.band && (
          <rect x={pad} width={width - pad * 1.5} y={Y(Math.min(hi, def.band[1]))} height={Math.max(0, Y(Math.max(lo, def.band[0])) - Y(Math.min(hi, def.band[1])))} className="lab-chart-band" />
        )}
        <path d={pts.map((p, i) => `${i ? "L" : "M"}${X(p.x)},${Y(p.stat.mean)}`).join(" ")} className="lab-chart-line" />
        {pts.map((p) => (
          <g key={p.group}>
            <line x1={X(p.x)} x2={X(p.x)} y1={Y(p.stat.mean - 1.96 * p.stat.se)} y2={Y(p.stat.mean + 1.96 * p.stat.se)} className="lab-chart-err" />
            <circle cx={X(p.x)} cy={Y(p.stat.mean)} r={3.5} className="lab-chart-dot">
              <title>
                {p.label}: {p.stat.mean.toFixed(3)} ± {p.stat.se.toFixed(3)} ({p.stat.n} matches)
              </title>
            </circle>
            <text x={X(p.x)} y={h - 8} textAnchor="middle" className="lab-chart-tick">
              {p.x}
            </text>
          </g>
        ))}
        {curve.ceiling !== null && <line x1={X(curve.ceiling)} x2={X(curve.ceiling)} y1={10} y2={h - pad + 10} className="lab-chart-ceiling" />}
        <text x={6} y={Y(hi) + 4} className="lab-chart-tick">
          {hi.toFixed(def.dp)}
        </text>
        <text x={6} y={Y(lo)} className="lab-chart-tick">
          {lo.toFixed(def.dp)}
        </text>
      </svg>
      <p className="small">
        {def.label} is <strong>{curve.trend}</strong> over the sweep
        {curve.best !== null && <>; the highest value comes at {curve.best}</>}
        {curve.ceiling !== null ? <>; past {curve.ceiling} raising it no longer pays (the dashed line)</> : ""}. Bars are 95% intervals; the shaded band is real football.
      </p>
    </div>
  );
}

function ImpactTable({ impacts, def }: { impacts: Impact[]; def: LabCatalogue["metrics"][number] }) {
  const top = Math.max(1e-9, ...impacts.map((i) => Math.abs(i.diff.mean)));
  return (
    <div className="lab-scroll">
      <p className="small">Effect on {def.label.toLowerCase()} of each change against the unchanged set-up, on the same seeds. Biggest first.</p>
      <table className="lab-table">
        <tbody>
          {impacts.map((i) => (
            <tr key={i.group} className={i.real ? "real" : "muted"}>
              <td>{i.label}</td>
              <td style={{ width: 260 }}>
                <span className={`lab-bar ${i.diff.mean >= 0 ? "up" : "down"}`} style={{ width: `${(Math.abs(i.diff.mean) / top) * 100}%` }} />
              </td>
              <td>
                {i.diff.mean > 0 ? "+" : ""}
                {i.diff.mean.toFixed(def.dp + 1)} ± {i.diff.se.toFixed(def.dp + 1)}
              </td>
              <td className="small">{i.real ? "probably real" : "could be chance"}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

function Histogram({ hist, def, width }: { hist: { lo: number; width: number; counts: number[] }; def: LabCatalogue["metrics"][number]; width: number }) {
  const h = 180;
  const max = Math.max(1, ...hist.counts);
  const bw = (width - 40) / hist.counts.length;
  return (
    <svg width={width} height={h + 24} className="lab-chart">
      {hist.counts.map((c, i) => (
        <rect key={i} x={30 + i * bw} y={h - (c / max) * (h - 10)} width={Math.max(1, bw - 2)} height={(c / max) * (h - 10)} className="lab-chart-bar">
          <title>
            {(hist.lo + i * hist.width).toFixed(def.dp)} to {(hist.lo + (i + 1) * hist.width).toFixed(def.dp)}: {c}
          </title>
        </rect>
      ))}
      <text x={30} y={h + 16} className="lab-chart-tick">
        {hist.lo.toFixed(def.dp)}
      </text>
      <text x={width - 10} y={h + 16} textAnchor="end" className="lab-chart-tick">
        {(hist.lo + hist.counts.length * hist.width).toFixed(def.dp)}
      </text>
    </svg>
  );
}
