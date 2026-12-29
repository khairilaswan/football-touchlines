import type { Surface } from "../facilities/estate/layers";
import type { Species } from "../facilities/estate/treeShapes";
import type { Style } from "./types";

/** What a city is built of. Every part of the world gets one of these, and the seed picks from its lists. */
export interface Look {
  walls: number[];
  /** Share of the walls that show their bricks. */
  brick: number;
  bricks: number[];
  roofs: number[];
  /** Slope of the roofs of houses and of the old middle, 0 for flat ones. */
  slope: number;
  /** Share of the buildings in the middle with a sloping roof. */
  pitched: number;
  chimneys: boolean;
  /** Tanks and dishes on flat roofs. */
  tanks: boolean;
  doors: number[];
  frames: number;
  /** A wall around the garden instead of a hedge. */
  walled: boolean;
  trees: Species[];
  /** Share of palms among the trees. */
  palms: number;
  lawn: number;
  /** Share of the country around that is bare sand. */
  sand?: number;
}

const white = 0xecebe5,
  green = 0x5f7a3a,
  dry = 0x8f8a55;
const doors = [0x22402f, 0x7a1f22, 0x1e3350, 0x2a2d30, 0x6d8c96, 0xd9d6cb],
  bricks = [0x9b5f48, 0xa87058, 0x8a5644, 0xb08064];

export const looks: Record<Style, Look> = {
  british: {
    ...{ walls: [0xe2dccb, 0xd8cdb4, 0xecebe4, 0xcfc4ae], brick: 0.68, bricks, roofs: [0x565d66, 0x6b5348, 0x7d4d3c, 0x4c525a] },
    ...{ slope: 0.62, pitched: 0.75, chimneys: true, tanks: false, doors, frames: white, walled: false },
    ...{ trees: ["lime", "plane", "oak", "birch"], palms: 0, lawn: green },
  },
  nordic: {
    ...{ walls: [0x9a3b2e, 0xd9b45a, 0xe9e6da, 0x6f8c99, 0xb9543a, 0xcfd3cf], brick: 0.15, bricks, roofs: [0x3d4248, 0x7a4334, 0x55504c] },
    ...{ slope: 0.72, pitched: 0.8, chimneys: true, tanks: false, doors, frames: white, walled: false },
    ...{ trees: ["birch", "pine", "birch", "lime"], palms: 0, lawn: green },
  },
  continental: {
    ...{ walls: [0xe6d9b8, 0xd9c6a4, 0xe9e4d6, 0xc9b79a, 0xd6cbb9, 0xe0c39a], brick: 0.18, bricks, roofs: [0x8a4a36, 0x7a4032, 0x54585e, 0x94553d] },
    ...{ slope: 0.78, pitched: 0.85, chimneys: true, tanks: false, doors, frames: white, walled: false },
    ...{ trees: ["lime", "plane", "oak", "poplar"], palms: 0, lawn: green },
  },
  mediterranean: {
    ...{ walls: [0xe9d3a7, 0xe3b98c, 0xf0e7d6, 0xd9a07a, 0xe8c9a0, 0xf2eee4], brick: 0.04, bricks, roofs: [0xb0623f, 0xa65a3a, 0xbd7148] },
    ...{ slope: 0.36, pitched: 0.72, chimneys: false, tanks: false, doors: [0x2f5a48, 0x6a3b24, 0x2c4f6b, 0x4a4a42], frames: 0x4d6a58, walled: true },
    ...{ trees: ["pine", "poplar", "pine", "plane"], palms: 0.22, lawn: 0x79803f, sand: 0.3 },
  },
  latin: {
    ...{ walls: [0xe8b04a, 0xd76f4c, 0x6ea7a0, 0xe9dcc0, 0xc95d5d, 0x7f9fc4, 0xf0ece0], brick: 0.16, bricks, roofs: [0xa9583a, 0x9a9187, 0xb56a45] },
    ...{ slope: 0.3, pitched: 0.3, chimneys: false, tanks: true, doors: [0x5a3324, 0x2f4d45, 0x7c2a22], frames: 0xe6e0d0, walled: true },
    ...{ trees: ["plane", "oak", "pine"], palms: 0.35, lawn: green },
  },
  desert: {
    ...{ walls: [0xe2cfa8, 0xd8c196, 0xeee3cb, 0xcdb288, 0xf0e9da], brick: 0, bricks, roofs: [0xd9c8a4, 0xcfbf9d] },
    ...{ slope: 0, pitched: 0, chimneys: false, tanks: true, doors: [0x6a4326, 0x2f5f66, 0x51382a], frames: 0x8a7350, walled: true },
    ...{ trees: ["pine"], palms: 0.8, lawn: dry, sand: 0.96 },
  },
  tropical: {
    ...{ walls: [0xf0ead8, 0xe6cfa5, 0xbfd6cc, 0xe9c3a5, 0xf4f1e8, 0xd4dfe2], brick: 0.05, bricks, roofs: [0x9c4a34, 0xb0593c, 0x6f7a80] },
    ...{ slope: 0.46, pitched: 0.45, chimneys: false, tanks: true, doors: [0x5a3324, 0x34495a, 0x3a5a44], frames: 0xf0eee6, walled: true },
    ...{ trees: ["plane", "oak", "oak"], palms: 0.5, lawn: 0x547d33 },
  },
  modern: {
    ...{ walls: [0xdad7ce, 0xc7c2b6, 0xb7bcc0, 0xe6e3da, 0xa8a196], brick: 0.24, bricks, roofs: [0x5a5f64, 0x6b625a, 0x484d52] },
    ...{ slope: 0.5, pitched: 0.08, chimneys: false, tanks: true, doors, frames: 0x3a3f44, walled: false },
    ...{ trees: ["plane", "oak", "pine", "lime"], palms: 0.05, lawn: green },
  },
};

/** Only these surfaces get painted maps. The others keep their plain colour, which is enough from the air. */
export const mappedSurfaces: Exclude<Surface, "glass">[] = ["brick", "render", "concrete", "paving", "asphalt", "rooftile", "lawn"];
