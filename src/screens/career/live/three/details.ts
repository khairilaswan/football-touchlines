import { HAIR_COLOURS } from "../../../../components/Face";
import type { Identity } from "./identity";
import { randomStream } from "./surfaces";

export const swatch = (i: number): [number, number] => [356 + 100 * (i % 4), 483 + 79 * Math.floor(i / 4)];
const eyes: Record<string, string> = {
  blue: "#6891b8",
  green: "#71865c",
  hazel: "#8c7449",
  grey: "#9dabb5",
  amber: "#b0732b",
  brown: "#543523",
  dark_brown: "#291508",
};
export function details(g: CanvasRenderingContext2D, p: Identity, keeper: boolean, trim: string) {
  const { a, skin, beard, hair } = p;
  const random = randomStream(p.seed);
  const stroke = (color: string, width: number, x: number, y: number, dx: number, dy: number) => {
    g.strokeStyle = color;
    g.lineWidth = width;
    g.beginPath();
    g.moveTo(x, y);
    g.lineTo(x + dx, y + dy);
    g.stroke();
  };
  function marks(place: string, width: number, height: number) {
    for (const m of a.tattoos ?? []) {
      if (m.place !== place) continue;
      const r = Math.min(width, height) * (0.16 + 0.095 * m.size);
      g.save();
      g.translate((random() - 0.5) * width * 0.55, (random() - 0.5) * height * 0.6);
      g.rotate(random() - 0.5);
      g.globalAlpha = 0.63;
      g.strokeStyle = "#162530";
      g.lineWidth = 1.45;
      for (let i = 0; i < 5 + m.size * 2; i++) {
        g.rotate(2.4);
        g.beginPath();
        g.moveTo(0, 0);
        g.bezierCurveTo(-0.83 * r, 0.4 * r, 0.24 * r, 0.7 * r, 0, r);
        g.quadraticCurveTo(r * 0.42, r * 0.47, 0, 0);
        g.stroke();
      }
      g.restore();
    }
    for (const m of a.scars ?? []) {
      if (m.place !== place) continue;
      const x = (random() - 0.5) * width,
        y = (random() - 0.5) * height;
      const length = m.size * height * 0.085;
      stroke("#8f412c88", 1.9, x, y, 0.6 * length, length);
      stroke("#f6d5b871", 0.9, x + 1, y, 0.6 * length, length);
    }
  }
  g.save();
  g.translate(150, 448);
  g.fillStyle = skin;
  g.globalAlpha = 0.17;
  g.fillRect(-150, 0, 300, 300);
  g.globalAlpha = 1;
  // Fade out the portrait at the temples, scalp and under the chin.
  const edge = g.createRadialGradient(0, 148, 60, 0, 148, 116);
  edge.addColorStop(0, skin + "00");
  edge.addColorStop(1, skin);
  g.fillStyle = edge;
  g.fillRect(-150, 0, 300, 300);
  const spot = (x: number, y: number, r: number, color: string) => {
    g.fillStyle = color;
    g.beginPath();
    g.arc(x, y, r, 0, Math.PI * 2);
    g.fill();
  };
  for (const s of [-1, 1]) {
    g.save();
    g.translate(0, s * (100 - (a.symmetry || 100)) * 0.047);
    const iris = eyes[a.eye_colour ?? ""] ?? "#492e1d";
    spot(39 * s, 131, a.eye_shape === "round" ? 6 : 5, iris + "aa");
    spot(39 * s, 131, 2.9, "#18110fbe");
    spot(39 * s - 1.5, 129, 1.1, "#fcfbf3bc");
    const brow = HAIR_COLOURS[a.brow_colour ?? ""] ?? hair;
    stroke(brow + "67", 2 + (a.brow_thickness || 50) * 0.07, 14 * s, 113, 35 * s, a.brow_shape === "arched" ? -9 : -4);
    stroke(brow + "56", 2 + (a.brow_thickness || 50) * 0.04, 49 * s, a.brow_shape === "arched" ? 104 : 109, 17 * s, 6);
    g.restore();
    if (a.complexion === "ruddy" || a.complexion === "glowing") {
      spot(56 * s, 165, 20, a.complexion === "ruddy" ? "#b4422922" : "#ffe4bf20");
    }
  }
  const speckle = (n: number, r: number, color: string, y: number, spread: number) => {
    for (let j = 0; j < n; j++) spot(random() * 142 - 71, y + spread * (random() - 0.5), r * (0.45 + 0.6 * random()), color);
  };
  speckle(a.skin_texture === "rough" || a.skin_texture === "pitted" ? 600 : 160, 0.72, "#44261a31", 152, 188);
  speckle((a.freckles ?? 0) * 2, 1.45, "#662d1259", 162, 37);
  speckle(a.moles ?? 0, 2.7, "#41200dc9", 162, 110);
  speckle(a.age_spots ?? 0, 2, "#6934114d", 130, 140);
  speckle(a.blemishes ?? 0, 1.8, "#ad492f4f", 168, 95);
  for (let j = 0; j < Math.floor((a.wrinkles ?? 0) / 14); j++) {
    stroke("#5530223a", 1, -33, 92 - 6 * j, 60, random() * 3);
    for (const s of [-1, 1]) stroke("#502f2760", 0.9, 59 * s, 135, s * 12, j * 2 - 4);
  }
  g.save();
  g.translate(0, 153);
  marks("face", 130, 128);
  g.restore();
  const style = a.facial_hair;
  if (style === "clean_shaven" && [2, 3, 5, 6].includes(p.face)) {
    g.fillStyle = skin + "90";
    g.beginPath();
    g.ellipse(0, 253, 58, 20, 0, 0, Math.PI * 2);
    g.fill();
    for (const s of [-1, 1]) stroke(skin + "86", 34, 72 * s, 173, -22 * s, 69);
  }
  const whiskers = style === "moustache" || style === "goatee" || style === "beard" || (a.moustache && a.moustache !== "none");
  if (whiskers || (style && style !== "clean_shaven")) {
    const len = style === "stubble" ? 1 : a.beard_length === "long" ? 13 : a.beard_length === "medium" ? 8 : 4;
    for (let j = 0; j < (style === "stubble" ? 900 : 2600) + 27 * (a.beard_density ?? 40); j++) {
      const x = random() * 162 - 81,
        ax = Math.abs(x),
        y = 161 + random() * 117;
      const upperLip = whiskers && ax < 38 && Math.abs(y - (195 + ax * 0.35)) < 7;
      const lower =
        style !== "moustache" &&
        style !== "clean_shaven" &&
        (style !== "goatee" || ax < 31) &&
        y > (style === "chin_strap" ? 255 : 239) - 0.011 * ax * ax;
      if (upperLip || lower)
        stroke(beard + (style === "stubble" ? "62" : "9e"), 1.1 + random(), x, y, -0.023 * x, upperLip ? 3 : len * random());
    }
  }
  g.restore();
  for (const [i, place] of [
    [0, "neck"],
    [8, "right_arm"],
    [9, "hand"],
    [12, "left_arm"],
    [13, "leg"],
    [14, "leg"],
  ] as const) {
    if (keeper && (place.endsWith("arm") || place === "hand")) continue;
    g.save();
    g.translate(...swatch(i));
    g.beginPath();
    g.rect(-45, -34, 90, 68);
    g.clip();
    marks(place, 56, 48);
    g.restore();
  }
  g.save();
  g.translate(...swatch(1));
  for (let j = 0; j < 750; j++) {
    const x = 84 * random() - 42,
      y = 60 * random() - 30;
    stroke(
      random() < (a.highlights ? 0.13 : 0.015) ? "#ffdc9799" : random() > 0.5 ? "#ffffff1b" : "#0000003d",
      0.9,
      x,
      y,
      Math.sin(x * 0.33) * 2,
      5,
    );
  }
  if (a.hair_accessory?.includes("band") || a.hair_style === "Headband") {
    g.fillStyle = trim;
    g.fillRect(-46, 11, 92, 7);
  }
  g.restore();
}
