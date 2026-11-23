import { ReactNode, useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";

const PAD = 8;

/**
 * Shows a small card when the pointer rests on `children` (or it has focus).
 * Measures the rendered card with ResizeObserver and strictly clamps its
 * position inside the viewport so popups never clip off-screen.
 */
export default function HoverCard({ children, card, delay = 400, className }: { children: ReactNode; card: () => ReactNode; delay?: number; className?: string }) {
  const [openNow, setOpenNow] = useState(false);
  const [pos, setPos] = useState<{ x: number; y: number } | null>(null);
  const anchorRef = useRef<HTMLSpanElement>(null);
  const cardRef = useRef<HTMLDivElement>(null);
  const timer = useRef<number>();

  useEffect(() => () => window.clearTimeout(timer.current), []);

  const reposition = () => {
    const a = anchorRef.current?.getBoundingClientRect();
    if (!a) return;
    const c = cardRef.current?.getBoundingClientRect();
    const w = c ? c.width : 300;
    const h = c ? c.height : 320;
    const vw = window.innerWidth;
    const vh = window.innerHeight;
    let x = a.left;
    if (x + w + PAD > vw) x = vw - w - PAD;
    if (x < PAD) x = PAD;
    // Prefer below the anchor; flip above if below clips; strictly clamp within [PAD, vh - h - PAD].
    let y = a.bottom + 6;
    if (y + h + PAD > vh) {
      const above = a.top - h - 6;
      y = above >= PAD ? above : Math.max(PAD, vh - h - PAD);
    }
    setPos({ x: Math.round(x), y: Math.round(y) });
  };

  useLayoutEffect(() => {
    if (!openNow) return;
    reposition();
    const el = cardRef.current;
    if (!el || typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(() => reposition());
    ro.observe(el);
    window.addEventListener("resize", reposition);
    return () => {
      ro.disconnect();
      window.removeEventListener("resize", reposition);
    };
  }, [openNow]);

  const open = () => {
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => {
      setOpenNow(true);
      const a = anchorRef.current?.getBoundingClientRect();
      if (a) {
        const vw = window.innerWidth;
        const vh = window.innerHeight;
        const x = Math.min(vw - 308, Math.max(PAD, a.left));
        const y = a.bottom + 340 > vh ? Math.max(PAD, a.top - 340) : a.bottom + 6;
        setPos({ x: Math.round(x), y: Math.round(y) });
      }
    }, delay);
  };
  const close = () => {
    window.clearTimeout(timer.current);
    setOpenNow(false);
    setPos(null);
  };

  return (
    <span ref={anchorRef} className={`hover-anchor ${className ?? ""}`} onMouseEnter={open} onMouseLeave={close} onFocus={open} onBlur={close} onClick={close}>
      {children}
      {openNow &&
        pos &&
        createPortal(
          <div ref={cardRef} className="hover-card" style={{ left: pos.x, top: pos.y }}>
            {card()}
          </div>,
          document.body,
        )}
    </span>
  );
}
