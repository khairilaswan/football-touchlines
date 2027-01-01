import type { Look } from ".";
import { dot, ground, line, marks, needle, ring, streets, tile, words, type Pen } from "./ink";

const ivory = "#f3ead8",
  dim = "#8f98ab",
  brass = "#d8b271",
  night = "#0d1424";

/** Behind the wheel: two round dials on midnight blue, as in an old watch, and a few words between them. */
function cluster(c: Pen, w: number, h: number) {
  ground(c, w, h, "#0a1020", "#060a14");
  const y = h * 0.53,
    r = h * 0.43;
  const dial = (x: number, names: string[], unit: string, at: number) => {
    dot(c, x, y, r * 1.02, "#0e1730");
    ring(c, x, y, r * 1.02, 0, 1, brass, h * 0.008);
    marks(c, x, y, r * 0.96, -0.36, 0.36, (names.length - 1) * 5, 5, ivory, "#6c7588", r * 0.17, names, 0.7);
    words(c, unit, x, y + r * 0.5, r * 0.13, dim);
    needle(c, x, y, r * 0.82, -0.36 + 0.72 * at, brass, h * 0.012, ivory);
  };
  dial(w * 0.19, ["0", "40", "80", "120", "160", "200", "240"], "km/h", 0);
  dial(w * 0.81, ["0", "1", "2", "3", "4", "5", "6"], "x1000 rpm", 0.1);
  words(c, "Good evening", w / 2, h * 0.24, h * 0.105, ivory, 400);
  line(c, [[w * 0.42, h * 0.36], [w * 0.58, h * 0.36]], brass, 2);
  words(c, "Range", w * 0.43, h * 0.5, h * 0.066, dim);
  words(c, "760 km", w * 0.43, h * 0.62, h * 0.1, ivory, 500);
  words(c, "Outside", w * 0.57, h * 0.5, h * 0.066, dim);
  words(c, "18 °C", w * 0.57, h * 0.62, h * 0.1, ivory, 500);
  words(c, "P", w / 2, h * 0.85, h * 0.12, brass, 600);
}

/** The long pane in the middle: the map, the music and the warmth, side by side. */
function screen(c: Pen, w: number, h: number) {
  ground(c, w, h, "#0c1428", "#080d1a");
  streets(c, h * 0.06, h * 0.08, w * 0.42, h * 0.84, { land: "#141f38", road: "#2c3a59", water: "#10294a", way: brass }, h * 0.06);
  tile(c, h * 0.11, h * 0.14, w * 0.145, h * 0.27, "#0b1224e0", h * 0.05);
  words(c, "To the ground", h * 0.17, h * 0.22, h * 0.07, dim, 500, "left");
  words(c, "12 min", h * 0.17, h * 0.33, h * 0.105, ivory, 500, "left");
  const x = w * 0.47;
  words(c, "Concert hall", x, h * 0.2, h * 0.07, dim, 500, "left");
  words(c, "Slow movement", x, h * 0.36, h * 0.115, ivory, 500, "left");
  words(c, "String quartet", x, h * 0.5, h * 0.075, dim, 400, "left");
  line(c, [[x, h * 0.66], [x + w * 0.21, h * 0.66]], "#2a3654", h * 0.014);
  line(c, [[x, h * 0.66], [x + w * 0.09, h * 0.66]], brass, h * 0.014);
  dot(c, x + w * 0.09, h * 0.66, h * 0.022, ivory);
  const at = (k: number) => x + w * (0.03 + 0.075 * k);
  line(c, [[at(0) + h * 0.05, h * 0.76], [at(0) - h * 0.02, h * 0.82], [at(0) + h * 0.05, h * 0.88]], ivory, h * 0.014);
  for (const e of [-1, 1]) line(c, [[at(1) + e * h * 0.022, h * 0.76], [at(1) + e * h * 0.022, h * 0.88]], ivory, h * 0.018);
  line(c, [[at(2) - h * 0.05, h * 0.76], [at(2) + h * 0.02, h * 0.82], [at(2) - h * 0.05, h * 0.88]], ivory, h * 0.014);
  tile(c, w * 0.72, h * 0.08, w * 0.265, h * 0.84, night, h * 0.06);
  [["Left", "21.5°"], ["Right", "20.0°"], ["Back", "22.0°"]].forEach(([name, warm], i) => {
    const cx = w * (0.7625 + 0.0905 * i);
    words(c, name, cx, h * 0.24, h * 0.066, dim);
    words(c, warm, cx, h * 0.41, h * 0.105, ivory, 500);
    for (let k = 0; k < 5; k++) line(c, [[cx - h * 0.1 + k * h * 0.05, h * 0.64], [cx - h * 0.1 + k * h * 0.05, h * (0.6 - 0.02 * k)]], k < 2 + i ? brass : "#2a3654", h * 0.018);
  });
  words(c, "Quiet cabin", w * 0.853, h * 0.79, h * 0.07, brass, 600);
}

/** A clock with hands at twenty-four minutes past ten. */
function clock(c: Pen, w: number, h: number) {
  const [x, y, r] = [w / 2, h / 2, w * 0.49];
  c.fillStyle = "#f2ead9";
  c.fillRect(0, 0, w, h);
  ring(c, x, y, r * 0.97, 0, 1, "#1a2440", r * 0.02);
  for (let i = 0; i < 60; i++) {
    const a = (i / 30) * Math.PI,
      long = i % 5 === 0;
    line(c, [[x + Math.sin(a) * r * 0.9, y - Math.cos(a) * r * 0.9], [x + Math.sin(a) * r * (long ? 0.72 : 0.85), y - Math.cos(a) * r * (long ? 0.72 : 0.85)]], "#1a2440", r * (long ? 0.05 : 0.014));
  }
  const hand = (turn: number, long: number, wide: number) => {
    const a = turn * 2 * Math.PI;
    line(c, [[x - Math.sin(a) * r * 0.14, y + Math.cos(a) * r * 0.14], [x + Math.sin(a) * r * long, y - Math.cos(a) * r * long]], "#1a2440", r * wide);
  };
  hand((10 + 24 / 60) / 12, 0.5, 0.085);
  hand(24 / 60, 0.78, 0.055);
  dot(c, x, y, r * 0.08, "#a9823f");
}

/** The small pane in the arm rest at the back. */
function remote(c: Pen, w: number, h: number) {
  ground(c, w, h, "#0d1526", "#080d19");
  words(c, "Back seats", w * 0.06, h * 0.12, h * 0.075, dim, 500, "left");
  words(c, "10:24", w * 0.94, h * 0.12, h * 0.085, ivory, 600, "right");
  const box = (k: number, name: string, value: string, on: boolean) => {
    const x = w * (0.05 + 0.305 * (k % 3)),
      y = h * (0.22 + 0.375 * Math.floor(k / 3));
    tile(c, x, y, w * 0.285, h * 0.34, on ? "#3a2f1c" : "#16213b", h * 0.05);
    words(c, name, x + w * 0.1425, y + h * 0.11, h * 0.07, dim);
    words(c, value, x + w * 0.1425, y + h * 0.225, h * 0.105, on ? brass : ivory, 600);
  };
  box(0, "Warmth", "22.0°", false);
  box(1, "Seat", "Warm", true);
  box(2, "Massage", "Off", false);
  box(3, "Light", "Soft", true);
  box(4, "Blinds", "Open", false);
  box(5, "Music", "Quiet", false);
}

/** The Halden Regent: cream hide, ink blue and walnut. */
export const regent: Look = {
  finishes: {
    tint: { colour: [0.003, 0.004, 0.004], rough: 0.05, clear: 0.42 },
    enamel: { colour: [0.008, 0.014, 0.034], rough: 0.08, coat: 1 },
    rim: { colour: [0.44, 0.445, 0.455], rough: 0.3, metal: 0.4, coat: 0.6 },
    rim_cut: { colour: [0.68, 0.685, 0.695], rough: 0.2, metal: 0.6, coat: 0.5 },
    cream: { colour: [0.56, 0.475, 0.355], rough: 0.5, relief: ["leather", 0.017, 0.5] },
    creamsoft: { colour: [0.58, 0.495, 0.375], rough: 0.56, relief: ["knit", 0.03, 0.55] },
    ink: { colour: [0.0115, 0.0172, 0.034], rough: 0.46, relief: ["leather", 0.017, 0.6] },
    walnut: { colour: [0.17, 0.078, 0.034], rough: 0.35, coat: 0.9, relief: ["veneer", 0.42, 0.95] },
    piping: { colour: [0.02, 0.029, 0.055], rough: 0.5 },
    stitch: { colour: [0.5, 0.42, 0.31], rough: 0.7 },
    cluster: { colour: [0, 0, 0], rough: 0.08, screen: 1.05 },
    crystal: { colour: [0.5, 0.54, 0.58], rough: 0.04, coat: 1 },
    hard: { colour: [0.022, 0.026, 0.037], rough: 0.5, relief: ["leather", 0.026, 0.5] },
    wrap: { colour: [0.0115, 0.0165, 0.031], rough: 0.44, relief: ["leather", 0.016, 0.6] },
    head: { colour: [0.63, 0.575, 0.485], rough: 0.95, relief: ["carpet", 0.045, 0.3] },
    pale: { colour: [0.56, 0.5, 0.41], rough: 0.6, relief: ["leather", 0.026, 0.4] },
    carpet: { colour: [0.05, 0.06, 0.088], rough: 1, relief: ["carpet", 0.07, 1] },
    mat: { colour: [0.06, 0.071, 0.102], rough: 1, relief: ["carpet", 0.05, 1] },
    belt: { colour: [0.3, 0.255, 0.19], rough: 0.5, relief: ["cloth", 0.012, 0.7] },
    speaker: { colour: [0.34, 0.345, 0.355], rough: 0.4, metal: 0.8, relief: ["knit", 0.03, 1] },
    clock: { colour: [0, 0, 0], rough: 0.06 },
    remote: { colour: [0, 0, 0], rough: 0.06, screen: 1.05 },
  },
  pictures: { cluster: [1400, 405, cluster], screen: [1600, 396, screen], clock: [320, 320, clock], remote: [520, 309, remote] },
};
