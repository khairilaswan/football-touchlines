import { memo } from "react";
import type { MatchEvent } from "../../../types";

/** Seconds of match time per bar in the strip. */
export const STRIP_SECONDS = 5;

/** One bar of the strip: the share of the ball the home side had, 0 to 1. */
export type StripBar = number;

const MARK: Record<string, { label: string; cls: string }> = {
  goal: { label: "Goal", cls: "goal" },
  red: { label: "Red card", cls: "red" },
  injury: { label: "Injury", cls: "injury" },
  half_time: { label: "Half-time", cls: "whistle" },
  full_time: { label: "Full time", cls: "whistle" },
};

/** The bar itself. Memoised, so the frequent picture updates do not redraw it. */
const StripView = memo(function StripView({ strip }: { strip: StripBar[] }) {
  return (
    <div className="tl-strip" aria-hidden="true">
      {strip.map((v, i) => (
        <span
          key={i}
          style={{
            background: `linear-gradient(to top, var(--bar-high) ${Math.round(v * 100)}%, var(--bar-low) ${Math.round(v * 100)}%)`,
          }}
        />
      ))}
    </div>
  );
});

/**
 * A timeline of the match so far: the bar under the pitch shows who had the
 * ball at each moment, and the marks show goals, cards and injuries. Drag the
 * knob or click a mark to go back to any point already played.
 */
export default function Timeline({
  frame,
  total,
  events,
  strip,
  home,
  away,
  minuteAt,
  onSeek,
}: {
  frame: number;
  total: number;
  events: MatchEvent[];
  strip: StripBar[];
  home: string;
  away: string;
  minuteAt: (frame: number) => string;
  onSeek: (frame: number) => void;
}) {
  const last = Math.max(1, total - 1);
  const pct = (f: number) => `${Math.min(100, Math.max(0, (f / last) * 100))}%`;
  const marks = events.filter((e) => MARK[e.kind.type] && e.frame <= last && e.frame > 0);
  // Chances: shots on target or with a fair chance of going in, leaving out
  // the ones that were goals (a goal comes a moment after its shot).
  const goals = events.filter((e) => e.kind.type === "goal");
  const chances = events.filter((e) => {
    if (e.kind.type !== "shot" || e.frame > last || e.frame <= 0) return false;
    if (!e.kind.on_target && e.kind.xg < 0.12) return false;
    return !goals.some((g) => g.team === e.team && g.frame >= e.frame && g.frame - e.frame < 80);
  });
  return (
    <div className="timeline" aria-label="Match timeline">
      <div className="tl-marks">
        {chances.map((e, i) => {
          const big = e.kind.type === "shot" && e.kind.xg >= 0.25;
          const label = big ? "Big chance" : "Chance";
          return (
            <button
              key={`c-${e.frame}-${i}`}
              className={`tl-chance side-${e.team}${big ? " big" : ""}`}
              style={{ left: pct(e.frame) }}
              data-tip={`${minuteAt(e.frame)} ${label} · ${e.team === 0 ? home : away}`}
              onClick={() => onSeek(Math.max(0, e.frame - 30))}
              aria-label={`${label} for ${e.team === 0 ? home : away} at ${minuteAt(e.frame)}`}
            />
          );
        })}
        {marks.map((e, i) => {
          const m = MARK[e.kind.type];
          const who = e.kind.type === "goal" ? ` · ${e.team === 0 ? home : away}` : "";
          return (
            <button
              key={`${e.frame}-${i}`}
              className={`tl-mark tl-${m.cls}`}
              style={{ left: pct(e.frame) }}
              data-tip={`${minuteAt(e.frame)} ${m.label}${who}`}
              onClick={() => onSeek(e.frame)}
              aria-label={`${m.label} at ${minuteAt(e.frame)}`}
            >
              {e.kind.type === "goal" ? "\u26BD" : null}
            </button>
          );
        })}
      </div>
      <div className="tl-track">
        <StripView strip={strip} />
        <span className="tl-knob" style={{ left: pct(frame) }} />
        <input
          type="range"
          className="tl-range"
          min={0}
          max={last}
          step={1}
          value={Math.min(last, Math.round(frame))}
          aria-label="Move through the match"
          aria-valuetext={minuteAt(frame)}
          onChange={(e) => onSeek(Number(e.target.value))}
        />
      </div>
      <div className="tl-foot muted small">
        <span>0'</span>
        <span>{minuteAt(frame)}</span>
        <span>{minuteAt(last)}</span>
      </div>
    </div>
  );
}
