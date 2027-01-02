import { contrast, kitCut, KIT_PATTERNS, type KitDetails, type KitPattern } from "../../components/kitDesign";
import { isPitchGreen, kitsClash, perceptualDistance } from "../../screens/career/live/kitColors";
import { numberInks } from "../../screens/career/live/three/numbers";
import type { Id, MatchBrand, MatchLook, MatchPlayer } from "../../types";

// What the kit editor knows without drawing anything: the parts of a kit and
// their names, the checks, and the way back.

export interface KitFull {
  primary: string;
  secondary: string;
  pattern: KitPattern;
  shorts: string;
  socks: string;
  details?: KitDetails;
  /** False for a third or goalkeeper kit that the club never designed. */
  designed: boolean;
}
export interface KitSet {
  home: KitFull;
  away: KitFull;
  third: KitFull;
  keeper: KitFull;
}
export type Which = keyof KitSet;
export const WHICH: Which[] = ["home", "away", "third", "keeper"];
export const NAMES: Record<Which, string> = { home: "Home", away: "Away", third: "Third", keeper: "Goalkeeper" };

export interface Wearer {
  player: MatchPlayer;
  look?: MatchLook;
}
/** What the game sends for the editor: `KitRoom` in career/kit_design.rs. */
export interface KitRoom {
  club_id: Id;
  club: string;
  crest: number;
  kits: KitSet;
  brand: MatchBrand;
  players: Wearer[];
  keeper: Wearer | null;
}

/** Where to look from. */
export type Shot = "front" | "back" | "side" | "chest" | "number" | "legs" | "all";

/** Somebody for a club without players. */
const nobody = (id: number, number: number, natural_position: MatchPlayer["natural_position"]): Wearer => ({
  player: { id, name: "Player", number, natural_position, attributes: {}, condition: 100, injury_proneness: 10, height_cm: 183 },
});
/** Who wears which kit. The best player gets the home kit. */
export function wearers({ players, keeper }: Pick<KitRoom, "players" | "keeper">): Record<Which, Wearer> {
  const man = (i: number, number: number) => players[i] ?? nobody(-11 - i * 7, number, "ST");
  return { home: man(0, 10), away: man(1, 7), third: man(2, 8), keeper: keeper ?? nobody(-40, 1, "GK") };
}

// -------------------------------------------------------------- the parts

/** A kit as the editor works on it: contrast sleeves are a plain shirt with sleeves of their own. */
export function opened(kit: KitFull): KitFull {
  if (kit.pattern !== "contrast_sleeves") return kit;
  const { pattern_colour, ...details } = kit.details ?? {};
  return { ...kit, pattern: "plain", details: { ...details, sleeves: details.sleeves ?? pattern_colour ?? "trim" } };
}
export const openedAll = (set: KitSet): KitSet => ({ home: opened(set.home), away: opened(set.away), third: opened(set.third), keeper: opened(set.keeper) });

export const PATTERNS: [KitPattern, string][] = (
  [
    ["plain", "Plain"],
    ["stripes", "Stripes"],
    ["wide_stripes", "Wide stripes"],
    ["pinstripes", "Pinstripes"],
    ["centre_stripe", "Centre stripe"],
    ["hoops", "Hoops"],
    ["chest_band", "Chest band"],
    ["halves", "Halves"],
    ["quarters", "Quarters"],
    ["sash", "Sash"],
    ["chevron", "Chevron"],
    ["yoke", "Yoke"],
    ["fade", "Fade"],
    ["checks", "Checks"],
    ["diamonds", "Diamonds"],
    ["diagonals", "Diagonals"],
    ["zigzag", "Zigzag"],
  ] as [KitPattern, string][]
).filter(([p]) => KIT_PATTERNS.includes(p));

type Choice<K extends keyof KitDetails> = [NonNullable<KitDetails[K]>, string][];
/** The first of each is how a kit is when nobody says anything. */
export const COLLARS: Choice<"collar"> = [
  ["crew", "Round"],
  ["v_neck", "V-neck"],
  ["v_insert", "V insert"],
  ["polo", "Polo"],
  ["stand", "Stand-up"],
];
export const SHORTS: Choice<"shorts_style"> = [
  ["piping", "Side line"],
  ["panel", "Side panel"],
  ["hem", "Hem"],
  ["plain", "Plain"],
];
export const SOCKS: Choice<"socks_style"> = [
  ["bands", "Two bands"],
  ["hoops", "Hoops"],
  ["top", "Top"],
  ["calf", "Calf band"],
  ["plain", "Plain"],
];
export const NUMBERS: Choice<"number_style"> = [
  ["block", "Block"],
  ["college", "College"],
  ["rounded", "Rounded"],
  ["inline", "Inline"],
  ["sharp", "Sharp"],
  ["stencil", "Stencil"],
];
export const SPONSOR_PLACES: Choice<"sponsor_place"> = [
  ["high", "High"],
  ["middle", "Middle"],
  ["low", "Low"],
];
export const SPONSOR_SIZES: Choice<"sponsor_size"> = [
  ["small", "Small"],
  ["regular", "Regular"],
  ["large", "Large"],
];
export const CREST_PLACES: Choice<"crest_place"> = [
  ["left", "On the heart"],
  ["centre", "In the middle"],
];
const USUAL: Partial<Record<keyof KitDetails, string>> = {
  ...{ collar: "crew", shorts_style: "piping", socks_style: "bands", number_style: "block" },
  ...{ sponsor_place: "middle", sponsor_size: "regular", crest_place: "left" },
};

/** Changes one detail. What is as usual is not written down. */
export function detail<K extends keyof KitDetails>(kit: KitFull, key: K, value: KitDetails[K] | undefined): KitFull {
  const details = { ...kit.details };
  if (!value || value === USUAL[key]) delete details[key];
  else details[key] = value;
  return { ...kit, details };
}

/** The hex colour that a choice stands for, or undefined for none. */
export const colourOf = (kit: Pick<KitFull, "primary" | "secondary">, value: string | undefined, usual?: string) =>
  !value ? usual : value === "main" ? kit.primary : value === "trim" ? kit.secondary : value === "none" ? undefined : value;

const same = (a: string, b: string) => perceptualDistance(a, b) < 28;
/** Another style of shorts or socks. A second colour that can't be seen on them gives way to the shirt's. */
export function styled(kit: KitFull, part: "shorts" | "socks", style: string): KitFull {
  const trim = `${part}_trim` as const,
    next = detail(kit, `${part}_style`, style as never);
  const now = colourOf(next, next.details?.[trim], next.secondary)!;
  if (style === "plain" || !same(now, kit[part])) return next;
  const other = !same(kit.primary, kit[part]) ? "main" : !same(kit.secondary, kit[part]) ? "trim" : contrast("#ffffff", kit[part]) > 3 ? "#ffffff" : "#111824";
  return detail(next, trim, other);
}

/** The kits with those that the game made up as they are now. */
export const madeUp = (set: KitSet, fresh: KitSet): KitSet => ({ ...set, third: set.third.designed ? set.third : fresh.third, keeper: set.keeper.designed ? set.keeper : fresh.keeper });

/** The cut of one kit on another, which keeps its own colours. */
export function copyDesign(from: KitFull, to: KitFull): KitFull {
  return { ...to, pattern: from.pattern, details: { ...from.details }, designed: true };
}

// ------------------------------------------------------------- the checks

export interface Warning {
  /** What it is about, for the order and for the tests. */
  kind: "clash" | "keeper" | "grass" | "number" | "pattern" | "shorts";
  text: string;
  fix?: { label: string; kit: KitFull };
}

/** How well a print reads on a colour. An edge helps where the print itself is lost. */
const reads = (ink: string, edge: string | undefined, on: string) =>
  Math.max(contrast(ink, on), edge ? 0.7 * Math.min(contrast(edge, on), contrast(ink, edge)) : 0);

/** What is wrong with one of the kits, the worst first. */
export function warnings(set: KitSet, which: Which): Warning[] {
  const kit = set[which],
    { primary, secondary, pattern, shorts, details } = kit,
    out: Warning[] = [];
  // A kit that nobody designed is made up again when the others are saved, and then it fits them.
  const near = (other: Which) => kit.designed && set[other].designed && kitsClash(primary, set[other].primary);
  if (which === "keeper") {
    const like = (["home", "away", "third"] as const).filter(near);
    if (like.length) out.push({ kind: "keeper", text: `Close to the ${list(like)} shirt. The referee may not tell the goalkeeper from the others.` });
  } else {
    const like = (["home", "away", "third"] as const).filter((w) => w !== which && near(w));
    if (like.length) out.push({ kind: "clash", text: `Close to the ${list(like)} shirt. Against a team in this colour there is one kit less to change into.` });
    if (near("keeper")) out.push({ kind: "keeper", text: "Close to the goalkeeper's shirt. The referee may not tell them apart." });
  }
  if (isPitchGreen(primary)) out.push({ kind: "grass", text: "Close to the green of the pitch, so players are harder to follow in a match." });

  const cut = kitCut(primary, secondary, pattern, details),
    ink = numberInks({ shirt: primary, trim: secondary, pattern, shorts, details }),
    // Thin lines do not get in the way of a number.
    behind = cut.pattern === "plain" || cut.pattern === "pinstripes" || cut.plainBack ? [primary] : [primary, cut.patternColour];
  const worst = Math.min(...behind.map((c) => reads(ink.shirt, ink.edge, c)));
  if (worst < 2.3) {
    // Whatever reads best on all of it, with an edge that reads on the rest.
    const light = Math.min(...behind.map((c) => contrast("#ffffff", c))) >= Math.min(...behind.map((c) => contrast("#111824", c)));
    const clear = light || behind.length > 1 ? ["#ffffff", "#111824"] : ["#111824", "none"];
    out.push({
      kind: "number",
      text: "The name and number on the back are hard to read.",
      fix: { label: "Make them clear", kit: detail(detail(kit, "number_colour", clear[0]), "number_edge", clear[1]) },
    });
  }
  if (cut.pattern !== "plain" && same(primary, cut.patternColour))
    out.push({ kind: "pattern", text: "The pattern has the colour of the shirt, so it can't be seen.", fix: same(primary, secondary) ? undefined : { label: "Use the detail colour", kit: detail(kit, "pattern_colour", undefined) } });
  for (const part of ["shorts", "socks"] as const) {
    const trim = part === "shorts" ? cut.shortsTrim : cut.socksTrim,
      chosen = details?.[`${part}_style`];
    // Nobody asked for the usual line, so nobody misses it.
    if (chosen && chosen !== "plain" && same(trim, kit[part]))
      out.push({ kind: "shorts", text: `The second colour of the ${part} can't be seen on them.`, fix: { label: "Pick one that can", kit: styled(kit, part, chosen) } });
  }
  return out;
}
const list = (which: Which[]) => which.map((w) => NAMES[w].toLowerCase()).join(" and ");

// ------------------------------------------------------------- new ideas

/** Another design in the same colours. `random` gives 0 to 1. */
export function shuffled(kit: KitFull, random: () => number): KitFull {
  const any = <V>(from: readonly V[]) => from[Math.min(from.length - 1, Math.floor(random() * from.length))],
    often = <V>(share: number, value: V) => (random() < share ? value : undefined);
  const patterns = PATTERNS.map(([p]) => p).filter((p) => p !== kit.pattern);
  let next: KitFull = { ...kit, designed: true, pattern: random() < 0.22 && kit.pattern !== "plain" ? "plain" : any(patterns), details: {} };
  const plain = next.pattern === "plain",
    // Where the sponsor goes, and what it says, is for the club and not for chance.
    { sponsor_place, sponsor_size, sponsor_colour, crest_place } = kit.details ?? {};
  Object.assign(next.details!, sponsor_place && { sponsor_place }, sponsor_size && { sponsor_size }, sponsor_colour && { sponsor_colour }, crest_place && { crest_place });
  next = detail(next, "collar", any(COLLARS)[0]);
  next = detail(next, "sleeves", often(plain ? 0.4 : 0.15, "trim"));
  // Cuffs in the colour of the sleeves would be lost.
  next = detail(next, "cuffs", next.details?.sleeves ? "main" : often(0.2, "none"));
  next = detail(next, "sides", often(plain ? 0.35 : 0.12, "trim"));
  next = detail(next, "piping", any([undefined, undefined, "trim", "none"]));
  next = detail(next, "plain_back", ["checks", "zigzag", "diagonals", "diamonds"].includes(next.pattern) || undefined);
  next = detail(next, "number_style", any(NUMBERS)[0]);
  next = styled(next, "shorts", any(SHORTS)[0]);
  next = styled(next, "socks", any(SOCKS)[0]);
  const set = { home: next, away: next, third: next, keeper: next };
  return warnings(set, "home").find((w) => w.kind === "number")?.fix?.kit ?? next;
}

// -------------------------------------------------------------- the way back

export interface History<V = KitSet> {
  past: V[];
  now: V;
  next: V[];
  /** What the last change was about, and when. A colour that is being dragged is one change. */
  mark?: string;
  at?: number;
}
const KEEP = 100,
  TOGETHER = 900;
export const begin = <V>(now: V): History<V> => ({ past: [], now, next: [] });
export function change<V>(h: History<V>, now: V, mark: string, at: number): History<V> {
  const on = mark === h.mark && at - (h.at ?? 0) < TOGETHER && h.past.length > 0;
  return { past: on ? h.past : [...h.past, h.now].slice(-KEEP), now, next: [], mark, at };
}
export const undo = <V>(h: History<V>): History<V> => (h.past.length ? { past: h.past.slice(0, -1), now: h.past[h.past.length - 1], next: [h.now, ...h.next] } : h);
export const redo = <V>(h: History<V>): History<V> => (h.next.length ? { past: [...h.past, h.now], now: h.next[0], next: h.next.slice(1) } : h);
export const unsaved = (a: KitSet, b: KitSet) => JSON.stringify(a) !== JSON.stringify(b);
