// What a kit looks like, for everything that draws one: the flat shirts of the
// menus, the players of the 3D match and the kit editor. The names are those of
// crates/fsw-core/src/model/kit.rs.

/** In the order that the shader of the 3D players counts them. */
export const KIT_PATTERNS = [
  "plain",
  "stripes",
  "hoops",
  "halves",
  "sash",
  "chevron",
  "pinstripes",
  "contrast_sleeves",
  "wide_stripes",
  "centre_stripe",
  "chest_band",
  "quarters",
  "checks",
  "diamonds",
  "diagonals",
  "zigzag",
  "yoke",
  "fade",
] as const;
export type KitPattern = (typeof KIT_PATTERNS)[number];
export type Collar = "crew" | "v_neck" | "v_insert" | "polo" | "stand";
export type ShortsStyle = "piping" | "plain" | "panel" | "hem";
export type SocksStyle = "bands" | "plain" | "hoops" | "top" | "calf";
export type NumberStyle = "block" | "college" | "rounded" | "inline" | "sharp" | "stencil";
export type SponsorPlace = "middle" | "high" | "low";
export type SponsorSize = "small" | "regular" | "large";
export type CrestPlace = "left" | "centre";

/** How a kit is cut and printed. Whatever is missing is as the game always
 * drew it. A colour is `#rrggbb`, or `main` or `trim` for the kit's own two,
 * or `none` where the part can be left out. */
export interface KitDetails {
  pattern_colour?: string;
  pattern_edge?: string;
  plain_back?: boolean;
  collar?: Collar;
  collar_colour?: string;
  sleeves?: string;
  cuffs?: string;
  sides?: string;
  piping?: string;
  shorts_style?: ShortsStyle;
  shorts_trim?: string;
  socks_style?: SocksStyle;
  socks_trim?: string;
  number_style?: NumberStyle;
  number_colour?: string;
  number_edge?: string;
  sponsor_place?: SponsorPlace;
  sponsor_size?: SponsorSize;
  sponsor_colour?: string;
  crest_place?: CrestPlace;
}

/** A kit with every part spelled out. What can be left out is undefined then. */
export interface KitCut {
  pattern: KitPattern;
  /** Never `contrast_sleeves`: that is a plain kit with sleeves of their own. */
  patternColour: string;
  edge?: string;
  plainBack: boolean;
  collar: Collar;
  collarColour: string;
  /** Undefined when they go on with the body and its pattern. */
  sleeves?: string;
  cuffs?: string;
  sides?: string;
  piping?: string;
  shortsStyle: ShortsStyle;
  shortsTrim: string;
  socksStyle: SocksStyle;
  socksTrim: string;
  numberStyle: NumberStyle;
  /** Undefined for the detail colour, or black or white where that is hard to read. */
  number?: string;
  numberEdge?: string;
  sponsorPlace: SponsorPlace;
  sponsorSize: SponsorSize;
  sponsorColour?: string;
  crestPlace: CrestPlace;
}

export function kitCut(main: string, trim: string, pattern: KitPattern, d: KitDetails = {}): KitCut {
  const colour = (c: string | undefined, usual?: string) => (!c ? usual : c === "main" ? main : c === "trim" ? trim : c === "none" ? undefined : c);
  const patternColour = colour(d.pattern_colour, trim)!;
  const old = pattern === "contrast_sleeves";
  return {
    pattern: old ? "plain" : pattern,
    patternColour,
    edge: colour(d.pattern_edge),
    plainBack: !!d.plain_back,
    collar: d.collar ?? "crew",
    collarColour: colour(d.collar_colour, trim)!,
    sleeves: colour(d.sleeves, old ? patternColour : undefined),
    cuffs: colour(d.cuffs, trim),
    sides: colour(d.sides),
    piping: colour(d.piping, trim),
    shortsStyle: d.shorts_style ?? "piping",
    shortsTrim: colour(d.shorts_trim, trim)!,
    socksStyle: d.socks_style ?? "bands",
    socksTrim: colour(d.socks_trim, trim)!,
    numberStyle: d.number_style ?? "block",
    number: colour(d.number_colour),
    numberEdge: colour(d.number_edge, main),
    sponsorPlace: d.sponsor_place ?? "middle",
    sponsorSize: d.sponsor_size ?? "regular",
    sponsorColour: colour(d.sponsor_colour),
    crestPlace: d.crest_place ?? "left",
  };
}

/** Patterns that run behind the lettering and are too busy for it. */
export const BUSY: readonly KitPattern[] = ["stripes", "pinstripes", "hoops", "wide_stripes", "checks", "diamonds", "diagonals", "zigzag"];

/** Patterns that came with the kit editor. The older ones print as they always did. */
export const isNew = (pattern: KitPattern) => KIT_PATTERNS.indexOf(pattern) > KIT_PATTERNS.indexOf("contrast_sleeves");

const channel = (v: number) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
function luminance(hex: string) {
  const n = parseInt(hex.slice(1, 7), 16) || 0;
  return 0.2126 * channel((n >> 16) / 255) + 0.7152 * channel(((n >> 8) & 255) / 255) + 0.0722 * channel((n & 255) / 255);
}
/** How well two colours stand out from each other: 1 for the same colour, 21 for black and white. */
export function contrast(a: string, b: string) {
  const [x, y] = [luminance(a), luminance(b)];
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}
/** The worst case over several colours behind it. */
export const contrastOn = (colour: string, backdrops: string[]) => Math.min(...backdrops.map((b) => contrast(colour, b)));
/** One colour that reads on all of these: the wanted one if it does, else black or white. */
export function clearest(backdrops: string[], wanted: string) {
  if (contrastOn(wanted, backdrops) >= 3) return wanted;
  return ["#111824", "#faf9f2"].reduce((a, b) => (contrastOn(b, backdrops) > contrastOn(a, backdrops) ? b : a));
}
/** Lettering that lies on all of these colours: in the wanted colour, or in black or white, with an edge if that is not enough. */
export function lettering(backdrops: string[], wanted: string): { colour: string; edge?: string } {
  const colour = clearest(backdrops, wanted);
  // On a light and a dark colour at once only white with a dark edge reads.
  return contrastOn(colour, backdrops) >= 3.5 ? { colour } : { colour: "#faf9f2", edge: "#111824" };
}
/** What a name and number have on the back when the designer leaves it to the game. */
export const usualNumber = (shirt: string, trim: string, cut: Pick<KitCut, "pattern" | "patternColour" | "plainBack">) =>
  isNew(cut.pattern) && !cut.plainBack ? lettering([shirt, cut.patternColour], trim) : undefined;
