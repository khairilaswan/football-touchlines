import { isBallImpact, moveFrame } from "../tracking";
import * as T from "three";
import type { MatchMove } from "../../../../types";
import type { MatchFrame } from "../matchFrame";
import type { ArmPose } from "./celebrations";
import { contactReach, ease, legAngles } from "./motion";

const { clamp } = T.MathUtils;
const down = new T.Vector3(0, -1, 0);
const legQ = new T.Quaternion(),
  bootQ = new T.Quaternion(),
  bootEuler = new T.Euler();
export class Plant {
  private anchor = new T.Vector3();
  private correction = new T.Vector3();
  private held = false;
  private heading = 0;
  private fade = 0;
  private lastPhase = 0;
  private stepping = false;

  // Plant in pitch space. If the hips turn or shift too far during stance,
  // unweight and step out of the old anchor. Snapping to a new anchor
  // mid-stance can otherwise teleport a grounded boot by almost half a metre.
  apply(target: T.Vector3, phase: number, heading: number, stance: boolean, reset: boolean, dt: number, contact = 0) {
    const unload = 0.22;
    if (contact >= unload) stance = false;
    const turn = Math.atan2(Math.sin(this.heading - heading), Math.cos(this.heading - heading));
    const error = Math.hypot(this.anchor.x - target.x, this.anchor.z - target.z);
    if (reset || Math.abs(turn) > 1.15 || error > 1.12 || dt > 0.18) {
      this.held = this.stepping = false;
      this.fade = 0;
    }
    const cycle = phase < this.lastPhase;
    this.lastPhase = phase;
    // A pivot can end before the next gait cycle. Once the corrective
    // step has landed the new support must be able to hold immediately.
    if (!stance || cycle || this.fade === 0) this.stepping = false;
    if (this.held && stance && (Math.abs(turn) > 0.42 || error > 0.2)) this.stepping = true;
    if (stance && !this.stepping && (this.held || this.fade === 0)) {
      if (!this.held) {
        this.anchor.copy(target);
        this.heading = heading;
      }
      this.correction.subVectors(this.anchor, target);
      this.held = true;
      this.fade = 1;
    } else {
      this.held = false;
      this.fade = Math.max(0, this.fade - dt / (this.stepping ? 0.115 : 0.083));
    }
    const mix = ease(this.fade) * (1 - ease((contact - unload) / (1 - unload)));
    // Once unloaded, fade only the residual error. Blending toward a
    // stationary anchor during the swing held the ankle back for 83 ms
    // and forced the knee to catch up abruptly at sprint speeds.
    target.x += this.correction.x * mix;
    target.z += this.correction.z * mix;
    if (this.stepping) target.y += 0.043 * Math.sin(Math.PI * mix);
    return Math.atan2(Math.sin(this.heading - heading), Math.cos(this.heading - heading)) * mix;
  }
}

export function contactPoint(f: MatchFrame, m: MatchMove, target: T.Vector3) {
  const shown = f.contactOf?.(m);
  if (shown) return target.set(shown.x, 0.119 + shown.y, shown.z);
  const c = m.contact;
  return target.set(
    f.fx(c ? c[0] / 100 : f.at(m.frame, 0) / 10),
    0.119 + Math.max(0, c ? c[2] / 100 : f.at(m.frame, 2) / 10),
    f.fy(c ? c[1] / 100 : f.at(m.frame, 1) / 10),
  );
}

export function closestTouch(f: MatchFrame, slot: number) {
  let best: MatchMove | undefined;
  let distance = Infinity;
  for (const m of f.moves) {
    if (m.slot !== slot || !m.contact || isBallImpact(m) || m.kind === "throw") continue;
    const dt = Math.abs(f.viewFrame - moveFrame(m, f.fps)) / f.fps;
    if (dt > 0.35 || dt > distance) continue;
    if (dt === distance && best && (best.left !== undefined || best.kind === "keeper_touch" || best.kind === "header")) continue;
    distance = dt;
    best = m;
  }
  return best;
}

// Solve the flexion plane after accounting for lateral movement, then
// counter-rotate at the ankle to preserve sole orientation in pitch space.
const goal = new T.Vector3();
export function placeLeg(hip: T.Bone, shin: T.Bone, ankle: T.Bone, local: T.Vector3, pitch: number, turn: number) {
  goal.copy(local).sub(hip.position).divideScalar(hip.scale.y);
  const roll = clamp(Math.atan2(goal.x, Math.max(0.06, -goal.y)), -1.25, 1.25);
  const leg = legAngles(goal.z, Math.hypot(goal.y, goal.x), pitch);
  hip.rotation.set(leg.hip, 0, roll, "ZXY");
  shin.rotation.set(leg.knee, 0, 0);
  legQ.copy(hip.quaternion).multiply(shin.quaternion).invert();
  bootQ.setFromEuler(bootEuler.set(pitch, turn, 0, "YXZ"));
  ankle.quaternion.multiplyQuaternions(legQ, bootQ);
}

const local = new T.Vector3(),
  axis = new T.Vector3(),
  pole = new T.Vector3(),
  mid = new T.Vector3(),
  fore = new T.Vector3();
const upperQ = new T.Quaternion(),
  lowerQ = new T.Quaternion(),
  palmQ = new T.Quaternion();
// Two-link solver in clavicle space. The pole keeps the elbow beneath
// and outside the wrist. Stop at full extension instead of stretching.
// `across`: the hand crosses the chest, so the elbow stays out in front of it.
export function reachHand(
  arm: T.Bone,
  elbow: T.Bone,
  wrist: T.Bone,
  point: T.Vector3,
  side: number,
  blend: number,
  wristTarget = false,
  across = false,
) {
  const parent = arm.parent!;
  parent.worldToLocal(local.copy(point)).sub(arm.position);
  const length = local.length();
  if (length < 0.001 || blend <= 0) return;
  axis.copy(local).normalize();
  // Bone offsets, so a rig with other arm lengths (the MakeHuman body) reaches true.
  const upper = elbow.position.length() * arm.scale.y,
    lower = wrist.position.length() * arm.scale.y;
  const distance = clamp(length - (wristTarget ? 0 : 0.17), Math.abs(upper - lower) + 0.004, upper + lower - 0.001);
  const along = (upper ** 2 - lower ** 2 + distance ** 2) / (2 * distance);
  if (across) pole.set(side, -0.55, 0.75);
  else pole.set(side * 0.58, -1, -0.4);
  pole.addScaledVector(axis, -pole.dot(axis));
  if (pole.lengthSq() < 0.00001) pole.crossVectors(axis, down);
  mid
    .copy(axis)
    .multiplyScalar(along)
    .addScaledVector(pole.normalize(), Math.sqrt(Math.max(0, upper ** 2 - along ** 2)));
  fore.copy(axis).multiplyScalar(distance).sub(mid).normalize();
  upperQ.setFromUnitVectors(down, mid.normalize());
  lowerQ.setFromUnitVectors(down, fore);
  // When targeting the wrist itself keep the hand in line with the
  // forearm. The caller can then roll the palm onto a thigh or a prop.
  if (wristTarget) palmQ.identity();
  else palmQ.setFromUnitVectors(down, axis).premultiply(legQ.copy(lowerQ).invert());
  lowerQ.premultiply(legQ.copy(upperQ).invert());
  arm.quaternion.slerp(upperQ, blend);
  elbow.quaternion.slerp(lowerQ, blend);
  wrist.quaternion.slerp(palmQ, blend);
}

const hinge = new T.Vector3(), normal = new T.Vector3(), basis = new T.Matrix4();
const guide = new T.Quaternion(), frontHinge = new T.Vector3(1, 0, 0);
// Solve to the centre of the palm. Include the palm in the lower link so
// the wrist stays neutral, even as the ball passes behind the head.
// Build the shoulder from the elbow hinge, avoiding the singularity of a
// shortest-arc rotation from straight down to straight up.
export function palmReach(
  arm: T.Bone, elbow: T.Bone, wrist: T.Bone, point: T.Vector3, side: number, blend: number, overhead = 0, braceYaw?: number,
  compact = false,
) {
  if (blend <= 0) return;
  arm.parent!.worldToLocal(local.copy(point)).sub(arm.position);
  const length = local.length();
  if (length < 0.001) return;
  axis.copy(local).divideScalar(length);
  const a = elbow.position.length() * arm.scale.y;
  const b = (wrist.position.length() + 0.085 * wrist.scale.y) * arm.scale.y;
  const d = clamp(length, Math.abs(a - b) + 0.04, a + b - 0.002);
  const along = (a * a - b * b + d * d) / (2 * d);
  pole.set(side * (compact ? 0.15 : 0.48 + 0.42 * overhead), -1 + 0.82 * overhead, -0.34 + 1.34 * overhead);
  if (braceYaw !== undefined) {
    // The lower elbow points back towards the boots as the palm plants.
    pole.set(-side * Math.cos(braceYaw), 0.08, side * Math.sin(braceYaw));
    pole.applyQuaternion(arm.parent!.getWorldQuaternion(guide).invert());
  }
  pole.addScaledVector(axis, -pole.dot(axis));
  if (pole.lengthSq() < 1e-6) pole.crossVectors(axis, down);
  mid.copy(axis).multiplyScalar(along).addScaledVector(pole.normalize(), Math.sqrt(Math.max(0, a * a - along * along)));
  fore.copy(axis).multiplyScalar(d).sub(mid).normalize();
  hinge.crossVectors(fore, mid).normalize();
  const bend = Math.acos(clamp(mid.normalize().dot(fore), -1, 1));
  mid.negate();
  normal.crossVectors(hinge, mid);
  upperQ.setFromRotationMatrix(basis.makeBasis(hinge, mid, normal));
  // Route a high reach through a forward lift. Directly blending from
  // the set to an overhead catch can switch arcs at the 180-degree seam.
  if (overhead > 0 && blend < 1) {
    guide.setFromAxisAngle(frontHinge, -1.44);
    const through = overhead * 2 * blend * (1 - blend);
    arm.quaternion.slerp(guide, through / (1 - blend * blend));
    arm.quaternion.slerp(upperQ, blend * blend + (1 - overhead) * blend * (1 - blend));
  } else arm.quaternion.slerp(upperQ, blend);
  elbow.quaternion.slerp(lowerQ.setFromAxisAngle(frontHinge, -bend), blend);
  // Roll the palm towards the other hand without bending at the wrist.
  const roll = Math.atan2(normal.crossVectors(hinge, fore).x, Math.max(0.08, hinge.x));
  wrist.quaternion.slerp(palmQ.setFromAxisAngle(upAxis, clamp(roll, -1.2, 1.2)), blend);
}
const upAxis = new T.Vector3(0, 1, 0);

/** Roll a bent arm about the shoulder-to-palm line as the keeper lands.
 * The elbow can rest on the pitch without moving the glove off the ball.
 * An elbow on its way past underneath does not jump to the other side: there
 * the body gives way by the few centimetres that this returns. */
export function groundElbow(arm: T.Bone, elbow: T.Bone, wrist: T.Bone) {
  const floor = 0.055;
  if (elbow.matrixWorld.elements[13] >= floor) return 0;
  const parent = arm.parent!;
  parent.worldToLocal(axis.set(0, -0.085, 0).applyMatrix4(wrist.matrixWorld)).sub(arm.position).normalize();
  parent.worldToLocal(mid.setFromMatrixPosition(elbow.matrixWorld)).sub(arm.position);
  const e = parent.matrixWorld.elements;
  normal.set(e[1], e[5], e[9]);
  // The elbow traces a circle perpendicular to the arm's reach.
  const along = mid.dot(axis);
  const centre = arm.matrixWorld.elements[13] + along * normal.dot(axis);
  mid.addScaledVector(axis, -along);
  normal.addScaledVector(axis, -normal.dot(axis));
  const radius = mid.length() * normal.length();
  if (radius < 1e-5) return 0;
  const angle = Math.atan2(hinge.crossVectors(normal, mid).dot(axis), normal.dot(mid));
  const limit = Math.acos(clamp((floor - centre) / radius, -1, 1));
  const below = smooth((Math.abs(angle) - Math.PI + 0.6) / 0.6) * (1 - smooth((floor - centre + radius - 0.04) / 0.04));
  arm.quaternion.premultiply(upperQ.setFromAxisAngle(axis, (clamp(angle, -limit, limit) - angle) * (1 - below)));
  arm.updateMatrixWorld(true);
  return Math.min(0, elbow.matrixWorld.elements[13] - floor);
}

// Sliding on both knees: thighs forward of the hips, shins flat behind them
// and the insteps on the grass.
const THIGH = -0.6;
export function kneelLeg(hip: T.Bone, shin: T.Bone, ankle: T.Bone, side: number, weight: number) {
  const mix = (bone: T.Bone, x: number, y: number, z: number) =>
    bone.quaternion.slerp(bootQ.setFromEuler(bootEuler.set(x, y, z, "ZXY")), weight);
  mix(hip, THIGH, 0, side * 0.13);
  mix(shin, Math.PI / 2 - THIGH, 0, 0);
  mix(ankle, 1.15, 0, 0);
}
/** Pelvis height with the knees just on the turf. */
export function kneelHeight(p: { leg: number; scale: number }) {
  return p.scale * (0.435 * p.leg * Math.cos(THIGH) + 0.018) + 0.05;
}

const gestureAngle = new T.Euler();
const gestureTurn = new T.Quaternion();
const gesturePoint = new T.Vector3();

/** Blend from the current stride or seated pose. A palm turning upwards
 * rolls mostly at the forearm. Don't wind the wrist up at the same time. */
export function gestureArm(bones: T.Bone[], side: number, a: ArmPose, free: number, grip?: T.Vector2) {
  const j = side === 1 ? 12 : 6;
  const w = a.weight * free;
  if (w) {
    const roll = side * (a.palmUp ?? 0);
    const swivel = side * (a.swivel ?? 0);
    const shoulder = bones[j].quaternion;
    // Lift a bent arm in front of the chest en route to a high pose.
    // A direct shortest-arc blend can flip behind the back near vertical.
    const through = ease((a.out - 1.74) / 0.86) * 2 * w * (1 - w);
    if (through) shoulder.slerp(gestureTurn.setFromEuler(gestureAngle.set(-0.82, 0, side * 1.15, "ZXY")), through);
    shoulder.slerp(gestureTurn.setFromEuler(gestureAngle.set(a.pitch, swivel, side * a.out, "ZXY")), w);
    bones[j + 1].quaternion.slerp(gestureTurn.setFromEuler(gestureAngle.set(a.bend, 0.96 * roll, 0, "XYZ")), w);
    bones[j + 2].quaternion.slerp(gestureTurn.setFromEuler(gestureAngle.set(a.palm, 0.28 * roll, 0, "XYZ")), w);
  }
  if (grip) {
    const k = side === 1 ? 1 : 0;
    grip.setComponent(k, T.MathUtils.lerp(grip.getComponent(k), a.fingers ?? 0.06, free * Math.max(a.weight, a.grip, a.reach)));
  }
}

/** Solve contact only after moving the collarbone. */
export function gestureContact(bones: T.Bone[], side: number, a: ArmPose, free: number, compact = false) {
  if (!a.hold || !a.grip) return;
  const j = side === 1 ? 12 : 6;
  const arm = bones[j], elbow = bones[j + 1], wrist = bones[j + 2];
  const point = holdPoint(a, bones, side, gesturePoint);
  const weight = a.grip * free;
  // Use a hinged elbow for close contacts too. A free shortest-arc
  // elbow can change sides as the forearm folds back towards the badge.
  const high = a.hold === "crown" || a.hold === "brow" || a.hold === "highClap" || a.hold === "ear";
  palmReach(arm, elbow, wrist, point, side, weight, high ? 1 : a.hold === "crest" ? 0.35 : 0, undefined, compact);
  if (a.hold === "crest") wrist.rotateY(-0.27 * side * weight);
}

/** Hand targets follow the moving bone, including its individual build and scale. */
export function holdPoint(a: Pick<ArmPose, "hold" | "beat">, bones: T.Bone[], side: number, out: T.Vector3) {
  if (a.hold === "brow") return out.set(side * 0.095, 0.085, 0.133).applyMatrix4(bones[2].matrixWorld);
  if (a.hold === "crown") return out.set(side * 0.079, 0.162, 0.04).applyMatrix4(bones[2].matrixWorld);
  if (a.hold === "hip") return out.set(side * 0.162, 0.045, 0.075).applyMatrix4(bones[0].matrixWorld);
  if (a.hold === "highClap") return out.set(side * (0.022 + 0.18 * a.beat), 0.66 - 0.04 * a.beat, 0.32).applyMatrix4(bones[16].matrixWorld);
  if (a.hold === "ear") return out.set(side * 0.125, 0.03, 0).applyMatrix4(bones[2].matrixWorld);
  if (a.hold === "crest") return out.set(0.08, 0.175, 0.185 + 0.13 * a.beat).applyMatrix4(bones[16].matrixWorld);
  return out.set(side * (0.03 + 0.13 * a.beat), 0.17, 0.36).applyMatrix4(bones[16].matrixWorld);
}

// Shoulder girdle. The collarbone and shoulder blade carry part of every arm
// movement, about a third of it overhead. They hang a little with the arm by
// the side, rise as it goes up, and slide forward round the ribs as it
// reaches out in front, so the shoulder follows the arm instead of the arm
// turning in a fixed socket. Afterwards the arm is turned back by the same
// amount and still points where the pose aimed it; only the joint moves.
const armAxis = new T.Vector3(),
  girdle = new T.Quaternion();
/** Returns how far the arm is raised, 0 (by the side) to 1 (overhead). */
export function shrug(clavicle: T.Bone, arm: T.Bone, side: number) {
  armAxis.copy(down).applyQuaternion(arm.quaternion).applyQuaternion(clavicle.quaternion);
  const up = Math.acos(clamp(-armAxis.y, -1, 1));
  const raised = smooth((up - 0.4) / 2.5);
  girdle.copy(clavicle.quaternion);
  clavicle.rotation.z += side * (0.52 * raised ** 1.5 - 0.04 * (1 - smooth(up / 0.9)));
  // Forward to a hand held out in front, and half as far back behind the hip.
  const ahead = armAxis.z * (1 - 0.6 * raised);
  clavicle.rotation.y -= side * (ahead > 0 ? 0.28 : 0.16) * ahead;
  arm.quaternion.premultiply(girdle.premultiply(clavicle.quaternion.clone().invert()));
  return raised;
}
const smooth = (t: number) => (t <= 0 ? 0 : t >= 1 ? 1 : t * t * (3 - 2 * t));

// The match engine resolves duels within a reach radius. During flight
// only, offset the animated body into that radius. The feet trail the
// lunge. Never rewrite the recorded pitch track or the ball trajectory.
const delta = new T.Vector3(),
  other = new T.Vector3();
export function aerialReach(
  root: T.Bone,
  head: T.Bone,
  left: T.Bone,
  right: T.Bone,
  point: T.Vector3,
  age: number,
  kind: "header" | "catch" | "parry",
) {
  const weight = 1 - ease(Math.abs(age) / 0.35);
  if (!weight) return;
  const header = kind === "header";
  delta.setFromMatrixPosition(header ? head.matrixWorld : left.matrixWorld);
  if (!header) {
    other.setFromMatrixPosition(right.matrixWorld);
    if (kind === "catch") delta.lerp(other, 0.5);
    else if (other.distanceToSquared(point) < delta.distanceToSquared(point)) delta.copy(other);
  }
  delta.subVectors(point, delta);
  const dist = delta.length();
  const elbow = left.children[0];
  const arm = (elbow.position.length() + elbow.children[0].position.length() - 0.02) * left.scale.y;
  const reach = header ? 0.218 : (arm + 0.075) * root.scale.y;
  if (dist <= reach) return;
  delta.multiplyScalar((dist - reach) / dist).clampLength(0, header ? 1.13 : 0.62);
  delta.y = clamp(delta.y, header ? -0.32 : -0.19, 0.34);
  root.position.addScaledVector(delta, weight);
  root.updateMatrixWorld(true);
}

export function bootTurn(surface?: MatchMove["surface"]) {
  return surface === "inside" ? 0.49 : surface === "outside" ? -0.27 : 0;
}

// Cushion a long first touch by bending the supporting knee. The planted
// foot stays fixed in world space while the pelvis moves over it.
export function bootTarget(
  root: T.Bone,
  hip: T.Bone,
  impact: T.Vector3,
  yaw: number,
  side: number,
  weight: number,
  drive: boolean,
  out: T.Vector3,
  surface?: MatchMove["surface"],
  carrying = false,
) {
  const scale = root.scale.y;
  const sole = surface === "sole";
  const front = drive || surface === "instep" || surface === "toe";
  let forward = surface === "heel" ? -0.18 : front ? 0.198 * scale + 0.112 : 0.123 * scale;
  let inside = front || sole || surface === "heel" ? 0 : side * (surface === "outside" ? -1 : 1) * (0.119 + 0.046 * scale);
  let turn = bootTurn(surface);
  if (carrying && !sole && surface !== "heel") {
    // Work in the boot's frame. Rotate the contact offset with the
    // ankle, otherwise opening the foot leaves a gap to the ball.
    const lateral = side * ((impact.x - root.position.x) * Math.cos(yaw) - (impact.z - root.position.z) * Math.sin(yaw));
    const room = 0.055 * scale - lateral;
    // An outside touch cannot cross through the standing leg. Round it
    // onto the toe as it approaches the midline.
    const toe = surface === "outside" ? ease((room + 0.145) / 0.15) : 0;
    const angle = Math.atan2(side * inside, forward) * (1 - toe);
    const radius = T.MathUtils.lerp(Math.hypot(inside, forward), 0.198 * scale + 0.112, toe);
    const limit = Math.asin(clamp(room / radius, -1, 1));
    turn = clamp(angle - limit, -0.6, turn);
    inside = side * radius * Math.sin(angle - turn);
    forward = radius * Math.cos(angle - turn);
  }
  out.set(
    impact.x - Math.sin(yaw) * forward + Math.cos(yaw) * inside,
    Math.max(0.109 * scale, impact.y + (sole ? 0.176 : -0.02)),
    impact.z - Math.cos(yaw) * forward - Math.sin(yaw) * inside,
  );
  if (weight <= 0) return turn;
  delta.setFromMatrixPosition(hip.matrixWorld).sub(out);
  // Shift the pelvis so the boot can hit its target before the knee
  // starts easing into full extension.
  const length = delta.length();
  const reach = contactReach * hip.scale.y * scale;
  if (length <= reach) return turn;
  delta.multiplyScalar((length - reach) / length).clampLength(0, 0.265);
  delta.y = clamp(delta.y, 0, 0.148);
  root.position.addScaledVector(delta, -weight);
  root.updateMatrixWorld(true);
  return turn;
}
