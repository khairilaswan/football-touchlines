import { RefObject, useEffect, useLayoutEffect, useRef, useState } from "react";
import { motionReduced } from "./prefs";

/*
  Small, shared animation helpers. Everything here is short (under half a
  second), never changes the size of anything (so tabs and dialogs keep their
  size), and switches off with Options > Look and feel > Animations or the
  computer's own "reduce motion" setting. CSS animations live in motion.css.
*/

/** Fade elements in (opacity only, so nothing fixed inside them moves). */
export function fadeIn(els: Element[], ms = 170) {
  if (motionReduced()) return;
  for (const el of els) {
    if (!(el instanceof HTMLElement) || typeof el.animate !== "function") continue;
    el.animate([{ opacity: 0.25 }, { opacity: 1 }], { duration: ms, easing: "ease-out" });
  }
}

/**
 * Fades a screen's content in each time `key` changes (not on first show).
 * Used for the main content when you move between screens.
 */
export function useScreenFade(ref: RefObject<HTMLElement | null>, key: unknown) {
  const first = useRef(true);
  useLayoutEffect(() => {
    if (first.current) {
      first.current = false;
      return;
    }
    const el = ref.current;
    if (el) fadeIn(Array.from(el.children), 190);
  }, [key]);
}

const ease = (t: number) => 1 - Math.pow(1 - t, 3);

/**
 * A number that counts up (or down) to `value`: from 0 the first time it is
 * shown, then from the old value when it changes. Whole numbers stay whole.
 */
export function useCountUp(value: number, ms = 650): number {
  const [shown, setShown] = useState(() => (motionReduced() || !Number.isFinite(value) ? value : 0));
  const from = useRef(shown);
  const showing = useRef(shown);
  useEffect(() => {
    if (motionReduced() || !Number.isFinite(value) || showing.current === value) {
      showing.current = value;
      setShown(value);
      return;
    }
    from.current = showing.current;
    const start = performance.now();
    const whole = Number.isInteger(value) && Number.isInteger(from.current);
    let id = 0;
    const step = (now: number) => {
      const t = Math.min(1, (now - start) / ms);
      let v = from.current + (value - from.current) * ease(t);
      if (whole) v = Math.round(v);
      if (t >= 1) v = value;
      showing.current = v;
      setShown(v);
      if (t < 1) id = requestAnimationFrame(step);
    };
    id = requestAnimationFrame(step);
    return () => cancelAnimationFrame(id);
  }, [value, ms]);
  return shown;
}

/** `<CountUp value={balance} format={money} />` */
export function CountUp({ value, format, ms }: { value: number; format?: (v: number) => string; ms?: number }) {
  const v = useCountUp(value, ms);
  return <>{format ? format(v) : String(v)}</>;
}

/**
 * True for a moment each time `value` changes (not on first show): put it in
 * a class name to play a one-off CSS flash, such as the score after a goal.
 */
export function useBump(value: unknown, ms = 900): boolean {
  const [on, setOn] = useState(false);
  const first = useRef(true);
  useEffect(() => {
    if (first.current) {
      first.current = false;
      return;
    }
    if (motionReduced()) return;
    setOn(false);
    const a = requestAnimationFrame(() => setOn(true));
    const t = window.setTimeout(() => setOn(false), ms);
    return () => {
      cancelAnimationFrame(a);
      window.clearTimeout(t);
    };
  }, [value, ms]);
  return on;
}
