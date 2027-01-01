import * as T from "three";
import type { CrowdCue } from "./atmosphere";
import type { Matchday } from "../../../../matchday";
import { perEnd, reaction, temperament } from "./crowdPoses";

const { sin, sqrt, max, min } = Math;
const { lerp } = T.MathUtils;

// Each bone is three rows of a rigid transform. The two sides have the same
// layout. Limbs point along local +Y, the body faces +Z, in metres.
export const bone = { body: 0, head: 1, upper: 2, lower: 3, hand: 4, thigh: 5, shin: 6, boot: 7 };
export const otherSide = 6;
// The final texel carries expression and grip weights.
const width = (bone.boot + otherSide + 1) * 3 + 1;

export function crowdRig() {
  const people = Array.from({ length: perEnd * 2 }, (_, i) => temperament(i));
  const data = new Float32Array(width * 4 * people.length);
  const texture = new T.DataTexture(data, width, people.length, T.RGBAFormat, T.FloatType);
  const body = new T.Matrix4(), part = new T.Matrix4(), rotation = new T.Euler();
  const origin = new T.Vector3(), end = new T.Vector3(), hinge = new T.Vector3();
  const x = new T.Vector3(), y = new T.Vector3(), z = new T.Vector3(), pole = new T.Vector3();
  const target = new T.Vector3();
  let row = 0;

  function save(joint: number, matrix: T.Matrix4) {
    const m = matrix.elements;
    let dest = row + joint * 12;
    for (let i = 0; i < 3; i++) {
      data[dest++] = m[i];
      data[dest++] = m[i + 4];
      data[dest++] = m[i + 8];
      data[dest++] = m[i + 12];
    }
  }

  function segment(joint: number, a: T.Vector3, b: T.Vector3) {
    y.subVectors(b, a).normalize();
    z.crossVectors(x, y);
    save(joint, part.makeBasis(x, y, z).setPosition(a));
  }

  // Two-link IK. Project an outward elbow or forward knee into the bend
  // plane. Clamp the wrist at full reach, never stretch an arm to its target.
  function limb(joint: number, a: number, b: number) {
    y.subVectors(end, origin);
    const distance = min(a + b - 0.002, max(0.08, y.length()));
    y.normalize();
    end.copy(origin).addScaledVector(y, distance);
    const along = (a * a - b * b + distance * distance) / (2 * distance);
    pole.addScaledVector(y, -pole.dot(y)).normalize();
    hinge.copy(origin).addScaledVector(y, along).addScaledVector(pole, sqrt(max(0, a * a - along * along)));
    x.crossVectors(y, pole).normalize();
    segment(joint, origin, hinge);
    segment(joint + 1, hinge, end);
  }

  function sample(time: number, cues: readonly CrowdCue[], welcome: number, teams?: Matchday["teams"]) {
    for (let i = 0; i < people.length; i++) {
      row = i * width * 4;
      const person = people[i], { style, phase, tempo, lead, enthusiasm } = person;
      const { up, roar, slump, clap, pump, tense, appeal, gap, bounce, sway, fidget } = reaction(person, time, cues, welcome, teams);
      const expression = row + width * 4 - 4;
      data[expression] = max(roar, pump, 0.7 * clap, 0.55 * appeal, 0.46 * slump);
      const breath = sin(time * (1.5 + tempo * 0.59) + phase);
      const rocking = sin(time * 1.19 + phase);
      // Shift the centre of gravity forward before rising. The heels stay
      // down, and flexion at the knees absorbs the celebratory bounce.
      const load = 4 * up * (1 - up);
      const height = 0.036 + 0.409 * up - 0.028 * load - roar * (0.028 + enthusiasm * 0.042) * bounce;
      const forward = 0.02 + 0.235 * up + 0.068 * load;
      const hunch = slump * (style < 0.39 ? 0.29 : 0.08);
      const lean = (1 - up) * (0.06 + 0.13 * fidget) + 0.23 * load + 0.12 * tense * (1 - slump) + hunch - 0.061 * roar + 0.009 * breath;
      const yaw = 0.072 * rocking + lead * (0.12 * pump + 0.1 * fidget);
      body.makeRotationFromEuler(rotation.set(lean, yaw, sway, "YXZ")).setPosition(-sway * 0.18, height, forward);
      save(bone.body, body);
      const glance = (sin(time * 0.57 + phase) * 0.19 + 0.105 * sin(time * 1.27 + phase * 5)) * (1 - 0.78 * tense);
      const nod = 0.053 * clap * (1 - gap) + 0.022 * breath;
      part.makeRotationFromEuler(rotation.set(0.106 - 0.73 * lean + 0.28 * slump - 0.125 * roar + nod, glance, -sway * 0.45, "YXZ"));
      part.setPosition(0, 0.595 + 0.004 * breath, 0.026).premultiply(body);
      save(bone.head, part);

      for (let side = -1; side <= 1; side += 2) {
        const offset = side < 0 ? 0 : otherSide;
        origin.set(side * 0.092, -0.012, 0).applyMatrix4(body);
        end.set(side * (0.098 + tempo * 0.045), -0.35, 0.312 + 0.049 * style);
        pole.set(side * (0.16 + 0.15 * (1 - up)), 0, 1);
        limb(offset + bone.thigh, 0.413, 0.411);
        save(offset + bone.boot, part.makeRotationY(side * 0.15).setPosition(end));

        // Different resting habits: folded arms, wrists over knees, hands
        // together in the lap, or one hand coming up to the chin.
        const main = side === lead;
        const fold = style < 0.25 ? (1 - up) * (1 - slump) : 0;
        const chin = style > 0.75 && main ? fidget * (1 - up) : 0;
        const spread = style < 0.58 ? 0.14 : 0.058;
        end.set(side * lerp(spread, 0.213, up), 0.139 - up * 0.102 + 0.017 * rocking, 0.303 - up * 0.185);
        end.lerp(target.set(-side * 0.113, main ? 0.32 : 0.249, main ? 0.197 : 0.166), fold);
        end.lerp(target.set(side * 0.043, 0.549, 0.168), chin);
        const brace = tense * (1 - max(slump, clap, appeal, roar, pump));
        end.lerp(target.set(side * (0.09 + 0.12 * style), main && style > 0.67 ? 0.52 : 0.18 + 0.12 * up, 0.32), brace);
        const applause = clap * (1 - pump);
        end.lerp(target.set(side * (0.041 + 0.148 * gap), 0.36 + 0.16 * tempo + 0.035 * gap, 0.395 - 0.035 * gap), applause);
        // One fist can lead, the other can stay at chest height. Lift in
        // front of the body, so the elbows don't pass through the ribs.
        const lift = max(pump * (main ? 1 : 0.45), roar * (main || style > 0.36 ? 1 : 0.54));
        const accent = main || style > 0.57 ? 1 : 0.38;
        const punch = sin(time * (8 + 2 * tempo) + phase + side * 0.63);
        const reach = accent * (0.25 + 0.21 * enthusiasm + 0.082 * punch);
        end.lerp(target.set(side * (0.132 + 0.08 * style + 0.04 * punch), 0.47 + reach, 0.353 - 0.35 * reach), lift);
        end.z += 0.115 * 4 * lift * (1 - lift);
        end.lerp(target.set(side * (0.256 + tempo * 0.095), 0.46 + 0.15 * rocking, 0.409), appeal);
        const head = style > 0.77 || (main && style > 0.39) ? slump : 0;
        end.lerp(target.set(side * 0.113, 0.724 + 0.036 * tempo, 0.154), head);
        end.z += 0.52 * head * (1 - head);
        end.applyMatrix4(body);
        origin.set(side * 0.183, 0.479 + 0.023 * lift, 0.006).applyMatrix4(body);
        pole.set(side * (0.31 - lift * 0.09 - head * 0.12), -1, -0.34 + lift * 0.55).transformDirection(body);
        limb(offset + bone.upper, 0.298, 0.261);

        // The palm turns in for the clap. Fists follow the forearm and the
        // hands at the temples turn toward the top of the head.
        const rest = 1 - max(appeal, lift, head, chin, applause);
        const inward = 0.09 + (0.12 + 0.35 * gap) * applause + head * 0.46 + 0.19 * lift;
        const tilt = 0.28 + (1.31 + 0.43 * up - 0.22 * fold) * rest + 1.03 * appeal;
        part.makeRotationFromEuler(rotation.set(tilt, -side * (fold * 1.14 * rest + 0.25 * lift), side * inward, "YXZ"));
        save(offset + bone.hand, part.setPosition(end));
        data[expression + (side < 0 ? 1 : 2)] = max(lift, 0.3 * rest);
      }
    }
    texture.needsUpdate = true;
  }
  return { texture, sample };
}
