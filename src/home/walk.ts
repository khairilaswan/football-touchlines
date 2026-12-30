import * as T from "three";
import { footprint, kindOf } from "./looks";
import { overlap, roomAt, solids, stretches, type Box, type HomePlan } from "./plans";
import type { Piece } from "./types";

/** Somebody who walks needs this much room. */
const girth = 0.42,
  eyes = 1.64;

/** Everything on the floor that stands in the way. */
export const obstacles = (plan: HomePlan, pieces: Piece[]) => [...solids(plan), ...pieces.filter((p) => kindOf(p.kind)?.layer === "floor").map(footprint)];

export function free(plan: HomePlan, blocks: Box[], x: number, z: number) {
  const own: Box = { x, z, width: girth, depth: girth, yaw: 0 };
  return Math.abs(x) <= plan.half.x - girth / 2 && Math.abs(z) <= plan.half.z - girth / 2 && !blocks.some((b) => overlap(b, own));
}

/** A free place to stand in a room, as far as possible from its main wall, and the way to look at that wall. */
export function lookout(plan: HomePlan, pieces: Piece[], id: string) {
  const room = plan.rooms.find((r) => r.id === id)!,
    blocks = obstacles(plan, pieces),
    [cx, cz] = [(room.x[0] + room.x[1]) / 2, (room.z[0] + room.z[1]) / 2],
    wall = { n: [cx, room.z[0]], s: [cx, room.z[1]], w: [room.x[0], cz], e: [room.x[1], cz] }[room.feature];
  let best = { x: cx, z: cz },
    most = -1;
  for (let x = room.x[0] + 0.3; x < room.x[1] - 0.2; x += 0.2)
    for (let z = room.z[0] + 0.3; z < room.z[1] - 0.2; z += 0.2) {
      const far = Math.hypot(x - wall[0], z - wall[1]) - Math.abs(x - cx) * 0.1;
      if (far > most && free(plan, blocks, x, z)) [best, most] = [{ x, z }, far];
    }
  return { ...best, yaw: Math.atan2(best.x - wall[0], best.z - wall[1]) };
}

/** Where a ray meets the nearest wall of a room, seen from inside. Openings let it through. */
export function wallHit(plan: HomePlan, { origin, direction }: T.Ray) {
  let near = Infinity;
  for (const { wall, face, side, span, holes } of stretches(plan)) {
    const [across, along] = wall.along === "x" ? (["z", "x"] as const) : (["x", "z"] as const),
      inward = side === "n" || side === "w" ? 1 : -1;
    if (direction[across] * inward >= 0) continue;
    const t = (face - origin[across]) / direction[across];
    if (t <= 0 || t >= near) continue;
    const [u, y] = [origin[along] + direction[along] * t, origin.y + direction.y * t];
    if (u < span[0] || u > span[1] || y < 0 || y > plan.height) continue;
    if (holes.some((h) => h.kind !== "door" && u > h.span[0] && u < h.span[1] && y > h.low && y < h.high)) continue;
    near = t;
  }
  return near;
}

/** First-person steps: drag to look around, arrows or WASD to walk, Shift to hurry. */
export function walker(canvas: HTMLCanvasElement, camera: T.PerspectiveCamera, plan: HomePlan, signal: AbortSignal, request: () => void) {
  const keys = new Set<string>(),
    step = new T.Vector3(),
    up = new T.Vector3(0, 1, 0);
  let yaw = 0,
    tilt = 0,
    last = 0,
    on = false,
    blocks: Box[] = [];
  const known = ["KeyW", "KeyA", "KeyS", "KeyD", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "ShiftLeft"];
  canvas.tabIndex = 0;
  canvas.addEventListener(
    "keydown",
    (e) => {
      if (!on || e.altKey || e.ctrlKey || e.metaKey || !known.includes(e.code)) return;
      e.preventDefault();
      keys.add(e.code);
      request();
    },
    { signal },
  );
  canvas.addEventListener("keyup", (e) => keys.delete(e.code), { signal });
  canvas.addEventListener("blur", () => keys.clear(), { signal });
  return {
    enter(at: { x: number; z: number; yaw: number }) {
      on = true;
      last = 0;
      keys.clear();
      ({ yaw } = at);
      tilt = -0.07;
      camera.position.set(at.x, eyes, at.z);
      camera.rotation.set(tilt, yaw, 0, "YXZ");
    },
    leave() {
      on = false;
      keys.clear();
    },
    /** What stands in the way now. */
    block(next: Box[]) {
      blocks = next;
    },
    look(dx: number, dy: number) {
      yaw -= dx * 0.004;
      tilt = T.MathUtils.clamp(tilt - dy * 0.004, -1.4, 1.3);
      camera.rotation.set(tilt, yaw, 0, "YXZ");
      request();
    },
    /** One frame. True while somebody walks. */
    tick(now: number) {
      if (!on) return false;
      const dt = Math.min(0.06, Math.max(0, (now - (last || now)) / 1000)),
        dir = (a: string, b: string) => Number(keys.has(a)) - Number(keys.has(b));
      last = now;
      yaw += dt * dir("ArrowLeft", "ArrowRight") * 1.6;
      camera.rotation.set(tilt, yaw, 0, "YXZ");
      step
        .set(dir("KeyD", "KeyA"), 0, Math.max(-1, Math.min(1, dir("KeyS", "KeyW") + dir("ArrowDown", "ArrowUp"))))
        .normalize()
        .applyAxisAngle(up, yaw)
        .multiplyScalar(2.3 * dt * (keys.has("ShiftLeft") ? 1.8 : 1));
      const p = camera.position,
        // Furniture may have been put where somebody stands. Then they can walk out of it.
        stuck = !free(plan, blocks, p.x, p.z),
        go = (x: number, z: number) => {
          if (Math.abs(x) > plan.half.x - 0.2 || Math.abs(z) > plan.half.z - 0.2) return;
          if (stuck || free(plan, blocks, x, z)) p.set(x, eyes, z);
        };
      if (step.x) go(p.x + step.x, p.z);
      if (step.z) go(p.x, p.z + step.z);
      if (!keys.size) last = 0;
      return keys.size > 0;
    },
    room: () => roomAt(plan, camera.position.x, camera.position.z)?.id,
  };
}
