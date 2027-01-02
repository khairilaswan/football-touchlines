import * as T from "three";
import type { CrowdCue } from "./atmosphere";
import type { Matchday } from "../../../../matchday";
import { perEnd, reaction, temperament } from "./crowdPoses";
import { walkFrames } from "./crowdExits";

const { sin, sqrt, max, min } = Math;
const { lerp } = T.MathUtils;

// Each bone is three rows of a rigid transform. The two sides have the same
// layout. Limbs point along local +Y, the body faces +Z, in metres.
export const bone = { body: 0, head: 1, upper: 2, lower: 3, hand: 4, thigh: 5, shin: 6, boot: 7 };
export const otherSide = 6;
// The final texel carries expression, grips and either scarf extension
// (positive) or attention to the pitch (negative). No new rows per seat.
const width = (bone.boot + otherSide + 1) * 3 + 1;

export function crowdRig() {
  const people = Array.from({ length: perEnd * 2 }, (_, i) => temperament(i));
  const data = new Float32Array(width * 4 * (people.length + walkFrames));
  const texture = new T.DataTexture(data, width, people.length + walkFrames, T.RGBAFormat, T.FloatType);
  const body = new T.Matrix4(), part = new T.Matrix4(), rotation = new T.Euler();
  const origin = new T.Vector3(), end = new T.Vector3(), hinge = new T.Vector3();
  const x = new T.Vector3(), y = new T.Vector3(), z = new T.Vector3(), pole = new T.Vector3();
  const target = new T.Vector3();
  let row = 0;
  const turn = new T.Matrix4(), turned = new T.Matrix4();
  let facingAway = false;

  function save(joint: number, matrix: T.Matrix4) {
    const m = (facingAway ? turned.multiplyMatrices(turn, matrix) : matrix).elements;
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

  // Shared distance-indexed walk cycle. The stance foot moves backwards
  // one half-stride while planted, then lifts to swing through.
  for (let i = 0; i < walkFrames; i++) {
    row = (people.length + i) * width * 4;
    const phase = i / walkFrames;
    const hip = 0.425 - 0.029 * Math.cos(phase * 4 * Math.PI);
    body.makeRotationX(0.1).setPosition(0, hip, 0.26);
    save(bone.body, body);
    save(bone.head, part.makeRotationX(0.15).setPosition(0, hip + 0.59, 0.34));
    for (const side of [-1, 1]) {
      const k = side < 0 ? 0 : otherSide;
      const t = (phase + (side < 0 ? 0 : 0.5)) % 1;
      const swing = max(0, t * 2 - 1);
      const foot = t < 0.5 ? 0.26 - 1.04 * t : -0.26 * Math.cos(swing * Math.PI);
      origin.set(side * 0.092, hip, 0.26);
      end.set(side * 0.098, -0.35 + 0.13 * sin(swing * Math.PI), 0.26 + foot);
      pole.set(side * 0.13, 0, 1);
      limb(k + bone.thigh, 0.413, 0.411);
      save(k + bone.boot, part.makeRotationX(0.2 * sin(swing * Math.PI * 2)).setPosition(end));
      origin.set(side * 0.18, hip + 0.475, 0.31);
      end.set(side * 0.23, hip - 0.028, 0.37 - foot * 0.58);
      pole.set(side * 0.15, -0.4, -1);
      limb(k + bone.upper, 0.298, 0.261);
      save(k + bone.hand, part.makeRotationX(2.8).setPosition(end));
    }
  }

  function sample(time: number, cues: readonly CrowdCue[], welcome: number, teams?: Matchday["teams"]) {
    let raised = false;
    for (let i = 0; i < people.length; i++) {
      row = i * width * 4;
      const person = people[i], { style, phase, tempo, lead, enthusiasm } = person;
      const { up, roar, slump, clap, pump, tense, appeal, gap, bounce, sway, fidget, glance, movement: move, turn: angle } =
        reaction(person, time, cues, welcome, teams);
      facingAway = angle > 0;
      if (facingAway) turn.makeRotationY(angle).setPosition(-0.25 * sin(angle), 0, 0.25 * (1 - Math.cos(angle)));
      const expression = row + width * 4 - 4;
      const link = move?.link ?? 0, five = move?.five ?? 0, pair = link + five;
      const flight = move?.flight ?? 0, dip = move?.compression ?? 0;
      const high = move?.high ?? 0, scarf = move?.scarf ?? 0;
      const face = move?.cover ?? 0, crown = move?.crown ?? 0;
      const neighbour = person.partner, extra = person.extraReach;
      // Some turn and punch the air with one hand. Others draw both
      // fists back to their chest between bursts. Don't break contacts.
      const single = style < 0.43;
      const draw = move ? T.MathUtils.smoothstep(sin(move.punch * 0.39 + phase), 0.12, 0.96) *
        roar * (1 - max(pair, high, scarf, move.spread, move.chorus)) : 0;
      data[expression] = max(move?.voice ?? 0, roar * (move ? 0.68 : 1), pump * (move ? 0.48 : 1), 0.7 * clap, 0.55 * appeal, 0.46 * slump);
      const watch = (1 - max(slump, roar, pair, scarf, appeal, Math.abs(glance), angle / Math.PI)) *
        (1 - (style > 0.75 ? fidget * (1 - up) : 0));
      data[expression + 3] = scarf > 0.18 ? T.MathUtils.smoothstep(scarf, 0.18, 0.62) : -watch;
      if (data[expression + 3] > 0) raised = true;
      const breath = sin(time * (1.5 + tempo * 0.59) + phase);
      const rocking = 0.31 * breath + 0.69 * glance;
      // Gather over the feet to rise. A linked pair dips in unison, while
      // an individual jumper compresses before launch and after landing.
      const load = 4 * up * (1 - up);
      const bob = roar * (0.012 + enthusiasm * 0.032) * bounce * (1 - pair) * (1 - (move?.toe ?? 0));
      // The shoulders come over the feet before the hips leave the seat.
      // Sit back with knees bent instead of sinking vertically through it.
      const stand = up * (0.52 + 0.48 * up);
      const height = 0.036 + 0.409 * stand - bob + flight - dip -
        link * (0.045 + 0.042 * sin(move?.sharedBeat ?? 0));
      const forward = 0.02 + 0.235 * up + 0.064 * load;
      const hunch = slump * (style < 0.39 ? 0.29 : 0.08);
      const lean = (1 - up) * (0.06 + 0.13 * fidget) + (0.36 - 0.18 * up) * load + 0.12 * tense * (1 - slump) + hunch -
        0.061 * roar + 0.009 * breath + 1.24 * dip + 0.12 * face;
      const yaw = (0.072 * rocking + lead * (0.12 * pump + 0.1 * fidget - 0.19 * draw)) * (1 - pair) +
        (move?.turn ?? 0) + neighbour * (0.76 * five + 0.2 * link);
      const roll = sway * (1 - pair) + (move?.sway ?? 0) - neighbour * 0.119 * link;
      const shift = neighbour * (link * (0.036 + 0.27 * extra) + five * 0.23 * extra);
      body.makeRotationFromEuler(rotation.set(lean, yaw, roll, "YXZ")).setPosition(-roll * 0.18 + shift, height, forward);
      save(bone.body, body);
      const nod = 0.053 * clap * (1 - gap) + 0.022 * breath + 0.14 * face - 0.12 * crown;
      const look = 0.38 * glance * (1 - max(pair, roar, slump)) + neighbour * (0.58 * five + 0.48 * link) + (move?.shake ?? 0) * 0.33 + (move?.turn ?? 0) * 0.69;
      part.makeRotationFromEuler(rotation.set(0.106 - 0.73 * lean + 0.28 * slump - 0.125 * roar + nod, look, -roll * 0.45, "YXZ"));
      part.setPosition(0, 0.595 + 0.004 * breath, 0.026).premultiply(body);
      save(bone.head, part);

      for (let side = -1; side <= 1; side += 2) {
        const offset = side < 0 ? 0 : otherSide;
        origin.set(side * 0.092, -0.012, 0).applyMatrix4(body);
        // Roll over the toe on takeoff and reverse on landing.
        const pitch = (move?.toe ?? 0) * (side === lead ? 0.24 : 0.18);
        const heel = 0.18 * sin(pitch) - 0.067 * (1 - Math.cos(pitch));
        end.set(side * (0.098 + tempo * 0.045), -0.35 + flight + heel, 0.312 + 0.049 * style - flight * 0.33);
        pole.set(side * (0.16 + 0.15 * (1 - up)), 0, 1);
        limb(offset + bone.thigh, 0.413, 0.411);
        save(offset + bone.boot, part.makeRotationFromEuler(rotation.set(pitch, side * 0.15, 0, "YXZ")).setPosition(end));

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
        const lift = max(pump * (main ? 1 : 0.45), roar * (main || !single ? 1 : 0.54));
        const accent = main || style > 0.57 ? 1 : 0.38;
        const beat = time * (8 + 2 * tempo) + phase + side * 0.63;
        const punch = sin(beat + 0.38 * sin(beat * 0.47)) * (0.64 + 0.36 * sin(beat * 0.26));
        const reach = accent * (0.25 + 0.21 * enthusiasm + 0.082 * punch);
        end.lerp(target.set(side * (0.132 + 0.08 * style + 0.04 * punch), 0.47 + reach, 0.353 - 0.35 * reach), lift);
        end.z += 0.115 * 4 * lift * (1 - lift);
        end.lerp(target.set(side * (0.256 + tempo * 0.095), 0.46 + 0.15 * rocking, 0.409), appeal);
        const head = move ? (main ? move.temple : 0) : style > 0.77 || (main && style > 0.39) ? slump : 0;
        end.lerp(target.set(side * 0.113, 0.724 + 0.036 * tempo, 0.154), head);
        end.z += 0.52 * head * (1 - head);
        if (move) {
          const stroke = (1 - Math.cos(move.punch - (main ? 0 : 0.5 + tempo))) * 0.5;
          end.lerp(target.set(side * (0.3 + 0.07 * stroke), 0.85 + 0.1 * stroke, 0.14), move.spread);
          end.lerp(target.set(side * 0.166, 0.49 + 0.47 * stroke, 0.41 - 0.28 * stroke), move.drive * (main ? 1 : 0.72));
          end.lerp(target.set(side * 0.21, 0.58 + 0.39 * move.beatLift, 0.34 - 0.22 * move.beatLift), move.chorus * (main ? 1 : 0.62));
          const recover = !main && single ? max(draw, roar * (1 - move.spread)) : draw * (0.45 + 0.44 * tempo);
          end.lerp(target.set(side * 0.162, 0.37 + 0.07 * stroke, 0.235), recover);
          end.lerp(target.set(side * (0.041 + 0.18 * gap), 0.953 - 0.04 * gap, 0.219), high);
          end.lerp(target.set(side * 0.311, 0.959 + side * 0.036 * sin(time * 5 + phase), 0.158), scarf);
          end.lerp(target.set(side * 0.057, 0.624, 0.191), face);
          end.lerp(target.set(side * 0.109, 0.791, 0.08), crown);
          end.z += 0.45 * max(high * (1 - high), scarf * (1 - scarf), crown * (1 - crown));
        }
        end.applyMatrix4(body);
        const inside = side === neighbour;
        if (move && inside) {
          // Reach in seat space so turning the torso doesn't move the
          // contact point. Stagger the two arms across the shoulders.
          end.lerp(target.set(side * (0.092 + 0.16 * move.contact + 0.5 * extra), height + 0.76, forward + 0.296 - 0.16 * extra), five);
          end.lerp(target.set(side * (0.48 + 0.72 * extra), height + 0.48 + side * 0.064, forward - 0.128), link);
          end.y += 0.65 * link * (1 - link);
        }
        origin.set(side * 0.183, 0.479 + 0.023 * lift, 0.006).applyMatrix4(body);
        const over = max(high, scarf, crown, inside ? five : 0);
        pole.set(side * (0.31 - lift * 0.09 - head * 0.12 + 0.41 * over), -1, -0.34 + lift * 0.55 + 0.54 * over).transformDirection(body);
        if (inside) pole.lerp(target.set(0, 0.28 * side, -1), link);
        // Keep the elbow outside the arm plane as the hand sweeps past
        // the shoulder, particularly on the way around a neighbour.
        if (move) pole.x += side * (0.36 * 4 * lift * (1 - lift) + (inside ? 1.8 * link * (1 - link) : 0));
        limb(offset + bone.upper, 0.298, 0.261);

        // The palm turns in for the clap. Fists follow the forearm and the
        // hands at the temples turn toward the top of the head.
        const rest = 1 - max(appeal, lift, head, chin, applause);
        const inward = 0.09 + (0.12 + 0.35 * gap) * applause + head * 0.46 + 0.19 * lift;
        const tilt = 0.28 + (1.31 + 1.18 * up - 0.22 * fold) * rest + 1.03 * appeal;
        const open = max(high, face, crown, move?.spread ?? 0, inside ? pair : 0);
        const wrist = lerp(tilt, 0.1 - 0.4 * crown, max(open, scarf));
        const bend = lerp(inward, 0.14 * high + 1.02 * crown - (inside ? 1.61 * link : 0), open);
        part.makeRotationFromEuler(rotation.set(wrist, -side * (fold * 1.14 * rest + 0.25 * lift) * (1 - open), side * bend, "YXZ"));
        save(offset + bone.hand, part.setPosition(end));
        data[expression + (side < 0 ? 1 : 2)] = max(scarf, lift, move?.drive ?? 0, 0.3 * rest) * (1 - open);
      }
    }
    texture.needsUpdate = true;
    return raised;
  }
  return { texture, sample };
}
