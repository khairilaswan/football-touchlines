// A team's block, measured from its outfielders: how high its defensive
// line stands, how deep and how wide the team is. Shared by the live match
// screen and DevStudio's Match lab so both measure it the same way.

export type Pt = [number, number];

export interface TeamShape {
  /** x of the deepest outfielder, in metres. */
  line: number;
  /** Distance from the team's own goal line to its defensive line, in metres. */
  lineHeight: number;
  /** Front to back, in metres. */
  length: number;
  /** Touchline to touchline, in metres. */
  width: number;
  /** The outfielders' positions, in metres. */
  pts: Pt[];
  defendsLeft: boolean;
}

/** The convex hull of some points (Andrew's monotone chain), in order round the edge. */
export function hull(points: Pt[]): Pt[] {
  const p = [...points].sort((a, b) => a[0] - b[0] || a[1] - b[1]);
  if (p.length < 3) return p;
  const cross = (o: Pt, a: Pt, b: Pt) => (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
  const lower: Pt[] = [];
  for (const q of p) {
    while (lower.length >= 2 && cross(lower[lower.length - 2], lower[lower.length - 1], q) <= 0) lower.pop();
    lower.push(q);
  }
  const upper: Pt[] = [];
  for (let i = p.length - 1; i >= 0; i--) {
    const q = p[i];
    while (upper.length >= 2 && cross(upper[upper.length - 2], upper[upper.length - 1], q) <= 0) upper.pop();
    upper.push(q);
  }
  upper.pop();
  lower.pop();
  return lower.concat(upper);
}

/**
 * The block of a team whose own goal is at x = 0 (`defendsLeft`) or x = L,
 * from its outfielders (keeper left out). Null with fewer than three.
 */
export function teamShape(pts: Pt[], defendsLeft: boolean, L: number): TeamShape | null {
  if (pts.length < 3) return null;
  const xs = pts.map((p) => p[0]);
  const ys = pts.map((p) => p[1]);
  const line = defendsLeft ? Math.min(...xs) : Math.max(...xs);
  return {
    line,
    lineHeight: defendsLeft ? line : L - line,
    length: Math.max(...xs) - Math.min(...xs),
    width: Math.max(...ys) - Math.min(...ys),
    pts,
    defendsLeft,
  };
}
