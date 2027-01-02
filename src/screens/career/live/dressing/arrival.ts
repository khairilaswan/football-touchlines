import * as T from "three";
import type { Id, LivePlayer, TalkPhase } from "../../../../types";
import { entrance } from "../../../../facilities/estate/dressingRoom";
import { followPath } from "../three/procession";
import { palmReach } from "../three/ik";
import { span } from "../three/celebrations";
import type { Identity } from "../three/identity";
import type { Mood } from "./roomLife";
import type { PlayerRig } from "./equipment";
import type { Seat } from "./seats";

const { smoothstep, lerp } = T.MathUtils;
const { x, z } = entrance;
export const walkSeconds = 10.4;
export const latch = 7.45;
export const roomStart = latch + 0.55;

/** Each break belongs to one live match. Tabs and quality changes can rebuild the canvas. */
const seen = new WeakMap<object, Set<string>>();
export function visit(start: object, side: number, phase: TalkPhase, period: number) {
  const key = [side, phase, period].join("-");
  return {
    fresh: () => (phase === "half_time" || phase === "full_time") && !seen.get(start)?.has(key),
    entered() {
      const set = seen.get(start) ?? new Set<string>();
      set.add(key);
      seen.set(start, set);
    },
  };
}

/** Camera and sound share the instant at which the door seals. */
export function progress(seconds: number) {
  const through = smoothstep(seconds, 5.18, 6.6);
  const close = smoothstep(seconds, 6.58, latch);
  const open = smoothstep(seconds, 0.88, 2.04) * (1 - close);
  const outside = (1 - 0.68 * smoothstep(seconds, 0, 5.4)) * (1 - close);
  const settle = smoothstep(seconds, 6.1, walkSeconds);
  const distance = Math.min(9.65, 1.56 * seconds);
  const roll = Math.sin(distance * 4.2) * 0.022 * (1 - through);
  return {
    open, outside, through, settle,
    x: lerp(x, 0, settle) + roll,
    y: 1.66 + 0.019 * Math.sin(distance * 8.4) * (1 - through),
    z: 12.77 - distance - 0.02 * settle,
    inside: smoothstep(seconds, roomStart, roomStart + 0.84),
  };
}

export type Walker = PlayerRig & {
  seat: Seat;
  profile: Identity;
  props: T.Group;
  played: number;
};

export function entrants<T extends { seat: Seat }>(men: T[], roster: readonly Pick<LivePlayer, "id" | "on_pitch" | "minutes" | "red" | "injured">[],
  excluded: ReadonlySet<Id>) {
  const order = [14, 7, 8, 15, 6, 16, 5, 17, 4];
  return men.filter(({ seat }) => {
    const p = roster.find((a) => a.id === seat.id);
    return order.includes(seat.place) && !excluded.has(seat.id) && (!p || (p.on_pitch && !p.red && !p.injured));
  }).sort((a, b) => order.indexOf(a.seat.place) - order.indexOf(b.seat.place)).slice(0, 3);
}

/** Two teammates converge into single file at the threshold and peel off down different aisles.
 * Sample by metres travelled so that the gait stays attached to the floor through the bends. */
export function route(seat: Seat, index: number, count: number) {
  const paired = index >= count - 2 && count > 1;
  const side = paired ? (index === count - 1 ? 1 : -1) : 0;
  const depth = 3.86 + index * 1.13 - (side === 1 ? 1.03 : 0);
  const path = new T.CatmullRomCurve3([
    new T.Vector3(x + side * 0.43, 0, z + depth),
    new T.Vector3(x + side * 0.43, 0, z + 2.81),
    new T.Vector3(x + side * 0.035, 0, z + 0.85),
    new T.Vector3(x, 0, z - 0.45),
    new T.Vector3(lerp(x, seat.x, 0.23), 0, Math.min(z - 1.24, (z + seat.z) / 2)),
    new T.Vector3(seat.x + Math.sin(seat.yaw) * 0.75, 0, seat.z + Math.cos(seat.yaw) * 0.75),
  ]);
  path.arcLengthDivisions = 72;
  const length = path.getLength();
  const point = new T.Vector3(), tangent = new T.Vector3();
  const speed = 1.56;
  const end = length / speed;
  return (time: number) => {
    // The outer player shortens his stride to let his teammate go first.
    const yieldTime = side === 1 ? 0.68 : 0;
    const part = T.MathUtils.clamp((time - 0.52) / 1.79, 0, 1);
    const clock = time - yieldTime * smoothstep(part, 0, 1);
    const pace = speed * (1 - yieldTime * 6 * part * (1 - part) / 1.79);
    const distance = Math.min(length, clock * speed);
    path.getPointAt(distance / length, point);
    path.getTangentAt(distance / length, tangent);
    const arrive = time >= walkSeconds ? 1 : smoothstep(clock, end - 0.48, end + 0.72);
    const yaw = Math.atan2(tangent.x, tangent.z);
    return { side, arrive, distance, speed: pace * (1 - arrive), yaw, x: point.x, z: point.z };
  };
}

const target = new T.Vector3();
export function walk(man: Walker, index: number, count: number, mood: Mood, bench: number, trailing: boolean, tense: boolean) {
  const { mesh, profile, seat, surface, sitter } = man;
  const b = mesh.skeleton.bones;
  const path = route(seat, index, count);
  const seated = b.map(() => new T.Quaternion());
  const pelvis = new T.Vector3(), center = mesh.boundingSphere!.center.clone();
  const upset = mood === "crushed" || mood === "hurt" || (mood === "interval" && trailing);
  const happy = mood === "wild" || mood === "relaxed";
  let finished = false;
  return (time: number) => {
    if (finished) return;
    const p = path(time);
    if (p.arrive === 1) {
      // Sitter has already posed the rig for this frame. Put its props and bounds back too.
      mesh.boundingSphere!.center.copy(center);
      surface.sit(sitter.part.standing ? -1000 : bench + 0.008);
      man.props.visible = true;
      finished = true;
      return;
    }
    if (p.arrive > 0) {
      pelvis.copy(b[0].position);
      b.forEach((bone, i) => seated[i].copy(bone.quaternion));
    }
    man.props.visible = false;
    surface.sit(-1000);
    followPath(mesh, profile, p.x, p.z, p.yaw, p.distance, p.speed, false);
    const pair = p.side * span(time, -0.2, 0.62, 0.84, 0.56);
    const chat = Math.abs(pair);
    const dispute = upset && tense;
    b[16].rotation.y += 0.44 * pair;
    b[2].rotation.y += 0.77 * pair;
    b[2].rotation.x += upset ? 0.31 * (1 - chat) : -0.06 * chat;
    b[1].rotation.x += upset ? 0.13 : 0;
    surface.grip.set(0.12, 0.12);
    if (chat && p.side === 1 && (upset || happy)) {
      // A reassuring arm reaches across to his neighbour, or opens in disagreement.
      target.set(dispute ? 0.34 : 0.66, dispute ? 0.31 + 0.14 * Math.sin(6 * time) : 0.49, dispute ? 0.37 : 0.15);
      b[0].localToWorld(target);
      palmReach(b[12], b[13], b[14], target, 1, chat);
    } else if (chat && (dispute || !upset)) {
      const j = p.side === -1 ? 6 : 12;
      b[j].rotation.x -= chat * 0.54;
      b[j + 1].rotation.x -= chat * (0.95 + 0.22 * Math.sin(5 * time));
      b[2].rotation.y += (dispute ? 0.2 : 0.08) * chat * Math.sin(6 * time);
    }
    surface.animate(man.played + time, profile.offset, 0.15, 0.35, 0.11 * chat, 0, upset ? 0.59 : 0, 0, happy ? 0.68 : 0);
    if (p.arrive > 0) {
      b[0].position.lerp(pelvis, p.arrive);
      // Keep the turn to the seat on one side of the half-turn seam, even
      // when the shoulders oscillate either side of pi on successive strides.
      const heading = T.MathUtils.euclideanModulo(b[0].rotation.y, 2 * Math.PI);
      b[0].rotation.y = lerp(heading, seat.yaw < 0 ? seat.yaw + 2 * Math.PI : seat.yaw, p.arrive);
      for (let i = 1; i < b.length; i++) b[i].quaternion.slerp(seated[i], p.arrive);
    }
    b[0].updateMatrixWorld(true);
    mesh.boundingSphere!.center.copy(b[0].position);
    sitter.head.set(0, 0.1, 0.02).applyMatrix4(b[2].matrixWorld);
  };
}
