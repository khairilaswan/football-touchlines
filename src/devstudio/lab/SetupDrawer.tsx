// The match itself and the engine under it: pitch, weather, referee and seed;
// the lab's own copy of every engine number (the game is untouched until you
// apply); switches that turn whole systems off; and which moments the lab
// bookmarks, pauses on or treats as impossible.
import { useMemo, useState } from "react";
import { fmt } from "../api";
import type { Knob } from "../types";
import { labApi, LabUpdate } from "./labApi";
import { clubVenueFromVisuals, type LabSceneSettings } from "./labScene";
import type { LabCatalogue, LabConditions, LabView, MetricRule, Rules, Scope, Weather } from "./labTypes";
import SceneBar from "./SceneBar";

type Tab = "match" | "numbers" | "switches" | "moments";

const WEATHER: [Weather, string][] = [
  ["clear", "Clear"],
  ["overcast", "Overcast"],
  ["rain", "Rain"],
  ["wind", "Wind"],
  ["hot", "Hot"],
  ["snow", "Snow"],
];

function Range({ label, min, max, step = 1, value, onDone, fmt: f, title }: { label: string; min: number; max: number; step?: number; value: number; onDone: (v: number) => void; fmt?: (v: number) => string; title?: string }) {
  const [v, setV] = useState(value);
  const [was, setWas] = useState(value);
  if (was !== value) {
    setWas(value);
    setV(value);
  }
  const done = () => v !== value && onDone(v);
  return (
    <label className="lab-slider" title={title}>
      <span>{label}</span>
      <input type="range" min={min} max={max} step={step} value={v} onChange={(e) => setV(Number(e.target.value))} onMouseUp={done} onKeyUp={done} onTouchEnd={done} />
      <span className="lab-slider-value">{f ? f(v) : v}</span>
    </label>
  );
}

export default function SetupDrawer({
  lab,
  cat,
  knobs,
  onView,
  onError,
  scene,
  onScene,
  today,
}: {
  lab: LabView;
  cat: LabCatalogue;
  knobs: Knob[];
  onView: (v: LabView) => void;
  onError: (e: string | null) => void;
  scene?: LabSceneSettings;
  onScene?: (s: LabSceneSettings) => void;
  today?: string;
}) {
  const [tab, setTab] = useState<Tab>("match");
  const run = (u: LabUpdate) =>
    labApi
      .update(u)
      .then((v) => (onView(v), onError(null)))
      .catch((e) => onError(String(e)));
  const c = lab.setup.conditions;
  const setC = (patch: Partial<LabConditions>) => run({ conditions: { ...c, ...patch } });
  const ref = c.referee;
  return (
    <div className="lab-drawer ds-card">
      <div className="ds-segment">
        {(
          [
            ["match", "Pitch, venue, weather and referee"],
            ["numbers", `Engine numbers${lab.differs_from_game ? ` (${lab.differs_from_game} differ from the game)` : ""}`],
            ["switches", `Switches${lab.setup.switches.length ? ` (${lab.setup.switches.length} off)` : ""}`],
            ["moments", "Moments and detector"],
          ] as [Tab, string][]
        ).map(([k, l]) => (
          <button key={k} className={tab === k ? "active" : ""} onClick={() => setTab(k)}>
            {l}
          </button>
        ))}
      </div>

      {tab === "match" && (
        <>
          {scene && onScene && (
            <div className="lab-scene-drawer-section">
              <h4>Venue, kick-off time & crowd</h4>
              <SceneBar
                scene={scene}
                onChange={onScene}
                compact={false}
                today={today}
                clubVenue={clubVenueFromVisuals(lab.stadium, lab.visuals)}
              />
            </div>
          )}
          <div className="lab-grid2">
            <div>
              <h4>Pitch</h4>
              <Range label="Length" min={90} max={120} value={c.pitch_length} onDone={(v) => setC({ pitch_length: v })} fmt={(v) => `${v} m`} />
              <Range label="Width" min={45} max={90} value={c.pitch_width} onDone={(v) => setC({ pitch_width: v })} fmt={(v) => `${v} m`} />
              <Range label="Condition" min={0} max={100} value={c.pitch} onDone={(v) => setC({ pitch: v })} title="0 is a bog or frozen, 75 a normal good pitch, 100 perfect" />
              <h4>Weather</h4>
              <div className="lab-row wrap">
                <select value={c.weather} onChange={(e) => setC({ weather: e.target.value as Weather })}>
                  {WEATHER.map(([w, l]) => (
                    <option key={w} value={w}>
                      {l}
                    </option>
                  ))}
                </select>
              </div>
              <Range label="Temperature" min={-20} max={45} value={c.temperature} onDone={(v) => setC({ temperature: v })} fmt={(v) => `${v} °C`} />
              <h4>The match</h4>
              <div className="lab-row wrap">
                <label className="lab-check">
                  <input type="checkbox" checked={c.home_advantage} onChange={(e) => setC({ home_advantage: e.target.checked })} /> Home advantage
                </label>
                <label className="lab-check" title="Draws go to extra time and penalties">
                  <input type="checkbox" checked={c.knockout} onChange={(e) => setC({ knockout: e.target.checked })} /> Knockout
                </label>
                {c.knockout && (
                  <label className="lab-inline" title="Goals carried from a first leg">
                    First leg
                    <input type="number" min={0} max={20} value={c.aggregate[0]} onChange={(e) => setC({ aggregate: [Number(e.target.value), c.aggregate[1]] })} style={{ width: 48 }} />
                    –
                    <input type="number" min={0} max={20} value={c.aggregate[1]} onChange={(e) => setC({ aggregate: [c.aggregate[0], Number(e.target.value)] })} style={{ width: 48 }} />
                  </label>
                )}
              </div>
            </div>
            <div>
              <h4>Referee</h4>
              <Range label="Strictness" min={0} max={100} value={c.referee_strictness} onDone={(v) => setC({ referee_strictness: v })} title="How readily he shows cards" />
              <Range label="Whistle" min={0} max={100} value={ref.whistle} onDone={(v) => setC({ referee: { ...ref, whistle: v } })} title="High: a fussy whistle. Low: lets contact go" />
              <Range label="Advantage" min={0} max={100} value={ref.advantage} onDone={(v) => setC({ referee: { ...ref, advantage: v } })} title="How often he lets play go on after a foul" />
              <Range label="Consistency" min={0} max={100} value={ref.consistency} onDone={(v) => setC({ referee: { ...ref, consistency: v } })} title="Low: cards are a lottery" />
              <Range label="Accuracy" min={0} max={100} value={ref.accuracy} onDone={(v) => setC({ referee: { ...ref, accuracy: v } })} title="How often he gets penalty calls right" />
              <Range label="Home bias" min={0} max={100} value={ref.home_bias} onDone={(v) => setC({ referee: { ...ref, home_bias: v } })} title="Above 50 the home crowd gets to him; below 50 he leans the other way" />
              <div className="lab-row wrap">
                <button className="link small" onClick={() => setC({ referee: { whistle: 50, advantage: 50, consistency: 50, accuracy: 50, home_bias: 50 }, referee_strictness: 50 })}>
                  Neutral referee
                </button>
                <button className="link small" onClick={() => setC({ pitch_length: 105, pitch_width: 68, pitch: 75, weather: "clear", temperature: 15 })}>
                  Standard pitch and weather
                </button>
              </div>
              <h4>Seed</h4>
              <p className="muted small">
                Watch and Runs pick the seed for each match (so every match can be replayed). The seed here is kept with saved settings: {c.seed}.
              </p>
            </div>
          </div>
        </>
      )}

      {tab === "numbers" && <NumbersTab lab={lab} knobs={knobs} run={run} />}

      {tab === "switches" && (
        <div>
          <p className="muted small">Each switch turns a whole system off by setting its numbers, in the lab only. Run an A/B test with a switch to see what that system does.</p>
          {cat.switches.map((s) => {
            const off = lab.setup.switches.includes(s.id);
            return (
              <label key={s.id} className="lab-switch">
                <input type="checkbox" checked={!off} onChange={() => run({ switches: off ? lab.setup.switches.filter((x) => x !== s.id) : [...lab.setup.switches, s.id] })} />
                <span>
                  <strong>{s.label}</strong> {off && <span className="ds-changed-text small">off</span>}
                  <br />
                  <span className="muted small">
                    {s.doc} ({s.knobs.map(([k, v]) => `${k} = ${v}`).join(", ")})
                  </span>
                </span>
              </label>
            );
          })}
        </div>
      )}

      {tab === "moments" && <MomentsTab lab={lab} cat={cat} run={run} />}
    </div>
  );
}

function NumbersTab({ lab, knobs, run }: { lab: LabView; knobs: Knob[]; run: (u: LabUpdate) => void }) {
  const [q, setQ] = useState("");
  const [only, setOnly] = useState<"match" | "changed" | "all">("match");
  const values = lab.setup.knobs.values;
  const rows = useMemo(() => {
    const t = q.trim().toLowerCase();
    return knobs.filter((k) => {
      const v = values[k.key] ?? k.default;
      if (only === "match" && !k.affects_match) return false;
      if (only === "changed" && v === k.value) return false;
      return !t || k.label.toLowerCase().includes(t) || k.key.toLowerCase().includes(t) || k.section.toLowerCase().includes(t);
    });
  }, [knobs, q, only, values]);
  return (
    <div>
      <div className="lab-row wrap">
        <input placeholder="Find a number" value={q} onChange={(e) => setQ(e.target.value)} style={{ width: 220 }} />
        <select value={only} onChange={(e) => setOnly(e.target.value as typeof only)}>
          <option value="match">Numbers the match plays by</option>
          <option value="changed">Only what differs from the game</option>
          <option value="all">Every number</option>
        </select>
        <span className="ds-status-fill" />
        <button className="secondary small" onClick={() => run({ knobs_from: "game" })}>
          Start from the game's numbers
        </button>
        <button className="secondary small" onClick={() => run({ knobs_from: "defaults" })}>
          Start from the defaults
        </button>
      </div>
      <p className="muted small">
        These are the lab's own copy. The game keeps its numbers until you apply them from the Library. Showing {Math.min(rows.length, 300)} of {rows.length}.
      </p>
      <div className="lab-scroll tall">
        <table className="lab-table">
          <thead>
            <tr>
              <th>Number</th>
              <th>Lab</th>
              <th>Game</th>
              <th>Default</th>
              <th />
            </tr>
          </thead>
          <tbody>
            {rows.slice(0, 300).map((k) => (
              <KnobRow key={k.key} k={k} value={values[k.key] ?? k.default} run={run} />
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}

function KnobRow({ k, value, run }: { k: Knob; value: number; run: (u: LabUpdate) => void }) {
  const [text, setText] = useState(String(value));
  const [was, setWas] = useState(value);
  if (was !== value) {
    setWas(value);
    setText(String(value));
  }
  const commit = () => {
    const v = Number(text);
    if (!Number.isFinite(v) || v === value) return setText(String(value));
    run({ knob: { [k.key]: Math.max(k.min, Math.min(k.max, v)) } });
  };
  return (
    <tr className={value !== k.value ? "ds-changed" : ""}>
      <td title={`${k.key}\n${k.doc}`}>
        <span className="muted small">{k.section}</span> {k.label}
      </td>
      <td>
        <input value={text} onChange={(e) => setText(e.target.value)} onBlur={commit} onKeyDown={(e) => e.key === "Enter" && commit()} style={{ width: 90 }} />
      </td>
      <td className={value !== k.value ? "" : "muted"}>{fmt(k.value, k.num)}</td>
      <td className="muted">{fmt(k.default, k.num)}</td>
      <td>
        {value !== k.default && (
          <button className="link small" onClick={() => run({ knob: { [k.key]: null } })}>
            Default
          </button>
        )}
        {value !== k.value && (
          <button className="link small" onClick={() => run({ knob: { [k.key]: k.value } })}>
            Game's
          </button>
        )}
      </td>
    </tr>
  );
}

function MomentsTab({ lab, cat, run }: { lab: LabView; cat: LabCatalogue; run: (u: LabUpdate) => void }) {
  const rules = lab.rules;
  const isOn = (id: string) => {
    const d = cat.rules.find((r) => r.id === id);
    if (rules.off.includes(id)) return false;
    if (rules.on.includes(id)) return true;
    return d?.default_on ?? false;
  };
  const setRules = (r: Rules) => run({ rules: r });
  const toggle = (id: string, on: boolean) => {
    const d = cat.rules.find((r) => r.id === id);
    const dflt = d?.default_on ?? false;
    setRules({
      ...rules,
      on: on && !dflt ? [...rules.on.filter((x) => x !== id), id] : rules.on.filter((x) => x !== id),
      off: !on && dflt ? [...rules.off.filter((x) => x !== id), id] : rules.off.filter((x) => x !== id),
    });
  };
  const pause = (id: string, p: boolean) => setRules({ ...rules, pause_on: p ? [...rules.pause_on.filter((x) => x !== id), id] : rules.pause_on.filter((x) => x !== id) });
  const [alert, setAlert] = useState<MetricRule>({ id: "", label: "", metric: cat.metrics[0]?.id ?? "goals", scope: "match", above: true, value: 4, after_minute: 0 });
  const groups: [string, (d: LabCatalogue["rules"][number]) => boolean][] = [
    ["Impossible-event detector", (d) => d.detector],
    ["Odd moments", (d) => !d.detector && d.severity === "odd"],
    ["Bookmarks", (d) => !d.detector && d.severity === "info"],
  ];
  return (
    <div>
      <p className="muted small">On rules leave a bookmark; ticking Pause stops a watched match there. The detector looks for things that cannot happen in football and should never fire.</p>
      <div className="lab-grid3">
        {groups.map(([title, f]) => (
          <div key={title}>
            <h4>{title}</h4>
            {cat.rules.filter(f).map((d) => (
              <div key={d.id} className={`lab-rule sev-${d.severity}`} title={d.doc}>
                <label className="lab-check">
                  <input type="checkbox" checked={isOn(d.id)} onChange={(e) => toggle(d.id, e.target.checked)} /> {d.label}
                </label>
                <label className="lab-check small muted">
                  <input type="checkbox" checked={rules.pause_on.includes(d.id)} onChange={(e) => pause(d.id, e.target.checked)} /> pause
                </label>
              </div>
            ))}
          </div>
        ))}
      </div>
      <h4>Alerts on numbers</h4>
      {rules.metric_rules.map((m, i) => (
        <div key={i} className="lab-row">
          <span>
            {m.label || `${cat.metrics.find((d) => d.id === m.metric)?.label ?? m.metric} ${m.above ? "above" : "below"} ${m.value}${m.after_minute ? ` after ${m.after_minute}'` : ""}`}
          </span>
          <button className="link small" onClick={() => setRules({ ...rules, metric_rules: rules.metric_rules.filter((_, j) => j !== i) })}>
            Remove
          </button>
        </div>
      ))}
      <div className="lab-row wrap">
        <select value={alert.metric} onChange={(e) => setAlert({ ...alert, metric: e.target.value })}>
          {cat.metrics.map((d) => (
            <option key={d.id} value={d.id}>
              {d.label}
            </option>
          ))}
        </select>
        <select value={alert.scope} onChange={(e) => setAlert({ ...alert, scope: e.target.value as Scope })}>
          <option value="match">match</option>
          <option value="home">home</option>
          <option value="away">away</option>
          <option value="diff">home − away</option>
        </select>
        <select value={alert.above ? "above" : "below"} onChange={(e) => setAlert({ ...alert, above: e.target.value === "above" })}>
          <option value="above">goes above</option>
          <option value="below">is below</option>
        </select>
        <input type="number" step="any" value={alert.value} onChange={(e) => setAlert({ ...alert, value: Number(e.target.value) })} style={{ width: 80 }} />
        <label className="lab-inline">
          after minute
          <input type="number" min={0} max={120} value={alert.after_minute} onChange={(e) => setAlert({ ...alert, after_minute: Number(e.target.value) })} style={{ width: 56 }} />
        </label>
        <button
          className="secondary small"
          onClick={() => {
            const id = `alert_${Date.now().toString(36)}`;
            const what = cat.metrics.find((d) => d.id === alert.metric)?.label ?? alert.metric;
            const label = `${what}${alert.scope === "match" ? "" : ` (${alert.scope})`} ${alert.above ? "above" : "below"} ${alert.value}${alert.after_minute ? ` after ${alert.after_minute}'` : ""}`;
            setRules({ ...rules, metric_rules: [...rules.metric_rules, { ...alert, id, label }], pause_on: [...rules.pause_on, id] });
          }}
        >
          Add alert (pauses)
        </button>
      </div>
    </div>
  );
}
