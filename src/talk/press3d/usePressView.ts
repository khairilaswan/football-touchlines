import { useEffect, useState } from "react";
import { api } from "../../api";
import { shortOfMemory } from "../../screens/career/live/openingView";
import { isSoftwareRenderer } from "../../screens/career/live/softwareGl";
import { presets, savedQuality, type Quality } from "../../screens/career/live/three/quality";
import { openingPressView, PRESS_VIEW, savedPressView, savePressView, type PressView } from "./plan";

/** How long the chat waits to hear how much memory there is. */
const PATIENCE = 1500;

const opening = (key: string) => savedPressView(localStorage.getItem(key)) ?? (isSoftwareRenderer() ? "text" : null);

/**
 * Whether a press conference opens in its room or as text, and how well this PC can draw it beside its AI.
 * The office asks the same with a `key` of its own.
 */
export function usePressView(press: boolean, key = PRESS_VIEW) {
  const [view, setView] = useState<PressView | null>(() => (press ? opening(key) : "text"));
  const [quality, setQuality] = useState<Quality>(() => savedQuality(localStorage.getItem("fsw.match.quality"), navigator.hardwareConcurrency));
  const [ready, setReady] = useState(!press);
  const [trouble, setTrouble] = useState<"lost" | "slow" | null>(null);
  const [round, setRound] = useState(0);
  useEffect(() => {
    if (!press) return;
    // A chat learns only later that it is in the office.
    setView(opening(key));
    setReady(false);
    let gone = false;
    const late = new Promise<null>((resolve) => setTimeout(resolve, PATIENCE, null));
    void Promise.race([api.aiResources().catch(() => null), late]).then((report) => {
      if (gone) return;
      const plan = report?.allocation;
      const limit = plan?.quality;
      if (limit && limit !== "manual") setQuality((own) => (presets[limit].detail < presets[own].detail ? limit : own));
      setView((own) => openingPressView(own, false, shortOfMemory(plan)));
      setReady(true);
    });
    return () => {
      gone = true;
    };
  }, [press, key]);
  return {
    /** Null until it is known. */
    view: ready || view === "text" ? view : null,
    quality,
    trouble,
    /** Another number means another room. */
    round,
    show(next: PressView) {
      setTrouble(null);
      setView(next);
      savePressView(next, key);
    },
    /** The words go on without the picture. What the player chose stays chosen. */
    lost() {
      setTrouble("lost");
      setView("text");
    },
    slow: () => setTrouble("slow"),
    again: () => setRound((n) => n + 1),
  };
}
