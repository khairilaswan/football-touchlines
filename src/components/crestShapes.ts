// Crest outlines and charges, shared with the 3D kit painter.
/** Shield outlines on a 100 x 120 box. */
export const SHAPES = [
  "M10 8 H90 V58 C90 88 70 104 50 114 C30 104 10 88 10 58 Z", // classic shield
  "M50 6 L92 22 V60 C92 88 72 104 50 114 C28 104 8 88 8 60 V22 Z", // pointed top
  "M14 6 H86 Q94 6 94 14 V70 Q94 100 50 114 Q6 100 6 70 V14 Q6 6 14 6 Z", // rounded
  "M50 4 A50 50 0 1 1 49.9 4 Z", // roundel (drawn as a circle)
  "M8 10 H92 L86 70 L50 114 L14 70 Z", // tapered
] as const;

/** Simple heraldic charges, centred on (50, 52) and about 40 units across. */
export const CHARGES: Record<string, string> = {
  star: "M50 30 L56 46 L73 46 L59 56 L64 72 L50 62 L36 72 L41 56 L27 46 L44 46 Z",
  crown: "M30 64 L28 40 L39 50 L50 34 L61 50 L72 40 L70 64 Z M30 68 H70 V74 H30 Z",
  tower: "M36 74 V44 H40 V38 H45 V44 H48 V38 H52 V44 H55 V38 H60 V44 H64 V74 Z M46 74 V62 A4 4 0 0 1 54 62 V74 Z",
  ball: "M50 32 A20 20 0 1 1 49.9 32 Z",
  cross: "M45 32 H55 V47 H70 V57 H55 V74 H45 V57 H30 V47 H45 Z",
  waves: "M28 44 Q34 38 40 44 T52 44 T64 44 T76 44 V50 Q70 44 64 50 T52 50 T40 50 T28 50 Z M28 58 Q34 52 40 58 T52 58 T64 58 T76 58 V64 Q70 58 64 64 T52 64 T40 64 T28 64 Z",
  oak: "M50 30 C62 36 64 46 58 52 C66 54 66 64 56 66 L52 66 V76 H48 V66 L44 66 C34 64 34 54 42 52 C36 46 38 36 50 30 Z",
  anchor: "M48 32 H52 V38 H58 V42 H52 V66 C60 65 66 60 68 54 L72 56 C68 68 60 72 50 72 C40 72 32 68 28 56 L32 54 C34 60 40 65 48 66 V42 H42 V38 H48 Z",
  bird: "M30 52 C38 40 48 42 52 48 C56 40 66 36 74 40 C66 44 62 50 60 56 C56 64 48 68 40 66 L34 72 L36 62 C32 60 30 56 30 52 Z",
};
export const CHARGE_KEYS = Object.keys(CHARGES);

export const DIVISIONS = ["plain", "pale", "fess", "quarterly", "bend", "chevron", "stripes", "border"] as const;
