// What the pictures on the screens are drawn with.

export type Pen = CanvasRenderingContext2D;

const face = '"Inter", "Segoe UI", "Helvetica Neue", Arial, sans-serif';

/** One line of words. */
export function words(c: Pen, text: string, x: number, y: number, size: number, colour: string, weight = 500, align: CanvasTextAlign = "center", gap = 0) {
  c.font = `${weight} ${size}px ${face}`;
  c.letterSpacing = `${gap}px`;
  c.fillStyle = colour;
  c.textAlign = align;
  c.textBaseline = "middle";
  c.fillText(text, x, y);
  c.letterSpacing = "0px";
}

/** The ground of a screen, from one corner to the other. */
export function ground(c: Pen, w: number, h: number, from: string, to: string) {
  const g = c.createLinearGradient(0, 0, w, h);
  g.addColorStop(0, from);
  g.addColorStop(1, to);
  c.fillStyle = g;
  c.fillRect(0, 0, w, h);
}

export function tile(c: Pen, x: number, y: number, w: number, h: number, colour: string, r = 18) {
  c.fillStyle = colour;
  c.beginPath();
  c.roundRect(x, y, w, h, r);
  c.fill();
}

/** A line through points. */
export function line(c: Pen, points: readonly (readonly [number, number])[], colour: string, width: number, close = false) {
  c.strokeStyle = colour;
  c.lineWidth = width;
  c.lineJoin = c.lineCap = "round";
  c.beginPath();
  for (const [x, y] of points) c.lineTo(x, y);
  if (close) c.closePath();
  c.stroke();
}

/** Part of a ring. Angles are in turns, clockwise from the top. */
export function ring(c: Pen, x: number, y: number, r: number, from: number, to: number, colour: string, width: number, cap: CanvasLineCap = "butt") {
  c.strokeStyle = colour;
  c.lineWidth = width;
  c.lineCap = cap;
  c.beginPath();
  c.arc(x, y, r, (from - 0.25) * 2 * Math.PI, (to - 0.25) * 2 * Math.PI);
  c.stroke();
}

export function dot(c: Pen, x: number, y: number, r: number, colour: string) {
  c.fillStyle = colour;
  c.beginPath();
  c.arc(x, y, r, 0, 7);
  c.fill();
}

/** Marks around a dial: `every` says which ones are long and carry a number. */
export function marks(c: Pen, x: number, y: number, r: number, from: number, to: number, count: number, every: number, long: string, short: string, size: number, names: readonly string[], inner = 0.72, face_ = 500) {
  for (let i = 0; i <= count; i++) {
    const a = (from + ((to - from) * i) / count - 0.25) * 2 * Math.PI,
      main = i % every === 0,
      [cos, sin] = [Math.cos(a), Math.sin(a)];
    line(c, [[x + cos * r, y + sin * r], [x + cos * r * (main ? 0.88 : 0.94), y + sin * r * (main ? 0.88 : 0.94)]], main ? long : short, main ? r * 0.018 : r * 0.009);
    if (main && names[i / every]) words(c, names[i / every], x + cos * r * inner, y + sin * r * inner, size, long, face_);
  }
}

/** A thin needle with its hub. */
export function needle(c: Pen, x: number, y: number, r: number, at: number, colour: string, width: number, hub: string, tail = 0.16) {
  const a = (at - 0.25) * 2 * Math.PI,
    [cos, sin] = [Math.cos(a), Math.sin(a)];
  line(c, [[x - cos * r * tail, y - sin * r * tail], [x + cos * r, y + sin * r]], colour, width);
  dot(c, x, y, r * 0.09, hub);
}

/** Streets that lead nowhere in particular, inside a box. */
export function streets(c: Pen, x: number, y: number, w: number, h: number, colours: { land: string; road: string; water: string; way: string }, r = 18) {
  c.save();
  c.beginPath();
  c.roundRect(x, y, w, h, r);
  c.clip();
  c.fillStyle = colours.land;
  c.fillRect(x, y, w, h);
  const at = (u: number, v: number): [number, number] => [x + u * w, y + v * h];
  c.strokeStyle = colours.water;
  c.lineWidth = h * 0.13;
  c.lineCap = "round";
  c.beginPath();
  c.moveTo(...at(-0.05, 0.86));
  c.bezierCurveTo(...at(0.25, 0.6), ...at(0.4, 1.02), ...at(0.62, 0.8));
  c.bezierCurveTo(...at(0.78, 0.66), ...at(0.86, 0.9), ...at(1.05, 0.7));
  c.stroke();
  for (const [width, lines] of [
    [0.012, [[0, 0.2, 1, 0.1], [0, 0.45, 1, 0.52], [0.18, 0, 0.12, 1], [0.38, 0, 0.45, 1], [0.66, 0, 0.6, 1], [0.86, 0, 0.9, 1], [0, 0.66, 0.5, 0.58]]],
    [0.03, [[0, 0.34, 1, 0.28], [0.52, 0, 0.3, 1]]],
  ] as const)
    for (const [a, b, d, e] of lines) line(c, [at(a, b), at(d, e)], colours.road, h * width);
  line(c, [at(0.335, 1), at(0.455, 0.312), at(0.735, 0.296), at(0.775, 0.12)], colours.way, h * 0.034);
  dot(c, ...at(0.4, 0.63), h * 0.05, "#ffffff");
  dot(c, ...at(0.4, 0.63), h * 0.034, colours.way);
  c.restore();
}
