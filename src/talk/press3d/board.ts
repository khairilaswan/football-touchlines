import * as T from "three";
import { ink, readable, stamp, wordmark, type Mark, type TeamBrand } from "../../screens/career/live/three/brand";
import { texture } from "../../screens/career/live/three/surfaces";
import { BADGES } from "./cloth";
import type { Person } from "./person";

// Everything with words or logos on it: the board behind the manager, the
// front of the table, name cards, labels, and the chest of a club top.

export interface Club {
  name: string;
  primary: string;
  secondary: string;
  brand?: TeamBrand;
}

const light = (colour: string) => {
  const { r, g, b } = new T.Color(colour);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
const mixed = (a: string, b: string, share: number) => "#" + new T.Color(a).lerp(new T.Color(b), share).getHexString();
/** White and very light clubs stand before their second colour, so that a board never outshines a face. */
export function ground({ primary, secondary }: Pick<Club, "primary" | "secondary">) {
  const main = light(primary) > 0.55 ? (light(secondary) > 0.55 ? "#1c2530" : secondary) : primary;
  return light(main) > 0.3 ? mixed(main, "#101418", 0.3) : main;
}

/** Everybody who pays for a place on it, the most important one first. */
function sponsors({ brand }: Club): Mark[] {
  const all = [brand?.shirt, brand?.maker, brand?.partner, brand?.sleeve, brand?.training, brand?.naming];
  return all.filter((mark, i): mark is Mark => !!mark && all.findIndex((m) => m?.name === mark.name) === i);
}

function logo(g: CanvasRenderingContext2D, mark: Mark, x: number, y: number, width: number, height: number, back: string) {
  if (mark.picture) return stamp(g, mark.picture, x, y, width, height, [back]);
  wordmark(g, mark.name, x, y, width * 0.96, height * 0.62, readable(mark.colours.find((c) => Math.abs(light(c) - light(back)) > 0.3), back));
}

/** The crest, or the name of a club that has none. */
function crest(g: CanvasRenderingContext2D, club: Club, x: number, y: number, size: number, back: string) {
  if (club.brand?.crest) stamp(g, club.brand.crest, x, y, size, size, [back]);
  else wordmark(g, club.name, x, y, size * 1.5, size * 0.7, ink(back));
}

/** The board behind the top table: crests and sponsors in turn, each row shifted, so that two of them show beside every head. */
export function backdrop(club: Club, width: number, height: number, pixels: number) {
  const back = ground(club),
    marks = sponsors(club),
    k = pixels / width;
  return texture(Math.round(pixels), Math.round(height * k), (g) => {
    g.fillStyle = back;
    g.fillRect(0, 0, width * k, height * k);
    // Panels in two shades of the same colour
    g.fillStyle = mixed(back, "#ffffff", 0.016);
    const columns = 7,
      cell = (width * k) / columns,
      rows = Math.round((height * k) / (cell * 0.56)),
      tall = (height * k) / rows;
    for (let row = 0; row < rows; row++) for (let i = row % 2; i < columns; i += 2) g.fillRect(i * cell, row * tall, cell, tall);
    let next = 0;
    for (let row = 0; row < rows; row++)
      for (let i = 0; i < columns; i++) {
        const [x, y] = [(i + 0.5) * cell, (row + 0.5) * tall],
          own = mixed(back, "#ffffff", (i + row) % 2 ? 0 : 0.016);
        if ((i + row) % 2 || !marks.length) crest(g, club, x, y, tall * 0.72, own);
        else logo(g, marks[next++ % marks.length], x, y, cell * 0.76, tall * 0.56, own);
      }
  });
}

/** The front of the table: the crest in the middle, and who pays for the shirt on both sides. */
export function tableFront(club: Club, width: number, height: number, pixels: number) {
  const back = mixed(ground(club), "#0b0e12", 0.35),
    [mark] = sponsors(club),
    k = pixels / width;
  return texture(Math.round(pixels), Math.round(height * k), (g) => {
    g.fillStyle = back;
    g.fillRect(0, 0, width * k, height * k);
    const y = height * k * 0.5;
    crest(g, club, (width * k) / 2, y, height * k * 0.62, back);
    for (const e of [-1, 1]) {
      const x = (width / 2 + e * width * 0.3) * k;
      if (mark) logo(g, mark, x, y, width * k * 0.24, height * k * 0.36, back);
      else wordmark(g, club.name, x, y, width * k * 0.26, height * k * 0.3, ink(back));
    }
  });
}

/** What stands in front of somebody at the table. */
export const nameCard = (name: string, role: string, club: Club) =>
  texture(512, 176, (g) => {
    g.fillStyle = "#f4f4f0";
    g.fillRect(0, 0, 512, 176);
    g.fillStyle = ground(club);
    g.fillRect(0, 144, 512, 32);
    if (club.brand?.crest) stamp(g, club.brand.crest, 62, 74, 92, 104, ["#f4f4f0"]);
    const [left, wide] = club.brand?.crest ? [124, 372] : [28, 456];
    g.textAlign = "left";
    g.textBaseline = "middle";
    g.fillStyle = "#15181c";
    g.font = "700 58px sans-serif";
    g.fillText(name, left, 62, wide);
    g.fillStyle = "#5a6068";
    g.font = "500 30px sans-serif";
    g.fillText(role, left, 112, wide);
  });

/** The screen on the back wall. */
export const welcome = (club: Club, occasion: string) =>
  texture(1024, 582, (g) => {
    const back = ground(club);
    g.fillStyle = back;
    g.fillRect(0, 0, 1024, 582);
    g.fillStyle = mixed(back, "#05070a", 0.5);
    g.fillRect(0, 440, 1024, 142);
    crest(g, club, 512, 215, 270, back);
    g.textAlign = "center";
    g.textBaseline = "middle";
    g.fillStyle = ink(mixed(back, "#05070a", 0.5));
    g.font = "700 54px sans-serif";
    g.fillText(club.name, 512, 490, 940);
    g.font = "500 32px sans-serif";
    g.fillText(occasion, 512, 543, 940);
  });

/** Round a bottle, once. */
export function bottleLabel({ brand, ...club }: Club) {
  const mark = brand?.partner ?? brand?.sleeve ?? brand?.shirt,
    back = mark?.picture ? "#f6f6f2" : (mark?.colours[0] ?? ground(club));
  return texture(512, 160, (g) => {
    g.fillStyle = back;
    g.fillRect(0, 0, 512, 160);
    for (const x of [128, 384])
      if (mark) logo(g, mark, x, 80, 200, 110, back);
      else crest(g, { ...club, brand }, x, 80, 110, back);
  });
}

/** Crest and maker on the chest of a club top, see `BADGES`. */
/** What the club gives to everybody who works for it. `chest` is the picture of `badges`. */
export const tracksuit = (club: Club, chest: T.Texture): Pick<Person, "top" | "trousers" | "shoes" | "socks"> => ({
  top: { kind: "zip", weave: "jersey", colour: ground(club), second: club.secondary, badges: chest },
  trousers: { weave: "chino", colour: "#1f2328" },
  shoes: ["#1d1f22", "#1d1f22", "#e8e8e3"],
  socks: "#1a1c1f",
});

export function badges(club: Club, back: string) {
  const k = 512 / BADGES.width,
    map = texture(512, Math.round(BADGES.height * k), (g) => {
      const y = (BADGES.height * k) / 2,
        { maker } = club.brand ?? {};
      crest(g, club, 512 * 0.87, y, 0.062 * k, back);
      if (maker?.picture) stamp(g, maker.picture, 512 * 0.14, y, 0.046 * k, 0.034 * k, [back]);
      else if (maker) wordmark(g, maker.name, 512 * 0.14, y, 0.016 * k, 0.02 * k, readable(maker.colours[0], back));
    });
  map.generateMipmaps = true;
  return map;
}
