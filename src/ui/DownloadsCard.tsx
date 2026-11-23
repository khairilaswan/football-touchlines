import { useEffect, useState } from "react";
import { dismissDownload, initDownloads, share, size, timeLeft, useDownloads } from "./downloads";

/**
 * A corner card with every download under way, on every screen. It stays
 * when the settings page that started a download is closed, can be folded
 * small, and tells you when each one is finished.
 */
export default function DownloadsCard() {
  useEffect(() => initDownloads(), []);
  const list = useDownloads();
  const [small, setSmall] = useState(false);
  // Finished downloads leave the card on their own after a while.
  const [, tick] = useState(0);
  useEffect(() => {
    if (!list.some((d) => d.state !== "running")) return;
    const t = setInterval(() => tick((n) => n + 1), 5000);
    return () => clearInterval(t);
  }, [list]);
  const visible = list.filter((d) => d.state === "running" || Date.now() - (d.finished ?? 0) < (d.state === "failed" ? 120_000 : 20_000));
  if (visible.length === 0) return null;
  const running = visible.filter((d) => d.state === "running");
  return (
    <div className={`downloads-card ${small ? "small" : ""}`} role="status" aria-live="polite">
      <div className="dl-head">
        <strong>{running.length ? `Downloading ${running.length === 1 ? "1 item" : `${running.length} items`}` : "Downloads finished"}</strong>
        <button type="button" className="link small" onClick={() => setSmall(!small)} data-tip={small ? "Show the details" : "Fold the card small"}>
          {small ? "Show" : "Hide"}
        </button>
      </div>
      {!small &&
        visible.map((d) => {
          const s = share(d);
          const left = timeLeft(d);
          return (
            <div key={d.id} className={`dl-row ${d.state}`}>
              <div className="dl-title">
                <span>{d.title}</span>
                {d.state !== "running" && (
                  <button type="button" className="link small" onClick={() => dismissDownload(d.id)} aria-label="Dismiss">
                    ×
                  </button>
                )}
              </div>
              {d.state === "running" ? (
                <>
                  <div className={`progress ${s === null ? "unknown" : ""}`}>
                    <span style={{ width: s === null ? "100%" : `${100 * s}%` }} />
                  </div>
                  <div className="muted small">
                    {d.label}
                    {d.total ? ` · ${size(d.done)} of ${size(d.total)} (${Math.floor(100 * (s ?? 0))}%)` : d.done > 1e6 ? ` · ${size(d.done)}` : ""}
                    {left ? ` · ${left}` : ""}
                  </div>
                </>
              ) : d.state === "done" ? (
                <div className="small ok">Finished and ready to use.</div>
              ) : (
                <div className="small error">Failed: {d.error}</div>
              )}
            </div>
          );
        })}
    </div>
  );
}
