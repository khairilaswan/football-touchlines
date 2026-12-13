import { ResourceMonitor, useMatchResources } from "./ResourceMonitor";
import { useEffect, useMemo, useRef, useState, type MutableRefObject } from "react";
import type { LiveStart, PlayedMatch } from "../../../types";
import type { Pitch } from "./matchFrame";
import type { createStadium } from "./three/stadium";
import { presets, savedQuality, type Quality } from "./three/quality";
import "./match-view.css";

const modes = {
  flat: "2D · Tactical",
  director: "3D · TV director",
  broadcast: "3D · Broadcast",
  follow: "3D · Player cam",
  goalLine: "3D · Goal line",
  touchline: "3D · Touchline",
  end: "3D · Behind goal",
  aerial: "3D · Aerial",
} as const;
type Mode = keyof typeof modes;
const qualityKey = "fsw.match.quality";
const preference = "fsw.match.view";

/** The existing canvas stays mounted as a transparent HUD, or takes back
 * the whole picture if WebGL is unavailable. Only the match owns the clock. */
export function useMatchView(match: LiveStart | PlayedMatch, pitch: Pitch | null, redraw: MutableRefObject<() => void>, expanded = false) {
  const [mode, setMode] = useState<Mode>(() => {
    const saved = localStorage.getItem(preference);
    return saved && Object.hasOwnProperty.call(modes, saved) ? (saved as Mode) : "flat";
  });
  const [requested, setQuality] = useState<Quality>(() => savedQuality(localStorage.getItem(qualityKey), navigator.hardwareConcurrency));
  const [failed, setFailed] = useState(false);
  const host = useRef<HTMLDivElement>(null);
  const [engine, setEngine] = useState<Awaited<ReturnType<typeof createStadium>> | null>(null);
  const enabled = mode !== "flat" && !!pitch;
  const live = !("outcome" in match);
  const { ready, plan, pressure } = useMatchResources(live ? "live" : enabled ? "replay" : null);
  const limit = pressure ? "low" : plan?.quality;
  const quality = limit && limit !== "manual" && presets[limit].detail < presets[requested].detail ? limit : requested;
  useEffect(() => {
    localStorage.setItem(preference, mode);
  }, [mode]);
  useEffect(() => {
    const el = host.current;
    if (!ready || !enabled || !pitch || !el) return;
    const controller = new AbortController();
    let cancelled = false;
    let view: Awaited<ReturnType<typeof createStadium>> | undefined;
    const fallback = (error: unknown) => {
      if (cancelled) return;
      console.warn("Returning to the 2D match", error);
      setFailed(true);
      setMode("flat");
    };
    const resize = new ResizeObserver(() => redraw.current());
    import("./three/stadium")
      .then(async ({ createStadium }) => {
        if (cancelled) return;
        view = await createStadium(match, pitch, fallback, quality, controller.signal);
        if (cancelled) {
          view.dispose();
          return;
        }
        el.appendChild(view.canvas);
        resize.observe(el);
        setEngine(view);
      })
      .catch(fallback);
    return () => {
      cancelled = true;
      controller.abort();
      resize.disconnect();
      view?.dispose();
      setEngine(null);
    };
  }, [match, pitch, enabled, redraw, expanded, quality, ready]);
  const stadium = useMemo(() => {
    if (!enabled || !engine) return null;
    return { mode, draw: engine.draw.bind(engine, mode) };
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
      {mode !== "flat" && (
        <select
          className="match-quality-select"
          aria-label="3D graphics quality"
          title={
            quality !== requested
              ? "Reduced to reserve memory. Your preferred quality is saved. Select Custom in AI settings to override."
              : "3D graphics quality"
          }
          value={quality}
          onChange={(e) => {
            const value = e.currentTarget.value as Quality;
            localStorage.setItem(qualityKey, value);
            setQuality(value);
          }}
        >
          {Object.entries(presets).map(([key, q]) => (
            <option key={key} value={key}>
              {q.label}
              {key === quality && quality !== requested ? " (auto)" : ""}
            </option>
          ))}
        </select>
      )}
      {(live || enabled) && <ResourceMonitor engine={engine} pressure={pressure} />}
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
