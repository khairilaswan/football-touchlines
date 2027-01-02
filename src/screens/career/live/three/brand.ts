import * as T from "three";
import { CHARGE_KEYS, CHARGES, DIVISIONS, SHAPES } from "../../../../components/crestShapes";
import { pick, rng, shade } from "../../../../components/art";
import { BUSY, isNew, kitCut, lettering, type KitCut } from "../../../../components/kitDesign";
import type { Outfit } from "./athleteSurface";
import { texture } from "./surfaces";

// The crest, the kit maker and the sponsors, painted on shirts and boards.
// `brandArt.ts` fetches the pictures. Whatever has no picture is written in
// the company's own colours, so nothing on a shirt is ever a placeholder.

export type Picture = CanvasImageSource & { width: number; height: number };
/** A company, or a club, on a shirt or a board. */
export interface Mark {
  name: string;
  /** Main colour first. */
  colours: string[];
  picture?: Picture;
  /** A club keeps its own colours behind its crest. A company's logo may ask for white. */
  club?: boolean;
}
export interface TeamBrand extends Partial<Record<"maker" | "shirt" | "sleeve" | "training" | "naming" | "partner", Mark>> {
  crest?: Picture;
}
type G = CanvasRenderingContext2D;

const channels = (hex: string) => {
  const n = new T.Color(hex).getHex();
  return [n >> 16, (n >> 8) & 255, n & 255];
};
const lightness = ([r, g, b]: number[]) => (0.299 * r + 0.587 * g + 0.114 * b) / 255;
/** White or near-black, whichever reads better on `backdrop`. */
export const ink = (backdrop: string) => (lightness(channels(backdrop)) > 0.55 ? "#111824" : "#faf9f2");
/** `colour` if it reads on `backdrop`, else white or near-black. */
export const readable = (colour: string | undefined, backdrop: string) =>
  colour && Math.abs(lightness(channels(colour)) - lightness(channels(backdrop))) > 0.3 ? colour : ink(backdrop);

/** How much of a picture melts into one of the colours behind it, 0 to 1, and how light the picture is. */
export function blend(picture: Picture, backdrops: string[]) {
  const side = 24;
  const c = document.createElement("canvas");
  c.width = c.height = side;
  const g = c.getContext("2d", { willReadFrequently: true })!;
  g.drawImage(picture, 0, 0, side, side);
  const { data } = g.getImageData(0, 0, side, side);
  const behind = backdrops.map(channels);
  let solid = 0,
    lost = 0,
    light = 0;
  for (let i = 0; i < data.length; i += 4) {
    if (data[i + 3] < 128) continue;
    const p = [data[i], data[i + 1], data[i + 2]];
    solid++;
    light += lightness(p);
    if (behind.some((b) => Math.hypot(b[0] - p[0], b[1] - p[1], b[2] - p[2]) < 84)) lost++;
  }
  return { lost: solid ? lost / solid : 0, light: solid ? light / solid : 0.5 };
}

/** A picture fitted into a box. One that would melt into the cloth gets a thin outline, as on a real shirt. */
export function stamp(g: G, picture: Picture, x: number, y: number, width: number, height: number, backdrops: string[]) {
  const { lost, light } = blend(picture, backdrops);
  const rim = lost > 0.4 ? Math.max(1, height * 0.045) : 0;
  const scale = Math.min((width - 2 * rim) / picture.width, (height - 2 * rim) / picture.height);
  const w = picture.width * scale,
    h = picture.height * scale;
  if (rim) {
    const c = document.createElement("canvas");
    c.width = Math.max(1, Math.ceil(w));
    c.height = Math.max(1, Math.ceil(h));
    const s = c.getContext("2d")!;
    s.drawImage(picture, 0, 0, c.width, c.height);
    s.globalCompositeOperation = "source-in";
    s.fillStyle = light > 0.55 ? "#111824" : "#ffffff";
    s.fillRect(0, 0, c.width, c.height);
    for (let i = 0; i < 16; i++) {
      const a = (i * Math.PI) / 8;
      g.drawImage(c, x - w / 2 + rim * Math.cos(a), y - h / 2 + rim * Math.sin(a), w, h);
    }
  }
  g.drawImage(picture, x - w / 2, y - h / 2, w, h);
}

/** A name on one line, or on two when that makes it larger. */
export function lines(name: string) {
  const words = name.trim().toUpperCase().split(/\s+/);
  if (words.length < 2 || words.join(" ").length < 12) return [words.join(" ")];
  let best = [words.join(" ")],
    longest = Infinity;
  for (let i = 1; i < words.length; i++) {
    const split = [words.slice(0, i).join(" "), words.slice(i).join(" ")];
    const length = Math.max(split[0].length, split[1].length);
    if (length < longest) [best, longest] = [split, length];
  }
  return best;
}

// A company keeps its lettering wherever it appears.
const faces = ["900 # sans-serif", "italic 900 # sans-serif", "700 # Georgia, serif"];
const letters = (name: string, size: number) =>
  faces[[...name].reduce((sum, c) => sum + c.charCodeAt(0), 0) % faces.length].replace("#", size.toFixed(1) + "px");

/** A company's name as its logo. `edge` is a colour to outline it with. */
export function wordmark(g: G, name: string, x: number, y: number, width: number, height: number, colour: string, edge?: string) {
  const rows = lines(name);
  let size = height / (rows.length * 0.94);
  g.font = letters(name, size);
  const widest = Math.max(...rows.map((row) => g.measureText(row).width));
  size *= Math.min(1, (width - (edge ? size * 0.16 : 0)) / widest);
  g.font = letters(name, size);
  g.textAlign = "center";
  g.textBaseline = "middle";
  g.lineJoin = "round";
  rows.forEach((row, i) => {
    const at = y + (i - (rows.length - 1) / 2) * size * 0.94 + size * 0.04;
    if (edge) {
      g.strokeStyle = edge;
      g.lineWidth = size * 0.16;
      g.strokeText(row, x, at);
    }
    g.fillStyle = colour;
    g.fillText(row, x, at);
  });
}

// ------------------------------------------------------------------ shirts

/** The chest in metres of bind space: its width around the middle, and its lower edge and height above the pelvis. */
export const CHEST = { width: 0.32, bottom: 0.11, height: 0.32 };
/** The badge on the wearer's left sleeve. */
export const SLEEVE = { width: 0.08, height: 0.06, y: 0.405, z: 0.018 };
/** One picture holds both, with the badge below the chest. */
export const FRONT = { width: CHEST.width, height: CHEST.height + SLEEVE.height };

const SIZES = { small: 0.68, regular: 1, large: 1.16 };
/** Where the crest, the maker and the sponsor go, in metres from the pelvis. */
export function places(cut: Pick<KitCut, "crestPlace" | "sponsorPlace" | "sponsorSize">) {
  const centred = cut.crestPlace === "centre";
  const size = SIZES[cut.sponsorSize];
  // Up to the crest and no further: a large one is as tall as there is room.
  const y = cut.sponsorPlace === "low" ? 0.168 : cut.sponsorPlace === "high" ? (centred ? 0.268 : 0.284) : 0.258;
  const room = cut.sponsorPlace === "high" || (centred && cut.sponsorPlace === "middle") ? 2 * ((centred ? 0.312 : 0.326) - y) : 0.14;
  return {
    crest: { x: centred ? 0 : 0.085, y: centred ? 0.353 : 0.365 },
    maker: { x: -0.085, y: 0.365 },
    sponsor: { x: 0, y, width: Math.min(0.3, 0.26 * size), height: Math.min(room, 0.1 * size) },
  };
}

/** The colours of the cloth at a height of the chest, across a width around x. */
export function clothAt(cut: KitCut, shirt: string, x: number, y: number, width: number): string[] {
  const one = cut.patternColour;
  const both = one === shirt ? [shirt] : [shirt, one];
  const [left, right] = [Math.abs(x) - width / 2, Math.abs(x) + width / 2];
  switch (cut.pattern) {
    case "plain":
      return [shirt];
    case "chest_band":
      return Math.abs(y - 0.258) < 0.05 ? [one] : Math.abs(y - 0.258) > 0.08 ? [shirt] : both;
    case "yoke":
      return y > 0.322 ? [one] : y < 0.3 ? [shirt] : both;
    case "centre_stripe":
      return right <= 0.08 ? [one] : left >= 0.07 ? [shirt] : both;
    case "fade":
      return y > 0.33 ? [shirt] : y < 0.1 ? [one] : both;
    default:
      return both;
  }
}

/** The front of a shirt: crest, kit maker and sponsor, placed as the image studio places them on its kits. */
export function paintFront(g: G, side: number, brand: TeamBrand | undefined, outfit: Outfit, training = false) {
  const m = side / FRONT.width,
    tall = FRONT.height * m;
  const at = (x: number, y: number): [number, number] => [(x + CHEST.width / 2) * m, (CHEST.bottom + CHEST.height - y) * m];
  g.clearRect(0, 0, side, tall);
  const cut = kitCut(outfit.shirt, outfit.trim, outfit.pattern, outfit.details);
  const { crest, maker, sponsor } = places(cut);
  // Stripes and hoops break for a plain panel behind the lettering.
  const panel = BUSY.includes(cut.pattern);
  const put = (mark: Mark | undefined, x: number, y: number, width: number, height: number, tint?: string) => {
    if (!mark) return;
    const [px, py] = at(x, y);
    const picture = mark.picture && tint ? tinted(mark.picture, tint) : mark.picture;
    const cloth = clothAt(cut, outfit.shirt, x, y, width);
    if (panel) {
      const fit = picture ? Math.min(width / picture.width, height / picture.height) : 0;
      const [w, h] = picture ? [picture.width * fit, picture.height * fit] : [width, height];
      g.fillStyle = outfit.shirt;
      g.beginPath();
      g.roundRect(px - (w / 2 + 0.006) * m, py - (h / 2 + 0.005) * m, (w + 0.012) * m, (h + 0.01) * m, 0.006 * m);
      g.fill();
    }
    const back = panel ? outfit.shirt : cloth[0];
    if (picture) stamp(g, picture, px, py, width * m, height * m, panel ? [outfit.shirt] : cloth);
    // On the pattern's own colour the trim would vanish, and the shirt's colour is the club's other one.
    else {
      // On two colours at once the detail colour is lost on one of them, unless it is neither.
      const mixed = cloth.length > 1 && !panel && isNew(cut.pattern) ? lettering(cloth, outfit.trim) : undefined;
      const colour = tint ?? mixed?.colour ?? readable(back === outfit.shirt ? outfit.trim : outfit.shirt, back);
      const edge = mixed ? (tint ? undefined : mixed.edge) : cloth.length > 1 && !panel ? outfit.shirt : undefined;
      wordmark(g, mark.name, px, py, width * m, height * m, colour, edge);
    }
  };
  // The wearer's left is the viewer's right.
  const behind = clothAt(cut, outfit.shirt, crest.x, crest.y, 0.066);
  if (brand?.crest) stamp(g, brand.crest, ...at(crest.x, crest.y), 0.066 * m, 0.078 * m, behind);
  else if (outfit.crest !== null) seedCrest(g, ...at(crest.x, crest.y), 0.065 * m, outfit);
  put(brand?.maker, maker.x, maker.y, 0.07, brand?.maker?.picture ? 0.05 : 0.026);
  const chest = training ? brand?.training : brand?.shirt;
  put(chest, sponsor.x, sponsor.y, sponsor.width, sponsor.height * (chest?.picture ? 1 : 0.82), cut.sponsorColour);
  const sleeve = training ? undefined : brand?.sleeve;
  if (!sleeve) return;
  const [w, h] = [SLEEVE.width * m, SLEEVE.height * m];
  const patterned = !cut.sleeves && ["hoops", "checks", "diamonds", "diagonals", "zigzag"].includes(cut.pattern);
  const arm = cut.sleeves ?? (cut.pattern === "yoke" ? cut.patternColour : outfit.shirt);
  if (sleeve.picture) stamp(g, sleeve.picture, w / 2, tall - h / 2, w * 0.86, h * 0.9, [arm]);
  else wordmark(g, sleeve.name, w / 2, tall - h / 2, w * 0.9, h * 0.5, readable(arm === outfit.shirt ? outfit.trim : undefined, arm), patterned ? arm : undefined);
}

/** A logo in one colour. */
function tinted(picture: Picture, colour: string): Picture {
  const c = document.createElement("canvas");
  c.width = picture.width;
  c.height = picture.height;
  const g = c.getContext("2d")!;
  g.drawImage(picture, 0, 0);
  g.globalCompositeOperation = "source-in";
  g.fillStyle = colour;
  g.fillRect(0, 0, c.width, c.height);
  return c;
}

/** One picture for the front of a shirt, to be painted as often as the shirt changes. */
export function shirtFront(width: number) {
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = Math.round((width * FRONT.height) / FRONT.width);
  const map = new T.CanvasTexture(canvas);
  map.colorSpace = T.SRGBColorSpace;
  map.anisotropy = 4;
  return {
    map,
    paint(brand: TeamBrand | undefined, outfit: Outfit, training = false) {
      paintFront(canvas.getContext("2d")!, width, brand, outfit, training);
      map.needsUpdate = true;
    },
  };
}

/** The shirt fronts of a match. Everybody in the same kit shares one picture. */
export function shirtFronts(brands: [TeamBrand, TeamBrand] | undefined, detail: number) {
  const made = new Map<string, T.CanvasTexture>();
  return {
    of(team: number, outfit: Outfit, training = false) {
      const key = [team, outfit.shirt, outfit.trim, outfit.pattern, training, JSON.stringify(outfit.details ?? {})].join();
      let map = made.get(key);
      if (!map) {
        const front = shirtFront((detail > 1 ? 1024 : detail > 0 ? 512 : 256) / (training && detail > 0 ? 2 : 1));
        front.paint(brands?.[team], outfit, training);
        map = front.map;
        made.set(key, map);
      }
      return map;
    },
    dispose() {
      made.forEach((map) => map.dispose());
      made.clear();
    },
  };
}
export type ShirtFronts = ReturnType<typeof shirtFronts>;

/** The club's drawn crest in the kit's colours, for sheets without a brand. */
function seedCrest(g: G, x: number, y: number, width: number, outfit: Outfit) {
  const r = rng(outfit.crest!);
  const shapeIndex = Math.floor(r() * SHAPES.length);
  const division = pick(r, DIVISIONS);
  const charge = pick(r, CHARGE_KEYS);
  const a = outfit.shirt,
    b = outfit.trim.toLowerCase() === a.toLowerCase() ? shade(a, -0.4) : outfit.trim;
  g.save();
  g.translate(x - width / 2, y - (width * 1.2) / 2);
  g.scale(width / 100, width / 100);
  const shield = new Path2D(SHAPES[shapeIndex]);
  g.fillStyle = b;
  g.fill(shield);
  g.save();
  g.clip(shield);
  g.fillStyle = a;
  if (division === "pale") g.fillRect(50, 0, 50, 120);
  else if (division === "fess") g.fillRect(0, 60, 100, 60);
  else if (division === "quarterly") {
    g.fillRect(50, 0, 50, 60);
    g.fillRect(0, 60, 50, 60);
  } else if (division === "stripes") for (let i = 0; i < 5; i++) g.fillRect(10 + i * 20, 0, 10, 120);
  else g.fillRect(12, 12, 76, 96);
  g.restore();
  g.fillStyle = shade(b, 0.2);
  g.fill(new Path2D(CHARGES[charge]));
  g.lineWidth = 5;
  g.strokeStyle = shade(b, -0.5);
  g.stroke(shield);
  g.restore();
}

// ------------------------------------------------------------------ boards

type Club = { name: string; kit_primary: string; kit_secondary: string };
/** Who is on the boards round the pitch: the home club and its sponsors, or
 * both clubs' sponsors on neutral ground. Empty when there are too few, and
 * then the caller draws its own. */
export function perimeter(teams: [Club, Club], brands: [TeamBrand, TeamBrand] | undefined, neutral = false): Mark[] {
  if (!brands) return [];
  const clubs = teams.map(
    (team, i): Mark => ({ name: team.name, colours: [team.kit_primary, team.kit_secondary], picture: brands[i].crest, club: true }),
  );
  const [home, away] = brands;
  const sponsors = (
    neutral
      ? [home.shirt, away.shirt, home.maker, away.maker, home.partner, away.partner]
      : [home.shirt, home.maker, home.naming, home.partner, home.sleeve, home.training]
  ).filter((mark, i, all): mark is Mark => !!mark && all.findIndex((other) => other?.name === mark.name) === i);
  if (sponsors.length < 2) return [];
  const [first, ...rest] = sponsors;
  return [first, clubs[0], ...rest, ...(neutral ? [clubs[1]] : [])];
}

/** One advertiser across a board, twice, so that every camera sees a whole one. */
export function paintAdvert(g: G, width: number, height: number, mark: Mark, led: boolean, copies = 2) {
  const { picture } = mark;
  // A wide logo spells the name itself.
  const name = picture && !mark.club && picture.width > picture.height * 1.8 ? "" : mark.name.toUpperCase();
  // Studio logos are drawn for white paper. One that would melt into the brand colour gets white.
  const main = mark.colours[0] ?? "#1b2638";
  const back = picture && !mark.club && blend(picture, [main]).lost > 0.3 ? "#ffffff" : main;
  const colour = readable(mark.colours.find((c) => c !== back), back);
  g.fillStyle = back;
  g.fillRect(0, 0, width, height);
  const cell = width / copies,
    logo = picture ? Math.min(cell * (name ? 0.3 : 0.9), (height * 0.84 * picture.width) / picture.height) : 0,
    gap = logo && name ? height * 0.2 : 0;
  g.font = letters(mark.name, height * 0.6);
  const text = Math.min(g.measureText(name).width, cell * 0.9 - logo - gap);
  for (let i = 0; i < copies; i++) {
    const left = (i + 0.5) * cell - (logo + gap + text) / 2;
    if (picture) stamp(g, picture, left + logo / 2, height / 2, logo, height * 0.84, [back]);
    if (!name) continue;
    g.font = letters(mark.name, height * 0.6);
    g.textAlign = "left";
    g.textBaseline = "middle";
    g.fillStyle = colour;
    g.fillText(name, left + logo + gap, height * 0.54, text + 1);
  }
  if (!led) return;
  g.fillStyle = "#14142740";
  for (let y = 0; y < height; y += 4) g.fillRect(0, y, width, 1);
}
export const advert = (mark: Mark, led: boolean) => texture(1280, 96, (g) => paintAdvert(g, 1280, 96, mark, led));
