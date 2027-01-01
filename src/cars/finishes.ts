import type { Finish } from "./surface";

// The surfaces of all cars, by the names that the models use (tools/cars), and those of the hall.

const black = [0.012, 0.0125, 0.0135] as const;

/** Paint for one car. */
export const paint = (colour: readonly [number, number, number]): Finish => ({ colour, rough: 0.34, metal: 0.7, coat: 1, flake: 0.3 });

export const finishes: Record<string, Finish> = {
  // Outside
  gap: { colour: [0.006, 0.006, 0.006], rough: 0.9 },
  // Black print behind the glass, so it shines as glass does
  frit: { colour: [0.008, 0.008, 0.009], rough: 0.05 },
  glass: { colour: [0.004, 0.006, 0.006], rough: 0.05, clear: 0.84 },
  rubber: { colour: [0.018, 0.018, 0.019], rough: 0.62 },
  gloss: { colour: black, rough: 0.05 },
  satin: { colour: [0.62, 0.63, 0.64], rough: 0.3, metal: 1 },
  chrome: { colour: [0.78, 0.79, 0.8], rough: 0.06, metal: 1 },
  mirror: { colour: [0.86, 0.87, 0.88], rough: 0.03, metal: 1 },
  plastic: { colour: [0.022, 0.0225, 0.023], rough: 0.56, relief: ["leather", 0.032, 0.5] },
  grille: { colour: [0.014, 0.0145, 0.015], rough: 0.3 },
  steel: { colour: [0.5, 0.5, 0.49], rough: 0.32, metal: 1 },
  steel_dark: { colour: [0.1, 0.1, 0.102], rough: 0.42, metal: 1 },
  soot: { colour: [0.006, 0.006, 0.006], rough: 1 },
  liner: { colour: [0.016, 0.016, 0.0165], rough: 0.9, relief: ["carpet", 0.06, 0.8] },
  under: { colour: [0.018, 0.018, 0.0185], rough: 0.85 },
  plate: { colour: [1, 1, 1], rough: 0.35 },
  // Lamps
  lamp_clear: { colour: [0.01, 0.01, 0.01], rough: 0.05, clear: 0.93 },
  lamp_dark: { colour: [0.02, 0.021, 0.022], rough: 0.3, metal: 0.2 },
  lens: { colour: [0.02, 0.025, 0.03], rough: 0.02, clear: 0.62 },
  reflector: { colour: [0.9, 0.9, 0.9], rough: 0.1, metal: 1, glow: [0.25, 0.26, 0.28] },
  drl: { colour: [0.8, 0.8, 0.8], rough: 0.25, glow: [4.6, 4.9, 5.4] },
  amber: { colour: [0.75, 0.24, 0.02], rough: 0.25 },
  amber_clear: { colour: [0.62, 0.18, 0.012], rough: 0.1, coat: 1 },
  lamp_red: { colour: [0.34, 0.006, 0.009], rough: 0.03, clear: 0.4 },
  lamp_back: { colour: [0.3, 0.012, 0.014], rough: 0.22, metal: 0.4 },
  lamp_lit: { colour: [0.6, 0.02, 0.02], rough: 0.3, glow: [3.4, 0.05, 0.06] },
  lamp_white: { colour: [0.75, 0.75, 0.76], rough: 0.08, coat: 1 },
  // Wheels
  tyre: { colour: [0.024, 0.024, 0.0245], rough: 0.74, relief: ["concrete", 0.09, 0.35] },
  rim: { colour: [0.2, 0.205, 0.215], rough: 0.34, metal: 0.45, coat: 0.6 },
  rim_cut: { colour: [0.72, 0.73, 0.745], rough: 0.24, metal: 0.5, coat: 0.6 },
  disc: { colour: [0.42, 0.42, 0.42], rough: 0.28, metal: 1 },
  hub: { colour: [0.13, 0.13, 0.13], rough: 0.5, metal: 1 },
  caliper: { colour: [0.19, 0.195, 0.2], rough: 0.45, metal: 0.7 },
  // Cabin
  soft: { colour: [0.030, 0.032, 0.035], rough: 0.62, relief: ["leather", 0.022, 0.75] },
  hard: { colour: [0.040, 0.042, 0.045], rough: 0.5, relief: ["leather", 0.026, 0.55] },
  deep: { colour: [0.008, 0.008, 0.0085], rough: 0.8 },
  wrap: { colour: [0.021, 0.0215, 0.022], rough: 0.46, relief: ["leather", 0.018, 0.7] },
  inlay: { colour: [0.045, 0.17, 0.185], rough: 0.3, metal: 0.55, coat: 0.5 },
  stitch: { colour: [0.13, 0.46, 0.47], rough: 0.7 },
  cloth: { colour: [0.085, 0.09, 0.096], rough: 0.9, relief: ["cloth", 0.021, 1] },
  weave: { colour: [0.15, 0.157, 0.165], rough: 0.9, relief: ["knit", 0.042, 1] },
  head: { colour: [0.56, 0.55, 0.53], rough: 0.95, relief: ["carpet", 0.05, 0.35] },
  pale: { colour: [0.50, 0.49, 0.47], rough: 0.6, relief: ["leather", 0.03, 0.4] },
  carpet: { colour: [0.045, 0.046, 0.048], rough: 1, relief: ["carpet", 0.075, 1] },
  mat: { colour: [0.058, 0.059, 0.061], rough: 1, relief: ["carpet", 0.055, 1] },
  seal_in: { colour: [0.02, 0.02, 0.021], rough: 0.7 },
  belt: { colour: [0.03, 0.031, 0.033], rough: 0.5, relief: ["cloth", 0.012, 0.8] },
  buckle: { colour: [0.42, 0.012, 0.012], rough: 0.3 },
  speaker: { colour: [0.03, 0.031, 0.033], rough: 0.6, relief: ["knit", 0.045, 1] },
  label: { colour: [0.8, 0.82, 0.83], rough: 0.4, glow: [0.1, 0.11, 0.115] },
  cold: { colour: [0.06, 0.2, 0.6], rough: 0.4, glow: [0.01, 0.05, 0.2] },
  warm: { colour: [0.6, 0.06, 0.03], rough: 0.4, glow: [0.2, 0.02, 0.01] },
  lamp_milk: { colour: [0.72, 0.71, 0.69], rough: 0.3 },
  screen: { colour: [0, 0, 0], rough: 0.06, screen: 1.05 },
  cluster: { colour: [0, 0, 0], rough: 0.1, screen: 1.05 },
  knob: { colour: [0, 0, 0], rough: 0.1 },
};

/** A surface that no table knows. */
export const plain: Finish = { colour: [0.2, 0.2, 0.2], rough: 0.6 };

/** The hall. Its light is baked with these colours too: see tools/cars/carkit/showroom.py. */
export const hallFinishes: Record<string, Finish> = {
  floor: { colour: [0.34, 0.34, 0.345], rough: 0.2, relief: ["concrete", 2.6, 0.012] },
  ceiling: { colour: [0.16, 0.165, 0.175], rough: 0.9 },
  wall: { colour: [0.52, 0.52, 0.51], rough: 0.85 },
  panel: { colour: [0.085, 0.092, 0.1], rough: 0.7 },
  wood: { colour: [0.27, 0.165, 0.095], rough: 0.55 },
  metal: { colour: [0.1, 0.105, 0.11], rough: 0.4 },
  leaf: { colour: [0.06, 0.14, 0.05], rough: 0.5 },
  pot: { colour: [0.3, 0.3, 0.3], rough: 0.7 },
  seat: { colour: [0.14, 0.17, 0.18], rough: 0.85, relief: ["cloth", 0.05, 0.8] },
  desk: { colour: [0.55, 0.55, 0.54], rough: 0.35 },
  strip: { colour: [0, 0, 0], rough: 1, glow: [15, 15, 15.3] },
  pane: { colour: [0, 0, 0], rough: 1, glow: [1.35, 1.42, 1.5] },
  cove: { colour: [0, 0, 0], rough: 1, glow: [5, 4.2, 3.2] },
};
