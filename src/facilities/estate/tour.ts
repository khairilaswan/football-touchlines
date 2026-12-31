import * as T from "three";
import type { Palette } from "./materials";
import type { Plan, Plot } from "./plan";
import { motionReduced } from "../../ui/prefs";
import { Structure } from "./architecture";
import { crowd, peopleOf } from "./people";
import { bannersOf, forecourt } from "./streets";
import { ways } from "./spread";
import { bus } from "./vehicles";
import { walkingSpace, type CameraMode } from "./cameras";
export function tourControls(canvas: HTMLCanvasElement, camera: T.PerspectiveCamera, signal: AbortSignal, request: () => void) {
  const keys = new Set<string>();
  const opts = { signal };
  const aim = new T.Vector3(),
    axis = new T.Vector3();
  let yaw = 0,
    tilt = 0,
    last = 0,
    drag: number | null = null,
    pitchSide: Plot | undefined,
    // Whether the eye keeps to the training until somebody turns his head,
    // and how close he wants to look: 1 as it fits, less for closer.
    watching = false,
    lens = 1;
  let mode: CameraMode = "Orbit";
  let centre = new T.Vector3(),
    radius = 60;
  const manual = () => mode === "Drone" || mode === "Walk" || mode === "Manager" || mode === "Inside" || mode === "Training";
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
      if (e.code.startsWith("Arrow")) watching = false;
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
      watching = false;
      yaw -= e.movementX * 0.004;
      tilt = T.MathUtils.clamp(tilt - e.movementY * 0.004, -1.48, 1.36);
      request();
    },
    opts,
  );
  canvas.addEventListener(
    "wheel",
    (e) => {
      if (mode !== "Training") return;
      e.preventDefault();
      zoom(Math.exp(e.deltaY * 0.001));
    },
    { signal, passive: false },
  );
  /** Look closer from the touchline, below 1, or less close. */
  function zoom(by: number) {
    const before = lens;
    lens = T.MathUtils.clamp(lens * by, 0.3, 3);
    fit(camera.fov * (lens / before));
    request();
  }
  function fit(fov: number) {
    camera.fov = T.MathUtils.clamp(fov, 6, 68);
    camera.updateProjectionMatrix();
  }
  function enter(next: CameraMode, plan: Plan, plot?: Plot) {
    mode = next;
    keys.clear();
    last = 0;
    const stadium = plan.lots.find((p) => p.row.kind === "stadium");
    const focus = plot ?? stadium ?? plan.lots[0];
    const ground = stadium ?? plan.lots.find((p) => p.row.kind === "training_ground");
    // At the stadium the pitch counts. The stands around it can be of any size.
    const spot = focus?.row.kind === "stadium" ? plan.pitch : focus;
    const x = spot?.x ?? 0,
      z = spot?.z ?? 0,
      turn = ((focus?.turn ?? 0) * Math.PI) / 2;
    centre.set(x, focus?.row.kind === "stadium" ? 7 : 2, z);
    radius = Math.max(34, (focus?.width ?? 120) * 0.74);
    if (mode === "Inside") {
      camera.position.set(0, 1.68, 2.65);
      yaw = 0;
      tilt = -0.026;
    } else if (mode === "Manager" && ground) {
      const a = (ground.turn * Math.PI) / 2,
        d = stadium ? plan.width / 2 + 1.6 : 34,
        at = stadium ? plan.pitch : { ...ground, y: 0 };
      camera.position.set(at.x + Math.sin(a) * d, at.y + 2.02, at.z + Math.cos(a) * d);
      yaw = a;
      tilt = -0.04;
    } else if (mode === "Training" && plot) {
      pitchSide = plot;
      camera.position.set(x + Math.sin(turn) * 34, 1.96, z + Math.cos(turn) * 34);
      yaw = turn;
      tilt = -0.07;
      watching = true;
      lens = 1;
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
      // The works stay clear of the banners between them and the eye.
      const free = (a: number) =>
        Math.min(
          1,
          ...bannersOf(plan).map((lamp) => {
            const [dx, dz] = [x + Math.sin(a) * distance - lamp.x, z + Math.cos(a) * distance - lamp.z];
            return dx * Math.sin(a) + dz * Math.cos(a) < 0
              ? 1
              : Math.abs(Math.atan2(dx * Math.cos(a) - dz * Math.sin(a), dx * Math.sin(a) + dz * Math.cos(a)));
          }),
        );
      const a =
        turn +
        (mode === "Works"
          ? [0.27, -0.27, 0.12, -0.12, 0.4, -0.4, 0.55, -0.55].reduce((best, next) =>
              free(turn + next) > free(turn + best) + 0.05 ? next : best,
            )
          : 0.27);
      camera.position.set(x + Math.sin(a) * distance, mode === "Works" ? 9 : radius * 0.52, z + Math.cos(a) * distance);
      camera.lookAt(centre);
    }
    camera.fov = mode === "Training" || mode === "Orbit" ? 40 : manual() ? 68 : 54;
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
      const { X, Z } = ways(plan.spread);
      p.x = T.MathUtils.clamp(p.x, X(-400), X(400));
      p.z = T.MathUtils.clamp(p.z, Z(-250), 250);
    } else if (mode === "Training" && pitchSide) {
      // Inside the fence.
      const { x, z, turn } = pitchSide;
      const a = (turn * Math.PI) / 2,
        up = aim.set(0, 1, 0);
      p.add(axis).sub(axis.set(x, 0, z)).applyAxisAngle(up, -a);
      p.x = T.MathUtils.clamp(p.x, -57, 57);
      p.z = T.MathUtils.clamp(p.z, -38.6, 38.6);
      p.applyAxisAngle(up, a).add(axis);
    } else {
      if (walkingSpace(plan, p.x + axis.x, p.z)) p.x += axis.x;
      if (walkingSpace(plan, p.x, p.z + axis.z)) p.z += axis.z;
    }
    return keys.size > 0;
  }
  /** Watch the training again, after somebody looked elsewhere. */
  function watch() {
    watching = true;
    request();
  }
  /** Turn towards the place to watch, with so many metres around it in the picture. False once the eye rests on it. */
  function follow(at: T.Vector3, size: number, dt: number) {
    if (mode !== "Training" || !watching) return false;
    aim.subVectors(at, camera.position);
    const over = T.MathUtils.euclideanModulo(Math.atan2(-aim.x, -aim.z) - yaw + Math.PI, 2 * Math.PI) - Math.PI,
      up = Math.atan2(aim.y, Math.hypot(aim.x, aim.z)) - tilt,
      wide = Math.min(48, 2 * T.MathUtils.RAD2DEG * Math.atan(size / 2 / aim.length())) * lens - camera.fov,
      share = motionReduced() ? 1 : 1 - Math.exp(-2.6 * T.MathUtils.clamp(dt, 0, 0.1));
    yaw += over * share;
    tilt += up * share;
    fit(camera.fov + wide * share);
    return Math.abs(over) + Math.abs(up) > 0.002;
  }
  return { enter, tick, watch, follow, zoom, active: () => mode !== "Orbit" };
}

/** The still figures on the training ground, which make way for the real squad. */
export const figures = "Training figures";

// Small groups at the turnstiles and warm-up drills. They have no
// connection to a match simulation.
export function activity(scene: T.Object3D, plan: Plan, detail: number, palette: Palette) {
  const { visitors, players } = peopleOf(plan, detail, forecourt);
  crowd(scene, palette, visitors);
  const squad = new T.Group();
  squad.name = figures;
  crowd(squad, palette, players);
  scene.add(squad);
  if (plan.matchday && plan.lots.some((p) => p.row.kind === "stadium")) {
    // The team comes by coach.
    const s = new Structure(palette);
    bus(s, 4, 0.045, plan);
    s.root.position.set(-2.2 * plan.side, 0, -67);
    s.root.rotation.y = Math.PI / 2;
    s.finish(scene);
  }
}
