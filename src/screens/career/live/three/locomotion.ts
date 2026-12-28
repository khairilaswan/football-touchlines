import { anticipation, bodyFacing } from "./awareness";
import type { MatchFrame } from "../matchFrame";

// Match the recorded trajectory against a small bank of directional
// stride cycles. Samples are in the pelvis frame with +z facing forward.
const strides = [1.4, 3.4, 5.2, 7.6].flatMap((pace) =>
  Array.from({ length: 8 }, (_, direction) => {
    const a = (direction * Math.PI) / 4;
    const across = Math.sin(a),
      forward = Math.cos(a);
    return {
      pace,
      direction,
      across,
      forward,
      x: across * pace,
      z: forward * pace,
      length: (1.16 + pace * 0.331) * (1 - 0.19 * Math.abs(across) - 0.22 * Math.max(0, -forward)),
    };
  }),
);

export function selectStride(x: number, z: number, futureX: number, futureZ: number, previous = -1) {
  let cost = Infinity,
    index = 0;
  for (let j = 0; j < strides.length; j++) {
    const s = strides[j];
    const distance =
      0.68 * ((x - s.x) ** 2 + (z - s.z) ** 2) + 0.32 * ((futureX - s.x) ** 2 + (futureZ - s.z) ** 2) + (j === previous ? 0 : 0.34);
    if (distance < cost) {
      cost = distance;
      index = j;
    }
  }
  return { index, ...strides[index] };
}

const unit = (n: number) => Math.max(0, Math.min(1, n));
export function stridePlan(f: MatchFrame, i: number, previous: number, previousYaw?: number) {
  const p = f.coords[i];
  if (!p) return;
  const receive = p.gk ? 0 : anticipation(f, i);
  const yaw = bodyFacing(f, i, receive, previousYaw);
  let vx = p.vx,
    vz = p.vy;
  const next = Math.min(f.f0 + 2, f.total - 1),
    dt = (next - f.viewFrame) / f.fps,
    k = 3 + i * 2;
  if (f.tracked) {
    const ahead = f.motionAt(i, Math.min(f.total - 1, f.viewFrame + 0.15 * f.fps));
    if (ahead) {
      vx = ahead.vx;
      vz = ahead.vy;
    }
  } else if (dt > 0.06) {
    const x = f.at(next, k),
      y = f.at(next, k + 1);
    const ax = (f.fx(x / 10) - p.xm) / dt,
      az = (f.fy(y / 10) - p.ym) / dt;
    if (!(x < 0 && y < 0) && Math.hypot(ax, az) < 11) {
      vx = ax;
      vz = az;
    }
  }
  const sin = Math.sin(yaw),
    cos = Math.cos(yaw);
  const sample = selectStride(p.vx * cos - p.vy * sin, p.vx * sin + p.vy * cos, vx * cos - vz * sin, vx * sin + vz * cos, previous);
  const future = Math.hypot(vx, vz);
  const dot = (p.vx * vx + p.vy * vz) / Math.max(0.01, p.speed * future);
  const plant = unit((1 - dot) * 0.94) * unit(p.speed / 2) * unit(future);
  const brake = unit((p.speed - future) / 1.45);
  const start = unit((future - p.speed) / 1.4);
  const curve = (p.vy * vx - p.vx * vz) / Math.max(1, p.speed * future);
  // Interpolate cadence continuously. The nearest directional sample can
  // change instantly when a runner crosses a sector or a speed threshold.
  const across = Math.abs(p.vx * cos - p.vy * sin) / Math.max(0.6, p.speed);
  const reverse = Math.max(0, -p.vx * sin - p.vy * cos) / Math.max(0.6, p.speed);
  const pace = Math.min(9, 0.8 * p.speed + 0.2 * future);
  /** Quick, short steps to check or to cut. */
  const short = 1 - 0.19 * plant - 0.1 * brake;
  const length = (0.98 + pace * 0.37) * (1 - 0.23 * across - 0.18 * reverse) * short;
  return { sample, yaw, receive, length, short, plant, brake, start, curve };
}
