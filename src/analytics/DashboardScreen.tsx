import { useEffect, useRef, useState } from "react";
import Picker from "../statlab/Picker";
import { anApi } from "./api";
import { AnalystBadge, AskBox, PanelCard } from "./AnalyticsScreen";
import type { Dashboard } from "./types";
import "../statlab/statlab.css";
import "./analytics.css";

const NEEDS_PLAYER = new Set(["form_drop", "no_goals", "workload"]);
const DEFAULT_N: Record<string, number> = { form_drop: 3, no_goals: 5, workload: 300, losing_run: 3, xg_under: 1, conceding_early: 2 };

/**
 * The Analytics dashboard: Ask the analyst, the latest match, panels pinned
 * from any screen, and alerts that post to the inbox.
 */
export default function DashboardScreen({ refresh, onPlayer, ask, onOpen }: { refresh: number; onPlayer: (id: number) => void; ask?: string; onOpen: (section: string, tab: string, args: Record<string, unknown>) => void }) {
  const [d, setD] = useState<Dashboard | null>(null);
  const [kind, setKind] = useState("form_drop");
  const [player, setPlayer] = useState("");
  const [n, setN] = useState(3);
  const [err, setErr] = useState("");
  const [loadErr, setLoadErr] = useState("");
  const seqRef = useRef(0);
  const load = () => {
    const seq = ++seqRef.current;
    return anApi
      .dashboard()
      .then((res) => {
        if (seq !== seqRef.current) return;
        setD(res);
        setLoadErr("");
      })
      .catch((e) => {
        if (seq !== seqRef.current) return;
        setLoadErr(String(e));
      });
  };
  useEffect(() => {
    load();
    return () => {
      seqRef.current += 1;
    };
  }, [refresh]);
  if (loadErr && !d) return <p className="error">{loadErr}</p>;
  if (!d) return <p className="muted">Loading…</p>;
  const runMutation = (p: Promise<unknown>) =>
    p
      .then(() => {
        setErr("");
        return load();
      })
      .catch((e) => setErr(String(e)));
  const add = () => runMutation(anApi.addAlert(kind, NEEDS_PLAYER.has(kind) ? Number(player) || null : null, n));
  return (
    <div className="an">
      <div className="an-top">
        <h2 className="an-h">Analytics dashboard</h2>
        <AnalystBadge a={d.analyst} />
      </div>
      {loadErr && <p className="error small">{loadErr}</p>}
      <AskBox initial={ask} onPlayer={onPlayer} onOpen={onOpen} />
      <div className="an-grid">
        {d.summary.map((p) => (
          <PanelCard key={`s-${p.key}`} p={{ ...p, size: p.key === "tiles" ? "xl" : "xl" }} onPlayer={onPlayer} />
        ))}
      </div>

      <section className="an-panel size-xl">
        <header className="an-panel-head">
          <div>
            <h3>Alerts</h3>
            <p className="muted small an-sub">Watches checked after every match. When one triggers, the analysts send you an inbox message.</p>
          </div>
        </header>
        <div className="an-alert-form">
          <select className="sf-select" value={kind} onChange={(e) => (setKind(e.target.value), setN(DEFAULT_N[e.target.value] ?? 3))}>
            {d.kinds.map((k) => (
              <option key={k.value} value={k.value}>
                {k.label}
              </option>
            ))}
          </select>
          {NEEDS_PLAYER.has(kind) && <Picker items={d.players.map((p) => ({ value: p.value, label: p.label, detail: p.detail ?? undefined }))} value={player} onChange={setPlayer} placeholder="Pick a player" wide label="Player" />}
          <label className="an-n">
            N <input type="number" className="sf-select" value={n} step={kind === "xg_under" ? 0.1 : 1} min={0} onChange={(e) => setN(Number(e.target.value))} />
          </label>
          <button onClick={add}>Add alert</button>
          {err && <span className="error small">{err}</span>}
        </div>
        {d.alerts.length === 0 ? (
          <p className="muted small">No alerts yet. Try “warn me if a player's rating falls 3 matches in a row”.</p>
        ) : (
          <div className="an-alerts">
            {d.alerts.map((a) => (
              <div key={a.id} className={`an-alert ${a.on ? "on" : ""}`}>
                <span className="an-alert-dot" aria-label={a.on ? "Triggered" : "Quiet"}>
                  {a.on ? "⚠" : "●"}
                </span>
                <span>
                  <strong>{a.text}</strong>
                  <span className="muted small"> — {a.on ? "triggered: " : ""}{a.status}</span>
                </span>
                <button className="link muted" onClick={() => runMutation(anApi.removeAlert(a.id))}>
                  Remove
                </button>
              </div>
            ))}
          </div>
        )}
      </section>

      <h3 className="an-h3">Pinned panels</h3>
      {d.pins.length === 0 ? (
        <p className="muted small">Nothing pinned yet. Press 📌 on any panel in Analytics to keep it here; pinned panels update after every match.</p>
      ) : (
        <div className="an-grid">
          {d.pins.map(([pin, p], i) => (
            <PanelCard
              key={pin.id}
              p={p}
              onPlayer={onPlayer}
              extra={
                <>
                  <button className="an-icon" disabled={i === 0} data-tip="Move up" onClick={() => runMutation(anApi.movePin(pin.id, true))}>
                    ↑
                  </button>
                  <button className="an-icon" disabled={i === d.pins.length - 1} data-tip="Move down" onClick={() => runMutation(anApi.movePin(pin.id, false))}>
                    ↓
                  </button>
                  <button className="an-icon" data-tip="Open where it came from" onClick={() => onOpen(pin.section, pin.tab, (pin.args as Record<string, unknown>) ?? {})}>
                    ↗
                  </button>
                  <button className="an-icon" data-tip="Unpin" onClick={() => runMutation(anApi.unpin(pin.id))}>
                    ✕
                  </button>
                </>
              }
            />
          ))}
        </div>
      )}
    </div>
  );
}
