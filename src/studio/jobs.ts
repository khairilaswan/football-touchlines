import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { studioApi } from "./api";
import type { StudioDone, StudioJob } from "./types";

/**
 * The picture being drawn in the background, shared by every screen: the
 * studio shows it on its stage, and the corner card shows it while the
 * player carries on with the game.
 */
let current: StudioJob | null = null;
const subs = new Set<(j: StudioJob | null) => void>();
let wired = false;
let sawEvent = false;

function set(j: StudioJob | null) {
  current = j;
  subs.forEach((f) => f(j));
}

function wire() {
  if (wired) return;
  wired = true;
  listen<StudioJob>("studio-progress", (e) => {
    sawEvent = true;
    set(e.payload);
  }).catch(() => {});
  listen<StudioDone>("studio-done", () => {
    sawEvent = true;
    set(null);
  }).catch(() => {});
  studioApi
    .job()
    .then((j) => {
      if (!sawEvent) set(j);
    })
    .catch(() => {});
}

export function useStudioJob(): StudioJob | null {
  const [j, setJ] = useState<StudioJob | null>(current);
  useEffect(() => {
    wire();
    subs.add(setJ);
    setJ(current);
    return () => {
      subs.delete(setJ);
    };
  }, []);
  return j;
}

/**
 * How far along, 0 to 100. Loading the model is the first tenth, drawing
 * the steps most of it and saving the last bit; several variations share
 * the bar evenly.
 */
export function jobPercent(j: StudioJob): number {
  const frac = j.total > 0 ? j.done / j.total : 0;
  const inPicture = j.phase === "loading" ? 0.1 * frac : j.phase === "drawing" ? 0.1 + 0.85 * frac : 0.95 + 0.05 * frac;
  const all = (j.picture - 1 + inPicture) / Math.max(1, j.pictures);
  return Math.max(2, Math.min(100, Math.round(all * 100)));
}

const clock = (secs: number) => `${Math.floor(secs / 60)}:${String(secs % 60).padStart(2, "0")}`;

/** "Step 5 of 20 · about 0:48 left", "Loading the model". */
export function jobStatus(j: StudioJob): string {
  const which = j.pictures > 1 ? `Picture ${j.picture} of ${j.pictures} · ` : "";
  if (j.phase === "loading") return `${which}Loading the model`;
  if (j.phase === "finishing") return `${which}Finishing off`;
  const left = j.eta_secs !== null ? ` · about ${clock(j.eta_secs)} left` : "";
  return `${which}Step ${j.done} of ${j.total}${left}`;
}

/** Seconds since the job started. */
export function jobElapsed(j: StudioJob, now = Date.now()): number {
  return Math.max(0, Math.round(now / 1000 - j.started));
}

export { clock as jobClock };
