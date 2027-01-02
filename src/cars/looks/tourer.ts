import type { Look } from ".";
import { dot, ground, line, ring, streets, tile, words, type Pen } from "./ink";

const oat = "#efe6d4",
  dim = "#93a0a4",
  amber = "#f0b45c",
  slate = "#1d292e";

/** The wide screen: the time on the left, the way, the radio and the load. */
function screen(c: Pen, w: number, h: number) {
  ground(c, w, h, "#131c20", "#0b1114");
  words(c, "10:24", 84, 74, 46, oat, 600);
  words(c, "18 °C", 84, 120, 26, dim);
  ["Way", "Radio", "Phone", "Car"].forEach((name, i) => {
    const y = 206 + i * 78;
    if (!i) tile(c, 20, y - 31, 128, 62, slate, 14);
    words(c, name, 84, y, 26, i ? dim : amber, 600);
  });
  streets(c, 172, 26, 566, h - 52, { land: "#22343a", road: "#3a545c", water: "#1a4756", way: amber });
  tile(c, 192, 46, 262, 96, "#10191de6", 14);
  line(c, [[238, 116], [238, 84], [266, 84]], oat, 8);
  line(c, [[256, 70], [270, 84], [256, 98]], oat, 8);
  words(c, "400 m", 296, 80, 34, oat, 600, "left");
  words(c, "Mill Lane", 296, 116, 22, dim, 500, "left");
  const x = 762,
    wide = w - x - 26;
  tile(c, x, 26, wide, 214, slate);
  words(c, "On air", x + 24, 62, 22, dim, 500, "left");
  words(c, "Evening football", x + 24, 104, 30, oat, 600, "left");
  words(c, "Second half", x + 24, 142, 22, dim, 500, "left");
  for (let i = 0; i < 26; i++) {
    const tall = 8 + 26 * Math.abs(Math.sin(i * 1.7) * Math.cos(i * 0.6));
    tile(c, x + 24 + i * ((wide - 48) / 26), 200 - tall / 2, 5, tall, i < 17 ? amber : "#3c4d53", 2);
  }
  tile(c, x, 262, wide, h - 288, slate);
  words(c, "Load bay", x + 24, 298, 22, dim, 500, "left");
  words(c, "Closed", x + 24, 340, 30, oat, 600, "left");
  words(c, "Tyres good", x + 24, 378, 22, dim, 500, "left");
  // The car from above
  const [cx, cy] = [x + wide - 62, 262 + (h - 288) / 2];
  c.strokeStyle = oat;
  c.lineWidth = 4;
  c.beginPath();
  c.roundRect(cx - 27, cy - 66, 54, 132, 20);
  c.stroke();
  line(c, [[cx - 18, cy - 24], [cx + 18, cy - 24]], oat, 4);
  line(c, [[cx - 18, cy + 50], [cx + 18, cy + 50]], oat, 4);
  for (const [a, b] of [[-1, -1], [1, -1], [-1, 1], [1, 1]]) dot(c, cx + a * 31, cy + b * 42, 7, "#7fc08a");
}

/** Behind the wheel: one broad arc for the engine and a large number in it. */
function cluster(c: Pen, w: number, h: number) {
  ground(c, w, h, "#0c1215", "#070b0d");
  const x = w / 2,
    y = h * 0.66,
    r = h * 0.52;

  ring(c, x, y, r, -0.3, 0.3, "#223137", h * 0.045);
  ring(c, x, y, r, -0.3, -0.225, amber, h * 0.045);
  ring(c, x, y, r, 0.235, 0.3, "#7c3a34", h * 0.045);
  for (let i = 0; i <= 6; i++) {
    const a = (-0.3 + i * 0.1 - 0.25) * 2 * Math.PI;
    words(c, String(i), x + Math.cos(a) * r * 1.15, y + Math.sin(a) * r * 1.15, h * 0.062, dim, 600);
  }
  words(c, "0", x, y - h * 0.04, h * 0.36, oat, 600);
  words(c, "km/h", x, y + h * 0.19, h * 0.07, dim);
  words(c, "P", x, h * 0.93, h * 0.085, amber, 700);
  const card = (at: number, name: string, value: string, note: string) => {
    words(c, name, at, h * 0.3, h * 0.066, dim);
    words(c, value, at, h * 0.44, h * 0.14, oat, 600);
    words(c, note, at, h * 0.57, h * 0.062, dim);
  };
  card(w * 0.145, "Range", "820 km", "Diesel");
  card(w * 0.855, "Trip", "0.0 km", "4.9 l/100 km");
  for (let i = 0; i < 12; i++) {
    tile(c, w * 0.07 + i * w * 0.0128, h * 0.72, w * 0.0092, h * 0.05, i < 10 ? oat : "#2a3a40", 2);
    tile(c, w * 0.78 + i * w * 0.0128, h * 0.72, w * 0.0092, h * 0.05, i < 5 ? "#8fb7c4" : "#2a3a40", 2);
  }
}

/** Between the two drums. */
function climate(c: Pen, w: number, h: number) {
  c.fillStyle = "#080c0e";
  c.fillRect(0, 0, w, h);
  words(c, "21.0°", w * 0.17, h / 2, h * 0.42, oat, 600);
  words(c, "21.0°", w * 0.83, h / 2, h * 0.42, oat, 600);
  words(c, "Auto", w / 2, h * 0.36, h * 0.24, amber, 600);
  for (let i = 0; i < 7; i++) tile(c, w / 2 - 52 + i * 15.5, h * 0.6, 11, h * 0.14, i < 3 ? oat : "#2c3a3f", 3);
}

/** The Calder Tourer: oatmeal wool, slate hide and pale ash wood. */
export const tourer: Look = {
  finishes: {
    tint: { colour: [0.003, 0.004, 0.004], rough: 0.05, clear: 0.4 },
    wool: { colour: [0.46, 0.42, 0.355], rough: 0.95, relief: ["knit", 0.046, 1] },
    hide: { colour: [0.052, 0.066, 0.075], rough: 0.5, relief: ["leather", 0.019, 0.75] },
    shellhide: { colour: [0.046, 0.058, 0.066], rough: 0.55, relief: ["leather", 0.026, 0.6] },
    ash: { colour: [0.5, 0.36, 0.225], rough: 0.42, coat: 0.25, relief: ["veneer", 0.3, 1] },
    stitch: { colour: [0.5, 0.45, 0.37], rough: 0.7 },
    head: { colour: [0.6, 0.585, 0.55], rough: 0.95, relief: ["carpet", 0.05, 0.35] },
    pale: { colour: [0.53, 0.515, 0.48], rough: 0.6, relief: ["leather", 0.03, 0.4] },
    belt: { colour: [0.052, 0.058, 0.063], rough: 0.5, relief: ["cloth", 0.012, 0.8] },
    carpet: { colour: [0.105, 0.102, 0.097], rough: 1, relief: ["carpet", 0.075, 1] },
    climate: { colour: [0, 0, 0], rough: 0.08, screen: 1.05 },
  },
  pictures: { screen: [1100, 512, screen], cluster: [1400, 490, cluster], climate: [376, 120, climate] },
};
