/**
 * The offside line in a replay: a dashed line across the pitch where the
 * second-last defender (or the ball) was when the pass was played, and a
 * ring round the player who was flagged. While the replay is at the pass,
 * a faint marker also shows where he stood then.
 */
export function drawOffsideLine(
  ctx: CanvasRenderingContext2D,
  x: number,
  height: number,
  r: number,
  man: { x: number; y: number } | null,
  thenX: number | null,
  atPass: boolean,
) {
  ctx.save();
  ctx.setLineDash([8, 6]);
  ctx.lineWidth = Math.max(2, r / 3);
  ctx.strokeStyle = "rgba(255, 214, 10, 0.95)";
  ctx.beginPath();
  ctx.moveTo(x, 0);
  ctx.lineTo(x, height);
  ctx.stroke();
  ctx.setLineDash([]);
  if (thenX !== null && atPass) {
    // How far beyond the line he was when the ball was played.
    ctx.fillStyle = "rgba(255, 80, 80, 0.25)";
    ctx.fillRect(Math.min(x, thenX), 0, Math.abs(thenX - x), height);
  }
  if (man) {
    ctx.beginPath();
    ctx.arc(man.x, man.y, r * 1.9, 0, Math.PI * 2);
    ctx.strokeStyle = "rgba(255, 80, 80, 0.95)";
    ctx.lineWidth = Math.max(2, r / 3);
    ctx.stroke();
  }
  ctx.font = `700 ${Math.max(10, Math.round(r * 1.1))}px system-ui, sans-serif`;
  ctx.fillStyle = "rgba(255, 214, 10, 0.95)";
  ctx.textAlign = "center";
  ctx.textBaseline = "top";
  ctx.fillText("OFFSIDE LINE", x, 18);
  ctx.restore();
}
