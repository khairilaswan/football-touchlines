import * as T from "three";
import { motionReduced } from "../../ui/prefs";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { presets, pixelRatio, type Quality } from "../../screens/career/live/three/quality";
import { asset, siteWorks, Structure } from "./architecture";
import { field, stadium } from "./grounds";
import { landscape } from "./landscape";
import type { Plan, Plot } from "./plan";
import type { FacilityKind } from "../types";

export type Viewer = ReturnType<typeof mountEstate>;

function build(scene: T.Scene, plan: Plan, quality: Quality) {
  const budget = presets[quality];
  scene.background = new T.Color(0xdce8ed);
  scene.fog = new T.Fog(0xdbe5e4, 555, 1150);
  const sun = new T.DirectionalLight(0xffedd3, 2.45);
  sun.position.set(-230, 220, 162);
  if (budget.shadow) {
    sun.castShadow = true;
    sun.shadow.mapSize.setScalar(Math.min(2048, budget.shadow));
    Object.assign(sun.shadow.camera, { left: -245, right: 245, top: 245, bottom: -245, near: 1, far: 685 });
    sun.shadow.camera.updateProjectionMatrix();
    sun.shadow.bias = -0.00028;
    sun.shadow.normalBias = 0.13;
  }
  scene.add(sun, new T.HemisphereLight(0xe6f2ff, 0x9f997a, 1.5));
  landscape(scene, plan, budget.detail);
  const targets = new Map<T.Object3D, Plot>();
  const pins = new Map<FacilityKind, T.Vector3>();
  for (const p of plan.lots) {
    const s = new Structure(),
      kind = p.row.kind;
    s.root.position.set(p.x, 0, p.z);
    if (!p.row.level) asset(s, p, plan);
    else if (kind === "pitch" || kind === "training_ground") field(s, p, plan, Math.min(2048, budget.turf));
    else if (kind === "stadium") stadium(s, p, plan);
    else asset(s, p, plan);
    siteWorks(s, p);
    s.finish(scene);
    s.root.traverse((o) => {
      if (o instanceof T.Mesh) targets.set(o, p);
    });
    const bounds = new T.Box3().setFromObject(s.root);
    const height = kind === "training_ground" || kind === "pitch" ? 0 : bounds.max.y;
    pins.set(kind, new T.Vector3(p.x, height + 2, p.z + (kind === "stadium" ? plan.width / 2 + 14 : 0)));
  }
  return { targets, pins };
}

function release(scene: T.Scene) {
  const gpu = new Set<{ dispose: () => void }>();
  scene.traverse((o) => {
    if (o instanceof T.Light) gpu.add(o);
    if (!(o instanceof T.Mesh)) return;
    if (o instanceof T.InstancedMesh) gpu.add(o);
    gpu.add(o.geometry);
    for (const material of [o.material].flat()) {
      if (material.map) gpu.add(material.map);
      gpu.add(material);
    }
  });
  gpu.forEach((resource) => resource.dispose());
  scene.clear();
}

// One renderer per open tab. Only render on camera changes or resize.
// No idle animation loop, match state, live clock or extra WebGL canvas.
export function mountEstate(
  canvas: HTMLCanvasElement,
  markers: HTMLElement,
  plan: Plan,
  quality: Quality,
  select: (k: FacilityKind) => void,
  lost: () => void,
) {
  const scene = new T.Scene(),
    camera = new T.PerspectiveCamera(40, 1, 0.6, 1500);
  const q = presets[quality];
  const renderer = new T.WebGLRenderer({ canvas, antialias: q.msaa > 0, alpha: false });
  renderer.shadowMap.enabled = q.shadow > 0;
  renderer.shadowMap.type = T.PCFSoftShadowMap;
  renderer.shadowMap.autoUpdate = false;
  renderer.shadowMap.needsUpdate = true;
  const controls = new OrbitControls(camera, canvas);
  controls.screenSpacePanning = false;
  controls.minDistance = 13;
  controls.maxDistance = 850;
  controls.minPolarAngle = 0.04;
  controls.maxPolarAngle = 1.39;
  controls.zoomSpeed = 1.18;
  controls.maxTargetRadius = 240;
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
    release(scene);
    renderer.dispose();
    if (!renderer.getContext().isContextLost()) renderer.forceContextLoss();
  }
  try {
    const { targets, pins } = build(scene, plan, quality);
    const buttons = Array.from(markers.querySelectorAll<HTMLElement>("[data-plot]"));
    const selectable = Array.from(targets.keys());
    const ray = new T.Raycaster();
    let width = 0,
      height = 0,
      active: Plot | undefined;
    const pos = new T.Vector3();
    function mark() {
      for (const button of buttons) {
        const pin = pins.get(button.dataset.plot as FacilityKind)!;
        pos.copy(pin).project(camera);
        button.hidden = Math.abs(pos.x) > 0.963 || Math.abs(pos.y) > 0.92 || Math.abs(pos.z) > 1;
        button.style.left = (pos.x + 1) * 50 + "%";
        button.style.top = (1 - pos.y) * 50 + "%";
      }
    }
    const offset = new T.Vector3();
    let flight: ((now: number) => boolean) | null = null;
    function render(now: number) {
      if (disposed) return;
      try {
        if (flight && !flight(now)) flight = null;
        renderer.render(scene, camera);
        mark();
        frame = flight ? requestAnimationFrame(render) : 0;
      } catch {
        dispose();
        lost();
      }
    }
    function request() {
      if (!frame && !disposed) frame = requestAnimationFrame(render);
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
      const spanX = plot?.width ?? 432,
        spanZ = plot?.depth ?? 258;
      const angle = pitch ? 1.35 : !plot?.row.level || kind === "training_ground" ? 0.95 : stadium ? 0.78 : 0.48;
      const yaw = pitch ? 0 : plot?.row.level ? 0.38 : 0.21 * plan.side;
      const centre = new T.Vector3(
        plot?.x ?? 0,
        kind === "team_bus" ? 1.8 : plot?.row.level && !pitch ? Math.min(5, plot.row.level) : 0,
        plot?.z ?? 12,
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
      renderer.setPixelRatio(pixelRatio(q, w, h, window.devicePixelRatio, renderer.capabilities.maxTextureSize));
      renderer.setSize(w, h, false);
      focus(active, false);
    }
    const opts = { signal: events.signal };
    let down: PointerEvent | null = null;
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
        const bounds = canvas.getBoundingClientRect();
        ray.setFromCamera(new T.Vector2(((e.clientX - bounds.left) * 2) / width - 1, 1 - ((e.clientY - bounds.top) * 2) / height), camera);
        const hit = ray.intersectObjects(selectable, false)[0];
        if (hit) select(targets.get(hit.object)!.row.kind);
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
    observer = new ResizeObserver(resize);
    observer.observe(canvas);
    resize();
    function move(zoom: number, turn: number) {
      stop();
      offset
        .subVectors(camera.position, controls.target)
        .multiplyScalar(zoom)
        .applyAxisAngle(new T.Vector3(0, 1, 0), turn);
      camera.position.copy(controls.target).add(offset);
      controls.update();
    }
    return { dispose, focus, move };
  } catch (error) {
    dispose();
    throw error;
  }
}
