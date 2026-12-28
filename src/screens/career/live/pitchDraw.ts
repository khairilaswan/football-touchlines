import { netStretch, type NetHit } from "./impacts";
/**
 * The 2D pitch, touchline apron, dugouts, smooth match officials, and rich
 * broadcast match animations (cards, goal celebrations, VAR checks, penalties,
 * woodwork sparks, saves, and free-kick spray arcs).
 */

/** Margin beyond each goal line, in metres. A goal is 2.44 m deep. */
export const PAD = 3.8;
/** Grass touchline apron beyond top & bottom touchlines, in metres (prevents clipping & hosts linesmen/dugouts). */
export const PAD_Y = 4.6;
const GOAL_DEPTH = 2.44;
const GOAL_WIDTH = 7.32;

/** Largest canvas that fits in the box, keeping the proportions of pitch plus margins. */
export function fitPitch(maxW: number, maxH: number, L: number, W: number) {
  const totalW = L + 2 * PAD;
  const totalH = W + 2 * PAD_Y;
  const cssW = Math.floor(Math.min(maxW, (maxH * totalW) / totalH));
  const cssH = Math.floor((cssW * totalH) / totalW);
  return { cssW, cssH };
}

/** Maps metres on the pitch to canvas pixels. */
export function pxScale(cssW: number, cssH: number, L: number, W: number) {
  const sx = cssW / (L + 2 * PAD);
  const sy = cssH / (W + 2 * PAD_Y);
  return { sx, sy, ox: PAD * sx, oy: PAD_Y * sy };
}

/** A net that has just been hit: which goal, and how far it is still moving (0 to 1). */
export interface NetPulse {
  side: 0 | 1;
  amp: number;
}

/** How far the net of a goal is still moving, `age` seconds after the goal. */
export function netAmp(goalFrame: number, viewFrame: number, fps: number): number {
  const age = (viewFrame - goalFrame) / fps;
  if (age < 0 || age > 3) return 0;
  return Math.exp(-1.3 * age) * (0.55 + 0.45 * Math.cos(age * 13));
}

/** The still pitch (no net moving), drawn once per size and kept. */
let still: { key: string; canvas: HTMLCanvasElement } | null = null;

/**
 * Draws the pitch, touchline apron, goals, and any nets that are moving. A still
 * pitch is cached per size so the match loop stays lightweight.
 */
export function drawPitch(ctx: CanvasRenderingContext2D, cssW: number, cssH: number, L: number, W: number, nets: NetPulse[] = []) {
  const moving = nets.some((n) => n.amp !== 0);
  const scale = ctx.getTransform().a || 1;
  if (!moving && typeof document !== "undefined") {
    const key = `${cssW}x${cssH}:${L}x${W}@${scale}`;
    if (!still || still.key !== key) {
      const canvas = document.createElement("canvas");
      canvas.width = Math.max(1, Math.round(cssW * scale));
      canvas.height = Math.max(1, Math.round(cssH * scale));
      const g = canvas.getContext("2d");
      if (!g) return paintPitch(ctx, cssW, cssH, L, W, nets);
      g.setTransform(scale, 0, 0, scale, 0, 0);
      paintPitch(g, cssW, cssH, L, W, []);
      still = { key, canvas };
    }
    ctx.drawImage(still.canvas, 0, 0, cssW, cssH);
    return;
  }
  paintPitch(ctx, cssW, cssH, L, W, nets);
}

function paintPitch(ctx: CanvasRenderingContext2D, cssW: number, cssH: number, L: number, W: number, nets: NetPulse[]) {
  const { sx, sy, ox, oy } = pxScale(cssW, cssH, L, W);
  const pw = L * sx,
    ph = W * sy;
  const cy = oy + ph / 2;

  // Stadium track / surround behind the apron.
  ctx.fillStyle = "#13241a";
  ctx.fillRect(0, 0, cssW, cssH);

  // Outer mowed grass apron around all 4 sides so touchline players, corner flags,
  // linesmen, and technical areas sit naturally on grass and never clip.
  const apronX = Math.min(ox - 1, 2.7 * sx);
  const apronY = Math.min(oy - 1, 3.6 * sy);
  ctx.fillStyle = "#225c32";
  ctx.fillRect(ox - apronX, oy - apronY, pw + apronX * 2, ph + apronY * 2);

  // Playing turf in 12 alternating mowed stripes.
  for (let i = 0; i < 12; i++) {
    ctx.fillStyle = i % 2 ? "#2f7d43" : "#348a4a";
    ctx.fillRect(ox + (i * pw) / 12, oy, pw / 12 + 0.8, ph);
  }

  ctx.strokeStyle = "rgba(255,255,255,0.88)";
  ctx.lineWidth = Math.max(1.1, cssW / 520);
  ctx.strokeRect(ox, oy, pw, ph);

  // Halfway line & centre circle.
  ctx.beginPath();
  ctx.moveTo(ox + pw / 2, oy);
  ctx.lineTo(ox + pw / 2, oy + ph);
  ctx.stroke();

  ctx.beginPath();
  ctx.ellipse(ox + pw / 2, cy, 9.15 * sx, 9.15 * sy, 0, 0, Math.PI * 2);
  ctx.stroke();

  const box = (x0: number, dir: number) => {
    const boxW = 40.3 * sy,
      boxD = 16.5 * sx,
      sixW = 18.3 * sy,
      sixD = 5.5 * sx;
    ctx.strokeRect(dir > 0 ? x0 : x0 - boxD, cy - boxW / 2, boxD, boxW);
    ctx.strokeRect(dir > 0 ? x0 : x0 - sixD, cy - sixW / 2, sixD, sixW);
    // Penalty spot (11 m) and 9.15 m arc.
    const spotX = x0 + dir * 11 * sx;
    ctx.beginPath();
    ctx.arc(spotX, cy, Math.max(1.6, 0.3 * sx), 0, Math.PI * 2);
    ctx.fillStyle = "rgba(255,255,255,0.88)";
    ctx.fill();
    const a = Math.acos(5.5 / 9.15);
    ctx.beginPath();
    ctx.ellipse(spotX, cy, 9.15 * sx, 9.15 * sy, 0, dir > 0 ? -a : Math.PI - a, dir > 0 ? a : Math.PI + a);
    ctx.stroke();
  };
  box(ox, 1);
  box(ox + pw, -1);

  // Centre spot.
  ctx.beginPath();
  ctx.arc(ox + pw / 2, cy, Math.max(1.6, 0.3 * sx), 0, Math.PI * 2);
  ctx.fillStyle = "rgba(255,255,255,0.88)";
  ctx.fill();

  // Corner arcs, 1 m radius.
  const r = 1;
  for (const [cx, ccy, start] of [
    [ox, oy, 0],
    [ox + pw, oy, Math.PI / 2],
    [ox + pw, oy + ph, Math.PI],
    [ox, oy + ph, (3 * Math.PI) / 2],
  ] as const) {
    ctx.beginPath();
    ctx.ellipse(cx, ccy, Math.max(r * sx, 6.5), Math.max(r * sy, 6.5), 0, start, start + Math.PI / 2);
    ctx.stroke();
  }

  // Goals: white posts and bar, netted back that bulges on goals.
  for (const side of [0, 1] as const) {
    const amp = nets.filter((n) => n.side === side).reduce((m, n) => Math.max(m, n.amp), 0);
    drawGoal(
      ctx,
      side === 0 ? ox : ox + pw,
      side === 0 ? -1 : 1,
      sx,
      sy,
      cy,
      amp,
      nets.find((n): n is NetHit => n.side === side && "depth" in n),
    );
  }
}

function drawGoal(ctx: CanvasRenderingContext2D, line: number, dir: number, sx: number, sy: number, cy: number, amp: number, hit?: NetHit) {
  const half = (GOAL_WIDTH / 2) * sy;
  const top = cy - half,
    bottom = cy + half;
  const depth = GOAL_DEPTH * sx;
  const rows = 6,
    cols = 8;
  const bulge = amp * 1.2 * sx;
  const at = (i: number, j: number) => {
    const u = (j / cols) * 2 - 1;
    const v = i / rows;
    const wave = hit ? netStretch(hit, v * 2.25, hit.height, (u * GOAL_WIDTH) / 2) * sx : bulge * Math.sin(Math.PI * v) * (1 - u * u);
    const x = line + dir * (depth * v + wave);
    const y = cy + u * half;
    return [x, y] as const;
  };
  ctx.save();
  ctx.fillStyle = "rgba(255,255,255,0.12)";
  ctx.beginPath();
  for (let j = 0; j <= cols; j++) {
    const [x, y] = at(rows, j);
    if (j === 0) ctx.moveTo(x, y);
    else ctx.lineTo(x, y);
  }
  for (let j = cols; j >= 0; j--) {
    const [x, y] = at(0, j);
    ctx.lineTo(x, y);
  }
  ctx.closePath();
  ctx.fill();
  ctx.strokeStyle = "rgba(255,255,255,0.55)";
  ctx.lineWidth = 0.8;
  for (let i = 0; i <= rows; i++) {
    ctx.beginPath();
    for (let j = 0; j <= cols; j++) {
      const [x, y] = at(i, j);
      if (j === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.stroke();
  }
  for (let j = 0; j <= cols; j++) {
    ctx.beginPath();
    for (let i = 0; i <= rows; i++) {
      const [x, y] = at(i, j);
      if (i === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.stroke();
  }
  ctx.strokeStyle = "#ffffff";
  ctx.lineWidth = Math.max(2, sx * 0.35);
  ctx.lineCap = "round";
  const [bx0, by0] = at(rows, 0);
  const [bx1, by1] = at(rows, cols);
  ctx.beginPath();
  ctx.moveTo(line, top);
  ctx.lineTo(bx0, by0);
  ctx.lineTo(bx1, by1);
  ctx.lineTo(line, bottom);
  ctx.stroke();
  ctx.restore();
}

/** The ball that went out, seen until the one from the ball boy is on its way. */
export function drawLooseBall(ctx: CanvasRenderingContext2D, x: number, y: number, r: number, age: number) {
  const alpha = Math.max(0, 1 - age / 1.2);
  if (!alpha) return;
  ctx.save();
  ctx.globalAlpha *= alpha;
  ctx.beginPath();
  ctx.arc(x, y, r, 0, Math.PI * 2);
  ctx.fillStyle = "#fff";
  ctx.fill();
  ctx.strokeStyle = "#111";
  ctx.lineWidth = 1;
  ctx.stroke();
  ctx.restore();
}

/**
 * The nets that are still moving at `viewFrame`.
 */
export function goalPulses(goals: { frame: number }[], ballX: (frame: number) => number, L: number, fps: number, viewFrame: number): NetPulse[] {
  const out: NetPulse[] = [];
  for (const g of goals) {
    if (viewFrame < g.frame || viewFrame > g.frame + 3 * fps) continue;
    const side: 0 | 1 = ballX(g.frame) < L / 2 ? 0 : 1;
    out.push({ side, amp: netAmp(g.frame, viewFrame, fps) });
  }
  return out;
}

/** A short symbol for each shout, drawn in a bubble by the players it reached. */
export const SHOUT_GLYPH: Record<string, string> = {
  encourage: "\u2191",
  praise: "\u2605",
  demand_more: "!",
  fire_up: "\u26A1",
  calm_down: "\u2248",
  focus: "\u25CE",
  rage: "\u203C",
};

/** How long, in match seconds, the bubbles stay by the players after a shout. */
export const SHOUT_SHOW_SECONDS = 5 * 60;

export function drawShoutBubble(ctx: CanvasRenderingContext2D, x: number, y: number, r: number, glyph: string, alpha: number) {
  const s = Math.max(7, r * 0.85);
  const cx = x + r * 0.95,
    cy = y - r * 1.25;
  ctx.save();
  ctx.globalAlpha = alpha;
  ctx.beginPath();
  ctx.arc(cx, cy, s, 0, Math.PI * 2);
  ctx.moveTo(cx - s * 0.55, cy + s * 0.75);
  ctx.lineTo(x + r * 0.35, y - r * 0.55);
  ctx.lineTo(cx - s * 0.05, cy + s * 0.95);
  ctx.fillStyle = "#ffe066";
  ctx.fill();
  ctx.lineWidth = 1;
  ctx.strokeStyle = "#3a2f00";
  ctx.stroke();
  ctx.fillStyle = "#3a2f00";
  ctx.font = `700 ${Math.round(s * 1.25)}px system-ui, sans-serif`;
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  ctx.fillText(glyph, cx, cy + 0.5);
  ctx.restore();
}

export function drawSpeech(ctx: CanvasRenderingContext2D, x: number, y: number, r: number, text: string, maxW: number) {
  ctx.save();
  const size = Math.max(10, Math.round(r * 1.05));
  ctx.font = `600 ${size}px system-ui, sans-serif`;
  const tw = Math.min(ctx.measureText(text).width, maxW * 0.45);
  const pad = 5;
  const w = tw + pad * 2,
    h = size + pad * 2;
  let bx = x - w / 2;
  bx = Math.max(2, Math.min(maxW - w - 2, bx));
  const by = Math.max(2, y - r * 1.6 - h);
  ctx.globalAlpha = 0.95;
  ctx.fillStyle = "#ffffff";
  ctx.strokeStyle = "#1b2a20";
  ctx.lineWidth = 1;
  ctx.beginPath();
  const rr = 6;
  ctx.moveTo(bx + rr, by);
  ctx.arcTo(bx + w, by, bx + w, by + h, rr);
  ctx.arcTo(bx + w, by + h, bx, by + h, rr);
  ctx.lineTo(Math.min(bx + w - rr, Math.max(bx + rr + 6, x + 4)), by + h);
  ctx.lineTo(x, y - r * 0.9);
  ctx.lineTo(Math.min(bx + w - rr - 6, Math.max(bx + rr, x - 4)), by + h);
  ctx.arcTo(bx, by + h, bx, by, rr);
  ctx.arcTo(bx, by, bx + w, by, rr);
  ctx.closePath();
  ctx.fill();
  ctx.stroke();
  ctx.fillStyle = "#1b2a20";
  ctx.textAlign = "left";
  ctx.textBaseline = "middle";
  let shown = text;
  while (shown.length > 4 && ctx.measureText(shown).width > tw + 0.5) shown = `${shown.slice(0, -2)}…`;
  ctx.fillText(shown, bx + pad, by + h / 2 + 0.5);
  ctx.restore();
}

/**
 * Draws weather, turf wear, corner flags, perimeter LED ad boards along the outer
 * stadium rim, and floodlight corner glow.
 */
export function drawPitchAtmosphere(
  ctx: CanvasRenderingContext2D,
  cssW: number,
  cssH: number,
  L: number,
  W: number,
  opts: { weather?: string; pitch?: number; evening?: boolean; tick: number },
) {
  const { sx, sy, ox, oy } = pxScale(cssW, cssH, L, W);
  const pw = L * sx;
  const ph = W * sy;
  const weather = (opts.weather ?? "clear").toLowerCase();
  const pitch = opts.pitch ?? 75;

  ctx.save();
  // Wet or worn pitch tint.
  if (weather === "rain") {
    ctx.fillStyle = "rgba(10, 32, 24, 0.16)";
    ctx.fillRect(ox, oy, pw, ph);
  } else if (weather === "snow") {
    ctx.fillStyle = "rgba(235, 245, 255, 0.22)";
    ctx.fillRect(ox, oy, pw, ph);
  } else if (pitch < 55) {
    ctx.fillStyle = `rgba(92, 68, 36, ${((55 - pitch) / 140).toFixed(2)})`;
    ctx.fillRect(ox, oy, pw, ph);
  }

  // Perimeter LED boards cleanly outside the grass apron along the top rim (bottom hosts dugouts).
  const boardH = Math.max(2.2, Math.min(4.5, sy * 0.55));
  const topBoardY = Math.max(1.5, oy - 3.9 * sy);
  for (let i = 0; i < 12; i++) {
    ctx.fillStyle = i % 2 === 0 ? "rgba(248, 250, 252, 0.28)" : "rgba(56, 189, 248, 0.28)";
    const bx = ox + (i * pw) / 12 + 3;
    const bw = pw / 12 - 6;
    ctx.fillRect(bx, topBoardY, bw, boardH);
  }

  // Corner flags positioned cleanly at the 4 pitch corners, waving gently.
  const flagLen = Math.max(6, sx * 0.95);
  const wave = Math.sin(opts.tick * 0.14) * 1.4;
  for (const [fx, fy, dx, dy] of [
    [ox, oy, -1, -1],
    [ox + pw, oy, 1, -1],
    [ox, oy + ph, -1, 1],
    [ox + pw, oy + ph, 1, 1],
  ] as const) {
    ctx.strokeStyle = "#f8fafc";
    ctx.lineWidth = 1.4;
    ctx.beginPath();
    ctx.moveTo(fx, fy);
    ctx.lineTo(fx + dx * 2.5, fy + dy * 2.5);
    ctx.stroke();
    ctx.fillStyle = "#f97316";
    ctx.beginPath();
    ctx.moveTo(fx + dx * 2.5, fy + dy * 2.5);
    ctx.lineTo(fx + dx * (2.5 + flagLen * 0.75), fy + dy * 2.5 + wave);
    ctx.lineTo(fx + dx * 2.5, fy + dy * (2.5 + flagLen * 0.55));
    ctx.closePath();
    ctx.fill();
  }

  // Floodlight corner glow for evening/European kickoffs.
  if (opts.evening) {
    for (const [cx, cy] of [
      [0, 0],
      [cssW, 0],
      [0, cssH],
      [cssW, cssH],
    ] as const) {
      const grad = ctx.createRadialGradient(cx, cy, 4, cx, cy, Math.max(cssW, cssH) * 0.42);
      grad.addColorStop(0, "rgba(255, 250, 220, 0.16)");
      grad.addColorStop(1, "rgba(255, 250, 220, 0)");
      ctx.fillStyle = grad;
      ctx.fillRect(0, 0, cssW, cssH);
    }
  }

  // Animated rain streaks or drifting snowflakes.
  if (weather === "rain") {
    ctx.strokeStyle = "rgba(210, 235, 255, 0.28)";
    ctx.lineWidth = 1;
    const t = opts.tick;
    ctx.beginPath();
    for (let i = 0; i < 65; i++) {
      const rx = ((i * 97 + t * 22) % (cssW + 40)) - 20;
      const ry = ((i * 53 + t * 48) % (cssH + 40)) - 20;
      ctx.moveTo(rx, ry);
      ctx.lineTo(rx - 5, ry + 13);
    }
    ctx.stroke();
  } else if (weather === "snow") {
    ctx.fillStyle = "rgba(255, 255, 255, 0.65)";
    const t = opts.tick;
    for (let i = 0; i < 55; i++) {
      const sxp = ((i * 89 + Math.sin(t * 0.08 + i) * 14 + t * 4) % (cssW + 20)) - 10;
      const syp = ((i * 61 + t * 14) % (cssH + 20)) - 10;
      ctx.beginPath();
      ctx.arc(sxp, syp, 1.4 + (i % 2) * 0.7, 0, Math.PI * 2);
      ctx.fill();
    }
  }
  ctx.restore();
}

export interface WarmingSub {
  team: 0 | 1;
  colour: string;
  edge: string;
  number: number;
}

/** What a manager on the touchline is doing just now. */
export type ManagerPose = "idle" | "shout" | "celebrate" | "despair" | "appeal";

/** One side's bench: who sits in the dugout and what its manager is doing. */
export interface BenchSide {
  team: 0 | 1;
  colour: string;
  edge: string;
  short: string;
  /** Players sitting on the bench (named substitutes not warming up, and players taken off). */
  seated: number;
  /** The manager stands in his technical area (not when he serves a touchline ban). */
  manager: boolean;
  pose: ManagerPose;
  /** 0 to 1 through the current pose. */
  poseAge: number;
  /** The bench is on its feet after a goal for the side, 0 to 1 through it. */
  jump: number;
}

/** The fourth official holding up the board at a substitution. */
export interface SubBoard {
  on: number;
  off: number;
  colour: string;
  /** 0 to 1 through the time the board is up. */
  progress: number;
}

/** The physio running on to treat a player, in pitch metres as drawn. */
export interface PhysioRun {
  team: 0 | 1;
  /** Where the injured player is, in screen pixels. */
  x: number;
  y: number;
  /** Seconds since the injury. */
  t: number;
}

/** Seconds the physio takes to reach a player, treats him, and takes to get back. */
export const PHYSIO_OUT = 3;
export const PHYSIO_TREAT = 6;

/** A person seen from above: shoulders as an oval, a head dot, facing `angle`. */
function drawPerson(ctx: CanvasRenderingContext2D, x: number, y: number, r: number, angle: number, fill: string, edge: string) {
  ctx.beginPath();
  ctx.ellipse(x + r * 0.16, y + r * 0.22, r * 1.05, r * 0.82, 0, 0, Math.PI * 2);
  ctx.fillStyle = "rgba(0,0,0,0.26)";
  ctx.fill();
  ctx.save();
  ctx.translate(x, y);
  ctx.rotate(angle);
  ctx.beginPath();
  ctx.ellipse(0, 0, r * 0.84, r * 1.18, 0, 0, Math.PI * 2);
  ctx.fillStyle = fill;
  ctx.fill();
  ctx.lineWidth = Math.max(1, r / 4.2);
  ctx.strokeStyle = edge;
  ctx.stroke();
  ctx.beginPath();
  ctx.arc(r * 0.34, 0, r * 0.32, 0, Math.PI * 2);
  ctx.fillStyle = "#e7c9a9";
  ctx.fill();
  ctx.restore();
}

/** Arms for a pose, drawn as short strokes from the shoulders of a person facing up the screen. */
function drawArms(ctx: CanvasRenderingContext2D, x: number, y: number, r: number, pose: ManagerPose, toward: number, wave: number, colour: string) {
  if (pose === "idle") return;
  ctx.save();
  ctx.strokeStyle = colour;
  ctx.lineWidth = Math.max(1.4, r * 0.34);
  ctx.lineCap = "round";
  ctx.beginPath();
  const sh = r * 1.0;
  if (pose === "celebrate") {
    // Both arms punched up, pumping.
    const up = r * (1.5 + 0.35 * wave);
    ctx.moveTo(x - sh, y);
    ctx.lineTo(x - sh * 1.25, y - up);
    ctx.moveTo(x + sh, y);
    ctx.lineTo(x + sh * 1.25, y - up);
  } else if (pose === "despair") {
    // Hands on head.
    ctx.moveTo(x - sh, y);
    ctx.quadraticCurveTo(x - sh * 1.3, y - r * 0.9, x - r * 0.25, y - r * 0.55);
    ctx.moveTo(x + sh, y);
    ctx.quadraticCurveTo(x + sh * 1.3, y - r * 0.9, x + r * 0.25, y - r * 0.55);
  } else {
    // One arm out: at the pitch for a shout, at the fourth official for an appeal.
    const dx = Math.cos(toward) * r * (1.6 + 0.25 * wave);
    const dy = Math.sin(toward) * r * (1.6 + 0.25 * wave);
    const side = Math.cos(toward) >= 0 ? sh : -sh;
    ctx.moveTo(x + side, y);
    ctx.lineTo(x + side + dx, y + dy);
  }
  ctx.stroke();
  ctx.restore();
}

/**
 * The bottom touchline apron: each side's technical area and dugout with its
 * substitutes and staff sitting in it, the manager standing in the technical
 * area and reacting to the match, substitutes warming up, the fourth official
 * between the dugouts with the board at a substitution, and the physio
 * running on at an injury.
 *
 * People off the pitch are drawn at the players' size, but no bigger than
 * the apron allows.
 */
export function drawDugouts(
  ctx: CanvasRenderingContext2D,
  cssW: number,
  cssH: number,
  L: number,
  W: number,
  opts: {
    /** The side whose dugout is on the left of halfway, then the right. */
    sides: [BenchSide, BenchSide];
    warmingSubs: WarmingSub[];
    board: SubBoard | null;
    physio: PhysioRun | null;
    tick: number;
    r: number;
  },
) {
  const { sx, sy, ox, oy } = pxScale(cssW, cssH, L, W);
  const pw = L * sx;
  const ph = W * sy;
  const bottomLine = oy + ph;
  const techTop = bottomLine + 0.75 * sy;
  const techH = Math.max(6, 2.2 * sy);
  const benchW = Math.max(28, 9.5 * sx);
  const midX = ox + pw / 2;
  // People off the pitch: the players' size, capped to fit the apron.
  const pr = Math.max(2.6, Math.min(opts.r, 0.9 * sy));
  const [leftSide, rightSide] = opts.sides;
  const benchX = (side: BenchSide) => (side === leftSide ? midX - 5.5 * sx - benchW : midX + 5.5 * sx);
  const fourth = { x: midX, y: techTop + techH * 0.45 };

  ctx.save();
  const drawBench = (bx: number, side: BenchSide) => {
    // Dashed technical area box
    ctx.strokeStyle = "rgba(255,255,255,0.45)";
    ctx.lineWidth = 1;
    ctx.setLineDash([3, 3]);
    ctx.strokeRect(bx, techTop, benchW, techH);
    ctx.setLineDash([]);

    // Dugout canopy at the back of the technical area
    const canopyH = Math.max(3, techH * 0.44);
    const canopyY = techTop + techH - canopyH;
    ctx.fillStyle = "rgba(15, 23, 42, 0.78)";
    ctx.fillRect(bx + 2, canopyY, benchW - 4, canopyH);
    ctx.fillStyle = side.colour;
    ctx.fillRect(bx + 2, techTop + techH - Math.max(1.5, canopyH * 0.2), benchW - 4, Math.max(1.5, canopyH * 0.2));

    // The bench: substitutes in club colours, then four staff (assistant,
    // goalkeeping coach, physio, kit man) in dark tracksuits. They stand up
    // and jump after a goal for their side.
    const staff = 4;
    const seats = side.seated + staff;
    const gap = (benchW - 8) / Math.max(1, seats);
    const sr = Math.max(1.4, Math.min(pr * 0.62, gap * 0.42, canopyH * 0.42));
    for (let k = 0; k < seats; k++) {
      const isStaff = k >= side.seated;
      const hop = side.jump > 0 ? Math.abs(Math.sin(opts.tick * 0.32 + k * 1.3)) * sr * 1.4 * (1 - side.jump) : 0;
      const x = bx + 4 + gap * (k + 0.5);
      const y = canopyY + canopyH * 0.45 - hop - (side.jump > 0 ? sr * 0.6 : 0);
      ctx.beginPath();
      ctx.arc(x, y, sr, 0, Math.PI * 2);
      ctx.fillStyle = isStaff ? "#1f2937" : side.colour;
      ctx.fill();
      ctx.lineWidth = Math.max(0.8, sr * 0.35);
      ctx.strokeStyle = isStaff ? side.colour : side.edge;
      ctx.stroke();
    }

    // The manager in his technical area: pacing, at the line for a shout,
    // arms up for a goal, hands on head for one against, turned to the fourth
    // official after a decision against his side.
    if (side.manager) {
      const pace = Math.sin(opts.tick * 0.012 + side.team * 2.1);
      let mx = bx + benchW * (0.5 + 0.28 * pace);
      let my = techTop + techH * 0.32;
      let face = -Math.PI / 2;
      const wave = Math.sin(opts.tick * 0.5);
      if (side.pose === "shout") {
        my = techTop + pr * 0.4;
      } else if (side.pose === "appeal") {
        mx = side === leftSide ? bx + benchW - pr * 1.4 : bx + pr * 1.4;
        face = Math.atan2(fourth.y - my, fourth.x - mx);
      } else if (side.pose === "celebrate") {
        my -= Math.abs(wave) * pr * 0.5;
      }
      const toward = side.pose === "appeal" ? face : -Math.PI / 2 + 0.35 * (side === leftSide ? 1 : -1);
      // Hands on head are seen on top of him; other arms reach out from under.
      if (side.pose !== "despair") drawArms(ctx, mx, my, pr, side.pose, toward, wave, "#111827");
      drawPerson(ctx, mx, my, pr, face, "#111827", side.colour);
      if (side.pose === "despair") drawArms(ctx, mx, my, pr, side.pose, toward, wave, "#475569");
    }

    // Tiny club label in the dugout
    const fs = Math.max(7, Math.min(9, Math.round(sy * 1.1)));
    ctx.font = `700 ${fs}px system-ui, sans-serif`;
    ctx.fillStyle = "rgba(241,245,249,0.6)";
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText(side.short.slice(0, 5), bx + benchW / 2, techTop + techH + fs * 0.7);
  };

  drawBench(benchX(leftSide), leftSide);
  drawBench(benchX(rightSide), rightSide);

  // The fourth official between the dugouts, holding up the board at a substitution.
  drawPerson(ctx, fourth.x, fourth.y, pr, -Math.PI / 2, "#181c24", "#facc15");
  if (opts.board) {
    const b = opts.board;
    const lift = Math.min(1, b.progress * 6, (1 - b.progress) * 6);
    const fs = Math.max(8, Math.round(pr * 1.15));
    const bw = fs * 3.6;
    const bh = fs * 1.35;
    const by = fourth.y - pr * 1.2 - bh * lift;
    ctx.globalAlpha = Math.max(0.2, lift);
    ctx.fillStyle = "#0b0f19";
    ctx.fillRect(fourth.x - bw / 2, by - bh / 2, bw, bh);
    ctx.strokeStyle = b.colour;
    ctx.lineWidth = 1.2;
    ctx.strokeRect(fourth.x - bw / 2, by - bh / 2, bw, bh);
    ctx.font = `800 ${fs}px ui-monospace, monospace`;
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillStyle = "#4ade80";
    ctx.fillText(String(b.on), fourth.x - bw / 4, by + 0.5);
    ctx.fillStyle = "#f87171";
    ctx.fillText(String(b.off), fourth.x + bw / 4, by + 0.5);
    ctx.globalAlpha = 1;
  }

  // Substitutes warming up along their half's touchline apron.
  for (const side of [leftSide, rightSide]) {
    const subs = opts.warmingSubs.filter((s) => s.team === side.team);
    subs.forEach((sub, idx) => {
      const zoneStart = side === leftSide ? ox + 8 * sx : midX + 18 * sx;
      const zoneSpan = Math.max(24, pw * 0.22);
      const phase = opts.tick * 0.055 + idx * 1.9;
      const u = 0.5 + 0.45 * Math.sin(phase);
      const px = zoneStart + u * zoneSpan;
      const py = bottomLine + (2.0 + (idx % 2) * 0.85) * sy;
      const face = Math.cos(phase) >= 0 ? 0 : Math.PI;
      drawPerson(ctx, px, py, pr, face, "#a3e635", sub.colour); // bright training bib
      ctx.font = `700 ${Math.max(6, Math.round(pr * 0.98))}px system-ui, sans-serif`;
      ctx.fillStyle = "#0f172a";
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.fillText(String(sub.number), px, py + 0.4);
    });
  }

  // The physio: out from the dugout to the injured player, treatment, back.
  if (opts.physio) {
    const p = opts.physio;
    const side = p.team === leftSide.team ? leftSide : rightSide;
    const home = { x: benchX(side) + benchW / 2, y: techTop + techH * 0.3 };
    const back = PHYSIO_OUT + PHYSIO_TREAT;
    const u = p.t < PHYSIO_OUT ? p.t / PHYSIO_OUT : p.t < back ? 1 : Math.max(0, 1 - (p.t - back) / PHYSIO_OUT);
    const e = u * u * (3 - 2 * u);
    // Kneels beside the player rather than on top of him.
    const tx = p.x + pr * 1.6;
    const ty = p.y + pr * 0.6;
    const x = home.x + (tx - home.x) * e;
    const y = home.y + (ty - home.y) * e;
    const face = p.t < back ? Math.atan2(ty - home.y, tx - home.x) : Math.atan2(home.y - ty, home.x - tx);
    drawPerson(ctx, x, y, pr, p.t >= PHYSIO_OUT && p.t < back ? Math.PI : face, "#f8fafc", "#ef4444");
    // A red cross on the back.
    ctx.strokeStyle = "#ef4444";
    ctx.lineWidth = Math.max(1, pr * 0.28);
    ctx.beginPath();
    ctx.moveTo(x - pr * 0.45, y);
    ctx.lineTo(x + pr * 0.45, y);
    ctx.moveTo(x, y - pr * 0.45);
    ctx.lineTo(x, y + pr * 0.45);
    ctx.stroke();
  }
  ctx.restore();
}

/**
 * Classic FM-inspired 2D player token: rotated oval shoulders, crisp jersey
 * trim, head dot, optional diving goalkeeper arms, ball-carrier halo, and a
 * stamina arc when tired.
 */
export function drawPlayer2D(
  ctx: CanvasRenderingContext2D,
  opts: {
    x: number;
    y: number;
    r: number;
    angle: number;
    fill: string;
    edge: string;
    inkColor: string;
    number: number;
    isCarrier: boolean;
    fitness: number;
    energy: number;
    energyCap?: number;
    overdrafting?: boolean;
    diving: boolean;
    jump?: number;
    challenge?: number;
    label?: string | null;
    /** A moment's body language: arms up for a goal, jumping with the
     * scorer, hands on head, down on the grass after a foul, or stretched
   * out after a diving header. */
    pose?: PlayerPose;
    /** Animation clock for the pose (replay frames). */
    tick?: number;
  },
) {
  const { x, y: y0, r: r0, angle, fill, edge, inkColor, number, isCarrier, fitness, energy, energyCap = 1, overdrafting = false, diving, label, pose, tick = 0 } = opts;
  const wave = Math.sin(tick * 0.5);
  // A jumping player is drawn a little bigger at the top of each jump.
  const lift = opts.jump ?? (pose === "jump" ? 0.5 * Math.abs(wave) : 0);
  const r = r0 * (1 + lift * 0.28);
  const y = y0 - r0 * (pose === "arms_up" ? Math.abs(wave) * 0.25 : lift * 0.5);
  ctx.save();

  if (opts.challenge) {
    ctx.beginPath();
    ctx.moveTo(x, y);
    ctx.lineTo(x + Math.cos(angle) * r * 1.7, y + Math.sin(angle) * r * 1.7);
    ctx.lineWidth = r * 0.6 * opts.challenge;
    ctx.lineCap = "round";
    ctx.strokeStyle = edge;
    ctx.stroke();
  }
  // Possession halo under the ball carrier.
  if (isCarrier) {
    ctx.beginPath();
    ctx.arc(x, y, r * 1.48, 0, Math.PI * 2);
    ctx.strokeStyle = "rgba(250, 204, 21, 0.88)";
    ctx.lineWidth = Math.max(1.8, r * 0.24);
    ctx.stroke();
  }

  // Overdraft redline ring when pushing past empty burst energy.
  if (overdrafting) {
    ctx.beginPath();
    ctx.arc(x, y, r * 1.38, 0, Math.PI * 2);
    ctx.strokeStyle = "rgba(239, 68, 68, 0.92)";
    ctx.lineWidth = Math.max(1.8, r * 0.22);
    ctx.setLineDash([r * 0.55, r * 0.35]);
    ctx.stroke();
    ctx.setLineDash([]);
  }

  // Tiredness fitness arc (shown when match fitness drops below 68%).
  if (fitness < 0.68) {
    const col = fitness < 0.35 ? "#ef4444" : "#f59e0b";
    ctx.beginPath();
    ctx.arc(x, y, r * 1.24, -Math.PI / 2, -Math.PI / 2 + Math.PI * 2 * Math.max(0.06, fitness));
    ctx.strokeStyle = col;
    ctx.lineWidth = Math.max(1.5, r * 0.2);
    ctx.stroke();
  } else if (!overdrafting && energy < 0.22 && energyCap > 0.35) {
    // Catching breath arc after a heavy burst when fit overall.
    ctx.beginPath();
    ctx.arc(x, y, r * 1.24, -Math.PI / 2, -Math.PI / 2 + Math.PI * 2 * Math.max(0.06, energy));
    ctx.strokeStyle = "rgba(56, 189, 248, 0.85)";
    ctx.lineWidth = Math.max(1.4, r * 0.18);
    ctx.stroke();
  }

  // Ground shadow.
  ctx.beginPath();
  ctx.ellipse(x + r * 0.16, y + r * 0.22, r * 1.05, r * 0.82, 0, 0, Math.PI * 2);
  ctx.fillStyle = "rgba(0, 0, 0, 0.28)";
  ctx.fill();

  if (pose === "down" || pose === "dive") {
    // Lying on the grass: a long, flat body with the head at one end. A
    // diving header has the arms flung out ahead of the head.
    ctx.save();
    ctx.translate(x, y);
    ctx.rotate(angle);
    if (pose === "dive") {
      ctx.strokeStyle = edge;
      ctx.lineWidth = Math.max(1.6, r * 0.3);
      ctx.lineCap = "round";
      ctx.beginPath();
      ctx.moveTo(r * 1.1, -r * 0.42);
      ctx.lineTo(r * 2.3, -r * 0.62);
      ctx.moveTo(r * 1.1, r * 0.42);
      ctx.lineTo(r * 2.3, r * 0.62);
      ctx.stroke();
    }
    ctx.beginPath();
    ctx.ellipse(0, 0, r * 1.45, r * 0.62, 0, 0, Math.PI * 2);
    ctx.fillStyle = fill;
    ctx.fill();
    ctx.lineWidth = Math.max(1.2, r / 5);
    ctx.strokeStyle = edge;
    ctx.stroke();
    ctx.beginPath();
    ctx.arc(r * 1.45, 0, r * 0.34, 0, Math.PI * 2);
    ctx.fillStyle = "rgba(18, 18, 22, 0.55)";
    ctx.fill();
    ctx.restore();
    if (label) drawTokenLabel(ctx, x, y, r, label, isCarrier);
    ctx.restore();
    return;
  }
  if (pose === "arms_up") drawArms(ctx, x, y, r, "celebrate", 0, wave, fill);

  // Rotated top-down shoulders & torso.
  ctx.save();
  ctx.translate(x, y);
  ctx.rotate(angle);
  if (diving) {
    ctx.strokeStyle = fill;
    ctx.lineWidth = Math.max(2.5, r * 0.42);
    ctx.lineCap = "round";
    ctx.beginPath();
    ctx.moveTo(0, -r * 0.9);
    ctx.lineTo(r * 1.35, -r * 1.45);
    ctx.moveTo(0, r * 0.9);
    ctx.lineTo(r * 1.35, r * 1.45);
    ctx.stroke();
  }
  ctx.beginPath();
  ctx.ellipse(0, 0, r * 0.84, r * 1.18, 0, 0, Math.PI * 2);
  ctx.fillStyle = fill;
  ctx.fill();
  ctx.lineWidth = Math.max(1.5, r / 4.2);
  ctx.strokeStyle = edge;
  ctx.stroke();
  // Front-facing head dot.
  ctx.beginPath();
  ctx.arc(r * 0.34, 0, r * 0.32, 0, Math.PI * 2);
  ctx.fillStyle = "rgba(18, 18, 22, 0.42)";
  ctx.fill();
  ctx.restore();

  // Shirt number.
  ctx.font = `700 ${Math.max(6, Math.round(r * 0.98))}px system-ui, sans-serif`;
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  ctx.fillStyle = inkColor;
  ctx.fillText(String(number), x, y + 0.5);

  if (pose === "hands_head") drawArms(ctx, x, y, r, "despair", 0, wave, edge);

  // Surname label beneath token.
  if (label) drawTokenLabel(ctx, x, y, r, label, isCarrier);
  ctx.restore();
}

/** What a player's body is doing for a moment, drawn on his token. */
export type PlayerPose = "arms_up" | "jump" | "hands_head" | "down" | "dive";

function drawTokenLabel(ctx: CanvasRenderingContext2D, x: number, y: number, r: number, label: string, isCarrier: boolean) {
  const fs = Math.max(9, Math.round(r * 0.95));
  ctx.font = `600 ${fs}px system-ui, sans-serif`;
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  const tw = ctx.measureText(label).width;
  const py = y + r + fs * 0.72;
  ctx.fillStyle = "rgba(10, 18, 14, 0.74)";
  ctx.fillRect(x - tw / 2 - 3, py - fs * 0.56, tw + 6, fs * 1.12);
  ctx.fillStyle = isCarrier ? "#fde047" : "#f8fafc";
  ctx.fillText(label, x, py);
}

/** Persistent physical positions of the Referee & 2 Assistant Referees (in screen-oriented pitch metres). */
export interface OfficialsState {
  refX: number;
  refY: number;
  refAngle: number;
  ar1X: number;
  ar2X: number;
  /** Low-pass smoothed centre of play so the referee reads phases instead of chasing every pass. */
  playX: number;
  playY: number;
  /** Previous ball position (metres) for ball-velocity passing-lane sidestep detection. */
  prevBx: number;
  prevBy: number;
  lastFrame: number;
  lastFlip: boolean;
}

export function createOfficialsState(L: number, W: number): OfficialsState {
  return {
    refX: L * 0.45,
    refY: W * 0.56,
    refAngle: 0,
    ar1X: L * 0.62,
    ar2X: L * 0.38,
    playX: L * 0.5,
    playY: W * 0.5,
    prevBx: L * 0.5,
    prevBy: W * 0.5,
    lastFrame: -1,
    lastFlip: false,
  };
}

/**
 * Smoothly advances the Referee using the real-life FIFA Diagonal System of Control:
 * - Works a flexible bottom-left <-> top-right diagonal keeping play between
 *   himself and the lead Assistant Referee.
 * - Tracks a smoothed centre of play with a comfortable viewing pocket (~11-19m)
 *   and natural walk/jog/sprint gait (NO artificial repulsion ring around the ball).
 * - Takes a small 2.5-3.2m perpendicular sidestep only when a fast pass travels
 *   directly through his spot.
 * - Holds the diagonal corner/edge of the penalty area during box play and
 *   moves calmly to standard FIFA spots on set pieces.
 */
export function stepOfficials(
  st: OfficialsState,
  opts: {
    bxM: number;
    byM: number;
    L: number;
    W: number;
    viewFrame: number;
    fps: number;
    flip: boolean;
    /** X-position (screen-oriented metres) of the 2nd-last defender defending the right goal (x=L). */
    rightOffsideLineX: number;
    /** X-position (screen-oriented metres) of the 2nd-last defender defending the left goal (x=0). */
    leftOffsideLineX: number;
    /** Optional spot (foul / card / penalty) the referee jogs close to. */
    incidentSpot?: { x: number; y: number } | null;
    /** Optional active set-piece kind for standard FIFA positioning. */
    setPiece?: "corner" | "free_kick" | "penalty" | "goal_kick" | "kickoff" | null;
  },
): OfficialsState {
  const { bxM, byM, L, W, viewFrame, fps, flip, rightOffsideLineX, leftOffsideLineX, incidentSpot, setPiece } = opts;

  // Snap cleanly on initial frame, scrub/seek jumps (> 2.5s), or half-time end-change.
  const df = viewFrame - st.lastFrame;
  if (df === 0 && flip === st.lastFlip && st.lastFrame >= 0) return st;
  const dt = st.lastFrame < 0 || df < 0 || df > fps * 2.5 || flip !== st.lastFlip ? -1 : Math.min(0.25, df / Math.max(1, fps));

  // Smooth the centre of play (~1.1s time constant) so quick sideways passes don't jerk the ref.
  if (dt < 0) {
    st.playX = bxM;
    st.playY = byM;
    st.prevBx = bxM;
    st.prevBy = byM;
  } else {
    const alpha = Math.min(1, dt * 1.15);
    st.playX += (bxM - st.playX) * alpha;
    st.playY += (byM - st.playY) * alpha;
  }

  // Ball velocity (m/s) for passing-lane awareness.
  const bvx = dt > 0 ? (bxM - st.prevBx) / dt : 0;
  const bvy = dt > 0 ? (byM - st.prevBy) / dt : 0;
  const bSpd = Math.hypot(bvx, bvy);
  st.prevBx = bxM;
  st.prevBy = byM;

  // FIFA flexible diagonal: bottom-left (0.20L, 0.72W) <-> top-right (0.80L, 0.28W).
  const u = Math.max(0, Math.min(1, st.playX / L));
  const diagY = W * (0.72 - 0.44 * u);

  let targetRefX: number;
  let targetRefY: number;

  if (incidentSpot) {
    // Walk/jog up to ~4m from the foul/card spot to manage players.
    const dx = st.refX - incidentSpot.x;
    const dy = st.refY - incidentSpot.y;
    const d = Math.hypot(dx, dy) || 1;
    targetRefX = Math.max(4, Math.min(L - 4, incidentSpot.x + (dx / d) * 4.0));
    targetRefY = Math.max(4, Math.min(W - 4, incidentSpot.y + (dy / d) * 4.0));
  } else if (setPiece === "penalty") {
    // Outside the penalty area, off to the diagonal side of the penalty arc.
    const rightEnd = bxM > L * 0.5;
    targetRefX = rightEnd ? L - 19.5 : 19.5;
    targetRefY = rightEnd ? W * 0.34 : W * 0.66;
  } else if (setPiece === "corner") {
    // Edge of the penalty area on the opposite/diagonal side with clear view of goalmouth & AR.
    const rightEnd = bxM > L * 0.5;
    const topCorner = byM < W * 0.5;
    targetRefX = rightEnd ? L - 18.0 : 18.0;
    targetRefY = topCorner ? W * 0.68 : W * 0.32;
  } else if (setPiece === "goal_kick") {
    // Midfield third on the diagonal side, ready for the drop zone.
    const rightEnd = bxM > L * 0.5;
    targetRefX = rightEnd ? L * 0.58 : L * 0.42;
    targetRefY = rightEnd ? W * 0.44 : W * 0.56;
  } else if (setPiece === "kickoff") {
    targetRefX = L * 0.46;
    targetRefY = W * 0.60;
  } else {
    // Open play: stay slightly behind/inside play on the diagonal, keeping play between ref & AR.
    const inRightBox = st.playX > L - 18 && Math.abs(st.playY - W * 0.5) < 22;
    const inLeftBox = st.playX < 18 && Math.abs(st.playY - W * 0.5) < 22;
    if (inRightBox) {
      // Hold near the top-left corner/edge of the right penalty area.
      targetRefX = L - 19.5;
      targetRefY = W * 0.27;
    } else if (inLeftBox) {
      // Hold near the bottom-right corner/edge of the left penalty area.
      targetRefX = 19.5;
      targetRefY = W * 0.73;
    } else {
      // Trail ~10-14m behind/central of smoothed play along the flexible diagonal.
      const trailX = (0.5 - u) * 18.0;
      const idealX = Math.max(14, Math.min(L - 14, st.playX + trailX * 0.65));
      const idealY = Math.max(8, Math.min(W - 8, diagY * 0.68 + st.playY * 0.32));

      // Viewing-pocket deadzone: if already 10-20m from the ball and reasonably near the
      // diagonal pocket, hold calmly instead of micro-adjusting every frame.
      const curBallD = Math.hypot(st.refX - bxM, st.refY - byM);
      const curIdealD = Math.hypot(st.refX - idealX, st.refY - idealY);
      if (curBallD >= 9.5 && curBallD <= 21.0 && curIdealD < 7.5) {
        targetRefX = st.refX + (idealX - st.refX) * 0.25;
        targetRefY = st.refY + (idealY - st.refY) * 0.25;
      } else {
        targetRefX = idealX;
        targetRefY = idealY;
      }
    }

    // Passing-lane sidestep (ONLY if the ball is actually coming straight at the referee
    // or passes within 3.2m): step ~2.8m perpendicularly out of the lane—never flee 9.5m!
    const toRefX = st.refX - bxM;
    const toRefY = st.refY - byM;
    const distNow = Math.hypot(toRefX, toRefY);
    if (bSpd > 4.0 && distNow < 16.0) {
      const ux = bvx / bSpd;
      const uy = bvy / bSpd;
      const along = toRefX * ux + toRefY * uy;
      if (along > 0 && along < 14.0) {
        const perp = -toRefX * uy + toRefY * ux; // signed distance from ball ray
        if (Math.abs(perp) < 2.6) {
          const side = perp >= 0 ? 1 : -1;
          targetRefX = st.refX + -uy * side * 3.0;
          targetRefY = st.refY + ux * side * 3.0;
        }
      }
    } else if (distNow < 3.4) {
      // Gentle sidestep if play dribbles right onto his toes.
      const ang = distNow > 0.2 ? Math.atan2(toRefY, toRefX) : Math.atan2(diagY - byM, L * 0.5 - bxM);
      targetRefX = bxM + Math.cos(ang) * 4.2;
      targetRefY = byM + Math.sin(ang) * 4.2;
    }

    targetRefX = Math.max(5, Math.min(L - 5, targetRefX));
    targetRefY = Math.max(5, Math.min(W - 5, targetRefY));
  }

  // Linesman 1 (top-right): tracks deeper of right-side 2nd-last defender or ball, clamped [L/2 .. L-0.4].
  const targetAr1X = Math.max(L * 0.5, Math.min(L - 0.4, Math.max(rightOffsideLineX, bxM)));
  // Linesman 2 (bottom-left): tracks deeper of left-side 2nd-last defender or ball, clamped [0.4 .. L/2].
  const targetAr2X = Math.min(L * 0.5, Math.max(0.4, Math.min(leftOffsideLineX, bxM)));

  if (dt < 0) {
    st.refX = targetRefX;
    st.refY = targetRefY;
    st.ar1X = targetAr1X;
    st.ar2X = targetAr2X;
    st.refAngle = Math.atan2(byM - st.refY, bxM - st.refX);
  } else {
    // Natural referee gait: walk (<4m), jog (4-14m), sprint (>14m on counter-attacks).
    const rdx = targetRefX - st.refX;
    const rdy = targetRefY - st.refY;
    const rd = Math.hypot(rdx, rdy);
    const gaitSpeed = incidentSpot ? 5.2 : rd > 14 ? 6.8 : rd > 4.5 ? 4.2 : 2.1;
    const maxStep = gaitSpeed * dt;
    const step = Math.min(rd * Math.min(1, dt * 2.4), maxStep);
    if (rd > 0.12) {
      st.refX += (rdx / rd) * step;
      st.refY += (rdy / rd) * step;
    }
    // Smoothly turn to face the ball (or incident spot).
    const lookX = incidentSpot ? incidentSpot.x : bxM;
    const lookY = incidentSpot ? incidentSpot.y : byM;
    const wantAng = Math.atan2(lookY - st.refY, lookX - st.refX);
    let diff = wantAng - st.refAngle;
    while (diff > Math.PI) diff -= Math.PI * 2;
    while (diff < -Math.PI) diff += Math.PI * 2;
    st.refAngle += diff * Math.min(1, dt * 5.5);

    // Velocity-limited smooth sprint for both linesmen (max ~8.2 m/s).
    const arMax = 8.2 * dt;
    const move1 = targetAr1X - st.ar1X;
    st.ar1X += Math.sign(move1) * Math.min(Math.abs(move1) * Math.min(1, dt * 5.0), arMax);
    const move2 = targetAr2X - st.ar2X;
    st.ar2X += Math.sign(move2) * Math.min(Math.abs(move2) * Math.min(1, dt * 5.0), arMax);
  }
  st.lastFrame = viewFrame;
  st.lastFlip = flip;
  return st;
}

/**
 * Draws the main Referee (proper top-down official shoulders, charcoal/yellow kit,
 * whistle wave on calls) and 2 Assistant Referees patrolling the grass touchline
 * aprons with visible flags (raised high on offsides).
 */
export function drawOfficials(
  ctx: CanvasRenderingContext2D,
  st: OfficialsState,
  opts: {
    L: number;
    W: number;
    ox: number;
    oy: number;
    sx: number;
    sy: number;
    r: number;
    offsideSide: "right" | "left" | null;
    whistlePulse: number; // 0..1 when referee just blew for foul/card/penalty
  },
) {
  const { W, ox, oy, sx, sy, r, offsideSide, whistlePulse } = opts;
  // Officials are people the same size as the players, so they are drawn
  // at the players' size in every scale.
  const rr = r;

  ctx.save();

  // --- Main Referee ---
  const rx = ox + st.refX * sx;
  const ry = oy + st.refY * sy;

  // Expanding whistle ring when blowing for a foul, card, or penalty.
  if (whistlePulse > 0) {
    const ringR = rr * (1.2 + (1 - whistlePulse) * 2.4);
    ctx.beginPath();
    ctx.arc(rx, ry, ringR, 0, Math.PI * 2);
    ctx.strokeStyle = `rgba(253, 224, 71, ${(whistlePulse * 0.85).toFixed(2)})`;
    ctx.lineWidth = 2;
    ctx.stroke();
  }

  // Ground shadow
  ctx.beginPath();
  ctx.ellipse(rx + rr * 0.16, ry + rr * 0.22, rr * 1.05, rr * 0.82, 0, 0, Math.PI * 2);
  ctx.fillStyle = "rgba(0, 0, 0, 0.3)";
  ctx.fill();

  // Top-down official shoulders & neon-yellow trim
  ctx.save();
  ctx.translate(rx, ry);
  ctx.rotate(st.refAngle);
  ctx.beginPath();
  ctx.ellipse(0, 0, rr * 0.84, rr * 1.18, 0, 0, Math.PI * 2);
  ctx.fillStyle = "#181c24";
  ctx.fill();
  ctx.lineWidth = Math.max(1.5, rr * 0.24);
  ctx.strokeStyle = "#facc15";
  ctx.stroke();
  // Head dot
  ctx.beginPath();
  ctx.arc(rr * 0.34, 0, rr * 0.32, 0, Math.PI * 2);
  ctx.fillStyle = "#e2e8f0";
  ctx.fill();
  ctx.restore();

  // Crisp tiny "R" badge
  ctx.font = `800 ${Math.max(6, Math.round(rr * 0.98))}px system-ui, sans-serif`;
  ctx.fillStyle = "#fde047";
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  ctx.fillText("R", rx, ry + 0.4);

  // --- Two Assistant Referees patrolling outside top-right and bottom-left touchlines ---
  const arR = rr;
  const linesmen = [
    {
      x: ox + st.ar1X * sx,
      y: oy - Math.max(arR + 2.5, 1.55 * sy),
      faceAngle: Math.PI / 2, // facing down onto pitch
      flagUp: offsideSide === "right",
      flagDir: -1,
    },
    {
      x: ox + st.ar2X * sx,
      y: oy + W * sy + Math.max(arR + 2.5, 1.55 * sy),
      faceAngle: -Math.PI / 2, // facing up onto pitch
      flagUp: offsideSide === "left",
      flagDir: 1,
    },
  ];

  for (const ar of linesmen) {
    // Shadow
    ctx.beginPath();
    ctx.ellipse(ar.x + arR * 0.16, ar.y + arR * 0.22, arR * 1.05, arR * 0.82, 0, 0, Math.PI * 2);
    ctx.fillStyle = "rgba(0,0,0,0.28)";
    ctx.fill();

    // Shoulders
    ctx.save();
    ctx.translate(ar.x, ar.y);
    ctx.rotate(ar.faceAngle);
    ctx.beginPath();
    ctx.ellipse(0, 0, arR * 0.84, arR * 1.18, 0, 0, Math.PI * 2);
    ctx.fillStyle = "#181c24";
    ctx.fill();
    ctx.lineWidth = 1.4;
    ctx.strokeStyle = "#fb923c";
    ctx.stroke();
    ctx.beginPath();
    ctx.arc(arR * 0.34, 0, arR * 0.32, 0, Math.PI * 2);
    ctx.fillStyle = "#e2e8f0";
    ctx.fill();
    ctx.restore();

    // Linesman flag (always visible; extends boldly & flashes when raised for offside!)
    const poleLen = ar.flagUp ? Math.max(11, arR * 2.1) : Math.max(6, arR * 1.15);
    const fx0 = ar.x + arR * 0.85;
    const fy0 = ar.y;
    const fx1 = ar.flagUp ? fx0 + poleLen * 0.45 : fx0 + poleLen * 0.75;
    const fy1 = ar.flagUp ? fy0 + ar.flagDir * poleLen * 0.85 : fy0 + ar.flagDir * 2;
    ctx.strokeStyle = "#f8fafc";
    ctx.lineWidth = 1.3;
    ctx.beginPath();
    ctx.moveTo(fx0, fy0);
    ctx.lineTo(fx1, fy1);
    ctx.stroke();

    const fw = ar.flagUp ? 8.5 : 5.5;
    const fh = ar.flagUp ? 5.5 : 3.8;
    ctx.fillStyle = ar.flagUp ? "#facc15" : "#fb923c";
    ctx.fillRect(fx1, fy1 - fh / 2, fw, fh);
    ctx.fillStyle = "#f97316";
    ctx.fillRect(fx1 + fw / 2, fy1 - fh / 2, fw / 2, fh / 2);
    if (ar.flagUp) {
      ctx.beginPath();
      ctx.arc(ar.x, ar.y, arR * 1.9, 0, Math.PI * 2);
      ctx.strokeStyle = "rgba(250, 204, 21, 0.75)";
      ctx.lineWidth = 1.6;
      ctx.stroke();
    }
  }
  ctx.restore();
}

export interface PitchFx {
  /** Floating card above booked / sent-off player. */
  card?: { x: number; y: number; kind: "yellow" | "red"; progress: number } | null;
  /** Expanding club-colour celebration shockwave + sparkles at goalmouth. */
  goal?: { side: 0 | 1; colour: string; scorer?: { x: number; y: number } | null; progress: number } | null;
  /** VAR check pulsing box over penalty area or disallowed strike flash. */
  varBox?: { side: 0 | 1; disallowed: boolean; progress: number } | null;
  /** Penalty spotlight vignette & 12-yard target ring. */
  penalty?: { side: 0 | 1; progress: number } | null;
  /** Woodwork metallic spark burst at the goalmouth. */
  woodwork?: { side: 0 | 1; progress: number } | null;
  /** Goalkeeper save glove shockwave ring. */
  save?: { x: number; y: number; progress: number } | null;
  /** Free-kick 9.15m dashed white vanishing-spray arc. */
  freeKick?: { bx: number; by: number; goalX: number; goalY: number; progress: number } | null;
}

/**
 * Renders crisp, broadcast-grade 2D match animations on top of the pitch.
 */
export function drawMatchEffects(
  ctx: CanvasRenderingContext2D,
  cssW: number,
  cssH: number,
  L: number,
  W: number,
  r: number,
  fx: PitchFx,
) {
  const { sx, sy, ox, oy } = pxScale(cssW, cssH, L, W);
  const pw = L * sx;
  const ph = W * sy;
  const cy = oy + ph / 2;

  ctx.save();

  // 1. Penalty spotlight vignette + pulsing 12-yard spot ring
  if (fx.penalty) {
    const p = fx.penalty.progress;
    const spotX = fx.penalty.side === 0 ? ox + 11 * sx : ox + pw - 11 * sx;
    const pulse = 0.5 + 0.5 * Math.sin(p * Math.PI * 6);
    const rad = Math.max(cssW, cssH) * 0.36;
    const grad = ctx.createRadialGradient(spotX, cy, r * 3, spotX, cy, rad);
    grad.addColorStop(0, "rgba(0,0,0,0)");
    grad.addColorStop(1, "rgba(5, 12, 18, 0.38)");
    ctx.fillStyle = grad;
    ctx.fillRect(0, 0, cssW, cssH);

    ctx.beginPath();
    ctx.arc(spotX, cy, r * (1.2 + pulse * 0.9), 0, Math.PI * 2);
    ctx.strokeStyle = `rgba(250, 204, 21, ${(0.85 - pulse * 0.35).toFixed(2)})`;
    ctx.lineWidth = 2.2;
    ctx.stroke();
  }

  // 2. Free-kick 9.15m vanishing-spray arc in front of the ball
  if (fx.freeKick) {
    const { bx, by, goalX, goalY, progress } = fx.freeKick;
    const ang = Math.atan2(goalY - by, goalX - bx);
    const alpha = Math.max(0, 1 - progress) * 0.72;
    ctx.save();
    ctx.strokeStyle = `rgba(255, 255, 255, ${alpha.toFixed(2)})`;
    ctx.lineWidth = 1.8;
    ctx.setLineDash([4, 4]);
    ctx.beginPath();
    ctx.ellipse(bx, by, 9.15 * sx, 9.15 * sy, 0, ang - 0.55, ang + 0.55);
    ctx.stroke();
    ctx.restore();
  }

  // 3. Goal celebration shockwave rings + sparkle burst at goalmouth
  if (fx.goal) {
    const { side, colour, scorer, progress } = fx.goal;
    const gx = side === 0 ? ox : ox + pw;
    const fade = Math.max(0, 1 - progress);
    for (let ring = 0; ring < 2; ring++) {
      const rp = Math.max(0, progress - ring * 0.14);
      if (rp <= 0 || rp >= 1) continue;
      const rad = (4 + rp * 22) * sx;
      ctx.beginPath();
      ctx.arc(gx, cy, rad, 0, Math.PI * 2);
      ctx.strokeStyle = ring === 0 ? colour : "#fde047";
      ctx.globalAlpha = (1 - rp) * 0.65;
      ctx.lineWidth = Math.max(2, 4.5 * (1 - rp));
      ctx.stroke();
    }
    // Sparkle particles bursting into the pitch from the net
    const dir = side === 0 ? 1 : -1;
    for (let i = 0; i < 14; i++) {
      const spread = ((i / 13) - 0.5) * 1.9;
      const speed = 0.65 + (i % 4) * 0.25;
      const distPx = progress * speed * 14 * sx;
      const px = gx + dir * Math.cos(spread) * distPx;
      const py = cy + Math.sin(spread) * distPx;
      ctx.globalAlpha = fade * 0.9;
      ctx.fillStyle = i % 3 === 0 ? "#fde047" : i % 3 === 1 ? "#ffffff" : colour;
      ctx.beginPath();
      ctx.arc(px, py, Math.max(1.5, r * 0.28 * fade), 0, Math.PI * 2);
      ctx.fill();
    }
    if (scorer) {
      ctx.globalAlpha = fade * 0.85;
      ctx.beginPath();
      ctx.arc(scorer.x, scorer.y, r * (1.5 + progress * 1.1), 0, Math.PI * 2);
      ctx.strokeStyle = "#fde047";
      ctx.lineWidth = 2.4;
      ctx.stroke();
    }
    ctx.globalAlpha = 1;
  }

  // 4. Woodwork gold spark burst
  if (fx.woodwork) {
    const { side, progress } = fx.woodwork;
    const gx = side === 0 ? ox : ox + pw;
    const fade = Math.max(0, 1 - progress);
    const dir = side === 0 ? 1 : -1;
    ctx.strokeStyle = `rgba(253, 224, 71, ${(fade * 0.95).toFixed(2)})`;
    ctx.lineWidth = 2;
    for (let i = 0; i < 10; i++) {
      const ang = ((i / 9) - 0.5) * 2.2;
      const r0 = progress * 5 * sx;
      const r1 = (progress * 11 + 2.5) * sx;
      ctx.beginPath();
      ctx.moveTo(gx + dir * Math.cos(ang) * r0, cy + Math.sin(ang) * r0);
      ctx.lineTo(gx + dir * Math.cos(ang) * r1, cy + Math.sin(ang) * r1);
      ctx.stroke();
    }
  }

  // 5. Save goalkeeper glove shockwave ring
  if (fx.save) {
    const { x, y, progress } = fx.save;
    const fade = Math.max(0, 1 - progress);
    ctx.beginPath();
    ctx.arc(x, y, r * (1.2 + progress * 2.4), 0, Math.PI * 2);
    ctx.strokeStyle = `rgba(56, 189, 248, ${(fade * 0.88).toFixed(2)})`;
    ctx.lineWidth = Math.max(1.6, 3.2 * fade);
    ctx.stroke();
  }

  // 6. VAR Review pulsing box over the penalty area / Disallowed red strike
  if (fx.varBox) {
    const { side, disallowed, progress } = fx.varBox;
    const boxD = 16.5 * sx;
    const boxW = 40.3 * sy;
    const bx0 = side === 0 ? ox : ox + pw - boxD;
    const by0 = cy - boxW / 2;
    const pulse = 0.55 + 0.45 * Math.sin(progress * Math.PI * 8);

    ctx.fillStyle = disallowed ? `rgba(239, 68, 68, ${(0.18 * (1 - progress * 0.5)).toFixed(2)})` : `rgba(139, 92, 246, ${(0.14 * pulse).toFixed(2)})`;
    ctx.fillRect(bx0, by0, boxD, boxW);
    ctx.strokeStyle = disallowed ? "#ef4444" : "#a78bfa";
    ctx.lineWidth = 2.4;
    ctx.setLineDash([7, 5]);
    ctx.strokeRect(bx0, by0, boxD, boxW);
    ctx.setLineDash([]);

    const label = disallowed ? "✖ NO GOAL — VAR" : "📺 VAR CHECK";
    const fs = Math.max(10, Math.round(r * 1.15));
    ctx.font = `800 ${fs}px system-ui, sans-serif`;
    const tw = ctx.measureText(label).width + 14;
    const lx = bx0 + boxD / 2 - tw / 2;
    const ly = by0 + 8;
    ctx.fillStyle = disallowed ? "rgba(185, 28, 28, 0.92)" : "rgba(76, 29, 149, 0.92)";
    ctx.fillRect(lx, ly, tw, fs + 8);
    ctx.fillStyle = "#ffffff";
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText(label, bx0 + boxD / 2, ly + (fs + 8) / 2 + 0.5);
  }

  // 7. Floating Yellow / Red Card animation directly above the player!
  if (fx.card) {
    const { x, y, kind, progress } = fx.card;
    const fade = progress > 0.72 ? Math.max(0, (1 - progress) / 0.28) : 1;
    const rise = Math.min(1, progress * 3.5);
    const cardW = Math.max(11, r * 1.25);
    const cardH = cardW * 1.42;
    const cx = x;
    const cyCard = y - r * (1.8 + rise * 1.1);

    // Expanding red shock ring for sending-off
    if (kind === "red") {
      ctx.beginPath();
      ctx.arc(x, y, r * (1.3 + progress * 2.6), 0, Math.PI * 2);
      ctx.strokeStyle = `rgba(239, 68, 68, ${((1 - progress) * 0.9).toFixed(2)})`;
      ctx.lineWidth = 2.6;
      ctx.stroke();
    }

    ctx.save();
    ctx.globalAlpha = fade;
    ctx.translate(cx, cyCard);
    ctx.rotate(Math.sin(progress * Math.PI * 4) * 0.12 - 0.14);
    ctx.shadowColor = "rgba(0,0,0,0.55)";
    ctx.shadowBlur = 6;
    ctx.fillStyle = kind === "red" ? "#ef4444" : "#facc15";
    ctx.strokeStyle = "#ffffff";
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    ctx.roundRect(-cardW / 2, -cardH / 2, cardW, cardH, 2.5);
    ctx.fill();
    ctx.stroke();
    ctx.restore();
  }

  ctx.restore();
}

/**
 * Draws dashed defensive line heights for both sides when Tactical Overlay is on.
 */
export function drawTacticalLines(
  ctx: CanvasRenderingContext2D,
  homeLineX: number | null,
  awayLineX: number | null,
  oy: number,
  ph: number,
  homeColor: string,
  awayColor: string,
) {
  ctx.save();
  ctx.setLineDash([5, 5]);
  ctx.lineWidth = 1.6;
  ctx.globalAlpha = 0.65;
  if (homeLineX !== null) {
    ctx.strokeStyle = homeColor;
    ctx.beginPath();
    ctx.moveTo(homeLineX, oy + 2);
    ctx.lineTo(homeLineX, oy + ph - 2);
    ctx.stroke();
  }
  if (awayLineX !== null) {
    ctx.strokeStyle = awayColor;
    ctx.beginPath();
    ctx.moveTo(awayLineX, oy + 2);
    ctx.lineTo(awayLineX, oy + ph - 2);
    ctx.stroke();
  }
  ctx.restore();
}
