import { randomStream, texture } from "../../screens/career/live/three/surfaces";
import type { Look } from "./look";
import { luckOf, type Town } from "./plan";

// Everything in the restaurant that is painted: the street behind the windows,
// the pictures on the walls, the board with the food, and the fire.

type Pen = CanvasRenderingContext2D;
const css = (colour: number) => "#" + colour.toString(16).padStart(6, "0");

/** Mixes a colour with the blue of the night. */
function dusk(colour: number, night: boolean, k = 1) {
  const [r, g, b] = [colour >> 16, (colour >> 8) & 255, colour & 255],
    [u, v, w] = night ? [r * 0.16 + 9, g * 0.17 + 13, b * 0.24 + 26] : [r, g, b];
  return `rgb(${Math.min(255, u * k)},${Math.min(255, v * k)},${Math.min(255, w * k)})`;
}

/** Metres across and up that the picture of the street shows. */
export const STREET = { wide: 36, tall: 13.5 };

/** The houses on the other side of the street. */
export function street(town: Town, seed: number, night: boolean) {
  const W = 2048,
    H = 768,
    m = W / STREET.wide,
    luck = luckOf(seed, 3),
    pick = <V>(list: readonly V[]) => list[Math.floor(luck() * list.length) % list.length];
  return texture(W, H, (g) => {
    const sky = g.createLinearGradient(0, 0, 0, H * 0.7);
    const [high, low] = night ? ["#0d1730", "#2b3550"] : town === "british" ? ["#a9bccb", "#d9dfe0"] : ["#5f9bd6", "#cfe2ec"];
    sky.addColorStop(0, high);
    sky.addColorStop(1, low);
    g.fillStyle = sky;
    g.fillRect(0, 0, W, H);
    const box = (x: number, y: number, w: number, h: number, colour: string) => {
      // From the ground up, in metres
      g.fillStyle = colour;
      g.fillRect(x * m, H - (y + h) * m, w * m, h * m);
    };
    const lit = () => night && luck() < 0.5;
    const pane = (x: number, y: number, w: number, h: number) => {
      const on = lit();
      box(x, y, w, h, on ? pick(["#ffcf86", "#f6b766", "#ffdca6"]) : night ? "#131b2b" : pick(["#5c6c78", "#6d7e89", "#4f5d68"]));
      if (on) return;
      g.fillStyle = night ? "rgba(90,110,150,.16)" : "rgba(235,243,248,.34)";
      g.beginPath();
      g.moveTo(x * m, H - (y + h) * m);
      g.lineTo((x + w * 0.7) * m, H - (y + h) * m);
      g.lineTo(x * m, H - (y + h * 0.25) * m);
      g.fill();
    };
    let x = -luck() * 4;
    while (x < STREET.wide) {
      if (town === "british") {
        const w = 5.2 + luck() * 1.8,
          tall = 9 + luck() * 2.4,
          brick = luck() < 0.7,
          wall = brick ? pick([0x9b5f48, 0xa26a52, 0x8a5644, 0xb08064]) : pick([0xe2dccb, 0xd8cdb4, 0xcfc4ae]),
          trim = dusk(0xe9e5d8, night);
        box(x, 0, w, tall, dusk(wall, night));
        if (brick) {
          g.fillStyle = night ? "rgba(0,0,0,.12)" : "rgba(60,25,15,.13)";
          for (let y = 0; y < tall; y += 0.15) g.fillRect(x * m, H - y * m, w * m, 1);
        }
        // Slates with a chimney
        box(x - 0.1, tall, w + 0.2, 0.28, trim);
        box(x, tall + 0.28, w, 1.3, dusk(pick([0x565d66, 0x4c525a, 0x6b5348]), night));
        box(x + w - 1.3, tall + 0.9, 0.9, 1.7, dusk(0x8a5644, night));
        for (const k of [0.25, 0.62]) box(x + w - 1.3 + k, tall + 2.6, 0.22, 0.4, dusk(0xb5724f, night));
        const n = w > 6.1 ? 3 : 2;
        for (const [y, h] of [[4.1, 1.75], [6.75, 1.45]])
          for (let i = 0; i < n; i++) {
            const c = x + ((i + 0.5) * w) / n;
            if (y + h > tall - 0.3) continue;
            box(c - 0.62, y - 0.14, 1.24, h + 0.34, trim);
            pane(c - 0.48, y, 0.96, h);
            box(c - 0.48, y + h / 2 - 0.04, 0.96, 0.08, trim);
            box(c - 0.03, y, 0.06, h, trim);
          }
        // A shop, or the front room of a house
        const paint = dusk(pick([0x22402f, 0x1e3350, 0x7a1f22, 0x2a2d30, 0x3f6470, 0xc9a24a]), night, 1.1);
        if (luck() < 0.68) {
          box(x + 0.25, 0, w - 0.5, 3.35, paint);
          box(x + 0.15, 2.75, w - 0.3, 0.62, dusk(pick([0x22402f, 0x1e3350, 0x5a1a1c, 0x24282c]), night, 1.2));
          g.fillStyle = night ? "#e9c98d" : "#eadfbd";
          g.font = `600 ${0.36 * m}px serif`;
          g.textAlign = "center";
          g.fillText(pick(["BUTCHER", "BOOKS", "FLOWERS", "TAILOR", "HARDWARE", "BAKERY", "OPTICIAN", "TEA ROOM"]), (x + w / 2) * m, H - 2.94 * m);
          const door = luck() < 0.5 ? x + 0.5 : x + w - 1.5;
          box(door, 0, 1, 2.45, dusk(0x2b2622, night));
          pane(door + 0.15, 0.9, 0.7, 1.4);
          const from = door < x + 1 ? x + 1.75 : x + 0.5;
          const glow = g.createLinearGradient(0, H - 2.5 * m, 0, H - 0.7 * m);
          for (const [k, c] of (night ? ["#ffdf9f", "#e59c4a"] : ["#55636c", "#8b9aa2"]).entries()) glow.addColorStop(k, c);
          g.fillStyle = glow;
          g.fillRect(from * m, H - 2.5 * m, (w - 2.25) * m, 1.85 * m);
          for (let k = 0; k < 7; k++) box(from + 0.15 + k * ((w - 2.6) / 7), 0.66, 0.24, 0.2 + luck() * 0.55, dusk(pick([0xa8532f, 0xd7b35c, 0x4f6f4a, 0x8a2f3a, 0xd8d2c2]), false, night ? 0.55 : 0.8));
          for (let k = 1; k < 3; k++) box(from + (k * (w - 2.25)) / 3, 0.66, 0.06, 1.85, paint);
        } else {
          box(x + w - 1.6, 0, 1.15, 2.7, trim);
          box(x + w - 1.5, 0.15, 0.95, 2.05, paint);
          pane(x + w - 1.45, 2.28, 0.85, 0.34);
          box(x + 0.55, 0.85, 2.15, 1.9, trim);
          for (const k of [0, 1]) pane(x + 0.7 + k * 0.97, 1, 0.86, 1.6);
        }
        x += w;
      } else {
        const w = 4.6 + luck() * 2.6,
          tall = 7.6 + luck() * 3.4,
          wall = pick([0xe9d3a7, 0xe3b98c, 0xf0e7d6, 0xd9a07a, 0xe8c9a0, 0xe2a76a, 0xf2eee4]),
          shut = pick([0x3f6f5a, 0x2c5f83, 0x6a3b24, 0x5f7f86]);
        box(x, 0, w, tall, dusk(wall, night));
        // Old plaster
        g.fillStyle = night ? "rgba(0,0,0,.08)" : "rgba(150,95,50,.07)";
        for (let k = 0; k < 9; k++) {
          g.beginPath();
          g.ellipse((x + luck() * w) * m, H - luck() * tall * m, (0.3 + luck()) * m, (0.2 + luck() * 0.8) * m, 0, 0, 7);
          g.fill();
        }
        box(x, 0, w, 0.7, dusk(0xb79a78, night));
        box(x - 0.15, tall, w + 0.3, 0.16, dusk(0xb8683f, night));
        for (let k = 0; k < w / 0.24; k++) box(x + k * 0.24, tall + 0.14, 0.17, 0.1, dusk(pick([0xb0623f, 0xa65a3a, 0xbd7148]), night));
        const n = w > 6 ? 3 : 2;
        for (const y of [3.75, 6.55])
          for (let i = 0; i < n; i++) {
            const c = x + ((i + 0.5) * w) / n;
            if (y + 2 > tall) continue;
            box(c - 0.52, y - 0.05, 1.04, 1.98, dusk(0xefe6d2, night));
            pane(c - 0.42, y, 0.84, 1.83);
            const closed = luck() < 0.22;
            for (const e of [-1, 1]) {
              const at = closed ? c + (e < 0 ? -0.42 : 0) : c + (e < 0 ? -0.96 : 0.52);
              box(at, y, closed ? 0.42 : 0.44, 1.83, dusk(shut, night));
              g.fillStyle = "rgba(0,0,0,.16)";
              for (let v = y + 0.1; v < y + 1.8; v += 0.13) g.fillRect((at + 0.05) * m, H - v * m, 0.33 * m, 2);
            }
            if (y < 5 && luck() < 0.6) {
              box(c - 0.75, y - 0.14, 1.5, 0.1, dusk(0x8d867a, night));
              for (let k = 0; k <= 12; k++) box(c - 0.72 + k * 0.12, y - 0.05, 0.025, 0.85, dusk(0x24262a, night));
              box(c - 0.74, y + 0.8, 1.48, 0.05, dusk(0x24262a, night));
              for (let k = 0; k < 5; k++) box(c - 0.62 + k * 0.28, y + 0.05 + luck() * 0.2, 0.2, 0.24, dusk(pick([0xc8435a, 0x4f7a3a, 0x5d8a45, 0xd86a3a]), night));
            }
          }
        if (luck() < 0.55) {
          // An awning over a shop
          const [a, b] = [x + 0.5, w - 1],
            stripe = pick([0x2f6a97, 0xa33b2d, 0x3c7a58, 0xc98f2f]);
          box(a, 0, b, 2.75, night ? "#e7a552" : "#4d4a44");
          for (let k = 0; k < 8; k++) box(a + 0.1 + (k * (b - 0.2)) / 8, 0.45, 0.3, 0.3 + luck() * 0.4, dusk(pick([0xc8532f, 0xd9b04c, 0x6f9a45, 0xb0343a]), false, night ? 0.6 : 0.85));
          for (let k = 0; k * 0.34 < b; k++) box(a + k * 0.34, 2.35, Math.min(0.34, b - k * 0.34), 0.62, dusk(k % 2 ? 0xf2ede0 : stripe, night, 1.2));
        } else {
          const door = x + w * (0.2 + 0.4 * luck());
          g.fillStyle = dusk(0xefe6d2, night);
          g.beginPath();
          g.ellipse((door + 0.75) * m, H - 2.1 * m, 0.9 * m, 0.8 * m, 0, 0, 7);
          g.fill();
          box(door - 0.15, 0, 1.8, 2.1, dusk(0xefe6d2, night));
          g.fillStyle = dusk(shut, night, 0.9);
          g.beginPath();
          g.ellipse((door + 0.75) * m, H - 2.1 * m, 0.7 * m, 0.6 * m, 0, 0, 7);
          g.fill();
          box(door + 0.05, 0, 1.4, 2.1, dusk(shut, night, 0.9));
          box(door + 0.74, 0, 0.03, 2.5, "rgba(0,0,0,.4)");
          const plant = dusk(pick([0x4f7a3a, 0x5d8a45]), night);
          g.fillStyle = plant;
          for (let k = 0; k < 16; k++) {
            g.beginPath();
            g.arc((door + 2 + luck() * 0.7) * m, H - (0.5 + luck() * 0.9) * m, 0.14 * m, 0, 7);
            g.fill();
          }
          box(door + 2, 0, 0.6, 0.5, dusk(0xa9623e, night));
        }
        x += w + (luck() < 0.12 ? 1.6 : 0);
      }
    }
    if (night) {
      // What the street lamps light
      for (let i = 0; i < 4; i++) {
        const [cx, cy] = [W * (0.13 + i * 0.25), H - 3.6 * m],
          pool = g.createRadialGradient(cx, cy, 4, cx, cy, 4.2 * m);
        pool.addColorStop(0, "rgba(255,196,110,.42)");
        pool.addColorStop(1, "rgba(255,170,80,0)");
        g.fillStyle = pool;
        g.fillRect(0, 0, W, H);
        box(cx / m - 0.04, 0, 0.08, 3.5, "#10141c");
        box(cx / m - 0.16, 3.45, 0.32, 0.42, "#ffe2a8");
      }
    }
  });
}

/** The courtyard behind the glass doors. */
export function courtyard(look: Look, night: boolean) {
  const W = 2048,
    H = 768,
    m = W / STREET.wide,
    luck = luckOf(look.seed, 4);
  return texture(W, H, (g) => {
    const sky = g.createLinearGradient(0, 0, 0, H);
    sky.addColorStop(0, night ? "#0e1832" : "#5b98d6");
    sky.addColorStop(1, night ? "#2b3550" : "#d3e6ef");
    g.fillStyle = sky;
    g.fillRect(0, 0, W, H);
    const top = 4.6;
    g.fillStyle = dusk(0xf0e4c8, night, night ? 1.5 : 1);
    g.fillRect(0, H - top * m, W, top * m);
    for (let k = 0; k < W / 10; k++) {
      g.fillStyle = dusk([0xb0623f, 0xa65a3a, 0xbd7148][k % 3], night);
      g.fillRect(k * 11, H - (top + 0.16) * m, 9, 0.2 * m);
    }
    // A door and windows with shutters
    for (let x = 1.5; x < STREET.wide; x += 4.4) {
      g.fillStyle = dusk(look.accent, night, 1.1);
      g.fillRect(x * m, H - 2.9 * m, 1.5 * m, 1.5 * m);
      g.fillStyle = night ? "#f6b866" : "#5d6f7a";
      g.fillRect((x + 0.38) * m, H - 2.85 * m, 0.74 * m, 1.4 * m);
    }
    // Bougainvillea hangs over the wall, and pots stand before it.
    for (let i = 0; i < 2600; i++) {
      const u = luck() * STREET.wide,
        deep = 1.3 + 0.9 * Math.sin(u * 0.9) + 0.6 * Math.sin(u * 2.3);
      if (deep < 0.5) continue;
      const y = top + 0.3 - luck() * deep * 1.15;
      g.fillStyle = dusk(luck() < 0.52 ? [0xc43d7c, 0xd0559a, 0xa92f68][i % 3] : [0x4f7a3a, 0x3f6a30, 0x6a9148][i % 3], night, night ? 1.3 : 1);
      g.beginPath();
      g.arc(u * m, H - y * m, (0.06 + luck() * 0.07) * m, 0, 7);
      g.fill();
    }
    for (let x = 0.4; x < STREET.wide; x += 2.2) {
      const r = 0.28 + luck() * 0.14;
      g.fillStyle = dusk(0xb06a45, night, night ? 1.3 : 1);
      g.fillRect((x - r) * m, H - 0.55 * m, 2 * r * m, 0.55 * m);
      for (let i = 0; i < 34; i++) {
        g.fillStyle = dusk([0x4f7a3a, 0x5d8a45, 0x3d6a2a][i % 3], night, night ? 1.3 : 1);
        g.beginPath();
        g.ellipse((x + (luck() - 0.5) * 1.1) * m, H - (0.5 + luck() * 1.1) * m, 0.07 * m, 0.16 * m, luck() * 3, 0, 7);
        g.fill();
      }
    }
    if (night)
      for (let x = 3.7; x < STREET.wide; x += 4.4) {
        const glow = g.createRadialGradient(x * m, H - 2.5 * m, 3, x * m, H - 2.5 * m, 2.4 * m);
        glow.addColorStop(0, "rgba(255,206,130,.75)");
        glow.addColorStop(1, "rgba(255,180,90,0)");
        g.fillStyle = glow;
        g.fillRect(0, H - 5 * m, W, 5 * m);
      }
  });
}

/** Eight pictures on one sheet, four by two. */
export const PRINTS = 8;
export function prints({ town, seed, ink, accent }: Look) {
  const S = 512,
    luck = luckOf(seed, 5);
  const paper = (g: Pen, x: number, y: number, colour: string) => {
    g.fillStyle = colour;
    g.fillRect(x, y, S, S);
  };
  const tone = () => ink[Math.floor(luck() * ink.length)];
  /** Hills, a shore or a town, in flat layers like an old travel poster. */
  const land = (g: Pen, sea: boolean) => {
    const sky = g.createLinearGradient(0, 0, 0, S);
    sky.addColorStop(0, sea ? "#7fb2cf" : "#c9cfc4");
    sky.addColorStop(1, "#f0e2bf");
    g.fillStyle = sky;
    g.fillRect(0, 0, S, S);
    g.fillStyle = "#f3e3ae";
    g.beginPath();
    g.arc(130 + luck() * 250, 120 + luck() * 60, 34, 0, 7);
    g.fill();
    for (let k = 0; k < 4; k++) {
      const base = 230 + k * 62,
        a = luck() * 7;
      g.fillStyle = sea && k > 1 ? ["#2c6f9a", "#235a80"][k - 2] : ["#9aa68f", "#7d8d72", "#5f7558", "#45593f"][k];
      g.beginPath();
      g.moveTo(0, S);
      for (let x = 0; x <= S; x += 16) g.lineTo(x, base + (sea && k > 1 ? 0 : 34 * Math.sin(x * 0.011 + a) + 14 * Math.sin(x * 0.031 + a * 2)));
      g.lineTo(S, S);
      g.fill();
    }
    if (sea)
      for (let k = 0; k < 3; k++) {
        const [x, y, s] = [90 + k * 140 + luck() * 60, 372 + luck() * 60, 0.7 + luck() * 0.7];
        g.fillStyle = tone();
        g.beginPath();
        g.moveTo(x - 34 * s, y);
        g.quadraticCurveTo(x, y + 22 * s, x + 34 * s, y);
        g.fill();
        g.fillStyle = "#f5efe0";
        g.beginPath();
        g.moveTo(x - 2, y - 4);
        g.lineTo(x - 2, y - 84 * s);
        g.lineTo(x + 30 * s, y - 8);
        g.fill();
      }
    else
      for (let k = 0; k < 9; k++) {
        const x = 30 + luck() * 450,
          y = 400 + luck() * 70;
        g.fillStyle = "#37482f";
        g.beginPath();
        g.ellipse(x, y - 24, 12, 30, 0, 0, 7);
        g.fill();
      }
  };
  /** A plant with its leaves, as in an old book. */
  const plant = (g: Pen) => {
    const stem = (x: number, y: number, a: number, long: number, depth: number) => {
      const [u, v] = [x + Math.cos(a) * long, y + Math.sin(a) * long];
      g.strokeStyle = "#5d6b3a";
      g.lineWidth = 1.5 + depth;
      g.beginPath();
      g.moveTo(x, y);
      g.quadraticCurveTo((x + u) / 2 + 12 * (luck() - 0.5), (y + v) / 2, u, v);
      g.stroke();
      for (const e of [-1, 1]) {
        g.fillStyle = ["#6b7f45", "#55703f", "#7f8f58"][Math.floor(luck() * 3)];
        g.beginPath();
        g.ellipse(x + (u - x) * 0.6 + Math.cos(a + e) * 24, y + (v - y) * 0.6 + Math.sin(a + e) * 24, 25, 9, a + e, 0, 7);
        g.fill();
      }
      if (depth) for (const e of [-0.5, 0.05, 0.55]) stem(u, v, a + e * (0.7 + luck() * 0.5), long * 0.68, depth - 1);
      else {
        g.fillStyle = tone();
        g.beginPath();
        g.arc(u, v, 11 + luck() * 7, 0, 7);
        g.fill();
      }
    };
    stem(256, 456, -Math.PI / 2, 118, 2);
  };
  /** Fruit, a jug and a bottle on a table. */
  const still = (g: Pen) => {
    g.fillStyle = "#6a4a33";
    g.fillRect(0, 340, S, 172);
    g.fillStyle = tone();
    g.beginPath();
    g.ellipse(180, 300, 62, 84, 0, 0, 7);
    g.fill();
    g.fillRect(150, 190, 60, 60);
    g.fillStyle = "#2f4b38";
    g.fillRect(330, 190, 62, 190);
    g.fillRect(349, 120, 24, 80);
    for (let k = 0; k < 7; k++) {
      g.fillStyle = ["#d9912f", "#c5503a", "#93a84a", "#e0b04a"][k % 4];
      g.beginPath();
      g.arc(110 + k * 46, 384 + 14 * (k % 2), 30, 0, 7);
      g.fill();
      g.fillStyle = "rgba(255,255,255,.22)";
      g.beginPath();
      g.arc(102 + k * 46, 374 + 14 * (k % 2), 9, 0, 7);
      g.fill();
    }
  };
  /** The streets of the town from above. */
  const map = (g: Pen) => {
    g.strokeStyle = "#8a7350";
    for (let k = 0; k < 26; k++) {
      g.lineWidth = k % 5 ? 2 : 6;
      const a = luck() * 3.2,
        [x, y] = [luck() * S, luck() * S];
      g.beginPath();
      g.moveTo(x - Math.cos(a) * 500, y - Math.sin(a) * 500);
      g.lineTo(x + Math.cos(a) * 500, y + Math.sin(a) * 500);
      g.stroke();
    }
    g.strokeStyle = "#6f93a3";
    g.lineWidth = 34;
    g.beginPath();
    g.moveTo(-20, 340);
    g.bezierCurveTo(160, 220, 300, 460, 540, 250);
    g.stroke();
  };
  /** Patterned tiles, four by four. */
  const tiles = (g: Pen) => {
    const n = 4,
      c = S / n,
      [a, b] = [css(accent), tone()];
    for (let i = 0; i < n; i++)
      for (let j = 0; j < n; j++) {
        const [x, y] = [(i + 0.5) * c, (j + 0.5) * c];
        g.fillStyle = "#f2ecdc";
        g.fillRect(i * c + 1, j * c + 1, c - 2, c - 2);
        g.fillStyle = a;
        for (let k = 0; k < 4; k++) {
          g.beginPath();
          g.ellipse(x + Math.cos((k * Math.PI) / 2) * 30, y + Math.sin((k * Math.PI) / 2) * 30, 24, 10, (k * Math.PI) / 2, 0, 7);
          g.fill();
        }
        g.fillStyle = b;
        for (const [u, v] of [[-1, -1], [1, -1], [-1, 1], [1, 1]]) {
          g.beginPath();
          g.arc(x + (u * c) / 2, y + (v * c) / 2, 24, 0, 7);
          g.fill();
        }
        g.beginPath();
        g.arc(x, y, 10, 0, 7);
        g.fill();
      }
  };
  return texture(S * 4, S * 2, (g) => {
    const list = town === "british" ? [land, plant, map, plant, still, land, map, plant] : [land, tiles, still, land, tiles, plant, still, tiles];
    list.forEach((draw, i) => {
      const [x, y] = [(i % 4) * S, Math.floor(i / 4) * S];
      g.save();
      g.beginPath();
      g.rect(x, y, S, S);
      g.clip();
      paper(g, x, y, draw === still ? "#b79a74" : "#ece2c8");
      g.translate(x, y);
      if (draw === land) land(g, town !== "british" || i > 3);
      else (draw as (g: Pen) => void)(g);
      g.restore();
    });
  });
}

/** Chalk on a board. */
export function menuBoard(name: string, town: Town, seed: number) {
  const luck = luckOf(seed, 6);
  const food =
    town === "british"
      ? ["Leek and potato soup", "Steak and ale pie", "Roast chicken, bread sauce", "Haddock, peas and chips", "Mushroom risotto", "Sausages and mash", "Sticky toffee pudding", "Apple crumble"]
      : ["Grilled sardines", "Tomato salad, basil", "Seafood rice", "Lamb with rosemary", "Roast peppers, olives", "Fish of the day", "Lemon tart", "Almond cake"];
  const today = food.map((v) => [luck(), v] as const).sort((a, b) => a[0] - b[0]).slice(0, 5).map(([, v]) => v);
  return texture(512, 720, (g) => {
    g.fillStyle = "#1c2021";
    g.fillRect(0, 0, 512, 720);
    g.fillStyle = "rgba(255,255,255,.035)";
    for (let k = 0; k < 30; k++) g.fillRect(luck() * 512, luck() * 720, 120 * luck(), 26);
    g.textAlign = "center";
    g.fillStyle = "#f2eee0";
    g.font = "italic 700 50px serif";
    g.fillText(name, 256, 92, 440);
    g.fillRect(150, 122, 212, 3);
    g.font = "italic 500 32px serif";
    g.fillText("Today", 256, 176);
    g.font = "500 31px serif";
    today.forEach((l, i) => g.fillText(l, 256, 262 + i * 84, 450));
    g.fillStyle = "#e2b95c";
    today.forEach((_, i) => g.fillText(String(11 + Math.floor(luck() * 9)), 256, 298 + i * 84));
  });
}

/** The name on the window. From inside it is the wrong way round. */
export const lettering = (name: string, colour: string) =>
  texture(1024, 160, (g) => {
    g.textAlign = "center";
    g.textBaseline = "middle";
    g.font = "700 104px serif";
    g.fillStyle = colour;
    g.fillText(name, 512, 84, 980);
  });

/** Flames on black, to add to what is behind them. */
export const flames = (seed: number) => {
  const luck = luckOf(seed, 7);
  return texture(256, 256, (g) => {
    g.fillStyle = "#000";
    g.fillRect(0, 0, 256, 256);
    g.globalCompositeOperation = "lighter";
    for (let k = 0; k < 30; k++) {
      const u = luck(),
        x = 30 + u * 196,
        tall = (70 + luck() * 130) * (1 - 1.3 * (u - 0.5) ** 2 * 2),
        wide = 12 + luck() * 20,
        heat = g.createLinearGradient(0, 250, 0, 250 - tall);
      heat.addColorStop(0, "rgba(255,190,90,.35)");
      heat.addColorStop(0.5, "rgba(255,110,25,.26)");
      heat.addColorStop(1, "rgba(180,30,0,0)");
      g.fillStyle = heat;
      g.beginPath();
      g.moveTo(x - wide, 252);
      g.bezierCurveTo(x - wide, 250 - tall * 0.5, x + (luck() - 0.5) * 30, 250 - tall * 0.6, x + (luck() - 0.5) * 26, 250 - tall);
      g.bezierCurveTo(x + (luck() - 0.5) * 20, 250 - tall * 0.5, x + wide, 250 - tall * 0.5, x + wide, 252);
      g.fill();
    }
  });
};

/** Squares as on a cloth in a trattoria. One picture is four squares wide. */
export const cloth = (linen: number, accent: number | null) =>
  texture(128, 128, (g) => {
    g.fillStyle = css(linen);
    g.fillRect(0, 0, 128, 128);
    if (accent !== null) {
      g.fillStyle = css(accent);
      g.globalAlpha = 0.52;
      for (let i = 0; i < 2; i++) {
        g.fillRect(i * 64, 0, 32, 128);
        g.fillRect(0, i * 64, 128, 32);
      }
      g.globalAlpha = 1;
    }
    g.fillStyle = "rgba(90,80,60,.06)";
    for (let i = 0; i < 128; i += 2) g.fillRect(0, i, 128, 1);
  });

/** One tile of the strip along the walls, or of the front of a bar. It repeats. */
export const tiling = ({ seed, accent, low }: Look) => {
  const kind = seed % 3;
  return texture(256, 256, (g) => {
    const [a, b] = [css(low), css(accent)];
    g.fillStyle = "#efe9d8";
    g.fillRect(0, 0, 256, 256);
    if (kind === 0) {
      // A star with a ring in each corner
      g.fillStyle = a;
      for (let k = 0; k < 8; k++) {
        g.beginPath();
        g.ellipse(128 + Math.cos((k * Math.PI) / 4) * 46, 128 + Math.sin((k * Math.PI) / 4) * 46, 44, k % 2 ? 11 : 18, (k * Math.PI) / 4, 0, 7);
        g.fill();
      }
      g.strokeStyle = b;
      g.lineWidth = 15;
      for (const [x, y] of [[0, 0], [256, 0], [0, 256], [256, 256]]) {
        g.beginPath();
        g.arc(x, y, 62, 0, 7);
        g.stroke();
      }
    } else if (kind === 1) {
      // Diamonds in two colours
      for (const [r, colour] of [[128, a], [84, "#efe9d8"], [56, b]] as const) {
        g.fillStyle = colour;
        g.beginPath();
        g.moveTo(128, 128 - r);
        g.lineTo(128 + r, 128);
        g.lineTo(128, 128 + r);
        g.lineTo(128 - r, 128);
        g.fill();
      }
    } else {
      // Four leaves around a flower
      g.fillStyle = a;
      for (const [x, y] of [[0, 0], [256, 0], [0, 256], [256, 256]]) {
        g.beginPath();
        g.arc(x, y, 104, 0, 7);
        g.fill();
      }
      g.fillStyle = "#efe9d8";
      for (const [x, y] of [[0, 0], [256, 0], [0, 256], [256, 256]]) {
        g.beginPath();
        g.arc(x, y, 70, 0, 7);
        g.fill();
      }
      g.fillStyle = b;
      for (let k = 0; k < 6; k++) {
        g.beginPath();
        g.arc(128 + Math.cos(k * 1.047) * 22, 128 + Math.sin(k * 1.047) * 22, 15, 0, 7);
        g.fill();
      }
    }
    // The joint
    g.strokeStyle = "rgba(120,110,90,.75)";
    g.lineWidth = 5;
    g.strokeRect(0, 0, 256, 256);
  });
};

/** The ground between the window and the houses: the pavement, the road and the other pavement. */
export const roadway = (town: Town, night: boolean) =>
  texture(256, 512, (g) => {
    const luck = randomStream(77);
    const stone = town === "british" ? 0x9a968c : 0xc9b795,
      road = town === "british" ? 0x55575a : 0xb3a285;
    g.fillStyle = dusk(stone, night, night ? 1.5 : 1);
    g.fillRect(0, 0, 256, 512);
    g.fillStyle = dusk(road, night, night ? 1.5 : 1);
    g.fillRect(0, 96, 256, 300);
    g.fillStyle = dusk(0xc9c5ba, night, 1.1);
    g.fillRect(0, 92, 256, 6);
    g.fillRect(0, 394, 256, 6);
    g.strokeStyle = "rgba(0,0,0,.16)";
    for (const [from, to] of [[0, 92], [400, 512]]) for (let y = from; y < to; y += 23) for (let x = 0; x < 256; x += 32) g.strokeRect(x + ((y / 23) % 2) * 16, y, 32, 23);
    for (let k = 0; k < 500; k++) {
      g.fillStyle = luck() < 0.5 ? "rgba(0,0,0,.05)" : "rgba(255,255,255,.05)";
      g.fillRect(luck() * 256, 96 + luck() * 300, 5, 3);
    }
  });
