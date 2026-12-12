import { useEffect, useState } from "react";
import { api } from "../../../api";
import type { AiAllocation, AiResources, AiStage } from "../../../types";
import type { createStadium } from "./three/stadium";
import "./match-view.css";

type Renderer = Awaited<ReturnType<typeof createStadium>>;
type GameStage = Exclude<AiStage, "career">;
// Serialize mount and cleanup commands across screens. Never load two
// local models in response to a rapid switch from live to replay.
let transitions = Promise.resolve();
export function useMatchResources(stage: GameStage | null) {
  const [plan, setPlan] = useState<AiAllocation | null>();
  const [pressure, setPressure] = useState(false);
  useEffect(() => {
    setPressure(false);
    setPlan(undefined);
    if (!stage) return;
    let disposed = false,
      entered = false;
    let timer: number | undefined;
    let low = 0;
    const poll = async () => {
      try {
        const report = await api.aiResources();
        if (!report || disposed) return;
        const tight = (report.free_vram_mib ?? Infinity) < 384 || (report.free_ram_mib ?? Infinity) < 600;
        low = tight ? low + 1 : 0;
        if (low >= 2) {
          setPressure(true);
          return;
        }
      } catch {
        low = 0;
      }
      if (!disposed) timer = window.setTimeout(poll, 12000);
    };
    transitions = transitions.then(async () => {
      if (disposed) return;
      entered = true;
      const next = await api.aiMatchStage(stage).catch(() => null);
      if (disposed) return;
      setPlan(next ?? null);
      if (next && next.profile !== "custom") timer = window.setTimeout(poll, 12000);
    });
    return () => {
      disposed = true;
      clearTimeout(timer);
      if (entered)
        transitions = transitions.then(async () => {
          await api.aiMatchStage("career").catch(() => null);
        });
    };
  }, [stage]);
  return { ready: !stage || plan === null || plan?.stage === stage, plan, pressure };
}

const memory = (mib: number | null) => (mib == null ? "Unavailable" : (mib / 1024).toFixed(2) + " GiB");
export function ResourceMonitor({ engine, pressure = false }: { engine?: Renderer | null; pressure?: boolean }) {
  const [open, setOpen] = useState(false);
  const [report, setReport] = useState<AiResources | null>(null);
  useEffect(() => {
    if (!open) return;
    let stopped = false,
      timer: number | undefined;
    const read = async () => {
      const data = await api.aiResources().catch(() => null);
      if (stopped) return;
      setReport(data);
      timer = window.setTimeout(read, 4000);
    };
    void read();
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  }, [open]);
  const a = report?.allocation,
    m = engine?.metrics;
  return (
    <details className="match-resources" onToggle={(e) => setOpen(e.currentTarget.open)}>
      <summary>Resources</summary>
      {open && (
        <section aria-label="Match resources">
          {report && a ? (
            <dl>
              <dt>Profile</dt>
              <dd>
                {a.profile} · {a.stage}
              </dd>
              <dt>Available RAM</dt>
              <dd>{memory(report.free_ram_mib)}</dd>
              <dt>Free VRAM</dt>
              <dd>{memory(report.free_vram_mib)}</dd>
              <dt>Conversation AI</dt>
              <dd>{a.mode === "local" ? (report.loaded ?? "Idle or loading") : a.mode}</dd>
              {a.mode === "local" && a.model && (
                <>
                  <dt>Target model</dt>
                  <dd>{a.model}</dd>
                  <dt>Context × slots</dt>
                  <dd>
                    {a.context} × {a.slots}
                  </dd>
                  <dt>GPU layers</dt>
                  <dd>{a.gpu_layers === 0 ? "CPU" : a.gpu_layers === 99 ? "All requested" : a.gpu_layers}</dd>
                </>
              )}
              <dt>In progress</dt>
              <dd>{report.pending}</dd>
              <dt>Requests / failed</dt>
              <dd>
                {report.timings.requests} / {report.timings.failures}
              </dd>
              <dt>Last request</dt>
              <dd>{report.timings.requests ? report.timings.last_ms + " ms" : "—"}</dd>
              {report.timings.tokens_per_sec != null && (
                <>
                  <dt>Generation</dt>
                  <dd>{report.timings.tokens_per_sec.toFixed(1)} tokens/s</dd>
                </>
              )}
            </dl>
          ) : (
            <span>Waiting for desktop diagnostics…</span>
          )}
          {m && (
            <dl>
              <dt>3D quality</dt>
              <dd>
                {engine?.canvas.dataset.quality} · {Math.round(m.resolution * 100)}%
              </dd>
              <dt>Recent FPS / p95</dt>
              <dd>{m.fps ? m.fps + " / " + m.p95 + " ms" : "Warming up"}</dd>
              <dt>Draw calls</dt>
              <dd>{m.draws}</dd>
              <dt>3D supporters</dt>
              <dd>{m.nearFans}</dd>
            </dl>
          )}
          {pressure && <p>Low memory. Using Low detail in 3D for this match.</p>}
        </section>
      )}
    </details>
  );
}
