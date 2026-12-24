import * as T from "three";
import type { Palette } from "./materials";
import type { Plan, Plot } from "./plan";
import { motionReduced } from "../../ui/prefs";
import { Structure, steel } from "./architecture";
import { randomStream } from "../../screens/career/live/three/surfaces";

import { walkingSpace, type CameraMode } from "./cameras";
export function tourControls(canvas: HTMLCanvasElement, camera: T.PerspectiveCamera, signal: AbortSignal, request: () => void) {
  const keys = new Set<string>();
  const opts = { signal };
  const aim = new T.Vector3(),
    axis = new T.Vector3();
  let yaw = 0,
    tilt = 0,
    last = 0,
    drag: number | null = null;
  let mode: CameraMode = "Orbit";
  let centre = new T.Vector3(),
    radius = 60;
  const manual = () => mode === "Drone" || mode === "Walk" || mode === "Manager" || mode === "Inside";
  canvas.tabIndex = 0;
  canvas.addEventListener(
    "keydown",
    (e) => {
      if (
        !manual() ||
        e.altKey ||
        e.ctrlKey ||
        e.metaKey ||
        !["KeyW", "KeyA", "KeyS", "KeyD", "KeyQ", "KeyE", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "ShiftLeft"].includes(e.code)
      )
        return;
      e.preventDefault();
      keys.add(e.code);
      request();
    },
    opts,
  );
  canvas.addEventListener("keyup", (e) => keys.delete(e.code), opts);
  canvas.addEventListener("blur", () => keys.clear(), opts);
  canvas.addEventListener(
    "pointerdown",
    (e) => {
      if (manual()) {
        drag = e.pointerId;
        canvas.setPointerCapture(drag);
        canvas.focus({ preventScroll: true });
      }
    },
    opts,
  );
  canvas.addEventListener(
    "lostpointercapture",
    () => {
      drag = null;
    },
    opts,
  );
  canvas.addEventListener(
    "pointermove",
    (e) => {
      if (!manual() || drag !== e.pointerId) return;
      yaw -= e.movementX * 0.004;
      tilt = T.MathUtils.clamp(tilt - e.movementY * 0.004, -1.48, 1.36);
      request();
    },
    opts,
  );
  function enter(next: CameraMode, plan: Plan, plot?: Plot) {
    mode = next;
    keys.clear();
    last = 0;
    const stadium = plan.lots.find((p) => p.row.kind === "stadium");
    const focus = plot ?? stadium ?? plan.lots[0];
    const ground = stadium ?? plan.lots.find((p) => p.row.kind === "training_ground");
    const x = focus?.x ?? 0,
      z = focus?.z ?? 0,
      turn = ((focus?.turn ?? 0) * Math.PI) / 2;
    centre.set(x, focus?.row.kind === "stadium" ? 7 : 2, z);
    radius = Math.max(34, (focus?.width ?? 120) * 0.74);
    if (mode === "Inside") {
      camera.position.set(0, 1.68, 2.65);
      yaw = 0;
      tilt = -0.026;
    } else if (mode === "Manager" && ground) {
      const a = (ground.turn * Math.PI) / 2,
        d = stadium ? plan.width / 2 + 1.6 : 34;
      camera.position.set(ground.x + Math.sin(a) * d, 2.02, ground.z + Math.cos(a) * d);
      yaw = a;
      tilt = -0.04;
    } else if (mode === "Walk") {
      // On the lawn, clear of the trees that line the road.
      camera.position.set(0, 1.72, plan.site === "home" ? 72 : 96);
      yaw = Math.atan2(-x, camera.position.z - z);
      tilt = 0.06;
    } else if (mode === "Drone") {
      camera.position.set(x + 40, 68, z + 85);
      yaw = Math.atan2(40, 85);
      tilt = -0.6;
    } else if (mode === "Works" && focus?.row.kind === "stadium" && plan.bowl?.closed.some(Boolean)) {
      const side = plan.bowl.closed.indexOf(true),
        a = (side * Math.PI) / 2;
      const d = (side % 2 ? plan.length : plan.width) / 2;
      camera.position.set(x - Math.cos(a) * 9, 6.5, z + Math.sin(a) * 9);
      camera.lookAt(x + Math.sin(a) * (d + 15), 7, z + Math.cos(a) * (d + 15));
    } else if (mode !== "Orbit") {
      const distance = mode === "Works" ? Math.max(18, (focus?.depth ?? 50) * 0.5 + 19) : radius;
      const a = turn + 0.27;
      camera.position.set(x + Math.sin(a) * distance, mode === "Works" ? 9 : radius * 0.52, z + Math.cos(a) * distance);
      camera.lookAt(centre);
    }
    camera.near = manual() ? 0.09 : 0.6;
    camera.fov = manual() ? 68 : mode === "Orbit" ? 40 : 54;
    camera.updateProjectionMatrix();
    if (manual()) canvas.focus({ preventScroll: true });
    request();
  }
  function tick(plan: Plan, now: number) {
    if (mode === "Orbit") return false;
    const dt = Math.min(0.06, Math.max(0, (now - (last || now)) / 1000));
    last = now;
    if (mode === "Cinema" && !motionReduced()) {
      axis.subVectors(camera.position, centre).applyAxisAngle(aim.set(0, 1, 0), dt * 0.13);
      camera.position.copy(centre).add(axis);
      camera.lookAt(centre);
      return true;
    }
    if (!manual()) return false;
    const dir = (a: string, b: string) => Number(keys.has(a)) - Number(keys.has(b));
    yaw += dt * dir("ArrowLeft", "ArrowRight") * 1.65;
    tilt = T.MathUtils.clamp(tilt + dt * dir("ArrowUp", "ArrowDown"), -1.48, 1.36);
    camera.rotation.set(tilt, yaw, 0, "YXZ");
    if (mode === "Manager") return keys.size > 0;
    const drone = mode === "Drone";
    axis
      .set(dir("KeyD", "KeyA"), drone ? dir("KeyE", "KeyQ") : 0, dir("KeyS", "KeyW"))
      .normalize()
      .applyAxisAngle(aim.set(0, 1, 0), yaw);
    axis.multiplyScalar((drone ? 28 : 3.7) * dt * (keys.has("ShiftLeft") ? 2 : 1));
    const p = camera.position;
    if (mode === "Inside") {
      p.x = T.MathUtils.clamp(p.x + axis.x, -4.4, 4.4);
      p.z = T.MathUtils.clamp(p.z + axis.z, -2.82, 3.38);
    } else if (drone) {
      p.add(axis);
      p.y = T.MathUtils.clamp(p.y, 3, 320);
      p.x = T.MathUtils.clamp(p.x, -400, 400);
      p.z = T.MathUtils.clamp(p.z, -250, 250);
    } else {
      if (walkingSpace(plan, p.x + axis.x, p.z)) p.x += axis.x;
      if (walkingSpace(plan, p.x, p.z + axis.z)) p.z += axis.z;
    }
    return keys.size > 0;
  }
  return { enter, tick, active: () => mode !== "Orbit" };
}

// Small groups at the turnstiles and warm-up drills. All figures share
// one instanced batch and have no connection to a match simulation.
export function activity(scene: T.Scene, plan: Plan, detail: number, palette: Palette) {
  const random = randomStream(plan.seed),
    s = new Structure(palette),
    { box: b, use } = s;
  const ground = plan.lots.find((p) => p.row.kind === "stadium");
  const training = plan.lots.find((p) => p.row.kind === "training_ground" && p.row.level);
  const count = plan.matchday ? 36 + detail * 26 : 4 + detail * 2;
  function person(x: number, z: number, i: number, kit: boolean) {
    const skin = [0xb48262, 0x7e4e36, 0xe2b28b, 0x623924][i % 4];
    const colour = kit ? plan.primary : [plan.primary, steel, 0x293648, 0x7c8892][i % 4];
    const y = kit ? 0.23 : 0;
    use("paint");
    b(x, y + 1.57, z, 0.22, 0.27, 0.22, skin);
    b(x, y + 1.73, z, 0.24, 0.08, 0.24, 0x30241e);
    use("fabric");
    b(x, y + 1.12, z, 0.42, 0.63, 0.25, colour);
    for (const e of [-1, 1]) {
      b(x + 0.111 * e, y + 0.45, z + 0.06 * e, 0.17, 0.84, 0.18, 0x233449);
      b(x + 0.262 * e, y + 1.09, z, 0.105, 0.54, 0.166, colour);
    }
  }
  if (ground) for (let i = 0; i < count; i++) person(ground.x + (random() - 0.5) * 120, ground.z + 72 + random() * 5, i, false);
  if (training && !plan.matchday)
    for (let i = 0; i < 10; i++) person(training.x + random() * 36 - 18, training.z + random() * 27 - 13, i, true);
  if (ground && plan.matchday) {
    use("paint");
    b(0, 1.55, -67, 2.6, 2.92, 11, plan.primary);
    use("glass");
    b(0, 2.14, -67, 2.68, 1.12, 10.6, 0x25364b);
    use("paint");
    b(0, 3.09, -67, 2.68, 0.16, 11, 0xd6dadb);
  }
  s.finish(scene);
}
