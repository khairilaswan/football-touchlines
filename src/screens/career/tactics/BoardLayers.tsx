import type { ChemistryLink, Partnership, RoleEntry, Slot } from "../../../types";
import type { PitchBoardPos } from "./pitchLayout";
import { toBoard } from "./ShapeBoard";

/** Where an arrow (forward, outward) from a spot ends, in pitch fractions. */
function arrowEnd(s: Slot, forward: number, outward: number) {
  // Outward is towards the near touchline; a central spot has no near side,
  // so its sideways movement is drawn to the right.
  const side = Math.abs(s.y - 0.5) < 0.04 ? 1 : s.y < 0.5 ? -1 : 1;
  return { x: Math.max(0.02, Math.min(0.86, s.x + forward)), y: Math.max(0.03, Math.min(0.97, s.y + outward * side)) };
}

/**
 * Movement arrows for each spot's role: dashed bright gold/white arrows for
 * what the role does with the ball, dashed coral-red ones for movement without it.
 */
export function RoleArrows({
  slots,
  roles,
  phase,
  selected,
  positions,
}: {
  slots: Slot[];
  roles: (RoleEntry | undefined)[];
  phase: "ball" | "def";
  selected?: number;
  positions?: PitchBoardPos[];
}) {
  return (
    <>
      <defs>
        <marker id="role-arrow-ball" markerWidth="6" markerHeight="6" refX="4.5" refY="3" orient="auto">
          <path d="M0.5,0.5 L5.5,3 L0.5,5.5 L1.8,3 z" fill="var(--move-ball, #fde047)" />
        </marker>
        <marker id="role-arrow-def" markerWidth="6" markerHeight="6" refX="4.5" refY="3" orient="auto">
          <path d="M0.5,0.5 L5.5,3 L0.5,5.5 L1.8,3 z" fill="var(--move-def, #fb7185)" />
        </marker>
      </defs>
      {slots.map((s, i) =>
        (roles[i]?.arrows ?? [])
          .filter(([, , kind]) => kind === phase)
          .map(([f, o, kind], j) => {
            const rawA = toBoard(s.x, s.y);
            const a = positions?.[i] ?? rawA;
            const e = arrowEnd(s, f, o);
            const rawB = toBoard(e.x, e.y);
            const b = positions?.[i]
              ? {
                  left: Math.max(2, Math.min(98, a.left + (rawB.left - rawA.left))),
                  top: Math.max(2, Math.min(98, a.top + (rawB.top - rawA.top))),
                }
              : rawB;
            // Start a little off the badge so the arrow is not hidden under it.
            const len = Math.hypot(b.left - a.left, b.top - a.top) || 1;
            const start = { left: a.left + ((b.left - a.left) / len) * 3.4, top: a.top + ((b.top - a.top) / len) * 3.4 };
            if (len < 4) return null;
            return (
              <line
                key={`${i}-${j}`}
                className={`role-move ${kind} ${selected === i ? "selected" : ""}`}
                x1={start.left}
                y1={start.top}
                x2={b.left}
                y2={b.top}
                strokeDasharray={kind === "def" ? "1.6 1.2" : "2.4 1.3"}
                markerEnd={`url(#role-arrow-${kind})`}
                vectorEffect="non-scaling-stroke"
              />
            );
          }),
      )}
    </>
  );
}

/** Curved connection arcs between spots: good role pairings, clashes and partnerships. */
export function LinkLines({
  slots,
  links,
  partnerships,
  showChemistry,
  showPartners,
  positions,
}: {
  slots: Slot[];
  links: ChemistryLink[];
  partnerships: Partnership[];
  showChemistry: boolean;
  showPartners: boolean;
  positions?: PitchBoardPos[];
}) {
  const arc = (a: number, b: number, cls: string, key: string, title: string, bend: number) => {
    const sa = slots[a];
    const sb = slots[b];
    if (!sa || !sb) return null;
    const p = positions?.[a] ?? toBoard(sa.x, sa.y);
    const q = positions?.[b] ?? toBoard(sb.x, sb.y);
    const mx = (p.left + q.left) / 2;
    const my = (p.top + q.top) / 2;
    const dx = q.left - p.left;
    const dy = q.top - p.top;
    const len = Math.hypot(dx, dy) || 1;
    // Gently curve the connector perpendicular to the pair so straight vertical
    // movement arrows never merge visually into chemistry links.
    const nx = (-dy / len) * bend;
    const ny = (dx / len) * bend;
    const d = `M ${p.left} ${p.top} Q ${mx + nx} ${my + ny} ${q.left} ${q.top}`;
    return (
      <path key={key} className={cls} d={d} fill="none" vectorEffect="non-scaling-stroke">
        <title>{title}</title>
      </path>
    );
  };
  return (
    <>
      {showChemistry && links.map((l, k) => arc(l.a, l.b, `chem-link ${l.good ? "good" : "bad"}`, `c${k}`, l.text, 4.2))}
      {showPartners && partnerships.map((p, k) => arc(p.a, p.b, "partner-link", `p${k}`, "Partnership", -4.2))}
    </>
  );
}
