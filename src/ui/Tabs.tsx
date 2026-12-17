import { useLayoutEffect, useRef } from "react";
import { InHeader } from "./HeaderSlot";
import { fadeIn } from "./motion";

export type TabDef<K extends string> = [K, string, (string | number)?, string?];

/**
 * A row of tabs: [key, label, optional badge, optional tooltip].
 * `header` moves the row into the game header under the screen title, the way
 * a screen's own sections sit there in the manager layout.
 *
 * The underline slides to the chosen tab and the new tab's content fades in.
 * Neither changes any size: a dialog with tabs keeps its height.
 */
export default function Tabs<K extends string>({
  tabs,
  value,
  onChange,
  small,
  header,
  variant = "default",
}: {
  tabs: TabDef<K>[];
  value: K;
  onChange: (k: K) => void;
  small?: boolean;
  header?: boolean;
  variant?: "default" | "underline";
}) {
  const list = useRef<HTMLDivElement>(null);
  const ink = useRef<HTMLSpanElement>(null);
  const shown = useRef<K | null>(null);

  // Slide the underline under the active tab (and follow it when the row resizes).
  useLayoutEffect(() => {
    const row = list.current;
    const bar = ink.current;
    if (!row || !bar) return;
    const place = () => {
      const active = row.querySelector<HTMLElement>("button.active");
      if (!active) {
        bar.style.opacity = "0";
        return;
      }
      bar.style.opacity = "1";
      bar.style.width = `${active.offsetWidth}px`;
      bar.style.transform = `translate(${active.offsetLeft}px, ${active.offsetTop + active.offsetHeight - 2}px)`;
    };
    place();
    const ro = typeof ResizeObserver === "function" ? new ResizeObserver(place) : null;
    ro?.observe(row);
    return () => ro?.disconnect();
  }, [value, tabs.length]);

  // Fade the new tab's content in.
  useLayoutEffect(() => {
    const before = shown.current;
    shown.current = value;
    if (before === null || before === value) return;
    const row = list.current;
    if (!row) return;
    if (header) {
      const main = document.querySelector("main.content");
      if (main) fadeIn(Array.from(main.children));
      return;
    }
    const after: Element[] = [];
    for (let el = row.nextElementSibling; el; el = el.nextElementSibling) after.push(el);
    fadeIn(after);
  }, [value, header]);

  const row = (
    <div
      ref={list}
      className={`tabs has-ink ${small ? "small" : ""} ${header ? "header-tabs" : ""} ${variant === "underline" ? "tabs-underline" : ""}`}
      role="tablist"
    >
      {tabs.map(([key, text, badge, tip]) => (
        <button key={key} role="tab" aria-selected={value === key} className={value === key ? "active" : ""} onClick={() => onChange(key)} data-tip={tip}>
          {text}
          {badge !== undefined && badge !== "" && <span className="badge">{badge}</span>}
        </button>
      ))}
      <span ref={ink} className="tab-ink" aria-hidden />
    </div>
  );
  return header ? <InHeader>{row}</InHeader> : row;
}
