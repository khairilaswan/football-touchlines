import { useId } from "react";

/**
 * National flags, simplified: stripes, crosses, cantons and one plain
 * emblem each, drawn on a 30 x 20 box. Real flags are public symbols;
 * the drawing here is the game's own and leaves out fine detail (coats of
 * arms, inscriptions).
 */
type Mark = { shape: "disc" | "star" | "crescent" | "shield"; color: string; x?: number; y?: number; r?: number };
type Spec = {
  /** Horizontal stripes, top to bottom (one colour = a plain field). */
  h?: string[];
  /** Vertical stripes, hoist to fly. */
  v?: string[];
  /** Relative stripe widths. */
  w?: number[];
  /** A Nordic cross: cross colour and the narrower inner cross. */
  nordic?: [string, string?];
  /** A centred cross (St George, Switzerland). */
  cross?: string;
  /** A saltire. */
  saltire?: string;
  /** A triangle at the hoist. */
  tri?: string;
  /** A band at the hoist, a third wide, before the stripes. */
  band?: string;
  /** A canton: colour, and a star or a cross on it. */
  canton?: [string, ("star" | "cross")?, string?];
  /** Four quarters: top-left, top-right, bottom-left, bottom-right. */
  quarters?: [string, string, string, string];
  /** A diagonal band from bottom-left to top-right with its edge colour. */
  diag?: [string, string?];
  /** Split on the diagonal: upper-right colour, lower-left colour. */
  split?: [string, string];
  /** A diamond (Brazil). */
  diamond?: string;
  marks?: Mark[];
};

const R = "#d52b1e";
const W = "#ffffff";
const G = "#009246";
const K = "#111111";

export const FLAGS: Record<string, Spec> = {
  ALB: { h: ["#e41e20"], marks: [{ shape: "shield", color: K }] },
  AND: { v: ["#10069f", "#fedd00", "#d50032"], w: [1, 1.1, 1] },
  ARM: { h: ["#d90012", "#0033a0", "#f2a800"] },
  AZE: { h: ["#0092bc", "#e4002b", "#00af66"], marks: [{ shape: "crescent", color: W, r: 3 }] },
  BLR: { h: ["#c8313e", "#4aa657"], w: [2, 1] },
  BUL: { h: [W, "#00966e", "#d62612"] },
  EST: { h: ["#0072ce", K, W] },
  FRO: { h: [W], nordic: ["#0065bd", "#ed2939"] },
  FIN: { h: [W], nordic: ["#002f6c"] },
  GEO: { h: [W], cross: "#ff0000" },
  GIB: { h: [W, "#da000c"], w: [2, 1], marks: [{ shape: "shield", color: "#da000c", y: 8 }] },
  ISL: { h: ["#02529c"], nordic: [W, "#dc1e35"] },
  ISR: { h: [W, "#0038b8", W, "#0038b8", W], w: [1, 1, 4, 1, 1], marks: [{ shape: "star", color: "#0038b8", r: 3.2 }] },
  KAZ: { h: ["#00afca"], marks: [{ shape: "disc", color: "#fec50c", r: 3.6 }] },
  KVX: { h: ["#244aa5"], marks: [{ shape: "shield", color: "#d0a650" }] },
  LVA: { h: ["#9e3039", W, "#9e3039"], w: [2, 1, 2] },
  LIE: { h: ["#002b7f", "#ce1126"], marks: [{ shape: "disc", color: "#ffd83d", x: 7, y: 5, r: 2.2 }] },
  LTU: { h: ["#fdb913", "#006a44", "#c1272d"] },
  LUX: { h: ["#ef3340", W, "#00a3e0"] },
  MLT: { v: [W, "#cf142b"] },
  MDA: { v: ["#0046ae", "#ffd200", "#cc092f"], marks: [{ shape: "shield", color: "#b07e3e" }] },
  MKD: { h: ["#d20000"], marks: [{ shape: "disc", color: "#ffe600", r: 4 }] },
  SMR: { h: [W, "#5eb6e4"] },
  SVN: { h: [W, "#005da4", "#ed1c24"], marks: [{ shape: "shield", color: "#005da4", x: 9, y: 7.5 }] },
  BOL: { h: ["#d52b1e", "#f9e300", "#007934"] },
  CHI: { h: [W, "#d52b1e"], canton: ["#0039a6", "star", W] },
  ECU: { h: ["#ffdd00", "#034ea2", "#ed1c24"], w: [2, 1, 1] },
  PAR: { h: ["#d52b1e", W, "#0038a8"] },
  PER: { v: ["#d91023", W, "#d91023"] },
  VEN: { h: ["#ffcc00", "#00247d", "#cf142b"] },
  USA: { h: ["#b22234", W, "#b22234", W, "#b22234", W, "#b22234", W, "#b22234", W, "#b22234", W, "#b22234"], canton: ["#3c3b6e", "star", W] },
  CAN: { v: ["#d80621", W, "#d80621"], w: [1, 2, 1], marks: [{ shape: "star", color: "#d80621", r: 3.6 }] },
  CRC: { h: ["#002b7f", W, "#ce1126", W, "#002b7f"], w: [1, 1, 2, 1, 1] },
  PAN: { h: [W], quarters: [W, "#da121a", "#072357", W], marks: [{ shape: "star", color: "#072357", x: 7.5, y: 5, r: 2 }, { shape: "star", color: "#da121a", x: 22.5, y: 15, r: 2 }] },
  HON: { h: ["#0073cf", W, "#0073cf"] },
  SLV: { h: ["#0047ab", W, "#0047ab"] },
  GUA: { v: ["#4997d0", W, "#4997d0"] },
  HAI: { h: ["#00209f", "#d21034"] },
  TRI: { h: ["#ce1126"], diag: [K, W] },
  CUW: { h: ["#002b7f", "#f9e814", "#002b7f"], w: [5, 1, 2] },
  EGY: { h: ["#ce1126", W, K], marks: [{ shape: "shield", color: "#c09300" }] },
  RSA: { h: ["#e03c31", W, "#007749", W, "#001489"], w: [5, 1, 3, 1, 5], tri: K },
  COD: { h: ["#007fff"], diag: ["#ce1021", "#f7d618"], marks: [{ shape: "star", color: "#f7d618", x: 6, y: 5, r: 3 }] },
  BFA: { h: ["#ef2b2d", "#009e49"], marks: [{ shape: "star", color: "#fcd116", r: 3 }] },
  GUI: { v: ["#ce1126", "#fcd116", "#009460"] },
  GAB: { h: ["#009e60", "#fcd116", "#3a75c4"] },
  ZAM: { v: ["#198a00", "#de2010", K, "#ef7d00"], w: [7, 1, 1, 1] },
  UGA: { h: [K, "#fcdc04", "#d90000", K, "#fcdc04", "#d90000"], marks: [{ shape: "disc", color: W, r: 3.6 }] },
  BEN: { band: "#008751", h: ["#fcd116", "#e8112d"] },
  JPN: { h: [W], marks: [{ shape: "disc", color: "#bc002d", r: 5.5 }] },
  IRN: { h: ["#239f40", W, "#da0000"] },
  KOR: { h: [W], marks: [{ shape: "disc", color: "#cd2e3a", r: 4.5 }] },
  AUS: { h: ["#00008b"], canton: ["#00008b", "cross", R], marks: [{ shape: "star", color: W, x: 22, y: 11, r: 2 }] },
  QAT: { v: [W, "#8a1538"], w: [1, 2.6] },
  KSA: { h: ["#006c35"], marks: [{ shape: "shield", color: W, r: 3 }] },
  IRQ: { h: ["#ce1126", W, K] },
  UZB: { h: ["#0099b5", W, "#1eb53a"] },
  UAE: { band: "#ff0000", h: ["#00732f", W, K] },
  JOR: { h: [K, W, "#007a3d"], tri: "#ce1126" },
  OMA: { band: "#db161b", h: [W, "#db161b", "#008000"] },
  CHN: { h: ["#ee1c25"], marks: [{ shape: "star", color: "#ffff00", x: 6, y: 5.5, r: 3.4 }] },
  BHR: { v: [W, "#ce1126"], w: [1, 3] },
  SYR: { h: ["#ce1126", W, K], marks: [{ shape: "star", color: "#007a3d", x: 11, r: 1.8 }, { shape: "star", color: "#007a3d", x: 19, r: 1.8 }] },
  THA: { h: ["#a51931", W, "#2d2a4a", W, "#a51931"], w: [1, 1, 2, 1, 1] },
  VIE: { h: ["#da251d"], marks: [{ shape: "star", color: "#ffff00", r: 5 }] },
  IDN: { h: ["#ce1126", W] },
  NZL: { h: ["#00247d"], canton: ["#00247d", "cross", R], marks: [{ shape: "star", color: "#cc142b", x: 22, y: 10, r: 1.8 }] },
  FIJ: { h: ["#68bfe5"], canton: ["#002868", "cross", R], marks: [{ shape: "shield", color: W, x: 22, y: 10 }] },
  NCL: { h: ["#0035ad", "#ed2939", "#009543"], marks: [{ shape: "disc", color: "#fae600", x: 11, r: 4.5 }] },
  PNG: { split: [ "#ce1126", K], marks: [{ shape: "star", color: W, x: 8, y: 13, r: 1.5 }, { shape: "disc", color: "#fcd116", x: 21, y: 6, r: 2.4 }] },
  SOL: { split: ["#0051ba", "#215b33"], diag: ["#fcd116"] },
  TAH: { h: ["#ce1126", W, "#ce1126"], w: [1, 2, 1] },
  ENG: { h: [W], cross: "#ce1124" },
  SCO: { h: ["#005eb8"], saltire: W },
  WAL: { h: [W, "#00b140"], marks: [{ shape: "shield", color: "#d30731", r: 4 }] },
  NIR: { h: [W], cross: "#cc0000", marks: [{ shape: "disc", color: W, r: 3 }] },
  IRL: { v: ["#169b62", W, "#ff883e"] },
  FRA: { v: ["#0055a4", W, "#ef4135"] },
  ESP: { h: ["#aa151b", "#f1bf00", "#aa151b"], w: [1, 2, 1], marks: [{ shape: "shield", color: "#aa151b", x: 9 }] },
  GER: { h: [K, "#dd0000", "#ffce00"] },
  ITA: { v: [G, W, "#ce2b37"] },
  NED: { h: ["#ae1c28", W, "#21468b"] },
  POR: { v: ["#006600", "#ff0000"], w: [2, 3], marks: [{ shape: "disc", color: "#ffcc00", x: 12, r: 3.6 }] },
  BEL: { v: [K, "#fae042", "#ed2939"] },
  SUI: { h: ["#da291c"], cross: W },
  AUT: { h: ["#ed2939", W, "#ed2939"] },
  POL: { h: [W, "#dc143c"] },
  DEN: { h: ["#c8102e"], nordic: [W] },
  NOR: { h: ["#ba0c2f"], nordic: [W, "#00205b"] },
  SWE: { h: ["#006aa7"], nordic: ["#fecc00"] },
  CRO: { h: ["#ff0000", W, "#171796"], marks: [{ shape: "shield", color: "#ff0000" }] },
  SRB: { h: ["#c6363c", "#0c4076", W], marks: [{ shape: "shield", color: "#c6363c", x: 11 }] },
  MNE: { h: ["#c40308"], marks: [{ shape: "shield", color: "#d4af37" }] },
  BIH: { h: ["#002395"], tri: undefined, marks: [{ shape: "star", color: W, x: 10, y: 4, r: 1.2 }, { shape: "star", color: W, x: 13, y: 8, r: 1.2 }, { shape: "star", color: W, x: 16, y: 12, r: 1.2 }, { shape: "shield", color: "#fecb00", x: 21, r: 4 }] },
  TUR: { h: ["#e30a17"], marks: [{ shape: "crescent", color: W, x: 12, r: 5 }, { shape: "star", color: W, x: 17.5, r: 2 }] },
  CZE: { h: [W, "#d7141a"], tri: "#11457e" },
  SVK: { h: [W, "#0b4ea2", "#ee1c25"], marks: [{ shape: "shield", color: "#ee1c25", x: 10 }] },
  UKR: { h: ["#0057b7", "#ffd700"] },
  GRE: { h: ["#0d5eaf", W, "#0d5eaf", W, "#0d5eaf", W, "#0d5eaf", W, "#0d5eaf"], canton: ["#0d5eaf", "cross", W] },
  CYP: { h: [W], marks: [{ shape: "shield", color: "#d57800", r: 4.5 }] },
  HUN: { h: ["#ce2939", W, "#477050"] },
  ROU: { v: ["#002b7f", "#fcd116", "#ce1126"] },
  BRA: { h: ["#009c3b"], diamond: "#ffdf00", marks: [{ shape: "disc", color: "#002776", r: 4 }] },
  ARG: { h: ["#74acdf", W, "#74acdf"], marks: [{ shape: "disc", color: "#f6b40e", r: 2 }] },
  URU: { h: [W, "#0038a8", W, "#0038a8", W, "#0038a8", W, "#0038a8", W], canton: [W], marks: [{ shape: "disc", color: "#fcd116", x: 5.5, y: 5.5, r: 3 }] },
  COL: { h: ["#fcd116", "#003893", "#ce1126"], w: [2, 1, 1] },
  MEX: { v: ["#006847", W, "#ce1126"], marks: [{ shape: "disc", color: "#8c5a2b", r: 2.6 }] },
  JAM: { h: ["#009b3a"], saltire: "#fed100" },
  NGA: { v: ["#008751", W, "#008751"] },
  GHA: { h: ["#ce1126", "#fcd116", "#006b3f"], marks: [{ shape: "star", color: K, r: 3 }] },
  SEN: { v: ["#00853f", "#fdef42", "#e31b23"], marks: [{ shape: "star", color: "#00853f", r: 2.8 }] },
  MLI: { v: ["#14b53a", "#fcd116", "#ce1126"] },
  CIV: { v: ["#f77f00", W, "#009e60"] },
  ANG: { h: ["#cc092f", K], marks: [{ shape: "disc", color: "#ffcb00", r: 3 }] },
  CPV: { h: ["#003893", W, "#cf2027", W, "#003893"], w: [6, 1, 1, 1, 3], marks: [{ shape: "disc", color: "#f7d116", x: 11, y: 12.5, r: 3 }] },
  CMR: { v: ["#007a5e", "#ce1126", "#fcd116"], marks: [{ shape: "star", color: "#fcd116", r: 2.6 }] },
  MAR: { h: ["#c1272d"], marks: [{ shape: "star", color: "#006233", r: 4 }] },
  ALG: { v: ["#006233", W], marks: [{ shape: "crescent", color: "#d21034", r: 4.5 }] },
  TUN: { h: ["#e70013"], marks: [{ shape: "disc", color: W, r: 5 }, { shape: "crescent", color: "#e70013", r: 3.4 }] },
};

function starPath(cx: number, cy: number, r: number): string {
  const pts: string[] = [];
  for (let i = 0; i < 10; i++) {
    const a = -Math.PI / 2 + (i * Math.PI) / 5;
    const rr = i % 2 === 0 ? r : r * 0.42;
    pts.push(`${(cx + rr * Math.cos(a)).toFixed(2)},${(cy + rr * Math.sin(a)).toFixed(2)}`);
  }
  return `M${pts.join("L")}Z`;
}

function stripes(colors: string[], weights: number[] | undefined, vertical: boolean, x0: number, w: number, h: number) {
  const ws = weights && weights.length === colors.length ? weights : colors.map(() => 1);
  const total = ws.reduce((a, b) => a + b, 0);
  let at = 0;
  return colors.map((c, i) => {
    const size = ((vertical ? w : h) * ws[i]) / total;
    const el = vertical ? <rect key={i} x={x0 + at} y={0} width={size + 0.05} height={h} fill={c} /> : <rect key={i} x={x0} y={at} width={w} height={size + 0.05} fill={c} />;
    at += size;
    return el;
  });
}

function MarkView({ m, id }: { m: Mark; id: string }) {
  const x = m.x ?? 15;
  const y = m.y ?? 10;
  const r = m.r ?? 3.4;
  switch (m.shape) {
    case "disc":
      return <circle cx={x} cy={y} r={r} fill={m.color} />;
    case "star":
      return <path d={starPath(x, y, r)} fill={m.color} />;
    case "crescent":
      return (
        <>
          <mask id={id}>
            <circle cx={x} cy={y} r={r} fill="#fff" />
            <circle cx={x + r * 0.32} cy={y} r={r * 0.8} fill="#000" />
          </mask>
          <circle cx={x} cy={y} r={r} fill={m.color} mask={`url(#${id})`} />
        </>
      );
    case "shield":
      return <path d={`M${x - r * 0.8} ${y - r} H${x + r * 0.8} V${y} Q${x + r * 0.8} ${y + r} ${x} ${y + r * 1.15} Q${x - r * 0.8} ${y + r} ${x - r * 0.8} ${y} Z`} fill={m.color} />;
  }
}

/** A national team's flag. Unknown codes get a neutral grey flag. */
export default function Flag({ code, size = 18, title }: { code: string; size?: number; title?: string }) {
  const clip = useId();
  const s = FLAGS[code] ?? { h: ["#8a8f98", "#b9bec7"] };
  const w = 30;
  const h = 20;
  const bandW = s.band ? 10 : 0;
  return (
    <svg className="flag" width={size * 1.5} height={size} viewBox="0 0 30 20" role="img" aria-label={title ?? code}>
      {title && <title>{title}</title>}
      <defs>
        <clipPath id={clip}>
          <rect width={w} height={h} rx={1.2} />
        </clipPath>
      </defs>
      <g clipPath={`url(#${clip})`}>
        {s.h && stripes(s.h, s.v ? undefined : s.w, false, bandW, w - bandW, h)}
        {s.v && stripes(s.v, s.w, true, 0, w, h)}
        {s.band && <rect x={0} y={0} width={bandW} height={h} fill={s.band} />}
        {s.split && (
          <>
            <path d="M0 0 H30 V20 Z" fill={s.split[0]} />
            <path d="M0 0 V20 H30 Z" fill={s.split[1]} />
          </>
        )}
        {s.quarters && (
          <>
            <rect x={0} y={0} width={15} height={10} fill={s.quarters[0]} />
            <rect x={15} y={0} width={15} height={10} fill={s.quarters[1]} />
            <rect x={0} y={10} width={15} height={10} fill={s.quarters[2]} />
            <rect x={15} y={10} width={15} height={10} fill={s.quarters[3]} />
          </>
        )}
        {s.diag && (
          <>
            {s.diag[1] && <path d="M-2 18 L26 -2 L32 2 L4 22 Z" fill={s.diag[1]} />}
            <path d="M0 19 L27 0 L30 1 L3 20 Z" fill={s.diag[0]} transform="translate(0 0)" />
          </>
        )}
        {s.diamond && <path d="M15 2 L28 10 L15 18 L2 10 Z" fill={s.diamond} />}
        {s.nordic && (
          <>
            <rect x={8} y={0} width={5} height={h} fill={s.nordic[0]} />
            <rect x={0} y={7.5} width={w} height={5} fill={s.nordic[0]} />
            {s.nordic[1] && (
              <>
                <rect x={9.4} y={0} width={2.2} height={h} fill={s.nordic[1]} />
                <rect x={0} y={8.9} width={w} height={2.2} fill={s.nordic[1]} />
              </>
            )}
          </>
        )}
        {s.cross && (
          <>
            <rect x={12.5} y={code === "SUI" ? 4 : 0} width={5} height={code === "SUI" ? 12 : h} fill={s.cross} />
            <rect x={code === "SUI" ? 9 : 0} y={7.5} width={code === "SUI" ? 12 : w} height={5} fill={s.cross} />
          </>
        )}
        {s.saltire && (
          <>
            <path d="M0 0 L3 0 L30 18 L30 20 L27 20 L0 2 Z" fill={s.saltire} />
            <path d="M30 0 L27 0 L0 18 L0 20 L3 20 L30 2 Z" fill={s.saltire} />
          </>
        )}
        {s.tri && <path d="M0 0 L13 10 L0 20 Z" fill={s.tri} />}
        {s.canton && (
          <>
            <rect x={0} y={0} width={12} height={s.h && s.h.length > 7 ? 20 * (5 / s.h.length) + 0.05 : 10} fill={s.canton[0]} />
            {s.canton[1] === "star" && <path d={starPath(6, 5, 2.6)} fill={s.canton[2] ?? W} />}
            {s.canton[1] === "cross" && (
              <>
                <rect x={5} y={0} width={2} height={s.h && s.h.length > 7 ? 20 * (5 / s.h.length) : 10} fill={s.canton[2] ?? W} />
                <rect x={0} y={4} width={12} height={2} fill={s.canton[2] ?? W} />
              </>
            )}
          </>
        )}
        {s.marks?.map((m, i) => <MarkView key={i} m={m} id={`${clip}-m${i}`} />)}
      </g>
      <rect width={w} height={h} rx={1.2} fill="none" stroke="rgba(0,0,0,0.25)" strokeWidth={0.6} />
    </svg>
  );
}
