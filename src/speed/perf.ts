/**
 * Lightweight runtime performance & timing instrumentation.
 *
 * Designed for near-zero overhead during normal play:
 * - Fixed-size ring buffers (no unbounded memory growth)
 * - Automatic interception of every Tauri `invoke()` call
 * - Page navigation / refresh settle tracking
 * - Named JS span measurements (e.g. `names.makeIndex`, `career.refresh`)
 * - Passive `PerformanceObserver` for main-thread Long Tasks (>50ms)
 * - On-demand bridge to Rust backend lock/autosave/command timings (`perf_snapshot`)
 * - Global console handle `window.__fswPerf` + toggleable overlay (`Ctrl+Shift+P`)
 */

export interface IpcSample {
  id: number;
  cmd: string;
  at: number;
  durationMs: number;
  ok: boolean;
  screen: string;
  inFlight: number;
  error?: string;
}

export interface IpcStat {
  cmd: string;
  count: number;
  errorCount: number;
  slowCount: number;
  totalMs: number;
  avgMs: number;
  p95Ms: number;
  maxMs: number;
  lastMs: number;
  maxConcurrent: number;
}

export interface SpanSample {
  id: number;
  name: string;
  at: number;
  durationMs: number;
  screen: string;
  detail?: string;
}

export interface SpanStat {
  name: string;
  count: number;
  totalMs: number;
  avgMs: number;
  p95Ms: number;
  maxMs: number;
  lastMs: number;
  lastDetail?: string;
}

export interface LongTaskSample {
  id: number;
  at: number;
  durationMs: number;
  screen: string;
  name: string;
}

export interface PageLoadIpcRef {
  cmd: string;
  durationMs: number;
  ok: boolean;
}

export interface PageLoadSample {
  id: number;
  screen: string;
  trigger: "nav" | "refresh";
  startedAt: number;
  firstPaintMs: number | null;
  settledMs: number | null;
  ipcCount: number;
  ipcTotalMs: number;
  slowestCmd: string | null;
  slowestMs: number;
  calls: PageLoadIpcRef[];
  settled: boolean;
}

export interface RustStat {
  name: string;
  count: number;
  total_ms: number;
  avg_ms: number;
  p95_ms: number;
  max_ms: number;
  last_ms: number;
}

export interface RustSlowEvent {
  name: string;
  duration_ms: number;
  wait_ms: number | null;
  detail: string | null;
  age_ms: number;
}

export interface RustPerfSnapshot {
  uptime_ms: number;
  stats: RustStat[];
  recent_slow: RustSlowEvent[];
}

export interface PerfSnapshot {
  startedAt: number;
  uptimeMs: number;
  activeScreen: string;
  inFlightCount: number;
  totalIpcCalls: number;
  totalSlowIpcCalls: number;
  totalLongTasks: number;
  ipcStats: IpcStat[];
  recentSlowIpc: IpcSample[];
  recentIpc: IpcSample[];
  pageLoads: PageLoadSample[];
  spanStats: SpanStat[];
  recentSpans: SpanSample[];
  longTasks: LongTaskSample[];
}

export interface PerfOptions {
  slowThresholdMs?: number;
  maxRecentIpc?: number;
  maxSlowIpc?: number;
  maxPageLoads?: number;
  maxSpans?: number;
  maxLongTasks?: number;
  settleQuietMs?: number;
  now?: () => number;
}

const DEFAULT_SLOW_MS = 50;
const PER_KEY_WINDOW = 120;

function pushRing<T>(arr: T[], item: T, limit: number) {
  arr.push(item);
  if (arr.length > limit) {
    arr.splice(0, arr.length - limit);
  }
}

export function percentile(values: number[], p: number): number {
  if (values.length === 0) return 0;
  const sorted = [...values].sort((a, b) => a - b);
  const idx = Math.min(sorted.length - 1, Math.max(0, Math.ceil((p / 100) * sorted.length) - 1));
  return sorted[idx];
}

function round1(v: number): number {
  return Math.round(v * 10) / 10;
}

interface MutableIpcAgg {
  cmd: string;
  count: number;
  errorCount: number;
  slowCount: number;
  totalMs: number;
  maxMs: number;
  lastMs: number;
  maxConcurrent: number;
  samples: number[];
}

interface MutableSpanAgg {
  name: string;
  count: number;
  totalMs: number;
  maxMs: number;
  lastMs: number;
  lastDetail?: string;
  samples: number[];
}

interface ActivePageLoad {
  sample: PageLoadSample;
  pendingIpcIds: Set<number>;
  lastActivityAt: number;
  settleTimer: ReturnType<typeof setTimeout> | null;
}

export class PerfTracker {
  private readonly slowThresholdMs: number;
  private readonly maxRecentIpc: number;
  private readonly maxSlowIpc: number;
  private readonly maxPageLoads: number;
  private readonly maxSpans: number;
  private readonly maxLongTasks: number;
  private readonly settleQuietMs: number;
  private readonly now: () => number;

  private startedAt: number;
  private activeScreen = "boot";
  private nextId = 1;
  private inFlightCount = 0;
  private totalIpcCalls = 0;
  private totalSlowIpcCalls = 0;
  private totalLongTasks = 0;
  private slowLogMs: number | null = null;

  private ipcAgg = new Map<string, MutableIpcAgg>();
  private recentIpc: IpcSample[] = [];
  private recentSlowIpc: IpcSample[] = [];
  private spanAgg = new Map<string, MutableSpanAgg>();
  private recentSpans: SpanSample[] = [];
  private longTasks: LongTaskSample[] = [];
  private pageLoads: PageLoadSample[] = [];
  private activeLoad: ActivePageLoad | null = null;
  private listeners = new Set<() => void>();

  constructor(opts: PerfOptions = {}) {
    this.slowThresholdMs = opts.slowThresholdMs ?? DEFAULT_SLOW_MS;
    this.maxRecentIpc = opts.maxRecentIpc ?? 400;
    this.maxSlowIpc = opts.maxSlowIpc ?? 150;
    this.maxPageLoads = opts.maxPageLoads ?? 120;
    this.maxSpans = opts.maxSpans ?? 200;
    this.maxLongTasks = opts.maxLongTasks ?? 150;
    this.settleQuietMs = opts.settleQuietMs ?? 140;
    this.now = opts.now ?? (() => (typeof performance !== "undefined" ? performance.now() : Date.now()));
    this.startedAt = this.now();
  }

  subscribe(listener: () => void): () => void {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  }

  private emit() {
    for (const l of this.listeners) {
      try {
        l();
      } catch {
        /* ignore subscriber errors */
      }
    }
  }

  setSlowLog(thresholdMs: number | null) {
    this.slowLogMs = thresholdMs;
  }

  getActiveScreen(): string {
    return this.activeScreen;
  }

  beginPageLoad(screen: string, trigger: "nav" | "refresh" = "nav"): number {
    this.activeScreen = screen;
    if (this.activeLoad) {
      this.finalizeActiveLoad();
    }
    const id = this.nextId++;
    const startedAt = this.now();
    const sample: PageLoadSample = {
      id,
      screen,
      trigger,
      startedAt,
      firstPaintMs: null,
      settledMs: null,
      ipcCount: 0,
      ipcTotalMs: 0,
      slowestCmd: null,
      slowestMs: 0,
      calls: [],
      settled: false,
    };
    pushRing(this.pageLoads, sample, this.maxPageLoads);
    const active: ActivePageLoad = {
      sample,
      pendingIpcIds: new Set(),
      lastActivityAt: startedAt,
      settleTimer: null,
    };
    this.activeLoad = active;

    if (typeof requestAnimationFrame === "function") {
      requestAnimationFrame(() => {
        requestAnimationFrame(() => {
          if (sample.firstPaintMs === null) {
            sample.firstPaintMs = round1(Math.max(0, this.now() - startedAt));
            if (sample.settled && (sample.settledMs === null || sample.settledMs < sample.firstPaintMs)) {
              sample.settledMs = sample.firstPaintMs;
            }
            this.emit();
          }
        });
      });
    }

    this.scheduleSettle(active);
    this.emit();
    return id;
  }

  markPageFirstPaint(id: number) {
    const sample = this.pageLoads.find((p) => p.id === id);
    if (sample && sample.firstPaintMs === null) {
      sample.firstPaintMs = round1(Math.max(0, this.now() - sample.startedAt));
      if (sample.settled && (sample.settledMs === null || sample.settledMs < sample.firstPaintMs)) {
        sample.settledMs = sample.firstPaintMs;
      }
      this.emit();
    }
  }

  private scheduleSettle(active: ActivePageLoad) {
    if (active.settleTimer !== null) {
      clearTimeout(active.settleTimer);
      active.settleTimer = null;
    }
    if (active.pendingIpcIds.size > 0) return;
    active.settleTimer = setTimeout(() => {
      if (this.activeLoad === active && active.pendingIpcIds.size === 0) {
        this.finalizeActiveLoad();
      }
    }, this.settleQuietMs);
  }

  private finalizeActiveLoad() {
    const active = this.activeLoad;
    if (!active) return;
    if (active.settleTimer !== null) {
      clearTimeout(active.settleTimer);
      active.settleTimer = null;
    }
    if (!active.sample.settled) {
      const endAt = Math.max(active.lastActivityAt, active.sample.startedAt);
      const settledFromActivity = round1(Math.max(0, endAt - active.sample.startedAt));
      active.sample.settledMs =
        active.sample.firstPaintMs !== null
          ? Math.max(settledFromActivity, active.sample.firstPaintMs)
          : settledFromActivity;
      active.sample.settled = true;
    }
    this.activeLoad = null;
    this.emit();
  }

  /** Force-settle any pending page load (useful in tests or right before exporting a report). */
  flushPageLoad() {
    if (this.activeLoad && this.activeLoad.pendingIpcIds.size === 0) {
      this.finalizeActiveLoad();
    }
  }

  beginIpc(cmd: string): { id: number; end: (ok: boolean, error?: string) => IpcSample } {
    const id = this.nextId++;
    const startAt = this.now();
    this.inFlightCount += 1;
    const inFlight = this.inFlightCount;
    const screen = this.activeScreen;
    const attachedLoad =
      cmd !== "perf_snapshot" && cmd !== "perf_reset" && this.activeLoad && !this.activeLoad.sample.settled
        ? this.activeLoad
        : null;

    if (attachedLoad) {
      attachedLoad.pendingIpcIds.add(id);
      if (attachedLoad.settleTimer !== null) {
        clearTimeout(attachedLoad.settleTimer);
        attachedLoad.settleTimer = null;
      }
    }

    let finished = false;
    return {
      id,
      end: (ok: boolean, error?: string): IpcSample => {
        if (finished) {
          return this.recentIpc[this.recentIpc.length - 1];
        }
        finished = true;
        this.inFlightCount = Math.max(0, this.inFlightCount - 1);
        const endAt = this.now();
        const durationMs = round1(Math.max(0, endAt - startAt));
        const sample: IpcSample = {
          id,
          cmd,
          at: round1(startAt - this.startedAt),
          durationMs,
          ok,
          screen,
          inFlight,
          error,
        };

        if (cmd !== "perf_snapshot" && cmd !== "perf_reset") {
          this.totalIpcCalls += 1;
          pushRing(this.recentIpc, sample, this.maxRecentIpc);

          let agg = this.ipcAgg.get(cmd);
          if (!agg) {
            agg = {
              cmd,
              count: 0,
              errorCount: 0,
              slowCount: 0,
              totalMs: 0,
              maxMs: 0,
              lastMs: 0,
              maxConcurrent: 0,
              samples: [],
            };
            this.ipcAgg.set(cmd, agg);
          }
          agg.count += 1;
          if (!ok) agg.errorCount += 1;
          if (durationMs >= this.slowThresholdMs) {
            agg.slowCount += 1;
            this.totalSlowIpcCalls += 1;
            pushRing(this.recentSlowIpc, sample, this.maxSlowIpc);
          }
          agg.totalMs += durationMs;
          if (durationMs > agg.maxMs) agg.maxMs = durationMs;
          agg.lastMs = durationMs;
          if (inFlight > agg.maxConcurrent) agg.maxConcurrent = inFlight;
          pushRing(agg.samples, durationMs, PER_KEY_WINDOW);

          if (attachedLoad) {
            attachedLoad.pendingIpcIds.delete(id);
            attachedLoad.lastActivityAt = Math.max(attachedLoad.lastActivityAt, endAt);
            const s = attachedLoad.sample;
            s.ipcCount += 1;
            s.ipcTotalMs = round1(s.ipcTotalMs + durationMs);
            if (durationMs >= s.slowestMs) {
              s.slowestMs = durationMs;
              s.slowestCmd = cmd;
            }
            if (s.calls.length < 40) {
              s.calls.push({ cmd, durationMs, ok });
            }
            if (this.activeLoad === attachedLoad) {
              this.scheduleSettle(attachedLoad);
            }
          }

          if (this.slowLogMs !== null && durationMs >= this.slowLogMs) {
            console.warn(`[fsw-perf] slow IPC ${cmd}: ${durationMs}ms (screen=${screen}, inFlight=${inFlight})`);
          }
          this.emit();
        }
        return sample;
      },
    };
  }

  recordSpan(name: string, durationMs: number, detail?: string): SpanSample {
    const dur = round1(Math.max(0, durationMs));
    const sample: SpanSample = {
      id: this.nextId++,
      name,
      at: round1(this.now() - this.startedAt),
      durationMs: dur,
      screen: this.activeScreen,
      detail,
    };
    pushRing(this.recentSpans, sample, this.maxSpans);

    let agg = this.spanAgg.get(name);
    if (!agg) {
      agg = { name, count: 0, totalMs: 0, maxMs: 0, lastMs: 0, samples: [] };
      this.spanAgg.set(name, agg);
    }
    agg.count += 1;
    agg.totalMs += dur;
    if (dur > agg.maxMs) agg.maxMs = dur;
    agg.lastMs = dur;
    if (detail !== undefined) agg.lastDetail = detail;
    pushRing(agg.samples, dur, PER_KEY_WINDOW);

    if (this.slowLogMs !== null && dur >= this.slowLogMs) {
      console.warn(`[fsw-perf] slow span ${name}: ${dur}ms${detail ? ` (${detail})` : ""}`);
    }
    this.emit();
    return sample;
  }

  measureSync<T>(name: string, fn: () => T, detail?: string | ((result: T) => string)): T {
    const t0 = this.now();
    const res = fn();
    const dur = this.now() - t0;
    const d = typeof detail === "function" ? detail(res) : detail;
    this.recordSpan(name, dur, d);
    return res;
  }

  recordLongTask(durationMs: number, name = "self"): LongTaskSample {
    const dur = round1(Math.max(0, durationMs));
    this.totalLongTasks += 1;
    const sample: LongTaskSample = {
      id: this.nextId++,
      at: round1(this.now() - this.startedAt),
      durationMs: dur,
      screen: this.activeScreen,
      name,
    };
    pushRing(this.longTasks, sample, this.maxLongTasks);
    this.emit();
    return sample;
  }

  reset() {
    if (this.activeLoad?.settleTimer) {
      clearTimeout(this.activeLoad.settleTimer);
    }
    this.activeLoad = null;
    this.startedAt = this.now();
    this.totalIpcCalls = 0;
    this.totalSlowIpcCalls = 0;
    this.totalLongTasks = 0;
    this.ipcAgg.clear();
    this.recentIpc = [];
    this.recentSlowIpc = [];
    this.spanAgg.clear();
    this.recentSpans = [];
    this.longTasks = [];
    this.pageLoads = [];
    this.emit();
  }

  snapshot(): PerfSnapshot {
    const ipcStats: IpcStat[] = Array.from(this.ipcAgg.values())
      .map((a) => ({
        cmd: a.cmd,
        count: a.count,
        errorCount: a.errorCount,
        slowCount: a.slowCount,
        totalMs: round1(a.totalMs),
        avgMs: round1(a.count > 0 ? a.totalMs / a.count : 0),
        p95Ms: round1(percentile(a.samples, 95)),
        maxMs: round1(a.maxMs),
        lastMs: round1(a.lastMs),
        maxConcurrent: a.maxConcurrent,
      }))
      .sort((a, b) => b.totalMs - a.totalMs);

    const spanStats: SpanStat[] = Array.from(this.spanAgg.values())
      .map((a) => ({
        name: a.name,
        count: a.count,
        totalMs: round1(a.totalMs),
        avgMs: round1(a.count > 0 ? a.totalMs / a.count : 0),
        p95Ms: round1(percentile(a.samples, 95)),
        maxMs: round1(a.maxMs),
        lastMs: round1(a.lastMs),
        lastDetail: a.lastDetail,
      }))
      .sort((a, b) => b.totalMs - a.totalMs);

    return {
      startedAt: round1(this.startedAt),
      uptimeMs: round1(Math.max(0, this.now() - this.startedAt)),
      activeScreen: this.activeScreen,
      inFlightCount: this.inFlightCount,
      totalIpcCalls: this.totalIpcCalls,
      totalSlowIpcCalls: this.totalSlowIpcCalls,
      totalLongTasks: this.totalLongTasks,
      ipcStats,
      recentSlowIpc: [...this.recentSlowIpc].reverse(),
      recentIpc: [...this.recentIpc].reverse(),
      pageLoads: [...this.pageLoads].reverse(),
      spanStats,
      recentSpans: [...this.recentSpans].reverse(),
      longTasks: [...this.longTasks].reverse(),
    };
  }
}

/**
 * Wrap any Tauri-compatible `invoke(cmd, args, options)` function so every call
 * is timed without altering return values or rejected errors.
 */
export function wrapInvokeFn<T extends (cmd: string, args?: unknown, options?: unknown) => Promise<unknown>>(
  rawInvoke: T,
  tracker: PerfTracker,
): T {
  const wrapped = function (this: unknown, cmd: string, args?: unknown, options?: unknown) {
    const handle = tracker.beginIpc(cmd);
    let result: Promise<unknown>;
    try {
      result = rawInvoke.call(this, cmd, args, options);
    } catch (err) {
      handle.end(false, String(err));
      throw err;
    }
    if (result && typeof result.then === "function") {
      return result.then(
        (val) => {
          handle.end(true);
          return val;
        },
        (err) => {
          handle.end(false, String(err));
          throw err;
        },
      );
    }
    handle.end(true);
    return result;
  };
  return wrapped as T;
}

/** Format a compact, shareable Markdown timing report for pasting back in chat. */
export function formatPerfReport(snap: PerfSnapshot, rust?: RustPerfSnapshot | null): string {
  const lines: string[] = [];
  const secs = (snap.uptimeMs / 1000).toFixed(1);
  lines.push(`# Football Simworld Timing Report (${secs}s session, screen: ${snap.activeScreen})`);
  lines.push(
    `IPC calls: ${snap.totalIpcCalls} (${snap.totalSlowIpcCalls} >= 50ms) · Main-thread long tasks (>50ms): ${snap.totalLongTasks} · Page loads: ${snap.pageLoads.length}`,
  );

  if (snap.pageLoads.length > 0) {
    lines.push("", "## Slowest Page Loads / Refreshes");
    const topPages = [...snap.pageLoads]
      .sort((a, b) => (b.settledMs ?? b.ipcTotalMs) - (a.settledMs ?? a.ipcTotalMs))
      .slice(0, 12);
    for (const p of topPages) {
      const settled = p.settledMs !== null ? `${p.settledMs}ms` : "pending";
      const fp = p.firstPaintMs !== null ? `paint ${p.firstPaintMs}ms, ` : "";
      const top = p.slowestCmd ? ` · slowest: ${p.slowestCmd} (${p.slowestMs}ms)` : "";
      lines.push(`- ${p.screen} [${p.trigger}]: ${settled} (${fp}${p.ipcCount} IPC, sum ${p.ipcTotalMs}ms${top})`);
    }
  }

  if (snap.ipcStats.length > 0) {
    lines.push("", "## Top IPC Commands (by total time)");
    for (const s of snap.ipcStats.slice(0, 15)) {
      lines.push(
        `- ${s.cmd}: ${s.count}x · total ${s.totalMs}ms · avg ${s.avgMs}ms · p95 ${s.p95Ms}ms · max ${s.maxMs}ms · maxConc ${s.maxConcurrent}`,
      );
    }
  }

  if (snap.spanStats.length > 0) {
    lines.push("", "## JS Spans");
    for (const s of snap.spanStats.slice(0, 10)) {
      const d = s.lastDetail ? ` (${s.lastDetail})` : "";
      lines.push(`- ${s.name}: ${s.count}x · total ${s.totalMs}ms · avg ${s.avgMs}ms · max ${s.maxMs}ms${d}`);
    }
  }

  if (snap.longTasks.length > 0) {
    lines.push("", "## Main-Thread Long Tasks (>50ms)");
    for (const lt of snap.longTasks.slice(0, 10)) {
      lines.push(`- ${lt.durationMs}ms on ${lt.screen} (+${(lt.at / 1000).toFixed(1)}s)`);
    }
  }

  if (rust && rust.stats.length > 0) {
    lines.push("", "## Rust Backend Timings (Locks, Autosaves & Hot Commands)");
    for (const r of rust.stats.slice(0, 15)) {
      lines.push(
        `- ${r.name}: ${r.count}x · total ${r.total_ms.toFixed(1)}ms · avg ${r.avg_ms.toFixed(1)}ms · p95 ${r.p95_ms.toFixed(1)}ms · max ${r.max_ms.toFixed(1)}ms`,
      );
    }
    if (rust.recent_slow.length > 0) {
      lines.push("", "### Recent Slow Rust Events (>= 20ms)");
      for (const e of rust.recent_slow.slice(0, 12)) {
        const wait = e.wait_ms !== null && e.wait_ms >= 0.5 ? ` (lock wait ${e.wait_ms.toFixed(1)}ms)` : "";
        const det = e.detail ? ` [${e.detail}]` : "";
        lines.push(`- ${e.name}: ${e.duration_ms.toFixed(1)}ms${wait}${det}`);
      }
    }
  }

  return lines.join("\n");
}

// ---------------------------------------------------------------------------
// Global singleton & runtime wiring
// ---------------------------------------------------------------------------

export const perf = new PerfTracker();

let installed = false;
let rawTauriInvoke: ((cmd: string, args?: unknown, options?: unknown) => Promise<unknown>) | null = null;

export async function fetchRustPerf(): Promise<RustPerfSnapshot | null> {
  if (typeof window === "undefined" || !("__TAURI_INTERNALS__" in window)) return null;
  try {
    const fn = rawTauriInvoke ?? (window as unknown as { __TAURI_INTERNALS__?: { invoke?: typeof rawTauriInvoke } }).__TAURI_INTERNALS__?.invoke;
    if (!fn) return null;
    return (await fn("perf_snapshot", {})) as RustPerfSnapshot;
  } catch {
    return null;
  }
}

export async function resetAllPerf(): Promise<void> {
  perf.reset();
  if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
    try {
      const fn = rawTauriInvoke ?? (window as unknown as { __TAURI_INTERNALS__?: { invoke?: typeof rawTauriInvoke } }).__TAURI_INTERNALS__?.invoke;
      if (fn) await fn("perf_reset", {});
    } catch {
      /* ignore if backend command unavailable */
    }
  }
}

export const PERF_TOGGLE_EVENT = "fsw-perf-toggle";

export function togglePerfOverlay(force?: boolean) {
  if (typeof window !== "undefined") {
    window.dispatchEvent(new CustomEvent(PERF_TOGGLE_EVENT, { detail: { force } }));
  }
}

/**
 * Installs lightweight global hooks once at boot:
 * 1. Wraps `window.__TAURI_INTERNALS__.invoke` so every IPC command is timed.
 * 2. Registers a passive `PerformanceObserver` for main-thread `longtask` stalls.
 * 3. Exposes `window.__fswPerf` for DevTools inspection and copy-paste reports.
 */
export function initPerfInstrumentation() {
  if (installed || typeof window === "undefined") return;
  installed = true;

  // 1. Intercept every Tauri invoke call transparently
  const internals = (window as unknown as {
    __TAURI_INTERNALS__?: {
      invoke?: (cmd: string, args?: unknown, options?: unknown) => Promise<unknown>;
    };
  }).__TAURI_INTERNALS__;

  if (internals && typeof internals.invoke === "function") {
    const desc = Object.getOwnPropertyDescriptor(internals, "invoke");
    if (!desc || desc.writable || desc.configurable) {
      rawTauriInvoke = internals.invoke.bind(internals);
      const wrapped = wrapInvokeFn(internals.invoke, perf);
      try {
        internals.invoke = wrapped;
      } catch {
        try {
          Object.defineProperty(internals, "invoke", { value: wrapped, configurable: true, writable: true });
        } catch {
          /* ignore read-only host environments */
        }
      }
    }
  }

  // 2. Passive Long Task observer (>50ms main-thread blocks)
  if (typeof PerformanceObserver !== "undefined") {
    try {
      const supported = (PerformanceObserver as unknown as { supportedEntryTypes?: string[] }).supportedEntryTypes;
      if (!supported || supported.includes("longtask")) {
        const obs = new PerformanceObserver((list) => {
          for (const entry of list.getEntries()) {
            if (entry.duration >= 50) {
              perf.recordLongTask(entry.duration, entry.name || "self");
            }
          }
        });
        obs.observe({ entryTypes: ["longtask"] });
      }
    } catch {
      /* longtask unsupported in this webview */
    }
  }

  // 3. Global console handle
  const handle = {
    snapshot: async () => ({
      frontend: perf.snapshot(),
      rust: await fetchRustPerf(),
    }),
    summary: async () => {
      perf.flushPageLoad();
      const rust = await fetchRustPerf();
      const text = formatPerfReport(perf.snapshot(), rust);
      console.log(text);
      return text;
    },
    reset: resetAllPerf,
    toggle: togglePerfOverlay,
    setSlowLog: (ms: number | null) => perf.setSlowLog(ms),
    recordSpan: (name: string, durationMs: number, detail?: string) => perf.recordSpan(name, durationMs, detail),
    beginPageLoad: (screen: string, trigger: "nav" | "refresh" = "nav") => perf.beginPageLoad(screen, trigger),
  };
  (window as unknown as { __fswPerf?: typeof handle }).__fswPerf = handle;
}
