import type { MatchLook } from "../../../../types";

// What each name of a hair style means: how short the clippers went, and how
// the hair that is left is combed, curled, tied or braided. Lengths are in
// metres. hairFur.ts grows the clipped part and hairGroom.ts the rest.

/** Lengths on top, at the sides and at the nape, for hair that is drawn as fur. */
export interface Clip {
  top: number;
  side: number;
  nape: number;
  /** How far the top lies over, and where to: 1 to the forehead, -1 swept back. */
  lie: number;
  forward: number;
  /** Strands that gather into locks: 0 for clippers, 1 for wet or waxed hair. */
  clump: number;
  /** Between these heights the sides go from skin to full. */
  fade?: [low: number, high: number];
  /** A line shaved into the side: 1 straight, 2 two of them. */
  lines?: number;
  /** Shaved along the parting. */
  hard?: boolean;
  /** Only a strip over the middle, this far to each side. */
  strip?: number;
  /** Nothing on top. */
  bare?: boolean;
}

export interface Tie {
  kind: "tail" | "bun" | "plait";
  at: [x: number, y: number, z: number];
  /** Which way it leaves the head. */
  aim?: [x: number, y: number, z: number];
  /** Only the hair of this side goes in, or what grows above this height. */
  side?: number;
  above?: number;
  length?: number;
  /** Radius of the tail or the bun. */
  size?: number;
  /** How soon a tail hangs straight down. */
  stiff?: number;
  /** Over the shoulder to the front. */
  front?: boolean;
}

export interface Locks {
  /** Where there is more than fur: everywhere, on top, in a strip over the middle, or round the back and sides. */
  reach?: "all" | "top" | "strip" | "rim";
  flow: "down" | "forward" | "back" | "side" | "up" | "out";
  length: [front: number, crown: number, sides: number, back: number];
  /** How far the hair stands off the head. */
  rise: [front: number, crown: number, sides: number];
  /** Where it divides, in metres from the middle. */
  part?: number;
  /** What falls over the forehead, how wide that is, and whether it is swept aside. */
  fringe?: number;
  sweep?: number;
  /** Size and length of its waves, and from 0 for waves to 1 for ringlets. */
  wave?: number;
  pitch?: number;
  coil?: number;
  shape?: "strands" | "loc" | "twist" | "braids";
  /** Braids that lie on the head from the forehead to the nape, this many side by side. */
  rows?: number;
  /** Width of a lock, or the radius of a loc or braid, and how far apart those are. */
  width?: number;
  apart?: number;
  members?: number;
  density?: number;
  /** How uneven the ends are, how far locks stray and how much they stand on edge. */
  ragged?: number;
  loose?: number;
  roughness?: number;
  /** How soon the hair reaches its full height, and how close it comes to the head again. */
  roll?: number;
  close?: number;
  /** Cut off at this height, at the front and at the back. */
  hem?: [front: number, back: number];
  /** Hangs over the clipped sides instead of running out into them. */
  over?: boolean;
  /** Cut flat at this height. */
  level?: number;
  /** Behind the ears. */
  tucked?: boolean;
  /** The share of long hair that falls in front of the shoulders. */
  forward?: number;
  /** For hair that stands: how far it leans out, to the front, and how much it gives way to its weight. */
  spread?: number;
  lean?: number;
  weight?: number;
  ties?: Tie[];
}
export interface Hairdo {
  clip: Clip;
  locks?: Locks;
  /** What is worn over it. */
  band?: "headband" | "bandana" | "alice_band";
}

const clip = (top: number, side = top, nape = side, more: Partial<Clip> = {}): Clip => ({ top, side, nape, lie: 0.5, forward: 1, clump: 0.4, ...more });
/** What is under longer hair, so that no skin shows between the locks. */
const under = clip(0.006, 0.006, 0.006, { lie: 0.8, clump: 0.2 });

const LOW: Clip["fade"] = [0.655, 0.69],
  MID: Clip["fade"] = [0.675, 0.715],
  HIGH: Clip["fade"] = [0.7, 0.738];
const TIE: [number, number, number] = [0, 0.705, -0.05];

/** The short top that many cuts share. */
const top = (length: number, rise: number, more: Partial<Locks> = {}): Locks => ({
  ...{ reach: "top", flow: "forward", length: [length, length, length * 0.7, length * 0.7], rise: [rise, rise, rise * 0.7], width: 0.005, members: 2, ragged: 0.3, loose: 0.25, roll: 0.5, close: 0.4 },
  ...more,
});
const long = (length: number, rise: number, more: Partial<Locks> = {}): Locks => ({
  ...{ flow: "down", length: [length, length * 1.08, length * 0.82, length * 0.8], rise: [rise, rise, rise * 0.9], width: 0.0095, members: 2, part: 0.004, roll: 0.22, close: 0 },
  ...more,
});
const pulled = (ties: Tie[], more: Partial<Locks> = {}): Locks => ({ flow: "back", length: [0.2, 0.2, 0.2, 0.2], rise: [0.006, 0.006, 0.004], width: 0.008, members: 2, ties, tucked: true, ...more });
const cords = (shape: "loc" | "twist" | "braids", length: number, width: number, more: Partial<Locks> = {}): Locks => ({
  ...{ shape, flow: "down", length: [length, length * 1.05, length * 0.85, length * 0.85], rise: [0.016, 0.018, 0.014], width, part: 0.002, ragged: 0.16, loose: 0.1, roll: 0.16, close: 0 },
  ...more,
});

const STYLES: Record<string, Hairdo> = {
  // ------------------------------------------------ nearly nothing
  "buzz cut": { clip: clip(0.0045, 0.0035, 0.003, { lie: 0.2, clump: 0 }) },
  "induction cut": { clip: clip(0.0026, 0.0024, 0.0022, { lie: 0.1, clump: 0 }) },
  "buzz cut fade": { clip: clip(0.0045, 0.004, 0.003, { lie: 0.2, clump: 0, fade: MID }) },
  "crew cut": { clip: clip(0.008, 0.0045, 0.0035, { clump: 0.3, fade: [0.63, 0.69] }), locks: top(0.013, 0.008, { flow: "up", lean: 0.5, spread: 0.5, width: 0.0035, members: 3 }) },
  // ------------------------------------------------ fades
  fade: { clip: clip(0.008, 0.005, 0.004, { fade: MID }), locks: top(0.016, 0.009, { width: 0.0042 }) },
  "low fade": { clip: clip(0.008, 0.0065, 0.005, { fade: LOW }), locks: top(0.018, 0.01, { width: 0.0042 }) },
  "high fade": { clip: clip(0.008, 0.004, 0.003, { fade: HIGH }), locks: top(0.018, 0.011, { width: 0.0042 }) },
  "skin fade": { clip: clip(0.008, 0.004, 0.003, { fade: [0.69, 0.722] }), locks: top(0.022, 0.012, { width: 0.0045 }) },
  "fade with lines": { clip: clip(0.007, 0.0045, 0.003, { fade: MID, lines: 2 }), locks: top(0.015, 0.009, { width: 0.0042 }) },
  taper: { clip: clip(0.009, 0.008, 0.005, { fade: [0.625, 0.672] }), locks: top(0.024, 0.012, { flow: "side", part: 0.03 }) },
  // ------------------------------------------------ short
  "short crop": { clip: clip(0.009, 0.0065, 0.005), locks: top(0.02, 0.01) },
  "textured crop": { clip: clip(0.009, 0.005, 0.004, { fade: LOW }), locks: top(0.03, 0.015, { ragged: 0.45, loose: 0.7, roughness: 2, wave: 0.002, pitch: 0.02, close: 0 }) },
  "french crop": { clip: clip(0.008, 0.004, 0.003, { fade: MID }), locks: top(0.026, 0.009, { fringe: 0.034, loose: 0.2, ragged: 0.12 }) },
  "caesar cut": { clip: clip(0.008, 0.006, 0.005), locks: top(0.018, 0.007, { fringe: 0.022, ragged: 0.1, loose: 0.1 }) },
  "ivy league": { clip: clip(0.009, 0.007, 0.005), locks: top(0.028, 0.012, { flow: "side", part: 0.034, loose: 0.12 }) },
  "side parting": { clip: clip(0.01, 0.009, 0.007), locks: top(0.05, 0.016, { flow: "side", part: 0.036, loose: 0.08, width: 0.007 }) },
  "hard parting": { clip: clip(0.008, 0.005, 0.004, { fade: MID, hard: true }), locks: top(0.055, 0.016, { flow: "side", part: 0.038, loose: 0.05, width: 0.007 }) },
  "comb-over": { clip: clip(0.008, 0.006, 0.004, { fade: LOW }), locks: top(0.075, 0.021, { flow: "side", part: 0.04, loose: 0.06, width: 0.008 }) },
  spiky: { clip: clip(0.009, 0.006, 0.005), locks: top(0.034, 0.03, { flow: "up", spread: 1.1, lean: 0.25, loose: 0.5, width: 0.007, members: 4, ragged: 0.2, density: 0.55 }) },
  messy: { clip: clip(0.01, 0.009, 0.008), locks: top(0.045, 0.022, { reach: "all", tucked: true, loose: 1, roughness: 2, ragged: 0.5, wave: 0.004, pitch: 0.035 }) },
  "flat top": { clip: clip(0.008, 0.004, 0.003, { fade: MID }), locks: top(0.045, 0.04, { flow: "up", spread: 0.35, level: 0.818, loose: 0.1, members: 3, width: 0.004, ragged: 0.05 }) },
  "faux hawk": { clip: clip(0.008, 0.005, 0.004, { fade: MID }), locks: top(0.04, 0.03, { flow: "up", spread: -1.4, lean: 0.35, loose: 0.3, width: 0.006, members: 3 }) },
  mohawk: { clip: clip(0.007, 0, 0, { strip: 0.021 }), locks: { reach: "strip", flow: "up", length: [0.062, 0.07, 0.045, 0.05], rise: [0.05, 0.05, 0.04], spread: 0, loose: 0.16, width: 0.006, members: 9, ragged: 0.14, lean: 0.05 } },
  // ------------------------------------------------ swept
  quiff: { clip: clip(0.009, 0.007, 0.005, { fade: LOW }), locks: top(0.065, 0.02, { flow: "back", rise: [0.036, 0.016, 0.01], roll: 0.6, close: 0.1, loose: 0.2, width: 0.007 }) },
  pompadour: { clip: clip(0.009, 0.006, 0.004, { fade: LOW }), locks: top(0.095, 0.02, { flow: "back", rise: [0.05, 0.026, 0.012], roll: 0.42, close: 0.35, loose: 0.05, width: 0.009 }) },
  "slicked back": { clip: clip(0.009, 0.008, 0.007, { lie: 0.95, forward: -1 }), locks: { reach: "all", flow: "back", length: [0.1, 0.085, 0.06, 0.04], rise: [0.011, 0.009, 0.006], tucked: true, loose: 0.02, width: 0.008, roughness: 0.3, roll: 0.3 } },
  undercut: { clip: clip(0.006, 0.0035, 0.003), locks: top(0.1, 0.02, { flow: "back", rise: [0.026, 0.02, 0.014], length: [0.1, 0.09, 0.07, 0.06], loose: 0.08, width: 0.008 }) },
  "bro flow": { clip: clip(0.008, 0.008, 0.008), locks: { reach: "all", flow: "back", length: [0.15, 0.13, 0.11, 0.1], rise: [0.024, 0.018, 0.013], tucked: true, loose: 0.2, wave: 0.005, pitch: 0.07, width: 0.008, roll: 0.35 } },
  // ------------------------------------------------ falling
  curtains: { clip: clip(0.009, 0.008, 0.006), locks: top(0.085, 0.02, { over: true, flow: "down", part: 0.001, length: [0.13, 0.11, 0.075, 0.06], hem: [0.668, 0.7], rise: [0.02, 0.016, 0.012], loose: 0.08, width: 0.007, roll: 0.28 }) },
  "messy fringe": { clip: clip(0.01, 0.009, 0.008), locks: top(0.05, 0.02, { fringe: 0.056, sweep: 1, part: 0.02, loose: 0.45, ragged: 0.35, roughness: 1.6 }) },
  "bowl cut": { clip: clip(0.008, 0.005, 0.004), locks: { reach: "all", flow: "down", part: 0.001, length: [0.12, 0.13, 0.1, 0.1], hem: [0.7, 0.69], rise: [0.014, 0.018, 0.015], fringe: 0.05, ragged: 0.04, loose: 0.03, width: 0.008 } },
  "mop top": { clip: under, locks: { reach: "all", flow: "down", length: [0.13, 0.15, 0.12, 0.12], hem: [0.665, 0.63], rise: [0.022, 0.026, 0.022], fringe: 0.058, sweep: 0.6, part: 0.015, ragged: 0.3, loose: 0.35, width: 0.008, roughness: 1.3 } },
  mullet: { clip: clip(0.009, 0.006, 0.008), locks: { reach: "all", flow: "down", part: 0.012, length: [0.05, 0.11, 0.018, 0.14], rise: [0.018, 0.018, 0.007], fringe: 0.04, tucked: true, ragged: 0.3, loose: 0.3, wave: 0.004, pitch: 0.06 } },
  shag: { clip: under, locks: long(0.2, 0.024, { fringe: 0.065, sweep: 0.3, ragged: 0.6, loose: 0.45, wave: 0.006, pitch: 0.08, roughness: 1.5 }) },
  "curly top": { clip: clip(0.01, 0.006, 0.005, { fade: LOW }), locks: top(0.045, 0.026, { flow: "out", wave: 0.006, pitch: 0.018, coil: 1, loose: 0.9, weight: 0.9, members: 2, width: 0.0055, roughness: 2.4 }) },
  // ------------------------------------------------ afro hair
  "mini afro": { clip: clip(0.012, 0.011, 0.009, { clump: 0.75, lie: 0 }), locks: { reach: "all", flow: "out", tucked: true, length: [0.026, 0.028, 0.022, 0.018], rise: [0.02, 0.02, 0.02], wave: 0.0035, pitch: 0.009, coil: 1, loose: 0.9, width: 0.0045, members: 2, roughness: 3 } },
  afro: { clip: clip(0.026, 0.024, 0.02, { clump: 0.75, lie: 0 }), locks: { reach: "all", flow: "out", tucked: true, length: [0.06, 0.066, 0.056, 0.05], rise: [0.05, 0.05, 0.05], wave: 0.0045, pitch: 0.011, coil: 1, loose: 0.7, width: 0.006, members: 3, roughness: 3, ragged: 0.45 } },
  "high-top fade": { clip: clip(0.02, 0.004, 0.003, { fade: HIGH, clump: 0.75, lie: 0 }), locks: top(0.062, 0.05, { flow: "up", spread: 0.45, level: 0.842, wave: 0.0035, pitch: 0.01, coil: 1, loose: 0.3, width: 0.0055, members: 3, roughness: 3, ragged: 0.25 }) },
  "sponge curls": { clip: clip(0.008, 0.004, 0.003, { fade: MID, clump: 0.9 }), locks: top(0.022, 0.018, { shape: "twist", flow: "out", width: 0.0036, apart: 2.3, loose: 0.5 }) },
  twists: { clip: clip(0.006, 0.0045, 0.004, { fade: LOW }), locks: cords("twist", 0.07, 0.0042, { reach: "top", part: 0.001, loose: 0.3, rise: [0.022, 0.024, 0.014] }) },
  "short locs": { clip: clip(0.006, 0.004, 0.003, { fade: LOW }), locks: cords("loc", 0.085, 0.0048, { reach: "top", loose: 0.35, rise: [0.024, 0.026, 0.014] }) },
  locs: { clip: under, locks: cords("loc", 0.2, 0.0048) },
  dreadlocks: { clip: under, locks: cords("loc", 0.36, 0.0056, { rise: [0.018, 0.02, 0.016], forward: 0.45 }) },
  "locs tied back": { clip: under, locks: { ...cords("loc", 0.3, 0.0046), flow: "back", tucked: true, rise: [0.007, 0.007, 0.005], ties: [{ kind: "tail", at: [0, 0.72, -0.05], length: 0.24, size: 0.02, stiff: 0.4 }] } },
  braids: { clip: under, locks: cords("braids", 0.3, 0.0038, { apart: 2.7, forward: 0.45 }) },
  cornrows: { clip: clip(0), locks: cords("braids", 0.02, 0.0042, { rows: 11, tucked: true }) },
  "cornrow braids": { clip: clip(0), locks: cords("braids", 0.17, 0.0038, { rows: 13, tucked: true }) },
  // ------------------------------------------------ long
  "pixie cut": { clip: clip(0.01, 0.012, 0.01), locks: { reach: "all", flow: "side", part: 0.032, length: [0.075, 0.06, 0.04, 0.035], rise: [0.014, 0.016, 0.009], fringe: 0.058, sweep: 1.6, tucked: true, ragged: 0.35, loose: 0.2, width: 0.006 } },
  bob: { clip: under, locks: long(0.2, 0.018, { length: [0.28, 0.3, 0.24, 0.2], hem: [0.578, 0.586], part: 0.018, ragged: 0.05, loose: 0.03, forward: 0 }) },
  "bob with a fringe": { clip: under, locks: long(0.2, 0.018, { length: [0.28, 0.3, 0.24, 0.2], hem: [0.578, 0.586], fringe: 0.056, ragged: 0.04, loose: 0.02, forward: 0 }) },
  "shoulder length": { clip: under, locks: long(0.38, 0.018, { hem: [0.5, 0.5], part: 0.014, ragged: 0.12, wave: 0.004, pitch: 0.11 }) },
  "long straight": { clip: under, locks: long(0.5, 0.014, { hem: [0.36, 0.33], part: 0.002, ragged: 0.1, loose: 0.03 }) },
  "long with a fringe": { clip: under, locks: long(0.48, 0.016, { hem: [0.38, 0.35], fringe: 0.056, ragged: 0.1, loose: 0.03 }) },
  "long wavy": { clip: under, locks: long(0.42, 0.02, { part: 0.016, wave: 0.0095, pitch: 0.085, ragged: 0.16, loose: 0.08 }) },
  "long curly": { clip: under, locks: long(0.36, 0.03, { part: 0.012, wave: 0.0085, pitch: 0.032, coil: 1, ragged: 0.25, loose: 0.3, width: 0.007, roughness: 1.6 }) },
  // ------------------------------------------------ tied
  ponytail: { clip: under, locks: pulled([{ kind: "tail", at: TIE, length: 0.24 }]) },
  "high ponytail": { clip: under, locks: pulled([{ kind: "tail", at: [0, 0.768, -0.03], aim: [0, 0.75, -0.8], length: 0.3, size: 0.018, stiff: 0.3 }]) },
  "long tied back": { clip: under, locks: pulled([{ kind: "tail", at: [0, 0.655, -0.042], aim: [0, -0.5, -0.7], length: 0.24, size: 0.014, stiff: 0.6 }], { rise: [0.009, 0.008, 0.005], loose: 0.2 }) },
  "half up": { clip: under, locks: { ...long(0.36, 0.014, { wave: 0.006, pitch: 0.09 }), flow: "back", tucked: true, ties: [{ kind: "tail", at: [0, 0.735, -0.05], length: 0.2, size: 0.012, above: 0.722, stiff: 0.5 }] } },
  "man bun": { clip: under, locks: pulled([{ kind: "bun", at: [0, 0.752, -0.04], aim: [0, 0.5, -0.8], size: 0.026 }]) },
  "top knot": { clip: clip(0.006, 0.0035, 0.003, { fade: MID }), locks: pulled([{ kind: "bun", at: [0, 0.797, 0.01], aim: [0, 1, -0.25], size: 0.024 }], { reach: "top" }) },
  "low bun": { clip: under, locks: pulled([{ kind: "bun", at: [0, 0.665, -0.044], aim: [0, -0.15, -1], size: 0.031 }], { part: 0.01 }) },
  "space buns": { clip: under, locks: pulled([-1, 1].map((side) => ({ kind: "bun" as const, side, at: [side * 0.05, 0.775, 0.015] as [number, number, number], aim: [side * 0.6, 0.85, -0.1] as [number, number, number], size: 0.024 }))) },
  "french plait": { clip: under, locks: pulled([{ kind: "plait", at: [0, 0.668, -0.046], aim: [0, -0.5, -0.7], length: 0.27, size: 0.015, stiff: 0.6 }]) },
  "two plaits": { clip: under, locks: pulled([-1, 1].map((side) => ({ kind: "plait" as const, side, at: [side * 0.062, 0.634, 0.004] as [number, number, number], aim: [side * 0.35, -0.7, 0.5] as [number, number, number], length: 0.25, size: 0.0125, stiff: 0.6, front: true })), { part: 0.001 }) },
  // ------------------------------------------------ thinning
  receding: { clip: clip(0.008, 0.0065, 0.005), locks: top(0.018, 0.008, { density: 0.7, flow: "back" }) },
  horseshoe: { clip: clip(0, 0.009, 0.008, { bare: true }), locks: { reach: "rim", flow: "back", length: [0.02, 0.02, 0.022, 0.02], rise: [0.006, 0.006, 0.006], tucked: true, width: 0.005, ragged: 0.3 } },
};
/** Older saves, and the names of other countries' lists. */
const ALSO: Record<string, string> = {
  headband: "bro flow", shaved: "", "clean bald": "", "curly fringe": "curly top", "box braids": "braids", fringe: "messy fringe", slick: "slicked back", crew: "crew cut",
  buzz: "buzz cut", curly: "curly top", "side part": "side parting",
};

/** From the exact name, or from the words in it. Null for a shaved head. */
function named(style: string): Hairdo | null {
  const name = style.toLowerCase().trim();
  const known = STYLES[ALSO[name] ?? name];
  if (known) return known;
  if (/shaved|bald/.test(name)) return null;
  const pick = (
    [
      [/cornrow/, "cornrows"],
      [/space bun/, "space buns"],
      [/top ?knot/, "top knot"],
      [/low bun|chignon/, "low bun"],
      [/bun/, "man bun"],
      [/pigtail|two (plait|braid)/, "two plaits"],
      [/french (plait|braid)/, "french plait"],
      [/high pony/, "high ponytail"],
      [/pony|tied/, "ponytail"],
      [/locs|dread/, "locs"],
      [/twist/, "twists"],
      [/braid|plait/, "braids"],
      [/high.?top/, "high-top fade"],
      [/afro/, "afro"],
      [/faux/, "faux hawk"],
      [/mohawk/, "mohawk"],
      [/mullet/, "mullet"],
      [/bowl/, "bowl cut"],
      [/bob/, "bob"],
      [/pixie/, "pixie cut"],
      [/long.*curl|curl.*long/, "long curly"],
      [/long.*wav|wav.*long/, "long wavy"],
      [/long/, "long straight"],
      [/shag|wolf/, "shag"],
      [/mop/, "mop top"],
      [/curtain/, "curtains"],
      [/fringe/, "messy fringe"],
      [/pompadour/, "pompadour"],
      [/quiff/, "quiff"],
      [/undercut/, "undercut"],
      [/slick|back/, "slicked back"],
      [/comb/, "comb-over"],
      [/part/, "side parting"],
      [/flat/, "flat top"],
      [/spik/, "spiky"],
      [/curl|wav/, "curly top"],
      [/skin/, "skin fade"],
      [/taper/, "taper"],
      [/fade/, "fade"],
      [/mess|tousl/, "messy"],
      [/textur/, "textured crop"],
      [/caesar/, "caesar cut"],
      [/crew/, "crew cut"],
      [/buzz/, "buzz cut"],
      [/reced|thin/, "receding"],
    ] as [RegExp, string][]
  ).find(([words]) => words.test(name));
  return STYLES[pick?.[1] ?? "short crop"];
}

const SIZES = ["shaved", "buzz", "short", "medium", "long", "very_long"];
/** The size that a style has of itself. */
const natural = ({ clip, locks }: Hairdo) => {
  const most = locks ? Math.max(...locks.length, ...(locks.ties ?? []).map((t) => t.length ?? 0)) : clip.top;
  return most < 0.006 ? 1 : most < 0.045 ? 2 : most < 0.15 ? 3 : most < 0.33 ? 4 : 5;
};

/** How long the hair of a style is by itself, as a place in the sizes from "shaved" to "very_long". 0 is none. */
export function usualLength(look: Partial<MatchLook>) {
  const style = named(look.hair_style ?? "");
  return style ? natural(style) : 0;
}

/** The hair of one person, or null without any. A style can be worn longer or shorter, fuller or thinner, and straighter or curlier. */
export function hairdo(look: Partial<MatchLook>): Hairdo | null {
  const style = named(look.hair_style ?? "");
  if (!style || look.hair_length === "shaved" || (look.baldness ?? 0) > 85) return null;
  const size = SIZES.indexOf(look.hair_length ?? "");
  const by = size < 1 ? 1 : Math.min(1.45, Math.max(0.68, 1 + 0.17 * (size - natural(style)))),
    full = 1 + 0.35 * (((look.hair_density || 50) - 50) / 50);
  const { clip, locks } = style,
    worn = look.hair_accessory,
    band = worn === "headband" || worn === "bandana" || worn === "alice_band" ? worn : /headband/i.test(look.hair_style ?? "") ? "headband" : undefined;
  if (!locks) return { ...style, band };
  // An elastic ties up hair that hangs loose.
  if (worn === "hair_tie" && (locks.reach ?? "all") === "all" && !locks.ties && locks.length[3] > 0.15 && !locks.rows) return hairdo({ ...look, hair_accessory: undefined, hair_style: (locks.shape ?? "strands") === "strands" ? "ponytail" : "locs tied back" });
  const curl = { straight: 0, wavy: 1, curly: 2, coily: 3 }[look.hair_texture ?? ""] ?? -1;
  const plain = (locks.shape ?? "strands") === "strands" && !locks.coil;
  // Curls in the head of somebody who has them, and none in the hair of somebody who does not.
  const texture: Partial<Locks> = !plain || curl < 0 ? {}
    : curl === 0 && locks.wave ? { wave: locks.wave * 0.35 }
    : curl === 1 && !locks.wave ? { wave: 0.0035, pitch: 0.055 }
    : curl === 2 ? { wave: Math.max(locks.wave ?? 0, 0.0055), pitch: 0.026, coil: 0.8, loose: Math.max(0.35, locks.loose ?? 0) }
    : curl === 3 ? { wave: 0.004, pitch: 0.013, coil: 1, loose: Math.max(0.5, locks.loose ?? 0), roughness: 2.4 }
    : {};
  // Longer hair is cut lower, too.
  const lower = (by - 1) * 0.28;
  const parting = look.parting === "left" ? 1 : look.parting === "right" ? -1 : 0;
  return {
    clip,
    band,
    locks: {
      ...locks,
      ...texture,
      length: locks.length.map((l) => l * by) as Locks["length"],
      rise: locks.rise.map((r) => r * full) as Locks["rise"],
      hem: locks.hem && [locks.hem[0] - lower, locks.hem[1] - lower],
      fringe: locks.fringe && locks.fringe * Math.min(1.12, 0.5 + by / 2),
      part: look.parting === "centre" && locks.flow === "down" ? 0.001 : parting && locks.part !== undefined ? parting * Math.max(Math.abs(locks.part), 0.02) : locks.part,
      ties: locks.ties?.map((t) => ({ ...t, length: t.length && t.length * by, size: t.size && t.size * (0.5 + full / 2) })),
    },
  };
}
