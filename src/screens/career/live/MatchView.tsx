import { useEffect, useMemo, useRef, useState, type MutableRefObject } from "react";
import type { LiveStart, PlayedMatch } from "../../../types";
import type { Pitch } from "./matchFrame";
import type { createStadium } from "./three/stadium";
import "./match-view.css";

const modes = {
  flat: "2D · Tactical",
  broadcast: "3D · Broadcast",
  touchline: "3D · Touchline",
  end: "3D · Behind goal",
  aerial: "3D · Aerial",
} as const;
type Mode = keyof typeof modes;
const preference = "fsw.match.view";

/** The existing canvas stays mounted as a transparent HUD, or takes back
 * the whole picture if WebGL is unavailable. Only the match owns the clock. */
export function useMatchView(match: LiveStart | PlayedMatch, pitch: Pitch | null, redraw: MutableRefObject<() => void>, expanded = false) {
  const [mode, setMode] = useState<Mode>(() => {
    const saved = localStorage.getItem(preference);
    return saved && Object.hasOwnProperty.call(modes, saved) ? (saved as Mode) : "flat";
  });
  const [failed, setFailed] = useState(false);
  const host = useRef<HTMLDivElement>(null);
  const [engine, setEngine] = useState<ReturnType<typeof createStadium> | null>(null);
  const enabled = mode !== "flat" && !!pitch;
  useEffect(() => {
    localStorage.setItem(preference, mode);
  }, [mode]);
  useEffect(() => {
    const el = host.current;
    if (!enabled || !pitch || !el) return;
    let cancelled = false;
    let view: ReturnType<typeof createStadium> | undefined;
    const fallback = (error: unknown) => {
      if (cancelled) return;
      console.warn("Returning to the 2D match", error);
      setFailed(true);
      setMode("flat");
    };
    const resize = new ResizeObserver(() => redraw.current());
    import("./three/stadium")
      .then(async ({ createStadium, loadStadiumArt }) => {
        const art = await loadStadiumArt();
        if (cancelled) return;
        view = createStadium(match, pitch, fallback, art);
        el.appendChild(view.canvas);
        resize.observe(el);
        setEngine(view);
      })
      .catch(fallback);
    return () => {
      cancelled = true;
      resize.disconnect();
      view?.dispose();
      setEngine(null);
    };
  }, [match, pitch, enabled, redraw, expanded]);
  const stadium = useMemo(() => {
    if (!enabled || !engine) return null;
    return { draw: engine.draw.bind(engine, mode) };
  }, [enabled, engine, mode]);
  const selector = (
    <>
      <select
        className="match-view-select"
        aria-label="Match view and camera"
        value={mode}
        onChange={(e) => {
          setFailed(false);
          setMode(e.target.value as Mode);
        }}
      >
        {Object.entries(modes).map(([key, title]) => (
          <option key={key} value={key}>
            {title}
          </option>
        ))}
      </select>
      {failed && (
        <span className="small" role="status">
          3D unavailable. Using 2D.
        </span>
      )}
      {enabled && !stadium && (
        <span role="status" className="small">
          Loading stadium…
        </span>
      )}
    </>
  );
  return { stadium, selector, layer: enabled ? <div aria-hidden="true" className="match-stadium" ref={host} /> : null };
}
