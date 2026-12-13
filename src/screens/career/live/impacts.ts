import type { MatchMove } from "../../../types";
import { moveFrame } from "./tracking";

export interface NetHit {
  side: 0 | 1;
  depth: number;
  across: number;
  height: number;
  age: number;
  speed: number;
  amp: number;
}

export function netHit(m: MatchMove, frame: number, fps: number, length: number, width: number, flip: boolean): NetHit | undefined {
  if (m.kind !== "net" || !m.contact) return;
  const age = (frame - moveFrame(m, fps)) / fps;
  if (age < 0 || age >= 2) return;
  const [x, y, z] = m.contact;
  const right = x / 100 > length * 0.5;
  const speed = Math.min(1, (m.speed ?? 18) / 26);
  return {
    side: right !== flip ? 1 : 0,
    depth: Math.abs(x / 100 - (right ? length : 0)),
    across: (y / 100 - width * 0.5) * (flip ? -1 : 1),
    height: z / 100 + 0.11,
    age,
    speed,
    amp: speed * Math.exp(-3.4 * age) * Math.abs(Math.sin(19 * age)),
  };
}

// Delayed, damped waves travel from the actual strike to neighbouring knots.
// The goal mouth and ties at ground level stay attached to the frame.
export function netStretch(hit: NetHit, depth: number, height: number, across: number) {
  const d = Math.hypot(depth - hit.depth, height - hit.height, across - hit.across);
  const t = hit.age - d / 13;
  if (t <= 0 || depth <= 0 || height <= 0) return 0;
  const anchor = Math.min(1, depth * 2.5, height * 4);
  return anchor * hit.speed * Math.exp(-3.45 * t - 0.94 * d) * (0.86 * Math.sin(19 * t) + 0.18 * Math.sin(34 * t));
}

export function ballResponse(moves: MatchMove[], frame: number, fps: number) {
  let age = Infinity,
    squash = 0,
    axis: "x" | "y" | "z" = "x",
    omega: MatchMove["spin"];
  for (const m of moves) {
    if (!m.contact) continue;
    const dt = (frame - moveFrame(m, fps)) / fps;
    if (dt >= 0 && dt <= age) {
      age = dt;
      omega = m.spin;
    }
    if (Math.abs(dt) > 0.042) continue;
    const weight = Math.min(1, (m.speed ?? 0) / 24) * 0.16 * Math.exp(-((dt / 0.018) ** 2));
    if (weight <= squash) continue;
    squash = weight;
    axis =
      m.kind === "bounce" || m.surface === "sole" || m.surface === "bar"
        ? "y"
        : Math.abs(Math.sin(((m.direction ?? 0) * Math.PI) / 128)) > 0.707
          ? "z"
          : "x";
  }
  return { age, omega, squash, axis };
}
