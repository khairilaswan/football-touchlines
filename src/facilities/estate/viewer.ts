import * as T from "three";
import { activity, figures, tourControls } from "./tour";
import { Breeze } from "./breeze";
import type { CameraMode, Sky } from "./cameras";
import { broadcastLens } from "../../screens/career/live/three/lens";
import { motionReduced } from "../../ui/prefs";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { presets, pixelRatio, ResolutionGovernor, type Budget, type Quality } from "../../screens/career/live/three/quality";
import { budgets } from "./budget";
import { lawns, type Lawns } from "./grass";
import { exterior } from "./lighting";
import { palette, type Palette } from "./materials";
import { Settle } from "./settle";
import { greenery, hedgerows, plant, type Greenery } from "./trees";
import { infrastructure, workSite } from "./works";
import type { dressingRoom } from "./dressingRoom";
import { farm } from "./field";
import type { Rect } from "./layout";
import { ways } from "./spread";
import { nearby, Structure, wearOf } from "./architecture";
import { asset } from "./buildings";
import { field, stadium } from "./grounds";
import { landscape } from "./landscape";
import { Parts } from "./parts";
import { clubOf, type Plan, type Plot } from "./plan";
import type { FacilityKind } from "../types";

export type Viewer = ReturnType<typeof mountEstate>;

/** Where people who move are put, and what they need from the view. */
export interface Stage {
  scene: T.Scene;
  budget: Budget;
  /** Whether the sun throws real shadows. */
  shadows: boolean;
  sunWay: T.Vector3;
  /** Light new things like the rest of the estate. */
  receive: (root: T.Object3D) => void;
}
export interface Live {
  /** Move on by `dt` seconds. False if nothing moves. */
  step(dt: number): boolean;
  /** Before each picture. */
  prepare(camera: T.PerspectiveCamera, height: number): void;
  /** Who stands where the ray goes, no more than `far` metres away. */
  pick(ray: T.Ray, far?: number): number | undefined;
  /** What to watch at this moment, how many metres around it, and whether the free camera goes along with it. */
  focus(): { at: T.Vector3; size: number; along: boolean };
  dispose(): void;
}

function build(parts: Parts, plan: Plan, quality: Quality, surfaces: Palette, green: Greenery, turf: Lawns) {
  const budget = presets[quality],
    hedges = (root: T.Object3D, plots: T.Object3D[] = []) => hedgerows(root, [root, ...plots], budgets[quality], green);
  parts.only(["ground", "houses", "cars", ...plan.lots.map((p) => p.row.kind)]);
  let trees!: ReturnType<typeof plant>;
  // Roads, trees and people depend on where everything stands, so this group is always new.
  const land = parts.group("ground", {}, (root) => {
    trees = plant(root, landscape(root, plan, surfaces, parts.group, hedges), budgets[quality], surfaces, green);
    infrastructure(root, plan, surfaces);
    activity(root, plan, budget.detail, surfaces);
  });
  const targets = new Map<T.Object3D, Plot>();
  const pins = new Map<FacilityKind, T.Vector3>();
  let ground: T.Group | undefined;
  function place(p: Plot, plan: Plan) {
    const kind = p.row.kind,
      club = clubOf(plan);
    const root = parts.group(kind, JSON.stringify([p, club]), (root) => {
      const s = new Structure(surfaces, wearOf(p));
      s.root.position.set(p.x, kind === "pitch" ? plan.pitch.y : 0, p.z);
      if (!p.row.level) asset(s, p, club);
      else if (kind === "pitch" || kind === "training_ground") field(s, p, club, Math.min(2048, budget.turf), turf);
      else if (kind === "stadium") stadium(s, p, club, budget);
      else asset(s, p, club);
      workSite(s, p);
      s.root.rotation.y = (p.turn * Math.PI) / 2;
      s.finish(root);
    });
    if (kind === "stadium") ground = root;
    root.traverse((o) => {
      if (o instanceof T.Mesh) targets.set(o, p);
    });
    const bounds = new T.Box3().setFromObject(root);
    const height = kind === "training_ground" || kind === "pitch" ? 0 : bounds.max.y;
    pins.set(kind, new T.Vector3(p.x, height + 2, kind === "stadium" ? plan.pitch.z + plan.width / 2 + 14 : p.z));
    return root;
  }
  hedges(
    land,
    plan.lots.map((p) => place(p, plan)),
  );
  // Reuse terrain, pitch maps, buildings and their GPU uploads during
  // stadium edits. Only the stand group and its picking targets change.
  function replaceStadium(next: Plan) {
    const p = next.lots.find((a) => a.row.kind === "stadium");
    if (!p || !ground) return;
    ground.traverse((o) => {
      targets.delete(o);
    });
    place(p, next);
    turf.survey(parts.site);
  }
  turf.survey(parts.site);
  return { targets, pins, replaceStadium, trees };
}

/** Free what `scene` holds. Materials go to `spent` instead, if given. */
function release(scene: T.Object3D, spent?: Set<T.Material>) {
  const gpu = new Set<{ dispose: () => void }>();
  scene.traverse((o) => {
    if (!(o instanceof T.Mesh || o instanceof T.Line)) return;
    if (o instanceof T.InstancedMesh) gpu.add(o);
    gpu.add(o.geometry);
    for (const material of [o.material].flat() as T.Material[]) {
      if (material.userData.shared) continue;
      for (const slot of Object.values(material)) if (slot instanceof T.Texture) gpu.add(slot);
      (spent ?? gpu).add(material);
    }
  });
  gpu.forEach((resource) => resource.dispose());
  scene.clear();
}

// One renderer per open tab. Only render on camera changes or resize, plus
// the few frames that smooth the picture once it stands still.
// No idle animation loop, match state, live clock or extra WebGL canvas,
// unless `people` puts somebody who moves on the site.
export function mountEstate(
  canvas: HTMLCanvasElement,
  markers: HTMLElement,
  plan: Plan,
  quality: Quality,
  select: (k: FacilityKind) => void,
  lost: () => void,
  editor?: (x: number, z: number, apply: boolean) => { box: Rect; invalid: boolean } | undefined,
) {
  // Light and sky stay for as long as the view is open. The site is built again after an edit.
  const scene = new T.Scene(),
    site = new T.Scene(),
    camera = new T.PerspectiveCamera(40, 1, 0.6, 9000);
  scene.add(site);
  const q = presets[quality],
    budget = budgets[quality];
  // Low adds up no still frames. There the card smooths thin lines, which would break up into dots.
  const renderer = new T.WebGLRenderer({ canvas, antialias: !budget.settle, alpha: false });
  renderer.shadowMap.enabled = budget.cascades > 0;
  renderer.shadowMap.autoUpdate = false;
  // One picture takes several passes. `stats` counts them all.
  renderer.info.autoReset = false;
  const controls = new OrbitControls(camera, canvas);
  controls.screenSpacePanning = false;
  controls.minDistance = 13;
  controls.maxDistance = 850;
  controls.minPolarAngle = 0.04;
  controls.maxPolarAngle = 1.39;
  controls.zoomSpeed = 1.18;
  const events = new AbortController();
  let room: Awaited<ReturnType<typeof dressingRoom>> | undefined,
    roomToken = 0;
  // The materials of the last visit to the dressing room, which keep its shaders for the next one.
  const spent = new Set<T.Material>();
  function leaveRoom() {
    roomToken++;
    if (room) {
      const last = [...spent];
      spent.clear();
      release(room.scene, spent);
      last.forEach((material) => material.dispose());
      room.dispose();
    }
    room = undefined;
  }
  /** Take the people who move away. */
  let leave = () => {};
  let frame = 0,
    disposed = false,
    observer: ResizeObserver | undefined;
  function dispose() {
    if (disposed) return;
    disposed = true;
    leave();
    leaveRoom();
    spent.forEach((material) => material.dispose());
    cancelAnimationFrame(frame);
    observer?.disconnect();
    events.abort();
    controls.dispose();
    release(site);
    renderer.dispose();
    if (!renderer.getContext().isContextLost()) renderer.forceContextLoss();
  }
  try {
    const surfaces = palette(budget, renew);
    events.signal.addEventListener("abort", surfaces.dispose);
    const green = greenery(budget, renew);
    events.signal.addEventListener("abort", green.dispose);
    const turf = lawns(renderer, surfaces, q.blades, budget.maps > 0, events.signal, renew);
    events.signal.addEventListener("abort", turf.dispose);
    // The blades of grass, which nothing else has to see.
    camera.layers.enable(1);
    const lens = broadcastLens(renderer, camera, q, undefined, {
      bloom: budget.bloom,
      // Cars, sills and wall bases up close, whole buildings from the air.
      reach: [0.55, 3, 0.011, 64],
      frames: budget.settle,
    });
    events.signal.addEventListener("abort", lens.dispose);
    const light = exterior(renderer, scene, budget, surfaces.rooms);
    events.signal.addEventListener("abort", light.dispose);
    light.sky("Day");
    const parts = new Parts(site);
    events.signal.addEventListener("abort", () => release(parts.old));
    let { targets, pins, replaceStadium, trees } = build(parts, plan, quality, surfaces, green, turf),
      close = nearby(site);
    function overlay() {
      if (!editor) return;
      const grid = new T.GridHelper(660, 132, 0x8dccdd, 0xb3daf3);
      grid.position.y = 0.31;
      grid.material.transparent = true;
      grid.material.opacity = 0.25;
      scene.add(grid);
      const ghost = new T.Mesh(
        new T.BoxGeometry(),
        new T.MeshBasicMaterial({ transparent: true, opacity: 0.62, depthTest: false, depthWrite: false }),
      );
      ghost.renderOrder = 9;
      ghost.visible = false;
      scene.add(ghost);
      return ghost;
    }
    const ghost = overlay();
    let selectable = Array.from(targets.keys());
    const ray = new T.Raycaster();
    let width = 0,
      height = 0,
      active: Plot | undefined;
    const pos = new T.Vector3();
    function mark() {
      if (editor) return;
      // React may add or remove a button before `update` gets the plan that goes with it.
      for (const button of markers.querySelectorAll<HTMLElement>("[data-plot]")) {
        const pin = pins.get(button.dataset.plot as FacilityKind);
        if (!pin) continue;
        pos.copy(pin).project(camera);
        button.hidden = Math.abs(pos.x) > 0.963 || Math.abs(pos.y) > 0.92 || Math.abs(pos.z) > 1;
        button.style.left = (pos.x + 1) * 50 + "%";
        button.style.top = (1 - pos.y) * 50 + "%";
      }
    }
    const offset = new T.Vector3();
    const breeze = new Breeze();
    let view: CameraMode = "Orbit";
    let live: Live | undefined,
      picked: ((id: number) => void) | undefined,
      /** Where the one was whom the free camera goes along with. */
      anchor = new T.Vector3(),
      // Whether the real squad is known, so that nobody else trains here.
      real = false,
      /** What to do once the eye comes near a place. */
      expected: { at: T.Vector3; arrive: () => void } | undefined;
    const cone = new T.Frustum(),
      sight = new T.Matrix4(),
      surroundings = new T.Sphere(undefined, 60);
    /** Whether somebody who trains around this place would be large enough in the picture to see him move. */
    function sees(at: T.Vector3) {
      if (room || camera.position.distanceTo(at) > 220) return false;
      camera.updateMatrixWorld();
      cone.setFromProjectionMatrix(sight.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse));
      surroundings.center.copy(at);
      return cone.intersectsSphere(surroundings);
    }
    const onFoot = () => view === "Walk" || view === "Manager" || view === "Training";
    const windy = () => budget.wind && !motionReduced() && (onFoot() || view === "Drone");
    const walk = tourControls(canvas, camera, events.signal, () => {
      breeze.stir();
      request();
    });
    const angle = (mode: CameraMode, plot?: Plot) => {
      stop();
      leaveRoom();
      cut = true;
      if (mode === "Inside") {
        const token = roomToken,
          wanted = () => token === roomToken;
        // The view outside stays until the room is ready.
        import("./dressingRoom")
          .then(async ({ dressingRoom }) => {
            if (!wanted()) return;
            const next = await dressingRoom(renderer, plan, surfaces, budget, wanted);
            if (!wanted()) {
              release(next.scene);
              next.dispose();
              return;
            }
            room = next;
            view = mode;
            controls.enabled = false;
            cut = true;
            walk.enter("Inside", plan);
          })
          .catch(() => {
            if (wanted()) {
              dispose();
              lost();
            }
          });
        return;
      }
      view = mode;
      controls.enabled = mode === "Orbit";
      walk.enter(mode, plan, plot);
      if (!controls.enabled) return;
      focus(plot, false);
      if (!live || !plot) return;
      // Begin close to the people and lower, not over the whole plot.
      flight?.(Infinity);
      camera.position.y *= 0.45;
      look();
    };
    function sky(mode: Sky) {
      if (!light.sky(mode)) return;
      cut = true;
      request();
    }
    const settle = new Settle(budget.settle),
      governor = new ResolutionGovernor();
    // `cut` drops the history of the last frames, `sharp` ends the lower resolution of a slow moving view.
    let cut = true,
      sharp = false,
      last = 0,
      count = 0;
    function resolution() {
      const ratio = pixelRatio(q, width, height, window.devicePixelRatio, renderer.capabilities.maxTextureSize);
      const wanted = ratio * (sharp ? 1 : governor.scale);
      if (renderer.getPixelRatio() !== wanted) renderer.setPixelRatio(wanted);
    }
    function draw(still: number, dt: number) {
      renderer.info.reset();
      // Nothing is higher than 60 m. From the air a near plane close to the eye would only waste depth, and thin layers would flicker.
      const near = Math.max(
        view === "Orbit" || view === "Cinema" || view === "Guided" || view === "Works" ? 0.6 : 0.09,
        (camera.position.y - 60) * 0.7,
      );
      if (camera.near !== near) {
        camera.near = near;
        camera.updateProjectionMatrix();
      }
      if (!room) {
        green.sway.set(breeze.time, breeze.strength * 0.16);
        trees.follow(camera.position);
        close.follow(camera.position);
        turf.follow(camera, onFoot(), green.sway);
        live?.prepare(camera, canvas.height);
      }
      // Shadows and occlusion turn their sample pattern in every frame that adds up.
      if (!room) light.prepare(camera, still ? (still * 0.618) % 1 : (count++ % 4) / 4);
      const { grade, glow } = (room ?? light).look();
      lens.grade(grade, glow);
      lens.render(room?.scene ?? scene, "broadcast", 20, cut ? -1 : dt, undefined, still);
      release(parts.old);
      cut = false;
    }
    function capture() {
      sharp = true;
      resolution();
      cut = true;
      // Without a preserved buffer the picture must be read before the browser shows it.
      for (let still = 0; still <= settle.limit; still++) draw(still, 0.016);
      canvas.toBlob((blob) => {
        if (!blob || disposed) return;
        const link = document.createElement("a");
        link.href = URL.createObjectURL(blob);
        link.download = "Club-Estate-" + plan.site + ".png";
        link.click();
        setTimeout(() => URL.revokeObjectURL(link.href), 10000);
      });
    }
    let flight: ((now: number) => boolean) | null = null;
    function render(now: number) {
      if (disposed) return;
      try {
        if (flight && !flight(now)) flight = null;
        const steps = walk.tick(plan, now);
        if (steps) breeze.stir();
        if (expected && sees(expected.at)) {
          const { arrive } = expected;
          expected = undefined;
          arrive();
        }
        // Nobody has to move where the eye cannot tell.
        const alive = !!live && sees(live.focus().at) && live.step((now - last) / 1000);
        if (alive) light.moved();
        const watch = live?.focus();
        const turns = !!watch && walk.follow(watch.at, watch.size, (now - last) / 1000);
        if (watch?.along && controls.enabled && !flight) {
          offset.subVectors(watch.at, anchor).multiplyScalar(1 - Math.exp(-3 * Math.min(0.1, (now - last) / 1000)));
          for (const point of [anchor, controls.target, camera.position]) point.add(offset);
        }
        if (!windy()) breeze.stop();
        const moving = breeze.next((now - last) / 1000) || steps || alive || turns || !!flight;
        let still = settle.next(moving);
        governor.observe(now, !still);
        if (!moving && still >= Math.min(3, settle.limit) && !sharp && governor.scale < 1) {
          sharp = true;
          settle.restart();
          still = settle.next(false);
        }
        resolution();
        draw(still, (now - last) / 1000);
        last = now;
        mark();
        frame = moving || !settle.done ? requestAnimationFrame(render) : 0;
      } catch {
        dispose();
        lost();
      }
    }
    function request() {
      settle.restart();
      sharp = false;
      if (!frame && !disposed) frame = requestAnimationFrame(render);
    }
    /** The site looks different from now on, so the reflections need a new picture too. */
    function renew() {
      cut = true;
      rest();
      close = nearby(site);
      const { middle, more } = ways(plan.spread);
      surfaces.fields.set(farm.start + more, 0, middle.x, middle.z);
      controls.cursor.set(middle.x, 0, middle.z);
      controls.maxTargetRadius = 240 + more;
      light.dress(site, plan.site === "home" ? new T.Vector3(0, 4.5, 62) : new T.Vector3(5, 4.5, 113), middle, plan.spread);
      light.soon(redraw);
      request();
    }
    function redraw() {
      cut = true;
      request();
    }
    function stop() {
      flight = null;
    }
    controls.addEventListener("start", stop);
    controls.addEventListener("change", request);

    function focus(plot?: Plot, animate = true) {
      active = plot;
      const kind = plot?.row.kind;
      const pitch = kind === "pitch",
        stadium = kind === "stadium";
      const spanX = plot?.width ?? plan.frame.width,
        spanZ = plot?.depth ?? plan.frame.depth - 2;
      const angle = pitch ? 1.35 : !plot?.row.level || kind === "training_ground" ? 0.95 : stadium ? 0.78 : 0.48;
      const yaw = pitch ? 0 : plot?.row.level ? 0.38 + (plot.turn * Math.PI) / 2 : 0.18 * plan.side;
      const centre = new T.Vector3(
        plot?.x ?? plan.frame.x,
        kind === "team_bus" ? 1.8 : plot?.row.level && !pitch ? Math.min(5, plot.row.level) : 0,
        plot?.z ?? plan.frame.z + 12,
      );
      const direction = new T.Vector3(Math.sin(yaw) * Math.cos(angle), Math.sin(angle), Math.cos(yaw) * Math.cos(angle));
      const distance = Math.max(spanX / camera.aspect, spanZ * (pitch ? 1.11 : 0.93)) * 1.61;
      const end = centre.clone().addScaledVector(direction, Math.min(850, distance));
      const from = camera.position.clone(),
        target = controls.target.clone(),
        start = performance.now();
      flight = (now) => {
        const t = animate && !motionReduced() ? T.MathUtils.smoothstep(now - start, 0, 580) : 1;
        controls.target.lerpVectors(target, centre, t);
        camera.position.lerpVectors(from, end, t);
        controls.update();
        return t < 1;
      };
      request();
    }
    function resize() {
      const w = canvas.clientWidth,
        h = canvas.clientHeight;
      if (!w || !h || (w === width && h === height)) return;
      width = w;
      height = h;
      camera.aspect = w / h;
      camera.updateProjectionMatrix();
      renderer.setSize(w, h, false);
      resolution();
      if (!walk.active()) focus(active, false);
      else request();
    }
    const opts = { signal: events.signal };
    let down: PointerEvent | null = null;
    const point = new T.Vector3(),
      plane = new T.Plane(new T.Vector3(0, 1, 0), 0);
    function place(e: PointerEvent, apply: boolean) {
      if (!ghost || !editor) return;
      const bounds = canvas.getBoundingClientRect();
      ray.setFromCamera(new T.Vector2(((e.clientX - bounds.left) * 2) / width - 1, 1 - ((e.clientY - bounds.top) * 2) / height), camera);
      const hit = ray.ray.intersectPlane(plane, point);
      const placement = hit ? editor(hit.x, hit.z, apply) : undefined;
      ghost.visible = !!placement;
      if (placement) {
        const { box, invalid } = placement;
        ghost.material.color.setHex(invalid ? 0xf96245 : 0x73fcaa);
        ghost.position.set(box.x, 0.5, box.z);
        ghost.scale.set(box.width, 0.16, box.depth);
      }
      request();
    }
    if (editor) {
      canvas.addEventListener(
        "pointermove",
        (e) => {
          if (!e.buttons) place(e, false);
        },
        opts,
      );
      canvas.addEventListener(
        "pointerleave",
        () => {
          if (ghost) ghost.visible = false;
          request();
        },
        opts,
      );
    }
    canvas.addEventListener(
      "pointerdown",
      (e) => {
        down = e.isPrimary && e.button === 0 ? e : null;
      },
      opts,
    );
    canvas.addEventListener("pointercancel", () => (down = null), opts);
    canvas.addEventListener(
      "pointerup",
      (e) => {
        if (down?.pointerId !== e.pointerId || Math.hypot(e.clientX - down.clientX, e.clientY - down.clientY) > 5) return;
        if (editor) {
          place(e, true);
          return;
        }
        const bounds = canvas.getBoundingClientRect();
        ray.setFromCamera(new T.Vector2(((e.clientX - bounds.left) * 2) / width - 1, 1 - ((e.clientY - bounds.top) * 2) / height), camera);
        const hit = ray.intersectObjects(selectable, false)[0],
          kind = hit && targets.get(hit.object)!.row.kind;
        if (live && sees(live.focus().at)) {
          // A building hides who trains behind it. The fences and goals of the training ground do not.
          const id = live.pick(ray.ray, !kind || kind === "training_ground" ? undefined : hit.distance);
          if (id !== undefined) return picked?.(id);
        }
        if (kind && !walk.active()) select(kind);
      },
      opts,
    );
    canvas.addEventListener(
      "webglcontextlost",
      (e) => {
        e.preventDefault();
        dispose();
        lost();
      },
      opts,
    );
    renew();
    observer = new ResizeObserver(resize);
    observer.observe(canvas);
    resize();
    function move(zoom: number, turn: number) {
      if (view === "Training") return walk.zoom(zoom);
      stop();
      offset
        .subVectors(camera.position, controls.target)
        .multiplyScalar(zoom)
        .applyAxisAngle(new T.Vector3(0, 1, 0), turn);
      camera.position.copy(controls.target).add(offset);
      controls.update();
    }
    // A committed edit changes site geometry, not the orbit or WebGL context.
    function update(next: Plan) {
      if (plan === next || disposed) return;
      const reframe = next.site !== plan.site || next.frame.width !== plan.frame.width || next.frame.depth !== plan.frame.depth;
      // Another ground can also have its pitch at another height, and then a hole in the land.
      const standsOnly = plan.lots === next.lots;
      const same = JSON.stringify(plan) === JSON.stringify(next);
      plan = next;
      if (same) return;
      try {
        if (standsOnly) replaceStadium(next);
        else ({ targets, pins, replaceStadium, trees } = build(parts, plan, quality, surfaces, green, turf));
        selectable = Array.from(targets.keys());
        if (reframe && !walk.active()) focus(undefined, false);
        renew();
      } catch {
        dispose();
        lost();
      }
    }
    /** The still figures make way for the real squad. */
    function rest() {
      const still = site.getObjectByName(figures);
      if (still) still.visible = !real;
    }
    leave = () => {
      live?.dispose();
      live = undefined;
    };
    /** Put people on the site who move, in place of those who did before, or nobody. `choose` gets the one somebody clicks.
     * With null the still figures come back. */
    function people(make?: ((stage: Stage) => Live) | null, choose?: (id: number) => void) {
      leave();
      if (disposed) return;
      light.moved();
      real = make !== null;
      rest();
      live = make?.({ scene, budget: q, shadows: budget.cascades > 0, sunWay: light.sunWay, receive: light.receive });
      picked = choose;
      controls.minDistance = real ? 4 : 13;
      redraw();
    }
    /** Call `arrive` once when the eye is near enough to a plot to see people move there. */
    function approach(plot?: Plot, arrive = () => {}) {
      expected = plot && { at: new T.Vector3(plot.x, 1, plot.z), arrive };
      if (plot) request();
    }
    /** Turn to what there is to watch, or go closer to it from the air. */
    function look() {
      if (!live) return;
      if (walk.active()) return walk.watch();
      const { at, size } = live.focus();
      anchor.copy(at);
      const from = camera.position.clone(),
        target = controls.target.clone(),
        away = from.clone().sub(target),
        end = at.clone().add(away.setLength(Math.min(2.4 * size, away.length()))),
        start = performance.now();
      flight = (now) => {
        const t = motionReduced() ? 1 : T.MathUtils.smoothstep(now - start, 0, 580);
        controls.target.lerpVectors(target, at, t);
        camera.position.lerpVectors(from, end, t);
        controls.update();
        return t < 1;
      };
      request();
    }
    return {
      dispose,
      people,
      approach,
      look,
      /** Draw on, after the people were stopped for a while. */
      wake: request,
      focus,
      move,
      update,
      angle,
      sky,
      capture,
      stats: () => ({ calls: renderer.info.render.calls, ...renderer.info.memory }),
    };
  } catch (error) {
    dispose();
    throw error;
  }
}
