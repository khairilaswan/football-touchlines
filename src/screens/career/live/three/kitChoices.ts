import type * as T from "three";
import type { Collar } from "../../../../components/kitDesign";
import type { Id, MatchPlayer, Position } from "../../../../types";
import { randomStream } from "./surfaces";

// Teammates share a kit but not how they wear it: tight or loose, socks up or
// down, and boots of their own. The choice follows from who the player is, so
// it stays the same in every match, replay and saved game.

/** Kinds of socks and boots, in the order of `worn` in athlete.json. */
export const SOCKS = { regular: 0, high: 1, low: 2 } as const;
export const BOOTS = { laced: 0, laceless: 1, collared: 2 } as const;
/** Patterns on the upper; the shader tells them apart by number. */
export const DESIGN = { classic: 0, hairlines: 1, blocks: 2, contours: 3 } as const;

export interface KitChoice {
  /** 0 for the usual cut, up to 1 for loose, below 0 for tight and short. */
  shirt: number;
  shorts: number;
  socks: number;
  boots: number;
  design: number;
  /** The upper, its second colour, and the sole. */
  colours: readonly [string, string, string];
  /** Not his to choose: it comes with the kit. */
  collar?: Collar;
}

/** What officials and the touchline wear, and a player nobody knows. */
export const PLAIN: KitChoice = {
  shirt: 0,
  shorts: 0,
  socks: SOCKS.regular,
  boots: BOOTS.laced,
  design: DESIGN.classic,
  colours: ["#111111", "#f2f2f2", "#f2f2f2"],
};

const COLOURS: KitChoice["colours"][] = [
  ["#14171c", "#eceeed", "#eceeed"],
  ["#14171c", "#c8a04a", "#2a2d33"],
  ["#eceeee", "#1b2028", "#1b2028"],
  ["#eceeee", "#e4572e", "#e4572e"],
  ["#ee5b2c", "#1a1e26", "#f0f1ee"],
  ["#d9e449", "#1c232c", "#1c232c"],
  ["#17798c", "#e6f0ec", "#d9e449"],
  ["#ea4c86", "#fbeef2", "#2b2f3c"],
  ["#2952c4", "#eef1f6", "#f08a2c"],
  ["#c3222f", "#f1efea", "#17191d"],
  ["#8fdccb", "#2a3568", "#eef3f0"],
  ["#5a3596", "#f0c64e", "#eceaf2"],
];

const WIDE: Position[] = ["LW", "RW", "AM"];

export function kitChoice(id: Id, player?: Pick<MatchPlayer, "natural_position" | "attributes">): KitChoice {
  // Clubs' ids run on, so mix them well or teammates would come out alike.
  let seed = Math.imul(id ^ 0x2f6e2b1, 0x9e3779b1);
  seed = Math.imul(seed ^ (seed >>> 15), 0x85ebca6b);
  const random = randomStream(seed ^ (seed >>> 13));
  random();
  const flair = Math.max(-1, Math.min(1, ((player?.attributes?.flair || 50) - 50) / 50));
  const keeper = player?.natural_position === "GK";
  const wide = !!player && WIDE.includes(player.natural_position);
  const between = (a: number, b: number) => a + (b - a) * random();
  /** One of three, by the share of the first and the last. */
  const cut = (tight: number, loose: number, a: [number, number], b: [number, number], c: [number, number]) => {
    const r = random();
    return between(...(r < tight ? a : r < 1 - loose ? b : c));
  };
  const shirt = cut(0.24 + 0.08 * flair, 0.26, [-0.4, -0.2], [-0.1, 0.15], [0.5, 1]);
  const shorts = cut(0.2 + 0.08 * flair, 0.28, [-0.8, -0.45], [-0.2, 0.2], [0.5, 1]);
  const low = keeper ? 0 : 0.12 + 0.12 * flair + (wide ? 0.08 : 0),
    high = 0.12;
  const r = random();
  const socks = r < low ? SOCKS.low : r > 1 - high ? SOCKS.high : SOCKS.regular;
  const design = Math.floor(random() * 4);
  const boots = design === DESIGN.hairlines ? BOOTS.laceless : design === DESIGN.blocks ? BOOTS.collared : BOOTS.laced;
  return { shirt, shorts, socks, boots, design, colours: COLOURS[Math.floor(random() * COLOURS.length)] };
}

/** Set how loosely a player's shirt and shorts hang. The code-built body has no such cuts. */
export function wearFit(mesh: T.SkinnedMesh, choice: KitChoice) {
  const at = mesh.morphTargetDictionary;
  if (at?.shirt === undefined || !mesh.morphTargetInfluences) return;
  mesh.morphTargetInfluences[at.shirt] = choice.shirt;
  mesh.morphTargetInfluences[at.shorts] = choice.shorts;
}
