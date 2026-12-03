import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { studioApi } from "./api";
import { StudioIcon } from "./icons";
import { jobClock, jobElapsed, jobPercent, jobStatus, useStudioJob } from "./jobs";
import { openBrowser, openStudio } from "./settingsBus";
import type { StudioDone } from "./types";
import { targetKey } from "./types";
import { cardMini, setCardMini, setMinimised, useStudioMinimised } from "./ui";
import "./studio.css";

interface Notice extends StudioDone {
  id: number;
  thumb: string | null;
}

/**
 * The corner of the game while the studio works in the background: a card
 * with the picture's progress, then a notice with the finished picture and
 * a button to see it. The card shrinks to a small badge with a progress
 * ring if the player wants it out of the way (remembered). The player can
 * keep playing all the while.
 */
export default function StudioJobs() {
  const job = useStudioJob();
  const tucked = useStudioMinimised();
  const [now, setNow] = useState(Date.now());
  const [notices, setNotices] = useState<Notice[]>([]);
  const [mini, setMini] = useState(cardMini);
  const [stopping, setStopping] = useState(false);
  const timers = useRef<Set<ReturnType<typeof setTimeout>>>(new Set());
  const hasJob = !!job;

  useEffect(() => {
    if (!hasJob) {
      setStopping(false);
      return;
    }
    setNow(Date.now());
    const t = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(t);
  }, [hasJob]);

  useEffect(() => {
    let alive = true;
    let n = 0;
    const un = listen<StudioDone>("studio-done", async (e) => {
      const d = e.payload;
      if (d.cancelled) return;
      const id = ++n + Date.now();
      const thumb = d.ok && d.picture ? await studioApi.image(d.target, d.picture).catch(() => null) : null;
      if (!alive) return;
      setNotices((xs) => [...xs.slice(-2), { ...d, id, thumb }]);
      // A finished picture fades out on its own; a failure stays until read.
      if (d.ok) {
        const timer = setTimeout(() => {
          timers.current.delete(timer);
          if (alive) setNotices((xs) => xs.filter((x) => x.id !== id));
        }, 20000);
        timers.current.add(timer);
      }
    });
    return () => {
      alive = false;
      timers.current.forEach((t) => clearTimeout(t));
      timers.current.clear();
      un.then((f) => f());
    };
  }, []);

  if (!job && notices.length === 0 && !tucked) return null;
  const dismiss = (id: number) => setNotices((xs) => xs.filter((x) => x.id !== id));
  const shrink = (on: boolean) => {
    setMini(on);
    setCardMini(on);
  };
  const cancel = () => {
    setStopping(true);
    studioApi.cancel().catch(() => setStopping(false));
  };
  // "Open the studio" brings back a tucked-away studio rather than a new one.
  const open = (detail?: { target: StudioDone["target"]; picture?: string | null }) => {
    if (tucked && (!detail || tucked.key === targetKey(detail.target)) && !detail?.picture) setMinimised(null);
    else openStudio(detail);
  };

  if (mini) {
    const done = notices.find((n) => n.ok);
    const failed = !job && !done && notices.some((n) => !n.ok);
    const pct = job ? jobPercent(job) : 100;
    const tip = job
      ? `${job.what} · ${job.name}: ${jobStatus(job)}. Click to show.`
      : done
        ? `${done.what} is ready. Click to show.`
        : failed
          ? "A picture could not be finished. Click to show."
          : "The studio is minimised. Click to show.";
    return (
      <div className="studio-jobs mini">
        <button
          className={`studio-mini-badge ${job ? "working" : done ? "done" : failed ? "failed" : "idle"}`}
          onClick={() => shrink(false)}
          data-tip={tip}
          aria-label={tip}
        >
          <svg viewBox="0 0 44 44" aria-hidden="true">
            <circle className="track" cx="22" cy="22" r="19" />
            {(job || done) && <circle className="ring" cx="22" cy="22" r="19" strokeDasharray={`${(pct / 100) * 119.4} 119.4`} />}
          </svg>
          <span className="studio-badge-mark">
            {job ? <small>{pct}%</small> : <StudioIcon name={done ? "check" : failed ? "close" : "sparkle"} size={16} />}
          </span>
        </button>
      </div>
    );
  }

  return (
    <div className="studio-jobs" aria-live="polite">
      {notices.map((n) => (
        <div key={n.id} className={`studio-job-card done ${n.ok ? "" : "failed"}`}>
          {n.thumb ? <img className="studio-job-thumb" src={n.thumb} alt="" /> : <span className="studio-job-icon"><StudioIcon name={n.ok ? "check" : "close"} size={18} /></span>}
          <div className="studio-job-body">
            <strong>{n.ok ? `${n.what} is ready` : `Could not finish ${n.what.toLowerCase()}`}</strong>
            <span>{n.ok ? n.name : n.error}</span>
            <div className="studio-job-acts">
              {n.ok && (
                <button
                  className="studio-job-btn primary"
                  onClick={() => {
                    if (n.what === "Bulk drawing" && !n.picture) openBrowser();
                    else open({ target: n.target, picture: n.picture });
                    dismiss(n.id);
                  }}
                >
                  {n.what === "Bulk drawing" && !n.picture ? "Open browser" : "View"}
                </button>
              )}
              <button className="studio-job-btn" onClick={() => dismiss(n.id)}>
                {n.ok ? "Later" : "Dismiss"}
              </button>
            </div>
          </div>
          <MiniButton onClick={() => shrink(true)} />
        </div>
      ))}
      {job && (
        <div className="studio-job-card">
          <span className="studio-job-icon spin">
            <StudioIcon name="sparkle" size={18} />
          </span>
          <div className="studio-job-body">
            <strong>
              {job.what} · {job.name}
            </strong>
            <div className="studio-job-bar">
              <i style={{ width: `${jobPercent(job)}%` }} />
            </div>
            <span>
              {stopping ? "Stopping…" : jobStatus(job)} · {jobClock(jobElapsed(job, now))}
            </span>
            <div className="studio-job-acts">
              <button className="studio-job-btn" onClick={() => open({ target: job.target })}>
                Open the studio
              </button>
              <button className="studio-job-btn danger" disabled={stopping} onClick={cancel} data-tip="Stop drawing this picture. Nothing is saved.">
                Cancel
              </button>
            </div>
          </div>
          <MiniButton onClick={() => shrink(true)} />
        </div>
      )}
      {!job && tucked && (
        <div className="studio-job-card">
          <span className="studio-job-icon">
            <StudioIcon name="sparkle" size={18} />
          </span>
          <div className="studio-job-body">
            <strong>Image studio · {tucked.name}</strong>
            <span>Minimised. Everything is kept as you left it.</span>
            <div className="studio-job-acts">
              <button className="studio-job-btn primary" onClick={() => setMinimised(null)}>
                Show the studio
              </button>
            </div>
          </div>
          <MiniButton onClick={() => shrink(true)} />
        </div>
      )}
    </div>
  );
}

function MiniButton({ onClick }: { onClick: () => void }) {
  return (
    <button className="studio-job-mini" onClick={onClick} aria-label="Shrink to a badge" data-tip="Shrink to a small badge">
      <StudioIcon name="minimise" size={14} />
    </button>
  );
}
