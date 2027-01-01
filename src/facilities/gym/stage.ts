import * as T from "three";
import type { Club } from "../../talk/press3d/board";
import { ground as clubColour } from "../../talk/press3d/board";
import { dressed, release } from "../../screens/career/live/dressing/room";
import { shirtFronts } from "../../screens/career/live/three/brand";
import { contactShadows } from "../../screens/career/live/three/contactShadows";
import { PART } from "../../screens/career/live/three/athleteModel";
import { broadcastLens } from "../../screens/career/live/three/lens";
import { pixelRatio, presets, ResolutionGovernor, type Quality } from "../../screens/career/live/three/quality";
import { budgets } from "../estate/budget";
import { contact } from "../estate/dressingRoom";
import { palette } from "../estate/materials";
import { tiredness } from "../estate/roster";
import { trainingClothes, type Person, type SquadArt } from "../estate/squad";
import type { TrainingGroundView } from "../types";
import { barbell, cable, chainFrom, crank, dumbbell, flywheel, handle, kettlebell, metals, pedal, postFrom, pulley, rowerSeat, saddleTop, seatPost, stack, stackAt, wheelAt } from "./machines";
import { gaze, gear, held, moves, saddle, type Body, type Held } from "./moves";
import { viewOf, type Fixture, type Guest, type GymPlan, type Sight, type Station } from "./plan";
import { gymRoom, type Look } from "./room";

// The gym with the squad at work in it. Every pose follows from the time
// alone, so it can stop, go on, and begin anywhere.

/** Pictures a second, and while everybody stands still. */
const PACE = 30,
  STILL = 12;

export interface GymSetup {
  plan: GymPlan;
  guests: Guest[];
  ground: TrainingGroundView;
  look: Omit<Look, "club">;
  /** The name of the club. */
  name: string;
  quality: Quality;
  sight: Sight;
}
export interface GymEvents {
  /** A click on a player, or on nobody. */
  pick(id: number | undefined): void;
  hover(id: number | undefined): void;
  /** After each picture. `where` gives the place above a head, in pixels, or null when it is out of sight. */
  drawn(where: (id: number) => [x: number, y: number] | null): void;
  /** The picture is gone and does not come back. */
  lost(): void;
}

const wearsOf = ({ player, task, station }: Guest): Person["wears"] =>
  !player ? "staff" : task !== "train" || station.move === "rest" ? "tracksuit" : player.player.natural_position === "GK" ? "keeper" : "shirt";

const at = new T.Vector3(),
  to = new T.Vector3(),
  size = new T.Vector3(),
  turned = new T.Quaternion(),
  UP = new T.Vector3(0, 1, 0);

/** Nobody wears studs on a rubber floor. */
function trainers(material: T.Material) {
  const inner = material.onBeforeCompile,
    key = material.customProgramCacheKey();
  material.onBeforeCompile = (shader, gl) => {
    inner.call(material, shader, gl);
    shader.fragmentShader = shader.fragmentShader.replace("void main() {", `void main() {\nif(floor(vPart+.5)==${PART.boots}.&&abs(vDetail.y-.4)<.2)discard;`);
  };
  material.customProgramCacheKey = () => key + "trainers";
}

/** The moving parts of one machine or weight, and how they follow the one who uses it. */
type Gear = (out: Held | undefined, body: Body | undefined) => void;

/** Puts the things that move into `group`. */
function outfit(group: T.Group, plan: GymPlan, metal: T.Material, tint: string, guests: Guest[]) {
  const shapes = new Map<string, T.BufferGeometry>();
  const thing = (key: string, make: () => T.BufferGeometry, parent: T.Object3D = group) => {
    if (!shapes.has(key)) shapes.set(key, make());
    const mesh = new T.Mesh(shapes.get(key), metal);
    mesh.castShadow = true;
    parent.add(mesh);
    return mesh;
  };
  const follow = (mesh: T.Mesh, place: T.Matrix4) => place.decompose(mesh.position, mesh.quaternion, mesh.scale);
  /** A cable from `from` in the space of a machine to a place in the room. */
  const pull = (mesh: T.Mesh, base: T.Object3D, from: T.Vector3, end: T.Vector3) => {
    at.copy(from).applyMatrix4(base.matrixWorld);
    size.subVectors(end, at);
    const long = size.length();
    mesh.position.copy(at);
    mesh.quaternion.copy(turned.setFromUnitVectors(UP, size.normalize()));
    mesh.scale.set(1, long, 1);
    return long;
  };
  /** The space of a machine. */
  const base = ({ x, z, yaw }: Pick<Station, "x" | "z" | "yaw">) => {
    const g = new T.Group();
    g.position.set(x, 0, z);
    g.rotation.y = yaw;
    group.add(g);
    g.updateMatrixWorld(true);
    return g;
  };
  /** A bar that lies at `y` and `front` in the space of its rack while nobody has it. */
  const bar = (f: Fixture, load: number, y: number, front: number): Gear => {
    const mesh = thing("bar" + load, () => barbell(load, tint)),
      rest = new T.Matrix4().makeTranslation(f.x, y, f.z + front);
    return (out) => follow(mesh, out?.bar ?? rest);
  };

  const build: Partial<Record<Fixture["kind"], (f: Fixture, s: Station) => Gear>> = {
    rack: (f) => bar(f, 3, 1.462, -0.11),
    platform: (f) => bar(f, 3, 0.232, 0),
    bench: (f) => bar(f, 2, 0.972, -0.845),
    bike(_, s) {
      const g = base(s),
        cranks = thing("crank", crank, g),
        pedals = [1, -1].map(() => thing("pedal", pedal, g)),
        wheel = thing("wheel", () => flywheel(tint), g),
        seat = thing("saddle", saddleTop, g),
        post = thing("post", seatPost);
      cranks.position.set(0, gear.axle.y, gear.axle.z);
      wheel.position.copy(wheelAt);
      return (out, body) => {
        const turn = out?.turn ?? 0.6;
        seat.position.set(0, body ? saddle(body.profile) : 0.96, -0.24);
        pull(post, g, postFrom, to.set(0, seat.position.y - 0.04, -0.26).applyMatrix4(g.matrixWorld));
        cranks.rotation.x = turn;
        wheel.rotation.x = turn * 3.7;
        pedals.forEach((p, i) => {
          const a = turn + i * Math.PI;
          p.position.set((i ? -1 : 1) * 0.13, gear.axle.y + gear.crank * Math.cos(a), gear.axle.z + gear.crank * Math.sin(a));
          p.rotation.x = body ? 0.16 + 0.2 * Math.sin(a + 0.6) : 0;
        });
      };
    },
    rower(_, s) {
      const g = base(s),
        seat = thing("seat", rowerSeat, g),
        grip = thing("grip", () => handle(0.25)),
        chain = thing("cable", cable),
        rest = new T.Matrix4().makeRotationY(s.yaw).setPosition(to.set(0, 0.5, 0.8).applyMatrix4(g.matrixWorld));
      return (out) => {
        seat.position.z = out?.slide ?? 0;
        follow(grip, out?.bar ?? rest);
        pull(chain, g, chainFrom, grip.position);
      };
    },
    tower(_, s) {
      const g = base(s),
        grip = thing("wide", () => handle(0.52, 0.07)),
        line = thing("cable", cable),
        weights = thing("stack", stack, g),
        hanger = thing("cable", cable),
        rest = new T.Matrix4().makeRotationY(s.yaw).setPosition(to.set(0, 1.86, 0.13).applyMatrix4(g.matrixWorld));
      let least = Infinity;
      return (out) => {
        follow(grip, out?.bar ?? rest);
        const long = pull(line, g, pulley, grip.position);
        least = Math.min(least, long);
        weights.position.copy(stackAt).y = long - least - 0.2;
        to.set(0, 0.78 + long - least, 0.66).applyMatrix4(g.matrixWorld);
        pull(hanger, g, at.set(0, 2.18, 0.66).clone(), to);
      };
    },
  };
  const near = (a: Pick<Station, "x" | "z">, b: Pick<Station, "x" | "z">, gap: number) => Math.hypot(a.x - b.x, a.z - b.z) < gap;
  const uses: Partial<Record<Station["move"], Fixture["kind"]>> = { squat: "rack", deadlift: "platform", bench: "bench", bike: "bike", row: "rower", pulldown: "tower" };
  /** What each one works with, in the order of `guests`, and what nobody uses. */
  const own = new Map<Guest, Gear>();
  for (const f of plan.fixtures) {
    const user = guests.find(({ station }) => uses[station.move] === f.kind && near(station, f, 0.5)),
      // The footprint of a tower goes further ahead than the one who uses it.
      back = f.kind === "tower" ? -0.15 : 0,
      place: Station = user?.station ?? { move: "rest", x: f.x + Math.sin(f.yaw) * back, z: f.z + Math.cos(f.yaw) * back, yaw: f.yaw };
    const move = build[f.kind]?.(f, place);
    if (!move) continue;
    if (user) own.set(user, move);
    else move(undefined, undefined);
  }
  for (const guest of guests) {
    const { move } = guest.station;
    if (move === "goblet") {
      const bell = thing("bell", () => kettlebell(tint));
      own.set(guest, (out) => out && follow(bell, out.bar));
    } else if (move === "curl" || move === "press") {
      const pair = [0, 1].map(() => thing(move, () => dumbbell(move === "curl" ? 0.55 : 0.8)));
      own.set(guest, (out) => out && pair.forEach((mesh, i) => follow(mesh, out.hands[i])));
    }
  }
  return own;
}

export async function mountGym(canvas: HTMLCanvasElement, setup: GymSetup, { athlete, brands }: SquadArt, events: GymEvents, signal: AbortSignal) {
  const { plan, guests, ground, quality } = setup;
  const q = presets[quality],
    budget = budgets[quality],
    // The light of the room falls only on the materials from Medium on.
    body = q.detail ? q : presets.medium;
  const renderer = new T.WebGLRenderer({ canvas, antialias: !budget.settle, alpha: false, powerPreference: "high-performance" });
  renderer.shadowMap.enabled = false;
  renderer.info.autoReset = false;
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
    console.warn("The gym closes", why);
    dispose();
    events.lost();
  }
  signal.addEventListener("abort", dispose, { once: true });
  const own = new AbortController();
  scrap.push(() => own.abort());
  canvas.addEventListener("webglcontextlost", (e) => (e.preventDefault(), fail("context lost")), { signal: own.signal });

  // ---------------------------------------------------------- the people
  const fronts = shirtFronts(brands, q.detail);
  scrap.push(fronts.dispose);
  const clothes = trainingClothes(ground, fronts),
    club: Club = { name: setup.name, primary: ground.kit_primary, secondary: ground.kit_secondary, brand: brands?.[0] },
    metal = metals(),
    people = new T.Group(),
    things = new T.Group();
  people.add(things);
  const machines = outfit(things, plan, metal, clubColour(club), guests);
  const all = guests.map((guest) => {
    const { player, look, id, station } = guest,
      wears = wearsOf(guest),
      // Nobody lifts in the gloves of a goalkeeper.
      man = dressed(athlete, q, body, player?.player ?? { id }, look, { ...clothes[wears], keeper: false }, false),
      { mesh, profile, surface, pelt } = man;
    trainers(surface.material);
    people.add(mesh);
    mesh.boundingSphere = new T.Sphere(new T.Vector3(station.x, 0.9, station.z), 1.8);
    if (pelt) pelt.boundingSphere = mesh.boundingSphere;
    return {
      ...{ ...man, guest, gear: machines.get(guest), out: held(), head: new T.Vector3(), seen: 0 },
      body: { bones: mesh.skeleton.bones, profile, grip: surface.grip } satisfies Body,
      fatigue: player ? tiredness(player) : 0,
      sad: player ? T.MathUtils.clamp((-player.mood - 14) / 60, 0, 0.7) : 0,
      mate: undefined as { body: Body; out: Held } | undefined,
    };
  });
  for (const one of all) {
    const { move, x, z } = one.guest.station,
      helps = move === "spot" ? "bench" : move === "treat" ? "table" : undefined;
    if (helps) one.mate = all.filter((o) => o.guest.station.move === helps).find((o) => Math.hypot(o.guest.station.x - x, o.guest.station.z - z) < 1.6);
  }
  // Whoever helps comes after the one he helps.
  const order = [...all].sort((a, b) => Number(!!a.mate) - Number(!!b.mate));
  scrap.push(() => {
    for (const { mesh, surface, pelt } of all) {
      mesh.skeleton.dispose();
      surface.dispose();
      (pelt?.material as T.Material | undefined)?.dispose();
    }
  });

  let time = 60,
    chosen: number | undefined;
  const camera = new T.PerspectiveCamera(45, 1, 0.09, 60);
  function pose(dt: number) {
    for (const one of order) {
      const { guest, out, mate, surface, profile, fatigue, sad } = one,
        { bones } = one.body,
        { effort, push } = moves[guest.station.move](one.body, { s: guest.station, time, out, mate });
      // Whoever you talk to looks at you.
      const wish = guest.id === chosen ? 1 : 0;
      one.seen = dt < 0 ? wish : T.MathUtils.lerp(one.seen, wish, 1 - Math.exp(-dt * 5));
      gaze(bones, camera.position, one.seen * (1 - 0.6 * push));
      surface.animate(time, profile.offset, effort, fatigue * 0.7, 0.55 * push + 0.2 * effort, 0, Math.max(sad * (1 - one.seen), 0.45 * push), 0, 0);
      one.gear?.(out, one.body);
      one.head.set(0, 0.1, 0.02).applyMatrix4(bones[2].matrixWorld);
    }
  }
  pose(-1);

  // ---------------------------------------------------------- the room
  const surfaces = palette(budget, () => {});
  scrap.push(surfaces.dispose);
  const room = await gymRoom(renderer, plan, { ...setup.look, club }, surfaces, budget, people, metal, () => !disposed);
  function empty() {
    release(room.scene);
    room.dispose();
  }
  if (disposed) {
    empty();
    return;
  }
  scrap.push(empty);
  const { scene } = room;
  const lies = guests.filter((g) => g.station.move === "table").map(({ station: { x, z } }): [number, number, number, number] => [x, z + 0.12, 0.5, 1.3]);
  if (lies.length) scene.add(contact(lies, gear.table + 0.03));
  const shade = contactShadows(
    scene,
    all.map((m) => m.mesh),
    [],
    [],
    { sun: 0, lamps: 0, direction: new T.Vector3(0, 1, 0), places: [] } as unknown as Parameters<typeof contactShadows>[4],
    true,
  );
  const lens = broadcastLens(renderer, camera, q, undefined, { bloom: budget.bloom, reach: [0.4, 1.4, 0.02, 64], frames: budget.settle });
  scrap.push(lens.dispose);
  lens.grade(room.grade, 0.035);

  // ---------------------------------------------------------- the view
  let width = 1,
    height = 1,
    cut = true,
    playing = true,
    { sight } = setup;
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
  /** How far you have turned your head and leant in, with the mouse. */
  const turn = { yaw: 0, pitch: 0, zoom: 1 };
  const eye = { at: new T.Vector3(), to: new T.Vector3(), fov: 45 },
    wish = { at: new T.Vector3(), to: new T.Vector3(), fov: 45 };
  function look(dt: number) {
    const one = all.find((o) => o.guest.id === chosen);
    if (one) {
      const { x, z } = viewOf(plan, guests, one.guest),
        hips = one.body.bones[0].position;
      wish.at.set(x, 1.45, z);
      // Steady, although the head goes up and down.
      wish.to.set((one.guest.station.x + hips.x) / 2, one.guest.station.move === "bench" || one.guest.station.move === "stretch" ? 0.6 : 1.05, (one.guest.station.z + hips.z) / 2);
      wish.fov = 46;
    } else {
      wish.at.set(...sight.at);
      wish.to.set(...sight.to);
      wish.fov = T.MathUtils.clamp(T.MathUtils.radToDeg(2 * Math.atan(Math.tan(0.7) / camera.aspect)), 38, 64);
    }
    const way = at.subVectors(wish.to, wish.at),
      far = way.length(),
      yaw = Math.atan2(way.x, way.z) + turn.yaw,
      pitch = T.MathUtils.clamp(Math.asin(way.y / far) + turn.pitch, -1, 0.7);
    wish.to.set(Math.sin(yaw) * Math.cos(pitch), Math.sin(pitch), Math.cos(yaw) * Math.cos(pitch)).multiplyScalar(far).add(wish.at);
    wish.fov *= turn.zoom;
    const k = cut ? 1 : 1 - Math.exp(-dt * 3.4);
    eye.at.lerp(wish.at, k);
    eye.to.lerp(wish.to, k);
    eye.fov = T.MathUtils.lerp(eye.fov, wish.fov, k);
    camera.fov = eye.fov;
    camera.updateProjectionMatrix();
    camera.position.copy(eye.at);
    camera.lookAt(eye.to);
    camera.updateMatrixWorld();
  }
  function where(id: number): [number, number] | null {
    const one = all.find((o) => o.guest.id === id);
    if (!one) return null;
    to.copy(one.head).y += 0.2;
    to.project(camera);
    if (to.z > 1 || Math.abs(to.x) > 1 || Math.abs(to.y) > 1) return null;
    return [(to.x * 0.5 + 0.5) * width, (0.5 - to.y * 0.5) * height];
  }

  let last = 0,
    clock = 0;
  function draw(dt: number) {
    renderer.info.reset();
    if (playing) time += dt;
    look(dt);
    pose(cut ? -1 : dt);
    room.tide(time);
    const tall = height * renderer.getPixelRatio() * 0.91 * camera.projectionMatrix.elements[5];
    for (const one of all) one.detail(tall / Math.max(0.7, camera.position.distanceTo(one.head)));
    shade();
    lens.render(scene, "broadcast", 20, cut ? -1 : dt, undefined, 0);
    cut = false;
    events.drawn(where);
  }
  function loop(now: number) {
    frame = requestAnimationFrame(loop);
    const gap = now - last,
      due = 1000 / (playing || drag ? PACE : STILL);
    // A frame of the screen can come a little early.
    if (gap < due - 5) return;
    last = now;
    try {
      // The pictures are late when they come later than asked for. So a slow pace is no sign of a slow PC.
      clock += Math.max(1, gap - due + 1000 / 60);
      governor.observe(clock, gap < 1000);
      resolution();
      draw(T.MathUtils.clamp(gap / 1000, 0.001, 0.1));
    } catch (e) {
      fail(e);
    }
  }

  // ---------------------------------------------------------- the mouse
  const ray = new T.Raycaster(),
    pointer = new T.Vector2(),
    near = new T.Vector3();
  /** The player under the pointer. The staff only work here. */
  function under(e: PointerEvent): number | undefined {
    const box = canvas.getBoundingClientRect();
    pointer.set(((e.clientX - box.left) / box.width) * 2 - 1, 1 - ((e.clientY - box.top) / box.height) * 2);
    ray.setFromCamera(pointer, camera);
    let best: number | undefined,
      least = Infinity;
    for (const { guest, body, head } of all) {
      if (!guest.player) continue;
      // From the head to the knees
      to.setFromMatrixPosition(body.bones[4].matrixWorld).add(at.setFromMatrixPosition(body.bones[10].matrixWorld)).multiplyScalar(0.5);
      const off = Math.sqrt(ray.ray.distanceSqToSegment(head, to, near)),
        far = near.distanceTo(ray.ray.origin);
      if (off < 0.28 && far < least) [best, least] = [guest.id, far];
    }
    return best;
  }
  let drag: { x: number; y: number; yaw: number; pitch: number; moved: boolean } | undefined,
    over: number | undefined;
  function hover(id: number | undefined) {
    if (over === id) return;
    over = id;
    canvas.style.cursor = id === undefined ? "grab" : "pointer";
    events.hover(id);
  }
  const on = <K extends keyof HTMLElementEventMap>(kind: K, act: (e: HTMLElementEventMap[K]) => void) =>
    canvas.addEventListener(kind, act, { signal: own.signal, passive: false });
  on("pointerdown", (e) => {
    if (e.button) return;
    drag = { x: e.clientX, y: e.clientY, yaw: turn.yaw, pitch: turn.pitch, moved: false };
    canvas.setPointerCapture(e.pointerId);
  });
  on("pointermove", (e) => {
    if (!drag) return hover(under(e));
    const [dx, dy] = [e.clientX - drag.x, e.clientY - drag.y];
    if (!drag.moved && Math.hypot(dx, dy) < 5) return;
    drag.moved = true;
    canvas.style.cursor = "grabbing";
    // The room follows the hand.
    const per = T.MathUtils.degToRad(camera.fov) / height;
    turn.yaw = drag.yaw + dx * per * 1.15;
    turn.pitch = T.MathUtils.clamp(drag.pitch + dy * per, -0.7, 0.7);
  });
  on("pointerup", (e) => {
    const was = drag;
    drag = undefined;
    canvas.style.cursor = over === undefined ? "grab" : "pointer";
    if (was && !was.moved) events.pick(under(e));
  });
  on("pointercancel", () => (drag = undefined));
  on("pointerleave", () => hover(undefined));
  on("wheel", (e) => {
    e.preventDefault();
    turn.zoom = T.MathUtils.clamp(turn.zoom * Math.exp(e.deltaY * 0.0011), 0.45, 1.2);
  });

  const observer = new ResizeObserver(resize);
  observer.observe(canvas.parentElement ?? canvas);
  scrap.push(() => observer.disconnect());
  resize();
  resolution();
  try {
    draw(0);
  } catch (e) {
    fail(e);
    return;
  }
  frame = requestAnimationFrame(loop);

  const ahead = () => void Object.assign(turn, { yaw: 0, pitch: 0, zoom: 1 });
  return {
    choose(id: number | undefined) {
      if (chosen === id) return;
      chosen = id;
      ahead();
    },
    /** Look from there, straight ahead. */
    see(next: Sight) {
      sight = next;
      ahead();
    },
    play(on: boolean) {
      playing = on;
    },
    stats: () => ({ calls: renderer.info.render.calls, triangles: renderer.info.render.triangles, scale: governor.scale }),
    /** For pictures: everything as it is at that second. */
    still(seconds: number) {
      time = seconds;
      playing = false;
      cut = true;
      draw(0);
    },
    dispose,
  };
}
export type GymStage = NonNullable<Awaited<ReturnType<typeof mountGym>>>;
