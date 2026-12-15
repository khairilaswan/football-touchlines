import { useEffect, useState } from "react";
import { PERF_TOGGLE_EVENT } from "./perf";
import PerfPanel from "./PerfPanel";

/**
 * Hidden-by-default timing profiler overlay.
 * Renders nothing during normal gameplay; toggle with Ctrl+Shift+P / Cmd+Shift+P
 * or `window.__fswPerf.toggle()`.
 */
export default function PerfOverlay() {
  const [open, setOpen] = useState(false);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.shiftKey && e.key.toLowerCase() === "p") {
        e.preventDefault();
        setOpen((v) => !v);
      } else if (e.key === "Escape") {
        setOpen((v) => (v ? false : v));
      }
    };
    const onToggle = (e: Event) => {
      const force = (e as CustomEvent<{ force?: boolean }>).detail?.force;
      setOpen((v) => (typeof force === "boolean" ? force : !v));
    };
    window.addEventListener("keydown", onKey);
    window.addEventListener(PERF_TOGGLE_EVENT, onToggle);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener(PERF_TOGGLE_EVENT, onToggle);
    };
  }, []);

  if (!open) return null;

  return (
    <div
      className="perf-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label="Timing Profiler"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) setOpen(false);
      }}
    >
      <div className="perf-dialog">
        <header className="perf-dialog-head">
          <div className="perf-dialog-title">
            <h2>Timing Profiler</h2>
            <span className="muted small">Lightweight runtime measurements</span>
          </div>
          <button type="button" className="secondary small" onClick={() => setOpen(false)}>
            Close
          </button>
        </header>
        <div className="perf-dialog-body">
          <PerfPanel />
        </div>
      </div>
    </div>
  );
}
