import * as T from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { nearby } from "../facilities/estate/architecture";
import { budgets, type EstateBudget } from "../facilities/estate/budget";
import type { Sky } from "../facilities/estate/cameras";
import { exterior } from "../facilities/estate/lighting";
import { palette } from "../facilities/estate/materials";
import { Settle } from "../facilities/estate/settle";
import { greenery, plant } from "../facilities/estate/trees";
import { broadcastLens } from "../screens/career/live/three/lens";
import { pixelRatio, presets, ResolutionGovernor, type Quality } from "../screens/career/live/three/quality";
import { motionReduced } from "../ui/prefs";
import { buildCity } from "./build";
import { model, type CityPlan } from "./layout";
import { looks, mappedSurfaces } from "./looks";
import { reachOf } from "./suburbs";
import type { CityView, Venue } from "./types";

export type CityViewer = ReturnType<typeof mountCity>;

function release(scene: T.Object3D) {
  const gpu = new Set<{ dispose: () => void }>();
  scene.traverse((o) => {
    if (!(o instanceof T.Mesh)) return;
    if (o instanceof T.InstancedMesh) gpu.add(o);
    gpu.add(o.geometry);
    for (const material of [o.material].flat() as T.Material[]) {
      if (material.userData.shared) continue;
      for (const slot of Object.values(material)) if (slot instanceof T.Texture) gpu.add(slot);
      gpu.add(material);
    }
  });
  gpu.forEach((resource) => resource.dispose());
  scene.clear();
}

/**
 * The city with the light, the surfaces and the trees of the club estate. Like there, a picture is drawn only when the
 * view moves, plus the few frames that smooth it. `markers` holds a button with `data-pin` for each target.
 */
export function mountCity(
  canvas: HTMLCanvasElement,
  markers: HTMLElement,
  plan: CityPlan,
  city: CityView,
  quality: Quality,
  sky: Sky,
  select: (venue: Venue) => void,
  lost: () => void,
) {
  const scene = new T.Scene(),
    site = new T.Scene(),
    camera = new T.PerspectiveCamera(38, 1, 1, 9000);
  scene.add(site);
  const q = presets[quality],
    // Nobody stands in these streets, so half the detail of the estate's surfaces is plenty.
    budget = { ...budgets[quality], maps: budgets[quality].maps / 2, wind: false } as EstateBudget,
    top = plan.top * model;
  const renderer = new T.WebGLRenderer({ canvas, antialias: !budget.settle, alpha: false });
  renderer.shadowMap.enabled = budget.cascades > 0;
  renderer.shadowMap.autoUpdate = false;
  renderer.info.autoReset = false;
  const controls = new OrbitControls(camera, canvas);
  controls.screenSpacePanning = false;
  controls.minDistance = 34;
  controls.maxDistance = 520;
  controls.minPolarAngle = 0.04;
  controls.maxPolarAngle = 1.36;
  controls.zoomSpeed = 1.18;
  controls.maxTargetRadius = plan.reach.x * model;
  const events = new AbortController();
  let frame = 0,
    disposed = false,
    observer: ResizeObserver | undefined;
  function dispose() {
    if (disposed) return;
    disposed = true;
    cancelAnimationFrame(frame);
    observer?.disconnect();
    events.abort();
    controls.dispose();
    release(site);
    renderer.dispose();
    if (!renderer.getContext().isContextLost()) renderer.forceContextLoss();
  }
  try {
    const fields = reachOf(plan) + 30;
    const surfaces = palette(budget, renew, { kinds: mappedSurfaces, fields, sand: looks[plan.style].sand, scale: model }),
      green = greenery(budget, renew);
    events.signal.addEventListener("abort", surfaces.dispose);
    events.signal.addEventListener("abort", green.dispose);
    const lens = broadcastLens(renderer, camera, q, undefined, { bloom: budget.bloom, reach: [0.55, 3, 0.011, 64], frames: budget.settle });
    events.signal.addEventListener("abort", lens.dispose);
    const light = exterior(renderer, scene, budget, surfaces.rooms, top);
    events.signal.addEventListener("abort", light.dispose);
    light.sky(sky);
    const { targets, pins, trees: spots } = buildCity(site, plan, city, surfaces, budget);
    const trees = plant(site, spots, budget, surfaces, green),
      close = nearby(site),
      selectable = [...targets.keys()];

    let width = 0,
      height = 0,
      active: Venue | undefined;
    const pos = new T.Vector3(),
      line = 30;
    function mark() {
      const shown: { button: HTMLElement; x: number; y: number; half: number }[] = [];
      for (const button of markers.querySelectorAll<HTMLElement>("[data-pin]")) {
        const pin = pins.get(button.dataset.pin as Venue);
        if (pin) pos.copy(pin).project(camera);
        button.hidden = !pin || Math.abs(pos.x) > 0.97 || Math.abs(pos.y) > 0.95 || Math.abs(pos.z) > 1;
        if (!button.hidden) shown.push({ button, x: ((pos.x + 1) * width) / 2, y: ((1 - pos.y) * height) / 2, half: 0 });
      }
      for (const label of shown) {
        label.half = label.button.offsetWidth / 2 + 2;
        label.x = Math.max(label.half, Math.min(width - label.half, label.x));
      }
      // The nearest place keeps its spot. Labels behind it move up until all can be read.
      shown.sort((a, b) => b.y - a.y);
      shown.forEach((a, i) => {
        for (const b of shown.slice(0, i)) if (Math.abs(a.x - b.x) < a.half + b.half && a.y > b.y - line) a.y = b.y - line;
        a.button.style.left = a.x + "px";
        a.button.style.top = a.y + "px";
      });
    }
    const settle = new Settle(budget.settle),
      governor = new ResolutionGovernor();
    let cut = true,
      sharp = false,
      last = 0,
      count = 0,
      flight: ((now: number) => boolean) | null = null;
    function resolution() {
      const ratio = pixelRatio(q, width, height, window.devicePixelRatio, renderer.capabilities.maxTextureSize),
        wanted = ratio * (sharp ? 1 : governor.scale);
      if (renderer.getPixelRatio() !== wanted) renderer.setPixelRatio(wanted);
    }
    function draw(still: number, dt: number) {
      renderer.info.reset();
      const near = Math.max(1, (camera.position.y - top) * 0.7);
      if (camera.near !== near) {
        camera.near = near;
        camera.updateProjectionMatrix();
      }
      trees.follow(camera.position);
      close.follow(camera.position);
      light.prepare(camera, still ? (still * 0.618) % 1 : (count++ % 4) / 4);
      const { grade, glow } = light.look();
      lens.grade(grade, glow);
      lens.render(scene, "broadcast", 20, cut ? -1 : dt, undefined, still);
      cut = false;
    }
    function render(now: number) {
      if (disposed) return;
      try {
        if (flight && !flight(now)) flight = null;
        const moving = !!flight;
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
      } catch (error) {
        console.warn("The city view stopped", error);
        dispose();
        lost();
      }
    }
    function request() {
      settle.restart();
      sharp = false;
      if (!frame && !disposed) frame = requestAnimationFrame(render);
    }
    function redraw() {
      cut = true;
      request();
    }
    /** New surfaces or leaves have arrived, so glass needs a new picture of what is around it. */
    function renew() {
      light.dress(site, new T.Vector3(0, top + 6, 0));
      light.soon(redraw);
      redraw();
    }
    /** Fly to a place, or back to a view over the middle of the city. */
    function focus(target?: Venue, animate = true) {
      active = target;
      const pin = target && pins.get(target),
        course = target === "golf_club",
        venues = Object.values(plan.venues);
      // The first view looks at the places to go to, not at the suburbs behind them.
      const middle = new T.Vector3(venues.reduce((n, v) => n + v.x, 0), 0, venues.reduce((n, v) => n + v.z, 0)).multiplyScalar(model / venues.length);
      const centre = pin ? new T.Vector3(pin.x, Math.min(pin.y * 0.35, 8), pin.z) : middle,
        span = pin ? (course ? 125 : 82) : 170,
        tilt = pin ? 0.6 : 0.62,
        // Places are seen from the street, a little from the side.
        yaw = 0.42 + ((target ? plan.venues[target].front : 0) * Math.PI) / 2;
      const back = new T.Vector3(Math.sin(yaw) * Math.cos(tilt), Math.sin(tilt), Math.cos(yaw) * Math.cos(tilt)),
        end = centre.clone().addScaledVector(back, (span * 1.35) / Math.min(1.35, Math.max(0.7, camera.aspect)));
      if (!pin) {
        // Step back until every place is in the picture.
        const eye = camera.clone();
        for (let i = 0; i < 16; i++, end.addScaledVector(back, 14)) {
          eye.position.copy(end);
          eye.lookAt(centre);
          eye.updateMatrixWorld();
          // The top of each place, and the ground in front of it.
          const seen = (point: T.Vector3) => Math.abs(point.project(eye).x) < 0.88 && Math.abs(point.y) < 0.86;
          if ((Object.keys(plan.venues) as Venue[]).every((v) => seen(pos.copy(pins.get(v)!)) && seen(pos.set(plan.venues[v].x, 0, plan.venues[v].z + plan.venues[v].depth * 0.4).multiplyScalar(model)))) break;
        }
      }
      const from = camera.position.clone(),
        aim = controls.target.clone(),
        start = performance.now();
      flight = (now) => {
        const t = animate && !motionReduced() ? T.MathUtils.smoothstep(now - start, 0, 720) : 1;
        controls.target.lerpVectors(aim, centre, t);
        camera.position.lerpVectors(from, end, t);
        controls.update();
        return t < 1;
      };
      request();
    }
    function stop() {
      flight = null;
    }
    controls.addEventListener("start", stop);
    controls.addEventListener("change", request);
    function move(zoom: number, turn: number) {
      stop();
      const offset = new T.Vector3().subVectors(camera.position, controls.target).multiplyScalar(zoom).applyAxisAngle(new T.Vector3(0, 1, 0), turn);
      camera.position.copy(controls.target).add(offset);
      controls.update();
      request();
    }
    function resize() {
      const w = canvas.clientWidth,
        h = canvas.clientHeight;
      if (!w || !h || (w === width && h === height)) return;
      const first = !width;
      width = w;
      height = h;
      camera.aspect = w / h;
      camera.updateProjectionMatrix();
      renderer.setSize(w, h, false);
      resolution();
      if (first) focus(active, false);
      else request();
    }
    const opts = { signal: events.signal },
      ray = new T.Raycaster();
    let down: PointerEvent | null = null;
    canvas.addEventListener("pointerdown", (e) => (down = e.isPrimary && e.button === 0 ? e : null), opts);
    canvas.addEventListener("pointercancel", () => (down = null), opts);
    canvas.addEventListener(
      "pointerup",
      (e) => {
        if (down?.pointerId !== e.pointerId || Math.hypot(e.clientX - down.clientX, e.clientY - down.clientY) > 5) return;
        const bounds = canvas.getBoundingClientRect();
        ray.setFromCamera(new T.Vector2(((e.clientX - bounds.left) * 2) / width - 1, 1 - ((e.clientY - bounds.top) * 2) / height), camera);
        const hit = ray.intersectObjects(selectable, false)[0];
        if (hit) select(targets.get(hit.object)!);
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
    return {
      dispose,
      focus,
      move,
      sky(mode: Sky) {
        if (light.sky(mode)) redraw();
      },
      stats: () => ({ calls: renderer.info.render.calls, triangles: renderer.info.render.triangles, ...renderer.info.memory }),
    };
  } catch (error) {
    dispose();
    throw error;
  }
}
