import { useMemo } from "react";
import { dark, pick, rng, shade, uid } from "./art";
import { useStudioArt } from "../studio/art";
import { CHARGE_KEYS, CHARGES, DIVISIONS, SHAPES } from "./crestShapes";

/**
 * A club crest drawn from its seed and colours. The same club always gets
 * the same crest; nothing is copied from a real badge.
 */
export default function Crest({
  seed,
  primary,
  secondary,
  code,
  size = 32,
  title,
  club,
}: {
  /** The club, so a crest made or uploaded in the image studio is shown instead. */
  club?: number;
  seed: number;
  primary: string;
  secondary: string;
  code?: string;
  size?: number;
  title?: string;
}) {
  const art = useMemo(() => {
    const r = rng(seed);
    const shapeIndex = Math.floor(r() * SHAPES.length);
    return {
      shapeIndex,
      division: pick(r, DIVISIONS),
      charge: pick(r, CHARGE_KEYS),
      ribbon: shapeIndex !== 3 && r() < 0.55,
      year: r() < 0.3,
      id: uid("crest"),
    };
  }, [seed]);
  const studio = useStudioArt(club != null ? { kind: "club", id: club } : null, "crest");
  if (studio) {
    return <img src={studio.url} width={size} height={(size * 120) / 100} className="crest studio-crest" alt={title ?? ""} />;
  }
  const shape = SHAPES[art.shapeIndex];
  const a = primary;
  const b = secondary.toLowerCase() === primary.toLowerCase() ? shade(primary, dark(primary) ? 0.7 : -0.6) : secondary;
  const outline = shade(dark(a) ? a : b, -0.45);
  // The charge sits on whichever colour gives it contrast.
  const chargeFill = art.division === "plain" || art.division === "border" ? b : dark(a) === dark(b) ? (dark(a) ? "#ffffff" : "#1a1a1a") : "#ffffff";
  const chargeStroke = shade(chargeFill === "#ffffff" ? a : b, -0.5);
  const h = (size * 120) / 100;
  return (
    <svg width={size} height={h} viewBox="0 0 100 120" className="crest" role={title ? "img" : undefined} aria-label={title} aria-hidden={title ? undefined : true}>
      <defs>
        <clipPath id={art.id}>
          <path d={shape} />
        </clipPath>
      </defs>
      <g clipPath={`url(#${art.id})`}>
        <rect width="100" height="120" fill={a} />
        {art.division === "pale" && <rect x="50" width="50" height="120" fill={b} />}
        {art.division === "fess" && <rect y="60" width="100" height="60" fill={b} />}
        {art.division === "quarterly" && (
          <>
            <rect x="50" width="50" height="60" fill={b} />
            <rect y="60" width="50" height="60" fill={b} />
          </>
        )}
        {art.division === "bend" && <path d="M0 0 L30 0 L100 90 L100 120 L70 120 L0 30 Z" fill={b} />}
        {art.division === "chevron" && <path d="M0 90 L50 50 L100 90 L100 112 L50 72 L0 112 Z" fill={b} />}
        {art.division === "stripes" &&
          [0, 1, 2, 3, 4].map((i) => (i % 2 === 1 ? <rect key={i} x={i * 20} width="20" height="120" fill={b} /> : null))}
        {art.division === "border" && <path d={shape} fill="none" stroke={b} strokeWidth="18" />}
        <path d={CHARGES[art.charge]} fill={chargeFill} stroke={chargeStroke} strokeWidth="1.5" strokeLinejoin="round" />
        {art.charge === "ball" && (
          <path d="M50 44 L57 49 L54 57 L46 57 L43 49 Z" fill={chargeStroke} transform="translate(0 2)" />
        )}
        {art.ribbon && code && (
          <>
            <rect x="0" y="86" width="100" height="18" fill={b} />
            <text x="50" y="99.5" textAnchor="middle" fontSize="13" fontWeight="700" fontFamily="system-ui, sans-serif" fill={dark(b) ? "#fff" : "#111"}>
              {code}
            </text>
          </>
        )}
      </g>
      <path d={shape} fill="none" stroke={outline} strokeWidth="4" />
    </svg>
  );
}
