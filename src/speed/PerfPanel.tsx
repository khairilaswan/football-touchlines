import { useCallback, useEffect, useMemo, useState } from "react";
import {
  fetchRustPerf,
  formatPerfReport,
  perf,
  resetAllPerf,
  type PerfSnapshot,
  type RustPerfSnapshot,
} from "./perf";
import "./perf.css";

type PerfTab = "pages" | "ipc" | "stutters" | "rust";
type IpcSort = "totalMs" | "maxMs" | "avgMs" | "count";

function msClass(ms: number | null | undefined, warn = 50, hot = 150): string {
  if (ms === null || ms === undefined) return "";
  if (ms >= hot) return "perf-hot";
  if (ms >= warn) return "perf-warn";
  return "";
}

function fmtMs(ms: number | null | undefined): string {
  if (ms === null || ms === undefined) return "—";
  if (ms >= 1000) return `${(ms / 1000).toFixed(2)}s`;
  return `${ms.toFixed(1)}ms`;
}

export default function PerfPanel() {
  const [tab, setTab] = useState<PerfTab>("pages");
  const [ipcSort, setIpcSort] = useState<IpcSort>("totalMs");
  const [snap, setSnap] = useState<PerfSnapshot>(() => perf.snapshot());
  const [rust, setRust] = useState<RustPerfSnapshot | null>(null);
  const [rustChecked, setRustChecked] = useState(false);
  const [live, setLive] = useState(false);
  const [copied, setCopied] = useState(false);

  const refresh = useCallback(async () => {
    perf.flushPageLoad();
    setSnap(perf.snapshot());
    const r = await fetchRustPerf();
    setRust(r);
    setRustChecked(true);
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  useEffect(() => {
    if (!live) return;
    const id = window.setInterval(() => {
      void refresh();
    }, 1000);
    return () => window.clearInterval(id);
  }, [live, refresh]);

  const sortedIpc = useMemo(() => {
    return [...snap.ipcStats].sort((a, b) => b[ipcSort] - a[ipcSort]);
  }, [snap.ipcStats, ipcSort]);

  const slowestPage = useMemo(() => {
    let best: { screen: string; ms: number } | null = null;
    for (const p of snap.pageLoads) {
      const ms = Math.max(p.settledMs ?? 0, p.firstPaintMs ?? 0, p.ipcTotalMs);
      if (!best || ms > best.ms) best = { screen: p.screen, ms };
    }
    return best;
  }, [snap.pageLoads]);

  const longestStall = useMemo(() => {
    let best = 0;
    for (const l of snap.longTasks) if (l.durationMs > best) best = l.durationMs;
    for (const s of snap.spanStats) if (s.maxMs > best) best = s.maxMs;
    return best;
  }, [snap.longTasks, snap.spanStats]);

  const maxLockWait = useMemo(() => {
    if (!rust) return null;
    const w = rust.stats.find((s) => s.name === "lock.with_career.wait");
    return w ? w.max_ms : 0;
  }, [rust]);

  const onCopy = async () => {
    perf.flushPageLoad();
    const latestSnap = perf.snapshot();
    const latestRust = await fetchRustPerf();
    setSnap(latestSnap);
    setRust(latestRust);
    const report = formatPerfReport(latestSnap, latestRust);
    try {
      await navigator.clipboard.writeText(report);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 2000);
    } catch {
      console.log(report);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 2000);
    }
  };

  const onReset = async () => {
    await resetAllPerf();
    await refresh();
  };

  return (
    <div className="perf-panel" data-testid="perf-panel">
      <div className="perf-kpis">
        <div className="perf-kpi">
          <span className="perf-kpi-label">IPC Calls</span>
          <strong className="perf-kpi-val">{snap.totalIpcCalls.toLocaleString()}</strong>
          <span className="perf-kpi-sub">{snap.totalSlowIpcCalls} slow (&ge;50ms) · {snap.inFlightCount} in flight</span>
        </div>
        <div className="perf-kpi">
          <span className="perf-kpi-label">Slowest Page</span>
          <strong className={`perf-kpi-val ${msClass(slowestPage?.ms, 120, 350)}`}>
            {slowestPage ? fmtMs(slowestPage.ms) : "—"}
          </strong>
          <span className="perf-kpi-sub">{slowestPage ? slowestPage.screen : "Switch pages to measure"}</span>
        </div>
        <div className="perf-kpi">
          <span className="perf-kpi-label">Longest JS Stall</span>
          <strong className={`perf-kpi-val ${msClass(longestStall, 50, 150)}`}>
            {longestStall > 0 ? fmtMs(longestStall) : "0.0ms"}
          </strong>
          <span className="perf-kpi-sub">{snap.totalLongTasks} long tasks (&gt;50ms)</span>
        </div>
        <div className="perf-kpi">
          <span className="perf-kpi-label">Max Rust Lock Wait</span>
          <strong className={`perf-kpi-val ${msClass(maxLockWait, 20, 80)}`}>
            {maxLockWait !== null ? fmtMs(maxLockWait) : "N/A"}
          </strong>
          <span className="perf-kpi-sub">{rust ? "Career mutex queue wait" : "Desktop (Tauri) only"}</span>
        </div>
      </div>

      <div className="perf-toolbar">
        <div className="perf-tabs" role="tablist" aria-label="Timing instrumentation views">
          {(
            [
              ["pages", `Page Loads (${snap.pageLoads.length})`],
              ["ipc", `IPC Commands (${snap.ipcStats.length})`],
              ["stutters", `Stutters & Spans (${snap.longTasks.length + snap.recentSpans.length})`],
              ["rust", `Rust Backend${rust ? ` (${rust.stats.length})` : ""}`],
            ] as [PerfTab, string][]
          ).map(([id, label]) => (
            <button
              key={id}
              type="button"
              role="tab"
              aria-selected={tab === id}
              className={tab === id ? "active" : ""}
              onClick={() => setTab(id)}
            >
              {label}
            </button>
          ))}
        </div>

        <div className="perf-toolbar-actions">
          <label className="perf-check">
            <input type="checkbox" checked={live} onChange={(e) => setLive(e.target.checked)} />
            Auto-refresh (1s)
          </label>
          <button type="button" className="secondary small" onClick={() => void refresh()}>
            Refresh
          </button>
          <button type="button" className="secondary small" onClick={() => void onReset()}>
            Reset
          </button>
          <button type="button" className="small" onClick={() => void onCopy()}>
            {copied ? "Copied report!" : "Copy Report"}
          </button>
        </div>
      </div>

      {tab === "pages" && (
        <div className="perf-table-wrap">
          {snap.pageLoads.length === 0 ? (
            <div className="perf-empty">No page loads recorded yet. Navigate between screens or click around to capture timings.</div>
          ) : (
            <table className="perf-table">
              <thead>
                <tr>
                  <th>Screen</th>
                  <th>Trigger</th>
                  <th className="num">First Paint</th>
                  <th className="num">Settled</th>
                  <th className="num">IPC Calls</th>
                  <th className="num">IPC Sum</th>
                  <th>Slowest Call</th>
                </tr>
              </thead>
              <tbody>
                {snap.pageLoads.map((p) => (
                  <tr key={p.id}>
                    <td><code>{p.screen}</code></td>
                    <td>{p.trigger}</td>
                    <td className={`num ${msClass(p.firstPaintMs, 40, 120)}`}>{fmtMs(p.firstPaintMs)}</td>
                    <td className={`num ${msClass(p.settledMs, 120, 350)}`}>
                      {p.settled ? fmtMs(p.settledMs) : "loading…"}
                    </td>
                    <td className="num">{p.ipcCount}</td>
                    <td className="num">{fmtMs(p.ipcTotalMs)}</td>
                    <td>
                      {p.slowestCmd ? (
                        <>
                          <code>{p.slowestCmd}</code>{" "}
                          <span className={msClass(p.slowestMs)}>({fmtMs(p.slowestMs)})</span>
                        </>
                      ) : (
                        <span className="muted">—</span>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
      )}

      {tab === "ipc" && (
        <>
          <div className="perf-toolbar">
            <span className="perf-section-head">Aggregated Tauri IPC Calls</span>
            <div className="perf-toolbar-actions">
              <label className="small muted" htmlFor="perf-ipc-sort">Sort by</label>
              <select
                id="perf-ipc-sort"
                value={ipcSort}
                onChange={(e) => setIpcSort(e.target.value as IpcSort)}
              >
                <option value="totalMs">Total time</option>
                <option value="maxMs">Max time</option>
                <option value="avgMs">Average time</option>
                <option value="count">Call count</option>
              </select>
            </div>
          </div>
          <div className="perf-table-wrap">
            {sortedIpc.length === 0 ? (
              <div className="perf-empty">No Tauri IPC calls recorded yet.</div>
            ) : (
              <table className="perf-table">
                <thead>
                  <tr>
                    <th>Command</th>
                    <th className="num">Calls</th>
                    <th className="num">Avg</th>
                    <th className="num">P95</th>
                    <th className="num">Max</th>
                    <th className="num">Total</th>
                    <th className="num">Max Conc.</th>
                  </tr>
                </thead>
                <tbody>
                  {sortedIpc.map((s) => (
                    <tr key={s.cmd}>
                      <td>
                        <code>{s.cmd}</code>
                        {s.errorCount > 0 && <span className="perf-hot"> ({s.errorCount} err)</span>}
                      </td>
                      <td className="num">{s.count}</td>
                      <td className={`num ${msClass(s.avgMs)}`}>{fmtMs(s.avgMs)}</td>
                      <td className={`num ${msClass(s.p95Ms)}`}>{fmtMs(s.p95Ms)}</td>
                      <td className={`num ${msClass(s.maxMs)}`}>{fmtMs(s.maxMs)}</td>
                      <td className="num">{fmtMs(s.totalMs)}</td>
                      <td className={`num ${s.maxConcurrent >= 4 ? "perf-warn" : ""}`}>{s.maxConcurrent}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
          </div>
        </>
      )}

      {tab === "stutters" && (
        <>
          <div className="perf-section-head">Instrumented JS Spans (Name Index, Refreshes, Custom)</div>
          <div className="perf-table-wrap">
            {snap.spanStats.length === 0 ? (
              <div className="perf-empty">No JS spans recorded yet.</div>
            ) : (
              <table className="perf-table">
                <thead>
                  <tr>
                    <th>Span</th>
                    <th className="num">Calls</th>
                    <th className="num">Avg</th>
                    <th className="num">P95</th>
                    <th className="num">Max</th>
                    <th className="num">Total</th>
                    <th>Last Detail</th>
                  </tr>
                </thead>
                <tbody>
                  {snap.spanStats.map((s) => (
                    <tr key={s.name}>
                      <td><code>{s.name}</code></td>
                      <td className="num">{s.count}</td>
                      <td className={`num ${msClass(s.avgMs, 25, 80)}`}>{fmtMs(s.avgMs)}</td>
                      <td className={`num ${msClass(s.p95Ms, 25, 80)}`}>{fmtMs(s.p95Ms)}</td>
                      <td className={`num ${msClass(s.maxMs, 25, 80)}`}>{fmtMs(s.maxMs)}</td>
                      <td className="num">{fmtMs(s.totalMs)}</td>
                      <td>{s.lastDetail ?? "—"}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
          </div>

          <div className="perf-section-head">Recent Main-Thread Long Tasks (&gt;50ms) &amp; Slow IPC (&ge;50ms)</div>
          <div className="perf-table-wrap">
            {snap.longTasks.length === 0 && snap.recentSlowIpc.length === 0 ? (
              <div className="perf-empty">No main-thread stutters or slow IPC calls recorded yet.</div>
            ) : (
              <table className="perf-table">
                <thead>
                  <tr>
                    <th>Kind</th>
                    <th>Name</th>
                    <th>Screen</th>
                    <th className="num">Duration</th>
                    <th className="num">When</th>
                  </tr>
                </thead>
                <tbody>
                  {snap.longTasks.slice(0, 30).map((lt) => (
                    <tr key={`lt-${lt.id}`}>
                      <td>Long Task</td>
                      <td><code>{lt.name}</code></td>
                      <td><code>{lt.screen}</code></td>
                      <td className={`num ${msClass(lt.durationMs, 50, 150)}`}>{fmtMs(lt.durationMs)}</td>
                      <td className="num">+{(lt.at / 1000).toFixed(1)}s</td>
                    </tr>
                  ))}
                  {snap.recentSlowIpc.slice(0, 40).map((c) => (
                    <tr key={`ipc-${c.id}`}>
                      <td>Slow IPC (x{c.inFlight})</td>
                      <td><code>{c.cmd}</code></td>
                      <td><code>{c.screen}</code></td>
                      <td className={`num ${msClass(c.durationMs, 50, 150)}`}>{fmtMs(c.durationMs)}</td>
                      <td className="num">+{(c.at / 1000).toFixed(1)}s</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
          </div>
        </>
      )}

      {tab === "rust" && (
        <>
          {!rust ? (
            <div className="perf-table-wrap">
              <div className="perf-empty">
                {rustChecked
                  ? "Rust backend metrics are only available when running inside the Tauri desktop app."
                  : "Fetching Rust backend timings…"}
              </div>
            </div>
          ) : (
            <>
              <div className="perf-section-head">Rust Locks, Autosaves &amp; Hot Commands</div>
              <div className="perf-table-wrap">
                {rust.stats.length === 0 ? (
                  <div className="perf-empty">No Rust backend events recorded yet.</div>
                ) : (
                  <table className="perf-table">
                    <thead>
                      <tr>
                        <th>Metric</th>
                        <th className="num">Count</th>
                        <th className="num">Avg</th>
                        <th className="num">P95</th>
                        <th className="num">Max</th>
                        <th className="num">Total</th>
                      </tr>
                    </thead>
                    <tbody>
                      {rust.stats.map((r) => (
                        <tr key={r.name}>
                          <td><code>{r.name}</code></td>
                          <td className="num">{r.count}</td>
                          <td className={`num ${msClass(r.avg_ms, 20, 80)}`}>{fmtMs(r.avg_ms)}</td>
                          <td className={`num ${msClass(r.p95_ms, 20, 80)}`}>{fmtMs(r.p95_ms)}</td>
                          <td className={`num ${msClass(r.max_ms, 20, 80)}`}>{fmtMs(r.max_ms)}</td>
                          <td className="num">{fmtMs(r.total_ms)}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                )}
              </div>

              <div className="perf-section-head">Recent Slow Rust Events (&ge;20ms or &ge;10ms lock wait)</div>
              <div className="perf-table-wrap">
                {rust.recent_slow.length === 0 ? (
                  <div className="perf-empty">No slow Rust events recorded yet.</div>
                ) : (
                  <table className="perf-table">
                    <thead>
                      <tr>
                        <th>Metric</th>
                        <th className="num">Duration</th>
                        <th className="num">Lock Wait</th>
                        <th>Detail</th>
                      </tr>
                    </thead>
                    <tbody>
                      {rust.recent_slow.slice(0, 40).map((e, i) => (
                        <tr key={`${e.name}-${i}`}>
                          <td><code>{e.name}</code></td>
                          <td className={`num ${msClass(e.duration_ms, 20, 80)}`}>{fmtMs(e.duration_ms)}</td>
                          <td className={`num ${msClass(e.wait_ms, 10, 50)}`}>{fmtMs(e.wait_ms)}</td>
                          <td>{e.detail ?? "—"}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                )}
              </div>
            </>
          )}
        </>
      )}

      <div className="perf-foot">
        <span>Toggle anywhere with Ctrl+Shift+P (Cmd+Shift+P on Mac) · Console API: <code>window.__fswPerf.summary()</code></span>
        <span>Session: {(snap.uptimeMs / 1000).toFixed(1)}s · Active screen: <code>{snap.activeScreen}</code></span>
      </div>
    </div>
  );
}
