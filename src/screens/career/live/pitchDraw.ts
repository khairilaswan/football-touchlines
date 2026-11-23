/**
 * The 2D pitch. The canvas has a margin beyond each goal line so the goals,
 * with their nets, sit in the picture rather than being cut off.
 */

/** Margin beyond each goal line, in metres. A goal is 2.44 m deep. */
export const PAD = 3.5;
const GOAL_DEPTH = 2.44;
const GOAL_WIDTH = 7.32;

/** Largest canvas that fits in the box, keeping the proportions of pitch plus margins. */
export function fitPitch(maxW: number, maxH: number, L: number, W: number) {
  const total = L + 2 * PAD;
  const cssW = Math.floor(Math.min(maxW, (maxH * total) / W));
  const cssH = Math.floor((cssW * W) / total);
  return { cssW, cssH };
}

/** Maps metres on the pitch to canvas pixels. */
export function pxScale(cssW: number, cssH: number, L: number, W: number) {
  const sx = cssW / (L + 2 * PAD);
  const sy = cssH / W;
  return { sx, sy, ox: PAD * sx };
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
 * Draws the pitch, its goals, and any nets that are moving. A still pitch
 * is drawn once into a picture of its own and copied after that, so the
 * match view only draws the players and ball each frame.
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
  const { sx, sy, ox } = pxScale(cssW, cssH, L, W);
  const pw = L * sx,
    ph = W * sy;
  // The surround behind the goals, so white goals show on any theme.
  ctx.fillStyle = "#14261b";
  ctx.fillRect(0, 0, cssW, cssH);
  // Turf, in stripes across the pitch.
  for (let i = 0; i < 12; i++) {
    ctx.fillStyle = i % 2 ? "#2f7d43" : "#348a4a";
    ctx.fillRect(ox + (i * pw) / 12, 0, pw / 12 + 1, ph);
  }
  ctx.strokeStyle = "rgba(255,255,255,0.85)";
  ctx.lineWidth = Math.max(1, cssW / 500);
  ctx.strokeRect(ox, 0.5, pw, ph - 1);
  ctx.beginPath();
  ctx.moveTo(ox + pw / 2, 0);
  ctx.lineTo(ox + pw / 2, ph);
  ctx.stroke();
  ctx.beginPath();
  ctx.ellipse(ox + pw / 2, ph / 2, 9.15 * sx, 9.15 * sy, 0, 0, Math.PI * 2);
  ctx.stroke();
  const box = (x0: number, dir: number) => {
    const boxW = 40.3 * sy,
      boxD = 16.5 * sx,
      sixW = 18.3 * sy,
      sixD = 5.5 * sx;
    ctx.strokeRect(dir > 0 ? x0 : x0 - boxD, ph / 2 - boxW / 2, boxD, boxW);
    ctx.strokeRect(dir > 0 ? x0 : x0 - sixD, ph / 2 - sixW / 2, sixD, sixW);
    // Penalty spot, 11 m out, and the arc of 9.15 m around it outside the box.
    const spotX = x0 + dir * 11 * sx;
    ctx.beginPath();
    ctx.arc(spotX, ph / 2, Math.max(1.6, 0.3 * sx), 0, Math.PI * 2);
    ctx.fillStyle = "rgba(255,255,255,0.85)";
    ctx.fill();
    // The arc meets the box edge where cos(a) = (16.5 - 11) / 9.15.
    const a = Math.acos(5.5 / 9.15);
    ctx.beginPath();
    ctx.ellipse(spotX, ph / 2, 9.15 * sx, 9.15 * sy, 0, dir > 0 ? -a : Math.PI - a, dir > 0 ? a : Math.PI + a);
    ctx.stroke();
  };
  box(ox, 1);
  box(ox + pw, -1);
  // Centre spot.
  ctx.beginPath();
  ctx.arc(ox + pw / 2, ph / 2, Math.max(1.6, 0.3 * sx), 0, Math.PI * 2);
  ctx.fillStyle = "rgba(255,255,255,0.85)";
  ctx.fill();
  // Corner arcs, 1 m radius, a quarter circle into the pitch at each flag.
  const r = 1;
  for (const [cx, cy, start] of [
    [ox, 0, 0],
    [ox + pw, 0, Math.PI / 2],
    [ox + pw, ph, Math.PI],
    [ox, ph, (3 * Math.PI) / 2],
  ] as const) {
    ctx.beginPath();
    ctx.ellipse(cx, cy, Math.max(r * sx, 7), Math.max(r * sy, 7), 0, start, start + Math.PI / 2);
    ctx.stroke();
  }
  // Goals: white posts and bar, a netted back that bulges when the ball goes in.
  for (const side of [0, 1] as const) {
    const amp = nets.filter((n) => n.side === side).reduce((m, n) => Math.max(m, n.amp), 0);
    drawGoal(ctx, side === 0 ? ox : ox + pw, side === 0 ? -1 : 1, sx, sy, ph, amp);
  }
}

function drawGoal(ctx: CanvasRenderingContext2D, line: number, dir: number, sx: number, sy: number, ph: number, amp: number) {
  // dir points out of the pitch, behind the goal line.
  const half = (GOAL_WIDTH / 2) * sy;
  const top = ph / 2 - half,
    bottom = ph / 2 + half;
  const depth = GOAL_DEPTH * sx;
  const rows = 6,
    cols = 8;
  const bulge = amp * 1.2 * sx;
  const at = (i: number, j: number) => {
    const u = (j / cols) * 2 - 1; // -1..1 across the mouth
    const v = i / rows; // 0 at the line, 1 at the back
    const x = line + dir * depth * v + dir * bulge * Math.sin(Math.PI * v) * (1 - u * u);
    const y = ph / 2 + u * half;
    return [x, y] as const;
  };
  ctx.save();
  // Back and sides of the net.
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
  // Posts and bar.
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

/**
 * The nets that are still moving at `viewFrame`. Each goal is put in the
 * goal its ball went into, by where the ball was at that moment.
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
};

/** How long, in match seconds, the bubbles stay by the players after a shout. */
export const SHOUT_SHOW_SECONDS = 5 * 60;

/**
 * A small speech bubble above and to the right of a player at (x, y) with
 * radius r, holding the shout's symbol. `alpha` fades it out.
 */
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

/**
 * A speech bubble with a short line by a player at (x, y), kept inside the
 * canvas width `maxW`.
 */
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
 * Draws weather, turf wear, corner flags, perimeter ad boards, and floodlight
 * corner glow over the 2D pitch so every matchday has its own visual mood.
 */
export function drawPitchAtmosphere(
  ctx: CanvasRenderingContext2D,
  cssW: number,
  cssH: number,
  L: number,
  W: number,
  opts: { weather?: string; pitch?: number; evening?: boolean; tick: number },
) {
  const { sx, sy, ox } = pxScale(cssW, cssH, L, W);
  const pw = L * sx;
  const ph = W * sy;
  const weather = (opts.weather ?? "clear").toLowerCase();
  const pitch = opts.pitch ?? 75;

  ctx.save();
  // Wet or worn pitch tint.
  if (weather === "rain") {
    ctx.fillStyle = "rgba(10, 32, 24, 0.16)";
    ctx.fillRect(ox, 0, pw, ph);
  } else if (weather === "snow") {
    ctx.fillStyle = "rgba(235, 245, 255, 0.22)";
    ctx.fillRect(ox, 0, pw, ph);
  } else if (pitch < 55) {
    ctx.fillStyle = `rgba(92, 68, 36, ${((55 - pitch) / 140).toFixed(2)})`;
    ctx.fillRect(ox, 0, pw, ph);
  }

  // Subtle perimeter advertising boards along top & bottom touchlines.
  const boardH = Math.max(2, Math.min(4, sy * 0.45));
  for (let i = 0; i < 10; i++) {
    ctx.fillStyle = i % 2 === 0 ? "rgba(248, 250, 252, 0.28)" : "rgba(56, 189, 248, 0.26)";
    const bx = ox + (i * pw) / 10 + 3;
    const bw = pw / 10 - 6;
    ctx.fillRect(bx, 1, bw, boardH);
    ctx.fillRect(bx, ph - boardH - 1, bw, boardH);
  }

  // Corner flags.
  const flagLen = Math.max(5, sx * 0.9);
  for (const [fx, fy, dx, dy] of [
    [ox, 0, -1, 1],
    [ox + pw, 0, 1, 1],
    [ox, ph, -1, -1],
    [ox + pw, ph, 1, -1],
  ] as const) {
    ctx.strokeStyle = "#f8fafc";
    ctx.lineWidth = 1.3;
    ctx.beginPath();
    ctx.moveTo(fx, fy);
    ctx.lineTo(fx + dx * 2, fy + dy * 2);
    ctx.stroke();
    ctx.fillStyle = "#f97316";
    ctx.beginPath();
    ctx.moveTo(fx + dx * 2, fy + dy * 2);
    ctx.lineTo(fx + dx * (2 + flagLen * 0.7), fy + dy * 3.5);
    ctx.lineTo(fx + dx * 2, fy + dy * (2 + flagLen * 0.55));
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
    energy: number;
    diving: boolean;
    label?: string | null;
  },
) {
  const { x, y, r, angle, fill, edge, inkColor, number, isCarrier, energy, diving, label } = opts;
  ctx.save();

  // Possession halo under the ball carrier.
  if (isCarrier) {
    ctx.beginPath();
    ctx.arc(x, y, r * 1.48, 0, Math.PI * 2);
    ctx.strokeStyle = "rgba(250, 204, 21, 0.88)";
    ctx.lineWidth = Math.max(1.8, r * 0.24);
    ctx.stroke();
  }

  // Tiredness stamina arc (shown when energy drops below 68%).
  if (energy < 0.68) {
    const col = energy < 0.35 ? "#ef4444" : "#f59e0b";
    ctx.beginPath();
    ctx.arc(x, y, r * 1.24, -Math.PI / 2, -Math.PI / 2 + Math.PI * 2 * Math.max(0.06, energy));
    ctx.strokeStyle = col;
    ctx.lineWidth = Math.max(1.5, r * 0.2);
    ctx.stroke();
  }

  // Ground shadow.
  ctx.beginPath();
  ctx.ellipse(x + r * 0.16, y + r * 0.22, r * 1.05, r * 0.82, 0, 0, Math.PI * 2);
  ctx.fillStyle = "rgba(0, 0, 0, 0.28)";
  ctx.fill();

  // Rotated top-down shoulders & torso.
  ctx.save();
  ctx.translate(x, y);
  ctx.rotate(angle);
  if (diving) {
    // Outstretched diving goalkeeper gloves!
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
  // Subtle front-facing head dot so facing direction is unmistakable.
  ctx.beginPath();
  ctx.arc(r * 0.34, 0, r * 0.32, 0, Math.PI * 2);
  ctx.fillStyle = "rgba(18, 18, 22, 0.42)";
  ctx.fill();
  ctx.restore();

  // Shirt number.
  ctx.font = `700 ${Math.round(r * 0.98)}px system-ui, sans-serif`;
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  ctx.fillStyle = inkColor;
  ctx.fillText(String(number), x, y + 0.5);

  // Optional surname label beneath token.
  if (label) {
    const fs = Math.max(9, Math.round(r * 0.95));
    ctx.font = `600 ${fs}px system-ui, sans-serif`;
    const tw = ctx.measureText(label).width;
    const py = y + r + fs * 0.72;
    ctx.fillStyle = "rgba(10, 18, 14, 0.72)";
    ctx.fillRect(x - tw / 2 - 3, py - fs * 0.56, tw + 6, fs * 1.12);
    ctx.fillStyle = isCarrier ? "#fde047" : "#f8fafc";
    ctx.fillText(label, x, py);
  }
  ctx.restore();
}

/**
 * Draws the match referee tracking play at a realistic diagonal offset plus
 * two assistant referees patrolling the touchlines (flag up on offsides).
 */
export function drawOfficials(
  ctx: CanvasRenderingContext2D,
  bxM: number,
  byM: number,
  L: number,
  W: number,
  ox: number,
  sx: number,
  sy: number,
  r: number,
  offsideFlag: boolean,
) {
  ctx.save();
  // Main referee keeps a diagonal 9-11m offset from the ball.
  const refX = ox + Math.max(4, Math.min(L - 4, bxM + (bxM > L / 2 ? -9.5 : 9.5))) * sx;
  const refY = Math.max(6, Math.min(W - 6, byM + (byM > W / 2 ? -8.5 : 8.5))) * sy;
  const rr = Math.max(4.5, r * 0.72);
  ctx.beginPath();
  ctx.arc(refX, refY, rr, 0, Math.PI * 2);
  ctx.fillStyle = "#111827";
  ctx.fill();
  ctx.strokeStyle = "#fde047";
  ctx.lineWidth = 1.5;
  ctx.stroke();

  // Assistant referees along top-right and bottom-left halves.
  const ar1x = ox + Math.max(L * 0.5, Math.min(L - 1, bxM)) * sx;
  const ar2x = ox + Math.min(L * 0.5, Math.max(1, bxM)) * sx;
  for (const [ax, ay, flag] of [
    [ar1x, 4, offsideFlag && bxM > L * 0.5],
    [ar2x, W * sy - 4, offsideFlag && bxM <= L * 0.5],
  ] as const) {
    ctx.beginPath();
    ctx.arc(ax, ay, rr * 0.75, 0, Math.PI * 2);
    ctx.fillStyle = "#111827";
    ctx.fill();
    ctx.strokeStyle = "#fb923c";
    ctx.lineWidth = 1.2;
    ctx.stroke();
    if (flag) {
      ctx.fillStyle = "#f97316";
      ctx.fillRect(ax + 3, ay - 6, 7, 5);
    }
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
  cssH: number,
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
    ctx.moveTo(homeLineX, 4);
    ctx.lineTo(homeLineX, cssH - 4);
    ctx.stroke();
  }
  if (awayLineX !== null) {
    ctx.strokeStyle = awayColor;
    ctx.beginPath();
    ctx.moveTo(awayLineX, 4);
    ctx.lineTo(awayLineX, cssH - 4);
    ctx.stroke();
  }
  ctx.restore();
}

