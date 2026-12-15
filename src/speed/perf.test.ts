import test from "node:test";
import assert from "node:assert/strict";
import { PerfTracker, formatPerfReport, percentile, wrapInvokeFn, type RustPerfSnapshot } from "./perf";

test("percentile computes p95 accurately and handles empty input", () => {
  assert.equal(percentile([], 95), 0);
  assert.equal(percentile([42], 95), 42);
  const vals = Array.from({ length: 100 }, (_, i) => i + 1);
  assert.equal(percentile(vals, 95), 95);
  assert.equal(percentile(vals, 50), 50);
});

test("wrapInvokeFn preserves resolved values, propagates errors, and tracks concurrency", async () => {
  let clock = 1000;
  const tracker = new PerfTracker({ now: () => clock, slowThresholdMs: 50, settleQuietMs: 50 });

  let resolveFirst!: (v: string) => void;
  const raw = async (cmd: string) => {
    if (cmd === "first") {
      return await new Promise<string>((r) => {
        resolveFirst = r;
      });
    }
    if (cmd === "boom") {
      clock += 20;
      throw new Error("failed");
    }
    clock += 65;
    return 123;
  };

  const wrapped = wrapInvokeFn(raw, tracker);

  const p1 = wrapped("first");
  clock += 10;
  const p2 = wrapped("second");
  assert.equal(await p2, 123);

  clock += 15;
  resolveFirst("ok");
  assert.equal(await p1, "ok");

  await assert.rejects(() => wrapped("boom"), /failed/);

  const snap = tracker.snapshot();
  assert.equal(snap.totalIpcCalls, 3);
  assert.equal(snap.totalSlowIpcCalls, 2); // first (90ms) and second (65ms)
  assert.equal(snap.inFlightCount, 0);

  const secondStat = snap.ipcStats.find((s) => s.cmd === "second");
  assert.ok(secondStat);
  assert.equal(secondStat.maxConcurrent, 2);
  assert.equal(secondStat.maxMs, 65);

  const boomStat = snap.ipcStats.find((s) => s.cmd === "boom");
  assert.ok(boomStat);
  assert.equal(boomStat.errorCount, 1);
});

test("page load tracking groups IPC calls, computes settle time, and ignores perf_snapshot", () => {
  let clock = 100;
  const tracker = new PerfTracker({ now: () => clock, settleQuietMs: 5000 });

  const loadId = tracker.beginPageLoad("tables", "nav");
  clock += 12;
  tracker.markPageFirstPaint(loadId);

  const c1 = tracker.beginIpc("league_stats");
  clock += 180;
  c1.end(true);

  const c2 = tracker.beginIpc("studio_art");
  clock += 45;
  c2.end(true);

  // Internal perf commands must not pollute counts
  const internal = tracker.beginIpc("perf_snapshot");
  clock += 5;
  internal.end(true);

  tracker.flushPageLoad();

  const snap = tracker.snapshot();
  assert.equal(snap.totalIpcCalls, 2);
  assert.equal(snap.pageLoads.length, 1);
  const pl = snap.pageLoads[0];
  assert.equal(pl.screen, "tables");
  assert.equal(pl.trigger, "nav");
  assert.equal(pl.settled, true);
  assert.equal(pl.firstPaintMs, 12);
  assert.equal(pl.settledMs, 237);
  assert.equal(pl.ipcCount, 2);
  assert.equal(pl.ipcTotalMs, 225);
  assert.equal(pl.slowestCmd, "league_stats");
  assert.equal(pl.slowestMs, 180);
});

test("measureSync, ring buffer caps, reset, and Markdown report generation", () => {
  let clock = 0;
  const tracker = new PerfTracker({ now: () => clock, maxSpans: 3, maxLongTasks: 2 });

  tracker.beginPageLoad("home", "nav");
  const out = tracker.measureSync(
    "names.makeIndex",
    () => {
      clock += 74.5;
      return ["a", "b", "c"];
    },
    (res) => `${res.length} entries`,
  );
  assert.deepEqual(out, ["a", "b", "c"]);

  tracker.recordSpan("s1", 10);
  tracker.recordSpan("s2", 20);
  tracker.recordSpan("s3", 30);
  tracker.recordLongTask(88, "self");
  tracker.recordLongTask(120, "self");
  tracker.recordLongTask(64, "self");
  tracker.flushPageLoad();

  const snap = tracker.snapshot();
  assert.equal(snap.recentSpans.length, 3);
  assert.equal(snap.longTasks.length, 2);
  assert.equal(snap.totalLongTasks, 3);

  const rust: RustPerfSnapshot = {
    uptime_ms: 5000,
    stats: [{ name: "lock.with_career.wait", count: 10, total_ms: 420, avg_ms: 42, p95_ms: 95, max_ms: 110, last_ms: 12 }],
    recent_slow: [{ name: "autosave.clone", duration_ms: 85.4, wait_ms: 2.1, detail: "Autosave", age_ms: 300 }],
  };
  const report = formatPerfReport(snap, rust);
  assert.match(report, /Football Simworld Timing Report/);
  assert.match(report, /names\.makeIndex/);
  assert.match(report, /lock\.with_career\.wait/);
  assert.match(report, /autosave\.clone: 85\.4ms \(lock wait 2\.1ms\) \[Autosave\]/);

  tracker.reset();
  const cleared = tracker.snapshot();
  assert.equal(cleared.totalIpcCalls, 0);
  assert.equal(cleared.pageLoads.length, 0);
  assert.equal(cleared.longTasks.length, 0);
});

test("firstPaint arriving after flushPageLoad bumps settledMs so settledMs >= firstPaintMs", () => {
  let clock = 500;
  const tracker = new PerfTracker({ now: () => clock, settleQuietMs: 5000 });
  const id = tracker.beginPageLoad("home", "nav");
  tracker.flushPageLoad();
  clock += 42.5;
  tracker.markPageFirstPaint(id);
  const pl = tracker.snapshot().pageLoads[0];
  assert.equal(pl.firstPaintMs, 42.5);
  assert.equal(pl.settledMs, 42.5);
});
