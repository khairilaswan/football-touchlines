import * as T from "three";
import type { MatchLook, Reporter } from "../../types";
import { budgets } from "../../facilities/estate/budget";
import { palette } from "../../facilities/estate/materials";
import { freeAthlete } from "../../screens/career/live/three/athleteModel";
import { contactShadows } from "../../screens/career/live/three/contactShadows";
import { broadcastLens } from "../../screens/career/live/three/lens";
import { pixelRatio, presets, ResolutionGovernor, type Quality } from "../../screens/career/live/three/quality";
import { badges, ground, type Club } from "./board";
import { Guest, type Chair, type Job, type Reaction, type Scene } from "./guest";
import { dress, type Dressed, type Person } from "./person";
import { attendance, fondness, GUEST, MANAGER, officer, officerAt, STAGE, televisions, tension, type Cue, type Seat, type Voice } from "./plan";
import { article, flashAt, handheld, laptop, pad, pen, phone, solid, stills } from "./props";
import { pressRoom } from "./stage";
import { loadWardrobe } from "./wardrobe";

// A press conference, seen from the manager's own chair or from the seats of
// the press. The AI that writes the questions uses the same graphics card, so
// this draws no more often than it must.

/** Frames a second, and while the AI writes. */
const PACE = 30,
  THINKING = 22;
/** Strangers that each quality has the time for. */
const MOST: Record<Quality, number> = { low: 5, medium: 9, high: 14, ultra: 14 };
/** Where the camera stands that looks at the top table. */
const PRESS = new T.Vector3(0.36, 1.72, -2.05);
/** Seconds between two flashes at least. Faster ones are not safe for everybody's eyes. */
const DARK = 0.45;

export interface PressSetup {
  club: Club;
  /** 1 to 100 */
  reputation: number;
  reporters: Pick<Reporter, "id" | "name" | "medium" | "outlet">[];
  /** How the game draws a reporter elsewhere. */
  face(id: number): Partial<MatchLook>;
  manager: { name: string; sex: Person["sex"]; look: Partial<MatchLook>; glasses: boolean };
  /** Somebody from the club beside the manager. */
  guest?: { name: string; role: string; seed: number; sex: Person["sex"]; look: Partial<MatchLook> };
  /** Chooses the strangers, and stays the same for a conference. */
  seed: number;
  /** The club's own number, for its press officer. */
  house: number;
  occasion: string;
  seat: Seat;
  quality: Quality;
  /** Without the movement and the flashes that nobody needs. */
  still: boolean;
}
export interface PressEvents {
  /** A click on a reporter of the game. */
  pick(reporter: number): void;
  hover(reporter: number | null): void;
  /** After each picture. `where` gives the place above a head, in pixels, or null when it is out of sight. */
  drawn(where: (who: Voice) => [x: number, y: number] | null): void;
  /** This PC does not keep up, even with fewer pixels. */
  slow(): void;
  /** The picture is gone and does not come back. */
  lost(): void;
}
/** What the game knows about the room. */
export interface Mood {
  heat: number;
  warmth: number[];
  /** Who has the floor. */
  asking: number | null;
  /** Whose hand is up. */
  hands: number[];
}

export const loadPress = loadWardrobe;
export type Loaded = Awaited<ReturnType<typeof loadPress>>;
export function forget(wardrobe: Loaded) {
  Object.values(wardrobe.people).forEach(freeAthlete);
  wardrobe.dispose();
}

interface Present {
  guest: Guest;
  body: Dressed;
  reporter?: number;
  /** In the hand until the microphone comes. */
  tool?: T.Object3D;
  mic?: T.Object3D;
  flash?: T.Sprite;
}

export async function mountPress(canvas: HTMLCanvasElement, setup: PressSetup, wardrobe: Loaded, events: PressEvents, signal: AbortSignal) {
  const { quality, still, club } = setup;
  const q = presets[quality],
    budget = budgets[quality],
    // The light of the room falls only on the materials from Medium on.
    skin = q.detail ? q : presets.medium;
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
    console.warn("The press room closes", why);
    dispose();
    events.lost();
  }
  signal.addEventListener("abort", dispose, { once: true });
  const own = new AbortController();
  scrap.push(() => own.abort());
  scrap.push(() => forget(wardrobe));
  canvas.addEventListener("webglcontextlost", (e) => (e.preventDefault(), fail("context lost")), { signal: own.signal });

  // ---------------------------------------------------------- people
  const group = new T.Group(),
    things = solid(),
    spare: { dispose(): void }[] = [things];
  scrap.push(() => spare.forEach((thing) => thing.dispose()));
  const made = new Map<string, T.BufferGeometry>();
  /** Everybody with the same thing holds the same shape. */
  const shape = (name: string, make: () => T.BufferGeometry) => {
    let g = made.get(name);
    if (!g) made.set(name, (g = make()));
    return new T.Mesh(g, things);
  };
  const shells = ["#b9bcc0", "#2a2c30", "#9a9ea3"].map((colour) => laptop(colour)),
    pages = ["#35506e", "#6e3a35", "#3b4a3d"].map((tint, i) => new T.MeshBasicMaterial({ map: article(i + 3, tint), color: 0xa9adb0 }));
  const glare = new T.SpriteMaterial({ map: star(), blending: T.AdditiveBlending, depthWrite: false, transparent: true });

  function seat(chair: Chair, job: Job, person: Person, luck: number, reporter?: number, aisle = true): Present {
    const body = dress(wardrobe, q, skin, person),
      guest = new Guest(chair, job, body, luck, undefined, aisle);
    group.add(body.mesh);
    const main = guest.main === 0 ? -1 : 1,
      wrist = body.bones[guest.main === 0 ? 8 : 14];
    const present: Present = { guest, body, reporter };
    // Once, so that everybody has a lap and a head.
    guest.step(0, { time: 0, manager: new T.Vector3(MANAGER.x, 1.4, MANAGER.z), heat: 0 }, true);
    if (job === "laptop") {
      const k = Math.floor(luck * 97) % shells.length,
        at = guest.place(guest.lap.clone()),
        whole = new T.Group();
      whole.add(new T.Mesh(shells[k].solid, things), new T.Mesh(shells[k].screen, pages[Math.floor(luck * 31) % pages.length]));
      whole.position.copy(at);
      whole.rotation.y = chair.yaw;
      group.add(whole);
    } else if (job === "notes") {
      const at = guest.place(guest.lap.clone().add(new T.Vector3(0.02, 0.004, 0.02)));
      const book = shape("pad" + (Math.floor(luck * 57) % 3), () => pad(["#23272c", "#7b2f2c", "#2e4a63"][Math.floor(luck * 57) % 3]));
      book.position.copy(at);
      book.rotation.set(-0.06, chair.yaw + 0.12, 0, "YXZ");
      group.add(book);
      present.tool = shape("pen" + main, () => pen(main, "#1d2c4d"));
    } else if (job === "phone") present.tool = shape("phone" + main, () => phone(main));
    else if (job === "camera") {
      body.bones[2].add(shape(luck < 0.5 ? "white" : "black", () => stills(luck < 0.5)));
      present.flash = new T.Sprite(glare);
      present.flash.position.copy(flashAt);
      present.flash.scale.setScalar(0.5);
      present.flash.visible = false;
      body.bones[2].add(present.flash);
    }
    if (present.tool) wrist.add(present.tool);
    if (reporter !== undefined) {
      present.mic = shape("mic" + main, () => handheld(main));
      present.mic.visible = false;
      wrist.add(present.mic);
    }
    return present;
  }
  const press = attendance(setup.reporters, setup.face, { reputation: setup.reputation, seed: setup.seed, most: MOST[quality] }).map((a, i, all) =>
    seat(
      a.chair,
      a.job,
      a.person,
      (Math.abs(Math.sin(i * 12.9898 + (setup.seed % 977))) * 43758.5453) % 1,
      a.reporter,
      !all.some(({ chair: o }) => Math.abs(o.z - a.chair.z) < 0.3 && o.x > a.chair.x && o.x < a.chair.x + 1),
    ),
  );
  const colour = ground(club),
    chest = badges(club, colour);
  spare.push(chest, glare, ...pages);
  /** What the club gives to those at the table. */
  const tracksuit: Omit<Person, "seed" | "sex" | "look"> = {
    top: { kind: "zip", weave: "jersey", colour, second: club.secondary, badges: chest },
    trousers: { weave: "chino", colour: "#1f2328" },
    shoes: ["#1d1f22", "#1d1f22", "#e8e8e3"],
    socks: "#1a1c1f",
  };
  const { sex, look: face, glasses } = setup.manager;
  const boss = seat(MANAGER, "table", { ...tracksuit, seed: setup.house + 7, sex, look: face, glasses: glasses ? "#1b1c1f" : undefined }, 0.37);
  const mate = setup.guest && seat(GUEST, "table", { ...tracksuit, seed: setup.guest.seed, sex: setup.guest.sex, look: setup.guest.look }, 0.83);
  const aide = seat(officerAt(!!mate), "papers", officer(setup.house), 0.71);
  const everybody = [...press, boss, ...(mate ? [mate] : []), aide],
    byId = new Map(press.flatMap((p) => (p.reporter === undefined ? [] : [[p.reporter, p] as const])));
  scrap.push(() => {
    everybody.forEach(({ body }) => body.dispose());
    shells.forEach((g) => (g.solid.dispose(), g.screen.dispose()));
    made.forEach((g) => g.dispose());
  });

  // ---------------------------------------------------------- the room
  const surfaces = palette(budget, () => {});
  scrap.push(surfaces.dispose);
  const room = await pressRoom(
    renderer,
    {
      club,
      reputation: setup.reputation,
      manager: setup.manager.name,
      guest: setup.guest,
      occasion: setup.occasion,
      televisions: televisions(setup.reputation),
      outlets: setup.reporters.map(({ outlet, medium }) => ({ name: outlet, medium })),
    },
    surfaces,
    budget,
    group,
    things,
    () => !disposed,
  );
  if (disposed) {
    room.dispose();
    release(room.scene);
    return;
  }
  scrap.push(() => {
    group.removeFromParent();
    release(room.scene);
    room.dispose();
  });
  const { scene } = room;
  const shadows = contactShadows(
    scene,
    press.map((m) => m.body.mesh),
    [],
    [],
    { sun: 0, lamps: 0, direction: new T.Vector3(0, 1, 0), places: [] } as unknown as Parameters<typeof contactShadows>[4],
    true,
  );
  const camera = new T.PerspectiveCamera(46, 1, 0.07, 40);
  const lens = broadcastLens(renderer, camera, q, undefined, { bloom: budget.bloom, reach: [0.4, 1.4, 0.02, 64], frames: budget.settle });
  scrap.push(lens.dispose);
  const { grade, glow } = room.look();
  lens.grade(grade, glow);

  // ---------------------------------------------------------- the view
  let width = 1,
    height = 1;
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
  let seated: Seat = setup.seat,
    cut = true,
    pace = PACE,
    /** Seconds since the manager got up, once he has. */
    gone = -1,
    speaker: Voice | null = null,
    until = 0;
  let mood: Mood = { heat: 0, warmth: [], asking: null, hands: [] };
  const turned = { yaw: 0, pitch: 0, zoom: 1 };
  const eyes = new T.Vector3(MANAGER.x, STAGE.height + 1.2, MANAGER.z - 0.13);
  const eye = { at: eyes.clone(), to: new T.Vector3(0, 1, 0), fov: 46 },
    wish = { at: eyes.clone(), to: new T.Vector3(0, 1, 0), fov: 46 };
  const way = new T.Vector3(),
    spot = new T.Vector3();
  const wide = (half: number, from: number, to: number) => T.MathUtils.clamp(T.MathUtils.radToDeg(2 * Math.atan(Math.tan(half) / camera.aspect)), from, to);
  const floorHolder = () => (mood.asking === null ? undefined : byId.get(mood.asking));
  /** Where the eyes go: to the whole room, and nearer to whoever has the word. */
  function aim() {
    if (gone >= 0) {
      // Up from the chair, along the stage and out to the left.
      const up = T.MathUtils.smoothstep(gone, 0, 0.9),
        walk = T.MathUtils.smoothstep(gone, 0.7, 3.2);
      wish.at.set(T.MathUtils.lerp(eyes.x, -3.1, walk), eyes.y + 0.42 * up + 0.014 * Math.sin(gone * 9.4) * walk, T.MathUtils.lerp(eyes.z, 4.4, up) - 0.9 * walk);
      wish.to.set(T.MathUtils.lerp(0, -1.7, walk), 1.05, T.MathUtils.lerp(0, -0.4, walk));
      wish.fov = wide(0.72, 40, 62);
      return;
    }
    if (seated === "mine") {
      wish.at.copy(eyes);
      // A tall picture shows more of the floor, and not of the ceiling.
      const tall = Math.max(0, 1.75 - camera.aspect);
      wish.to.set(-0.12, 0.98 - 0.75 * tall, 0.1);
      wish.fov = wide(0.66 - 0.1 * Math.min(1, tall), 36, 58);
      const one = floorHolder();
      if (speaker === "guest" && mate) {
        // A look to the side, with the room still in the picture
        way.copy(mate.guest.head).sub(eyes);
        const yaw = Math.atan2(way.x, -way.z) - 0.3;
        wish.to.set(eyes.x + 2 * Math.sin(yaw), eyes.y - 0.2, eyes.z - 2 * Math.cos(yaw));
      } else if (one) {
        wish.to.lerp(spot.copy(one.guest.head).setY(one.guest.head.y - 0.12 - 0.3 * tall), 0.42);
        wish.fov *= 0.86;
      }
    } else {
      // Over the shoulders of the last rows
      wish.at.copy(PRESS);
      wish.to.set(mate ? 0.3 : -0.02, 1.2, MANAGER.z);
      wish.fov = mate ? wide(0.36, 24, 40) : wide(0.3, 20, 34);
      if (speaker === "manager") {
        wish.to.set(MANAGER.x + 0.2, 1.22, MANAGER.z);
        wish.fov *= mate ? 0.62 : 0.72;
      } else if (speaker === "guest") {
        wish.to.set(GUEST.x, 1.22, GUEST.z);
        wish.fov *= 0.62;
      }
    }
    if (turned.yaw || turned.pitch) {
      way.subVectors(wish.to, wish.at);
      const far = way.length(),
        yaw = Math.atan2(way.x, way.z) + turned.yaw,
        pitch = T.MathUtils.clamp(Math.asin(way.y / far) + turned.pitch, -0.9, 0.7);
      wish.to.set(Math.sin(yaw) * Math.cos(pitch), Math.sin(pitch), Math.cos(yaw) * Math.cos(pitch)).multiplyScalar(far).add(wish.at);
    }
    wish.fov *= turned.zoom;
  }
  function look(dt: number) {
    aim();
    const k = cut || still ? 1 : 1 - Math.exp(-dt * (gone >= 0 ? 9 : 2.6));
    eye.at.lerp(wish.at, k);
    eye.to.lerp(wish.to, k);
    eye.fov = T.MathUtils.lerp(eye.fov, wish.fov, k);
    camera.fov = eye.fov;
    camera.updateProjectionMatrix();
    camera.position.copy(eye.at);
    camera.lookAt(eye.to);
    camera.updateMatrixWorld();
  }
  const present = (who: Voice) => (who === "manager" ? boss : who === "guest" ? mate : byId.get(who));
  function where(who: Voice): [number, number] | null {
    const one = present(who);
    if (!one || gone >= 0) return null;
    spot.copy(one.guest.head).y += 0.2;
    spot.project(camera);
    if (spot.z > 1 || Math.abs(spot.x) > 1 || spot.y < -1 || spot.y > 1.4) return null;
    return [(spot.x * 0.5 + 0.5) * width, (0.5 - spot.y * 0.5) * height];
  }

  // ---------------------------------------------------------- what happens
  let time = 0,
    last = 0,
    clock = 0,
    told = false,
    nextFlash = 3,
    lit: { by: Present; from: number } | null = null,
    pulse = 0;
  const lenses = press.filter((p) => p.flash);
  const shared: Scene = { time: 0, manager: new T.Vector3(), heat: 0 },
    stageView: Scene = { time: 0, manager: new T.Vector3(0, 1.1, 0), heat: 0 };
  function shoot(by: Present) {
    if (still || lit || !by.flash) return;
    by.guest.react("flash", time);
    lit = { by, from: time };
  }
  /** Photographers work on their own, and more so when the room is hot or the manager speaks. */
  function photographers() {
    if (lit) {
      const t = time - lit.from,
        on = t < 0.1;
      lit.by.flash!.visible = on;
      pulse = on ? 1 : Math.exp(-(t - 0.1) * 16);
      if (t > DARK) lit = null;
    } else if (lenses.length && time > nextFlash) {
      shoot(lenses[Math.floor(time * 7.3) % lenses.length]);
      const busy = tension(mood.heat) + (speaker === "manager" || speaker === "guest" ? 0.35 : 0) + (gone >= 0 ? 1 : 0);
      nextFlash = time + DARK + (9 + 7 * Math.abs(Math.sin(time * 5.1))) * Math.exp(-2.1 * busy);
    }
    lens.grade(pulse > 0.01 ? { ...grade, exposure: grade.exposure * (1 + 0.16 * pulse) } : grade, glow);
  }
  function step(dt: number) {
    time += dt;
    if (gone >= 0) gone += dt;
    if (speaker !== null && time > until) speaker = null;
    const heat = gone >= 0 ? 1 : tension(mood.heat),
      asker = floorHolder(),
      word = typeof speaker === "number" ? byId.get(speaker) : undefined;
    shared.time = stageView.time = time;
    shared.heat = heat;
    shared.asker = word?.guest.head;
    // The press looks at whoever speaks at the table.
    shared.manager.copy(speaker === "guest" && mate ? mate.guest.head : seated === "mine" || gone >= 0 ? eye.at : boss.guest.head);
    // Those at the table look at whoever has the floor, or over the heads from one side to the other.
    if (asker) stageView.manager.copy(asker.guest.head);
    else stageView.manager.set(1.6 * Math.sin(time * 0.21), 1.15, 0.2);
    for (const p of press) {
      const { guest, reporter } = p;
      if (reporter !== undefined) guest.warmth = fondness(mood.warmth[reporter] ?? 0);
      guest.asking = gone < 0 && reporter !== undefined && reporter === mood.asking;
      // Nobody puts a hand right in front of the camera.
      const close = seated === "press" && gone < 0 && guest.chair.z < 0 && Math.abs(guest.chair.x - PRESS.x) < 0.9;
      guest.eager = !close && !p.flash && (gone >= 0 ? guest.own < 0.75 : reporter !== undefined && mood.hands.includes(reporter));
      guest.step(dt, shared, still);
      const up = guest.mic > 0.4;
      if (p.mic) p.mic.visible = up;
      if (p.tool) p.tool.visible = !up;
    }
    // At the table they look at each other while one of them talks.
    const talker = speaker === "manager" ? boss : speaker === "guest" ? mate : undefined;
    for (const p of [boss, mate, aide]) p?.guest.step(dt, talker && p !== talker ? { ...stageView, manager: talker.guest.head } : stageView, still);
    photographers();
  }
  function draw(dt: number) {
    renderer.info.reset();
    look(dt);
    step(dt);
    boss.body.mesh.visible = seated === "press" && gone < 0;
    const tall = height * renderer.getPixelRatio() * 0.91 * camera.projectionMatrix.elements[5];
    for (const { guest, body } of everybody) body.detail(tall / Math.max(0.7, camera.position.distanceTo(guest.head)));
    shadows();
    lens.render(scene, "broadcast", 20, cut ? -1 : dt, undefined, 0);
    cut = false;
    events.drawn(where);
  }
  function loop(now: number) {
    frame = requestAnimationFrame(loop);
    const gap = now - last,
      due = 1000 / (still ? 12 : pace);
    // A frame of the screen can come a little early.
    if (gap < due - 5) return;
    last = now;
    try {
      // The pictures are late when they come later than asked for. So a slow pace is no sign of a slow PC.
      clock += Math.max(1, gap - due + 1000 / 60);
      governor.observe(clock, gap < 1000);
      if (governor.overloaded && !told) {
        told = true;
        events.slow();
      }
      resolution();
      draw(T.MathUtils.clamp(gap / 1000, 0.001, 0.1));
    } catch (e) {
      fail(e);
    }
  }

  // ---------------------------------------------------------- the mouse
  const ray = new T.Raycaster(),
    pointer = new T.Vector2(),
    near = new T.Vector3(),
    from = new T.Vector3();
  function under(e: PointerEvent): number | null {
    if (gone >= 0) return null;
    const box = canvas.getBoundingClientRect();
    pointer.set(((e.clientX - box.left) / box.width) * 2 - 1, 1 - ((e.clientY - box.top) / box.height) * 2);
    ray.setFromCamera(pointer, camera);
    let best: number | null = null,
      least = Infinity;
    for (const [id, { guest }] of byId) {
      from.set(guest.chair.x, 0.5, guest.chair.z);
      const d = Math.sqrt(ray.ray.distanceSqToSegment(from, spot.copy(guest.head).setY(guest.head.y + 0.1), near)),
        far = near.distanceTo(ray.ray.origin);
      if (d < 0.28 && far < least) {
        least = far;
        best = id;
      }
    }
    return best;
  }
  let drag: { x: number; y: number; yaw: number; pitch: number; moved: boolean } | null = null,
    over: number | null = null;
  function hover(id: number | null) {
    if (over === id) return;
    over = id;
    canvas.style.cursor = id === null ? "grab" : "pointer";
    events.hover(id);
  }
  const on = <K extends keyof HTMLElementEventMap>(kind: K, act: (e: HTMLElementEventMap[K]) => void) => canvas.addEventListener(kind, act, { signal: own.signal, passive: false });
  on("pointerdown", (e) => {
    if (e.button) return;
    drag = { x: e.clientX, y: e.clientY, yaw: turned.yaw, pitch: turned.pitch, moved: false };
    canvas.setPointerCapture(e.pointerId);
  });
  on("pointermove", (e) => {
    if (!drag) return hover(under(e));
    const [dx, dy] = [e.clientX - drag.x, e.clientY - drag.y];
    if (!drag.moved && Math.hypot(dx, dy) < 5) return;
    drag.moved = true;
    canvas.style.cursor = "grabbing";
    // The room follows the hand.
    const turn = T.MathUtils.degToRad(camera.fov) / height;
    const limit = seated === "mine" ? 1.25 : 0.45;
    turned.yaw = T.MathUtils.clamp(drag.yaw + dx * turn * 1.15, -limit, limit);
    turned.pitch = T.MathUtils.clamp(drag.pitch + dy * turn, -0.35, 0.3);
  });
  on("pointerup", (e) => {
    const was = drag;
    drag = null;
    canvas.style.cursor = over === null ? "grab" : "pointer";
    const id = was && !was.moved ? under(e) : null;
    if (id !== null) events.pick(id);
  });
  on("pointercancel", () => (drag = null));
  on("pointerleave", () => hover(null));
  on("wheel", (e) => {
    e.preventDefault();
    turned.zoom = T.MathUtils.clamp(turned.zoom * Math.exp(e.deltaY * 0.0011), 0.45, 1.15);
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

  return {
    feel(next: Mood) {
      mood = next;
    },
    /** The room takes an answer. Each cue reaches its share of the people, one after the other. */
    react(cues: Cue[], after = 0) {
      for (const { kind, share, strength } of cues) {
        if (kind === "flash") {
          nextFlash = Math.min(nextFlash, time + after + 0.15);
          continue;
        }
        press.forEach(({ guest }, i) => {
          const luck = (guest.own * 7.13 + i * 0.381 + time * 0.37) % 1;
          if (luck < share) guest.react(kind, time, after + luck * 0.9, strength * (0.75 + 0.5 * guest.own));
        });
        if (kind === "laugh") aide.guest.react(kind, time, after + 0.4, strength * 0.6);
      }
    },
    one(reporter: number, kind: Reaction, after = 0, strength = 1) {
      byId.get(reporter)?.guest.react(kind, time, after, strength);
    },
    /** Somebody says something of so many seconds. */
    speak(who: Voice, seconds: number) {
      const guest = present(who)?.guest;
      if (!guest) return;
      for (const p of everybody) p.guest.quiet(time);
      // The microphone has to get there first.
      const wait = typeof who === "number" && guest.mic < 0.5 ? 0.55 : 0;
      guest.speak(time, seconds, wait);
      speaker = who;
      until = time + wait + seconds;
    },
    hush() {
      for (const p of everybody) p.guest.quiet(time);
      speaker = null;
    },
    sit(next: Seat) {
      if (seated === next) return;
      seated = next;
      Object.assign(turned, { yaw: 0, pitch: 0, zoom: 1 });
      cut = true;
      hover(null);
    },
    /** The manager gets up and goes. Resolves when he is at the door, or at once when nobody would see it. */
    leave(): Promise<void> {
      if (disposed || gone >= 0) return Promise.resolve();
      if (seated !== "mine") this.sit("mine");
      hover(null);
      gone = 0;
      speaker = null;
      pace = PACE;
      for (const p of everybody) p.guest.quiet(time);
      for (const { guest } of press) {
        guest.react("jolt", time, 0.25 + 0.6 * guest.own);
        if (guest.own > 0.55) guest.react("shake", time, 1.2 + guest.own, 0.9);
        else if (guest.own > 0.3) guest.react("mutter", time, 1 + guest.own, 1);
      }
      nextFlash = time + 0.4;
      return new Promise((done) => setTimeout(done, still ? 700 : 3300));
    },
    /** The AI writes. It gets more of the graphics card. */
    thinking(on: boolean) {
      pace = on ? THINKING : PACE;
    },
    stats: () => ({ calls: renderer.info.render.calls, triangles: renderer.info.render.triangles, scale: governor.scale }),
    /** For pictures: go on by so many seconds at once. */
    skip(seconds: number) {
      for (let t = 0; t < seconds; t += 0.05) step(0.05);
      cut = true;
      draw(0.01);
    },
    dispose,
  };
}
export type PressRoomView = NonNullable<Awaited<ReturnType<typeof mountPress>>>;

/** The light of a flash, with its rays. */
function star() {
  const n = 128,
    canvas = document.createElement("canvas");
  canvas.width = canvas.height = n;
  const g = canvas.getContext("2d")!,
    glow = g.createRadialGradient(n / 2, n / 2, 0, n / 2, n / 2, n / 2);
  glow.addColorStop(0, "rgba(255,255,255,1)");
  glow.addColorStop(0.12, "rgba(246,250,255,.95)");
  glow.addColorStop(0.3, "rgba(214,230,255,.28)");
  glow.addColorStop(1, "rgba(200,220,255,0)");
  g.fillStyle = glow;
  g.fillRect(0, 0, n, n);
  return new T.CanvasTexture(canvas);
}

/** Frees what only this scene holds. */
function release(scene: T.Object3D) {
  const gpu = new Set<{ dispose(): void }>();
  scene.traverse((o) => {
    if (!(o instanceof T.Mesh)) return;
    if (o instanceof T.InstancedMesh) gpu.add(o);
    gpu.add(o.geometry);
    for (const material of [o.material].flat() as T.Material[]) {
      if (material.userData.shared) continue;
      for (const map of Object.values(material)) if (map instanceof T.Texture && !map.userData.shared) gpu.add(map);
      gpu.add(material);
    }
  });
  gpu.forEach((thing) => thing.dispose());
  scene.clear();
}
