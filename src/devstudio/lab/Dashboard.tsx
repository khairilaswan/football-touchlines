// The lab's live statistics dashboard: metric tiles coloured against
// real-football bands, formulas of your own, sparklines over the match,
// and layouts you can switch between, save and share in a settings file.
import { useMemo, useState } from "react";
import { fmtMetric, scoped } from "./labApi";
import type { MetricDef, Scope, Values } from "./labTypes";

export type Widget =
  | { kind: "metric"; metric: string; scope: Scope }
  | { kind: "formula"; label: string; expr: string; dp: number; unit: string }
  | { kind: "spark"; metric: string; scope: Scope };

export interface DashLayout {
  name: string;
  widgets: Widget[];
}

export interface DashConfig {
  current: string;
  layouts: DashLayout[];
}

const banded = (defs: MetricDef[]): Widget[] => defs.filter((d) => d.band).map((d) => ({ kind: "metric", metric: d.id, scope: "match" }));
const pick = (ids: string[], scope: Scope = "match"): Widget[] => ids.map((metric) => ({ kind: "metric", metric, scope }));

export function builtinLayouts(defs: MetricDef[]): DashLayout[] {
  return [
    { name: "Realism gates", widgets: banded(defs) },
    {
      name: "Attack",
      widgets: [
        ...pick(["goals", "xg", "shots", "on_target", "big_chances", "shots_in_box"], "home"),
        ...pick(["goals", "xg", "shots", "on_target", "big_chances", "shots_in_box"], "away"),
        { kind: "formula", label: "Goals minus xG", expr: "goals - xg", dp: 2, unit: "n" },
        { kind: "spark", metric: "xg", scope: "diff" },
      ],
    },
    { name: "Passing", widgets: pick(["passes", "pass_pct", "long_share", "pct_own_third", "progressive", "crosses", "ppda", "field_tilt"]) },
    { name: "Defending", widgets: pick(["line_height", "block_length", "block_width", "swarm", "st_own_third", "tackles", "interceptions", "fouls"]) },
    { name: "Physical", widgets: pick(["distance", "high_speed", "sprinting", "restart_still", "ball_in_play", "gk_beyond25"]) },
  ].map((l) => ({ ...l, widgets: l.widgets.filter((w) => w.kind !== "metric" || defs.some((d) => d.id === w.metric)) as Widget[] }));
}

export function defaultDash(defs: MetricDef[]): DashConfig {
  try {
    const raw = localStorage.getItem("fsw.lab.dashboard");
    if (raw) {
      const c = JSON.parse(raw) as DashConfig;
      if (Array.isArray(c.layouts) && c.layouts.length) return c;
    }
  } catch {
    /* ignore */
  }
  return { current: "Realism gates", layouts: builtinLayouts(defs) };
}

export function saveDash(c: DashConfig) {
  try {
    localStorage.setItem("fsw.lab.dashboard", JSON.stringify(c));
  } catch {
    /* ignore */
  }
}

// ------------------------------------------------------------ formulas

type Tok = { t: "num"; v: number } | { t: "id"; v: string } | { t: "op"; v: string };

function lex(s: string): Tok[] {
  const out: Tok[] = [];
  let i = 0;
  while (i < s.length) {
    const c = s[i];
    if (/\s/.test(c)) {
      i++;
    } else if (/[0-9.]/.test(c)) {
      let j = i;
      while (j < s.length && /[0-9.]/.test(s[j])) j++;
      out.push({ t: "num", v: Number(s.slice(i, j)) });
      i = j;
    } else if (/[a-z_]/i.test(c)) {
      let j = i;
      while (j < s.length && /[a-z0-9_.]/i.test(s[j])) j++;
      out.push({ t: "id", v: s.slice(i, j) });
      i = j;
    } else if ("+-*/(),^".includes(c)) {
      out.push({ t: "op", v: c });
      i++;
    } else {
      throw new Error(`Unexpected "${c}"`);
    }
  }
  return out;
}

/** Evaluates a formula over metric values: ids like `shots`, `shots.home`, `pass_pct.diff`; + - * / ^ ( ); abs, min, max, sqrt. */
export function evaluate(expr: string, get: (id: string, scope: string) => number): number {
  const toks = lex(expr);
  let p = 0;
  const peek = () => toks[p];
  const eat = (v?: string) => {
    const t = toks[p++];
    if (!t || (v !== undefined && !(t.t === "op" && t.v === v))) throw new Error(v ? `Expected "${v}"` : "Unexpected end");
    return t;
  };
  const primary = (): number => {
    const t = eat();
    if (t.t === "num") return t.v;
    if (t.t === "op" && t.v === "(") {
      const v = sum();
      eat(")");
      return v;
    }
    if (t.t === "op" && t.v === "-") return -primary();
    if (t.t === "id") {
      const fn = t.v.toLowerCase();
      if (["abs", "min", "max", "sqrt"].includes(fn) && peek()?.t === "op" && peek()?.v === "(") {
        eat("(");
        const args = [sum()];
        while (peek()?.t === "op" && peek()?.v === ",") {
          eat(",");
          args.push(sum());
        }
        eat(")");
        if (fn === "abs") return Math.abs(args[0]);
        if (fn === "sqrt") return Math.sqrt(args[0]);
        if (fn === "min") return Math.min(...args);
        return Math.max(...args);
      }
      const [id, scope] = t.v.split(".");
      return get(id, scope ?? "match");
    }
    throw new Error("Unexpected token");
  };
  const power = (): number => {
    const b = primary();
    if (peek()?.t === "op" && peek()?.v === "^") {
      eat("^");
      return Math.pow(b, power());
    }
    return b;
  };
  const product = (): number => {
    let v = power();
    while (peek()?.t === "op" && (peek()!.v === "*" || peek()!.v === "/")) {
      const op = eat().v;
      const r = power();
      v = op === "*" ? v * r : r === 0 ? NaN : v / r;
    }
    return v;
  };
  const sum = (): number => {
    let v = product();
    while (peek()?.t === "op" && (peek()!.v === "+" || peek()!.v === "-")) {
      const op = eat().v;
      const r = product();
      v = op === "+" ? v + r : v - r;
    }
    return v;
  };
  const v = sum();
  if (p < toks.length) throw new Error("Unexpected text at the end");
  return v;
}

// ------------------------------------------------------------ the dashboard

function Spark({ points }: { points: number[] }) {
  if (points.length < 2) return <svg className="lab-spark" viewBox="0 0 100 28" />;
  const lo = Math.min(...points);
  const hi = Math.max(...points);
  const span = hi - lo || 1;
  const d = points.map((v, i) => `${i === 0 ? "M" : "L"}${((i / (points.length - 1)) * 100).toFixed(1)},${(26 - ((v - lo) / span) * 24).toFixed(1)}`).join(" ");
  return (
    <svg className="lab-spark" viewBox="0 0 100 28" preserveAspectRatio="none">
      <path d={d} fill="none" stroke="currentColor" strokeWidth="1.6" vectorEffect="non-scaling-stroke" />
    </svg>
  );
}

const SCOPE_LABEL: Record<Scope, string> = { match: "Match", home: "Home", away: "Away", diff: "Home − away" };

export default function Dashboard({
  defs,
  values,
  history,
  config,
  onConfig,
  bands,
  names,
}: {
  defs: MetricDef[];
  values: Values | undefined;
  /** Values over the match (or the run), oldest first. */
  history: Values[];
  config: DashConfig;
  onConfig: (c: DashConfig) => void;
  /** Bands that differ from the catalogue's. */
  bands?: Record<string, [number, number]>;
  names: [string, string];
}) {
  const index = useMemo(() => new Map(defs.map((d, i) => [d.id, i])), [defs]);
  const [editing, setEditing] = useState(false);
  const [addMetric, setAddMetric] = useState(defs[0]?.id ?? "goals");
  const [addScope, setAddScope] = useState<Scope>("match");
  const [formula, setFormula] = useState({ label: "", expr: "", dp: 2 });
  const [formulaError, setFormulaError] = useState<string | null>(null);
  const layout = config.layouts.find((l) => l.name === config.current) ?? config.layouts[0];

  const get = (id: string, scope: string, v = values) => {
    const i = index.get(id);
    if (i === undefined) throw new Error(`Unknown metric "${id}"`);
    return scoped(v, i, scope, defs, index);
  };
  const setLayout = (widgets: Widget[]) => onConfig({ ...config, layouts: config.layouts.map((l) => (l.name === layout.name ? { ...l, widgets } : l)) });
  const remove = (k: number) => setLayout(layout.widgets.filter((_, i) => i !== k));
  const move = (k: number, d: number) => {
    const w = [...layout.widgets];
    const j = k + d;
    if (j < 0 || j >= w.length) return;
    [w[k], w[j]] = [w[j], w[k]];
    setLayout(w);
  };

  const groups = useMemo(() => Array.from(new Set(defs.map((d) => d.group))), [defs]);
  const tile = (w: Widget, k: number) => {
    let label = "";
    let text = "–";
    let tone = "";
    let doc = "";
    let spark: number[] | null = null;
    if (w.kind === "metric" || w.kind === "spark") {
      const i = index.get(w.metric);
      const d = i === undefined ? undefined : defs[i];
      if (!d) return null;
      label = `${d.label}${w.scope === "match" ? "" : ` · ${w.scope === "home" ? names[0] : w.scope === "away" ? names[1] : SCOPE_LABEL[w.scope]}`}`;
      doc = d.doc;
      const v = values ? scoped(values, i!, w.scope, defs, index) : NaN;
      text = fmtMetric(v, d.unit, d.dp);
      const band = bands?.[d.id] ?? d.band;
      if (band && w.scope === "match" && Number.isFinite(v)) {
        tone = v < band[0] ? "low" : v > band[1] ? "high" : "in";
        doc += ` Real football: ${band[0]} to ${band[1]}.`;
      }
      if (w.kind === "spark") spark = history.map((h) => scoped(h, i!, w.scope, defs, index)).filter(Number.isFinite);
    } else {
      label = w.label || w.expr;
      doc = w.expr;
      try {
        const v = values ? evaluate(w.expr, (id, s) => get(id, s)) : NaN;
        text = fmtMetric(v, w.unit, w.dp);
      } catch (e) {
        text = "error";
        doc = String(e);
      }
    }
    return (
      <div key={k} className={`lab-tile ${tone} ${w.kind}`} title={doc}>
        <span className="lab-tile-label">{label}</span>
        <strong>{text}</strong>
        {spark && <Spark points={spark} />}
        {tone && <span className={`lab-band ${tone}`}>{tone === "in" ? "in band" : tone === "low" ? "low" : "high"}</span>}
        {editing && (
          <span className="lab-tile-tools">
            <button className="link small" onClick={() => move(k, -1)} aria-label="Move left">
              ‹
            </button>
            <button className="link small" onClick={() => move(k, 1)} aria-label="Move right">
              ›
            </button>
            <button className="link small" onClick={() => remove(k)} aria-label="Remove">
              ×
            </button>
          </span>
        )}
      </div>
    );
  };

  const addLayout = () => {
    let name = "My layout";
    let n = 2;
    while (config.layouts.some((l) => l.name === name)) name = `My layout ${n++}`;
    onConfig({ current: name, layouts: [...config.layouts, { name, widgets: [] }] });
    setEditing(true);
  };

  return (
    <section className="lab-dash">
      <div className="lab-dash-head">
        <div className="ds-segment">
          {config.layouts.map((l) => (
            <button key={l.name} className={l.name === layout.name ? "active" : ""} onClick={() => onConfig({ ...config, current: l.name })}>
              {l.name}
            </button>
          ))}
        </div>
        <span className="ds-status-fill" />
        <button className="secondary small" onClick={addLayout}>
          New layout
        </button>
        <button className={`small ${editing ? "" : "secondary"}`} onClick={() => setEditing(!editing)}>
          {editing ? "Done" : "Edit"}
        </button>
      </div>
      {editing && (
        <div className="lab-dash-edit">
          <label className="lab-inline">
            Name
            <input
              value={layout.name}
              onChange={(e) => {
                const name = e.target.value;
                onConfig({ current: name, layouts: config.layouts.map((l) => (l.name === layout.name ? { ...l, name } : l)) });
              }}
            />
          </label>
          <label className="lab-inline">
            Metric
            <select value={addMetric} onChange={(e) => setAddMetric(e.target.value)}>
              {groups.map((g) => (
                <optgroup key={g} label={g}>
                  {defs
                    .filter((d) => d.group === g)
                    .map((d) => (
                      <option key={d.id} value={d.id}>
                        {d.label}
                      </option>
                    ))}
                </optgroup>
              ))}
            </select>
          </label>
          <select value={addScope} onChange={(e) => setAddScope(e.target.value as Scope)}>
            {(Object.keys(SCOPE_LABEL) as Scope[]).map((s) => (
              <option key={s} value={s}>
                {SCOPE_LABEL[s]}
              </option>
            ))}
          </select>
          <button className="secondary small" onClick={() => setLayout([...layout.widgets, { kind: "metric", metric: addMetric, scope: addScope }])}>
            Add tile
          </button>
          <button className="secondary small" onClick={() => setLayout([...layout.widgets, { kind: "spark", metric: addMetric, scope: addScope }])}>
            Add sparkline
          </button>
          <span className="lab-sep" />
          <input placeholder="Label" value={formula.label} onChange={(e) => setFormula({ ...formula, label: e.target.value })} style={{ width: 120 }} />
          <input placeholder="Formula, e.g. shots.home / shots.away" value={formula.expr} onChange={(e) => setFormula({ ...formula, expr: e.target.value })} style={{ width: 260 }} />
          <button
            className="secondary small"
            onClick={() => {
              try {
                evaluate(formula.expr, () => 1);
                setFormulaError(null);
                setLayout([...layout.widgets, { kind: "formula", label: formula.label, expr: formula.expr, dp: formula.dp, unit: "n" }]);
                setFormula({ label: "", expr: "", dp: 2 });
              } catch (e) {
                setFormulaError(String(e));
              }
            }}
          >
            Add formula
          </button>
          {formulaError && <span className="error small">{formulaError}</span>}
          <span className="ds-status-fill" />
          <button
            className="link small"
            onClick={() => {
              const builtin = builtinLayouts(defs).find((l) => l.name === layout.name);
              if (builtin) setLayout(builtin.widgets);
            }}
          >
            Reset this layout
          </button>
          {config.layouts.length > 1 && (
            <button className="link small danger-text" onClick={() => onConfig({ current: config.layouts.find((l) => l.name !== layout.name)!.name, layouts: config.layouts.filter((l) => l.name !== layout.name) })}>
              Delete layout
            </button>
          )}
        </div>
      )}
      <div className="lab-tiles">{layout.widgets.length ? layout.widgets.map(tile) : <p className="muted small">This layout is empty: press Edit to add tiles.</p>}</div>
    </section>
  );
}
