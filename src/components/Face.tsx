import { useMemo } from "react";
import { pick, rng, shade, uid } from "./art";

export type FaceFacialHair = "none" | "stubble" | "goatee" | "moustache" | "full";
export type FaceAttire = "tracksuit" | "suit" | "knit";

export interface FaceLook {
  skin_tone: number;
  hair_style: string;
  hair_colour: string;
  build: string;
  face_seed?: number;
  facial_hair?: FaceFacialHair;
  glasses?: boolean;
  attire?: FaceAttire;
}

export const FACIAL_HAIRS: { key: FaceFacialHair; label: string }[] = [
  { key: "none", label: "Clean-shaven" },
  { key: "stubble", label: "Stubble" },
  { key: "goatee", label: "Goatee" },
  { key: "moustache", label: "Moustache" },
  { key: "full", label: "Full beard" },
];

export const ATTIRES: { key: FaceAttire; label: string }[] = [
  { key: "suit", label: "Suit & tie" },
  { key: "knit", label: "Smart knit" },
  { key: "tracksuit", label: "Tracksuit" },
];

export const SKIN_TONES = ["#f6d7c3", "#eac0a0", "#d49f7a", "#b57b55", "#8d5a3b", "#5e3b27"];
export const HAIR_COLOURS: Record<string, string> = {
  Brown: "#5a3b24",
  "Dark brown": "#3a2416",
  Black: "#1b1512",
  "Jet black": "#110f0e",
  "Light brown": "#8a6240",
  Blond: "#d8b56a",
  "Platinum blond": "#eadfa9",
  Ginger: "#b8582a",
  Auburn: "#873522",
  Grey: "#9a9a96",
  Silver: "#c8c9c4",
};

export const HAIR_STYLES = [
  "Short crop",
  "Buzz cut",
  "Crew cut",
  "Side parting",
  "Quiff",
  "Curly top",
  "Fade",
  "Shaved",
  "Clean bald",
  "Messy fringe",
  "Textured crop",
  "Curtains",
  "Pompadour",
  "Undercut",
  "Mullet",
  "Mohawk",
  "Spiky",
  "Comb-over",
  "Headband",
  "Slicked back",
  "Receding",
  "Afro",
  "Cornrows",
  "Locs",
  "Dreadlocks",
  "Twists",
  "Braids",
  "Long wavy",
  "Ponytail",
  "Long tied back",
  "Man bun",
];

export const BUILDS = ["slim", "lean", "athletic", "stocky", "powerful"];

/** A look for someone without one in the database (agents, reporters): stable per seed. */
export function lookFromSeed(seed: number | string): FaceLook {
  const r = rng(`look-${seed}`);
  return {
    skin_tone: 1 + Math.floor(r() * 6),
    hair_style: pick(r, HAIR_STYLES),
    hair_colour: pick(r, Object.keys(HAIR_COLOURS)),
    build: pick(r, BUILDS),
    face_seed: Math.floor(r() * 1e9),
  };
}

/** Hair drawn behind the head (long and volume styles). */
function backHair(style: string, c: string) {
  switch (style) {
    case "Afro":
      return <ellipse cx="50" cy="40" rx="35" ry="31" fill={c} />;
    case "Locs":
    case "Dreadlocks":
    case "Braids":
    case "Twists":
      return <path d="M17 40 Q17 12 50 10 Q83 12 83 40 V82 H72 V50 H28 V82 H17 Z" fill={c} />;
    case "Long wavy":
      return <path d="M18 42 Q16 14 50 11 Q84 14 82 42 Q86 64 78 86 H68 Q72 64 70 48 H30 Q28 64 32 86 H22 Q14 64 18 42 Z" fill={c} />;
    case "Mullet":
      return <path d="M22 44 V82 Q34 86 34 72 V50 H66 V72 Q66 86 78 82 V44 Z" fill={c} />;
    case "Ponytail":
      return (
        <g fill={c}>
          <circle cx="50" cy="14" r="8" />
          <path d="M58 14 Q76 20 78 52 Q68 48 64 26 Z" />
        </g>
      );
    case "Long tied back":
      return <ellipse cx="50" cy="15" rx="11" ry="8" fill={c} />;
    case "Man bun":
      return <circle cx="50" cy="8" r="9" fill={c} />;
    default:
      return null;
  }
}

/** Hair drawn over the top of the head. */
function topHair(style: string, c: string) {
  switch (style) {
    case "Clean bald":
      return <ellipse cx="44" cy="24" rx="8" ry="3" fill="#ffffff" opacity="0.22" />;
    case "Shaved":
      return <path d="M24 38 Q26 16 50 14 Q74 16 76 38 Q66 26 50 25 Q34 26 24 38 Z" fill={c} opacity="0.25" />;
    case "Buzz cut":
      return <path d="M23 40 Q24 14 50 13 Q76 14 77 40 Q68 27 50 26 Q32 27 23 40 Z" fill={c} opacity="0.75" />;
    case "Receding":
      return <path d="M23 44 Q22 18 34 16 Q30 30 28 44 Z M77 44 Q78 18 66 16 Q70 30 72 44 Z" fill={c} />;
    case "Quiff":
      return <path d="M22 42 Q20 12 46 6 Q70 2 80 20 Q72 16 62 18 Q76 28 78 42 Q68 26 50 26 Q32 27 22 42 Z" fill={c} />;
    case "Pompadour":
      return <path d="M21 40 Q18 8 50 3 Q82 6 79 40 Q74 20 56 18 Q36 18 21 40 Z" fill={c} />;
    case "Undercut":
      return (
        <>
          <path d="M23 42 Q24 18 50 16 Q76 18 77 42 Q69 30 50 29 Q31 30 23 42 Z" fill={c} opacity="0.28" />
          <path d="M28 28 Q30 7 54 7 Q74 9 74 27 Q62 20 48 21 Q36 22 28 28 Z" fill={c} />
        </>
      );
    case "Curtains":
      return (
        <path
          d="M21 48 Q19 12 50 10 Q81 12 79 48 Q71 36 66 26 Q56 20 50 28 Q44 20 34 26 Q29 36 21 48 Z"
          fill={c}
        />
      );
    case "Mohawk":
      return (
        <>
          <path d="M24 40 Q26 17 50 15 Q74 17 76 40 Q66 28 50 27 Q34 28 24 40 Z" fill={c} opacity="0.22" />
          <path d="M41 26 L43 5 L50 2 L57 5 L59 26 Q50 22 41 26 Z" fill={c} />
        </>
      );
    case "Spiky":
      return (
        <path
          d="M22 40 L24 20 L31 12 L37 19 L43 7 L50 16 L57 6 L63 18 L70 11 L76 20 L78 40 Q66 26 50 26 Q34 26 22 40 Z"
          fill={c}
        />
      );
    case "Comb-over":
      return <path d="M22 42 Q22 14 48 12 Q78 12 78 40 Q70 25 56 22 L28 26 Q25 32 22 42 Z" fill={c} />;
    case "Textured crop":
      return <path d="M22 42 Q21 12 50 11 Q79 12 78 42 Q72 28 66 32 L60 26 L54 32 L46 26 L40 32 L34 27 L28 32 Z" fill={c} />;
    case "Headband":
      return (
        <>
          <path d="M22 42 Q20 11 50 10 Q80 11 78 42 Q70 25 50 25 Q30 25 22 42 Z" fill={c} />
          <path d="M23 28 Q50 21 77 28" fill="none" stroke="#e8ecf0" strokeWidth="3.2" strokeLinecap="round" />
        </>
      );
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
    case "Cornrows":
      return (
        <g fill={c} stroke={shade(c, -0.35)} strokeWidth="1">
          <path d="M22 42 Q20 12 50 10 Q80 12 78 42 Q70 24 50 24 Q30 24 22 42 Z" stroke="none" />
          {[32, 41, 50, 59, 68].map((x) => (
            <path key={x} d={`M${x} 13 Q${x} 20 ${x} 26`} fill="none" strokeWidth="2.2" strokeLinecap="round" />
          ))}
        </g>
      );
    case "Locs":
    case "Dreadlocks":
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
    case "Mullet":
      return <path d="M22 40 Q22 12 50 11 Q78 12 78 40 L72 28 Q50 22 28 28 Z" fill={c} />;
    default:
      // Short crop, crew cut, tied back, man bun, ponytail, long wavy.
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
    const facialRoll = r();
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
      beardKind: facialRoll < 0.16 ? "full" : facialRoll < 0.24 ? "goatee" : facialRoll < 0.31 ? "moustache" : facialRoll < 0.52 ? "stubble" : "none",
      ear: 5 + r() * 2,
    };
  }, [look.face_seed, look.skin_tone, look.hair_style, look.hair_colour]);
  const h = (size * 120) / 100;
  if (portrait) {
    return <img src={portrait} width={size} height={h} className="face portrait" alt={title ?? ""} style={{ objectFit: "cover", borderRadius: 8 }} />;
  }
  const skin = SKIN_TONES[Math.min(5, Math.max(0, look.skin_tone - 1))];
  const hair = HAIR_COLOURS[look.hair_colour] ?? "#3a2416";
  const wide = { slim: 0, lean: 1, athletic: 2, stocky: 4, powerful: 5 }[look.build] ?? 2;
  const headW = 25 + wide * 0.8;
  const jawW = headW - 6 + f.jaw * 4 + wide * 0.4;
  const line = shade(skin, -0.35);
  const beardKind = look.facial_hair ?? f.beardKind;
  const attire = look.attire ?? "tracksuit";
  const head = `M${50 - headW} 46 Q${50 - headW} 18 50 17 Q${50 + headW} 18 ${50 + headW} 46 Q${50 + headW} 70 ${50 + jawW * 0.55} 82 Q50 92 ${50 - jawW * 0.55} 82 Q${50 - headW} 70 ${50 - headW} 46 Z`;
  const shoulderPath = `M${8 - wide} 120 Q${10 - wide} 98 36 94 L64 94 Q${90 + wide} 98 ${92 + wide} 120 Z`;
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
        {/* shoulders and attire */}
        {attire === "suit" ? (
          <>
            <path d={shoulderPath} fill="#1f252c" />
            {/* white dress shirt & tie */}
            <path d="M39 94 L50 118 L61 94 Z" fill="#f5f7f9" />
            <path d="M47 97 L53 97 L51.6 102 L53 118 L50 120 L47 118 L48.4 102 Z" fill={shirt} />
            {/* blazer lapels */}
            <path d="M36 94 L44 108 L39 112 L46 120 M64 94 L56 108 L61 112 L54 120" fill="none" stroke="#313942" strokeWidth="2.2" strokeLinejoin="round" />
          </>
        ) : attire === "knit" ? (
          <>
            <path d={shoulderPath} fill={shade(shirt, -0.35)} />
            <path d="M40 94 L50 104 L60 94 Z" fill="#f4f6f8" />
            <path d="M38 94 Q50 108 62 94" fill="none" stroke={shade(shirt, -0.5)} strokeWidth="3.2" />
            <line x1="50" y1="104" x2="50" y2="117" stroke="#d5dce3" strokeWidth="1.5" strokeLinecap="round" />
          </>
        ) : (
          <>
            <path d={shoulderPath} fill={shirt} />
            <path d="M38 94 L50 106 L62 94" fill="none" stroke={collar} strokeWidth="4" />
          </>
        )}
        <rect x="42" y="80" width="16" height="16" fill={skin} />
        {/* ears */}
        <ellipse cx={50 - headW + 1} cy="52" rx={f.ear * 0.6} ry={f.ear} fill={skin} stroke={line} strokeWidth="0.8" />
        <ellipse cx={50 + headW - 1} cy="52" rx={f.ear * 0.6} ry={f.ear} fill={skin} stroke={line} strokeWidth="0.8" />
        <path d={head} fill={skin} stroke={line} strokeWidth="1" />
        {(beardKind === "full" || beardKind === "stubble") && (
          <path
            d={`M${50 - jawW * 0.7} 62 Q${50 - jawW * 0.6} 80 ${50 - jawW * 0.5} 82 Q50 93 ${50 + jawW * 0.5} 82 Q${50 + jawW * 0.6} 80 ${50 + jawW * 0.7} 62 Q50 74 ${50 - jawW * 0.7} 62 Z`}
            fill={hair}
            opacity={beardKind === "full" ? 0.85 : 0.25}
          />
        )}
        {beardKind === "goatee" && (
          <path d="M42 74 Q50 88 58 74 Q54 80 50 80 Q46 80 42 74 Z" fill={hair} opacity="0.82" />
        )}
        {beardKind === "moustache" && (
          <path d={`M${50 - f.mouthW * 0.65} ${f.eyeY + f.noseLen + 6} Q50 ${f.eyeY + f.noseLen + 3} ${50 + f.mouthW * 0.65} ${f.eyeY + f.noseLen + 6}`} stroke={hair} strokeWidth="2.8" fill="none" strokeLinecap="round" />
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
        {/* eyewear */}
        {look.glasses && (
          <g fill="rgba(255,255,255,0.16)" stroke="#1e2228" strokeWidth="1.6">
            <rect x={50 - f.eyeGap - 7.5} y={f.eyeY - 5.2} width="15" height="10.4" rx="2.8" />
            <rect x={50 + f.eyeGap - 7.5} y={f.eyeY - 5.2} width="15" height="10.4" rx="2.8" />
            <path d={`M${50 - f.eyeGap + 7.5} ${f.eyeY - 0.5} Q50 ${f.eyeY - 2.2} ${50 + f.eyeGap - 7.5} ${f.eyeY - 0.5}`} fill="none" />
            <line x1={50 - headW + 1} y1={f.eyeY - 1} x2={50 - f.eyeGap - 7.5} y2={f.eyeY - 1} />
            <line x1={50 + f.eyeGap + 7.5} y1={f.eyeY - 1} x2={50 + headW - 1} y2={f.eyeY - 1} />
          </g>
        )}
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
