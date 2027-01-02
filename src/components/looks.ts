import type { LookOutfit, MatchLook } from "../types";

// What a person can look like: every choice of the appearance editor, with its
// name. No drawing in here. Face.tsx draws them flat, and live/three in 3D.

export const SKIN_TONES = ["#f6d7c3", "#eac0a0", "#d49f7a", "#b57b55", "#8d5a3b", "#5e3b27"];

/** The colours that people are born with or grow into. `lookFromSeed` picks from these, so new ones go below. */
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
export const MORE_COLOURS: Record<string, string> = {
  Chestnut: "#6b3a22",
  Copper: "#a8481f",
  "Dark blond": "#a98a58",
  "Strawberry blond": "#cb8f58",
  White: "#e6e5df",
};
export const DYES: Record<string, string> = {
  Burgundy: "#5e1626",
  "Bright red": "#b0222b",
  Orange: "#d8692a",
  Pink: "#d9749f",
  Purple: "#5d3a8a",
  Blue: "#2f5fb0",
  Teal: "#1f8a8c",
  Green: "#3f8b45",
};
/** Other names for them in the databases. */
const ALSO: Record<string, string> = { blonde: "#d8b56a", fair: "#d8b56a", platinum: "#eadfa9", red: "#9c3a1e" };
const named = new Map(
  Object.entries({ ...HAIR_COLOURS, ...MORE_COLOURS, ...DYES }).map(([name, hex]) => [name.toLowerCase(), hex]).concat(Object.entries(ALSO)) as [string, string][],
);
/** A hair colour by its name, or any other as a hex number. Nothing when nobody knows it. */
export const hairColour = (name?: string | null) => (name?.startsWith("#") ? name : named.get(name?.toLowerCase() ?? ""));

/** Every hair style of the 3D model. */
export const HAIR_GROUPS: [string, string[]][] = [
  ["Very short", ["Clean bald", "Shaved", "Induction cut", "Buzz cut", "Crew cut", "Receding", "Horseshoe"]],
  ["Fades", ["Buzz cut fade", "Low fade", "Fade", "High fade", "Skin fade", "Fade with lines", "Taper", "High-top fade", "Flat top"]],
  ["Short", ["Short crop", "Textured crop", "French crop", "Caesar cut", "Ivy league", "Side parting", "Hard parting", "Comb-over", "Spiky", "Messy", "Faux hawk", "Mohawk", "Pixie cut"]],
  ["Swept back", ["Quiff", "Pompadour", "Slicked back", "Undercut", "Bro flow"]],
  ["Medium", ["Curtains", "Messy fringe", "Bowl cut", "Mop top", "Mullet", "Shag", "Bob", "Bob with a fringe"]],
  ["Curls, locs and braids", ["Curly top", "Mini afro", "Afro", "Sponge curls", "Twists", "Short locs", "Locs", "Dreadlocks", "Locs tied back", "Braids", "Cornrows", "Cornrow braids"]],
  ["Long", ["Shoulder length", "Long straight", "Long with a fringe", "Long wavy", "Long curly"]],
  ["Tied up", ["Ponytail", "High ponytail", "Long tied back", "Half up", "Man bun", "Top knot", "Low bun", "Space buns", "French plait", "Two plaits"]],
];

/** A beard or moustache, as the few fields that make it. */
export const BEARDS: [string, Partial<MatchLook>][] = [
  ["Clean-shaven", { facial_hair: "clean_shaven" }],
  ["Light stubble", { facial_hair: "stubble", beard_density: 30 }],
  ["Heavy stubble", { facial_hair: "stubble", beard_density: 100 }],
  ["Short beard", { facial_hair: "beard", beard_length: "short" }],
  ["Full beard", { facial_hair: "beard", beard_length: "medium" }],
  ["Long beard", { facial_hair: "beard", beard_length: "long" }],
  ["Very long beard", { facial_hair: "beard", beard_length: "very_long" }],
  ["Chin strap", { facial_hair: "chin_strap" }],
  ["Mutton chops", { facial_hair: "mutton_chops" }],
  ["Goatee", { facial_hair: "goatee" }],
  ["Circle beard", { facial_hair: "circle_beard" }],
  ["Van Dyke", { facial_hair: "van_dyke" }],
  ["Anchor", { facial_hair: "anchor" }],
  ["Balbo", { facial_hair: "balbo" }],
  ["Soul patch", { facial_hair: "soul_patch" }],
  ["Moustache", { facial_hair: "moustache", moustache: "chevron" }],
  ["Pencil moustache", { facial_hair: "moustache", moustache: "pencil" }],
  ["Handlebar", { facial_hair: "moustache", moustache: "handlebar" }],
  ["Walrus", { facial_hair: "moustache", moustache: "walrus" }],
  ["Horseshoe", { facial_hair: "moustache", moustache: "horseshoe" }],
];

type Words = [string, string][];
/** As the fields of the database spell them. Only what can be seen in 3D. */
export const UNDERTONES: Words = [["neutral", "Neutral"], ["warm", "Warm"], ["cool", "Cool"], ["olive", "Olive"]];
export const COMPLEXIONS: Words = [["even", "Even"], ["ruddy", "Ruddy"], ["weathered", "Weathered"]];
export const SKIN_TEXTURES: Words = [["smooth", "Smooth"], ["normal", "Normal"], ["rough", "Rough"]];
export const FACE_SHAPES: Words = [["oval", "Oval"], ["round", "Round"], ["square", "Square"], ["long", "Long"]];
export const JAWS: Words = [["soft", "Soft"], ["rounded", "Rounded"], ["square", "Square"]];
export const CHINS: Words = [["rounded", "Rounded"], ["pointed", "Pointed"], ["square", "Square"], ["receding", "Receding"]];
export const NOSES: Words = [["straight", "Straight"], ["narrow", "Narrow"], ["broad", "Broad"], ["aquiline", "Aquiline"], ["button", "Button"], ["flat", "Flat"]];
export const LIPS: Words = [["bow", "Usual"], ["thin", "Thin"], ["full", "Full"]];
export const EYE_SHAPES: Words = [["almond", "Almond"], ["round", "Round"], ["hooded", "Hooded"], ["deep_set", "Deep-set"], ["upturned", "Upturned"], ["downturned", "Downturned"]];
export const EYE_COLOURS: [string, string, string][] = [
  ["brown", "Brown", "#5b3a20"],
  ["dark_brown", "Dark brown", "#2f1d12"],
  ["hazel", "Hazel", "#7d6231"],
  ["amber", "Amber", "#a86f24"],
  ["green", "Green", "#587248"],
  ["blue", "Blue", "#5683ab"],
  ["grey", "Grey", "#8a969e"],
];
export const BROWS: Words = [["rounded", "Rounded"], ["straight", "Straight"], ["arched", "Arched"]];
export const HAIRLINES: Words = [["straight", "Straight"], ["rounded", "Rounded"], ["m_shaped", "M-shaped"], ["widows_peak", "Widow's peak"], ["high", "High"], ["receding", "Receding"]];
export const PARTINGS: Words = [["none", "As the style"], ["left", "Left"], ["centre", "Centre"], ["right", "Right"]];
export const HAIR_TEXTURES: Words = [["straight", "Straight"], ["wavy", "Wavy"], ["curly", "Curly"], ["coily", "Coily"]];
export const HAIR_LENGTHS = ["shaved", "buzz", "short", "medium", "long", "very_long"];
export const SIDEBURNS: Words = [["none", "None"], ["short", "Short"], ["medium", "Medium"], ["long", "Long"]];
export const ACCESSORIES: Words = [["headband", "Headband"], ["alice_band", "Alice band"], ["bandana", "Bandana"], ["hair_tie", "Hair tie"]];
export const BUILDS = ["slim", "lean", "athletic", "stocky", "powerful"];
export const FRAME_SHAPES: Words = [["rectangle", "Rectangle"], ["square", "Square"], ["round", "Round"], ["oval", "Oval"], ["aviator", "Aviator"], ["browline", "Browline"], ["cat_eye", "Cat eye"], ["rimless", "Rimless"]];

export const TOPS: [LookOutfit["top"], string][] = [["jacket", "Suit"], ["shirt", "Shirt"], ["jumper", "Jumper"], ["zip", "Track top"], ["hoodie", "Hoodie"]];
export const TOP_PATTERNS: [NonNullable<LookOutfit["pattern"]>, string][] = [["plain", "Plain"], ["stripes", "Fine stripes"], ["check", "Check"], ["marl", "Marl"], ["hoops", "Chest stripe"]];
export const TROUSERS: [LookOutfit["trousers"], string][] = [["wool", "Suit trousers"], ["chino", "Chinos"], ["denim", "Jeans"]];

/** Ready-made clothes. */
export const OUTFITS: [string, LookOutfit][] = [
  ["Suit and tie", { top: "jacket", colour: "#262e3b", under: "#f2f2ee", tie: "#7a2230", trousers: "wool", trousers_colour: "#262e3b", shoes: "#131313" }],
  ["Suit, open collar", { top: "jacket", colour: "#3f4349", under: "#f2f2ee", trousers: "wool", trousers_colour: "#3f4349", shoes: "#3a2619" }],
  ["Black suit", { top: "jacket", colour: "#17191c", under: "#f2f2ee", tie: "#17191c", trousers: "wool", trousers_colour: "#17191c", shoes: "#131313" }],
  ["Blazer and chinos", { top: "jacket", colour: "#2b3f5c", under: "#dfe8f2", trousers: "chino", trousers_colour: "#a8997c", shoes: "#5a3a24" }],
  ["Shirt", { top: "shirt", colour: "#a9c1dc", trousers: "chino", trousers_colour: "#33373d", shoes: "#3a2619" }],
  ["Checked shirt", { top: "shirt", colour: "#dcd6c8", second: "#7f4a3f", pattern: "check", trousers: "denim", trousers_colour: "#2f3c50", shoes: "#5a3a24" }],
  ["Jumper", { top: "jumper", colour: "#3b4653", trousers: "chino", trousers_colour: "#33373d", shoes: "#3a2619" }],
  ["Burgundy jumper", { top: "jumper", colour: "#6a2b34", trousers: "denim", trousers_colour: "#2f3c50", shoes: "#e9e9e4" }],
  ["Hoodie", { top: "hoodie", colour: "#8a8f94", second: "#5e6368", pattern: "marl", trousers: "denim", trousers_colour: "#22262d", shoes: "#e9e9e4" }],
  ["Track top", { top: "zip", colour: "#1f2a3a", second: "#e8eaec", trousers: "chino", trousers_colour: "#1f2328", shoes: "#131313" }],
];
