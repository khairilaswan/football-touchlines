import { useEffect, useRef, useState } from "react";

/**
 * Long lists draw only what is near the screen: the first `step` rows, then
 * the next `step` each time the end of the list scrolls into view. Rows can
 * be any height (unlike a fixed-height virtual list), and a list that gets a
 * new filter or sort starts small again.
 *
 *   const [shown, more] = useGrow(rows);
 *   return <>{shown.map(...)}{more}</>;
 *
 * Inside a table body, pass `as: "tr"` so the marker row is valid there.
 * `reset` names the list (say its filter and sort): when it changes the list
 * starts small again. Without it, a new length or first row does that.
 */
export function useGrow<T>(items: T[], opts: { step?: number; as?: "div" | "tr"; reset?: unknown } = {}): [T[], React.ReactNode] {
  const { step = 120, as = "div" } = opts;
  const [count, setCount] = useState(step);
  const marker = useRef<HTMLElement | null>(null);
  // A new list (filter, sort, search) starts again from the top.
  // (Keyed on length and first row, so a parent that rebuilds the same list
  // on every render does not keep shrinking it.)
  const first = "reset" in opts ? opts.reset : items[0];
  useEffect(() => setCount(step), [items.length, first, step]);
  const more = count < items.length;
  useEffect(() => {
    const el = marker.current;
    if (!more || !el) return;
    const io = new IntersectionObserver(
      (seen) => {
        if (seen.some((e) => e.isIntersecting)) setCount((n) => n + step);
      },
      // Start drawing a screen ahead, so scrolling never meets a blank.
      { rootMargin: "800px 0px" },
    );
    io.observe(el);
    return () => io.disconnect();
  }, [more, count, step]);
  const left = items.length - count;
  const tail = !more ? null : as === "tr" ? (
    <tr ref={(e) => { marker.current = e; }} className="grow-more" aria-hidden>
      <td colSpan={99} className="muted small">{left} more</td>
    </tr>
  ) : (
    <div ref={(e) => { marker.current = e; }} className="grow-more muted small" aria-hidden>
      {left} more
    </div>
  );
  return [more ? items.slice(0, count) : items, tail];
}
