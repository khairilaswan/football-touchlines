import { useEffect } from "react";
import { studioApi } from "../studio/api";
import { kickfeedApi } from "./api";

let running = false;

/**
 * After Continue moves the day on: the AI words the day's important posts,
 * then the image studio draws the automatic photos, one at a time and only
 * when it is free. Everything runs in the background; failures just wait for
 * the next day.
 */
async function run() {
  if (running) return;
  running = true;
  try {
    await kickfeedApi.words().catch(() => null);
    const queue = await kickfeedApi.queue().catch(() => [] as number[]);
    for (const id of queue) {
      const job = await studioApi.job().catch(() => null);
      if (job) break; // the studio is busy with something you asked for
      try {
        await kickfeedApi.draw(id, true);
      } catch {
        break;
      }
    }
  } finally {
    running = false;
  }
}

/** Runs the Kickfeed background work each time the in-game date changes. */
export function useKickfeedRunner(date: string, enabled: boolean) {
  useEffect(() => {
    if (!enabled) return;
    const t = window.setTimeout(run, 1500);
    return () => window.clearTimeout(t);
  }, [date, enabled]);
}
