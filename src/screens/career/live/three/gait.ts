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
// A jog has more knee flexion than a walk but a shorter backswing and
// less arm drive than a sprint. Each running style passes through its own
// intermediate pose at training pace.
export const jogs = {
  upright: gait(0.163, 0.33, 0.078, 0.063, 0.74, 0.46, 1.05, 0.15, 0.095, 0.021, 0.032),
  low: gait(0.158, 0.26, 0.105, 0.048, 0.79, 0.54, 1.11, 0.19, 0.112, 0.024, 0.026),
  gliding: gait(0.125, 0.37, 0.082, 0.057, 0.63, 0.39, 0.92, 0.09, 0.089, 0.016, 0.021),
  choppy: gait(0.142, 0.25, 0.061, 0.039, 0.73, 0.43, 1.19, 0.22, 0.119, 0.026, 0.028),
  loping: gait(0.191, 0.35, 0.112, 0.076, 0.88, 0.49, 1.02, 0.14, 0.099, 0.032, 0.037),
};
export const runs = {
  upright: gait(0.319, 0.31, 0.132, 0.098, 1.02, 0.74, 1.37, 0.15, 0.087, 0.016, 0.042),
  low: gait(0.282, 0.24, 0.184, 0.084, 1.13, 0.88, 1.43, 0.23, 0.112, 0.022, 0.034),
  gliding: gait(0.234, 0.36, 0.151, 0.107, 0.89, 0.57, 1.21, 0.11, 0.084, 0.013, 0.025),
  choppy: gait(0.261, 0.22, 0.086, 0.054, 0.98, 0.68, 1.55, 0.28, 0.122, 0.021, 0.032),
  loping: gait(0.355, 0.34, 0.173, 0.121, 1.21, 0.81, 1.25, 0.18, 0.091, 0.026, 0.049),
};

// Within a gait, a player may favour a tighter arm carriage and quick
// recovery or a more open, swinging stride. Pair the jog with its sprint
// so the same traits carry through acceleration.
export const walkStyles = {
  steady: [
    walks.steady,
    gait(0.06, 0.29, 0.025, 0.031, 0.4, 0.23, 0.54, 0.19, 0.111, 0.026, 0.014),
    gait(0.082, 0.39, 0.052, 0.046, 0.54, 0.44, 0.31, 0.13, 0.12, 0.036, 0.02),
  ],
  brisk: [
    walks.brisk,
    gait(0.076, 0.27, 0.041, 0.027, 0.52, 0.36, 0.78, 0.24, 0.109, 0.017, 0.018),
    gait(0.098, 0.34, 0.056, 0.052, 0.66, 0.5, 0.49, 0.09, 0.099, 0.025, 0.024),
  ],
  shuffling: [
    walks.shuffling,
    gait(0.037, 0.36, 0.018, 0.019, 0.25, 0.18, 0.6, 0.33, 0.148, 0.029, 0.01),
    gait(0.052, 0.44, 0.032, 0.034, 0.35, 0.31, 0.32, 0.22, 0.129, 0.044, 0.015),
  ],
  long: [
    walks.long,
    gait(0.072, 0.29, 0.048, 0.054, 0.46, 0.34, 0.55, 0.21, 0.098, 0.03, 0.016),
    gait(0.088, 0.38, 0.064, 0.071, 0.59, 0.49, 0.28, 0.08, 0.092, 0.041, 0.022),
  ],
  bouncy: [
    walks.bouncy,
    gait(0.1, 0.26, 0.045, 0.033, 0.57, 0.3, 0.68, 0.27, 0.114, 0.028, 0.025),
    gait(0.116, 0.32, 0.069, 0.056, 0.68, 0.47, 0.44, 0.14, 0.102, 0.04, 0.031),
  ],
};
export const jogStyles = {
  upright: [
    jogs.upright,
    gait(0.145, 0.28, 0.062, 0.052, 0.69, 0.39, 1.21, 0.21, 0.102, 0.016, 0.028),
    gait(0.189, 0.36, 0.094, 0.074, 0.83, 0.55, 0.91, 0.1, 0.09, 0.028, 0.035),
  ],
  low: [
    jogs.low,
    gait(0.137, 0.22, 0.089, 0.041, 0.72, 0.47, 1.29, 0.25, 0.117, 0.021, 0.023),
    gait(0.178, 0.3, 0.121, 0.066, 0.88, 0.62, 0.96, 0.13, 0.105, 0.033, 0.031),
  ],
  gliding: [
    jogs.gliding,
    gait(0.114, 0.29, 0.068, 0.049, 0.57, 0.31, 1.08, 0.17, 0.094, 0.012, 0.018),
    gait(0.146, 0.4, 0.097, 0.072, 0.71, 0.45, 0.87, 0.07, 0.085, 0.02, 0.024),
  ],
  choppy: [
    jogs.choppy,
    gait(0.126, 0.21, 0.047, 0.028, 0.65, 0.35, 1.37, 0.28, 0.127, 0.02, 0.024),
    gait(0.157, 0.29, 0.078, 0.05, 0.79, 0.52, 1.03, 0.15, 0.112, 0.031, 0.032),
  ],
  loping: [
    jogs.loping,
    gait(0.172, 0.29, 0.093, 0.062, 0.81, 0.43, 1.22, 0.22, 0.104, 0.024, 0.033),
    gait(0.21, 0.38, 0.13, 0.088, 0.96, 0.61, 0.89, 0.1, 0.092, 0.038, 0.041),
  ],
};
export const runStyles = {
  upright: [
    runs.upright,
    gait(0.285, 0.25, 0.118, 0.084, 0.94, 0.64, 1.52, 0.22, 0.096, 0.013, 0.035),
    gait(0.342, 0.35, 0.156, 0.114, 1.11, 0.84, 1.22, 0.1, 0.082, 0.022, 0.047),
  ],
  low: [
    runs.low,
    gait(0.26, 0.21, 0.154, 0.069, 1.05, 0.74, 1.57, 0.29, 0.12, 0.017, 0.03),
    gait(0.306, 0.29, 0.198, 0.092, 1.19, 0.92, 1.29, 0.16, 0.107, 0.028, 0.041),
  ],
  gliding: [
    runs.gliding,
    gait(0.218, 0.31, 0.129, 0.086, 0.81, 0.51, 1.38, 0.18, 0.092, 0.01, 0.022),
    gait(0.258, 0.39, 0.175, 0.121, 0.98, 0.68, 1.1, 0.07, 0.08, 0.018, 0.031),
  ],
  choppy: [
    runs.choppy,
    gait(0.232, 0.2, 0.075, 0.046, 0.9, 0.57, 1.62, 0.32, 0.126, 0.015, 0.027),
    gait(0.28, 0.28, 0.102, 0.066, 1.06, 0.75, 1.39, 0.2, 0.115, 0.026, 0.038),
  ],
  loping: [
    runs.loping,
    gait(0.31, 0.28, 0.149, 0.104, 1.09, 0.7, 1.43, 0.24, 0.099, 0.022, 0.04),
    gait(0.362, 0.36, 0.195, 0.134, 1.22, 0.9, 1.15, 0.13, 0.086, 0.03, 0.052),
  ],
};

export function movementStyle(seed: number, look: Pick<MatchLook, "gait" | "run_style"> = {}) {
  // Resolve once per player. Older saves lack gait data, so use independent
  // parts of the stable identity hash for each fallback and for handedness.
  const n = Math.imul(seed ^ (seed >>> 13), 0x9e3779b1) >>> 0;
  const walk = Object.prototype.hasOwnProperty.call(walks, look.gait ?? "")
    ? walkStyles[look.gait as keyof typeof walks]
    : Object.values(walkStyles)[n % 5];
  const style = Object.prototype.hasOwnProperty.call(runs, look.run_style ?? "")
    ? (look.run_style as keyof typeof runs)
    : (Object.keys(runs) as (keyof typeof runs)[])[(n >>> 8) % 5];
  const form = (n >>> 10) % 3;
  return {
    walk: walk[(n >>> 18) % walk.length],
    run: runStyles[style][form],
    jog: jogStyles[style][form],
    // Stable variation within a style. Independent of draw order and LOD.
    carriage: ((n >>> 5) & 63) / 31.5 - 1,
    stance: ((n >>> 20) & 63) / 31.5 - 1,
    phase: (n >>> 16) / 65536,
    rhythm: 0.965 + 0.07 * ((n & 255) / 255),
    asymmetry: 0.035 + ((n >>> 12) & 31) * 0.001,
  };
}
type Style = ReturnType<typeof movementStyle>;

export function strideShape(style: Style, run: number, lateral = 0, reverse = 0, carry = 0) {
  const a = run < 0.5 ? style.walk : style.jog;
  const b = run < 0.5 ? style.jog : style.run;
  const blendWeight = smooth(run < 0.5 ? run * 2 : run * 2 - 1);
  const turn = Math.min(1, Math.abs(lateral) + reverse * 0.7);
  const free = 1 - turn * 0.52 - carry * 0.12;
  const blend = (k: keyof typeof a) => mix(a[k], b[k], blendWeight);
  return {
    heel: blend("heel") * free,
    recovery: blend("recovery"),
    trail: blend("trail") * free,
    extension: blend("extension") * free,
    toe: blend("toe") * free,
    arm: blend("arm") * (1 + 0.085 * style.carriage) * (1 - turn * 0.49 - 0.12 * carry),
    elbow: blend("elbow") + 0.085 * style.carriage,
    lag: blend("lag"),
    width: blend("width") + 0.009 * style.stance + 0.061 * turn,
    sway: blend("sway") + 0.024 * turn,
    bounce: blend("bounce") * (1 - turn * 0.4),
    run,
    lateral,
    reverse,
    span: (1 - 0.43 * lateral ** 2) * (1 - 0.16 * reverse),
  };
}
export type StrideShape = ReturnType<typeof strideShape>;

// Continuous changes in effort over several strides. Both feet share the
// same pulse, with a slight preference for one side. Never vary the phase
// or the speed of the ground sweep to give two steps different character.
export function strideDynamics(style: Style, seconds: number, start: number, brake: number, cut: number, carry: number) {
  const t = seconds * (2.25 + 0.34 * style.stance) + 2 * Math.PI * style.phase;
  const pulse = 0.61 * Math.sin(t) + 0.39 * Math.sin(1.73 * t + style.carriage);
  const push = start * (1 - brake);
  const check = Math.max(brake, cut, 0.58 * carry);
  return {
    recovery: 1 + 0.072 * pulse - 0.15 * push + 0.09 * check,
    drive: 1 + 0.088 * pulse + 0.16 * push - 0.23 * check,
    fold: 0.088 * Math.sin(t - 0.67) + 0.13 * push - 0.16 * check,
    arm: 1 + 0.12 * Math.sin(t - 0.39) + 0.19 * push - 0.24 * check,
    lag: 0.086 * pulse - 0.11 * push + 0.12 * check,
    open: 0.033 * Math.sin(t * 0.77) + 0.09 * cut,
    bias: style.asymmetry * (0.72 + 0.28 * pulse),
  };
}
type Dynamics = ReturnType<typeof strideDynamics>;

// Cubic Hermite with endpoint derivatives in units per segment.
export function curve(a: number, b: number, da: number, db: number, t: number) {
  return mix(a, b, t) + t * (1 - t) * ((1 - t) * (da - b + a) + t * (b - a - db));
}

export function supportLength(length: number, run: number, span = 1) {
  // A sprinter rolls through the forefoot before toe-off. Include that
  // travel in the weight-bearing part of the stride.
  return Math.min(0.57 - 0.2 * run, ((0.62 + 0.155 * run) * span) / length);
}

// One full cycle starts at heel strike. The forward velocity on both sides
// of stance cancels body travel. Trailing ankle -> folded heel -> knee drive
// -> decelerating reach -> sweep back into the next plant.
export function stepPose(phase: number, length: number, shape: StrideShape, control = 0, side = 1, dynamics?: Dynamics) {
  const p = phase - Math.floor(phase);
  const support = supportLength(length, shape.run, shape.span);
  const reach = (support * length) / 2;
  const swing = unit((p - support) / (1 - support));
  const distance = length * (1 - support);
  // The leading foot opens the lane, the trailing foot gathers underneath
  // the hips. A shuffle never reaches the width of two full running strides.
  const lead = side * shape.lateral;
  const bias = side * (dynamics?.bias ?? 0);
  const trail = shape.trail * (1 - 0.27 * shape.run + 0.18 * lead + bias);
  const extension = shape.extension * (1 - 0.15 * shape.run + 0.22 * lead - bias);
  const unload = Math.min(0.17, (2.8 * trail) / distance);
  const sweep = Math.min(0.16, (2.8 * extension) / distance);
  const trailing = -Math.min(0.59, reach + trail),
    front = reach + extension;
  const forward =
    p <= support
      ? reach - p * length
      : swing < unload
        ? curve(-reach, trailing, -distance * unload, 0, swing / unload)
        : swing > 1 - sweep
          ? curve(front, reach, 0, -distance * sweep, (swing - 1 + sweep) / sweep)
          : mix(trailing, front, smooth((swing - unload) / (1 - sweep - unload)));
  const foldAt = Math.min(0.54, shape.recovery * (dynamics?.recovery ?? 1) * (1 - 0.13 * lead - bias));
  const fold = smooth(swing / foldAt);
  const heel = fold * (1 - smooth((swing - foldAt) / (1 - foldAt)));
  const push = smooth((p / support - 0.48) / 0.52) * (1 - fold);
  const toe = fold * (1 - smooth((swing - foldAt) / 0.43));
  const land = smooth((swing - 0.76) / 0.21) + 1 - smooth(p / (support * 0.23));
  const pitch =
    shape.toe * (toe + (0.38 + shape.run * 0.23) * push) * (1 - 0.58 * shape.reverse) +
    (0.185 * shape.reverse - 0.145 + 0.11 * shape.run) * land;
  // Carry the knee ahead before unfolding the shin. Keep the toe clear
  // of the turf until the last part of the recovery.
  const knee = smooth((swing - 0.31) / 0.35) * (1 - smooth((swing - 0.66) / 0.32));
  const thigh = knee * shape.run * 0.35 * (dynamics?.drive ?? 1);
  const recovery = heel * (1 + bias + 0.16 * lead + (dynamics?.fold ?? 0));
  const lift = shape.heel * (recovery + thigh) + 0.008 * smooth((p / support - 0.76) / 0.24) * (1 - fold);
  // Carry the foot from one planted position to the next in pitch
  // space. Subtract the runner's travel to get rig coordinates. Both
  // ends match the stance velocity even as the stride shortens.
  const sweepThrough = reach - p * length + length * smooth(swing);
  // Roll the ankle around the forefoot as the heel rises. Ease out the
  // offset during recovery, before the next heel plant. The contact point
  // itself is still anchored by Plant in pitch space.
  const pivot = 0.153 * (1 - Math.cos(pitch)) + 0.079 * Math.sin(pitch);
  const roll = pivot * smooth((p / support - 0.4) / 0.25) * (1 - smooth((swing - 0.08) / 0.46)) * (1 - shape.reverse);
  const open = lead * 0.22 * Math.sin(Math.PI * swing) ** 2;
  return { forward: mix(forward, sweepThrough, control * (0.8 - 0.65 * shape.run)), lift, pitch, roll, open, stance: p < support, swing };
}

// The studs stay on their pitch-space anchor until toe-off. A ball
// contact can guide the swing leg, but must not tow a loaded leg along.
// Walking has a longer double-support period than running.
export function swingFreedom(swing: number, run: number) {
  return smooth(swing / (0.19 + 0.08 * run)) * smooth((1 - swing) / (0.18 + 0.04 * run));
}

export function soleHeight(pitch: number) {
  // The lowest studs sit 79 mm below the ankle, 35 mm behind it
  // and 165 mm ahead. During push-off the toe joint curls back.
  const toe = Math.sin(pitch);
  return 0.079 * Math.cos(pitch) + Math.max(0, toe) * 0.153 + Math.max(0, -toe) * 0.042;
}

// The arm opposite the leading leg reaches forward. Elbow flexion precedes
// the hand on the return. The trail arm opens as it passes behind the hip.
export function armCycle(angle: number, shape: StrideShape, side: number, bias: number, dynamics?: Dynamics) {
  const t = angle - shape.lag - (dynamics?.lag ?? 0);
  // The forearm folds as it travels up the chest, then opens behind
  // the body. The wrist trails the elbow by a fraction of the stride.
  const swing = side * Math.cos(t) * (1 - 1.78 * shape.reverse);
  const pump = swing - 0.13 * shape.run * (1 - swing * swing);
  const tuck = (1 - swing) * 0.5;
  return {
    pitch:
      shape.arm * pump * (1 + side * bias) * (dynamics?.arm ?? 1) * (1 - 0.35 * shape.lateral ** 2) -
      0.14 * shape.run * tuck * tuck,
    elbow:
      -shape.elbow + (0.11 + 0.22 * shape.run) * side * Math.cos(t - 0.32) * (1 - 1.78 * shape.reverse) -
      ((dynamics?.fold ?? 0) + 0.13 * shape.run) * tuck,
    inward: (0.06 + 0.22 * shape.run) * tuck,
    out: 0.036 * shape.run * (1 + swing) + bias * side + (dynamics?.open ?? 0) + 0.12 * side * shape.lateral * Math.sin(t),
    wrist: 0.13 * side * Math.sin(t - 0.46),
  };
}

// Shape a broad weight transfer around landing. Solve for the maximum
// height at heel strike once for both legs. Chasing the swinging ankle
// frame by frame would yank the pelvis down just before landing.
export function landingDrop(leg: number, length: number, run: number, angle: number, reach = 1) {
  const support = supportLength(length, run, reach);
  const half = support * length * 0.5;
  const span = 0.857 * leg;
  const ceiling = 0.097 + Math.sqrt(Math.max(0.01, span * span - half * half));
  const needed = Math.max(0, 0.967 + (leg - 1) * 0.87 - 0.055 - 0.022 * run - ceiling);
  const impact = angle - Math.PI * support * 0.5;
  const transfer = mix(-Math.cos(impact * 2), Math.cos(2 * angle - 0.42), run);
  // Absorb the extra reach of a long sprint in the resting knee angle.
  // Keep the oscillating component small on short legs.
  return needed - Math.min(0.013, needed * 0.38) * (1 - transfer);
}

// A staggered idle stance shifts the centre of mass from boot to boot.
// A close marker, receiver or keeper settles into a wider ready stance.
export function restingPose(time: number, style: Style, preferred: number, alert: number) {
  const cycle = time * (1.27 + style.stance * 0.23) + style.phase * 2 * Math.PI;
  const settle = Math.sin(cycle) * 0.74 + Math.sin(cycle * 0.47) * 0.26;
  const relaxed = 1 - unit(alert);
  return {
    shift: (0.039 * settle - 0.012 * preferred) * relaxed,
    stagger: (0.052 + style.stance * 0.027) * preferred * relaxed,
    drop: (0.015 + 0.009 * settle * settle) * relaxed,
    twist: (0.046 * settle + 0.041 * preferred) * relaxed,
    roll: -0.039 * settle * relaxed,
  };
}
