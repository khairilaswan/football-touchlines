import { BEARDS, FRAME_SHAPES, HAIR_GROUPS } from "../../components/looks";
import { IDEAS } from "./plan";

// Small pictures of the 3D model, side by side in the order of the lists in
// components/looks.ts and plan.ts. See art/README.md for how to draw them again.

/** Pictures in a row of a sheet. */
export const ACROSS = 10;
export const HAIR = HAIR_GROUPS.flatMap(([, styles]) => styles);
const SHEETS = {
  "hair-man": [new URL("./art/hair-man.webp", import.meta.url).href, HAIR.length],
  "hair-woman": [new URL("./art/hair-woman.webp", import.meta.url).href, HAIR.length],
  "ideas-man": [new URL("./art/ideas-man.webp", import.meta.url).href, IDEAS.man.length],
  "ideas-woman": [new URL("./art/ideas-woman.webp", import.meta.url).href, IDEAS.woman.length],
  beards: [new URL("./art/beards.webp", import.meta.url).href, BEARDS.length],
  frames: [new URL("./art/frames.webp", import.meta.url).href, FRAME_SHAPES.length],
} as const;

export function Picture({ sheet, at }: { sheet: keyof typeof SHEETS; at: number }) {
  const [url, count] = SHEETS[sheet],
    down = Math.ceil(count / ACROSS),
    part = (i: number, of: number) => `${of > 1 ? (i / (of - 1)) * 100 : 0}%`;
  return (
    <i
      className="look-picture"
      aria-hidden="true"
      style={{ backgroundImage: `url(${url})`, backgroundSize: `${ACROSS * 100}% ${down * 100}%`, backgroundPosition: `${part(at % ACROSS, ACROSS)} ${part(Math.floor(at / ACROSS), down)}` }}
    />
  );
}
