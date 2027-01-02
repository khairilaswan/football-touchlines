import { BEARDS, DYES, EYE_COLOURS, HAIR_COLOURS, HAIR_GROUPS, MORE_COLOURS, OUTFITS } from "../../components/looks";
import type { LookOutfit, MatchLook } from "../../types";

// What the appearance editor does to a look, and where it looks from. No
// drawing in here.

export type Sex = "man" | "woman";
/** A player is shown in the kit, and everybody else in clothes. */
export type Part = "ideas" | "skin" | "face" | "eyes" | "hair" | "beard" | "body" | "marks" | "clothes" | "glasses";
/** Where to look from. */
export type Shot = "face" | "side" | "back" | "bust" | "whole";
export type Mood = "calm" | "smile" | "stern";

/** The parts of the editor, and the view that shows each best. */
export const PARTS: [Part, string, Shot][] = [
  ["ideas", "Ready-made looks", "bust"],
  ["skin", "Skin", "face"],
  ["face", "Face shape", "face"],
  ["eyes", "Eyes and eyebrows", "face"],
  ["hair", "Hair", "face"],
  ["beard", "Facial hair", "face"],
  ["marks", "Scars and tattoos", "bust"],
  ["body", "Body", "whole"],
  ["clothes", "Clothes", "whole"],
  ["glasses", "Glasses", "face"],
];
export const partsFor = (sex: Sex, player: boolean) => PARTS.filter(([part]) => !(part === "beard" && sex === "woman") && !(player && (part === "clothes" || part === "glasses" || part === "ideas")));

/** The game leaves out what nobody chose, so an undone choice has to go, too. */
export function put(look: MatchLook, change: Partial<MatchLook>): MatchLook {
  const next = { ...look, ...change };
  for (const key of Object.keys(next) as (keyof MatchLook)[]) if (next[key] === undefined) delete next[key];
  return next;
}

// -------------------------------------------------------------------- hair

/** A style as its picture shows it: no longer, shorter, curlier or balder. */
export const cut = (look: MatchLook, hair_style: string) =>
  put(look, { hair_style, hair_length: undefined, hair_texture: undefined, ...((look.baldness ?? 0) > 85 && { baldness: 0 }) });
/** Brows and beard go along, unless somebody gave them a colour of their own. A dye leaves them as they were. */
export function coloured(look: MatchLook, name: string): MatchLook {
  if (name in DYES || name.startsWith("#")) return put(look, { dyed_hair_colour: name, beard_colour: look.beard_colour || look.hair_colour, brow_colour: look.brow_colour || look.hair_colour });
  const along = (own?: string) => (!own || own === look.hair_colour ? name : own);
  return put(look, { hair_colour: name, natural_hair_colour: name, dyed_hair_colour: undefined, brow_colour: along(look.brow_colour), beard_colour: along(look.beard_colour) });
}

export const shaven = (look: MatchLook, beard: Partial<MatchLook>) => put(look, { moustache: undefined, beard_length: undefined, beard_density: undefined, ...beard });
/** Which of the ready-made beards somebody has. */
export function beardOf(look: Partial<MatchLook>): string {
  const { facial_hair = "clean_shaven", moustache, beard_density } = look;
  const same = BEARDS.filter(([, b]) => b.facial_hair === facial_hair);
  if (facial_hair === "stubble") return same[(beard_density || 50) > 65 ? 1 : 0][0];
  if (facial_hair === "beard") return (same.find(([, b]) => b.beard_length === (look.beard_length ?? "short")) ?? same[0])[0];
  if (facial_hair === "moustache") return (same.find(([, b]) => b.moustache === moustache) ?? same[0])[0];
  return (same[0] ?? BEARDS[0])[0];
}

// -------------------------------------------------------------------- face

/** Proportions that a shape decides: they start again when another shape is picked. */
const DECIDES: Partial<Record<keyof MatchLook, (keyof MatchLook)[]>> = {
  face_shape: ["face_width", "chin_length"],
  jaw: ["jaw_width"],
  chin: ["chin_depth"],
  nose: ["nose_width", "nose_bridge", "nose_length"],
  eye_shape: ["eye_depth", "eye_tilt"],
  lip_shape: ["lip_fullness"],
};
export const shaped = (look: MatchLook, field: "face_shape" | "jaw" | "chin" | "nose" | "eye_shape" | "lip_shape", value: string) =>
  put(look, { [field]: value, ...Object.fromEntries((DECIDES[field] ?? []).map((line) => [line, undefined])) });
/** Another face with the same hair, skin and clothes. */
export const another = (look: MatchLook, random: () => number): MatchLook =>
  put(look, { face_seed: Math.floor(random() * 1e9), ...Object.fromEntries(Object.values(DECIDES).flat().concat(["eye_spacing", "eye_height", "mouth_width", "mouth_corners"]).map((line) => [line, undefined])) });

// ------------------------------------------------------------------- marks

type Mark = { place: string; size: number };
/** Small, medium, large, and none again. */
export function marked(all: Mark[] | undefined, place: string): Mark[] {
  const size = (all?.find((m) => m.place === place)?.size ?? 0) + 1,
    rest = (all ?? []).filter((m) => m.place !== place);
  return size > 3 ? rest : [...rest, { place, size }];
}

// ------------------------------------------------------------------- ideas

const beard = (name: string) => BEARDS.find(([b]) => b === name)![1],
  outfit = (name: string): LookOutfit => OUTFITS.find(([o]) => o === name)![1];
const glasses = (frames: string, frame_colour: string): Partial<MatchLook> => ({ eyewear: "glasses", frames, frame_colour });
const PLAIN: Partial<MatchLook> = { greying: 0, beard_greying: 0, baldness: 0, hair_length: undefined, hair_texture: undefined, eyewear: undefined, frames: undefined, frame_colour: undefined, hair_accessory: undefined, wrinkles: 20 };
/** Hair, beard, clothes and glasses that go together. Face, skin and body stay. */
export const IDEAS: Record<Sex, [string, Partial<MatchLook>][]> = {
  man: [
    ["The tactician", { hair_style: "Slicked back", greying: 45, ...beard("Short beard"), beard_greying: 60, outfit: outfit("Black suit"), wrinkles: 45 }],
    ["The professor", { hair_style: "Side parting", greying: 75, ...beard("Clean-shaven"), ...glasses("round", "#3a2a1e"), outfit: outfit("Blazer and chinos"), wrinkles: 55 }],
    ["The modern coach", { hair_style: "Skin fade", ...beard("Heavy stubble"), outfit: outfit("Jumper") }],
    ["Old school", { hair_style: "Comb-over", greying: 90, ...beard("Moustache"), beard_greying: 90, outfit: outfit("Suit and tie"), wrinkles: 75 }],
    ["The firebrand", { hair_style: "Messy", ...beard("Full beard"), outfit: outfit("Track top") }],
    ["Clean and bald", { hair_style: "Clean bald", ...beard("Light stubble"), outfit: outfit("Suit, open collar"), wrinkles: 35 }],
    ["The artist", { hair_style: "Shoulder length", ...beard("Van Dyke"), outfit: outfit("Burgundy jumper") }],
    ["The analyst", { hair_style: "Textured crop", ...beard("Clean-shaven"), ...glasses("browline", "#1b1c1f"), outfit: outfit("Checked shirt") }],
    ["The rebel", { hair_style: "Undercut", ...beard("Circle beard"), outfit: outfit("Hoodie") }],
  ],
  woman: [
    ["The tactician", { hair_style: "Low bun", outfit: outfit("Black suit") }],
    ["The professor", { hair_style: "Bob", greying: 55, ...glasses("round", "#3a2a1e"), outfit: outfit("Blazer and chinos"), wrinkles: 45 }],
    ["The modern coach", { hair_style: "Ponytail", outfit: outfit("Track top") }],
    ["The captain", { hair_style: "French plait", outfit: outfit("Suit, open collar") }],
    ["The firebrand", { hair_style: "Long curly", outfit: outfit("Burgundy jumper") }],
    ["The analyst", { hair_style: "Bob with a fringe", ...glasses("cat_eye", "#1b1c1f"), outfit: outfit("Checked shirt") }],
    ["The classic", { hair_style: "Long wavy", outfit: outfit("Shirt") }],
    ["Short and sharp", { hair_style: "Pixie cut", outfit: outfit("Jumper") }],
    ["The rebel", { hair_style: "Space buns", outfit: outfit("Hoodie") }],
  ],
};
export const dressedUp = (look: MatchLook, idea: Partial<MatchLook>) => put(shaven(look, {}), { ...PLAIN, ...idea });

// ------------------------------------------------------------------ chance

type Random = () => number;
const any = <V>(r: Random, list: readonly V[]) => list[Math.floor(r() * list.length) % list.length];
const group = (...names: string[]) => HAIR_GROUPS.filter(([name]) => names.includes(name)).flatMap(([, styles]) => styles);
const HERS = [...group("Long", "Tied up"), "Long wavy", "Shoulder length", "Ponytail", "Bob", "Bob with a fringe", "Pixie cut", "Shag", "Curtains"].filter((s) => s !== "Man bun" && s !== "Top knot"),
  HIS = [...group("Very short", "Fades", "Short", "Swept back"), "Curtains", "Messy fringe", "Mullet", "Man bun", "Shoulder length"].filter((s) => s !== "Pixie cut" && s !== "Flat top" && s !== "High-top fade"),
  CURLS = group("Curls, locs and braids");
const NATURAL = { light: ["Brown", "Dark brown", "Light brown", "Blond", "Dark blond", "Chestnut", "Auburn", "Ginger", "Black", "Strawberry blond"], dark: ["Black", "Jet black", "Dark brown"] };

/** One part of a look by chance, and everything else as it was. */
export function shuffled(look: MatchLook, part: Part, sex: Sex, r: Random): MatchLook {
  const dark = look.skin_tone >= 5;
  if (part === "skin") return put(look, { skin_tone: any(r, [1, 2, 3, 4, 5, 6]), skin_shade: any(r, [1, 2, 3]), undertone: any(r, ["neutral", "warm", "cool", "olive"]), freckles: r() < 0.25 ? Math.round(15 + 60 * r()) : 0, wrinkles: Math.round(70 * r()) });
  if (part === "face") return put(another(look, r), sex === "woman" ? { jaw_width: Math.round(10 + 35 * r()), face_width: Math.round(25 + 35 * r()) } : {});
  if (part === "eyes") return put(look, { eye_shape: any(r, ["almond", "almond", "round", "hooded", "deep_set", "upturned", "downturned"]), eye_colour: any(r, dark ? ["brown", "dark_brown"] : EYE_COLOURS.map(([key]) => key)), brow_shape: any(r, ["rounded", "straight", "arched"]), brow_thickness: Math.round(sex === "woman" ? 12 + 35 * r() : 25 + 55 * r()), eye_tilt: undefined, eye_depth: undefined });
  if (part === "hair") {
    const curls = r() < (dark ? 0.6 : 0.08),
      style = any(r, curls ? CURLS : sex === "woman" ? HERS : HIS);
    return put(coloured(cut(look, style), any(r, dark ? NATURAL.dark : NATURAL.light)), { greying: r() < 0.35 ? Math.round(90 * r()) : 0, hair_accessory: undefined });
  }
  if (part === "beard") return sex === "woman" ? look : shaven(look, r() < 0.4 ? BEARDS[0][1] : any(r, BEARDS)[1]);
  if (part === "body") return put(look, { build: any(r, ["slim", "lean", "athletic", "athletic", "stocky"]), height_cm: Math.round((sex === "woman" ? 160 : 173) + 16 * r()), weight_kg: undefined });
  if (part === "clothes") return put(look, { outfit: any(r, OUTFITS)[1] });
  if (part === "glasses") return put(look, r() < 0.5 ? glasses(any(r, ["rectangle", "square", "round", "oval", "browline", "rimless"]), any(r, ["#1b1c1f", "#3a2a1e", "#6b4a2c", "#2b3f5c", "#8a8f94"])) : { eyewear: undefined });
  return look;
}
/** Somebody new from head to toe, for a new manager. */
export const someone = (sex: Sex, r: Random): MatchLook & { face_seed: number } =>
  (["skin", "face", "eyes", "hair", "beard", "body", "clothes"] as const).reduce<MatchLook>((look, part) => shuffled(look, part, sex, r), { skin_tone: 3, hair_style: "Short crop", hair_colour: "Brown", build: "athletic" }) as MatchLook & { face_seed: number };

/** All colours that hair has by nature. */
export const NATURALS = { ...HAIR_COLOURS, ...MORE_COLOURS };
const sorted = (look: MatchLook) => JSON.stringify(Object.entries(look).sort(([a], [b]) => (a < b ? -1 : 1)));
export const changed = (a: MatchLook, b: MatchLook) => sorted(a) !== sorted(b);
