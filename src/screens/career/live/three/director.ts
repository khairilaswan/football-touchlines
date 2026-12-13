import * as T from "three";
import { followPath } from "./procession";
import type { Identity } from "./identity";
import type { MatchFrame } from "../matchFrame";
import type { ViewOptions } from "./overlays";
import type { Pulse } from "./atmosphere";
import { coachPosition } from "./touchline";

export type CameraMode = "broadcast" | "end" | "aerial" | "touchline" | "director" | "goalLine" | "follow";
export type Angle = Exclude<CameraMode, "director"> | "dugout" | "crowd" | "portrait" | "procession" | "photo";
export const introDuration = 10;
export function selectAngle(
  mode: CameraMode,
  f: Pick<MatchFrame, "bm" | "L" | "viewFrame" | "fps">,
  pulse: Pulse,
  opts: Pick<ViewOptions, "clip" | "offside" | "intro">,
  spectators = true,
): Angle {
  if (mode !== "director") return mode;
  if (opts.offside && f.viewFrame >= opts.offside.pass - 0.5 * f.fps) return "aerial";
  if (opts.clip) {
    const { from, to } = opts.clip;
    const duration = (to - from) / f.fps;
    const fraction = (f.viewFrame - from) / Math.max(1, to - from);
    if (duration >= 6 && fraction < 0.35) return "broadcast";
    if (duration >= 4 && fraction < 0.69) return "touchline";
    return Math.min(f.bm, f.L - f.bm) < 28 ? "goalLine" : "broadcast";
  }
  if (opts.intro != null && opts.intro < introDuration) return opts.intro < 4 ? "procession" : "photo";
  // Only leave play while the ball is still inside the net. Older
  // recordings may reset to the centre spot without a kickoff event.
  if (pulse.goal && (f.bm <= 0 || f.bm >= f.L)) {
    if (pulse.goalAge >= 0.82 && pulse.goalAge < 3.1) return "portrait";
    if (pulse.goalAge >= 3.1 && pulse.goalAge < 4.7) return "dugout";
    if (spectators && pulse.goalAge >= 4.7 && pulse.goalAge < 6.5) return "crowd";
  }
  return "broadcast";
}
export function followSlot(f: Pick<MatchFrame, "slots" | "coords" | "bm" | "bym" | "carrierIdx">, id?: number) {
  const chosen = id == null ? -1 : f.slots.indexOf(id);
  if (chosen >= 0 && f.coords[chosen]) return chosen;
  if (f.carrierIdx != null && f.coords[f.carrierIdx]) return f.carrierIdx;
  let best = -1,
    nearest = Infinity;
  f.coords.forEach((p, i) => {
    if (!p) return;
    const d = (p.xm - f.bm) ** 2 + (p.ym - f.bym) ** 2;
    if (d < nearest) {
      nearest = d;
      best = i;
    }
  });
  return best;
}
export function lead(f: Pick<MatchFrame, "fps" | "f0" | "viewFrame" | "bm" | "bym" | "at" | "fx" | "fy">) {
  const k = Math.max(0, f.f0 - Math.ceil(f.fps * 0.25));
  const seconds = (f.viewFrame - k) / f.fps;
  const dx = f.bm - f.fx(f.at(k, 0) / 10),
    dz = f.bym - f.fy(f.at(k, 1) / 10);
  const speed = Math.hypot(dx, dz) / Math.max(0.01, seconds);
  if (speed > 46 || seconds <= 0) return { x: 0, z: 0, speed: 0 };
  const weight = Math.min(0.22, 4 / Math.max(speed, 0.01)) / seconds;
  return { x: dx * weight, z: dz * weight, speed };
}

// The first subsequent match frame resets the pose solver and officials.
export function lineUp(models: T.SkinnedMesh[], profiles: Identity[], L: number, W: number, t: number) {
  models.forEach((mesh, i) => {
    mesh.visible = i < 22 && !!profiles[i];
    if (!mesh.visible) return;
    const bones = mesh.skeleton.bones;
    const [root, spine, head] = bones;
    const n = i % 11,
      side = i < 11 ? -1 : 1;
    if (t < 4) {
      const distance = t * 1.52;
      followPath(mesh, profiles[i], L / 2 + side * 0.96, W + 1.86 - distance + 0.66 * n, Math.PI, distance, 1.52, false);
      return;
    }
    const front = n > 5;
    const x = side * 4.85 + (front ? n - 8 : n - 2.5) * 0.72;
    for (const bone of bones) if (bone !== bones[15]) bone.rotation.set(0, 0, 0);
    root.position.set(L / 2 + x, (profiles[i].hips - 0.24 * Number(front)) * root.scale.y, W - 6 + (front ? 0.9 : 0));
    spine.rotation.set(front ? 0.38 : 0.045, 0, 0);
    head.rotation.set(front ? -0.39 : -0.04, 0.07 * Math.sin(t * 2 + i), 0);
    for (const j of [3, 9]) {
      const d = j === 3 ? -1 : 1;
      bones[j].rotation.set(front ? -1.01 : 0, 0, 0.09 * d);
      bones[j + 1].rotation.x = front ? 1.4 : 0;
      bones[j + 2].rotation.x = front ? -0.39 : 0;
      bones[j + 3].rotation.set(front ? -0.49 : 0, 0, d * 0.116);
      bones[j + 4].rotation.x = -0.22;
    }
    mesh.boundingSphere!.center.copy(root.position);
  });
}
export function specialShot(
  camera: T.PerspectiveCamera,
  angle: Angle,
  f: MatchFrame,
  opts: ViewOptions,
  pulse: Pulse,
  models: T.SkinnedMesh[],
) {
  const { L, W } = f;
  const time = f.viewFrame / f.fps;
  const team = pulse.goal?.team ?? 0;
  const aim = new T.Vector3();
  let span = 6;
  if (angle === "procession") {
    const t = opts.intro ?? 0;
    camera.position.set(L / 2 - 2.9 + 0.4 * t, 1.45, W - 5.8 - t * 0.66);
    aim.set(L / 2, 1.04, W + 2.45 - t * 1.52);
    span = 6.15;
  } else if (angle === "photo") {
    const t = (opts.intro ?? 4) - 4;
    const x = L / 2 + (t < 3 ? -4.85 : 4.85);
    camera.position.set(x, 1.45, W + 1.2);
    aim.set(x, 0.8, W - 5.6);
    span = 5.83 - 0.09 * (t % 3);
  } else if (angle === "dugout") {
    const { x, z } = coachPosition(L, W, team, time);
    camera.position.set(x - 1.2, 1.36, W - 4.1);
    aim.set(x, 1.29, z);
    span = 3.8;
  } else if (angle === "crowd") {
    if (team === 0) {
      aim.set(L * 0.47, 3.52, -11.8);
      camera.position.set(L * 0.47 + 1.22, 2.38, 1.6);
    } else {
      aim.set(L + 11.8, 3.52, W - 8);
      camera.position.set(L - 2, 2.38, W - 9.5);
    }
    span = 15.2;
  } else if (angle === "portrait") {
    const goal = pulse.goal?.kind;
    const i = followSlot(f, goal?.type === "goal" ? goal.scorer : undefined);
    if (i < 0) return;
    const root = models[i].skeleton.bones[0];
    const head = models[i].skeleton.bones[2];
    const yaw = root.rotation.y + T.MathUtils.clamp(head.rotation.y * 0.6, -0.45, 0.45) + 0.085;
    aim.copy(root.position);
    aim.y += 0.48;
    camera.position.set(aim.x + Math.sin(yaw) * 4, 1.67, aim.z + Math.cos(yaw) * 4);
    span = 3.05;
  } else return;
  camera.aspect = opts.width / opts.height;
  camera.lookAt(aim);
  const distance = camera.position.distanceTo(aim);
  camera.fov = T.MathUtils.radToDeg(2 * Math.atan(span / (2 * distance * Math.min(camera.aspect, 2))));
  camera.updateProjectionMatrix();
  camera.updateMatrixWorld();
  return distance;
}
