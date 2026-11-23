import { useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";

/** Seconds without a click, key or scroll before the AI writes ahead. */
const QUIET_SECONDS = 4;
/** At most one round of writing ahead this often. */
const EVERY_SECONDS = 20;

let busy = false;
let lastRun = 0;

/**
 * Writes ahead in idle time: while the player reads a screen (a few quiet
 * seconds), the AI words the Kickfeed posts and comments still in their
 * written words, in the background lane, so they are ready before the
 * player gets there. Nothing happens with the AI off, and it never holds up
 * a click: the backend leaves this work behind anything the player asks for.
 */
export function useIdleWriting(on: boolean) {
  useEffect(() => {
    if (!on) return;
    let timer = 0;
    const arm = () => {
      window.clearTimeout(timer);
      timer = window.setTimeout(async () => {
        if (busy || document.hidden || Date.now() - lastRun < EVERY_SECONDS * 1000) return;
        busy = true;
        lastRun = Date.now();
        try {
          await invoke("ai_prewrite");
        } catch {
          // Off, resting or busy: the written words stand.
        } finally {
          busy = false;
        }
      }, QUIET_SECONDS * 1000);
    };
    const events = ["pointerdown", "keydown", "wheel"] as const;
    events.forEach((e) => window.addEventListener(e, arm, { passive: true }));
    arm();
    return () => {
      window.clearTimeout(timer);
      events.forEach((e) => window.removeEventListener(e, arm));
    };
  }, [on]);
}
