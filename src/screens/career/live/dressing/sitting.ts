import * as T from "three";
import type { AthleteSurface } from "../three/athleteSurface";
import { act, hold, pose, type Act, type ArmPose } from "../three/celebrations";
import type { Identity } from "../three/identity";
import { gestureArm, gestureContact, palmReach, placeLeg, shrug } from "../three/ik";
import { benchPose } from "../three/touchlinePose";
import type { Posture, Reaction } from "./mood";
import type { Seat } from "./seats";
import type { Attention, Part } from "./roomLife";
import { routine, type Motion } from "./routine";

// One man on the bench of the dressing room: how he sits, whom he looks at,
// and what the words do to him. Nobody jumps from one state to the next.

const { sin, cos, atan2, hypot, max, min, exp } = Math;
const { clamp, lerp, smoothstep } = T.MathUtils;

interface Bearing {
  /** Of the back, forward from upright. */
  lean: number;
  /** Of the head, downwards. */
  nod: number;
  /** How much of the time and how far he turns to whoever speaks. */
  look: number;
  /** Metres that he moves back on the seat. */
  back: number;
  /** One hand or both on the head. */
  hands?: { on: NonNullable<ArmPose["hold"]>; both: boolean };
}
const bearings: Record<Posture, Bearing> = {
  sunk: { lean: 0.44, nod: 0.42, look: 0, back: 0 },
  crown: { lean: 0.5, nod: 0.36, look: 0, back: 0, hands: { on: "crown", both: true } },
  brow: { lean: 0.27, nod: 0.26, look: 0.15, back: 0, hands: { on: "brow", both: false } },
  low: { lean: 0.3, nod: 0.16, look: 0.5, back: 0 },
  back: { lean: -0.24, nod: 0.02, look: 0.85, back: 0.09 },
  calm: { lean: 0.05, nod: 0, look: 1, back: 0.03 },
  ready: { lean: 0.24, nod: -0.02, look: 1, back: -0.03 },
  keen: { lean: -0.03, nod: -0.04, look: 1, back: 0 },
};

/** Seconds that each reaction lasts. */
const lasts: Record<Reaction, number> = { start: 3.2, nod: 1.9, attend: 4.5, clap: 2.3, fist: 1.8, ease: 2.6, shake: 2.1, drop: 4.2 };
/** Rises, stays and falls again, from 0 to 1. `t` is the share of the time. */
const swell = (t: number, up: number, down: number) => smoothstep(t, 0, up) * (1 - smoothstep(t, 1 - down, 1));

export interface Room {
  /** Height of the bench. */
  seat: number;
  /** Seconds since the room was opened. */
  time: number;
  /** The eyes of the manager. */
  manager: T.Vector3;
  /** The head of whoever speaks instead of him. */
  speaker?: T.Vector3;
  attention: Attention;
}
/** How he comes in from the pitch. */
export interface State {
  /** Seconds that he has played. They soil the kit. */
  played: number;
}

export class Sitter {
  /** From -1 to 1, as his face shows it. */
  private spirit = 0;
  private want: Bearing = bearings.calm;
  private now = { ...bearings.calm, joy: 0, upset: 0, yaw: 0, rise: 0 };
  private grips = [0, 0];
  private held: ArmPose["hold"];
  private doing: { kind: Reaction; from: number; strength: number }[] = [];
  private talks = { from: -9, to: -9 };
  private fresh = true;
  private changing = 0;
  get shirtTime() { return this.changing; }
  readonly head = new T.Vector3();
  readonly hips = new T.Vector3();
  motion!: Motion;
  private readonly foot = new T.Vector3();
  /** A number from 0 to 1 that stays his. */
  readonly own: number;

  constructor(
    readonly seat: Seat,
    private readonly bones: T.Bone[],
    private readonly profile: Identity,
    private readonly surface: AthleteSurface,
    private readonly state: State,
    readonly part: Part,
  ) {
    this.own = (profile.offset * 7.31) % 1;
  }

  feel(spirit: number, posture: Posture) {
    this.spirit = spirit;
    this.want = bearings[posture];
  }
  /** `after` are the seconds until he begins. */
  react(kind: Reaction, time: number, after = 0, strength = 1) {
    // Two of the same at once would double the movement.
    this.doing = this.doing.filter((d) => d.kind !== kind && d.from + lasts[d.kind] > time);
    this.doing.push({ kind, from: time + after, strength });
  }
  speak(time: number, after: number, seconds: number) {
    this.talks = { from: time + after, to: time + after + seconds };
  }
  speaking(time: number) {
    return time >= this.talks.from && time < this.talks.to;
  }

  /** The bones and the face for this moment. `calm` leaves out the movement that nobody needs. */
  step(dt: number, room: Room, calm: boolean) {
    const { bones: b, profile, surface, seat, now, want } = this,
      { time } = room,
      ph = profile.offset;
    const jump = this.fresh || calm;
    const near = (from: number, to: number, rate: number) => (jump ? to : lerp(from, to, 1 - exp(-dt * rate)));

    // What he does on top of how he sits.
    const a: Act = act();
    const { part } = this, { standing, activity } = part;
    const focus = room.attention.at(time, part.seed);
    const motion = this.motion = routine(part, a, calm ? 0 : time, focus, this.spirit);
    if (activity === "shirt") {
      // Pause before lifting the fresh top to listen. Once it is over his face, finish pulling it on.
      if (!calm) this.changing += dt * (this.changing > 0.85 ? 1 : 1 - focus);
      motion.w = 1 - smoothstep(this.changing, 3.6, 4.4);
      motion.tilt = motion.w * (0.21 - 0.46 * smoothstep(this.changing, 0.9, 2.1));
    }
    let lean = 0,
      nod = 0,
      shake = 0,
      attention = focus * (this.spirit < -0.55 && this.own < 0.55 ? 0.35 : 1),
      down = 0,
      joy = 0,
      upset = 0,
      upright = standing ? 1 : focus * 0.48;
    for (const { kind, from, strength } of this.doing) {
      const t = (time - from) / lasts[kind],
        s = time - from;
      if (t <= 0 || t >= 1) continue;
      const w = strength * swell(t, 0.12, 0.3);
      if (kind === "start") {
        // A jolt first, and then he sits up straight.
        const jolt = strength * smoothstep(s, 0, 0.09) * exp(-max(0, s - 0.09) * 3.4);
        lean -= 0.17 * jolt;
        nod -= 0.13 * jolt;
        upright = max(upright, 0.8 * swell(t, 0.05, 0.35));
        attention = max(attention, swell(t, 0.03, 0.3));
        upset += 0.3 * jolt;
      } else if (kind === "nod") {
        nod += w * (0.05 + 0.13 * sin(s * 8.2 + ph) ** 2);
        attention = max(attention, w);
      } else if (kind === "attend") {
        attention = max(attention, w);
        upright = max(upright, 0.55 * w);
      } else if (kind === "clap") {
        for (const arm of a.arms) hold(arm, "clap", smoothstep(s, 0, 0.3) * (1 - smoothstep(t, 0.8, 1)), 0.5 + 0.5 * cos(s * 14.5 + ph));
        upright = max(upright, 0.7 * w);
        attention = max(attention, w);
        joy += 0.4 * w;
      } else if (kind === "fist") {
        const arm = a.arms[this.own * 10 > 5 ? 0 : 1];
        pose(arm, w, -0.95 - 0.16 * cos(s * 11), 0.32, -1.75);
        arm.fingers = 1;
        upright = max(upright, 0.6 * w);
        attention = max(attention, w);
        joy += 0.25 * w;
      } else if (kind === "ease") {
        lean += 0.07 * w;
        nod += 0.05 * w;
        attention = max(attention, 0.7 * w);
      } else if (kind === "shake") {
        shake += 0.24 * w * sin(s * 6.8);
        nod += 0.17 * w;
        down = max(down, 0.7 * w);
        upset += 0.35 * w;
      } else {
        nod += 0.36 * w;
        lean += 0.13 * w;
        down = max(down, w);
        upset += 0.3 * w;
      }
    }
    const said = time - this.talks.from,
      talk = calm ? Number(this.speaking(time)) : smoothstep(said, 0, 0.45) * (1 - smoothstep(time, this.talks.to - 0.5, this.talks.to));
    if (talk > 0) {
      // One open hand goes with the words.
      const arm = a.arms[this.own < 0.6 ? 0 : 1];
      pose(arm, 0.95 * talk, -0.72 - 0.13 * sin(said * 2.3), 0.24 + 0.09 * sin(said * 1.4 + 1), -1.12 - 0.22 * sin(said * 3.1));
      arm.palmUp = 0.75;
      arm.fingers = 0.12;
      nod += 0.05 * talk * sin(said * 4.1);
      attention = max(attention, talk);
      upright = max(upright, 0.5 * talk);
    }

    // The hands leave one place before they go to the next. Whoever speaks or claps needs them.
    const busy = max(talk, ...a.arms.map((arm) => max(arm.weight, arm.grip))),
      place = want.hands?.on;
    const free = this.held === place || !this.held;
    if (free) this.held = place;
    a.arms.forEach((arm, i) => {
      const one = want.hands?.both || i === (this.own < 0.6 ? 0 : 1),
        grip = place && free && one ? (1 - busy) * (1 - 0.75 * upright) : 0;
      this.grips[i] = near(this.grips[i], grip, 3.2);
      if (this.held && this.grips[i] > 0.01 && !arm.grip) hold(arm, this.held, smoothstep(this.grips[i], 0, 1));
    });
    if (!free && max(...this.grips) < 0.03) this.held = undefined;

    // Up from the floor now and then, or a glance at the man beside him.
    const slow = time * 0.11 + ph * 2.7,
      beat = slow % 1,
      aside = calm || room.speaker ? 0 : swell(clamp((beat - 0.62) / 0.16, 0, 1), 0.3, 0.3) * Number(sin(Math.floor(slow) * 12.9 + ph * 78) > 0.1);
    const lifts = 0.5 + 0.5 * sin(time * 0.43 + ph * 5);
    now.look = near(now.look, want.look < 1 ? want.look * lerp(0.35, 1.15, calm ? 0.6 : lifts) : 1, 2);
    const watch = clamp(max(now.look, attention) * (1 - down), 0, 1);
    now.lean = near(now.lean, want.lean, 2.1);
    now.nod = near(now.nod, want.nod, 2.4);
    now.back = near(now.back, want.back, 1.8);
    now.joy = near(now.joy, 0.75 * smoothstep(this.spirit, 0.22, 0.85), 1.6);
    now.upset = near(now.upset, 0.7 * smoothstep(-this.spirit, 0.12, 0.8), 1.6);

    const [root, spine, skull] = b,
      chest = b[16];
    const sway = motion.shift + (standing && !calm ? 0.027 * sin(time * 1.7 + ph) * (activity === "stretch" ? 1 - motion.w : 1) : 0);
    const out = standing ? 0.51 : -now.back;
    const x = seat.x + sin(seat.yaw) * out + cos(seat.yaw) * sway,
      z = seat.z + cos(seat.yaw) * out - sin(seat.yaw) * sway;
    const height = standing ? (profile.hips - 0.05) * profile.scale + motion.lift : 0.02 + room.seat + 0.092 * profile.scale;
    root.position.set(x, height, z);
    this.hips.copy(root.position);
    root.rotation.set(0, seat.yaw, 0, "YXZ");
    const slouch = lerp(0.17 + 0.1 * sin(ph * 2.7), 0.07, upright),
      bent = clamp(lerp(now.lean, min(now.lean, 0.02), upright) + lean + motion.lean, -0.36, 1.07);
    const sideBend = activity === "stretch" ? motion.roll : 0;
    spine.rotation.set(slouch + 0.6 * bent, 0, 0.027 * sin(ph) + motion.roll - 0.36 * sideBend);

    // To whom he turns, and how far the neck lets him.
    const at = (!this.speaking(time) && room.speaker) || room.manager;
    const wish = atan2(at.x - x, at.z - z) - seat.yaw,
      side = clamp(atan2(sin(wish), cos(wish)), -1.25, 1.25);
    const away = 0.14 * sin(ph * 3) + aside * (sin(ph * 91) > 0 ? 0.75 : -0.75);
    const glance = lerp(away, side, watch * (1 - 0.8 * aside * (1 - attention)));
    const occupied = activity === "rest" ? 0 : motion.w * (1 - focus);
    now.yaw = near(now.yaw, glance * (1 - occupied) + motion.yaw, 4.6);
    const up = atan2(at.y - (root.position.y + 0.62), hypot(at.x - x, at.z - z));
    now.rise = near(now.rise, watch * clamp(up, -0.25, 0.4), 4.6);
    chest.rotation.set(0.4 * bent, 0.3 * now.yaw, 0.36 * sideBend);
    b[17].rotation.set(0, 0, 0);
    skull.rotation.set(
      -watch * (slouch + bent - 0.03) * (1 - occupied) - now.rise + now.nod * (1 - 0.85 * max(watch * Number(want.look > 0), attention)) + nod + motion.tilt,
      0.68 * now.yaw + shake,
      0.03 * sin(ph) - 0.42 * sideBend + (calm ? 0 : 0.02 * sin(time * 0.37 + ph)),
      "XYZ",
    );

    surface.grip.set(0.15, 0.15);
    for (const i of [3, 9]) {
      const e = i === 3 ? -1 : 1;
      b[i === 3 ? 18 : 19].rotation.set(0, 0, 0);
      b[i === 3 ? 20 : 21].rotation.x = 0;
      b[i].rotation.set(-1.48, 0, 0.047 * e, "ZXY");
      b[i + 1].rotation.set(1.44, 0, 0);
      b[i + 2].rotation.set(0, 0, 0);
      b[i + 3].rotation.set(standing ? 0.09 : -0.28, 0.17 * e, 0.14 * e, "ZXY");
      b[i + 4].rotation.set(standing ? -0.26 : -0.9, 0, 0);
      b[i + 5].rotation.set(0, 0, 0);
    }
    root.updateMatrixWorld(true);
    benchPose(b, profile, standing ? 0 : 1, calm ? ph : time, 0, -sway);
    if (!standing && (activity === "boots" || activity === "nerves" || activity === "massage" || activity === "ice")) {
      const i = motion.dir === 1 ? 9 : 3;
      const lift = activity === "boots" ? 0.22 * motion.w : activity === "nerves" && !calm ? 0.014 * (1 + sin(15 * time)) * motion.w : 0;
      const forward = activity === "massage" || activity === "ice" ? 0.62 : 0.4;
      this.foot.set(motion.dir * 0.17, 0.08 + lift - height / profile.scale, forward);
      placeLeg(b[i], b[i + 1], b[i + 2], this.foot, -0.6 * lift, motion.dir * 0.18);
    }
    for (const e of [-1, 1]) {
      const arm = a.arms[e === 1 ? 1 : 0];
      gestureArm(b, e, arm, 1, surface.grip);
      shrug(b[e === 1 ? 19 : 18], b[e === 1 ? 12 : 6], e);
      root.updateMatrixWorld(true);
      gestureContact(b, e, arm, 1, true);
      if (motion.thigh && e === motion.dir) {
        const j = e === 1 ? 9 : 3;
        this.foot.set(0, -0.29, 0.115).applyMatrix4(b[j].matrixWorld);
        palmReach(b[j + 3], b[j + 4], b[j + 5], this.foot, e, motion.thigh * (1 - max(arm.weight, arm.grip)));
      }
    }

    const { played } = this.state,
      pleased = clamp(now.joy + joy + motion.joy, 0, 1),
      sorry = clamp(now.upset + upset + motion.hurt, 0, 0.9) * (1 - pleased);
    const age = this.changing > 3.5 ? this.changing - 3.5 : played + (calm ? 0 : time);
    surface.animate(age, ph, motion.breath * 0.55, motion.breath, motion.mouth + 0.15 * motion.breath, motion.joy, sorry, 0, pleased);
    surface.attend(age, ph, watch * clamp(side - now.yaw, -0.6, 0.6) * (1 - occupied), watch * 0.4 * up - 0.5 * (1 - watch) * Number(now.nod > 0.1));
    root.updateMatrixWorld(true);
    this.head.set(0, 0.1, 0.02).applyMatrix4(skull.matrixWorld);
    this.fresh = false;
  }
}

