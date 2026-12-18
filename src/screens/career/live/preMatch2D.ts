import type { LiveStart } from "../../../types";
import { ink } from "../MatchScreen";
import { resolveAwayKit } from "./kitColors";
import {
  drawDugouts,
  drawPitch,
  drawPitchAtmosphere,
  drawPlayer2D,
  fitPitch,
  pxScale,
  type BenchSide,
} from "./pitchDraw";
import { compute2DWalkoutFrame, type PreMatchStage } from "./preMatchSequence";

/**
 * Renders the 2D pitch canvas during `broadcast_lineups` (atmospheric empty pitch
 * with subtle stadium floodlight sweep) and `walkout` (tunnel walkout -> halfway
 * line-up -> team huddles + 3 match officials).
 */
export function drawPreMatch2DCanvas(
  ctx: CanvasRenderingContext2D,
  canvasEl: HTMLCanvasElement,
  box: { w: number; h: number },
  start: LiveStart,
  stage: Extract<PreMatchStage, "broadcast_lineups" | "walkout">,
  elapsedSec: number,
  scaleView: "broadcast" | "realistic",
) {
  const L = start.pitch_length;
  const W = start.pitch_width;
  const { cssW, cssH } = fitPitch(Math.max(200, box.w), Math.max(120, box.h), L, W);
  const dpr = window.devicePixelRatio || 1;
  if (canvasEl.width !== Math.round(cssW * dpr) || canvasEl.height !== Math.round(cssH * dpr)) {
    canvasEl.width = Math.round(cssW * dpr);
    canvasEl.height = Math.round(cssH * dpr);
    canvasEl.style.width = `${cssW}px`;
    canvasEl.style.height = `${cssH}px`;
  }
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

  const { sx, sy, ox, oy } = pxScale(cssW, cssH, L, W);
  const uiR = Math.max(6, 1.25 * sx);
  const r = scaleView === "realistic" ? Math.max(4.5, 0.8 * sx) : uiR;
  const tick = Math.floor(elapsedSec * 10);

  drawPitch(ctx, cssW, cssH, L, W, []);
  drawPitchAtmosphere(ctx, cssW, cssH, L, W, {
    weather: String(start.weather),
    pitch: start.conditions?.pitch ?? 75,
    evening: start.atmosphere === "electric" || start.atmosphere === "cauldron",
    tick,
  });

  const awayKit = resolveAwayKit(start.home.kit_primary, start.away.kit_primary, start.away.kit_secondary);
  const homeBench: BenchSide = {
    team: 0,
    colour: start.home.kit_primary,
    edge: start.home.kit_secondary,
    short: start.home.short_name,
    seated: start.home.bench.length,
    manager: !(start.side === 0 && start.touchline_ban),
    pose: "idle",
    poseAge: 0,
    jump: 0,
  };
  const awayBench: BenchSide = {
    team: 1,
    colour: awayKit.primary,
    edge: awayKit.secondary,
    short: start.away.short_name,
    seated: start.away.bench.length,
    manager: !(start.side === 1 && start.touchline_ban),
    pose: "idle",
    poseAge: 0,
    jump: 0,
  };

  drawDugouts(ctx, cssW, cssH, L, W, {
    sides: [homeBench, awayBench],
    warmingSubs: [],
    board: null,
    physio: null,
    tick,
    r,
  });

  // Subtle stadium tunnel awning on the bottom-center apron
  const tunnelX = ox + (L / 2) * sx;
  const tunnelY = oy + (W + 2.4) * sy;
  const tunnelW = Math.max(16, 4.6 * sx);
  const tunnelH = Math.max(10, 2.2 * sy);
  ctx.save();
  ctx.fillStyle = "rgba(10, 16, 28, 0.78)";
  ctx.strokeStyle = "rgba(255, 255, 255, 0.34)";
  ctx.lineWidth = 1.1;
  ctx.fillRect(tunnelX - tunnelW / 2, tunnelY - tunnelH / 2, tunnelW, tunnelH);
  ctx.strokeRect(tunnelX - tunnelW / 2, tunnelY - tunnelH / 2, tunnelW, tunnelH);
  ctx.restore();

  if (stage === "broadcast_lineups") {
    // Gentle animated stadium light sweep over the empty turf behind floating V4 cards
    const sweepX = ((elapsedSec * 0.14) % 1.4 - 0.2) * cssW;
    ctx.save();
    const grad = ctx.createLinearGradient(sweepX - cssW * 0.22, 0, sweepX + cssW * 0.22, cssH);
    grad.addColorStop(0, "rgba(255, 255, 255, 0)");
    grad.addColorStop(0.5, "rgba(212, 255, 0, 0.06)");
    grad.addColorStop(1, "rgba(255, 255, 255, 0)");
    ctx.fillStyle = grad;
    ctx.fillRect(0, 0, cssW, cssH);
    ctx.restore();
    return;
  }

  // Stage === "walkout": 2D tunnel walkout -> halfway line-up -> team huddles
  const frame2D = compute2DWalkoutFrame(L, W, elapsedSec);

  if (frame2D.beat === "huddle") {
    const drawHuddleRing = (hx: number, hy: number, color: string) => {
      ctx.save();
      const pulse = 1 + 0.06 * Math.sin(elapsedSec * 5.2);
      ctx.beginPath();
      ctx.ellipse(ox + hx * sx, oy + hy * sy, 3.8 * sx * pulse, 3.8 * sy * pulse, 0, 0, Math.PI * 2);
      ctx.fillStyle = `${color}22`;
      ctx.fill();
      ctx.strokeStyle = `${color}aa`;
      ctx.lineWidth = 1.6;
      ctx.setLineDash([4, 3]);
      ctx.stroke();
      ctx.restore();
    };
    drawHuddleRing(L * 0.34, W * 0.5, start.home.kit_primary);
    drawHuddleRing(L * 0.66, W * 0.5, awayKit.primary);
  }

  // Draw the 3 match officials (referee + 2 assistants)
  frame2D.officials.forEach((off, k) => {
    const bob = off.stride > 0 ? Math.abs(Math.sin(off.stride)) * 0.12 : 0;
    const x = ox + off.xm * sx;
    const y = oy + off.ym * sy;
    ctx.save();
    ctx.beginPath();
    ctx.arc(x, y, Math.max(4.5, r * 0.78), 0, Math.PI * 2);
    ctx.fillStyle = k === 1 ? "#facc15" : "#fde047";
    ctx.fill();
    ctx.lineWidth = 1.5;
    ctx.strokeStyle = "#111827";
    ctx.stroke();
    // Subtle shoulder / direction pip
    ctx.beginPath();
    ctx.arc(x + Math.cos(off.facing) * r * 0.45, y + Math.sin(off.facing) * r * 0.45 - bob * 2, 1.5, 0, Math.PI * 2);
    ctx.fillStyle = "#111827";
    ctx.fill();
    ctx.restore();
  });

  // Draw all 22 starters emerging from tunnel -> lining up -> huddling
  for (let i = 0; i < frame2D.players.length; i++) {
    const actor = frame2D.players[i];
    const team = i < 11 ? 0 : 1;
    const idx = i % 11;
    const sheet = team === 0 ? start.home : start.away;
    const player = sheet.starters[idx];
    const isGk = player?.natural_position === "GK";
    const fill = isGk
      ? team === 0
        ? "#0ea5e9"
        : "#f59e0b"
      : team === 0
        ? start.home.kit_primary
        : awayKit.primary;
    const edge = isGk
      ? "#f8fafc"
      : team === 0
        ? start.home.kit_secondary
        : awayKit.secondary;

    const bobY = actor.stride > 0 ? Math.abs(Math.sin(actor.stride)) * 0.22 : 0;
    drawPlayer2D(ctx, {
      x: ox + actor.xm * sx,
      y: oy + actor.ym * sy - bobY * sy,
      r,
      angle: actor.facing,
      fill,
      edge,
      inkColor: ink(fill),
      number: player?.number ?? idx + 1,
      isCarrier: false,
      fitness: player?.condition ?? 1,
      energy: 1,
      diving: false,
    });
  }
}
