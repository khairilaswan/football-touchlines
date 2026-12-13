import type { MatchLook } from "../../../../types";

const unit = (v: number) => Math.max(0, Math.min(1, v));
const mix = (a: number, b: number, w: number) => a + (b - a) * w;
const smooth = (v: number) => unit(v) ** 2 * (3 - 2 * unit(v));

// Metres in the unscaled rig, angles in radians. The recovery time is a
// fraction of the swing, not the whole step. A high heel, short backswing
// and late knee drive are independent of the player's stride length.
function gait(
  heel: number,
  recovery: number,
  trail: number,
  extension: number,
  toe: number,
  arm: number,
  elbow: number,
  lag: number,
  width: number,
  sway: number,
  bounce: number,
) {
  return { heel, recovery, trail, extension, toe, arm, elbow, lag, width, sway, bounce };
}

export const walks = {
  steady: gait(0.066, 0.36, 0.034, 0.041, 0.47, 0.33, 0.38, 0.08, 0.115, 0.031, 0.017),
  brisk: gait(0.091, 0.31, 0.048, 0.039, 0.58, 0.43, 0.63, 0.16, 0.103, 0.022, 0.022),
  shuffling: gait(0.042, 0.42, 0.025, 0.026, 0.29, 0.23, 0.46, 0.26, 0.139, 0.038, 0.012),
  long: gait(0.079, 0.34, 0.056, 0.063, 0.53, 0.39, 0.32, 0.12, 0.096, 0.039, 0.019),
  bouncy: gait(0.109, 0.28, 0.062, 0.045, 0.62, 0.36, 0.51, 0.22, 0.109, 0.034, 0.028),
};
export const runs = {
  upright: gait(0.319, 0.31, 0.132, 0.098, 1.02, 0.74, 1.37, 0.15, 0.087, 0.016, 0.042),
  low: gait(0.282, 0.24, 0.184, 0.084, 1.13, 0.88, 1.43, 0.23, 0.112, 0.022, 0.034),
  gliding: gait(0.234, 0.36, 0.151, 0.107, 0.89, 0.57, 1.21, 0.11, 0.084, 0.013, 0.025),
  choppy: gait(0.261, 0.22, 0.086, 0.054, 0.98, 0.68, 1.55, 0.28, 0.122, 0.021, 0.032),
  loping: gait(0.355, 0.34, 0.173, 0.121, 1.21, 0.81, 1.25, 0.18, 0.091, 0.026, 0.049),
};

export function movementStyle(seed: number, look: Pick<MatchLook, "gait" | "run_style"> = {}) {
  // Resolve once per player. Older saves lack gait data, so use independent
  // parts of the stable identity hash for each fallback and for handedness.
  const n = Math.imul(seed ^ (seed >>> 13), 0x9e3779b1) >>> 0;
  const walk = Object.prototype.hasOwnProperty.call(walks, look.gait ?? "")
    ? walks[look.gait as keyof typeof walks]
    : Object.values(walks)[n % 5];
  const run = Object.prototype.hasOwnProperty.call(runs, look.run_style ?? "")
    ? runs[look.run_style as keyof typeof runs]
    : Object.values(runs)[(n >>> 8) % 5];
  return {
    walk,
    run,
    phase: (n >>> 16) / 65536,
    rhythm: 0.965 + 0.07 * ((n & 255) / 255),
    asymmetry: 0.035 + ((n >>> 12) & 31) * 0.001,
  };
}
type Style = ReturnType<typeof movementStyle>;

export function strideShape(style: Style, run: number, lateral = 0, reverse = 0, carry = 0) {
  const a = style.walk,
    b = style.run;
  const turn = Math.min(1, Math.abs(lateral) + reverse * 0.7);
  const free = 1 - turn * 0.52 - carry * 0.12;
  const blend = (k: keyof typeof a) => mix(a[k], b[k], run);
  return {
    heel: blend("heel") * free,
    recovery: blend("recovery"),
    trail: blend("trail") * free,
    extension: blend("extension") * free,
    toe: blend("toe") * free,
    arm: blend("arm") * (1 - turn * 0.49 - 0.12 * carry),
    elbow: blend("elbow"),
    lag: blend("lag"),
    width: blend("width") + 0.087 * turn,
    sway: blend("sway") + 0.024 * turn,
    bounce: blend("bounce") * (1 - turn * 0.4),
    run,
  };
}
export type StrideShape = ReturnType<typeof strideShape>;

// Cubic Hermite with endpoint derivatives in units per segment.
export function curve(a: number, b: number, da: number, db: number, t: number) {
  return mix(a, b, t) + t * (1 - t) * ((1 - t) * (da - b + a) + t * (b - a - db));
}

export function supportLength(length: number, run: number) {
  return Math.min(0.56 - 0.19 * run, (0.68 + 0.058 * run) / length);
}

// One full cycle starts at heel strike. The forward velocity on both sides
// of stance cancels body travel. Trailing ankle -> folded heel -> knee drive
// -> decelerating reach -> sweep back into the next plant.
export function stepPose(phase: number, length: number, shape: StrideShape) {
  const p = phase - Math.floor(phase);
  const support = supportLength(length, shape.run);
  const reach = (support * length) / 2;
  const swing = unit((p - support) / (1 - support));
  const distance = length * (1 - support);
  const unload = Math.min(0.17, (2.8 * shape.trail) / distance);
  const sweep = Math.min(0.16, (2.8 * shape.extension) / distance);
  const trailing = -reach - shape.trail,
    front = reach + shape.extension;
  const forward =
    p <= support
      ? reach - p * length
      : swing < unload
        ? curve(-reach, trailing, -distance * unload, 0, swing / unload)
        : swing > 1 - sweep
          ? curve(front, reach, 0, -distance * sweep, (swing - 1 + sweep) / sweep)
          : mix(trailing, front, smooth((swing - unload) / (1 - sweep - unload)));
  const heel = smooth(swing / shape.recovery) * (1 - smooth((swing - shape.recovery) / (1 - shape.recovery)));
  const push = smooth((p / support - 0.76) / 0.24) * (1 - smooth(swing / 0.33));
  const toe = smooth(swing / shape.recovery) * (1 - smooth((swing - shape.recovery) / 0.43));
  const land = smooth((swing - 0.76) / 0.21) + 1 - smooth(p / (support * 0.23));
  const pitch = shape.toe * (toe + 0.38 * push) - (0.145 - 0.11 * shape.run) * land;
  // Carry the knee ahead before unfolding the shin. Keep the toe clear
  // of the turf until the last part of the recovery.
  const knee = smooth((swing - 0.31) / 0.35) * (1 - smooth((swing - 0.66) / 0.32));
  const lift = shape.heel * (heel + knee * shape.run * 0.42) + 0.024 * push;
  return { forward, lift, pitch, stance: p < support, swing };
}

export function soleHeight(pitch: number) {
  const toe = Math.sin(pitch);
  return 0.094 + Math.max(0, toe) * 0.145 + Math.max(0, -toe) * 0.055;
}

// The arm opposite the leading leg reaches forward. Elbow flexion precedes
// the hand on the return. The trail arm opens as it passes behind the hip.
export function armCycle(angle: number, shape: StrideShape, side: number, bias: number) {
  const t = angle - shape.lag;
  const swing = side * Math.cos(t);
  return {
    pitch: shape.arm * swing * (1 + side * bias),
    elbow: -shape.elbow + (0.09 + 0.18 * shape.run) * side * Math.cos(t + 0.48),
    out: 0.05 * shape.run * (1 + swing) + bias * side,
    wrist: 0.13 * side * Math.sin(t - 0.46),
  };
}
