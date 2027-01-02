import { luckOf, type Town } from "./plan";

// The colours and the furniture of one restaurant. The town style gives the
// lists, and the number of the restaurant picks from them.

export type ChairKind = "bentwood" | "spindle" | "ladder" | "cross";
export type Shade = "brass" | "opal" | "dome" | "rattan" | "iron";
export interface Look {
  town: Town;
  wall: number;
  /** The lower part of the walls: panels of wood, or a strip of tiles. */
  low: number;
  /** One wall shows its bricks or stones. */
  bare: number | null;
  ceiling: number;
  floor: number[];
  wood: number;
  /** Chairs, and what covers the benches. */
  chair: ChairKind;
  seat: number;
  frame: number;
  bench: number;
  accent: number;
  shade: Shade;
  shadeColour: number;
  /** A cloth on the tables, with squares in the accent colour or without. */
  cloth: "plain" | "check" | null;
  linen: number;
  top: number;
  /** How the pictures are made. */
  ink: string[];
  /** A number of its own for whatever else differs. */
  seed: number;
}

type Scheme = Pick<Look, "wall" | "low" | "accent" | "bench">;
const british: Scheme[] = [
  { wall: 0xd8cdb0, low: 0x2c4a3b, accent: 0xb58a3c, bench: 0x7c4023 }, // racing green
  { wall: 0xd2cbb8, low: 0x24374f, accent: 0xc08a45, bench: 0x8a4526 }, // navy
  { wall: 0xdccfae, low: 0x5c2323, accent: 0xb99547, bench: 0x2f4b3b }, // oxblood
  { wall: 0xe0d9c6, low: 0x74856b, accent: 0x8f5a33, bench: 0x5a3421 }, // sage
  { wall: 0xc79a45, low: 0x33373a, accent: 0x2f5a58, bench: 0x2c4a4c }, // mustard
  { wall: 0xcf9f90, low: 0x4c2c33, accent: 0xb98d4a, bench: 0x6b2f38 }, // dusty pink
];
const mediterranean: Scheme[] = [
  { wall: 0xe9e5d9, low: 0x2f6a97, accent: 0x2c618c, bench: 0xd9d2bf }, // white and blue
  { wall: 0xdca75c, low: 0x8c3f26, accent: 0x7d3520, bench: 0x9a4a2c }, // ochre
  { wall: 0xd99f84, low: 0x3c7468, accent: 0x356a60, bench: 0x3f7a6d }, // terracotta pink
  { wall: 0xe6d28f, low: 0x2f7050, accent: 0x2b6648, bench: 0x386f4d }, // lemon
  { wall: 0xd8cbae, low: 0x93402f, accent: 0x8c3a2b, bench: 0x8c4232 }, // stone
  { wall: 0xdcd6b8, low: 0x66743a, accent: 0x5b6a31, bench: 0x6b7740 }, // olive
];

export function lookOf(seed: number, town: Town): Look {
  const luck = luckOf(seed, 2);
  const pick = <V>(list: readonly V[]) => list[Math.floor(luck() * list.length) % list.length];
  if (town === "british") {
    const scheme = pick(british),
      dark = luck() < 0.6;
    return {
      ...{ town, ...scheme, seed },
      bare: luck() < 0.42 ? pick([0x8f5742, 0x9b6450, 0x7f4f40]) : null,
      ceiling: 0xded8c8,
      floor: dark ? [0x5a3d27, 0x64442b, 0x4f3522] : [0x8b6540, 0x94704a, 0x7d5937],
      wood: dark ? 0x4a2f1d : 0x6b4528,
      chair: pick<ChairKind>(["bentwood", "spindle"]),
      seat: scheme.bench,
      frame: luck() < 0.5 ? 0x38241a : 0x6a4529,
      shade: pick<Shade>(["brass", "opal", "dome"]),
      shadeColour: pick([0x23402f, 0x1d2b3a, 0x2a2a2c, 0x7a2f22]),
      ...{ cloth: null, linen: 0xefece2, top: dark ? 0x6b4427 : 0x83582f },
      ink: ["#3c4a44", "#7c5a38", "#a88a54", "#51606e", "#8a4a36"],
    };
  }
  const scheme = pick(mediterranean),
    clothed = luck();
  return {
    ...{ town, ...scheme, seed },
    bare: luck() < 0.35 ? pick([0xc9b48c, 0xbfa77f, 0xd0bf9d]) : null,
    ceiling: 0xe8e2d0,
    floor: luck() < 0.75 ? [0xb06a45, 0xa9623e, 0xb9754f, 0xa05a3a] : [0xcdb894, 0xc4ae88, 0xd6c3a1],
    wood: pick([0x6b4528, 0x7a5232, 0x55381f]),
    chair: pick<ChairKind>(["ladder", "cross"]),
    seat: 0xc9a566,
    frame: luck() < 0.55 ? scheme.accent : pick([0x8a5f38, 0x6b4528]),
    shade: pick<Shade>(["rattan", "iron", "rattan"]),
    shadeColour: 0xc79a5b,
    cloth: clothed < 0.4 ? "check" : clothed < 0.72 ? "plain" : null,
    linen: 0xf2ede0,
    top: 0x9a6b40,
    ink: ["#2c6f9a", "#d98a3d", "#c5503a", "#4d8a7c", "#e3b75a"],
  };
}
