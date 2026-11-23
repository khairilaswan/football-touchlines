import { useEffect, useState } from "react";
import { fmt, studioApi } from "./api";
import type { Diff, PresetInfo, Studio } from "./types";

const CURRENT = "__current__";

/** Two sets of numbers side by side: what differs. */
export default function CompareView({ studio }: { studio: Studio }) {
  const [presets, setPresets] = useState<PresetInfo[]>([]);
  const [a, setA] = useState("Game defaults");
  const [b, setB] = useState(CURRENT);
  const [rows, setRows] = useState<Diff[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    studioApi.presets().then(setPresets).catch(() => {});
  }, []);
  useEffect(() => {
    setRows(null);
    studioApi
      .compare(a === CURRENT ? null : a, b === CURRENT ? null : b)
      .then(setRows)
      .catch((e) => setError(String(e)));
  }, [a, b, studio.changed]);
  const groups = new Map(studio.groups.map((g) => [g.id, g.label]));
  const num = new Map(studio.knobs.map((k) => [k.key, k.num]));
  const pick = (v: string, set: (s: string) => void, label: string) => (
    <label className="ds-pick">
      <span className="muted small">{label}</span>
      <select value={v} onChange={(e) => set(e.target.value)}>
        <option value={CURRENT}>Numbers in use{studio.preset ? ` (${studio.preset})` : ""}</option>
        {presets.map((p) => (
          <option key={p.name} value={p.name}>
            {p.name}
          </option>
        ))}
      </select>
    </label>
  );
  const name = (v: string) => (v === CURRENT ? "In use" : v);
  return (
    <div className="ds-compare">
      <div className="ds-toolbar">
        {pick(a, setA, "Compare")}
        <button className="ds-iconbtn" onClick={() => { setA(b); setB(a); }} data-tip="Swap" aria-label="Swap">
          ⇄
        </button>
        {pick(b, setB, "with")}
        {rows && <span className="muted small ds-count">{rows.length ? `${rows.length} difference${rows.length === 1 ? "" : "s"}` : "No differences"}</span>}
      </div>
      {error && <p className="error">{error}</p>}
      {rows && rows.length > 0 && (
        <table className="ds-grid">
          <thead>
            <tr>
              <th>Number</th>
              <th>Category</th>
              <th className="num">{name(a)}</th>
              <th className="num">{name(b)}</th>
              <th className="num">Default</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((r) => (
              <tr key={r.key}>
                <td>
                  <strong>{r.label}</strong>
                  <div className="muted small">
                    <code>{r.key}</code>
                  </div>
                </td>
                <td className="small">
                  {groups.get(r.group)}
                  <div className="muted">{r.section}</div>
                </td>
                <td className="num">{fmt(r.a, num.get(r.key))}</td>
                <td className={`num ${r.b > r.a ? "ds-up" : "ds-down"}`}>{fmt(r.b, num.get(r.key))}</td>
                <td className="num muted">{fmt(r.default, num.get(r.key))}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {rows && rows.length === 0 && <div className="ds-empty">The two sets play by exactly the same numbers.</div>}
    </div>
  );
}
