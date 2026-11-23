import { useSyncExternalStore } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow, ProgressBarStatus } from "@tauri-apps/api/window";

/**
 * Every download the game makes (AI models, voices, image models, the fast
 * mode), wherever it was started from. The settings pages start them; this
 * store keeps their progress after the page is closed, feeds the corner
 * card and the taskbar progress bar (seen while the game is minimised).
 */
export interface Download {
  id: number;
  /** "AI model: Qwen 3 8B" */
  title: string;
  /** The progress event the backend sends for it. */
  channel: Channel;
  /** The step under way ("Downloading model", "Unpacking"...). */
  label: string;
  done: number;
  total: number | null;
  started: number;
  /** Bytes per second, smoothed. */
  rate: number;
  state: "running" | "done" | "failed";
  error?: string;
  finished?: number;
}

export type Channel = "ai" | "voice";

const EVENT: Record<Channel, string> = { ai: "ai-progress", voice: "voice-progress" };

let list: Download[] = [];
let next = 1;
const listeners = new Set<() => void>();
let started = false;
const last: Record<number, { t: number; done: number }> = {};

function emit() {
  for (const l of listeners) l();
  void taskbar();
}

function update(id: number, patch: Partial<Download>) {
  list = list.map((d) => (d.id === id ? { ...d, ...patch } : d));
  emit();
}

/** Starts listening for progress (once, at start-up). */
export function initDownloads() {
  if (started) return;
  started = true;
  (Object.keys(EVENT) as Channel[]).forEach((ch) => {
    listen<{ label: string; done: number; total: number | null }>(EVENT[ch], (e) => {
      // The newest running download on that channel is the one reporting.
      const d = [...list].reverse().find((x) => x.channel === ch && x.state === "running");
      if (!d) return;
      const now = Date.now();
      const prev = last[d.id];
      let rate = d.rate;
      if (prev && now > prev.t && e.payload.done >= prev.done) {
        const r = ((e.payload.done - prev.done) * 1000) / (now - prev.t);
        rate = rate ? rate * 0.8 + r * 0.2 : r;
      }
      last[d.id] = { t: now, done: e.payload.done };
      update(d.id, { label: e.payload.label, done: e.payload.done, total: e.payload.total, rate });
    }).catch(() => {});
  });
}

/** Follows a download from start to end; returns the same promise. */
export function trackDownload<T>(title: string, channel: Channel, p: Promise<T>): Promise<T> {
  const id = next++;
  list = [...list.filter((d) => d.state === "running" || Date.now() - (d.finished ?? 0) < 60_000), { id, title, channel, label: "Starting…", done: 0, total: null, started: Date.now(), rate: 0, state: "running" }];
  emit();
  p.then(
    () => update(id, { state: "done", finished: Date.now() }),
    (e) => update(id, { state: "failed", error: String(e), finished: Date.now() }),
  );
  return p;
}

export function dismissDownload(id: number) {
  list = list.filter((d) => d.id !== id);
  emit();
}

function subscribe(cb: () => void) {
  listeners.add(cb);
  return () => listeners.delete(cb);
}

export function useDownloads(): Download[] {
  return useSyncExternalStore(subscribe, () => list);
}

/** 0..1, or null when the size is not known yet. */
export function share(d: Download): number | null {
  return d.total ? Math.min(1, d.done / d.total) : null;
}

/** "about 3 min left" */
export function timeLeft(d: Download): string | null {
  if (!d.total || !d.rate || d.state !== "running") return null;
  const s = (d.total - d.done) / d.rate;
  if (!isFinite(s) || s < 0) return null;
  if (s < 60) return "under a minute left";
  if (s < 3600) return `about ${Math.round(s / 60)} min left`;
  return `about ${(s / 3600).toFixed(1)} h left`;
}

export function size(bytes: number): string {
  if (bytes >= 1e9) return `${(bytes / 1e9).toFixed(2)} GB`;
  return `${Math.round(bytes / 1e6)} MB`;
}

// The taskbar shows the overall progress, so it can be followed while the
// game is minimised or behind other windows.
let shown: string | null = null;
async function taskbar() {
  const running = list.filter((d) => d.state === "running");
  const known = running.filter((d) => d.total);
  const total = known.reduce((a, d) => a + (d.total ?? 0), 0);
  const done = known.reduce((a, d) => a + d.done, 0);
  const state = running.length === 0 ? "none" : total ? `n${Math.floor((100 * done) / total)}` : "i";
  if (state === shown) return;
  shown = state;
  try {
    const w = getCurrentWindow();
    if (running.length === 0) await w.setProgressBar({ status: ProgressBarStatus.None });
    else if (!total) await w.setProgressBar({ status: ProgressBarStatus.Indeterminate });
    else await w.setProgressBar({ status: ProgressBarStatus.Normal, progress: Math.floor((100 * done) / total) });
  } catch {
    // Not in the desktop app (browser preview): nothing to show.
  }
}
