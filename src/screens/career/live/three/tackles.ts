import type { MatchFrame } from "../matchFrame";
import { ARM, TRUNK, type Pose } from "./capture";
import { ease } from "./motion";

// Geometry is in the defender's frame at impact. Reach includes the boot
// and ball radii. A lunge needs a deeper supporting knee than a short jab.
const techniques = {
  jab:    { reach: 0.57, width: 0.14, open: 0.11, height: 0.82, turn: 0.09, sweep: 0, pull: 0.18, recover: 0.21 },
  block:  { reach: 0.59, width: 0.18, open: 0.91, height: 0.76, turn: -0.12, sweep: 0.07, pull: 0.02, recover: 0.29 },
  hook:   { reach: 0.63, width: 0.31, open: 0.61, height: 0.71, turn: 0.36, sweep: -0.21, pull: 0.13, recover: 0.34 },
  poke:   { reach: 0.76, width: 0.12, open: 0.08, height: 0.76, turn: 0.21, sweep: 0.01, pull: 0.09, recover: 0.27 },
  lunge:  { reach: 0.86, width: 0.19, open: 0.19, height: 0.68, turn: 0.28, sweep: -0.07, pull: 0.04, recover: 0.38 },
  slide:  { reach: 1.09, width: 0.14, open: 0.08, height: 0.27, turn: 0, sweep: 0, pull: 0, recover: 0.35 },
  sweep:  { reach: 1.04, width: 0.32, open: 0.42, height: 0.27, turn: 0.14, sweep: -0.27, pull: 0.03, recover: 0.39 },
};
export type Technique = keyof typeof techniques;

export function tackleStyle(across: number, far: number, speed: number, next: number, slide: boolean): Technique {
  const flank = Math.abs(across) > Math.max(0.28, 0.38 * far);
  if (slide) return flank ? "sweep" : "slide";
  if (flank) return "hook";
  if (far > 0.87 && speed > 3.6) return "lunge";
  if (far > 0.74 || speed > 4.2) return "poke";
  return next < 0.6 || far < 0.48 ? "jab" : "block";
}

export function tackleStep(kind: Technique, age: number) {
  const form = techniques[kind];
  const down = kind === "slide" || kind === "sweep";
  const load = ease(-age / (down ? 0.25 : 0.18));
  const through = ease(age / (form.recover * 0.65));
  const weight = (1 - load) * (1 - ease(age / form.recover));
  // The hook goes round the outside before coming back across the ball.
  // Short jabs recoil under the hip while blocks keep the foot open.
  return {
    kind, down, weight,
    // Transfer weight off the rear toe and land on the extended foot.
    plant: ease((age + 0.24) / 0.16) * (1 - ease((age - 0.04) / 0.13)),
    land: ease((age + 0.04) / 0.14) * (1 - ease((age - 0.26) / 0.14)),
    x: form.width + form.sweep * (through - 0.48 * load),
    z: form.reach - form.pull * through - 0.13 * load,
    rise: 0.075 * load + (down ? 0 : 0.06 * through),
    open: form.open + (kind === "hook" ? 0.39 * through : 0),
    turn: form.turn * (1 + 0.4 * through),
    height: form.height,
  };
}
export type TackleStep = ReturnType<typeof tackleStep>;

// Modify the right-footed take before mirroring. Leave the grounded hip
// and bracing arm of a slide on their recorded path.
export function shapeTackle(pose: Pose, step: TackleStep) {
  const w = step.weight;
  pose.bend(TRUNK[0], 0, step.turn * w, step.down ? 0 : 0.065 * w);
  pose.bend(TRUNK[2], 0, -0.65 * step.turn * w);
  if (step.down) return;
  pose.hips[1] += (step.height - pose.hips[1]) * w;
  pose.bend(ARM.left[1], 0.09 * w, 0, 0.11 * w);
  pose.bend(ARM.right[1], 0.23 * w, 0, -0.07 * w);
  pose.feet[0] = Math.max(pose.feet[0], step.plant);
  pose.feet[1] *= 1 - w;
}

// A close marker squares up and the carrier presents a shoulder. This
// also works between recorded tackles, without inventing a ball touch.
export function pressure(f: MatchFrame, slot: number) {
  const p = f.coords[slot], carrier = f.carrierIdx;
  if (!p || p.gk || carrier < 0 || f.bz > 0.55 || f.taking || f.possession.phase === "dead") return;
  const shielding = carrier === slot;
  let nearest = 1.95, dx = 0, dz = 0;
  const from = shielding ? 0 : carrier;
  const until = shielding ? f.coords.length : carrier + 1;
  for (let j = from; j < until; j++) {
    const other = f.coords[j];
    if (!other || other.team === p.team || other.gk) continue;
    const x = other.xm - p.xm, z = other.ym - p.ym;
    const gap = Math.hypot(x, z);
    if (gap >= nearest) continue;
    nearest = gap;
    dx = x;
    dz = z;
  }
  if (nearest >= 1.95) return;
  const weight = ease((1.95 - nearest) / 1.23) * (1 - ease((f.bz - 0.25) / 0.3));
  // Only the marker yields space. The carrier's recorded boot must remain
  // in reach of the ball. Use the near shoulder for coincident tracks.
  const room = shielding ? 0 : Math.min(0.33, Math.max(0, 0.61 - nearest)) * weight;
  const bearing = nearest > 0.04 ? Math.atan2(dx, dz) : -p.angle;
  return { shielding, weight, bearing, x: -Math.sin(bearing) * room, z: -Math.cos(bearing) * room };
}
