import { useMemo } from "react";
import { pick, rng, shade, uid } from "./art";

export interface FaceLook {
  skin_tone: number;
  hair_style: string;
  hair_colour: string;
  build: string;
  face_seed?: number;
}

const SKIN = ["#f6d7c3", "#eac0a0", "#d49f7a", "#b57b55", "#8d5a3b", "#5e3b27"];
const HAIR: Record<string, string> = {
  Brown: "#5a3b24",
  "Dark brown": "#3a2416",
  Black: "#1b1512",
  "Light brown": "#8a6240",
  Blond: "#d8b56a",
  Ginger: "#b8582a",
  Grey: "#9a9a96",
};
const STYLES = ["Short crop", "Buzz cut", "Crew cut", "Side parting", "Quiff", "Curly top", "Fade", "Shaved", "Messy fringe", "Afro", "Locs", "Twists", "Braids"];
const BUILDS = ["slim", "lean", "athletic", "stocky", "powerful"];

/** A look for someone without one in the database (agents, reporters): stable per seed. */
export function lookFromSeed(seed: number | string): FaceLook {
  const r = rng(`look-${seed}`);
  return {
    skin_tone: 1 + Math.floor(r() * 6),
    hair_style: pick(r, [...STYLES, "Receding", "Slicked back", "Long tied back"]),
    hair_colour: pick(r, Object.keys(HAIR)),
    build: pick(r, BUILDS),
    face_seed: Math.floor(r() * 1e9),
  };
}

/** Hair drawn behind the head (long styles). */
function backHair(style: string, c: string) {
  switch (style) {
    case "Afro":
      return <ellipse cx="50" cy="40" rx="34" ry="30" fill={c} />;
    case "Locs":
    case "Braids":
    case "Twists":
      return <path d="M18 40 Q18 12 50 10 Q82 12 82 40 V78 H72 V50 H28 V78 H18 Z" fill={c} />;
    case "Long tied back":
      return <ellipse cx="50" cy="16" rx="10" ry="8" fill={c} />;
    case "Man bun":
      return <circle cx="50" cy="8" r="9" fill={c} />;
    default:
      return null;
  }
}

/** Hair drawn over the top of the head. */
function topHair(style: string, c: string) {
  switch (style) {
    case "Shaved":
      return <path d="M24 38 Q26 16 50 14 Q74 16 76 38 Q66 26 50 25 Q34 26 24 38 Z" fill={c} opacity="0.25" />;
    case "Buzz cut":
      return <path d="M23 40 Q24 14 50 13 Q76 14 77 40 Q68 27 50 26 Q32 27 23 40 Z" fill={c} opacity="0.75" />;
    case "Receding":
      return <path d="M23 44 Q22 18 34 16 Q30 30 28 44 Z M77 44 Q78 18 66 16 Q70 30 72 44 Z" fill={c} />;
    case "Quiff":
      return <path d="M22 42 Q20 12 46 6 Q70 2 80 20 Q72 16 62 18 Q76 28 78 42 Q68 26 50 26 Q32 27 22 42 Z" fill={c} />;
    case "Curly top":
    case "Afro":
      return (
        <g fill={c}>
          {[22, 30, 38, 46, 54, 62, 70, 78].map((x, i) => (
            <circle key={x} cx={x} cy={22 + (i % 2) * 4 + Math.abs(x - 50) / 4} r="8" />
          ))}
        </g>
      );
    case "Side parting":
      return <path d="M22 42 Q20 12 50 10 Q80 12 78 42 Q74 26 60 22 L40 24 Q30 28 22 42 Z" fill={c} />;
    case "Messy fringe":
      return <path d="M21 44 Q20 10 50 10 Q80 10 79 44 L72 30 L66 38 L60 28 L52 36 L46 27 L38 36 L32 28 L26 38 Z" fill={c} />;
    case "Slicked back":
      return <path d="M23 40 Q22 10 50 9 Q78 10 77 40 Q70 22 50 20 Q30 22 23 40 Z" fill={c} />;
    case "Fade":
      return (
        <>
          <path d="M23 42 Q24 16 50 14 Q76 16 77 42 Q68 28 50 27 Q32 28 23 42 Z" fill={c} opacity="0.35" />
          <path d="M30 26 Q34 10 50 10 Q66 10 70 26 Q60 22 50 22 Q40 22 30 26 Z" fill={c} />
        </>
      );
    case "Locs":
    case "Braids":
    case "Twists":
      return (
        <g fill={c}>
          <path d="M22 42 Q20 12 50 10 Q80 12 78 42 Q70 24 50 24 Q30 24 22 42 Z" />
          {[28, 36, 44, 56, 64, 72].map((x) => (
            <rect key={x} x={x - 2} y="22" width="4" height="10" rx="2" />
          ))}
        </g>
      );
    default:
      // Short crop, crew cut, tied back, man bun and the rest.
      return <path d="M22 42 Q20 12 50 11 Q80 12 78 42 Q70 25 50 25 Q30 25 22 42 Z" fill={c} />;
  }
}

/**
 * A layered 2D face built from database fields only (skin tone, hair, build)
 * plus a seed for small differences. When an AI portrait exists for the
 * person, `portrait` (a data URL) is shown instead.
 */
export default function Face({
  look,
  shirt = "#2b5d8a",
  collar = "#ffffff",
  size = 64,
  portrait,
  title,
}: {
  look: FaceLook;
  shirt?: string;
  collar?: string;
  size?: number;
  portrait?: string | null;
  title?: string;
}) {
  const id = useMemo(() => uid("face"), []);
  const f = useMemo(() => {
    const r = rng(look.face_seed ?? `${look.skin_tone}${look.hair_style}${look.hair_colour}`);
    return {
      eyeGap: 11 + r() * 4,
      eyeY: 50 + r() * 3,
      eyeSize: 2.2 + r() * 0.8,
      browTilt: (r() - 0.5) * 4,
      noseLen: 6 + r() * 5,
      noseW: 3 + r() * 3,
      mouthW: 8 + r() * 6,
      smile: (r() - 0.35) * 4,
      jaw: r(),
      beard: r() < 0.22,
      stubble: r() < 0.3,
      ear: 5 + r() * 2,
    };
  }, [look.face_seed, look.skin_tone, look.hair_style, look.hair_colour]);
  const h = (size * 120) / 100;
  if (portrait) {
    return <img src={portrait} width={size} height={h} className="face portrait" alt={title ?? ""} style={{ objectFit: "cover", borderRadius: 8 }} />;
  }
  const skin = SKIN[Math.min(5, Math.max(0, look.skin_tone - 1))];
  const hair = HAIR[look.hair_colour] ?? "#3a2416";
  const wide = { slim: 0, lean: 1, athletic: 2, stocky: 4, powerful: 5 }[look.build] ?? 2;
  const headW = 25 + wide * 0.8;
  const jawW = headW - 6 + f.jaw * 4 + wide * 0.4;
  const line = shade(skin, -0.35);
  const head = `M${50 - headW} 46 Q${50 - headW} 18 50 17 Q${50 + headW} 18 ${50 + headW} 46 Q${50 + headW} 70 ${50 + jawW * 0.55} 82 Q50 92 ${50 - jawW * 0.55} 82 Q${50 - headW} 70 ${50 - headW} 46 Z`;
  return (
    <svg width={size} height={h} viewBox="0 0 100 120" className="face" role={title ? "img" : undefined} aria-label={title} aria-hidden={title ? undefined : true}>
      <defs>
        <clipPath id={id}>
          <rect width="100" height="120" rx="10" />
        </clipPath>
      </defs>
      <g clipPath={`url(#${id})`}>
        <rect width="100" height="120" fill="#e9ece8" />
        {backHair(look.hair_style, hair)}
        {/* shoulders and shirt */}
        <path d={`M${8 - wide} 120 Q${10 - wide} 98 36 94 L64 94 Q${90 + wide} 98 ${92 + wide} 120 Z`} fill={shirt} />
        <path d="M38 94 L50 106 L62 94" fill="none" stroke={collar} strokeWidth="4" />
        <rect x="42" y="80" width="16" height="16" fill={skin} />
        {/* ears */}
        <ellipse cx={50 - headW + 1} cy="52" rx={f.ear * 0.6} ry={f.ear} fill={skin} stroke={line} strokeWidth="0.8" />
        <ellipse cx={50 + headW - 1} cy="52" rx={f.ear * 0.6} ry={f.ear} fill={skin} stroke={line} strokeWidth="0.8" />
        <path d={head} fill={skin} stroke={line} strokeWidth="1" />
        {(f.beard || f.stubble) && (
          <path
            d={`M${50 - jawW * 0.7} 62 Q${50 - jawW * 0.6} 80 ${50 - jawW * 0.5} 82 Q50 93 ${50 + jawW * 0.5} 82 Q${50 + jawW * 0.6} 80 ${50 + jawW * 0.7} 62 Q50 74 ${50 - jawW * 0.7} 62 Z`}
            fill={hair}
            opacity={f.beard ? 0.85 : 0.25}
          />
        )}
        {topHair(look.hair_style, hair)}
        {/* brows and eyes */}
        {[-1, 1].map((s) => (
          <g key={s}>
            <path
              d={`M${50 + s * (f.eyeGap - 5)} ${f.eyeY - 7 + s * f.browTilt * 0.3} L${50 + s * (f.eyeGap + 5)} ${f.eyeY - 7 - s * f.browTilt * 0.3}`}
              stroke={shade(hair, -0.2)}
              strokeWidth="2.4"
              strokeLinecap="round"
            />
            <ellipse cx={50 + s * f.eyeGap} cy={f.eyeY} rx={f.eyeSize + 1.4} ry={f.eyeSize} fill="#fff" />
            <circle cx={50 + s * f.eyeGap} cy={f.eyeY} r={f.eyeSize * 0.75} fill="#2b2420" />
          </g>
        ))}
        {/* nose and mouth */}
        <path
          d={`M50 ${f.eyeY + 2} L${50 + f.noseW * 0.4} ${f.eyeY + f.noseLen} Q50 ${f.eyeY + f.noseLen + 2} ${50 - f.noseW} ${f.eyeY + f.noseLen}`}
          fill="none"
          stroke={line}
          strokeWidth="1.4"
          strokeLinecap="round"
        />
        <path
          d={`M${50 - f.mouthW / 2} ${f.eyeY + f.noseLen + 9} Q50 ${f.eyeY + f.noseLen + 9 + f.smile} ${50 + f.mouthW / 2} ${f.eyeY + f.noseLen + 9}`}
          fill="none"
          stroke={shade(skin, -0.5)}
          strokeWidth="1.8"
          strokeLinecap="round"
        />
      </g>
    </svg>
  );
}
