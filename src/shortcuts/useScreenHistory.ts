import { type MutableRefObject, useCallback, useEffect, useRef, useState } from "react";

/** Where the player is: a screen, plus a player profile or club page on top. */
export interface Place<T extends string> {
  tab: T;
  player: number | null;
  club: number | null;
}

interface Entry<T extends string> extends Place<T> {
  /** How far down the screen was scrolled. */
  scroll: number;
}

const same = <T extends string>(a: Place<T>, b: Place<T>) => a.tab === b.tab && a.player === b.player && a.club === b.club;
const LIMIT = 50;

/**
 * Back and forward through the screens and pages the player has seen, so
 * leaving one by mistake can be undone. `scroller` is the element whose
 * scroll position is kept for each step.
 */
export function useScreenHistory<T extends string>(place: Place<T>, apply: (p: Place<T>) => void, scroller: () => HTMLElement | null) {
  const back = useRef<Entry<T>[]>([]);
  const fwd = useRef<Entry<T>[]>([]);
  const last = useRef<Place<T>>(place);
  const travelling = useRef(false);
  const restore = useRef<number | null>(null);
  const scrollNow = useRef(0);
  const [, bump] = useState(0);
  /** The place just left, for the Undo prompt; null once it has been dismissed. */
  const [left, setLeft] = useState<Place<T> | null>(null);

  // Remember the scroll position as it changes, because by the time the
  // place changes the old screen is already gone.
  useEffect(() => {
    const el = scroller();
    if (!el) return;
    const onScroll = () => {
      scrollNow.current = el.scrollTop;
    };
    el.addEventListener("scroll", onScroll, { passive: true });
    return () => el.removeEventListener("scroll", onScroll);
  });

  useEffect(() => {
    if (same(place, last.current)) return;
    const prev = last.current;
    if (travelling.current) {
      travelling.current = false;
    } else {
      back.current.push({ ...last.current, scroll: scrollNow.current });
      if (back.current.length > LIMIT) back.current.shift();
      fwd.current = [];
      // Opening a profile on top of a screen is not leaving it; changing
      // screen or closing the profile is.
      const closed = (prev.player !== null && place.player === null) || (prev.club !== null && place.club === null);
      setLeft(place.tab !== prev.tab || closed ? prev : null);
    }
    last.current = place;
    // Restore the scroll position once the screen has drawn its content.
    const el = scroller();
    const target = restore.current;
    restore.current = null;
    if (el) {
      if (target === null) {
        // A new screen starts at the top; a profile opening or closing on top
        // of the same screen leaves it where it was.
        if (place.tab !== prev.tab) el.scrollTop = 0;
      } else {
        let tries = 0;
        const step = () => {
          el.scrollTop = target;
          if (Math.abs(el.scrollTop - target) > 2 && tries++ < 20) window.setTimeout(step, 50);
        };
        step();
      }
      scrollNow.current = el.scrollTop;
    }
    bump((n) => n + 1);
  }, [place.tab, place.player, place.club]); // eslint-disable-line react-hooks/exhaustive-deps

  const go = useCallback(
    (from: MutableRefObject<Entry<T>[]>, to: MutableRefObject<Entry<T>[]>) => {
      const target = from.current.pop();
      if (!target) return false;
      to.current.push({ ...last.current, scroll: scrollNow.current });
      travelling.current = true;
      restore.current = target.scroll;
      setLeft(null);
      apply(target);
      return true;
    },
    [apply],
  );

  return {
    back: () => go(back, fwd),
    forward: () => go(fwd, back),
    canBack: back.current.length > 0,
    canForward: fwd.current.length > 0,
    /** The place just left, until the prompt is dismissed or used. */
    left,
    dismiss: () => setLeft(null),
  };
}
