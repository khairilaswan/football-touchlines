import * as T from "three";
import { activity, tourControls } from "./tour";
import type { CameraMode, Sky } from "./cameras";
import { skyMap } from "../../screens/career/live/three/lighting";
import { motionReduced } from "../../ui/prefs";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { presets, pixelRatio, type Quality } from "../../screens/career/live/three/quality";
import { budgets } from "./budget";
import { palette, type Palette } from "./materials";
import { infrastructure, workSite } from "./works";
import type { Rect } from "./layout";
import { asset, Structure, wearOf } from "./architecture";
import { field, stadium } from "./grounds";
import { landscape } from "./landscape";
import type { Plan, Plot } from "./plan";
import type { FacilityKind } from "../types";

export type Viewer = ReturnType<typeof mountEstate>;

// The sky map gives part of the soft light where it is in use.
const fill = (scene: T.Scene) => (scene.environment ? 0.6 : 1);
const skyOf = (dusk: boolean, cloud: boolean) =>
  skyMap(dusk, cloud, new T.Vector3(-230, dusk ? 74 : 220, 162).normalize(), dusk ? 0x23272e : 0x7c7c6b);

function build(scene: T.Scene, plan: Plan, quality: Quality, surfaces: Palette) {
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
  scene.add(sun, new T.HemisphereLight(0xe6f2ff, 0x9f997a, 1.5 * fill(scene)));
  landscape(scene, plan, budget.detail, surfaces);
  infrastructure(scene, plan, surfaces);
  activity(scene, plan, budget.detail, surfaces);
  const targets = new Map<T.Object3D, Plot>();
  const pins = new Map<FacilityKind, T.Vector3>();
  let ground: T.Group | undefined;
  function place(p: Plot, plan: Plan) {
    const s = new Structure(surfaces, wearOf(p)),
      kind = p.row.kind;
    s.root.position.set(p.x, 0, p.z);
    if (!p.row.level) asset(s, p, plan);
    else if (kind === "pitch" || kind === "training_ground") field(s, p, plan, Math.min(2048, budget.turf));
    else if (kind === "stadium") stadium(s, p, plan, budget);
    else asset(s, p, plan);
    workSite(s, p);
    s.root.rotation.y = (p.turn * Math.PI) / 2;
    s.finish(scene);
    if (kind === "stadium") ground = s.root;
    s.root.traverse((o) => {
      if (o instanceof T.Mesh) targets.set(o, p);
    });
    const bounds = new T.Box3().setFromObject(s.root);
    const height = kind === "training_ground" || kind === "pitch" ? 0 : bounds.max.y;
    pins.set(kind, new T.Vector3(p.x, height + 2, p.z + (kind === "stadium" ? plan.width / 2 + 14 : 0)));
  }
  for (const p of plan.lots) place(p, plan);
  // Reuse terrain, pitch maps, buildings and their GPU uploads during
  // stadium edits. Only the stand group and its picking targets change.
  function replaceStadium(next: Plan) {
    const p = next.lots.find((a) => a.row.kind === "stadium");
    if (!p || !ground) return;
    ground.traverse((o) => {
      targets.delete(o);
    });
    ground.removeFromParent();
    release(ground);
    place(p, next);
  }
  return { targets, pins, replaceStadium };
}

function release(scene: T.Object3D) {
  const gpu = new Set<{ dispose: () => void }>();
  if (scene instanceof T.Scene && scene.background instanceof T.Texture && scene.background !== scene.environment)
    scene.background.dispose();
  scene.traverse((o) => {
    if (o instanceof T.Light) gpu.add(o);
    if (!(o instanceof T.Mesh || o instanceof T.Line)) return;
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

// One renderer per open tab. Only render on camera changes or resize.
// No idle animation loop, match state, live clock or extra WebGL canvas.
export function mountEstate(
  canvas: HTMLCanvasElement,
  markers: HTMLElement,
  plan: Plan,
  quality: Quality,
  select: (k: FacilityKind) => void,
  lost: () => void,
  editor?: (x: number, z: number, apply: boolean) => { box: Rect; invalid: boolean } | undefined,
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
  let room: T.Scene | undefined,
    roomToken = 0;
  function leaveRoom() {
    roomToken++;
    if (room) release(room);
    room = undefined;
  }
  let frame = 0,
    disposed = false,
    observer: ResizeObserver | undefined;
  function dispose() {
    if (disposed) return;
    disposed = true;
    leaveRoom();
    cancelAnimationFrame(frame);
    observer?.disconnect();
    events.abort();
    controls.dispose();
    release(scene);
    scene.environment?.dispose();
    renderer.dispose();
    if (!renderer.getContext().isContextLost()) renderer.forceContextLoss();
  }
  try {
    if (budgets[quality].reflections && renderer.extensions.has("EXT_color_buffer_float")) {
      scene.environment = skyOf(false, false);
      scene.environmentIntensity = 0.4;
    }
    const surfaces = palette(budgets[quality], request);
    events.signal.addEventListener("abort", surfaces.dispose);
    let { targets, pins, replaceStadium } = build(scene, plan, quality, surfaces);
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
    let ghost = overlay();
    const buttons = Array.from(markers.querySelectorAll<HTMLElement>("[data-plot]"));
    let selectable = Array.from(targets.keys());
    const ray = new T.Raycaster();
    let width = 0,
      height = 0,
      active: Plot | undefined;
    const pos = new T.Vector3();
    function mark() {
      if (editor) return;
      for (const button of buttons) {
        const pin = pins.get(button.dataset.plot as FacilityKind)!;
        pos.copy(pin).project(camera);
        button.hidden = Math.abs(pos.x) > 0.963 || Math.abs(pos.y) > 0.92 || Math.abs(pos.z) > 1;
        button.style.left = (pos.x + 1) * 50 + "%";
        button.style.top = (1 - pos.y) * 50 + "%";
      }
    }
    const offset = new T.Vector3();
    const walk = tourControls(canvas, camera, events.signal, request);
    const angle = (mode: CameraMode, plot?: Plot) => {
      stop();
      leaveRoom();
      if (mode === "Inside") {
        const token = roomToken;
        import("./dressingRoom")
          .then(({ dressingRoom }) => {
            if (disposed || token !== roomToken) return;
            room = dressingRoom(plan, surfaces);
            controls.enabled = false;
            walk.enter("Inside", plan);
          })
          .catch(() => {
            if (token === roomToken) {
              dispose();
              lost();
            }
          });
        return;
      }
      controls.enabled = mode === "Orbit";
      walk.enter(mode, plan, plot);
      if (controls.enabled) focus(plot, false);
    };
    let lighting: Sky | undefined;
    function sky(mode: Sky) {
      if (lighting === mode && scene.background instanceof T.Texture) return;
      lighting = mode;
      const dusk = mode === "Dusk",
        cloud = mode === "Overcast";
      const colour = dusk ? 0x454463 : cloud ? 0xbac6ca : 0xdce8ed;
      if (scene.background instanceof T.Texture && scene.background !== scene.environment) scene.background.dispose();
      scene.background = skyOf(dusk, cloud);
      if (scene.environment) {
        scene.environment.dispose();
        scene.environment = scene.background;
      }
      surfaces.rooms.set(dusk ? 0.42 : 0.15, dusk ? 0.03 : 0.13);
      scene.fog = new T.Fog(colour, cloud ? 100 : 555, cloud ? 690 : 1150);
      for (const o of scene.children) {
        if (o instanceof T.DirectionalLight) {
          o.position.set(-230, dusk ? 74 : 220, 162);
          o.color.setHex(dusk ? 0xff9e5a : cloud ? 0xeaf3ff : 0xffedd3);
          o.intensity = dusk ? 1.64 : cloud ? 0.79 : 2.45;
        }
        if (o instanceof T.HemisphereLight) o.intensity = dusk ? 0.86 : (cloud ? 1.92 : 1.5) * fill(scene);
      }
      renderer.shadowMap.needsUpdate = true;
      request();
    }
    function capture() {
      renderer.render(room ?? scene, camera);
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
        const moving = walk.tick(plan, now);
        renderer.render(room ?? scene, camera);
        mark();
        frame = moving || flight ? requestAnimationFrame(render) : 0;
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
      const spanX = plot?.width ?? plan.frame.width,
        spanZ = plot?.depth ?? 258;
      const angle = pitch ? 1.35 : !plot?.row.level || kind === "training_ground" ? 0.95 : stadium ? 0.78 : 0.48;
      const yaw = pitch ? 0 : plot?.row.level ? 0.38 + (plot.turn * Math.PI) / 2 : 0.18 * plan.side;
      const centre = new T.Vector3(
        plot?.x ?? plan.frame.x,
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
        if (walk.active()) return;
        if (down?.pointerId !== e.pointerId || Math.hypot(e.clientX - down.clientX, e.clientY - down.clientY) > 5) return;
        if (editor) {
          place(e, true);
          return;
        }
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
    // A committed edit changes site geometry, not the orbit or WebGL context.
    function update(next: Plan) {
      if (plan === next || disposed) return;
      const reframe = next.site !== plan.site || next.frame.width !== plan.frame.width;
      const standsOnly = plan.lots === next.lots;
      plan = next;
      try {
        if (standsOnly) replaceStadium(next);
        else {
          release(scene);
          ({ targets, pins, replaceStadium } = build(scene, plan, quality, surfaces));
          ghost = overlay();
        }
        selectable = Array.from(targets.keys());
        renderer.shadowMap.needsUpdate = true;
        if (reframe && !walk.active()) focus(undefined, false);
        request();
      } catch {
        dispose();
        lost();
      }
    }
    return {
      dispose,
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
