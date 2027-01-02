import { hold, pose, type Act } from "../three/celebrations";
import { movement, stretchSet, type Part } from "./roomLife";

/** Idle business yields to the manager, then to a named reply. Treatment has its own clock. */
export function routine(part: Part, a: Act, time: number, focus: number, spirit: number) {
  const { activity, standing, seed, turn, strain } = part;
  const set = activity === "stretch" ? stretchSet(seed, time) : undefined;
  const w = set ? set.brace * (1 - focus) : movement(part, time, focus);
  const t = time * (0.94 + 0.14 * seed) + seed * 6.28;
  const breath = strain * (0.3 + 0.7 * Math.exp(-time / 40));
  const swing = Math.sin(t * 2.7);
  const i = set ? Number(set.side > 0) : turn ? Number(turn > 0) : Number(seed < 0.5);
  const arm = a.arms[i];
  const dir = i * 2 - 1;
  const pulse = 0.5 + 0.5 * Math.sin(5.1 * t);
  let lean = breath * 0.037 * Math.sin(3.3 * t), roll = 0, tilt = 0, yaw = 0;
  let lift = 0, joy = 0, hurt = 0, mouth = 0, reach = 0, shift = 0, thigh = 0;
  const cheer = w * Math.min(1, Math.max(0, 0.88 + 0.45 * spirit));
  switch (activity) {
    case "nerves":
      lean += 0.23 * w;
      tilt = 0.16 * w;
      yaw = 0.24 * Math.sin(2.9 * t) * w;
      hold(arm, "brow", w * pulse);
      break;
    case "boots":
    case "pads":
      lean += (activity === "boots" ? 0.93 : 0.66) * w;
      tilt = 0.26 * w;
      roll = -0.12 * w * dir;
      break;
    case "phones":
      hold(arm, "ear", w * 0.85);
      tilt = w * (0.19 + 0.07 * swing);
      break;
    case "gloves":
      for (const hand of a.arms) hold(hand, "clap", 0.55 + 0.45 * w, 0.09 + 0.15 * pulse);
      tilt = 0.47 * w;
      break;
    case "lead":
    case "chat": {
      const talking = activity === "lead" ? w : w * (0.5 + 0.5 * Math.sin(1.3 * time) * turn);
      pose(arm, talking, -0.68 - 0.22 * swing, 0.31 + 0.14 * swing, -0.8 - 0.45 * pulse);
      arm.palmUp = 0.82;
      mouth = 0.35 * talking * pulse;
      yaw = w * (turn || 0.8 * Math.sin(t * 1.15));
      tilt = w * (0.06 + 0.09 * swing);
      lean += 0.13 * w;
      break;
    }
    case "stretch": {
      const extend = set!.reach * (1 - focus), bend = set!.bend * (1 - focus);
      hold(a.arms[1 - i], "hip", w);
      if (set!.hinge) {
        // A shallow hip hinge, hand supported on the thigh above the knee.
        shift = dir * 0.061 * w;
        lean += 0.41 * extend + 0.23 * bend;
        roll = -dir * 0.082 * bend;
        tilt = 0.11 * extend;
        lift = -0.069 * extend;
        thigh = extend;
      } else {
        // Lead with a bent elbow, straighten into the reach and only then
        // bend the trunk away. The elbow folds first on the way down.
        pose(arm, extend, -2.74 - 0.21 * bend, -0.12, -0.89 + 0.73 * bend, -0.08);
        shift = dir * 0.048 * w;
        roll = dir * (0.21 + 0.078 * seed) * bend;
        tilt = -0.15 * extend;
        lean -= 0.082 * extend;
        lift = 0.017 * bend;
      }
      break;
    }
    case "drink":
      tilt = -0.38 * w;
      lean -= 0.13 * w;
      break;
    case "shirt":
      tilt = 0.29 * w;
      break;
    case "massage":
    case "ice":
    case "recover":
      lean += (activity === "recover" ? 0.33 : 0.15) * w;
      tilt = w * 0.22;
      break;
    case "wipe":
      tilt = 0.16 * w;
      break;
    case "roar":
    case "pump":
      for (const hand of a.arms) {
        if (activity === "pump" && hand !== arm) continue;
        pose(hand, cheer, -2.54 + 0.65 * pulse, -0.44 + 0.15 * swing, -0.48 - 0.83 * pulse);
        hand.fingers = 1;
      }
      lift = 0.047 * pulse * cheer;
      lean -= 0.16 * cheer;
      tilt = -0.29 * cheer;
      joy = 0.63 * cheer;
      mouth = (0.45 + 0.36 * pulse) * cheer;
      break;
    case "applaud":
      for (const hand of a.arms) hold(hand, part.leading ? "highClap" : "clap", cheer, 0.5 + 0.5 * Math.cos(14 * t));
      joy = 0.31 * cheer;
      break;
    case "comfort":
    case "congratulate":
      yaw = turn * 1.16 * w;
      roll = -turn * 0.32 * w;
      shift = turn * (standing ? 0.28 : 0.18) * w;
      reach = w;
      joy = activity === "comfort" ? 0 : 0.4 * w;
      break;
    case "bow":
      tilt = 0.36 * w;
      lean += 0.28 * w;
      hurt = 0.3 * w;
      break;
    case "disbelief":
      for (const hand of a.arms) hold(hand, "crown", w);
      lean += 0.18 * w;
      hurt = 0.45 * w;
      break;
    case "angry":
      pose(arm, w, -0.64 + 0.4 * pulse, 0.42, -1.26 + 0.67 * pulse);
      arm.fingers = 1;
      yaw = 0.39 * w * Math.sin(5 * t);
      hurt = 0.45 * w;
      tilt = 0.31 * w;
  }
  return { lean, roll, tilt, yaw, lift, joy, hurt, mouth, reach, shift, thigh, breath, w, dir, focus };
}
export type Motion = ReturnType<typeof routine>;
