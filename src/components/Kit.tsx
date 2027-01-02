import { useMemo } from "react";
import { shade, uid } from "./art";
import { kitCut, type Collar, type KitCut, type KitDetails, type KitPattern } from "./kitDesign";

export type { KitPattern };

// The flat shirt of the menus, 100 units wide and tall. The image studio draws
// the same shapes (src-tauri/src/studio/brand.rs).
const BODY = "L12 14 L2 36 L16 42 L20 34 V94 H80 V34 L84 42 L98 36 L88 14 L70 6";
const ROUND = `M30 6 ${BODY} C66 14 58 18 50 18 C42 18 34 14 30 6 Z`;
const DEEP = `M30 6 ${BODY} L50 29 Z`;
const SLEEVES = "M30 6 L12 14 L2 36 L16 42 L20 34 V22 Z M70 6 L88 14 L98 36 L84 42 L80 34 V22 Z";
const LEFT_SLEEVE = "M30 6 L12 14 L2 36 L16 42 L20 34 V22 Z";
const CUFFS = "M2 36 L16 42 M98 36 L84 42";
const SIDES = "M20 40 C27 52 27 76 24 94 H20 Z M80 40 C73 52 73 76 76 94 H80 Z";
const NECK = "M30 6 C34 14 42 18 50 18 C58 18 66 14 70 6";

const bar = (x: number, y: number, w: number, h: number) => `M${x} ${y} h${w} v${h} h${-w} Z`;
const bars = (at: number[], half: number, down = false) => at.map((c) => (down ? bar(0, c - half, 100, half * 2) : bar(c - half, 0, half * 2, 100))).join("");
const grid = (each: (x: number, y: number) => string, across: number, height: number) =>
  Array.from({ length: Math.ceil(100 / across) + 2 }, (_, i) => Array.from({ length: Math.ceil(100 / height) + 2 }, (_, j) => each(i - 1, j - 1)).join("")).join("");

/** The shapes of the second colour. */
const SHAPES: Record<Exclude<KitPattern, "plain" | "contrast_sleeves" | "fade">, string> = {
  stripes: bars([10, 30, 50, 70, 90], 5),
  pinstripes: bars([20, 30, 40, 50, 60, 70, 80], 1),
  hoops: bars([28, 48, 68, 88], 6, true),
  halves: bar(50, 0, 50, 100),
  sash: "M14 10 L34 6 L92 96 L70 100 Z",
  chevron: "M18 34 L50 58 L82 34 V48 L50 72 L18 48 Z",
  wide_stripes: bars([32.5, 67.5], 8.5),
  centre_stripe: bars([50], 12),
  chest_band: bars([50], 10, true),
  quarters: bar(50, 0, 30, 52) + bar(20, 52, 30, 48) + LEFT_SLEEVE,
  checks: grid((i, j) => ((i + j) % 2 ? "" : bar(2 + i * 12, 4 + j * 12, 12, 12)), 12, 12),
  diamonds: grid((i, j) => `M${5 + i * 18} ${j * 28} l9 14 l-9 14 l-9 -14 Z`, 18, 28),
  diagonals: Array.from({ length: 9 }, (_, i) => `M0 ${-94 + i * 25} L100 ${-11 + i * 25} v12 L0 ${-82 + i * 25} Z`).join(""),
  zigzag: Array.from({ length: 6 }, (_, j) => {
    const top = Array.from({ length: 15 }, (_, i) => `${-6 + i * 8} ${8 + j * 20 - (i % 2) * 8}`);
    const low = Array.from({ length: 15 }, (_, i) => `${-6 + (14 - i) * 8} ${18 + j * 20 - ((14 - i) % 2) * 8}`);
    return `M${[...top, ...low].join(" L")} Z`;
  }).join(""),
  yoke: bar(0, 0, 100, 39),
};

function Neck({ kind, colour }: { kind: Collar; colour: string }) {
  const line = shade(colour, -0.35);
  switch (kind) {
    case "v_neck":
      return <path d="M29 5 L50 29 L71 5" fill="none" stroke={colour} strokeWidth="8" />;
    case "v_insert":
      return (
        <>
          <path d="M37 14 L50 33 L63 14 Z" fill={colour} />
          <path d={NECK} fill="none" stroke={colour} strokeWidth="6" />
        </>
      );
    case "polo":
      return (
        <>
          <path d="M50 18 V36" stroke={line} strokeWidth="1.5" />
          <path d="M30 4 L25 12 L39 26 L50 17 L61 26 L75 12 L70 4 C66 14 58 17 50 17 C42 17 34 14 30 4 Z" fill={colour} stroke={line} strokeWidth="1.5" strokeLinejoin="round" />
        </>
      );
    case "stand":
      return <path d="M30 5 C34 13 42 16 50 16 C58 16 66 13 70 5" fill="none" stroke={colour} strokeWidth="13" />;
    default:
      return <path d={NECK} fill="none" stroke={colour} strokeWidth="6" />;
  }
}

/** What a flat shirt or a whole flat kit is drawn from. */
export interface Flat {
  primary: string;
  secondary: string;
  pattern?: KitPattern;
  details?: KitDetails;
}

/** A shirt in the club's colours and pattern. */
export default function Kit({ primary, secondary, pattern = "plain", details, size = 32 }: Flat & { size?: number }) {
  const id = useMemo(() => uid("kit"), []);
  const cut = kitCut(primary, secondary, pattern, details);
  const outline = cut.collar === "v_neck" ? DEEP : ROUND;
  const shapes = cut.pattern === "plain" || cut.pattern === "contrast_sleeves" || cut.pattern === "fade" ? undefined : SHAPES[cut.pattern];
  return (
    <svg width={size} height={size} viewBox="0 0 100 100" className="kit" aria-hidden="true">
      <defs>
        <clipPath id={id}>
          <path d={outline} />
        </clipPath>
        {cut.pattern === "fade" && (
          <linearGradient id={`${id}f`} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0.36" stopColor={primary} />
            <stop offset="0.94" stopColor={cut.patternColour} />
          </linearGradient>
        )}
      </defs>
      <g clipPath={`url(#${id})`}>
        <rect width="100" height="100" fill={cut.pattern === "fade" ? `url(#${id}f)` : primary} />
        {shapes && cut.edge && <path d={shapes} fill={cut.edge} stroke={cut.edge} strokeWidth="3.4" />}
        {shapes && <path d={shapes} fill={cut.patternColour} />}
        {cut.sides && <path d={SIDES} fill={cut.sides} />}
        {cut.sleeves && <path d={SLEEVES} fill={cut.sleeves} />}
        {cut.cuffs && <path d={CUFFS} stroke={cut.cuffs} strokeWidth="8" />}
        <Neck kind={cut.collar} colour={cut.collarColour} />
      </g>
      <path d={outline} fill="none" stroke={shade(primary, -0.45)} strokeWidth="3" strokeLinejoin="round" />
    </svg>
  );
}

const SHORTS = "M24 0 H76 L80 30 H54 L50 14 L46 30 H20 Z";
const TRIM: Record<KitCut["shortsStyle"], string> = {
  plain: "",
  piping: "M27.5 0 L23.5 30 M72.5 0 L76.5 30",
  panel: "M25 0 L21.5 30 M75 0 L78.5 30",
  hem: "M20 28.5 H46 M54 28.5 H80",
};
const SOCK: Record<KitCut["socksStyle"], [number, number][]> = {
  plain: [],
  bands: [
    [38.5, 2],
    [42, 2],
  ],
  hoops: [
    [39, 3],
    [45, 3],
    [51, 3],
    [57, 3],
  ],
  top: [[36, 5]],
  calf: [[44, 7]],
};

/** A whole kit: shirt, shorts and socks. */
export function FullKit({ kit, size = 120 }: { kit: Flat & { shorts: string; socks: string }; size?: number }) {
  const id = useMemo(() => uid("shorts"), []);
  const cut = kitCut(kit.primary, kit.secondary, kit.pattern ?? "plain", kit.details);
  return (
    <div className="full-kit" style={{ width: size }}>
      <Kit primary={kit.primary} secondary={kit.secondary} pattern={kit.pattern} details={kit.details} size={size} />
      <svg width={size} height={size * 0.62} viewBox="0 0 100 62" aria-hidden>
        <clipPath id={id}>
          <path d={SHORTS} />
        </clipPath>
        <path d={SHORTS} fill={kit.shorts} />
        <path d={TRIM[cut.shortsStyle]} clipPath={`url(#${id})`} fill="none" stroke={cut.shortsTrim} strokeWidth={{ plain: 0, piping: 1.6, panel: 9, hem: 5 }[cut.shortsStyle]} />
        <path d={SHORTS} fill="none" stroke="#0006" strokeWidth="1.5" strokeLinejoin="round" />
        {[27, 59].map((x) => (
          <g key={x}>
            <rect x={x} y="36" width="14" height="24" rx="3" fill={kit.socks} />
            {SOCK[cut.socksStyle].map(([y, h]) => (
              <rect key={y} x={x} y={y} width="14" height={h} fill={cut.socksTrim} />
            ))}
            <rect x={x} y="36" width="14" height="24" rx="3" fill="none" stroke="#0006" strokeWidth="1.5" />
          </g>
        ))}
      </svg>
    </div>
  );
}
