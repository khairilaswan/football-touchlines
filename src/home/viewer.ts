import * as T from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { Structure } from "../facilities/estate/architecture";
import { budgets } from "../facilities/estate/budget";
import { palette } from "../facilities/estate/materials";
import { casts, roomLight, type Glow } from "../facilities/estate/roomLight";
import { Settle } from "../facilities/estate/settle";
import { broadcastLens } from "../screens/career/live/three/lens";
import { pixelRatio, presets, ResolutionGovernor, type Quality } from "../screens/career/live/three/quality";
import { motionReduced } from "../ui/prefs";
import { desk, placeOf, spotsOf, type Label, type SpotId } from "./desk";
import { builders } from "./furniture";
import { cloths, fits, kindOf, settle as settled, type KindId } from "./looks";
import { shows } from "./officeFurniture";
import { outside } from "./outside";
import { roomAt, stretches, yawOf, type HomePlan, type Side } from "./plans";
import { buildPart, daylight, sunRay, type Part } from "./shell";
import { Bench, lucky } from "./shapes";
import type { Facts, HomeLook, HomeView, Piece } from "./types";
import { lookout, obstacles, walker, wallHit } from "./walk";

/** `above` looks into the open home like into a doll's house. `inside` walks through it. `seat` is the chair at the desk of an office. */
export type Mode = "above" | "inside" | "seat";
export type HomeViewer = ReturnType<typeof mountHome>;

export interface HomeEvents {
  /** Somebody clicked a piece, or beside all of them. */
  select(id: number | null): void;
  moved(piece: Piece): void;
  /** Somebody walked into this room. */
  entered(room: string): void;
  lost(): void;
  /** After each picture from the chair: where the things are that open a screen. */
  labels?(labels: Label[], width: number, height: number): void;
  /** Somebody clicked one of them. */
  open?(id: SpotId): void;
  /** The picture does not get any finer. It can still be read from the canvas. */
  still?(): void;
  /** People in the room are too much for this PC, even with fewer pixels. */
  slow?(): void;
}

/** People who sit in the room. They move, so the picture goes on as long as they are there. */
export interface Company {
  group: T.Group;
  materials: T.MeshStandardMaterial[];
  /** Go on by so many seconds. `focal` is the height in pixels of one metre, one metre away. */
  step(dt: number, camera: T.PerspectiveCamera, focal: number): void;
  dispose(): void;
}

const parts: Part[] = ["n", "e", "s", "w", "ceiling", "inner", "floor"];
const day = { exposure: 1.85, saturation: 1, lift: [0.001, 0.002, 0.004], gain: [0.99, 1, 1.03] },
  // The eye takes some of the yellow out of lamp light.
  dusk = { exposure: 1.85, saturation: 0.93, lift: [0.001, 0.002, 0.006], gain: [0.96, 1, 1.13] };
/** Strength of lamps that somebody sees, and of the same lamps in reflections. */
const seen = 1.35,
  mirrored = 26;

interface Built {
  key: string;
  group: T.Group;
  lights: Glow[];
}

/** The player's home. A picture is drawn only when something changes, plus the few frames that smooth it. */
export function mountHome(
  canvas: HTMLCanvasElement,
  home: HomeView,
  plan: HomePlan,
  first: HomeLook,
  quality: Quality,
  start: { evening: boolean; mode: Mode; visitors?: number },
  on: HomeEvents,
) {
  const scene = new T.Scene(),
    camera = new T.PerspectiveCamera(60, 1, 0.05, 60),
    q = presets[quality],
    budget = budgets[quality],
    { half, height } = plan;
  scene.background = new T.Color(0x0a1420);
  const renderer = new T.WebGLRenderer({ canvas, antialias: !budget.settle, alpha: false });
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.autoUpdate = false;
  renderer.info.autoReset = false;
  const events = new AbortController(),
    { signal } = events,
    ended = (thing: { dispose(): void }) => signal.addEventListener("abort", () => thing.dispose());
  let frame = 0,
    disposed = false;
  const built = new Map<string, Built>();
  function dispose() {
    if (disposed) return;
    disposed = true;
    cancelAnimationFrame(frame);
    events.abort();
    for (const { group } of built.values()) discard(group);
    scene.clear();
    renderer.dispose();
    if (!renderer.getContext().isContextLost()) renderer.forceContextLoss();
  }
  try {
    return mount();
  } catch (error) {
    dispose();
    throw error;
  }

  function mount() {
    let look = first,
      { evening, mode } = start,
      { facts } = home,
      company: Company | null = null,
      pace = 30,
      editing = false,
      selected: number | null = null,
      // `good` is the last place on the way where it fitted.
      drag: { piece: Piece; dx: number; dz: number; fine: boolean; good?: Piece } | undefined;

    // ---------------------------------------------------------- surfaces and light
    const surfaces = palette(budget, () => later(60));
    ended(surfaces);
    const coatRooms = { value: new T.Vector3(0, 0, seen) },
      blank = new T.DataTexture(new Uint8Array([0]), 1, 1, T.RedFormat);
    blank.needsUpdate = true;
    ended(blank);
    const coats = surfaces.indoors({ coatRooms, printMap: { value: blank }, printTone: { value: new T.Color(0xffffff) } }),
      inside = { ...surfaces, ...coats };
    const living = plan.rooms.find((r) => r.id === "living") ?? plan.rooms[0],
      middle = new T.Vector3((living.x[0] + living.x[1]) / 2, 1.5, (living.z[0] + living.z[1]) / 2),
      light = roomLight(renderer, budget, new T.Vector3(2 * half.x, height, 2 * half.z), {
        box: new T.Box3(new T.Vector3(living.x[0] + 0.5, 0, living.z[0] + 0.5), new T.Vector3(living.x[1] - 0.5, height, living.z[1] - 0.5)),
        eye: middle,
      });
    ended(light);
    for (const material of Object.values(coats)) {
      light.lit(material);
      material.userData.shared = true;
      ended(material);
    }
    const lens = broadcastLens(renderer, camera, q, undefined, { bloom: budget.bloom, reach: [0.12, 0.9, 0.05, 70], frames: budget.settle });
    ended(lens);
    const view = outside(renderer, home, plan, budget, () => later(400));
    ended(view);

    // The sun does not move, so one map of its shadows does for all pictures.
    const sun = new T.DirectionalLight(0xffeccf, 4.2),
      reach = Math.hypot(half.x, half.z) + 0.5;
    sun.position.copy(sunRay).multiplyScalar(-20);
    sun.castShadow = true;
    sun.shadow.mapSize.setScalar(budget.maps ? 3072 : 2048);
    sun.shadow.bias = -0.0004;
    sun.shadow.normalBias = 0.012;
    sun.shadow.radius = 2;
    Object.assign(sun.shadow.camera, { left: -reach, right: reach, top: reach, bottom: -reach, near: 1, far: 40 });
    scene.add(sun, sun.target);
    ended(sun);

    // ---------------------------------------------------------- building
    const luckOf = (id: number) => lucky(home.seed + id * 101);
    /** Build `key` again if what it is made of has changed. */
    function build(name: string, key: string, make: (bench: Bench) => void, tint = "", tone = 0, luck = luckOf(name.length)) {
      const old = built.get(name);
      if (old?.key === key) return old;
      if (old) discard(old.group);
      const s = new Structure(inside),
        bench = new Bench(s, tint, tone, { ...home, facts }, luck, evening, height, start.visitors);
      make(bench);
      const group = new T.Group();
      s.finish(group);
      group.traverse((o) => {
        if (!(o instanceof T.Mesh)) return;
        if (o.castShadow) o.layers.enable(casts);
        if (o.material instanceof T.MeshStandardMaterial && !o.material.userData.shared) light.lit(o.material);
      });
      scene.add(group);
      const next = { key, group, lights: bench.lights };
      built.set(name, next);
      return next;
    }
    function buildAll() {
      const glow = evening ? "|e" : "|d",
        walls = JSON.stringify(look.rooms.map((r) => [r.paint, r.feature, r.curtain])),
        ground = JSON.stringify([look.rooms.map((r) => r.floor), look.kitchen]);
      for (const part of parts)
        build("part " + part, (part === "floor" ? ground : part === "ceiling" ? "" : walls) + glow, (b) => {
          buildPart(b, part, plan, look, home.kit);
          if (part !== "ceiling" && part !== "floor") extras(b.s.root, part);
        });
      const names = new Set(parts.map((p) => "part " + p));
      for (const piece of look.pieces) {
        const name = "piece " + piece.id;
        names.add(name);
        const { tint, tone, kind } = piece,
          told = facts && shows[kind as KindId]?.(facts),
          { group } = build(name, [kind, tint, tone].join() + glow + (told ? JSON.stringify(told) : ""), builders[kind as KindId], clothOf(piece), tone, luckOf(piece.id));
        put(group, piece);
      }
      for (const [name, { group }] of built)
        if (!names.has(name)) {
          discard(group);
          built.delete(name);
        }
      spots = spotsOf(plan, look.pieces).map((s) => ({ ...s, at: new T.Vector3(...s.at) }));
    }
    let spots: { id: SpotId; at: T.Vector3; piece?: number }[] = [];
    const caps = new T.MeshBasicMaterial({ color: 0x2f3b48, toneMapped: false });
    ended(caps);
    /** Panes with the view, and the cut through the walls that shows from above. */
    function extras(root: T.Group, part: Part) {
      for (const { along, at, span, thick, holes, outer } of plan.walls) {
        if (part === "inner" ? outer : outer !== part) continue;
        const [from, to] = span,
          cap = new T.PlaneGeometry(along === "x" ? to - from : thick, along === "x" ? thick : to - from).rotateX(-Math.PI / 2),
          mesh = new T.Mesh(cap, caps);
        mesh.position.set(along === "x" ? (from + to) / 2 : at, height + 0.02, along === "x" ? at : (from + to) / 2);
        mesh.userData.cap = true;
        root.add(mesh);
        for (const { kind, span: [a, b], low, high } of holes) {
          if (kind !== "window" && kind !== "glass") continue;
          const pane = new T.Mesh(new T.PlaneGeometry(b - a, high - low), view.material),
            off = outer === "n" || outer === "w" ? -0.06 : 0.06;
          pane.position.set(along === "x" ? (a + b) / 2 : at + off, (low + high) / 2, along === "x" ? at + off : (a + b) / 2);
          if (along === "z") pane.rotation.y = Math.PI / 2;
          root.add(pane);
        }
      }
    }
    const clothOf = ({ tint }: Piece) => cloths[tint].colour ?? home.kit.primary;
    function put(group: T.Group, piece: Piece) {
      const { layer, low = 0, size } = kindOf(piece.kind)!,
        yaw = yawOf(piece.turn),
        // Pieces of a wall are built from the wall outwards.
        back = layer === "wall" ? size[2] / 2 : 0;
      group.position.set(piece.x - Math.sin(yaw) * back, layer === "ceiling" ? height : layer === "wall" ? low : 0, piece.z - Math.cos(yaw) * back);
      group.rotation.y = yaw;
    }

    // ---------------------------------------------------------- light
    function shown(all: boolean) {
      const above = mode === "above" && !all,
        eye = camera.position,
        away: Record<Side, number> = { n: -eye.z - half.z, s: eye.z - half.z, w: -eye.x - half.x, e: eye.x - half.x };
      for (const part of parts) {
        const group = built.get("part " + part)!.group;
        group.visible = !above || (part === "ceiling" ? false : part in away ? away[part as Side] < 0.4 : true);
        group.traverse((o) => {
          if (o.userData.cap) o.visible = above;
        });
      }
      for (const piece of look.pieces) {
        const { layer } = kindOf(piece.kind)!,
          group = built.get("piece " + piece.id)?.group;
        if (!group) continue;
        // What hangs on a wall that is hidden is hidden as well.
        const side = layer === "wall" ? sideOf(piece) : undefined;
        group.visible = !above || (side ? built.get("part " + side)!.group.visible : true);
      }
      frameMark.visible = !all && marked;
    }
    /** The outer wall that a piece hangs on. */
    function sideOf(piece: Piece) {
      const deep = kindOf(piece.kind)!.size[2] / 2 + 0.03;
      const near = stretches(plan).find((s) => s.wall.outer && yawOf(piece.turn) === yawOf({ n: 0, w: 2, s: 4, e: 6 }[s.side]) && Math.abs((s.wall.along === "x" ? piece.z : piece.x) - s.face) < deep);
      return near?.side;
    }
    const place = new T.Matrix4();
    /** Work out all light again. */
    function bake() {
      const { lamps, faces } = daylight(plan, look, evening);
      scene.updateMatrixWorld();
      for (const { group, lights } of built.values())
        for (const { at, way, area, tone } of lights) {
          const spot = at.clone().applyMatrix4(group.matrixWorld);
          lamps.push({ at: spot, way: way.clone().transformDirection(place.copy(group.matrixWorld)), area, tone, room: roomAt(plan, spot.x, spot.z)?.id });
        }
      shown(true);
      if (company) company.group.visible = false;
      sun.visible = !evening;
      view.refresh(evening);
      light.light(scene, lamps, faces, height + 10);
      renderer.shadowMap.needsUpdate = true;
      coatRooms.value.z = mirrored;
      light.mirror(scene);
      coatRooms.value.z = seen;
      if (!budget.reflections) {
        // Low has no picture to mirror. The map of the sun still needs one drawing with all walls.
        const before = renderer.getRenderTarget(),
          tiny = new T.WebGLRenderTarget(4, 4);
        renderer.setRenderTarget(tiny);
        renderer.render(scene, camera);
        renderer.setRenderTarget(before);
        tiny.dispose();
      }
      renderer.shadowMap.needsUpdate = false;
      if (company) company.group.visible = true;
    }

    // ---------------------------------------------------------- the frame around the chosen piece
    const good = new T.Color(0x7fe3c0),
      bad = new T.Color(0xff6b5e),
      ink = new T.MeshBasicMaterial({ color: good, toneMapped: false, transparent: true, opacity: 0.95 }),
      bar = new T.BoxGeometry(1, 1, 1),
      frameMark = new T.Group();
    ended(ink);
    ended(bar);
    for (let i = 0; i < 4; i++) frameMark.add(new T.Mesh(bar, ink));
    scene.add(frameMark);
    let marked = false;
    function mark() {
      const piece = drag?.piece ?? look.pieces.find((p) => p.id === selected);
      marked = editing && !!piece;
      if (!piece) return;
      const { layer, low = 0, size: [w, h, d] } = kindOf(piece.kind)!,
        [wide, deep] = [w + 0.06, (layer === "wall" ? h : d) + 0.06],
        t = 0.022;
      frameMark.children.forEach((o, i) => {
        const e = i % 2 ? 1 : -1;
        if (i < 2) {
          o.position.set((e * wide) / 2, 0, 0);
          o.scale.set(t, t, deep + t);
        } else {
          o.position.set(0, 0, (e * deep) / 2);
          o.scale.set(wide + t, t, t);
        }
      });
      const yaw = yawOf(piece.turn);
      frameMark.rotation.set(layer === "wall" ? Math.PI / 2 : 0, yaw, 0, "YXZ");
      frameMark.position.set(piece.x, layer === "wall" ? low + h / 2 : layer === "ceiling" ? height - h : 0.014, piece.z);
      if (layer === "wall") frameMark.position.add(new T.Vector3(Math.sin(yaw), 0, Math.cos(yaw)).multiplyScalar(d / 2));
      ink.color.copy(drag && !drag.fine ? bad : good);
    }

    // ---------------------------------------------------------- views
    const walk = walker(canvas, camera, plan, signal, request);
    const ray = new T.Raycaster(),
      point = new T.Vector3();
    // Before the controls get to see it: a chosen piece is moved, not the view.
    let down: { id: number; x: number; y: number; far: boolean } | null = null;
    canvas.addEventListener("pointerdown", press, { signal, capture: true });
    const controls = new OrbitControls(camera, canvas);
    ended(controls);
    controls.enableDamping = false;
    controls.screenSpacePanning = false;
    controls.minDistance = 3;
    controls.maxDistance = 44;
    controls.minPolarAngle = 0.02;
    controls.maxPolarAngle = 1.32;
    controls.maxTargetRadius = Math.max(half.x, half.z);
    let flight: ((now: number) => boolean) | null = null,
      room = "";
    controls.addEventListener("start", () => (flight = null));
    controls.addEventListener("change", request);

    function aimRay(e: PointerEvent) {
      const bounds = canvas.getBoundingClientRect();
      camera.updateMatrixWorld();
      ray.setFromCamera(new T.Vector2(((e.clientX - bounds.left) * 2) / bounds.width - 1, 1 - ((e.clientY - bounds.top) * 2) / bounds.height), camera);
    }
    const turnBack = new T.Matrix4(),
      own = new T.Ray(),
      block = new T.Box3();
    /** The nearest piece under the pointer. */
    function under(): Piece | undefined {
      const wall = wallHit(plan, ray.ray);
      let best: Piece | undefined,
        near = Infinity;
      for (const piece of look.pieces) {
        const { layer, low = 0, size: [w, h, d] } = kindOf(piece.kind)!;
        if (!built.get("piece " + piece.id)?.group.visible) continue;
        turnBack.makeRotationY(yawOf(piece.turn)).setPosition(piece.x, 0, piece.z).invert();
        own.copy(ray.ray).applyMatrix4(turnBack);
        const from = layer === "wall" ? low : layer === "ceiling" ? height - h : 0;
        block.min.set(-w / 2, from, -d / 2);
        block.max.set(w / 2, from + h, d / 2);
        if (!own.intersectBox(block, point)) continue;
        // A rug never hides what stands on it.
        const far = own.origin.distanceTo(point) + (layer === "rug" ? 0.4 : 0);
        if (far < near && far < wall + 0.5) [best, near] = [piece, far];
      }
      return best;
    }
    /** Where the pointer touches the layer of a piece: the floor, the ceiling or a wall. */
    function touch(piece: Piece) {
      const { layer } = kindOf(piece.kind)!,
        { origin, direction } = ray.ray,
        level = layer === "ceiling" ? height : 0;
      let t = (level - origin.y) / direction.y;
      if (!(t > 0)) t = Infinity;
      if (layer === "wall") t = Math.min(t, wallHit(plan, ray.ray));
      if (t > 60) return;
      return ray.ray.at(t, point);
    }
    function press(e: PointerEvent) {
      if (!e.isPrimary || e.button) return;
      down = { id: e.pointerId, x: e.clientX, y: e.clientY, far: false };
      canvas.focus({ preventScroll: true });
      if (editing && selected !== null) {
        aimRay(e);
        const piece = under();
        if (piece?.id === selected) {
          const at = touch(piece);
          const loose = kindOf(piece.kind)!.layer !== "wall" && at;
          drag = { piece, dx: loose ? piece.x - at.x : 0, dz: loose ? piece.z - at.z : 0, fine: true };
        }
      }
      controls.enabled = mode === "above" && !drag;
      canvas.setPointerCapture(e.pointerId);
    }
    let before = { x: 0, y: 0 };
    canvas.addEventListener("pointerdown", (e) => (before = { x: e.clientX, y: e.clientY }), { signal });
    /** The thing under the pointer that opens a screen. */
    function thing(e: PointerEvent) {
      aimRay(e);
      const piece = under(),
        { origin, direction } = ray.ray,
        off = (at: T.Vector3) => point.subVectors(at, origin).angleTo(direction),
        // Much lies on the desk. All else is one thing as a whole.
        [best] = spots.filter((s) => s.piece === piece?.id).sort((a, b) => off(a.at) - off(b.at));
      if (!best) return;
      const many = spots.some((s) => s !== best && s.piece === best.piece);
      return !piece ? (off(best.at) < 0.24 ? best.id : undefined) : many && off(best.at) > 0.17 ? undefined : best.id;
    }
    canvas.addEventListener(
      "pointermove",
      (e) => {
        if (!down && on.open && !editing && mode !== "above") canvas.style.cursor = thing(e) ? "pointer" : "";
        if (down?.id !== e.pointerId) return;
        if (Math.hypot(e.clientX - down.x, e.clientY - down.y) > 5) down.far = true;
        if (drag && down.far) {
          aimRay(e);
          const at = touch(drag.piece);
          if (!at) return;
          const next = settled(plan, drag.piece, at.x + drag.dx, at.z + drag.dz);
          const fine = fits(plan, next, look.pieces);
          drag = { ...drag, piece: next, fine, good: fine ? next : drag.good };
          put(built.get("piece " + next.id)!.group, next);
          mark();
          request();
        } else if (!drag && mode !== "above") walk.look(e.clientX - before.x, e.clientY - before.y);
        before = { x: e.clientX, y: e.clientY };
      },
      { signal },
    );
    function release(e: PointerEvent) {
      if (down?.id !== e.pointerId) return;
      const { far } = down,
        moved = drag;
      down = null;
      drag = undefined;
      controls.enabled = mode === "above";
      if (moved && far) {
        const to = moved.good ?? look.pieces.find((p) => p.id === moved.piece.id)!;
        put(built.get("piece " + to.id)!.group, to);
        if (moved.good) on.moved(to);
        mark();
        request();
        return;
      }
      if (far || e.type === "pointercancel") return;
      if (!editing) {
        const id = on.open && mode !== "above" && thing(e);
        if (id) on.open!(id);
        return;
      }
      aimRay(e);
      on.select(under()?.id ?? null);
    }
    canvas.addEventListener("pointerup", release, { signal });
    canvas.addEventListener("pointercancel", release, { signal });

    /** Fly over the home, or over one of its rooms. */
    function over(id?: string, animate = true) {
      const target = plan.rooms.find((r) => r.id === id),
        [x, z] = target ? ([target.x, target.z] as const) : ([[-half.x, half.x], [-half.z, half.z]] as const),
        centre = new T.Vector3((x[0] + x[1]) / 2, target ? 0.4 : 0, (z[0] + z[1]) / 2),
        // The longer side of the home lies across the picture.
        tilt = target ? 1 : 1.04,
        turn = half.z > half.x ? Math.PI / 2 - 0.16 : 0.16,
        back = new T.Vector3(Math.sin(turn) * Math.cos(tilt), Math.sin(tilt), Math.cos(turn) * Math.cos(tilt)),
        eye = new T.PerspectiveCamera(32, camera.aspect, 0.5, 200),
        end = new T.Vector3();
      // As near as the corners allow
      let far = 4;
      for (; far < 44; far += 0.5) {
        end.copy(centre).addScaledVector(back, far);
        eye.position.copy(end);
        eye.lookAt(centre);
        eye.updateMatrixWorld();
        const all = [0, height].every((y) => x.every((u) => z.every((v) => Math.abs(point.set(u, y, v).project(eye).x) < 0.93 && Math.abs(point.y) < 0.92)));
        if (all) break;
      }
      const from = camera.position.clone(),
        aim = controls.target.clone(),
        began = performance.now();
      flight = (now) => {
        const t = animate && !motionReduced() ? T.MathUtils.smoothstep(now - began, 0, 650) : 1;
        controls.target.lerpVectors(aim, centre, t);
        camera.position.lerpVectors(from, end, t);
        controls.update();
        return t < 1;
      };
      request();
    }
    /** From the chair somebody sees the whole desk, and the visitors more closely. */
    function angle() {
      if (mode !== "seat") return mode === "above" ? 32 : 66;
      const half = start.visitors ? 0.6 : 0.86;
      return T.MathUtils.clamp(T.MathUtils.radToDeg(2 * Math.atan(Math.tan(half) / camera.aspect)), start.visitors ? 40 : 56, 62);
    }
    function chair() {
      const own = look.pieces.find((p) => p.kind === "office_desk")!,
        [x, y, z] = placeOf(own, [0, 1.24, desk.manager + 0.12]);
      return { x, y, z, yaw: yawOf(own.turn) + Math.PI, tilt: start.visitors ? -0.17 : -0.27 };
    }
    function enter(next: Mode, id?: string, animate = true) {
      const came = mode !== next;
      mode = next;
      flight = null;
      controls.enabled = mode === "above";
      Object.assign(camera, mode === "above" ? { near: 0.8, far: 90 } : { near: 0.05, far: 60 }, { fov: angle() });
      camera.updateProjectionMatrix();
      if (mode === "above") {
        walk.leave();
        over(id, animate && !came);
      } else if (mode === "seat") walk.sit(chair());
      else {
        walk.block(obstacles(plan, look.pieces));
        walk.enter(id ? lookout(plan, look.pieces, id) : { ...plan.start });
        room = walk.room() ?? room;
      }
      cut = true;
      request();
    }

    // ---------------------------------------------------------- pictures
    const settle = new Settle(budget.settle),
      governor = new ResolutionGovernor();
    let cut = true,
      sharp = false,
      told = false,
      clock = 0,
      last = 0,
      width = 0,
      tall = 0,
      due = 0;
    /** Work out the light when no other change follows for a moment. */
    function later(wait: number) {
      due = performance.now() + wait;
      request();
    }
    function resolution() {
      const ratio = pixelRatio(q, width, tall, window.devicePixelRatio, renderer.capabilities.maxTextureSize),
        wanted = ratio * (sharp ? 1 : governor.scale);
      if (renderer.getPixelRatio() !== wanted) renderer.setPixelRatio(wanted);
    }
    function render(now: number) {
      if (disposed) return;
      frame = 0;
      const gap = now - last,
        beat = 1000 / pace;
      // A frame of the screen can come a little early.
      if (company && !cut && gap < beat - 5) {
        frame = requestAnimationFrame(render);
        return;
      }
      try {
        if (flight && !flight(now)) flight = null;
        const busy = walk.tick(now) || !!flight || !!drag,
          moving = busy || !!company;
        // Never in the middle of a walk or a flight
        if (due && now >= due && !busy) {
          due = 0;
          bake();
          settle.restart();
        }
        // The picture is ready, and only the wait for the light goes on.
        if (!moving && settle.done) {
          if (due) frame = requestAnimationFrame(render);
          return;
        }
        let still = settle.next(moving);
        if (company) {
          // The pictures are late when they come later than asked for. So a slow pace is no sign of a slow PC.
          clock += Math.max(1, gap - beat + 1000 / 60);
          governor.observe(clock, gap < 1000);
          if (governor.overloaded && !told) {
            told = true;
            on.slow?.();
          }
        } else governor.observe(now, !still);
        if (!moving && still >= Math.min(3, settle.limit) && !sharp && governor.scale < 1) {
          sharp = true;
          settle.restart();
          still = settle.next(false);
        }
        resolution();
        renderer.info.reset();
        shown(false);
        lens.grade(evening ? dusk : day, 0.03);
        company?.step(T.MathUtils.clamp(gap / 1000, 0.001, 0.1), camera, (tall * renderer.getPixelRatio() * camera.projectionMatrix.elements[5]) / 2);
        lens.render(scene, "broadcast", 20, cut ? -1 : gap / 1000, undefined, still);
        cut = false;
        last = now;
        if (mode === "seat") on.labels?.(labels(), width, tall);
        if (mode === "inside") {
          const now = walk.room();
          if (now && now !== room) on.entered((room = now));
        }
        if (moving || !settle.done || due) frame = requestAnimationFrame(render);
        else on.still?.();
      } catch (error) {
        console.warn("The view of the home stopped", error);
        dispose();
        on.lost();
      }
    }
    function labels(): Label[] {
      camera.updateMatrixWorld();
      return spots.map(({ id, at }) => {
        point.copy(at).applyMatrix4(camera.matrixWorldInverse);
        // Behind the back: beyond the edge on that side
        if (point.z > -0.05) return { id, x: Math.sign(point.x) * 1e5, y: tall / 2 };
        point.applyMatrix4(camera.projectionMatrix);
        return { id, x: (point.x * 0.5 + 0.5) * width, y: (0.5 - point.y * 0.5) * tall };
      });
    }
    function request() {
      settle.restart();
      sharp = false;
      if (!frame && !disposed) frame = requestAnimationFrame(render);
    }
    function resize() {
      const [w, h] = [canvas.clientWidth, canvas.clientHeight];
      if (!w || !h || (w === width && h === tall)) return;
      const opening = !width;
      [width, tall] = [w, h];
      camera.aspect = w / h;
      camera.fov = angle();
      camera.updateProjectionMatrix();
      renderer.setSize(w, h, false);
      resolution();
      if (opening) enter(mode, undefined, false);
      else request();
    }
    canvas.addEventListener(
      "webglcontextlost",
      (e) => {
        e.preventDefault();
        dispose();
        on.lost();
      },
      { signal },
    );

    buildAll();
    bake();
    const observer = new ResizeObserver(resize);
    observer.observe(canvas);
    signal.addEventListener("abort", () => observer.disconnect());
    signal.addEventListener("abort", () => company?.dispose());
    resize();
    return {
      dispose,
      /** The game knows something new. The light stays as it is. */
      facts(next: Facts) {
        facts = next;
        buildAll();
        request();
      },
      /** Somebody takes a seat, for as long as the picture is there. */
      receive(next: Company) {
        company = next;
        for (const material of next.materials) light.lit(material);
        scene.add(next.group);
        cut = true;
        request();
      },
      /** Pictures a second while somebody is there. */
      pace(next: number) {
        pace = next;
      },
      /** From the chair: look at one of the things. */
      face(id: SpotId) {
        const spot = spots.find((s) => s.id === id);
        if (spot) walk.turn(spot.at, motionReduced());
      },
      /** Show this look. Only what is different is built again. */
      look(next: HomeLook) {
        look = next;
        buildAll();
        walk.block(obstacles(plan, look.pieces));
        mark();
        later(180);
      },
      evening(next: boolean) {
        if (evening === next) return;
        evening = next;
        buildAll();
        later(0);
      },
      /** With a room: go there. */
      enter,
      /** Pieces can be chosen and moved. */
      edit(next: boolean, id: number | null) {
        editing = next;
        selected = id;
        mark();
        request();
      },
      /** The place on the floor that somebody looks at now. */
      aim() {
        if (mode !== "inside") return { x: controls.target.x, z: controls.target.z };
        camera.getWorldDirection(point).setY(0).normalize();
        return { x: camera.position.x + point.x * 1.9, z: camera.position.z + point.z * 1.9 };
      },
      /** Which way in the home a step to the right or towards the eye goes: along x or along z. */
      across(right: number, near: number): [number, number] {
        camera.getWorldDirection(point);
        const k = Math.round(Math.atan2(-point.x, -point.z) / (Math.PI / 2)) * (Math.PI / 2),
          [sin, cos] = [Math.round(Math.sin(k)), Math.round(Math.cos(k))];
        return [right * cos + near * sin, near * cos - right * sin];
      },
      zoom(k: number, turn = 0) {
        flight = null;
        const offset = new T.Vector3().subVectors(camera.position, controls.target).multiplyScalar(k).applyAxisAngle(new T.Vector3(0, 1, 0), turn);
        camera.position.copy(controls.target).add(offset);
        controls.update();
        request();
      },
      /** For tests: stand at a place and look a way. */
      stand(x: number, z: number, yaw: number) {
        walk.enter({ x, z, yaw });
        request();
      },
      stats: () => ({ calls: renderer.info.render.calls, triangles: renderer.info.render.triangles, busy: !!frame || !!due, ...renderer.info.memory }),
    };
  }

  function discard(group: T.Group) {
    group.removeFromParent();
    group.traverse((o) => {
      if (!(o instanceof T.Mesh)) return;
      o.geometry.dispose();
      if (o instanceof T.InstancedMesh) o.dispose();
      const { material } = o;
      // Pictures belong to their piece. All other surfaces are shared.
      if (!(material instanceof T.MeshStandardMaterial) || material.userData.shared) return;
      material.map?.dispose();
      material.emissiveMap?.dispose();
      material.dispose();
    });
  }
}
