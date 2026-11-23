import { useEffect, useRef, useState } from "react";
import { fmt } from "./api";
import type { Knob } from "./types";

/**
 * A slider and a number box for one knob. The slider sends after a short
 * pause; the box sends on Enter or when it loses focus. Escape puts the
 * box back to the live value.
 */
export default function NumberEditor({ knob, onSet, compact }: { knob: Knob; onSet: (v: number) => Promise<void> | void; compact?: boolean }) {
  const [text, setText] = useState(String(knob.value));
  const [slide, setSlide] = useState(knob.value);
  const timer = useRef<number | null>(null);
  useEffect(() => {
    setText(String(knob.value));
    setSlide(knob.value);
  }, [knob.value]);

  const send = (v: number) => {
    if (!Number.isFinite(v) || v === knob.value) return;
    void onSet(v);
  };
  const commit = () => {
    const v = Number(text.replace(/,/g, ""));
    if (!Number.isFinite(v) || text.trim() === "") {
      setText(String(knob.value));
      return;
    }
    send(v);
  };
  const onSlide = (v: number) => {
    setSlide(v);
    setText(String(v));
    if (timer.current) window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => send(v), 220);
  };
  // The default's place on the slider, as a tick.
  const span = knob.max - knob.min || 1;
  const tick = Math.min(100, Math.max(0, ((knob.default - knob.min) / span) * 100));
  return (
    <div className={`ds-editor ${compact ? "compact" : ""}`} onClick={(e) => e.stopPropagation()}>
      <div className="ds-slider">
        <input
          type="range"
          min={knob.min}
          max={knob.max}
          step={knob.step}
          value={slide}
          onChange={(e) => onSlide(Number(e.target.value))}
          aria-label={`${knob.label} slider`}
          data-tip={`Range ${fmt(knob.min, knob.num)} to ${fmt(knob.max, knob.num)}`}
        />
        <span className="ds-default-tick" style={{ left: `${tick}%` }} data-tip={`Default ${fmt(knob.default, knob.num)}`} />
      </div>
      <input
        className={`ds-value ${knob.changed ? "changed" : ""}`}
        value={text}
        inputMode="decimal"
        onChange={(e) => setText(e.target.value)}
        onBlur={commit}
        onKeyDown={(e) => {
          if (e.key === "Enter") (e.target as HTMLInputElement).blur();
          if (e.key === "Escape") {
            setText(String(knob.value));
            e.preventDefault();
          }
          if (e.key === "ArrowUp" || e.key === "ArrowDown") {
            e.preventDefault();
            const n = Number(text) + (e.key === "ArrowUp" ? 1 : -1) * knob.step * (e.shiftKey ? 10 : 1);
            const v = Math.min(knob.max, Math.max(knob.min, Number(n.toPrecision(10))));
            setText(String(v));
            send(v);
          }
        }}
        aria-label={knob.label}
      />
    </div>
  );
}
