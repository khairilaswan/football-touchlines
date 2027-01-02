import * as T from "three";
import { gaze, stand } from "../../facilities/gym/moves";
import { dressed } from "../../screens/career/live/dressing/room";
import type { AthleteArt } from "../../screens/career/live/three/athleteModel";
import type { Outfit } from "../../screens/career/live/three/athleteSurface";
import { shirtFront, type TeamBrand } from "../../screens/career/live/three/brand";
import { shrug } from "../../screens/career/live/three/ik";
import { broadcastLens } from "../../screens/career/live/three/lens";
import { pixelRatio, presets, ResolutionGovernor, type Budget, type Quality } from "../../screens/career/live/three/quality";
import { texture } from "../../screens/career/live/three/surfaces";
import { Guest, type Chair, type Scene } from "../../talk/press3d/guest";
import { dress, type Person } from "../../talk/press3d/person";
import type { Wardrobe } from "../../talk/press3d/wardrobe";
import type { MatchLook } from "../../types";
import type { KitFull, Wearer } from "../kits/plan";
import { photoStudio } from "../kits/sets";
import type { Mood, Shot } from "./plan";

// The model of the appearance editor, in the photo studio of the kit editor:
// a player on his feet in the kit, or anybody else on a stool in clothes,
// because the clothes were cut for somebody who sits. The camera stays where
// the light is good, and the person turns.

/** Pictures a second. Nothing here moves fast. */
const PACE = 30;
const SEAT = 0.455;
/** Everything of somebody on the stool is in here. */
const ROOM = new T.Sphere(new T.Vector3(0, 0.8, 0), 1.6);

interface View {
  /** Middle of the picture: metres above the middle of the head, or above the floor. */
  from: "head" | "floor";
  y: number;
  /** How much of the person the picture shows, in metres. */
  tall: number;
  /** Which way he or she faces: 0 is the camera. */
  yaw: number;
}
const VIEWS: Record<Exclude<Shot, "whole">, View> = {
  face: { from: "head", y: 0.02, tall: 0.44, yaw: 0.2 },
  side: { from: "head", y: 0.01, tall: 0.48, yaw: -1.4 },
  back: { from: "head", y: -0.02, tall: 0.56, yaw: Math.PI - 0.3 },
  bust: { from: "head", y: -0.14, tall: 0.86, yaw: 0.24 },
};

/** Who is looked at, and what they wear. */
export type Model =
  | { kind: "player"; art: AthleteArt; wearer: Wearer; kit: KitFull; keeper: boolean; crest: number; brand: TeamBrand }
  | { kind: "person"; art: Wardrobe; person: Omit<Person, "look">; };

export interface LookStageEvents {
  /** This PC does not keep up, even with fewer pixels. */
  slow(): void;
  /** The picture is gone and does not come back. */
  lost(): void;
}

interface Subject {
  mesh: T.SkinnedMesh;
  /** What belongs to the place and not to the person. */
  prop?: T.Object3D;
  /** The middle of the head in the room. */
  head: T.Vector3;
  whole: View;
  wear(look: MatchLook, clothes?: Omit<Person, "look">): void;
  detail(pixels: number): void;
  pose(dt: number, time: number, yaw: number, eyes: T.Vector3, mood: Mood): void;
  dispose(): void;
}

/** In front of the camera the eyes follow it. Turned further away, the head stays straight, so that a profile is one. */
function eyesOn(out: T.Vector3, camera: T.Vector3, head: T.Vector3, yaw: number) {
  const turned = Math.atan2(Math.sin(yaw), Math.cos(yaw)),
    away = T.MathUtils.smoothstep(Math.abs(turned), 0.45, 1),
    side = turned * away;
  return out.set(Math.sin(side), 0, Math.cos(side)).multiplyScalar(2.4).add(head).lerp(camera, 1 - away);
}

function player(model: Extract<Model, { kind: "player" }>, q: Budget, look: MatchLook): Subject {
  const { art, wearer, kit, keeper, crest, brand } = model,
    front = shirtFront(2048),
    outfit: Outfit = {
      ...{ shirt: kit.primary, trim: kit.secondary, pattern: kit.pattern, shorts: kit.shorts, socks: kit.socks, details: kit.details },
      ...{ crest, keeper, official: false },
    };
  front.paint(brand, outfit);
  const man = dressed(art, q, q, wearer.player, look, { ...outfit, front: front.map }, false, 2),
    { mesh, hair, profile, surface } = man,
    { bones } = mesh.skeleton,
    body = { bones, profile, grip: surface.grip },
    head = new T.Vector3(),
    eyes = new T.Vector3();
  for (const part of hair?.meshes ?? []) part.frustumCulled = false;
  return {
    mesh,
    head,
    // The buttons lie over the lower edge, so there is more room below the feet than above the head.
    whole: { from: "floor", y: 0.86, tall: 2.4, yaw: 0.16 },
    wear: (next) => man.restyle(next),
    detail: man.detail,
    pose(_, time, yaw, camera, mood) {
      stand(body, { move: "rest", x: 0, z: 0, yaw }, time);
      for (const side of [-1, 1]) {
        const arm = bones[side > 0 ? 12 : 6];
        arm.rotation.set(-0.02, 0.1 * side, 0.2 * side, "ZXY");
        shrug(bones[side > 0 ? 19 : 18], arm, side);
      }
      bones[0].updateMatrixWorld(true);
      head.set(0, 0.06, 0.03).applyMatrix4(bones[2].matrixWorld);
      gaze(bones, eyesOn(eyes, camera, head, yaw), 0.8);
      surface.animate(time, profile.offset, 0.06, 0, 0, 0, mood === "stern" ? 0.5 : 0, 0, { calm: 0.15, smile: 0.8, stern: 0 }[mood]);
    },
    dispose() {
      mesh.skeleton.dispose();
      surface.dispose();
      hair?.dispose();
      front.map.dispose();
    },
  };
}

/** A round stool with a wooden seat, as photographers have them. */
function stool() {
  const wood = new T.MeshStandardMaterial({
      map: texture(256, 256, (g) => {
        g.fillStyle = "#9a7650";
        g.fillRect(0, 0, 256, 256);
        for (let i = 0; i < 90; i++) {
          g.fillStyle = i % 3 ? "#7e5c3b2e" : "#c39a6a2e";
          g.fillRect(0, (i * 73) % 256, 256, 1 + (i % 4));
        }
      }),
      roughness: 0.55,
    }),
    steel = new T.MeshStandardMaterial({ color: "#26292e", roughness: 0.45, metalness: 0.5 }),
    group = new T.Group();
  const add = (geometry: T.BufferGeometry, material: T.Material) => {
    const part = new T.Mesh(geometry, material);
    part.castShadow = part.receiveShadow = true;
    group.add(part);
    return part;
  };
  add(new T.CylinderGeometry(0.17, 0.165, 0.035, 48), wood).position.y = SEAT - 0.03;
  for (let i = 0; i < 4; i++) {
    const turn = Math.PI / 4 + (i * Math.PI) / 2,
      leg = add(new T.CylinderGeometry(0.011, 0.011, SEAT - 0.03, 12), steel);
    leg.position.set(Math.cos(turn) * 0.15, (SEAT - 0.04) / 2, Math.sin(turn) * 0.15);
    leg.rotation.set(Math.sin(turn) * -0.1, 0, Math.cos(turn) * 0.1);
  }
  const ring = add(new T.TorusGeometry(0.155, 0.007, 10, 48), steel);
  ring.rotation.x = Math.PI / 2;
  ring.position.y = 0.16;
  return group;
}

function sitter({ art, person }: Extract<Model, { kind: "person" }>, q: Budget, look: MatchLook): Subject {
  const body = dress(art, q, q, { ...person, look }),
    chair: Chair = { x: 0, z: 0, floor: 0, seat: SEAT, yaw: 0 },
    // This number folds the hands in the lap.
    guest = new Guest(chair, "listen", body, 0.21),
    eyes = new T.Vector3(),
    scene: Scene = { time: 0, manager: eyes, heat: 0 },
    prop = stool();
  let worn = person;
  return {
    mesh: body.mesh,
    prop,
    head: guest.head,
    whole: { from: "floor", y: 0.62, tall: 1.72, yaw: 0.42 },
    wear(next, clothes = worn) {
      worn = clothes;
      body.restyle({ ...clothes, look: next });
      body.holds(ROOM);
    },
    detail: body.detail,
    pose(dt, time, yaw, camera, mood) {
      chair.yaw = yaw;
      prop.rotation.y = yaw;
      scene.time = time;
      guest.warmth = { calm: 0.25, smile: 1, stern: -0.8 }[mood];
      eyesOn(eyes, camera, guest.head, yaw);
      guest.step(dt, scene, dt === 0);
    },
    dispose: body.dispose,
  };
}
export function mountLook(canvas: HTMLCanvasElement, setup: { quality: Quality; look: MatchLook; model: Model }, events: LookStageEvents, signal: AbortSignal) {
  // One person is light work, and hair grows strand by strand only from High on.
  const own = presets[setup.quality],
    q = { ...own, detail: Math.max(2, own.detail) } as Budget;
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
    console.warn("The appearance editor closes its 3D view", why);
    dispose();
    events.lost();
  }
  signal.addEventListener("abort", dispose, { once: true });
  const ears = new AbortController();
  scrap.push(() => ears.abort());
  canvas.addEventListener("webglcontextlost", (e) => (e.preventDefault(), fail("context lost")), { signal: ears.signal });

  const subject = setup.model.kind === "player" ? player(setup.model, q, setup.look) : sitter(setup.model, q, setup.look);
  scrap.push(subject.dispose);
  subject.mesh.castShadow = subject.mesh.receiveShadow = !!q.shadow;
  subject.mesh.frustumCulled = false;
  const shadowed = () =>
    subject.mesh.traverse((o) => {
      if (o instanceof T.SkinnedMesh) o.castShadow = o.receiveShadow = !!q.shadow;
    });
  shadowed();
  const place = photoStudio(q, [subject.mesh]),
    people = new T.Group();
  scrap.push(place.dispose);
  people.add(subject.mesh);
  if (subject.prop) people.add(subject.prop);
  place.scene.add(people);
  const camera = new T.PerspectiveCamera(20, 1, 0.2, 60),
    lens = broadcastLens(renderer, camera, q, { night: false, weather: "clear", glow: q.detail >= 2 });
  scrap.push(lens.dispose);
  lens.grade(place.grade, place.glow);

  // ---------------------------------------------------------- the view
  let width = 1,
    height = 1,
    cut = true,
    time = 40,
    still = false,
    mood: Mood = "calm",
    next: [MatchLook, Omit<Person, "look">?] | undefined;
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
  const wish = { yaw: 0.2, pitch: 0.02, zoom: 1, y: 0, tall: 0.5, near: 1 },
    now = { ...wish };
  const middle = new T.Vector3();
  function aim(dt: number) {
    const k = cut ? 1 : 1 - Math.exp(-dt * 7);
    for (const key of ["yaw", "pitch", "zoom", "y", "tall", "near"] as const) now[key] += (wish[key] - now[key]) * k;
    const tall = now.tall * now.zoom,
      half = Math.tan(T.MathUtils.degToRad(camera.fov / 2)),
      // A narrow window steps back until the shoulders fit in.
      far = Math.max(tall / 2, (tall * T.MathUtils.lerp(0.52, 0.7, now.near)) / 2 / camera.aspect) / half;
    middle.copy(subject.head).multiplyScalar(now.near);
    middle.y += now.y;
    camera.position.set(middle.x, Math.max(0.12, middle.y + Math.sin(now.pitch) * far), middle.z + Math.cos(now.pitch) * far);
    camera.lookAt(middle);
    camera.updateProjectionMatrix();
    camera.updateMatrixWorld();
    return far;
  }
  function draw(dt: number) {
    if (next) {
      subject.wear(...next);
      shadowed();
      next = undefined;
    }
    if (!still) time += dt;
    people.updateMatrixWorld(true);
    // The head moves with the body, and the camera with the head.
    subject.pose(dt, time, now.yaw, camera.position, mood);
    const far = aim(dt);
    subject.detail((height * renderer.getPixelRatio() * 0.91 * camera.projectionMatrix.elements[5]) / far);
    place.settle();
    lens.render(place.scene, "broadcast", far, cut ? -1 : dt, undefined, 0);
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
      // Late pictures count, not the slow pace that was asked for, and not the moment in which new hair grows.
      const grows = !!next;
      draw(T.MathUtils.clamp(gap / 1000, 0.001, 0.1));
      if (grows) return void (last = performance.now());
      clock += Math.max(1, gap - due + 1000 / 60);
      governor.observe(clock, gap < 1000);
      resolution();
      if (governor.overloaded && !told) {
        told = true;
        events.slow();
      }
    } catch (e) {
      fail(e);
    }
  }

  // ---------------------------------------------------------- the mouse
  let drag: { x: number; y: number; yaw: number; pitch: number } | undefined;
  const on = <K extends keyof HTMLElementEventMap>(kind: K, act: (e: HTMLElementEventMap[K]) => void) => canvas.addEventListener(kind, act, { signal: ears.signal, passive: false });
  on("pointerdown", (e) => {
    if (e.button) return;
    drag = { x: e.clientX, y: e.clientY, yaw: wish.yaw, pitch: wish.pitch };
    canvas.setPointerCapture(e.pointerId);
    canvas.style.cursor = "grabbing";
  });
  on("pointermove", (e) => {
    if (!drag) return;
    wish.yaw = drag.yaw + (e.clientX - drag.x) * 0.0085;
    wish.pitch = T.MathUtils.clamp(drag.pitch + (e.clientY - drag.y) * 0.003, -0.25, 0.9);
  });
  const drop = () => {
    drag = undefined;
    canvas.style.cursor = "grab";
  };
  on("pointerup", drop);
  on("pointercancel", drop);
  on("wheel", (e) => {
    e.preventDefault();
    const before = wish.zoom;
    wish.zoom = T.MathUtils.clamp(wish.zoom * Math.exp(e.deltaY * 0.0011), Math.min(1, 0.26 / wish.tall), 2.5 / wish.tall);
    // Closer goes towards what is under the mouse, up or down.
    const box = canvas.getBoundingClientRect(),
      up = 0.5 - (e.clientY - box.top) / box.height;
    wish.y = T.MathUtils.clamp(wish.y + up * wish.tall * (before - wish.zoom), wish.near ? -1 : 0.1, wish.near ? 0.15 : 1.9);
  });
  canvas.style.cursor = "grab";

  const observer = new ResizeObserver(resize);
  observer.observe(canvas.parentElement ?? canvas);
  scrap.push(() => observer.disconnect());
  resize();
  resolution();
  frame = requestAnimationFrame(loop);

  return {
    wear(look: MatchLook, clothes?: Omit<Person, "look">) {
      next = [look, clothes];
    },
    look(shot: Shot) {
      const { from, y, tall, yaw } = shot === "whole" ? subject.whole : VIEWS[shot],
        round = Math.PI * 2;
      // The short way round
      Object.assign(wish, { y, tall, near: Number(from === "head"), zoom: 1, pitch: 0.02, yaw: yaw + Math.round((now.yaw - yaw) / round) * round });
    },
    feel(next: Mood) {
      mood = next;
    },
    /** For the arrow keys. */
    turn(by: number) {
      wish.yaw += by;
    },
    stats: () => ({ calls: renderer.info.render.calls, triangles: renderer.info.render.triangles, scale: governor.scale }),
    /** For pictures: everything in its place at once. */
    still(seconds: number) {
      still = true;
      time = seconds;
      cut = true;
      draw(0);
      cut = true;
      draw(0);
      draw(0.03);
    },
    dispose,
  };
}
export type LookStage = ReturnType<typeof mountLook>;
