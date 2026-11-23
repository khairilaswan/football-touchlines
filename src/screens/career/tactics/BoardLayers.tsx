import type { ChemistryLink, Partnership, RoleEntry, Slot } from "../../../types";
import { toBoard } from "./ShapeBoard";

/** Where an arrow (forward, outward) from a spot ends, in pitch fractions. */
function arrowEnd(s: Slot, forward: number, outward: number) {
  // Outward is towards the near touchline; a central spot has no near side,
  // so its sideways movement is drawn to the right.
  const side = Math.abs(s.y - 0.5) < 0.04 ? 1 : s.y < 0.5 ? -1 : 1;
  return { x: Math.max(0.02, Math.min(0.86, s.x + forward)), y: Math.max(0.03, Math.min(0.97, s.y + outward * side)) };
}

/**
 * Movement arrows for each spot's role: solid gold arrows for what the role
 * does with the ball, dashed red ones for its movement without it.
 */
export function RoleArrows({ slots, roles, phase, selected }: { slots: Slot[]; roles: (RoleEntry | undefined)[]; phase: "ball" | "def"; selected?: number }) {
  return (
    <>
      <defs>
        <marker id="role-arrow-ball" markerWidth="4" markerHeight="4" refX="3" refY="2" orient="auto">
          <path d="M0,0 L4,2 L0,4 z" fill="var(--move-ball, #ffd25e)" />
        </marker>
        <marker id="role-arrow-def" markerWidth="4" markerHeight="4" refX="3" refY="2" orient="auto">
          <path d="M0,0 L4,2 L0,4 z" fill="var(--move-def, #ff8a7a)" />
        </marker>
      </defs>
      {slots.map((s, i) =>
        (roles[i]?.arrows ?? [])
          .filter(([, , kind]) => kind === phase)
          .map(([f, o, kind], j) => {
            const a = toBoard(s.x, s.y);
            const e = arrowEnd(s, f, o);
            const b = toBoard(e.x, e.y);
            // Start a little off the badge so the arrow is not hidden under it.
            const len = Math.hypot(b.left - a.left, b.top - a.top) || 1;
            const start = { left: a.left + ((b.left - a.left) / len) * 3.2, top: a.top + ((b.top - a.top) / len) * 3.2 };
            if (len < 4) return null;
            return (
              <line
                key={`${i}-${j}`}
                className={`role-move ${kind} ${selected === i ? "selected" : ""}`}
                x1={start.left}
                y1={start.top}
                x2={b.left}
                y2={b.top}
                strokeDasharray={kind === "def" ? "1.6 1" : undefined}
                markerEnd={`url(#role-arrow-${kind})`}
                vectorEffect="non-scaling-stroke"
              />
            );
          }),
      )}
    </>
  );
}

/** Lines between spots: good role pairings, clashes and partnerships. */
export function LinkLines({ slots, links, partnerships, showChemistry, showPartners }: { slots: Slot[]; links: ChemistryLink[]; partnerships: Partnership[]; showChemistry: boolean; showPartners: boolean }) {
  const line = (a: number, b: number, cls: string, key: string, title: string) => {
    const sa = slots[a];
    const sb = slots[b];
    if (!sa || !sb) return null;
    const p = toBoard(sa.x, sa.y);
    const q = toBoard(sb.x, sb.y);
    return (
      <line key={key} className={cls} x1={p.left} y1={p.top} x2={q.left} y2={q.top} vectorEffect="non-scaling-stroke">
        <title>{title}</title>
      </line>
    );
  };
  return (
    <>
      {showChemistry && links.map((l, k) => line(l.a, l.b, `chem-link ${l.good ? "good" : "bad"}`, `c${k}`, l.text))}
      {showPartners && partnerships.map((p, k) => line(p.a, p.b, "partner-link", `p${k}`, "Partnership"))}
    </>
  );
}
