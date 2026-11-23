import { useEffect, useRef, useState } from "react";

/**
 * One floating tooltip for the whole app: any element with a `data-tip`
 * attribute shows it on hover or keyboard focus. Being fixed-position, it is
 * never clipped by scrolling tables or panels.
 */
export default function Tooltips() {
  const [tip, setTip] = useState<{ text: string; x: number; y: number; below: boolean } | null>(null);
  const timer = useRef<number>();

  useEffect(() => {
    const show = (e: Event) => {
      if (document.documentElement.dataset.tips === "off") return;
      const el = (e.target as HTMLElement | null)?.closest?.("[data-tip]") as HTMLElement | null;
      window.clearTimeout(timer.current);
      if (!el) {
        setTip(null);
        return;
      }
      const text = el.dataset.tip ?? "";
      if (!text) return;
      timer.current = window.setTimeout(() => {
        const r = el.getBoundingClientRect();
        const below = r.top < 90;
        setTip({ text, x: Math.min(window.innerWidth - 150, Math.max(150, r.left + r.width / 2)), y: below ? r.bottom + 8 : r.top - 8, below });
      }, 250);
    };
    const hide = () => {
      window.clearTimeout(timer.current);
      setTip(null);
    };
    document.addEventListener("mouseover", show);
    document.addEventListener("focusin", show);
    document.addEventListener("mousedown", hide);
    document.addEventListener("scroll", hide, true);
    return () => {
      document.removeEventListener("mouseover", show);
      document.removeEventListener("focusin", show);
      document.removeEventListener("mousedown", hide);
      document.removeEventListener("scroll", hide, true);
    };
  }, []);

  if (!tip) return null;
  return (
    <div className={`tooltip ${tip.below ? "below" : ""}`} style={{ left: tip.x, top: tip.y }} role="tooltip">
      {tip.text}
    </div>
  );
}
