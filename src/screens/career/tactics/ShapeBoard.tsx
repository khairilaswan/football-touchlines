import { useRef, useState, type ReactNode } from "react";
import type { Slot } from "../../../types";
import { PITCH_SPOTS } from "../../../ui/pitchSpots";

/** Pitch coordinates (x up the pitch, y across) to percentages on the board. */
export const toBoard = (x: number, y: number) => ({ left: 6 + y * 88, top: 4 + (1 - x / 0.82) * 90 });
const fromBoard = (left: number, top: number) => ({ x: (1 - (top - 4) / 90) * 0.82, y: (left - 6) / 88 });
const snap = (v: number) => Math.round(v * 50) / 50;

/**
 * The team's shape on a pitch. Outfield players can be dragged to new spots
 * when `onMove` is given; arrows show where each player goes when the ball
 * changes hands.
 */
export default function ShapeBoard({
  slots,
  other,
  selected,
  onSelect,
  onMove,
  onSwap,
  onDropPlayer,
  label,
  className,
  layers,
  snapToSpots,
}: {
  /** Dropped players jump to the nearest named spot (LCB, CDM, SS...) instead of staying where they were let go. */
  snapToSpots?: boolean;
  /** Extra drawing under the players, in a 0-100 SVG box (see toBoard). */
  layers?: ReactNode;
  slots: Slot[];
  /** The spots in the other phase, for movement arrows. */
  other?: Slot[];
  selected?: number;
  onSelect?: (i: number) => void;
  onMove?: (i: number, x: number, y: number) => void;
  /** A spot dropped on another: swap the players in them. */
  onSwap?: (a: number, b: number) => void;
  /** A player dragged in from a list (dataTransfer "text/fsw-player") dropped on a spot. */
  onDropPlayer?: (i: number, id: number) => void;
  /** What to draw in each slot. */
  label: (i: number) => { body: ReactNode; tip?: string; off?: boolean };
  className?: string;
}) {
  const board = useRef<HTMLDivElement>(null);
  const [drag, setDrag] = useState<{ i: number; left: number; top: number; moved: boolean; sx: number; sy: number } | null>(null);

  const at = (e: React.PointerEvent) => {
    const r = board.current!.getBoundingClientRect();
    return { left: Math.min(100, Math.max(0, ((e.clientX - r.left) / r.width) * 100)), top: Math.min(100, Math.max(0, ((e.clientY - r.top) / r.height) * 100)) };
  };

  return (
    <div
      ref={board}
      className={`pitch-diagram shape-board ${className ?? ""}`}
      onPointerMove={(e) => {
        if (!drag) return;
        const p = at(e);
        const moved = drag.moved || Math.abs(e.clientX - drag.sx) + Math.abs(e.clientY - drag.sy) > 5;
        setDrag({ ...drag, ...p, moved });
      }}
      onPointerUp={() => {
        if (!drag) return;
        const target = drag.moved && onSwap ? slots.findIndex((s, j) => j !== drag.i && j !== 0 && Math.hypot(toBoard(s.x, s.y).left - drag.left, toBoard(s.x, s.y).top - drag.top) < 4.5) : -1;
        if (target >= 0 && onSwap) {
          onSwap(drag.i, target);
        } else if (drag.moved && onMove && snapToSpots) {
          // The nearest named spot nobody else stands on.
          const taken = (sx: number, sy: number) => slots.some((s, j) => j !== drag.i && Math.abs(s.x - sx) < 0.015 && Math.abs(s.y - sy) < 0.015);
          const spot = PITCH_SPOTS.filter((p) => p.position !== "GK" && !taken(p.x, p.y))
            .map((p) => ({ p, d: Math.hypot(toBoard(p.x, p.y).left - drag.left, toBoard(p.x, p.y).top - drag.top) }))
            .sort((a, b) => a.d - b.d)[0]?.p;
          if (spot) onMove(drag.i, spot.x, spot.y);
        } else if (drag.moved && onMove) {
          const { x, y } = fromBoard(drag.left, drag.top);
          onMove(drag.i, Math.min(0.78, Math.max(0.14, snap(x))), Math.min(0.96, Math.max(0.04, snap(y))));
        } else {
          onSelect?.(drag.i);
        }
        setDrag(null);
      }}
      onPointerLeave={() => setDrag(null)}
    >
      <div className="box own" />
      <div className="box their" />
      {other && (
        <svg className="moves" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden>
          <defs>
            <marker id="arrowhead" markerWidth="4" markerHeight="4" refX="3" refY="2" orient="auto">
              <path d="M0,0 L4,2 L0,4 z" fill="#ffffffcc" />
            </marker>
          </defs>
          {slots.map((s, i) => {
            const o = other[i];
            if (!o || i === 0) return null;
            const a = toBoard(s.x, s.y);
            const b = toBoard(o.x, o.y);
            if (Math.hypot(a.left - b.left, a.top - b.top) < 3) return null;
            return <line key={i} x1={a.left} y1={a.top} x2={b.left} y2={b.top} stroke="#ffffffaa" strokeWidth={0.6} strokeDasharray="1.5 1" markerEnd="url(#arrowhead)" vectorEffect="non-scaling-stroke" />;
          })}
        </svg>
      )}
      {layers && (
        <svg className="moves layers" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden>
          {layers}
        </svg>
      )}
      {snapToSpots && drag?.moved && (
        <svg className="moves spots" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden>
          {PITCH_SPOTS.filter((p) => p.position !== "GK").map((p) => {
            const b = toBoard(p.x, p.y);
            return <ellipse key={p.key} cx={b.left} cy={b.top} rx={1.6} ry={1.2} fill="#ffffff33" stroke="#ffffff88" strokeWidth={0.3} vectorEffect="non-scaling-stroke" />;
          })}
        </svg>
      )}
      {slots.map((s, i) => {
        const pos = drag?.i === i && drag.moved ? { left: drag.left, top: drag.top } : toBoard(s.x, s.y);
        const l = label(i);
        const draggable = !!onMove && i !== 0;
        return (
          <button
            key={i}
            className={`slot ${l.off ? "off" : ""} ${selected === i ? "selected" : ""} ${draggable ? "draggable" : ""} ${drag?.i === i && drag.moved ? "dragging" : ""}`}
            style={{ left: `${pos.left}%`, top: `${pos.top}%` }}
            onPointerDown={(e) => {
              if (!draggable) return;
              e.preventDefault();
              setDrag({ i, ...toBoard(s.x, s.y), moved: false, sx: e.clientX, sy: e.clientY });
            }}
            onClick={(e) => {
              // Pointer clicks on draggable spots are handled on release.
              if (!draggable || e.detail === 0) onSelect?.(i);
            }}
            data-tip={l.tip}
            onDragOver={onDropPlayer ? (e) => e.preventDefault() : undefined}
            onDrop={
              onDropPlayer
                ? (e) => {
                    const id = Number(e.dataTransfer.getData("text/fsw-player"));
                    if (id) onDropPlayer(i, id);
                  }
                : undefined
            }
          >
            {l.body}
          </button>
        );
      })}
    </div>
  );
}
