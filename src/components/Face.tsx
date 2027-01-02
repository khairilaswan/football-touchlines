import { useMemo } from "react";
import type { MatchLook } from "../types";
import { pick, rng, shade, uid } from "./art";
import { BUILDS, EYE_COLOURS, HAIR_COLOURS, hairColour, SKIN_TONES } from "./looks";

/** What the drawn face shows. It knows every field of a person's look, and the shirt and glasses that some screens put on top. */
export type FaceLook = Pick<MatchLook, "skin_tone" | "hair_style" | "hair_colour" | "build"> &
  Partial<MatchLook> & {
    glasses?: boolean;
    attire?: FaceAttire;
  };
export type FaceAttire = "tracksuit" | "suit" | "knit";

/** The styles that `lookFromSeed` picks from. A longer list would give everybody without a record another face. */
const HAIR_STYLES = [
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

/** The shape that comes closest to a style of the 3D model, for those without a shape of their own. */
const LIKE: Record<string, string> = {
  "Induction cut": "Shaved",
  "Buzz cut fade": "Buzz cut",
  "Low fade": "Fade",
  "High fade": "Fade",
  "Skin fade": "Fade",
  "Fade with lines": "Fade",
  Taper: "Fade",
  "High-top fade": "Flat top",
  "French crop": "Textured crop",
  "Caesar cut": "Textured crop",
  "Ivy league": "Side parting",
  "Hard parting": "Side parting",
  "Pixie cut": "Side parting",
  Messy: "Messy fringe",
  "Faux hawk": "Mohawk",
  "Mop top": "Bowl cut",
  "Mini afro": "Curly top",
  "Sponge curls": "Curly top",
  "Short locs": "Textured crop",
  "Locs tied back": "Cornrows",
  "Cornrow braids": "Cornrows",
  "High ponytail": "Ponytail",
  "Half up": "Long wavy",
  "Long curly": "Long wavy",
  "Top knot": "Man bun",
  "Low bun": "Long tied back",
  "French plait": "Long tied back",
};

/** Hair drawn behind the head (long and volume styles). */
function backHair(style: string, c: string) {
  switch (style) {
    case "Bob":
    case "Bob with a fringe":
      return <path d="M20 40 Q20 11 50 10 Q80 11 80 40 L82 68 Q74 74 68 68 V46 H32 V68 Q26 74 18 68 Z" fill={c} />;
    case "Shoulder length":
    case "Shag":
    case "Bro flow":
      return <path d="M20 40 Q20 11 50 10 Q80 11 80 40 L83 84 Q74 92 69 84 V46 H31 V84 Q26 92 17 84 Z" fill={c} />;
    case "Long straight":
    case "Long with a fringe":
      return <path d="M20 40 Q20 11 50 10 Q80 11 80 40 L83 108 H67 V46 H33 V108 H17 Z" fill={c} />;
    case "Space buns":
      return (
        <g fill={c}>
          <circle cx="27" cy="14" r="9" />
          <circle cx="73" cy="14" r="9" />
        </g>
      );
    case "Two plaits":
      return (
        <g fill={c}>
          {[23, 77].flatMap((x) => [62, 70, 78, 86, 94].map((y) => <ellipse key={`${x}${y}`} cx={x} cy={y} rx="5" ry="5.5" />))}
        </g>
      );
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
    case "Flat top":
      return <path d="M22 42 L23 8 Q50 3 77 8 L78 42 Q70 27 50 27 Q30 27 22 42 Z" fill={c} />;
    case "Bowl cut":
    case "Bob with a fringe":
    case "Long with a fringe":
      return <path d="M21 50 Q18 10 50 9 Q82 10 79 50 L74 40 Q50 35 26 40 Z" fill={c} />;
    case "Horseshoe":
      return <path d="M23 52 Q20 36 25 30 Q29 38 29 52 Z M77 52 Q80 36 75 30 Q71 38 71 52 Z" fill={c} />;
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

/** Hair that has gone grey, 0 to 100, the way the 3D model greys it. */
function greyed(colour: string, share = 0) {
  const k = (share / 100) ** 1.5,
    at = (hex: string, i: number) => parseInt(hex.slice(i, i + 2), 16);
  return k ? "#" + [1, 3, 5].map((i) => Math.round(at(colour, i) * (1 - k) + at("#a6a39b", i) * k).toString(16).padStart(2, "0")).join("") : colour;
}

/** What grows on the face. Somebody whose record does not say gets what the seed decides. */
function Beard({ look, seeded, hair, jaw, mouth, lip }: { look: FaceLook; seeded: string; hair: string; jaw: number; mouth: number; lip: number }) {
  const kind = look.facial_hair ?? seeded,
    full = kind === "full" || kind === "beard",
    upper = kind === "moustache" || look.moustache ? (look.moustache ?? "chevron") : /full|beard|goatee|balbo|anchor|van_dyke/.test(kind) && look.facial_hair ? (kind === "anchor" ? "pencil" : kind === "van_dyke" ? "handlebar" : "chevron") : "none",
    long = { long: 9, very_long: 20 }[look.beard_length ?? ""] ?? 0,
    half = mouth * 0.65;
  if (kind === "none" || kind === "clean_shaven") return null;
  return (
    <g>
      {(full || kind === "stubble") && (
        <path
          d={`M${50 - jaw * 0.7} 62 Q${50 - jaw * 0.6} 80 ${50 - jaw * 0.5} ${82 + long * 0.6} Q50 ${93 + long * 1.4} ${50 + jaw * 0.5} ${82 + long * 0.6} Q${50 + jaw * 0.6} 80 ${50 + jaw * 0.7} 62 Q50 74 ${50 - jaw * 0.7} 62 Z`}
          fill={hair}
          opacity={full ? 0.85 : look.beard_density ? 0.12 + 0.0026 * look.beard_density : 0.25}
        />
      )}
      {kind === "chin_strap" && <path d={`M${50 - jaw} 60 Q${50 - jaw * 0.75} 82 50 88 Q${50 + jaw * 0.75} 82 ${50 + jaw} 60`} fill="none" stroke={hair} strokeWidth="4" opacity="0.8" />}
      {kind === "mutton_chops" &&
        [-1, 1].map((s) => <path key={s} d={`M${50 + s * jaw * 1.12} 54 L${50 + s * jaw * 0.72} 62 Q${50 + s * jaw * 0.55} 76 ${50 + s * jaw * 0.62} 80 Q${50 + s * jaw} 72 ${50 + s * jaw * 1.12} 54 Z`} fill={hair} opacity="0.85" />)}
      {/goatee|circle_beard|van_dyke|anchor|balbo/.test(kind) && <path d={kind === "balbo" || kind === "anchor" ? "M37 72 Q50 94 63 72 Q56 82 50 81 Q44 82 37 72 Z" : "M42 74 Q50 88 58 74 Q54 80 50 80 Q46 80 42 74 Z"} fill={hair} opacity="0.82" />}
      {kind === "circle_beard" && <ellipse cx="50" cy={lip + 4} rx={half + 2.5} ry="8" fill="none" stroke={hair} strokeWidth="2.6" opacity="0.82" />}
      {kind === "soul_patch" && <ellipse cx="50" cy={lip + 9.5} rx="1.8" ry="2.6" fill={hair} opacity="0.85" />}
      {upper !== "none" && (
        <path
          d={
            upper === "horseshoe" ? `M${50 - half - 1} 84 V${lip + 1} Q50 ${lip - 4} ${50 + half + 1} ${lip + 1} V84`
            : upper === "handlebar" ? `M${50 - half - 5} ${lip - 4} Q${50 - half} ${lip + 2} 50 ${lip - 2} Q${50 + half} ${lip + 2} ${50 + half + 5} ${lip - 4}`
            : `M${50 - half} ${lip} Q50 ${lip - 3} ${50 + half} ${lip}`
          }
          stroke={hair}
          strokeWidth={{ pencil: 1.2, walrus: 5 }[upper] ?? 2.8}
          fill="none"
          strokeLinecap="round"
        />
      )}
    </g>
  );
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
  const skin = shade(SKIN_TONES[Math.min(5, Math.max(0, look.skin_tone - 1))], look.skin_shade ? 0.07 * (2 - look.skin_shade) : 0);
  const bald = (look.baldness ?? 0) > 85 || look.hair_length === "shaved",
    style = bald ? "Clean bald" : (LIKE[look.hair_style] ?? look.hair_style);
  const hair = greyed(hairColour(look.dyed_hair_colour || look.hair_colour) ?? "#3a2416", look.greying),
    beard = greyed(hairColour(look.beard_colour || (look.dyed_hair_colour && look.hair_colour)) ?? hair, look.beard_greying);
  const wide = { slim: 0, lean: 1, athletic: 2, stocky: 4, powerful: 5 }[look.build] ?? 2;
  const headW = 25 + wide * 0.8 + ({ round: 1.4, square: 1.4, long: -1.6 }[look.face_shape ?? ""] ?? 0);
  const jawW = headW - 6 + f.jaw * 4 + wide * 0.4;
  const line = shade(skin, -0.35);
  const own = look.outfit,
    attire = own ? ({ jacket: "suit", jumper: "knit", shirt: "shirt", zip: "tracksuit", hoodie: "hoodie" } as const)[own.top] : (look.attire ?? "tracksuit"),
    cloth = own?.colour ?? (attire === "suit" ? "#1f252c" : attire === "knit" ? shade(shirt, -0.35) : shirt);
  const band = look.hair_accessory ?? (look.hair_style === "Headband" ? "headband" : null);
  const dark = look.eyewear === "sunglasses",
    lens = look.glasses || dark || look.eyewear === "glasses" ? ({ round: 5.2, oval: 4.8, aviator: 4.4, square: 1.6 }[look.frames ?? ""] ?? 2.8) : null,
    rim = look.frame_colour ?? "#1e2228";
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
        {backHair(style, hair)}
        {/* shoulders and attire */}
        {attire === "suit" ? (
          <>
            <path d={shoulderPath} fill={cloth} />
            {/* dress shirt & tie */}
            <path d="M39 94 L50 118 L61 94 Z" fill={own?.under ?? "#f5f7f9"} />
            {(!own || own.tie) && <path d="M47 97 L53 97 L51.6 102 L53 118 L50 120 L47 118 L48.4 102 Z" fill={own?.tie ?? shirt} />}
            {/* blazer lapels */}
            <path d="M36 94 L44 108 L39 112 L46 120 M64 94 L56 108 L61 112 L54 120" fill="none" stroke={own ? shade(cloth, 0.14) : "#313942"} strokeWidth="2.2" strokeLinejoin="round" />
          </>
        ) : attire === "knit" ? (
          <>
            <path d={shoulderPath} fill={cloth} />
            <path d="M40 94 L50 104 L60 94 Z" fill="#f4f6f8" />
            <path d="M38 94 Q50 108 62 94" fill="none" stroke={shade(cloth, -0.2)} strokeWidth="3.2" />
            <line x1="50" y1="104" x2="50" y2="117" stroke="#d5dce3" strokeWidth="1.5" strokeLinecap="round" />
          </>
        ) : (
          <>
            <path d={shoulderPath} fill={cloth} />
            {attire === "hoodie" ? (
              <path d="M33 95 Q50 116 67 95" fill="none" stroke={own?.second ?? shade(cloth, -0.2)} strokeWidth="6" />
            ) : (
              <path d="M38 94 L50 106 L62 94" fill="none" stroke={own ? (own.top === "zip" && own.second) || shade(cloth, 0.2) : collar} strokeWidth="4" />
            )}
          </>
        )}
        <rect x="42" y="80" width="16" height="16" fill={skin} />
        {/* ears */}
        <ellipse cx={50 - headW + 1} cy="52" rx={f.ear * 0.6} ry={f.ear} fill={skin} stroke={line} strokeWidth="0.8" />
        <ellipse cx={50 + headW - 1} cy="52" rx={f.ear * 0.6} ry={f.ear} fill={skin} stroke={line} strokeWidth="0.8" />
        <path d={head} fill={skin} stroke={line} strokeWidth="1" />
        <Beard look={look} seeded={f.beardKind} hair={beard} jaw={jawW} mouth={f.mouthW} lip={f.eyeY + f.noseLen + 6} />
        {topHair(style, hair)}
        {band && band !== "hair_tie" && (
          <path
            d={band === "alice_band" ? "M21 36 Q24 12 50 11 Q76 12 79 36" : "M23 30 Q50 22 77 30"}
            fill="none"
            stroke={look.accessory_colour ?? "#e8ecf0"}
            strokeWidth={band === "bandana" ? 8 : 3.2}
            strokeLinecap="round"
          />
        )}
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
            <circle cx={50 + s * f.eyeGap} cy={f.eyeY} r={f.eyeSize * 0.75} fill={EYE_COLOURS.find(([key]) => key === look.eye_colour)?.[2] ?? "#2b2420"} />
          </g>
        ))}
        {/* eyewear */}
        {lens !== null && (
          <g fill={dark ? "#14171ce8" : "rgba(255,255,255,0.16)"} stroke={rim} strokeWidth={look.frames === "rimless" ? 0.6 : 1.6}>
            <rect x={50 - f.eyeGap - 7.5} y={f.eyeY - 5.2} width="15" height="10.4" rx={lens} />
            <rect x={50 + f.eyeGap - 7.5} y={f.eyeY - 5.2} width="15" height="10.4" rx={lens} />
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
