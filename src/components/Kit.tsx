import { useMemo } from "react";
import { shade, uid } from "./art";

export type KitPattern = "plain" | "stripes" | "hoops" | "halves" | "sash" | "chevron" | "pinstripes" | "contrast_sleeves";

const SHIRT = "M30 6 L12 14 L2 36 L16 42 L20 34 V94 H80 V34 L84 42 L98 36 L88 14 L70 6 C66 14 58 18 50 18 C42 18 34 14 30 6 Z";
const SLEEVES = "M30 6 L12 14 L2 36 L16 42 L20 34 V22 Z M70 6 L88 14 L98 36 L84 42 L80 34 V22 Z";

/** A shirt in the club's colours and pattern. */
export default function Kit({
  primary,
  secondary,
  pattern = "plain",
  size = 32,
}: {
  primary: string;
  secondary: string;
  pattern?: KitPattern;
  size?: number;
}) {
  const id = useMemo(() => uid("kit"), []);
  const b = secondary;
  return (
    <svg width={size} height={size} viewBox="0 0 100 100" className="kit" aria-hidden="true">
      <defs>
        <clipPath id={id}>
          <path d={SHIRT} />
        </clipPath>
      </defs>
      <g clipPath={`url(#${id})`}>
        <rect width="100" height="100" fill={primary} />
        {pattern === "stripes" && [10, 30, 50, 70, 90].map((x) => <rect key={x} x={x - 5} width="10" height="100" fill={b} />)}
        {pattern === "pinstripes" && [20, 30, 40, 50, 60, 70, 80].map((x) => <rect key={x} x={x - 1} width="2" height="100" fill={b} />)}
        {pattern === "hoops" && [28, 48, 68, 88].map((y) => <rect key={y} y={y - 6} width="100" height="12" fill={b} />)}
        {pattern === "halves" && <rect x="50" width="50" height="100" fill={b} />}
        {pattern === "sash" && <path d="M14 10 L34 6 L92 96 L70 100 Z" fill={b} />}
        {pattern === "chevron" && <path d="M18 34 L50 58 L82 34 V48 L50 72 L18 48 Z" fill={b} />}
        {pattern === "contrast_sleeves" && <path d={SLEEVES} fill={b} />}
        <path d="M30 6 C34 14 42 18 50 18 C58 18 66 14 70 6" fill="none" stroke={b} strokeWidth="6" />
      </g>
      <path d={SHIRT} fill="none" stroke={shade(primary, -0.45)} strokeWidth="3" strokeLinejoin="round" />
    </svg>
  );
}
