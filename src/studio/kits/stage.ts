import * as T from "three";
import { dressed } from "../../screens/career/live/dressing/room";
import type { AthleteArt } from "../../screens/career/live/three/athleteModel";
import type { Outfit } from "../../screens/career/live/three/athleteSurface";
import { shirtFront, type TeamBrand } from "../../screens/career/live/three/brand";
import { shrug } from "../../screens/career/live/three/ik";
import { broadcastLens } from "../../screens/career/live/three/lens";
import { pixelRatio, presets, ResolutionGovernor, type Quality } from "../../screens/career/live/three/quality";
import { gaze, stand } from "../../facilities/gym/moves";
import { WHICH, type KitFull, type KitSet, type Shot, type Wearer, type Which } from "./plan";
import { matchPlace, photoStudio, type Light, type Place } from "./sets";

// The model of the kit editor: a real player of the club in the kit that is
// being designed, on a turntable. The camera stays where the light is good,
// and the player turns.

/** Pictures a second. Nothing here moves fast. */
const PACE = 30;

interface View {
  /** Height of the middle of the picture, and how much of the man it shows, in metres. */
  y: number;
  tall: number;
  /** Which way he faces: 0 is the camera. */
  yaw: number;
}
const VIEWS: Record<Shot, View> = {
  // The buttons lie over the lower edge, so there is more room below the feet than above the head.
  front: { y: 0.86, tall: 2.4, yaw: 0.16 },
  back: { y: 0.86, tall: 2.4, yaw: Math.PI - 0.1 },
  side: { y: 0.86, tall: 2.4, yaw: -1.35 },
  chest: { y: 1.34, tall: 0.78, yaw: 0.14 },
  number: { y: 1.24, tall: 0.94, yaw: Math.PI - 0.08 },
  legs: { y: 0.5, tall: 1.3, yaw: 0.5 },
  all: { y: 0.84, tall: 2.5, yaw: 0.12 },
};
/** Between two men of the line-up. */
const APART = 0.92;

export interface KitStageSetup {
  quality: Quality;
  wearers: Record<Which, Wearer>;
  kits: KitSet;
  brand: TeamBrand;
  crest: number;
}
export interface KitStageEvents {
  /** A click on one of the line-up. */
  pick(which: Which): void;
  /** This PC does not keep up, even with fewer pixels. */
  slow(): void;
  /** The picture is gone and does not come back. */
  lost(): void;
}

const outfitOf = (kit: KitFull, crest: number, keeper: boolean): Outfit => ({
  ...{ shirt: kit.primary, trim: kit.secondary, pattern: kit.pattern, shorts: kit.shorts, socks: kit.socks, details: kit.details },
  ...{ crest, keeper, official: false },
});

export function mountKits(canvas: HTMLCanvasElement, setup: KitStageSetup, athlete: AthleteArt, events: KitStageEvents, signal: AbortSignal) {
  const q = presets[setup.quality],
    // The light of a room falls only on the materials from Medium on.
    body = q.detail ? q : presets.medium;
  const renderer = new T.WebGLRenderer({ canvas, antialias: !q.taps, alpha: false, powerPreference: "high-performance" });
  renderer.shadowMap.enabled = !!q.shadow;
  renderer.shadowMap.type = T.PCFSoftShadowMap;
  const scrap: (() => void)[] = [];
  let frame = 0,
    disposed = false;
  function dispose() {
    if (disposed) return;
    disposed = true;
    cancelAnimationFrame(frame);
    for (const free of scrap.reverse()) free();
    renderer.dispose();
    if (!renderer.getContext().isContextLost()) renderer.forceContextLoss();
  }
  function fail(why: unknown) {
    if (disposed) return;
    console.warn("The kit editor closes its 3D view", why);
    dispose();
    events.lost();
  }
  signal.addEventListener("abort", dispose, { once: true });
  const own = new AbortController();
  scrap.push(() => own.abort());
  canvas.addEventListener("webglcontextlost", (e) => (e.preventDefault(), fail("context lost")), { signal: own.signal });

  // ---------------------------------------------------------- the men
  let { kits, brand } = setup;
  const people = new T.Group();
  const men = WHICH.map((which, i) => {
    const { player, look } = setup.wearers[which],
      keeper = which === "keeper",
      // 2048 pixels a shirt are sharp from as close as the camera goes.
      front = shirtFront([512, 1024, 2048, 2048][q.detail]),
      outfit = () => {
        const next = outfitOf(kits[which], setup.crest, keeper);
        front.paint(brand, next);
        return { ...next, front: front.map };
      };
    const man = dressed(athlete, q, body, player, look, outfit(), false, q.detail ? 2 : 1),
      { mesh, pelt, profile, surface } = man;
    mesh.castShadow = mesh.receiveShadow = !!q.shadow;
    mesh.frustumCulled = false;
    if (pelt) pelt.frustumCulled = false;
    people.add(mesh);
    scrap.push(() => {
      mesh.skeleton.dispose();
      surface.dispose();
      (pelt?.material as T.Material | undefined)?.dispose();
      front.map.dispose();
    });
    return {
      ...{ which, mesh, profile, surface, dirty: false },
      detail: man.detail,
      dress: () => man.wear(outfit()),
      body: { bones: mesh.skeleton.bones, profile, grip: surface.grip },
      /** His place in the line-up, from left to right. */
      x: (i - 1.5) * APART,
    };
  });
  const meshes = men.map((m) => m.mesh);

  // ---------------------------------------------------------- the light
  const places: Partial<Record<Light, Place>> = { studio: photoStudio(q, meshes) },
    opening: Partial<Record<Light, Promise<void>>> = {};
  scrap.push(() => Object.values(places).forEach((place) => place.dispose()));
  let place = places.studio!,
    wanted: Light = "studio";
  const camera = new T.PerspectiveCamera(20, 1, 0.3, 260),
    lens = broadcastLens(renderer, camera, q, { night: false, weather: "clear", glow: q.detail >= 2 });
  scrap.push(lens.dispose);
  function enter(next: Place) {
    place = next;
    next.scene.add(people);
    lens.grade(next.grade, next.glow);
    cut = true;
  }

  // ---------------------------------------------------------- the view
  let width = 1,
    height = 1,
    cut = true,
    shot: Shot = "front",
    chosen: Which = "home",
    time = 40,
    still = false;
  const governor = new ResolutionGovernor();
  function resolution() {
    const ratio = pixelRatio(q, width, height, window.devicePixelRatio, renderer.capabilities.maxTextureSize) * governor.scale;
    if (renderer.getPixelRatio() !== ratio) renderer.setPixelRatio(ratio);
  }
  function resize() {
    const box = canvas.parentElement ?? canvas;
    width = Math.max(1, box.clientWidth);
    height = Math.max(1, box.clientHeight);
    renderer.setSize(width, height, false);
    camera.aspect = width / height;
    cut = true;
  }
  const wish = { yaw: VIEWS.front.yaw, pitch: 0.03, zoom: 1, y: VIEWS.front.y, tall: VIEWS.front.tall, x: 0, lined: 0 },
    now = { ...wish };
  function aim(dt: number) {
    const k = cut ? 1 : 1 - Math.exp(-dt * 7);
    for (const key of ["yaw", "pitch", "zoom", "y", "tall", "x", "lined"] as const) now[key] += (wish[key] - now[key]) * k;
    const tall = now.tall * now.zoom,
      half = Math.tan(T.MathUtils.degToRad(camera.fov / 2)),
      // A narrow window steps back until the shoulders, or all four men, fit in.
      wide = T.MathUtils.lerp(tall * 0.52, APART * 4.1, now.lined),
      far = Math.max(tall / 2, wide / 2 / camera.aspect) / half;
    camera.position.set(now.x, Math.max(0.12, now.y + Math.sin(now.pitch) * far), Math.cos(now.pitch) * far).add(place.at);
    camera.lookAt(place.at.x + now.x, now.y, place.at.z);
    camera.updateProjectionMatrix();
    camera.updateMatrixWorld();
    return far;
  }
  function pose() {
    for (const man of men) {
      const { bones } = man.body,
        alone = now.lined < 0.5;
      man.mesh.visible = !alone || man.which === chosen;
      if (!man.mesh.visible) continue;
      stand(man.body, { move: "rest", x: place.at.x + (alone ? 0 : man.x), z: place.at.z, yaw: now.yaw }, time);
      for (const side of [-1, 1]) {
        const arm = bones[side > 0 ? 12 : 6];
        arm.rotation.set(-0.02, 0.1 * side, 0.2 * side, "ZXY");
        shrug(bones[side > 0 ? 19 : 18], arm, side);
      }
      bones[0].updateMatrixWorld(true);
      gaze(bones, camera.position, 0.75);
      man.surface.animate(time, man.profile.offset, 0.06, 0, 0, 0, 0, 0);
    }
  }
  function draw(dt: number) {
    for (const man of men) {
      if (!man.dirty || (!man.mesh.visible && !cut)) continue;
      man.dirty = false;
      man.dress();
    }
    if (!still) time += dt;
    const far = aim(dt);
    people.updateMatrixWorld(true);
    pose();
    const tall = (height * renderer.getPixelRatio() * 0.91 * camera.projectionMatrix.elements[5]) / far;
    for (const man of men) if (man.mesh.visible) man.detail(tall);
    place.settle();
    // In the studio everything is sharp. On the pitch the lens is on him, and the stands blur.
    lens.render(place.scene, place.shallow ? "portrait" : "broadcast", far, cut ? -1 : dt, undefined, 0);
    cut = false;
  }
  let last = 0,
    clock = 0,
    told = false;
  function loop(at: number) {
    frame = requestAnimationFrame(loop);
    const gap = at - last,
      due = 1000 / PACE;
    if (gap < due - 5) return;
    last = at;
    try {
      // Late pictures count, not the slow pace that was asked for.
      clock += Math.max(1, gap - due + 1000 / 60);
      governor.observe(clock, gap < 1000);
      resolution();
      if (governor.overloaded && !told) {
        told = true;
        events.slow();
      }
      draw(T.MathUtils.clamp(gap / 1000, 0.001, 0.1));
    } catch (e) {
      fail(e);
    }
  }

  // ---------------------------------------------------------- the mouse
  let drag: { x: number; y: number; yaw: number; pitch: number; moved: boolean } | undefined;
  const on = <K extends keyof HTMLElementEventMap>(kind: K, act: (e: HTMLElementEventMap[K]) => void) =>
    canvas.addEventListener(kind, act, { signal: own.signal, passive: false });
  on("pointerdown", (e) => {
    if (e.button) return;
    drag = { x: e.clientX, y: e.clientY, yaw: wish.yaw, pitch: wish.pitch, moved: false };
    canvas.setPointerCapture(e.pointerId);
  });
  on("pointermove", (e) => {
    if (!drag) return;
    const [dx, dy] = [e.clientX - drag.x, e.clientY - drag.y];
    if (!drag.moved && Math.hypot(dx, dy) < 5) return;
    drag.moved = true;
    canvas.style.cursor = "grabbing";
    wish.yaw = drag.yaw + dx * 0.0085;
    wish.pitch = T.MathUtils.clamp(drag.pitch + dy * 0.003, -0.12, 0.62);
  });
  on("pointerup", (e) => {
    const was = drag;
    drag = undefined;
    canvas.style.cursor = "grab";
    if (!was || was.moved || shot !== "all") return;
    const box = canvas.getBoundingClientRect(),
      ray = new T.Vector3(((e.clientX - box.left) / box.width) * 2 - 1, 0, 0.5).unproject(camera).sub(camera.position),
      x = camera.position.x + (ray.x / ray.z) * (place.at.z - camera.position.z) - place.at.x,
      man = men.find((m) => Math.abs(m.x - x) < APART / 2);
    if (man) events.pick(man.which);
  });
  on("pointercancel", () => (drag = undefined));
  on("wheel", (e) => {
    e.preventDefault();
    const before = wish.zoom;
    wish.zoom = T.MathUtils.clamp(wish.zoom * Math.exp(e.deltaY * 0.0011), 0.28, 1.25);
    // Closer goes towards what is under the mouse, up or down.
    const box = canvas.getBoundingClientRect(),
      up = 0.5 - (e.clientY - box.top) / box.height;
    wish.y = T.MathUtils.clamp(wish.y + up * wish.tall * (before - wish.zoom), 0.15, 1.7);
  });
  canvas.style.cursor = "grab";

  const observer = new ResizeObserver(resize);
  observer.observe(canvas.parentElement ?? canvas);
  scrap.push(() => observer.disconnect());
  enter(place);
  resize();
  resolution();
  draw(0);
  frame = requestAnimationFrame(loop);

  /** Turns him the short way round. */
  function face(yaw: number) {
    const round = Math.PI * 2;
    wish.yaw = yaw + Math.round((now.yaw - yaw) / round) * round;
  }
  return {
    /** Everybody changes into these. */
    dress(next: KitSet, print = brand) {
      for (const man of men) if (kits[man.which] !== next[man.which] || brand !== print) man.dirty = true;
      kits = next;
      brand = print;
    },
    show(which: Which) {
      if (chosen === which) return;
      chosen = which;
      cut = true;
    },
    look(next: Shot) {
      shot = next;
      const { y, tall, yaw } = VIEWS[next];
      Object.assign(wish, { y, tall, zoom: 1, pitch: 0.03, x: 0, lined: Number(next === "all") });
      if (next === "all" || now.lined > 0.5) now.lined = wish.lined;
      face(yaw);
    },
    /** For the arrow keys. */
    turn(by: number) {
      wish.yaw += by;
    },
    async light(name: Light) {
      wanted = name;
      if (!places[name]) {
        const [primary, secondary] = [kits.home.primary, kits.home.secondary];
        // Whoever asks again while it loads waits for the same one.
        await (opening[name] ??= matchPlace(renderer, q, name === "night", meshes, [primary, secondary], own.signal)
          .then((ready) => {
            if (disposed) ready.dispose();
            else places[name] = ready;
          })
          .finally(() => delete opening[name]));
      }
      if (wanted === name && places[name]) enter(places[name]);
    },
    stats: () => ({ calls: renderer.info.render.calls, triangles: renderer.info.render.triangles, scale: governor.scale }),
    /** For pictures: everything in its place at once. */
    still(seconds: number) {
      still = true;
      time = seconds;
      cut = true;
      draw(0);
      draw(0.03);
    },
    dispose,
  };
}
export type KitStage = ReturnType<typeof mountKits>;
