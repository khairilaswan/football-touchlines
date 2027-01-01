import type { Look } from ".";
import { ground, line, marks, needle, ring, streets, tile, words, type Pen } from "./ink";

const bone = "#f4efe6",
  dim = "#8b8782",
  copper = "#e08a4f",
  red = "#e0402c";

function glass(c: Pen, w: number, h: number) {
  c.fillStyle = "#07080a";
  c.fillRect(0, 0, w, h);
}

/** The big dial in the middle counts the engine's turns. The speed stands in it as a number. */
function rev(c: Pen, w: number, h: number) {
  glass(c, w, h);
  const [x, y, r] = [w / 2, h / 2, w * 0.49];
  ring(c, x, y, r * 0.9, 0.245, 0.36, red, r * 0.05);
  marks(c, x, y, r * 0.96, -0.36, 0.36, 40, 5, bone, "#77736d", r * 0.19, ["0", "1", "2", "3", "4", "5", "6", "7", "8"], 0.71, 600);
  words(c, "0", x, y + r * 0.47, r * 0.27, bone, 600);
  words(c, "km/h", x, y + r * 0.69, r * 0.105, dim);
  words(c, "x1000 rpm", x, y - r * 0.31, r * 0.085, dim);
  needle(c, x, y, r * 0.84, -0.36 + 0.11, copper, r * 0.03, "#17181b");
  ring(c, x, y, r * 0.09, 0, 1, copper, r * 0.014);
}

/** On the left: how far, the gear and the way the car is set up. */
function trip(c: Pen, w: number, h: number) {
  glass(c, w, h);
  const [x, y, r] = [w / 2, h / 2, w * 0.49];
  ring(c, x, y, r * 0.88, -0.36, 0.36, "#26272a", r * 0.07);
  ring(c, x, y, r * 0.88, -0.36, -0.1, copper, r * 0.07);
  words(c, "P", x, y - r * 0.1, r * 0.72, bone, 600);
  words(c, "Tour", x, y + r * 0.46, r * 0.2, copper, 600);
}

/** On the right: petrol and water. */
function tank(c: Pen, w: number, h: number) {
  glass(c, w, h);
  const [x, y, r] = [w / 2, h / 2, w * 0.49];
  marks(c, x, y, r * 0.94, -0.3, -0.04, 4, 2, bone, dim, r * 0.18, ["E", "", "F"], 0.68, 600);
  marks(c, x, y, r * 0.94, 0.3, 0.04, 4, 2, bone, dim, r * 0.18, ["C", "", "H"], 0.68, 600);
  needle(c, x, y, r * 0.8, -0.075, copper, r * 0.035, "#17181b", 0.05);
  needle(c, x, y, r * 0.8, 0.175, copper, r * 0.035, "#17181b", 0.05);
  words(c, "610 km", x, y + r * 0.52, r * 0.21, bone, 600);
}

/** The pane in the middle: the road ahead, and how the car should feel. */
function screen(c: Pen, w: number, h: number) {
  ground(c, w, h, "#111214", "#08090a");
  streets(c, h * 0.04, h * 0.04, w * 0.56, h * 0.92, { land: "#1b1b1d", road: "#37352f", water: "#16242c", way: copper }, h * 0.05);
  tile(c, h * 0.08, h * 0.08, w * 0.235, h * 0.24, "#0b0c0ee6", h * 0.04);
  words(c, "Coast road", h * 0.125, h * 0.145, h * 0.062, dim, 500, "left");
  words(c, "48 km", h * 0.125, h * 0.245, h * 0.098, bone, 600, "left");
  const x = w * 0.605;
  words(c, "Drive", x, h * 0.11, h * 0.066, dim, 500, "left");
  words(c, "10:24", w * 0.97, h * 0.11, h * 0.076, bone, 600, "right");
  [["Tour", "Soft and quiet"], ["Sport", "Sharp and loud"], ["Rain", "Gentle"]].forEach(([name, text], i) => {
    const y = h * (0.19 + 0.178 * i);
    tile(c, x, y, w * 0.365, h * 0.16, i ? "#1a1b1e" : "#4a2a17", h * 0.035);
    words(c, name, x + h * 0.045, y + h * 0.08, h * 0.072, bone, 600, "left");
    words(c, text, x + w * 0.35, y + h * 0.08, h * 0.054, i ? dim : "#f0c3a2", 500, "right");
  });
  line(c, [[x, h * 0.775], [w * 0.97, h * 0.775]], "#2b2b2e", 2);
  words(c, "Night drive", x, h * 0.845, h * 0.07, bone, 600, "left");
  words(c, "Piano trio", x, h * 0.925, h * 0.055, dim, 500, "left");
  for (const e of [-1, 1]) line(c, [[w * 0.945 + e * h * 0.016, h * 0.845], [w * 0.945 + e * h * 0.016, h * 0.925]], copper, h * 0.016);
}

/** The Vantello GT: black hide, cognac and bare metal. */
export const gt: Look = {
  finishes: {
    tint: { colour: [0.003, 0.004, 0.004], rough: 0.05, clear: 0.5 },
    copper: { colour: [0.72, 0.3, 0.13], rough: 0.28, metal: 1 },
    rim: { colour: [0.035, 0.036, 0.039], rough: 0.3, metal: 0.6, coat: 0.8 },
    rim_cut: { colour: [0.72, 0.72, 0.73], rough: 0.27, metal: 0.95, coat: 0.5 },
    cognac: { colour: [0.33, 0.125, 0.042], rough: 0.46, relief: ["leather", 0.017, 0.6] },
    night: { colour: [0.02, 0.0205, 0.0225], rough: 0.46, relief: ["leather", 0.018, 0.65] },
    brushed: { colour: [0.56, 0.56, 0.57], rough: 0.24, metal: 1, coat: 0.55, relief: ["brushed", 0.16, 0.3] },
    stitch: { colour: [0.62, 0.27, 0.11], rough: 0.65 },
    ink_sign: { colour: [0.03, 0.03, 0.032], rough: 0.4 },
    wrap: { colour: [0.018, 0.0185, 0.02], rough: 0.46, relief: ["leather", 0.016, 0.7] },
    head: { colour: [0.05, 0.05, 0.054], rough: 0.95, relief: ["carpet", 0.045, 0.4] },
    pale: { colour: [0.045, 0.045, 0.049], rough: 0.9, relief: ["carpet", 0.045, 0.4] },
    carpet: { colour: [0.034, 0.034, 0.036], rough: 1, relief: ["carpet", 0.07, 1] },
    mat: { colour: [0.045, 0.045, 0.048], rough: 1, relief: ["carpet", 0.05, 1] },
    belt: { colour: [0.2, 0.075, 0.028], rough: 0.5, relief: ["cloth", 0.012, 0.8] },
    speaker: { colour: [0.3, 0.3, 0.31], rough: 0.4, metal: 0.9, relief: ["knit", 0.03, 1] },
    rev: { colour: [0, 0, 0], rough: 0.08, screen: 0.95 },
    trip: { colour: [0, 0, 0], rough: 0.08, screen: 0.95 },
    tank: { colour: [0, 0, 0], rough: 0.08, screen: 0.95 },
  },
  pictures: { rev: [640, 640, rev], trip: [420, 420, trip], tank: [420, 420, tank], screen: [1180, 596, screen] },
};
