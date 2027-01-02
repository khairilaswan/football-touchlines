import { kitCut, usualNumber, type KitDetails, type KitPattern, type NumberStyle } from "../../../../components/kitDesign";
import type { MatchPlayer } from "../../../../types";
import { readable } from "./brand";

// The name and number on the back of a shirt, and the small number on the
// shorts. The usual number is a heavy font. The others are drawn here stroke
// by stroke, so that they look the same on every computer.

/** Each player's own prints at 640 pixels a metre: name and number on the back,
 * 0.4 m wide and 0.5 m tall from the pelvis, and below them the small number
 * on the right leg of the shorts. */
export const PRINTS = { width: 256, height: 384, back: 320, leg: 64, metre: 640 } as const;

type G = Pick<
  CanvasRenderingContext2D,
  | "save" | "restore" | "translate" | "scale" | "transform" | "beginPath" | "moveTo" | "lineTo" | "arcTo" | "closePath" | "stroke" | "fill" | "clearRect" | "fillRect" | "clip" | "rect"
  | "strokeText" | "fillText" | "measureText" | "fillStyle" | "strokeStyle" | "lineWidth" | "lineJoin" | "lineCap" | "miterLimit" | "font" | "letterSpacing" | "textAlign" | "textBaseline" | "globalCompositeOperation"
>;

// The middle of every stroke, in a box from 0,0 at the top left to 1,1. A
// stroke that ends where it began is closed.
const STROKES: Record<string, [number, number][][]> = {
  "0": [[[0, 0], [1, 0], [1, 1], [0, 1], [0, 0]]],
  "1": [[[0.12, 0.2], [0.55, 0], [0.55, 1]]],
  "2": [[[0, 0.22], [0, 0], [1, 0], [1, 0.46], [0, 0.88], [0, 1], [1, 1]]],
  "3": [[[0, 0.18], [0, 0], [1, 0], [1, 0.48], [0.4, 0.48]], [[0.4, 0.48], [1, 0.48], [1, 1], [0, 1], [0, 0.82]]],
  "4": [[[0.74, 1], [0.74, 0], [0, 0.7], [1.12, 0.7]]],
  "5": [[[1, 0], [0.04, 0], [0, 0.44], [1, 0.44], [1, 1], [0, 1], [0, 0.82]]],
  "6": [[[1, 0.2], [1, 0], [0, 0], [0, 1], [1, 1], [1, 0.45], [0, 0.45]]],
  "7": [[[0, 0], [1, 0], [1, 0.1], [0.38, 1]]],
  "8": [[[0, 0], [1, 0], [1, 0.47], [0, 0.47], [0, 0]], [[0, 0.47], [1, 0.47], [1, 1], [0, 1], [0, 0.47]]],
  "9": [[[0, 0.8], [0, 1], [1, 1], [1, 0], [0, 0], [0, 0.55], [1, 0.55]]],
};

interface Face {
  /** Of the strokes, as a part of the height. */
  thick: number;
  /** Width of a digit by its height, measured over the strokes. */
  wide: number;
  /** How much of a corner is taken off, as a part of the height. */
  corner: number;
  round?: boolean;
  slant?: number;
  name: string;
}
const FACES: Record<Exclude<NumberStyle, "block">, Face> = {
  college: { thick: 0.2, wide: 0.62, corner: 0.12, name: "900 # Rockwell, 'Roboto Slab', Georgia, serif" },
  rounded: { thick: 0.19, wide: 0.62, corner: 0.24, round: true, name: "900 # 'Arial Rounded MT Bold', 'Varela Round', Nunito, sans-serif" },
  inline: { thick: 0.215, wide: 0.64, corner: 0.06, name: "900 # sans-serif" },
  sharp: { thick: 0.165, wide: 0.6, corner: 0.05, slant: 0.17, name: "italic 900 # 'Arial Narrow', sans-serif" },
  stencil: { thick: 0.215, wide: 0.64, corner: 0.09, name: "900 # Impact, sans-serif" },
};

/** One digit's strokes, with its top left corner at the origin. */
function trace(g: G, digit: string, face: Face, height: number) {
  const { thick, wide, corner, round } = face;
  const w = (wide - thick) * height,
    h = (1 - thick) * height,
    at = (thick / 2) * height;
  for (const stroke of STROKES[digit]) {
    const points = stroke.map(([x, y]) => [at + x * w, at + y * h]);
    const closed = points[0].join() === points[points.length - 1].join();
    if (closed) points.pop();
    const n = points.length;
    g.beginPath();
    for (let i = 0; i < n; i++) {
      const p = points[i],
        a = points[(i + n - 1) % n],
        b = points[(i + 1) % n];
      if (!closed && (i === 0 || i === n - 1)) {
        if (i) g.lineTo(p[0], p[1]);
        else g.moveTo(p[0], p[1]);
        continue;
      }
      const la = Math.hypot(a[0] - p[0], a[1] - p[1]),
        lb = Math.hypot(b[0] - p[0], b[1] - p[1]);
      const r = Math.min(corner * height, la * 0.48, lb * 0.48);
      const from = [p[0] + ((a[0] - p[0]) * r) / la, p[1] + ((a[1] - p[1]) * r) / la],
        to = [p[0] + ((b[0] - p[0]) * r) / lb, p[1] + ((b[1] - p[1]) * r) / lb];
      if (i === 0) g.moveTo(from[0], from[1]);
      else g.lineTo(from[0], from[1]);
      if (round) {
        // The round corner that ends at `to`, whatever the angle.
        const turn = Math.abs(Math.PI - Math.acos(((a[0] - p[0]) * (b[0] - p[0]) + (a[1] - p[1]) * (b[1] - p[1])) / (la * lb)));
        g.arcTo(p[0], p[1], to[0], to[1], r / Math.max(0.05, Math.tan(turn / 2)));
      }
      g.lineTo(to[0], to[1]);
    }
    if (closed) g.closePath();
    g.stroke();
  }
}

const KERN = 0.07;
/** A number with the middle of its base at x, y. `across` is the room that it has, `narrow` how far a font's digits are pressed together. */
export function paintNumber(g: G, text: string, x: number, y: number, height: number, across: number, style: NumberStyle, colour: string, edge?: string, narrow = 0.82) {
  if (style === "block") {
    // 0.72 is how tall the digits of such a font are.
    const size = height / 0.72;
    g.save();
    g.translate(x, y);
    g.scale(narrow, 1);
    g.textAlign = "center";
    g.textBaseline = "alphabetic";
    g.lineJoin = "round";
    g.font = `900 ${size.toFixed(1)}px sans-serif`;
    if (edge) {
      g.strokeStyle = edge;
      g.lineWidth = height * 0.1;
      g.strokeText(text, 0, 0, across);
    }
    g.fillStyle = colour;
    g.fillText(text, 0, 0, across);
    g.restore();
    return;
  }
  const face = FACES[style];
  const digits = [...text].filter((c) => STROKES[c]);
  const width = (c: string) => (c === "1" ? 0.72 : 1) * face.wide * height;
  const total = digits.reduce((sum, c) => sum + width(c), 0) + Math.max(0, digits.length - 1) * KERN * height;
  const squeeze = Math.min(1, across / total);
  g.save();
  g.translate(x, y - height);
  g.scale(squeeze, 1);
  if (face.slant) g.transform(1, 0, -face.slant, 1, (face.slant * height) / 2, 0);
  g.translate(-total / 2, 0);
  g.lineJoin = face.round ? "round" : "miter";
  g.lineCap = face.round ? "round" : "butt";
  g.miterLimit = 4;
  const draw = (ink: string, line: number) => {
    g.strokeStyle = ink;
    g.lineWidth = line;
    let left = 0;
    for (const c of digits) {
      g.save();
      g.translate(left, 0);
      trace(g, c, face, height);
      g.restore();
      left += width(c) + KERN * height;
    }
  };
  const thick = face.thick * height;
  if (edge) {
    // A cut-off end needs its edge too.
    const cap = g.lineCap;
    if (!face.round) g.lineCap = "square";
    draw(edge, thick + height * 0.07);
    g.lineCap = cap;
  }
  draw(colour, thick);
  if (style === "inline") draw(edge ?? readable(undefined, colour), thick * 0.16);
  if (style === "stencil") {
    // The bridges of the stencil: nothing is printed there.
    let left = 0;
    for (const c of digits) {
      const middle = c === "1" ? 0 : width(c) / 2;
      if (middle) g.clearRect(left + middle - height * 0.022, -height * 0.05, height * 0.044, height * 1.1);
      left += width(c) + KERN * height;
    }
  }
  g.restore();
}

export interface Printed {
  shirt: string;
  trim: string;
  pattern: KitPattern;
  shorts: string;
  details?: KitDetails;
}
/** What colour the name and number have on the shirt, and the number on the shorts. */
export function numberInks({ shirt, trim, pattern, shorts, details }: Printed) {
  const cut = kitCut(shirt, trim, pattern, details),
    { number } = cut;
  const usual = number ? undefined : usualNumber(shirt, trim, cut);
  return {
    shirt: number ?? usual?.colour ?? readable(trim, shirt),
    edge: usual && !details?.number_edge ? usual.edge : cut.numberEdge,
    // A chosen colour that would vanish on the shorts gives way there.
    shorts: readable(number && readable(number, shorts) === number ? number : trim, shorts),
  };
}

/** Surname and number on the back, and the number again on the shorts. `sharp`: how many pixels for one of the usual. */
export function paintPrints(canvas: HTMLCanvasElement, sharp: number, person: Pick<MatchPlayer, "name" | "number"> | undefined, kit: Printed) {
  const g = canvas.getContext("2d")!;
  g.clearRect(0, 0, canvas.width, canvas.height);
  if (!person) return;
  const { width, height, metre: m, back } = PRINTS;
  const style = kit.details?.number_style ?? "block";
  const ink = numberInks(kit);
  g.save();
  g.scale(sharp, sharp);
  const number = String(person.number);
  const middle = width / 2;
  g.fillStyle = ink.shirt;
  g.textAlign = "center";
  g.textBaseline = "alphabetic";
  g.font = (style === "block" ? "900 # sans-serif" : FACES[style].name).replace("#", "29px");
  g.letterSpacing = "2px";
  // Edged in the shirt's own colour, or a stripe in the print's colour would swallow it.
  g.lineJoin = "round";
  const name = person.name.split(" ").pop()!.toUpperCase();
  if (ink.edge) {
    g.strokeStyle = ink.edge;
    g.lineWidth = ink.edge === kit.shirt ? 7 : 4;
    g.strokeText(name, middle, back - 0.395 * m, 0.3 * m);
  }
  g.fillText(name, middle, back - 0.395 * m, 0.3 * m);
  g.letterSpacing = "0px";
  paintNumber(g, number, middle, back - 0.098 * m, 0.2225 * m, 0.33 * m, style, ink.shirt, ink.edge);
  paintNumber(g, number, middle, height - 10, 0.0675 * m, 0.12 * m, style, ink.shorts, style === "block" || !ink.edge ? undefined : kit.shorts, 1);
  g.restore();
}
