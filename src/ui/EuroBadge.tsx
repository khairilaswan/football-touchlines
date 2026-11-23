/** The game's own marks for the three European competitions and the
 * Supereuro Cup: a ring of stars for the Supereuro League, a sunburst for
 * the Premieuro League, a laurel for the Segundoeuro League, and a shield
 * for the Supereuro Cup. Drawn here, not taken from anything real. */
const LOOKS: Record<number, { bg: string; fg: string; title: string }> = {
  1: { bg: "#0b1f4d", fg: "#e8c25a", title: "Supereuro League" },
  2: { bg: "#7a2e0c", fg: "#ffb347", title: "Premieuro League" },
  3: { bg: "#0f4d3a", fg: "#9fe3b0", title: "Segundoeuro League" },
  4: { bg: "#3d1450", fg: "#f2d7ff", title: "Supereuro Cup" },
};

export default function EuroBadge({ level, size = 28 }: { level: number; size?: number }) {
  const look = LOOKS[level] ?? LOOKS[1];
  const stars = Array.from({ length: 8 }, (_, i) => {
    const a = (i / 8) * Math.PI * 2 - Math.PI / 2;
    return [20 + Math.cos(a) * 12, 20 + Math.sin(a) * 12] as const;
  });
  return (
    <svg className="euro-badge" width={size} height={size} viewBox="0 0 40 40" role="img" aria-label={look.title}>
      <title>{look.title}</title>
      {level === 4 ? (
        <path d="M20 2 L36 8 V20 C36 30 28 36 20 38 C12 36 4 30 4 20 V8 Z" fill={look.bg} stroke={look.fg} strokeWidth="2" />
      ) : (
        <circle cx="20" cy="20" r="19" fill={look.bg} stroke={look.fg} strokeWidth="1.5" />
      )}
      {level === 1 &&
        stars.map(([x, y], i) => <path key={i} d={`M${x} ${y - 2.4} L${x + 0.8} ${y - 0.6} L${x + 2.4} ${y - 0.6} L${x + 1.1} ${y + 0.5} L${x + 1.6} ${y + 2.3} L${x} ${y + 1.2} L${x - 1.6} ${y + 2.3} L${x - 1.1} ${y + 0.5} L${x - 2.4} ${y - 0.6} L${x - 0.8} ${y - 0.6} Z`} fill={look.fg} />)}
      {level === 2 &&
        Array.from({ length: 12 }, (_, i) => {
          const a = (i / 12) * Math.PI * 2;
          return <line key={i} x1={20 + Math.cos(a) * 7} y1={20 + Math.sin(a) * 7} x2={20 + Math.cos(a) * 15} y2={20 + Math.sin(a) * 15} stroke={look.fg} strokeWidth="2" strokeLinecap="round" />;
        })}
      {level === 3 && (
        <g fill="none" stroke={look.fg} strokeWidth="2" strokeLinecap="round">
          <path d="M13 30 C7 24 8 14 14 9" />
          <path d="M27 30 C33 24 32 14 26 9" />
          {[12, 17, 22, 27].map((y) => (
            <g key={y}>
              <path d={`M${10 + (y - 12) / 6} ${y} l-3 -2`} />
              <path d={`M${30 - (y - 12) / 6} ${y} l3 -2`} />
            </g>
          ))}
        </g>
      )}
      {/* The trophy in the middle: a cup with two handles. */}
      <path d="M15 13 H25 V17 C25 21 22.5 23 20 23 C17.5 23 15 21 15 17 Z M18.5 23 H21.5 V26 H24 V28 H16 V26 H18.5 Z" fill={look.fg} />
      <path d="M15 14.5 C12 14.5 12 19 15.5 19 M25 14.5 C28 14.5 28 19 24.5 19" fill="none" stroke={look.fg} strokeWidth="1.3" />
    </svg>
  );
}
