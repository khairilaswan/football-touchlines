import { ReactNode, useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";

/**
 * Shows a small card when the pointer rests on `children` (or it has focus).
 * The card is rendered on demand, so it can fetch its own data.
 */
export default function HoverCard({ children, card, delay = 400, className }: { children: ReactNode; card: () => ReactNode; delay?: number; className?: string }) {
  const [pos, setPos] = useState<{ x: number; y: number; flip: boolean } | null>(null);
  const ref = useRef<HTMLSpanElement>(null);
  const timer = useRef<number>();

  useEffect(() => () => window.clearTimeout(timer.current), []);

  const open = () => {
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => {
      const r = ref.current?.getBoundingClientRect();
      if (!r) return;
      const flip = r.bottom + 260 > window.innerHeight;
      setPos({ x: Math.min(window.innerWidth - 320, Math.max(8, r.left)), y: flip ? r.top - 6 : r.bottom + 6, flip });
    }, delay);
  };
  const close = () => {
    window.clearTimeout(timer.current);
    setPos(null);
  };

  return (
    <span ref={ref} className={`hover-anchor ${className ?? ""}`} onMouseEnter={open} onMouseLeave={close} onFocus={open} onBlur={close} onClick={close}>
      {children}
      {pos &&
        createPortal(
          <div className={`hover-card ${pos.flip ? "flip" : ""}`} style={{ left: pos.x, top: pos.y }}>
            {card()}
          </div>,
          document.body,
        )}
    </span>
  );
}
