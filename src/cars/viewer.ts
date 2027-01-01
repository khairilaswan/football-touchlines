import * as T from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { budgets } from "../facilities/estate/budget";
import { Settle } from "../facilities/estate/settle";
import { broadcastLens } from "../screens/career/live/three/lens";
import { pixelRatio, presets, ResolutionGovernor, type Quality } from "../screens/career/live/three/quality";
import { motionReduced } from "../ui/prefs";
import { hallFile, type CarModel, type Seat } from "./cars";
import { drawings } from "./drawings";
import { buildCar, buildHall, plainHall, readCar, readHall } from "./model";
import { forgetReliefs } from "./relief";
import { hall, middle, shared } from "./surface";

/** Around the car, or in one of its seats. */
export type Mode = "outside" | "inside";
export type CarViewer = Awaited<ReturnType<typeof mountCar>>;

/** Where to stand for a first look and for each side, as angles around the car and metres away. */
export const sides = {
  front: { name: "Front", turn: 0.62, tilt: 0.155, far: 5.6 },
  side: { name: "Side", turn: Math.PI / 2, tilt: 0.1, far: 5.9 },
  back: { name: "Back", turn: Math.PI - 0.62, tilt: 0.17, far: 5.6 },
} as const;
export type SideId = keyof typeof sides;

/** Side of the sharp picture of the hall. */
const mirrors = { low: 256, medium: 512, high: 1024, ultra: 1024 } as const;
const outdoors = { exposure: 1.2, saturation: 1.02, lift: [0, 0, 0], gain: [1, 1, 1] },
  seated = { exposure: 1.45, saturation: 1, lift: [0.002, 0.002, 0.002], gain: [1, 1, 1] };
/** How much brighter the cabin gets for somebody in it, and for somebody who looks in. */
const boost = { inside: 4.2, outside: 1.9 };

/** One car in the hall of the dealer. A picture is drawn only when something changes, plus the few frames that smooth it. */
export async function mountCar(canvas: HTMLCanvasElement, model: CarModel, quality: Quality, right: boolean, outerSignal: AbortSignal, on: { lost(): void }) {
  const events = new AbortController(),
    { signal } = events;
  outerSignal.addEventListener("abort", () => dispose(), { signal });
  let frame = 0,
    disposed = false,
    renderer: T.WebGLRenderer | undefined;
  const ended = (thing: { dispose(): void }) => signal.addEventListener("abort", () => thing.dispose());
  function dispose() {
    if (disposed) return;
    disposed = true;
    cancelAnimationFrame(frame);
    events.abort();
    if (!renderer) return;
    renderer.dispose();
    if (!renderer.getContext().isContextLost()) renderer.forceContextLoss();
  }
  try {
    const files = await Promise.all([readCar(model, signal), readHall(hallFile, signal)]);
    signal.throwIfAborted();
    return mount(...files);
  } catch (error) {
    dispose();
    throw error;
  }

  function mount(carFile: Awaited<ReturnType<typeof readCar>>, hallFileRead: Awaited<ReturnType<typeof readHall>>) {
    const q = presets[quality],
      budget = budgets[quality],
      scene = new T.Scene(),
      camera = new T.PerspectiveCamera(32, 1, 0.05, 40);
    renderer = new T.WebGLRenderer({ canvas, antialias: !budget.settle, alpha: false });
    const gl = renderer;
    gl.info.autoReset = false;
    scene.background = new T.Color(0x0a0c0e);
    const all = shared();
    all.lightTop.value = hallFileRead.facts.lightTop;
    all.shade.value = carFile.shadow!;
    all.shadeHalf.value.set(...carFile.facts.shadow!.half);

    // ---------------------------------------------------------- the hall and what shines in the car
    const blank = new T.DataTexture(new Uint8Array(4), 1, 1);
    blank.needsUpdate = true;
    ended(blank);
    {
      const stage = new T.Scene(),
        bare = plainHall(hallFileRead),
        target = new T.WebGLCubeRenderTarget(mirrors[quality], { type: T.HalfFloatType, generateMipmaps: true, minFilter: T.LinearMipmapLinearFilter }),
        eye = new T.CubeCamera(0.05, 30, target),
        filter = new T.PMREMGenerator(gl);
      stage.add(bare);
      eye.position.copy(middle);
      eye.update(gl, stage);
      const soft = filter.fromScene(stage, 0, 0.05, 30, { size: 256, position: middle });
      filter.dispose();
      for (const o of bare.children) ((o as T.Mesh).material as T.Material).dispose();
      all.sharp.value = target.texture;
      all.envMap.value = soft.texture;
      ended(target);
      ended(soft);
    }
    const room = buildHall(hallFileRead, all);
    ended({ dispose: () => tidy(room) });
    const drawn = drawings(model.badge),
      car = buildCar(carFile, model, all, drawn, right);
    ended({ dispose: () => tidy(car) });
    ended({ dispose: () => [...Object.values(drawn), carFile.shadow!].forEach((t) => t.dispose()) });
    ended({ dispose: forgetReliefs });
    scene.add(room, car);

    // ---------------------------------------------------------- the mirror in the floor
    const below = new T.WebGLRenderTarget(1, 1, { type: T.HalfFloatType, samples: 4, generateMipmaps: true, minFilter: T.LinearMipmapLinearFilter });
    ended(below);
    all.below.value = budget.mirror ? below.texture : blank;
    function mirror() {
      if (!budget.mirror || mode !== "outside") return;
      room.visible = false;
      scene.background = null;
      car.scale.y = -1;
      all.flip.value = -1;
      for (const o of car.children) o.visible = o.userData.outer;
      gl.setRenderTarget(below);
      gl.setClearColor(0, 0);
      gl.clear();
      gl.render(scene, camera);
      gl.setRenderTarget(null);
      car.scale.y = 1;
      all.flip.value = 1;
      room.visible = true;
      for (const o of car.children) o.visible = true;
      scene.background = dark;
    }
    const dark = scene.background;

    const lens = broadcastLens(gl, camera, q, undefined, { bloom: budget.bloom, reach: [0.02, 0.22, 0.02, 40], frames: budget.settle });
    ended(lens);

    // ---------------------------------------------------------- views
    let mode: Mode = "outside",
      seat: Seat = model.seats[0],
      yaw = 0,
      pitch = 0,
      wide = 62;
    const controls = new OrbitControls(camera, canvas);
    ended(controls);
    controls.enableDamping = !motionReduced();
    controls.dampingFactor = 0.09;
    controls.rotateSpeed = 0.62;
    controls.zoomSpeed = 0.7;
    controls.zoomToCursor = true;
    controls.enablePan = false;
    controls.minDistance = 0.5;
    controls.maxDistance = 6.3;
    controls.minPolarAngle = 0.35;
    controls.maxPolarAngle = Math.PI / 2 - 0.035;
    const [halfWide, tall, halfLong] = model.size,
      centre = new T.Vector3(0, tall * 0.42, 0),
      spot = new T.Vector3();
    /** Nobody walks through the car or through the walls. */
    function keepOut() {
      const { target } = controls;
      target.clamp(spot.set(-halfWide, 0.15, -halfLong), new T.Vector3(halfWide, tall, halfLong));
      const at = camera.position,
        r = [halfWide + 0.42, tall + 0.35, halfLong + 0.42],
        inner = Math.hypot(at.x / r[0], at.y / r[1], at.z / r[2]);
      if (inner < 1) at.multiplyScalar(1 / Math.max(inner, 0.05));
      at.clamp(spot.set(-hall.x + 0.25, 0.14, -hall.z + 0.4), new T.Vector3(hall.x - 0.25, hall.y - 0.5, hall.z - 0.4));
      camera.lookAt(target);
    }
    let flight: ((now: number) => boolean) | null = null;
    controls.addEventListener("start", () => (flight = null));
    controls.addEventListener("change", request);

    /** Walk to one side of the car. */
    function walkTo(id: SideId, animate = true) {
      const { turn, tilt, far } = sides[id],
        from = new T.Spherical().setFromVector3(spot.subVectors(camera.position, controls.target)),
        aim = controls.target.clone(),
        // A tall window needs more room for the whole length.
        away = Math.min(6.3, far * Math.max(1, 1.5 / camera.aspect)),
        // The short way round
        end = turn + 2 * Math.PI * Math.round((from.theta - turn) / (2 * Math.PI)),
        began = performance.now();
      flight = (now) => {
        const t = animate && !motionReduced() ? T.MathUtils.smootherstep(now - began, 0, 1100) : 1;
        controls.target.lerpVectors(aim, centre, t);
        const a = T.MathUtils.lerp(from.theta, end, t),
          up = T.MathUtils.lerp(Math.PI / 2 - from.phi, tilt, t),
          d = T.MathUtils.lerp(from.radius, away, t);
        camera.position.set(Math.sin(a) * Math.cos(up) * d, Math.sin(up) * d, Math.cos(a) * Math.cos(up) * d).add(controls.target);
        keepOut();
        return t < 1;
      };
      request();
    }
    /** In a seat, the view turns like a head does. */
    function look() {
      const [x, y, z] = seat.eye;
      camera.position.set(right ? -x : x, y, z);
      camera.rotation.set(pitch, yaw + Math.PI, 0, "YXZ");
      camera.fov = wide;
      camera.updateProjectionMatrix();
    }
    function sit(id: string) {
      seat = model.seats.find((s) => s.id === id) ?? model.seats[0];
      // A little towards the middle, where there is most to see
      yaw = (right ? -1 : 1) * seat.eye[0] * 0.43;
      pitch = seat.tilt;
      wide = 62;
      look();
    }
    function enter(next: Mode, where?: string, animate = true) {
      const came = mode !== next;
      mode = next;
      flight = null;
      controls.enabled = mode === "outside";
      all.boost.value = boost[mode];
      if (mode === "inside") {
        camera.near = 0.03;
        sit(where ?? seat.id);
        cut = true;
      } else {
        camera.fov = frameFov();
        camera.near = 0.05;
        camera.updateProjectionMatrix();
        if (came) {
          controls.target.copy(centre);
          camera.position.set(0, 1, 5).applyAxisAngle(new T.Vector3(0, 1, 0), sides.front.turn);
          cut = true;
        }
        walkTo((where as SideId) ?? "front", animate && !came);
      }
      request();
    }
    /** A narrow window sees as much from side to side as a square one. */
    const frameFov = () => (camera.aspect >= 1.25 ? 32 : T.MathUtils.radToDeg(2 * Math.atan((Math.tan(T.MathUtils.degToRad(16)) * 1.25) / camera.aspect)));
    let down: { id: number; x: number; y: number } | null = null;
    canvas.addEventListener(
      "pointerdown",
      (e) => {
        canvas.focus({ preventScroll: true });
        if (mode !== "inside" || !e.isPrimary || e.button) return;
        down = { id: e.pointerId, x: e.clientX, y: e.clientY };
        canvas.setPointerCapture(e.pointerId);
      },
      { signal },
    );
    const turnHead = (dx: number, dy: number) => {
      yaw = T.MathUtils.clamp(yaw + dx, -2.75, 2.75);
      pitch = T.MathUtils.clamp(pitch + dy, -1.25, 1.1);
      look();
      request();
    };
    canvas.addEventListener(
      "pointermove",
      (e) => {
        if (down?.id !== e.pointerId) return;
        const k = T.MathUtils.degToRad(wide) / canvas.clientHeight;
        turnHead((e.clientX - down.x) * k, (e.clientY - down.y) * k);
        down = { id: e.pointerId, x: e.clientX, y: e.clientY };
      },
      { signal },
    );
    for (const type of ["pointerup", "pointercancel"] as const) canvas.addEventListener(type, () => (down = null), { signal });
    canvas.addEventListener(
      "wheel",
      (e) => {
        if (mode !== "inside") return;
        e.preventDefault();
        nearer(Math.exp(e.deltaY * 0.0011));
      },
      { signal, passive: false },
    );
    function nearer(k: number) {
      if (mode === "inside") {
        wide = T.MathUtils.clamp(wide * k, 22, 74);
        look();
      } else {
        flight = null;
        spot.subVectors(camera.position, controls.target).clampLength(controls.minDistance / k, controls.maxDistance / k);
        camera.position.copy(controls.target).addScaledVector(spot, k);
        keepOut();
      }
      request();
    }
    canvas.addEventListener(
      "keydown",
      (e) => {
        const step = { ArrowLeft: [1, 0], ArrowRight: [-1, 0], ArrowUp: [0, 1], ArrowDown: [0, -1] }[e.key];
        if (e.ctrlKey || e.metaKey || e.altKey) return;
        if (step) {
          e.preventDefault();
          if (mode === "inside") return turnHead(step[0] * 0.14, step[1] * 0.1);
          flight = null;
          const at = new T.Spherical().setFromVector3(spot.subVectors(camera.position, controls.target));
          at.theta -= step[0] * 0.16;
          at.phi = T.MathUtils.clamp(at.phi - step[1] * 0.07, controls.minPolarAngle, controls.maxPolarAngle);
          camera.position.setFromSpherical(at).add(controls.target);
          keepOut();
          request();
        } else if (e.key === "+" || e.key === "=") nearer(0.88);
        else if (e.key === "-") nearer(1 / 0.88);
      },
      { signal },
    );

    // ---------------------------------------------------------- pictures
    const settle = new Settle(budget.settle),
      governor = new ResolutionGovernor();
    let cut = true,
      sharp = false,
      last = 0,
      width = 0,
      high = 0;
    function resolution() {
      const ratio = pixelRatio(q, width, high, window.devicePixelRatio, gl.capabilities.maxTextureSize),
        wanted = ratio * (sharp ? 1 : governor.scale);
      if (gl.getPixelRatio() !== wanted) gl.setPixelRatio(wanted);
      const { width: w, height: h } = canvas;
      if (all.screenSize.value.x !== w || all.screenSize.value.y !== h) {
        all.screenSize.value.set(w, h);
        if (budget.mirror) below.setSize(Math.ceil(w / 2), Math.ceil(h / 2));
      }
    }
    function render(now: number) {
      if (disposed) return;
      frame = 0;
      try {
        if (flight && !flight(now)) flight = null;
        let moving = !!flight || !!down;
        if (mode === "outside" && !flight) {
          moving = controls.update() || moving;
          keepOut();
        }
        if (!moving && settle.done) return;
        let still = settle.next(moving);
        governor.observe(now, !still);
        if (!moving && still >= Math.min(3, settle.limit) && !sharp && governor.scale < 1) {
          sharp = true;
          settle.restart();
          still = settle.next(false);
        }
        resolution();
        gl.info.reset();
        camera.updateMatrixWorld();
        all.grain.value = (still * 0.618) % 1;
        mirror();
        lens.grade(mode === "inside" ? seated : outdoors, 0.035);
        lens.render(scene, "broadcast", 20, cut ? -1 : (now - last) / 1000, undefined, still);
        cut = false;
        last = now;
        if (moving || !settle.done) frame = requestAnimationFrame(render);
      } catch (error) {
        console.warn("The view of the car stopped", error);
        dispose();
        on.lost();
      }
    }
    function request() {
      settle.restart();
      sharp = false;
      if (!frame && !disposed) frame = requestAnimationFrame(render);
    }
    function resize() {
      const [w, h] = [canvas.clientWidth, canvas.clientHeight];
      if (!w || !h || (w === width && h === high)) return;
      const opening = !width;
      [width, high] = [w, h];
      camera.aspect = w / h;
      if (mode === "outside") camera.fov = frameFov();
      camera.updateProjectionMatrix();
      gl.setSize(w, h, false);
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
    const observer = new ResizeObserver(resize);
    observer.observe(canvas);
    signal.addEventListener("abort", () => observer.disconnect());
    controls.target.copy(centre);
    camera.position.set(3, 1.4, 4.4);
    resize();
    return {
      dispose,
      /** Go to a side of the car, or to one of its seats. */
      enter,
      nearer,
      /** For tests: look at a place from another one. */
      stand(from: readonly [number, number, number], at: readonly [number, number, number], fov: number) {
        flight = null;
        controls.enabled = false;
        mode = "outside";
        controls.target.set(...at);
        camera.position.set(...from);
        camera.fov = fov;
        camera.updateProjectionMatrix();
        camera.lookAt(...at);
        request();
      },
      head(turn: number, tilt: number, fov: number) {
        [yaw, pitch, wide] = [turn, tilt, fov];
        look();
        request();
      },
      stats: () => ({ calls: gl.info.render.calls, triangles: gl.info.render.triangles, busy: !!frame, ...gl.info.memory }),
    };
  }
}

/** Free what a group holds on the graphics card. */
function tidy(group: T.Group) {
  for (const o of group.children as T.Mesh[]) {
    o.geometry.dispose();
    (o.material as T.Material).dispose();
  }
}
