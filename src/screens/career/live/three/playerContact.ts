import * as T from "three";
import type { MatchFrame } from "../matchFrame";
import { isBallImpact, moveFrame } from "../tracking";
import { Spring } from "./gaitBlend";
import { palmReach } from "./ik";
import { ease } from "./motion";

const { clamp } = T.MathUtils;
const { sin, cos, hypot } = Math;

function body() {
  return {
    active: false, fixed: false, mass: 76, width: 0.3,
    // Room for the pelvis, direction of pressure, closing load and high ball.
    x: 0, z: 0, nx: 0, nz: 0, load: 0, impact: 0, high: 0,
  };
}
type Body = ReturnType<typeof body>;

/** One shared solution in pitch space before either of the two rigs moves.
 * Read the match tracks only. Neither ownership nor a tackle comes from here. */
export class PlayerContacts {
  readonly bodies = Array.from({ length: 22 }, body);

  solve(f: MatchFrame, busy: (slot: number) => boolean, build: (slot: number) => { weight_kg?: number; shoulder_width?: number } | undefined) {
    const { bodies } = this;
    for (let i = 0; i < bodies.length; i++) {
      const p = f.coords[i], b = bodies[i];
      b.x = b.z = b.nx = b.nz = b.load = b.impact = b.high = 0;
      b.active = !!p && !p.gk && !busy(i) && f.possession.phase !== "dead" && f.taking?.slot !== i;
      b.fixed = f.carrierIdx === i;
      if (!b.active) continue;
      const look = build(i);
      b.mass = clamp(look?.weight_kg ?? 76, 50, 115);
      b.width = 0.31 + 0.0007 * (clamp(look?.shoulder_width ?? 50, 0, 100) - 50);
    }
    for (const move of f.moves) {
      const b = bodies[move.slot];
      if (!b?.active || isBallImpact(move)) continue;
      const age = (f.viewFrame - moveFrame(move, f.fps)) / f.fps;
      // Preserve the recorded reach and the runner's own evasion or fall.
      if ((move.kind === "contact" && age >= 0 && age < 2) ||
          (move.kind === "tackle" && age >= -0.22 && age < 0.65) || move.kind === "throw") {
        b.active = false;
      }
      if (move.contact && Math.abs(age) < 0.35) b.fixed = true;
    }
    for (let i = 0; i < 11; i++) {
      const a = bodies[i];
      if (!a.active) continue;
      const p = f.coords[i]!;
      for (let j = 11; j < 22; j++) {
        const b = bodies[j];
        if (!b.active) continue;
        const q = f.coords[j]!;
        const dx = q.xm - p.xm, dz = q.ym - p.ym;
        if (dx * dx + dz * dz > 2.4 ** 2) continue;
        const vx = q.vx - p.vx, vz = q.vy - p.vy;
        const gap = hypot(dx, dz);
        const closing = -(dx * vx + dz * vz) / Math.max(0.05, gap);
        // For a fast crossing, open a lane perpendicular to relative travel.
        // A purely radial push would reverse at the instant the tracks cross.
        const speed = hypot(vx, vz);
        const sweep = ease((speed - 1.2) / 2.4);
        const miss = (dx * vz - dz * vx) / Math.max(0.01, speed);
        const lane = Math.sign(miss) || 1;
        const along = (dx * vx + dz * vz) / Math.max(0.01, speed);
        const arc = sweep * (1 - ease((Math.abs(miss) - 0.22) / 0.34));
        let nx = gap > 0.02 ? dx / gap : sin(p.angle);
        let nz = gap > 0.02 ? dz / gap : -cos(p.angle);
        if (arc > 0) {
          nx += (lane * vz / speed - nx) * arc;
          nz += (-lane * vx / speed - nz) * arc;
          const d = hypot(nx, nz) || 1;
          nx /= d;
          nz /= d;
        }
        const space = a.width + b.width;
        const anticipate = Math.max(0, -along - speed * 0.14, along);
        // Lead the short room filter by one time constant on an approach.
        const radial = gap - clamp(closing * 0.055, -0.055, 0.085);
        const distance = radial + (hypot(miss, anticipate) - radial) * arc;
        if (distance > space + 0.48) continue;
        const overlap = space - distance;
        const room = Math.max(0, overlap) + Math.max(0, 0.12 - Math.abs(overlap)) ** 2 / 0.48;
        // A player with a foot or head meeting the ball keeps the exact track.
        const wa = a.fixed ? 0 : b.fixed ? 1 : b.mass / (a.mass + b.mass);
        const wb = b.fixed ? 0 : 1 - wa;
        a.x -= room * wa * nx;
        a.z -= room * wa * nz;
        b.x += room * wb * nx;
        b.z += room * wb * nz;
        // Anticipate the shoulder, take the weight, then release on separation.
        const load = ease((space + 0.41 - gap + clamp(closing * 0.08, -0.06, 0.12)) / 0.47);
        if (load <= 0) continue;
        const hit = ease(closing / 2.8) * ease((space + 0.16 - gap) / 0.25);
        const high = ease((f.bz - 0.85) / 0.85) * ease((3.5 - hypot(f.bm - p.xm - dx / 2, f.bym - p.ym - dz / 2)) / 2);
        accumulate(a, nx, nz, load, hit, high);
        accumulate(b, -nx, -nz, load, hit, high);
      }
    }
    for (const b of bodies) {
      if (!b.active) continue;
      const cap = Math.max(1, hypot(b.x, b.z) / 0.35);
      b.x /= cap;
      b.z /= cap;
      // A crowd can squeeze from both sides. Do not choose a new nearest
      // shoulder every time two players exchange places.
      const divisor = Math.max(1, b.load);
      b.nx /= divisor;
      b.nz /= divisor;
      b.load = Math.min(1, b.load);
    }
  }
}

function accumulate(b: Body, x: number, z: number, load: number, hit: number, high: number) {
  b.nx += x * load;
  b.nz += z * load;
  b.load += load;
  b.impact = Math.max(b.impact, hit * 76 / b.mass);
  b.high = Math.max(b.high, high * load);
}

const hand = new T.Vector3();

/** Store responses in world axes, so a turn doesn't swap the leading arm. */
export class ContactPose {
  private readonly x = new Spring();
  private readonly z = new Spring();
  private readonly squeeze = new Spring();
  private readonly impact = new Spring();
  private readonly high = new Spring();
  private across = 0;
  private ahead = 0;
  private weight = 0;
  private brace = 0;
  private aerial = 0;

  update(b: Body, yaw: number, free: number, dt: number, reset: boolean) {
    const x = this.x.to(b.nx, 23, dt, reset);
    const z = this.z.to(b.nz, 23, dt, reset);
    this.across = (x * cos(yaw) - z * sin(yaw)) * free;
    this.ahead = (x * sin(yaw) + z * cos(yaw)) * free;
    this.weight = this.squeeze.to(b.load, 23, dt, reset) * free;
    this.brace = this.impact.to(b.impact, 29, dt, reset) * free;
    this.aerial = this.high.to(b.high, 18, dt, reset) * free;
  }

  body(bones: T.Bone[], scale: number, carry: number) {
    if (this.weight < 0.002) return;
    const [root, spine] = bones, chest = bones[16];
    const { weight, across, ahead, brace, aerial } = this;
    // Absorb the initial collision at the knees. Contest the space with the
    // shoulder, turning side-on to protect possession, eyes still on play.
    root.position.y -= scale * (0.032 * weight + 0.052 * brace + 0.017 * aerial);
    const roll = across * (-0.17 + 0.25 * brace);
    const twist = across * (0.16 + 0.16 * carry - 0.08 * aerial);
    spine.rotateZ(0.68 * roll);
    spine.rotateX(0.065 * weight - 0.085 * ahead);
    chest.rotateZ(0.32 * roll);
    chest.rotateY(twist);
    bones[17].rotateY(-0.65 * twist + 0.19 * across * (1 - aerial));
    bones[17].rotateZ(-0.64 * roll);
  }

  arm(bones: T.Bone[], side: number, carry: number) {
    if (this.weight < 0.002) return;
    const arm = side > 0 ? 12 : 6;
    const { across, ahead, weight, brace, aerial } = this;
    const near = Math.max(0, side * across);
    const far = Math.max(0, -side * across);
    // Free arm balances outside. Keep the inside elbow bent and the hand
    // in front of the body, below the other player's face.
    bones[arm].rotateZ(side * far * (0.29 + 0.24 * brace + 0.16 * aerial));
    const front = Math.max(0, ahead);
    const fold = Math.min(1, 1.18 * near + 0.68 * front + 0.22 * Math.max(0, -ahead));
    if (fold < 0.002) return;
    // The leading player can post a forearm. The player half a step
    // behind folds theirs across the ribs instead of through the shirt.
    const lead = ease((0.08 - ahead) / 0.24);
    const post = near * (lead + (1 - lead) * 0.65 * carry);
    hand.set(
      side * (0.135 - 0.095 * near + 0.23 * post),
      -0.044 + 0.15 * post + 0.09 * aerial + 0.048 * front,
      0.24 + 0.14 * front + 0.072 * weight + 0.095 * post,
    ).applyMatrix4(bones[16].matrixWorld);
    palmReach(bones[arm], bones[arm + 1], bones[arm + 2], hand, side, 0.78 * fold, 0, undefined, true);
  }
}
