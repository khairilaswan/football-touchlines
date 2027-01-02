import * as T from "three";
import { Guest, hold, type Chair, type Scene } from "../../talk/press3d/guest";
import type { Dressed } from "../../talk/press3d/person";
import { COUNTER, SEAT, TOP, type Late } from "./plan";
import { glassAt, held } from "./things";

// Somebody who eats here, from the counter to the last mouthful. Everybody else
// already sits when the picture opens.

const { min, max, sin, cos, exp, PI } = Math;
const { smoothstep, lerp } = T.MathUtils;

/** What a person needs of a body, in match kit or in everyday clothes. */
export type Body = Pick<Dressed, "mesh" | "bones" | "profile" | "surface" | "materials" | "holds" | "detail" | "dispose">;

/** Metres a second with a tray in the hands. */
const SPEED = 1.08;
/** Seconds to put the tray down, and to sit. */
const PUT = 1.15,
  SITS = 1.35;
/** How far the chair stands back until somebody sits on it. */
const BACK = 0.44;
/** The tray in the hands: its height, and how much nearer it is than on the table. */
const CARRIED = { y: 1.0, z: -0.13 },
  ON_RAIL = { y: COUNTER.height - 0.05, z: -0.18 };
const turn = (from: number, to: number) => Math.atan2(sin(to - from), cos(to - from));

export class Diner {
  readonly guest: Guest;
  /** The tray with everything on it, and the glass and the fork. */
  readonly meal = new T.Matrix4();
  readonly glass = new T.Matrix4();
  readonly fork = new T.Matrix4();
  /** How far the chair is from its place. */
  back = 0;
  private readonly trip?: { curve: T.CatmullRomCurve3; long: number; leaves: number };
  private stage: "counter" | "walks" | "puts" | "sits" | "seated" = "seated";
  private since = 0;
  private gone = 0;
  private yaw = PI;
  private readonly before: { turns: T.Quaternion[]; at: T.Vector3 } = { turns: [], at: new T.Vector3() };
  private readonly tray = { ...ON_RAIL };

  constructor(
    readonly seat: Chair,
    readonly body: Body,
    own: number,
    readonly dish: number,
    late?: Late,
  ) {
    this.guest = new Guest({ ...seat }, "meal", body, own, TOP);
    if (late) {
      const curve = new T.CatmullRomCurve3(late.way.map(([x, z]) => new T.Vector3(x, 0, z)), false, "centripetal");
      this.trip = { curve, long: curve.getLength(), leaves: late.leaves };
      this.stage = "counter";
      this.back = BACK;
    } else body.surface.sit(SEAT + 0.008);
  }
  get seated() {
    return this.stage === "seated";
  }

  step(dt: number, scene: Scene, calm: boolean) {
    const { guest, trip, tray } = this,
      { time } = scene;
    if (trip && !this.seated) this.comes(dt, time, trip);
    if (this.stage === "seated" || this.stage === "sits") {
      Object.assign(guest.chair, this.seat);
      guest.step(dt, scene, calm);
      if (this.stage === "sits") this.lowers(time);
    }
    const { x, z, yaw } = guest.chair;
    const settled = this.stage === "seated" || this.stage === "sits";
    this.meal.makeRotationY(yaw).setPosition(x + sin(yaw) * (settled ? 0 : tray.z), settled ? TOP : tray.y, z + cos(yaw) * (settled ? 0 : tray.z));
    const { bones } = this.body;
    if (guest.drinks && this.seated) this.glass.copy(bones[14].matrixWorld).multiply(held(1));
    else this.glass.copy(this.meal).multiply(shift.makeTranslation(glassAt(1)));
    if (this.seated) this.fork.copy(bones[8].matrixWorld);
    else this.fork.makeScale(0, 0, 0);
  }

  private comes(dt: number, time: number, { curve, long, leaves }: NonNullable<Diner["trip"]>) {
    const { guest, tray, seat } = this;
    const next = (stage: Diner["stage"]) => {
      this.stage = stage;
      this.since = time;
    };
    if (this.stage === "counter" && time >= leaves) next("walks");
    const walks = this.stage === "walks",
      left = long - this.gone;
    let speed = 0;
    if (walks) {
      speed = SPEED * min(1, 0.3 + this.gone / 0.6, 0.16 + left / 0.55);
      this.gone = min(long, this.gone + speed * dt);
    }
    const u = this.gone / long,
      at = curve.getPointAt(u, spot),
      way = curve.getTangentAt(min(0.999, u), ahead);
    // The last steps turn him to the table.
    const wish = this.stage === "counter" ? PI : left < 0.42 ? seat.yaw : Math.atan2(way.x, way.z);
    this.yaw += turn(this.yaw, wish) * (1 - exp(-dt * 5.5));
    if (walks && left < 0.015 && Math.abs(turn(this.yaw, seat.yaw)) < 0.12) next("puts");
    const puts = this.stage === "puts" ? (time - this.since) / PUT : 0,
      low = smoothstep(puts, 0, 0.62),
      bent = low * (1 - 0.35 * smoothstep(puts, 0.72, 1));
    if (this.stage === "counter") Object.assign(tray, ON_RAIL);
    else {
      const k = 1 - exp(-dt * 4);
      tray.y = this.stage === "puts" ? lerp(CARRIED.y, TOP, low) : lerp(tray.y, CARRIED.y, k);
      tray.z = this.stage === "puts" ? lerp(CARRIED.z, 0, low) : lerp(tray.z, CARRIED.z, k);
    }
    if (this.stage === "sits") return;
    guest.stand(dt, time, { x: at.x, z: at.z, yaw: this.yaw, distance: this.gone, speed, bent }, (e) =>
      hold([e * 0.245, tray.y + 0.002, 0.43 + tray.z], [-e * 0.16, -0.05, 1], [-e * 0.75, 0.62, 0], 0.5),
    );
    if (puts < 1) return;
    // From here on he sits, and his joints go from the one pose to the other.
    this.before.turns = this.body.bones.map((b) => b.quaternion.clone());
    this.before.at.copy(this.body.bones[0].position);
    next("sits");
  }

  private lowers(time: number) {
    const t = min(1, (time - this.since) / SITS),
      { bones, surface } = this.body,
      [root, spine] = bones,
      k = smoothstep(t, 0, 0.92);
    const seat = spot.copy(root.position);
    bones.forEach((b, i) => b.quaternion.slerpQuaternions(this.before.turns[i], own.copy(b.quaternion), k));
    root.position.lerpVectors(this.before.at, seat, k);
    // Forward over the feet on the way down, or he would fall.
    spine.rotation.x += 0.42 * sin(PI * k);
    root.position.z -= cos(this.seat.yaw) * 0.05 * sin(PI * k);
    root.position.x -= sin(this.seat.yaw) * 0.05 * sin(PI * k);
    root.updateMatrixWorld(true);
    this.back = BACK * (1 - smoothstep(t, 0.3, 1));
    if (k > 0.6) surface.sit(SEAT + 0.008);
    if (t < 1) return;
    this.back = 0;
    this.stage = "seated";
    this.body.holds(new T.Sphere(new T.Vector3(this.seat.x, 0.85, this.seat.z), 1.35));
  }
}

const spot = new T.Vector3(),
  ahead = new T.Vector3(),
  own = new T.Quaternion(),
  shift = new T.Matrix4();

/** A cook behind the counter, who fills one plate after the other. */
export class Cook {
  readonly guest: Guest;
  constructor(
    private readonly x: number,
    readonly body: Body,
    own: number,
  ) {
    this.guest = new Guest({ x, z: COUNTER.back - 0.36, floor: 0, seat: SEAT, yaw: 0 }, "table", body, own, TOP);
  }
  step(dt: number, time: number) {
    const u = (time * 0.24 + this.guest.own) % 1,
      // Into the food, over to the plate, and back
      over = smoothstep(u, 0.3, 0.45) * (1 - smoothstep(u, 0.66, 0.8)),
      dips = max(0, sin(u * 2 * PI * 3)) * (1 - over);
    const sway = 0.05 * sin(time * 0.31 + this.guest.own * 9);
    this.guest.stand(dt, time, { x: this.x + sway, z: COUNTER.back - 0.36, yaw: 0.18 * sin(time * 0.23 + this.guest.own * 5), distance: 0, speed: 0, bent: 0.22 }, (e) =>
      e < 0
        ? hold([-0.16 + 0.24 * over, COUNTER.height + 0.24 + 0.1 * over - 0.035 * dips, 0.36 + 0.05 * over], [0.25, -0.45, 0.85], [0.6, -0.7, -0.2], 0.62)
        : hold([0.24, COUNTER.height + 0.06, 0.3], [-0.35, -0.1, 0.9], [-0.1, -1, 0], 0.25),
    );
  }
}
