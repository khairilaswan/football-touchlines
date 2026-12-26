import * as T from "three";
import { followPath } from "./procession";
import type { Identity } from "./identity";
import type { MatchActors, MatchFrame } from "../matchFrame";
import type { ViewOptions } from "./overlays";
import type { Pulse } from "./atmosphere";
import type { Party } from "./celebrations";
import { coachPosition } from "./touchline";
import { selectDynamicLiveAngle, type Angle, type CameraMode, type DynamicDirectorState } from "./cameras";

export type { Angle, CameraMode };
export const introDuration = 10;
export function selectAngle(
  mode: CameraMode,
  f: Pick<MatchFrame, "bm" | "L" | "viewFrame" | "fps"> & Partial<Pick<MatchFrame, "bym" | "bz" | "W">>,
  pulse: Pulse,
  opts: Pick<ViewOptions, "clip" | "offside" | "intro" | "introMode">,
  spectators = true,
  actors?: Pick<MatchActors, "setPiece" | "recentCardEv">,
  dynamicState?: DynamicDirectorState,
  ballSpeed = 0,
): Angle {
  if (opts.introMode === "stadium_pan") return "stadium_pan";
  if (opts.introMode === "walkout" && opts.intro != null) {
    if (opts.intro < 4) return "procession";
    if (opts.intro < 7.4) return "photo";
    return "huddle";
  }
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
    // Stay with the scorer until the first team-mates reach him: most get
    // to the corner after three or four seconds and celebrate there.
    if (pulse.goalAge >= 0.82 && pulse.goalAge < 5.8) return "portrait";
    if (pulse.goalAge >= 5.8 && pulse.goalAge < 7.1) return "dugout";
    if (spectators && pulse.goalAge >= 7.1 && pulse.goalAge < 8.7) return "crowd";
  }
  if (actors && dynamicState && f.bym != null && f.bz != null && f.W != null) {
    return selectDynamicLiveAngle(
      dynamicState,
      { bm: f.bm, bym: f.bym, bz: f.bz, L: f.L, W: f.W, viewFrame: f.viewFrame, fps: f.fps },
      pulse,
      actors,
      ballSpeed,
      spectators,
    );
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

/** Pre-match team huddles in each side's own half before kick-off. */
export function huddlePose(models: T.SkinnedMesh[], profiles: Identity[], L: number, W: number, t: number) {
  models.forEach((mesh, i) => {
    mesh.visible = i < 22 && !!profiles[i];
    if (!mesh.visible) return;
    const bones = mesh.skeleton.bones;
    const [root, spine, head] = bones;
    const n = i % 11;
    const isHome = i < 11;
    const cx = isHome ? L * 0.34 : L * 0.66;
    const cz = W * 0.5;
    const angle = (n / 11) * Math.PI * 2 + (isHome ? 0.2 : Math.PI + 0.2);
    const radius = 1.95 + 0.05 * Math.sin(t * 3.8 + n);
    const x = cx + Math.cos(angle) * radius;
    const z = cz + Math.sin(angle) * radius;
    // Face inward toward the centre of the huddle
    const yaw = Math.atan2(cx - x, cz - z);
    for (const bone of bones) if (bone !== bones[15]) bone.rotation.set(0, 0, 0);
    const bob = 0.018 * Math.sin(t * 4.2 + n * 0.8);
    root.position.set(x, (profiles[i].hips - 0.06 + bob) * root.scale.y, z);
    root.rotation.set(0, yaw, 0, "YXZ");
    spine.rotation.set(0.24, 0, 0);
    head.rotation.set(-0.18, 0.08 * Math.sin(t * 2.4 + i), 0);
    for (const j of [3, 9]) {
      const d = j === 3 ? -1 : 1;
      bones[j].rotation.set(-0.12, 0, 0.08 * d);
      bones[j + 1].rotation.x = 0.22;
      bones[j + 2].rotation.x = -0.1;
      // Arms raised slightly onto neighbouring teammates' shoulders
      bones[j + 3].rotation.set(-0.42, 0.15 * d, d * 0.92);
      bones[j + 4].rotation.x = -0.35;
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
  stadiumCameras?: import("./stadiumModel").StadiumCamerasMeta,
  celebrating?: Pick<Party, "scorer" | "view" | "since">,
) {
  const { L, W } = f;
  const time = f.viewFrame / f.fps;
  const team = pulse.goal?.team ?? 0;
  const aim = new T.Vector3();
  let span = 6;
  if (angle === "stadium_pan") {
    const t = opts.intro ?? 0;
    const pan = stadiumCameras?.stadium_pan;
    if (pan) {
      const startRad = T.MathUtils.degToRad(pan.start_angle_deg);
      const sweepRad = T.MathUtils.degToRad(pan.sweep_deg);
      const theta = startRad + Math.sin(t * 0.22) * sweepRad * 0.5;
      camera.position.set(
        L * 0.5 + Math.cos(theta) * pan.orbit_radius,
        pan.height_y + Math.cos(t * 0.18) * 2.0,
        W * 0.5 + Math.sin(theta) * pan.orbit_radius,
      );
      aim.set(L * 0.5, pan.target_y, W * 0.5);
      span = 110;
    } else {
      const sweep = Math.sin(t * 0.24) * 14;
      camera.position.set(L * 0.5 + sweep, 14.5 + Math.cos(t * 0.18) * 1.8, W + 22);
      aim.set(L * 0.5 - sweep * 0.35, 1.8, W * 0.46);
      span = 36;
    }
  } else if (angle === "procession") {
    const t = opts.intro ?? 0;
    camera.position.set(L / 2 - 2.9 + 0.4 * t, 1.45, W - 5.8 - t * 0.66);
    aim.set(L / 2, 1.04, W + 2.45 - t * 1.52);
    span = 6.15;
  } else if (angle === "photo") {
    const t = (opts.intro ?? 4) - 4;
    const x = L / 2 + (t < 1.7 ? -4.85 : 4.85);
    camera.position.set(x, 1.45, W + 1.2);
    aim.set(x, 0.8, W - 5.6);
    span = 5.83 - 0.09 * (t % 3);
  } else if (angle === "huddle") {
    const t = Math.max(0, (opts.intro ?? 7.4) - 7.4);
    const orbit = Math.min(1, t / 3.2);
    camera.position.set(L * 0.25 + orbit * L * 0.14, 7.2, W * 0.84 - orbit * 4);
    aim.set(L * 0.46, 1.0, W * 0.5);
    span = 22;
  } else if (angle === "dugout") {
    const { x, z } = coachPosition(L, W, team, time);
    camera.position.set(x - 1.2, 1.36, W - 4.1);
    aim.set(x, 1.29, z);
    span = 3.8;
  } else if (angle === "crowd") {
    const hint = team === 0 ? stadiumCameras?.crowd_home : stadiumCameras?.crowd_away;
    if (hint) {
      camera.position.set(L * 0.5 + hint.pos[0], hint.pos[1], W * 0.5 + hint.pos[2]);
      aim.set(L * 0.5 + hint.aim[0], hint.aim[1], W * 0.5 + hint.aim[2]);
    } else if (team === 0) {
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
    const hero = celebrating?.scorer === i ? celebrating : undefined;
    const yaw = hero ? hero.view : root.rotation.y + T.MathUtils.clamp(head.rotation.y * 0.6, -0.45, 0.45) + 0.085;
    // Pull back once he stops, to fit a knee slide and the hug.
    const wide = hero ? T.MathUtils.smoothstep(hero.since, 0, 1.2) : 0;
    const back = 4 + 1.6 * wide;
    aim.copy(root.position);
    aim.y = T.MathUtils.lerp(aim.y + 0.48, 0.96, wide);
    camera.position.set(aim.x + Math.sin(yaw) * back, 1.67, aim.z + Math.cos(yaw) * back);
    span = 3.05 + 1.1 * wide;
  } else return;
  const desiredFar = angle === "stadium_pan" ? 560 : 420;
  if (camera.far !== desiredFar) camera.far = desiredFar;
  camera.aspect = opts.width / opts.height;
  camera.lookAt(aim);
  const distance = camera.position.distanceTo(aim);
  camera.fov = T.MathUtils.radToDeg(2 * Math.atan(span / (2 * distance * Math.min(camera.aspect, 2))));
  camera.updateProjectionMatrix();
  camera.updateMatrixWorld();
  return distance;
}
