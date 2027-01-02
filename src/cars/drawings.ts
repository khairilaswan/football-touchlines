import * as T from "three";

type Pen = CanvasRenderingContext2D;
const ink = "#e9f1f4",
  dim = "#7f949d",
  teal = "#4fd1d0";
const font = (size: number, weight = 500) => `${weight} ${size}px "Inter", "Segoe UI", "Helvetica Neue", Arial, sans-serif`;

function text(c: Pen, words: string, x: number, y: number, size: number, colour = ink, weight = 500, align: CanvasTextAlign = "center") {
  c.font = font(size, weight);
  c.fillStyle = colour;
  c.textAlign = align;
  c.textBaseline = "middle";
  c.fillText(words, x, y);
}
function card(c: Pen, x: number, y: number, w: number, h: number, colour: string) {
  c.fillStyle = colour;
  c.beginPath();
  c.roundRect(x, y, w, h, 16);
  c.fill();
}

/** The screen in the middle: the clock, the radio, the way home and the air. */
function middleScreen(c: Pen, w: number, h: number) {
  const ground = c.createLinearGradient(0, 0, w, h);
  ground.addColorStop(0, "#0c1a22");
  ground.addColorStop(1, "#071016");
  c.fillStyle = ground;
  c.fillRect(0, 0, w, h);
  text(c, "10:24", 34, 40, 34, ink, 600, "left");
  text(c, "18°", w - 34, 40, 30, ink, 500, "right");
  // A map that leads nowhere in particular
  card(c, 28, 78, 500, 330, "#12313a");
  c.save();
  c.beginPath();
  c.roundRect(28, 78, 500, 330, 16);
  c.clip();
  c.strokeStyle = "#21505b";
  for (const [width, lines] of [
    [5, [[0, 150, 560, 120], [0, 260, 560, 330], [120, 60, 90, 430], [230, 60, 260, 430], [450, 60, 420, 430], [340, 60, 350, 430]]],
    [13, [[0, 360, 560, 190], [180, 60, 330, 430]]],
  ] as const) {
    c.lineWidth = width;
    for (const [a, b, x, y] of lines) {
      c.beginPath();
      c.moveTo(a, b);
      c.lineTo(x, y);
      c.stroke();
    }
  }
  c.strokeStyle = teal;
  c.lineWidth = 9;
  c.lineJoin = c.lineCap = "round";
  c.beginPath();
  for (const [x, y] of [[150, 420], [136, 318], [272, 276], [240, 196], [436, 140]]) c.lineTo(x, y);
  c.stroke();
  c.fillStyle = ink;
  c.beginPath();
  c.arc(272, 276, 11, 0, 7);
  c.fill();
  c.restore();
  card(c, 548, 78, w - 576, 158, "#15262f");
  text(c, "Radio", 572, 108, 22, dim, 500, "left");
  text(c, "Match of the day", 572, 146, 28, ink, 600, "left");
  text(c, "FM 98.4", 572, 180, 22, dim, 500, "left");
  c.fillStyle = "#2b424c";
  c.fillRect(572, 208, w - 624, 5);
  c.fillStyle = teal;
  c.fillRect(572, 208, (w - 624) * 0.6, 5);
  card(c, 548, 250, w - 576, 158, "#15262f");
  text(c, "To the ground", 572, 282, 22, dim, 500, "left");
  text(c, "12 min", 572, 326, 40, ink, 600, "left");
  text(c, "6.4 km", 572, 370, 22, dim, 500, "left");
  const names = ["Home", "Map", "Radio", "Phone", "Car"];
  names.forEach((name, i) => text(c, name, (w * (i + 0.5)) / names.length, h - 46, 24, i ? dim : teal, 600));
  c.fillStyle = teal;
  c.fillRect((w * 0.5) / names.length - 32, h - 14, 64, 5);
}

/** Behind the wheel: two dials and what the car has to say between them. */
function dials(c: Pen, w: number, h: number) {
  c.fillStyle = "#04080a";
  c.fillRect(0, 0, w, h);
  const dial = (x: number, marks: string[], unit: string, at: number, red = 2) => {
    const r = h * 0.43,
      y = h * 0.52,
      from = Math.PI * 0.75,
      sweep = Math.PI * 1.5,
      fine = (marks.length - 1) * 5;
    c.strokeStyle = "#1b3138";
    c.lineWidth = 7;
    c.beginPath();
    c.arc(x, y, r, from, from + sweep);
    c.stroke();
    for (let i = 0; i <= fine; i++) {
      const a = from + (sweep * i) / fine,
        long = i % 5 === 0,
        [cos, sin] = [Math.cos(a), Math.sin(a)];
      c.strokeStyle = i / fine >= red ? "#e2564a" : long ? ink : "#64777e";
      c.lineWidth = long ? 4.5 : 2;
      c.beginPath();
      c.moveTo(x + cos * r * 0.97, y + sin * r * 0.97);
      c.lineTo(x + cos * r * (long ? 0.85 : 0.91), y + sin * r * (long ? 0.85 : 0.91));
      c.stroke();
      if (long) text(c, marks[i / 5], x + cos * r * 0.7, y + sin * r * 0.7, h * 0.066, ink, 600);
    }
    text(c, unit, x, y + r * 0.5, h * 0.05, dim);
    const a = from + sweep * at;
    c.strokeStyle = teal;
    c.lineWidth = 7;
    c.lineCap = "round";
    c.beginPath();
    c.moveTo(x - Math.cos(a) * r * 0.1, y - Math.sin(a) * r * 0.1);
    c.lineTo(x + Math.cos(a) * r * 0.84, y + Math.sin(a) * r * 0.84);
    c.stroke();
    c.lineCap = "butt";
    c.fillStyle = "#17262c";
    c.beginPath();
    c.arc(x, y, r * 0.13, 0, 7);
    c.fill();
  };
  dial(w * 0.215, ["0", "1", "2", "3", "4", "5", "6", "7"], "x1000 rpm", 0.115, 0.86);
  dial(w * 0.785, ["0", "30", "60", "90", "120", "150", "180", "210"], "km/h", 0);
  text(c, "10:24", w / 2, h * 0.17, h * 0.085, ink, 600);
  text(c, "18 °C", w / 2, h * 0.27, h * 0.055, dim);
  card(c, w * 0.415, h * 0.36, w * 0.17, h * 0.27, "#0d1c22");
  text(c, "Range", w / 2, h * 0.42, h * 0.05, dim);
  text(c, "540 km", w / 2, h * 0.51, h * 0.09, ink, 600);
  text(c, "61 240 km", w / 2, h * 0.72, h * 0.055, dim);
  const fuel = 0.72;
  for (let i = 0; i < 10; i++) {
    c.fillStyle = i / 10 < fuel ? teal : "#1b3138";
    c.fillRect(w * 0.425 + i * w * 0.0152, h * 0.82, w * 0.011, h * 0.035);
  }
  text(c, "E", w * 0.413, h * 0.837, h * 0.045, dim);
  text(c, "F", w * 0.587, h * 0.837, h * 0.045, dim);
}

/** Six gears and reverse. */
function gears(c: Pen, w: number, h: number) {
  c.fillStyle = "#0b0d0e";
  c.fillRect(0, 0, w, h);
  c.strokeStyle = ink;
  c.lineWidth = w * 0.022;
  c.lineCap = "round";
  const xs = [0.3, 0.45, 0.6, 0.75].map((x) => x * w);
  c.beginPath();
  c.moveTo(xs[0], h / 2);
  c.lineTo(xs[3], h / 2);
  for (const [i, x] of xs.entries()) {
    c.moveTo(x, h * (i < 3 ? 0.34 : 0.5));
    c.lineTo(x, h * 0.66);
  }
  c.stroke();
  ["1", "3", "5"].forEach((n, i) => text(c, n, xs[i], h * 0.24, h * 0.13, ink, 700));
  ["2", "4", "6", "R"].forEach((n, i) => text(c, n, xs[i], h * 0.77, h * 0.13, ink, 700));
}

/** A dealer's plate. It has no number, as nobody owns the car yet. */
function plate(name: string) {
  return (c: Pen, w: number, h: number) => {
    c.fillStyle = "#eef0ee";
    c.fillRect(0, 0, w, h);
    c.strokeStyle = "#1c2529";
    c.lineWidth = h * 0.035;
    c.beginPath();
    c.roundRect(h * 0.06, h * 0.06, w - h * 0.12, h * 0.88, h * 0.1);
    c.stroke();
    c.letterSpacing = `${Math.round(h * 0.05)}px`;
    // A long name gets smaller letters
    c.font = font(h * 0.5, 700);
    const size = h * 0.5 * Math.min(1, (w * 0.88) / c.measureText(name.toUpperCase()).width);
    text(c, name.toUpperCase(), w / 2 + h * 0.025, h * 0.54, size, "#1c2529", 700);
    c.letterSpacing = "0px";
  };
}

/** Something that is drawn: how many dots wide and high, and how. */
export type Picture = readonly [number, number, (c: CanvasRenderingContext2D, w: number, h: number) => void];

const dart: Record<string, Picture> = { screen: [1024, 560, middleScreen], cluster: [1280, 496, dials], knob: [256, 256, gears] };

/** Everything that is drawn and not modelled, by the name of its surface. A car can bring its own screens. */
export function drawings(name: string, own = dart): Record<string, T.Texture> {
  const made: Record<string, T.Texture> = {};
  for (const [key, [w, h, draw]] of Object.entries({ ...own, plate: [1024, 216, plate(name)] as Picture })) {
    const canvas = document.createElement("canvas");
    [canvas.width, canvas.height] = [w, h];
    draw(canvas.getContext("2d")!, w, h);
    const texture = new T.CanvasTexture(canvas);
    texture.colorSpace = T.SRGBColorSpace;
    texture.anisotropy = 8;
    made[key] = texture;
  }
  return made;
}
