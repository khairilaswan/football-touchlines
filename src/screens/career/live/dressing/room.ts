import * as T from "three";
import type { Id, LiveSnapshot, LiveStart, MatchPlayer, TalkPhase, TeamSheet } from "../../../../types";
import type { TeamEmotion } from "../../../../matchday";
import { attendant, business, sidelines } from "./equipment";
import { roomAudio } from "./roomAudio";
import { entrants, progress, roomStart, visit, walk, walkSeconds } from "./arrival";
import { passage } from "./passage";
import { atmosphere, Attention, cast } from "./roomLife";
import { budgets } from "../../../../facilities/estate/budget";
import { contact, dressingRoom, type Rooms, type Team } from "../../../../facilities/estate/dressingRoom";
import { seatHeight } from "../../../../facilities/estate/locker";
import { palette } from "../../../../facilities/estate/materials";
import { skeleton } from "../three/athlete";
import { freeAthlete, loadAthlete, type AthleteArt } from "../three/athleteModel";
import { athleteSurface, type Outfit } from "../three/athleteSurface";
import { shirtFronts } from "../three/brand";
import { loadBrands } from "../three/brandArt";
import { contactShadows } from "../three/contactShadows";
import { hairFur } from "../three/hairFur";
import { fitRig, identity } from "../three/identity";
import { kitChoice, wearFit } from "../three/kitChoices";
import { broadcastLens } from "../three/lens";
import { teamOutfits } from "../three/players";
import { pixelRatio, playerLevel, presets, ResolutionGovernor, type Budget, type Quality } from "../three/quality";
import type { Posture, Reaction } from "./mood";
import { plates, seating } from "./seats";
import { Sitter, type State } from "./sitting";

// The dressing room of a team talk: the matchday squad in kit on the benches
// of the estate's room, seen by the manager. The AI that writes the answers
// uses the same graphics card, so this draws no more often than it must.

/** Frames a second, and while the AI writes. */
const PACE = 30,
  THINKING = 22;
/** Where the manager stands, and the height of his eyes. */
const HOME = new T.Vector3(0, 1.66, 3.1);

export interface TalkSetup {
  start: LiveStart;
  side: number;
  room: Rooms;
  quality: Quality;
  phase: TalkPhase;
  emotion?: TeamEmotion;
  age: ReadonlyMap<Id, number>;
  snapshot: LiveSnapshot;
  /** How each man comes in from the pitch. */
  state(id: Id): State;
  /** Without the movement that nobody needs. */
  still: boolean;
}
export interface TalkEvents {
  walking?(active: boolean): void;
  /** A click on a player, or on nobody. */
  pick(id: Id | null): void;
  hover(id: Id | null): void;
  /** After each picture. `where` gives the place above a head, in pixels, or null when it is out of sight. */
  drawn(where: (id: Id) => [x: number, y: number] | null): void;
  /** This PC does not keep up, even with fewer pixels. */
  slow(): void;
  /** The picture is gone and does not come back. */
  lost(): void;
}

/** Everything that has to be loaded before anybody can sit down. */
export async function loadTeam({ start }: Pick<TalkSetup, "start">, signal: AbortSignal) {
  const [athlete, brands] = await Promise.all([loadAthlete(signal), loadBrands(start, signal).catch(() => undefined)]);
  return { athlete, brands };
}
/** For a team that nobody waits for any more. */
export const forget = ({ athlete }: { athlete: AthleteArt }) => freeAthlete(athlete);

/** Skins, hair and kit of one man in his seat. `sharp` draws his name and number finer, for a view from close by. */
export function dressed(art: AthleteArt, budget: Budget, body: Budget, person: MatchPlayer | { id: Id }, look: Parameters<typeof identity>[2], outfit: Outfit, captain: boolean, sharp = 1) {
  const player = "natural_position" in person ? person : undefined;
  const surface = athleteSurface(art, body, false, true, sharp),
    profile = identity(person.id, player, look, art.meta),
    cut = ({ tracksuit, details }: Outfit) => ({ ...kitChoice(person.id, player), collar: tracksuit ? undefined : details?.collar });
  let choice = cut(outfit),
    style = surface.dress(player, profile, outfit, undefined, choice);
  surface.captain(captain);
  const mesh = new T.SkinnedMesh(art.geometry(1, style, choice), surface.material),
    rig = skeleton(art.meta.config, art.meta.arms);
  mesh.add(rig.bones[0]);
  mesh.bind(rig);
  const sample = surface.bindBody(mesh);
  const fur = body.detail >= 2 ? hairFur(body) : undefined;
  let pelt: T.SkinnedMesh | undefined,
    grown = false;
  if (fur) {
    pelt = new T.SkinnedMesh(art.scalp(fur.layers(0)), fur.material);
    pelt.bind(rig, mesh.bindMatrix);
    pelt.morphTargetInfluences = mesh.morphTargetInfluences;
    mesh.add(pelt);
    grown = fur.dress(profile);
    pelt.visible = false;
  }
  fitRig(mesh, profile, outfit.keeper, true);
  wearFit(mesh, choice);
  let level = 1;
  function show() {
    const layers = grown ? fur!.layers(level) : 0;
    mesh.geometry = art.geometry(level, layers ? -1 : style, choice);
    if (!pelt) return;
    pelt.visible = layers > 0;
    if (layers) pelt.geometry = art.scalp(layers);
  }
  return {
    mesh,
    pelt,
    profile,
    surface,
    /** The same man in another kit. */
    wear(next: Outfit) {
      choice = cut(next);
      style = surface.dress(player, profile, next, undefined, choice);
      show();
    },
    /** `pixels` is how tall he would be if he stood up. */
    detail(pixels: number) {
      sample(pixels);
      const next = playerLevel(pixels, budget.detail, level);
      if (next === level) return;
      level = next;
      show();
    },
  };
}

export async function mountTalk(
  canvas: HTMLCanvasElement,
  setup: TalkSetup,
  { athlete, brands }: Awaited<ReturnType<typeof loadTeam>>,
  events: TalkEvents,
  signal: AbortSignal,
) {
  const { start, side, quality, still } = setup;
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
    console.warn("The dressing room closes", why);
    dispose();
    events.lost();
  }
  signal.addEventListener("abort", dispose, { once: true });
  const own = new AbortController();
  scrap.push(() => own.abort());
  canvas.addEventListener("webglcontextlost", (e) => (e.preventDefault(), fail("context lost")), { signal: own.signal });

  // The squad
  const sheet: TeamSheet = [start.home, start.away][side];
  const squad = new Map([...sheet.starters, ...sheet.bench].map((p) => [p.id, p]));
  const seats = seating(
    sheet.starters.map((p) => p.id),
    sheet.bench.map((p) => p.id),
  );
  const fronts = shirtFronts(brands, q.detail);
  scrap.push(fronts.dispose);
  const { outfield, keeper } = teamOutfits(start.home, start.away)[side];
  for (const outfit of [outfield, keeper]) outfit.front = fronts.of(side, outfit);
  const { snapshot, phase, emotion } = setup;
  const facts = start.visuals?.matchday;
  const mood = atmosphere({ phase, emotion, lead: snapshot.score[side] - snapshot.score[1 - side],
    derby: start.visuals?.derby, round: facts?.round, leg: facts?.leg });
  const parts = cast(seats.map((seat, i) => ({
    ...seat, starter: i < sheet.starters.length, captain: sheet.captain_id === seat.id,
    keeper: squad.get(seat.id)?.natural_position === "GK", age: setup.age.get(seat.id),
    player: snapshot.players.find((p) => p.id === seat.id),
  })), mood, start.fixture_id);
  const bare = { ...keeper, keeper: false };
  const people = new T.Group();
  const men = seats.map((seat) => {
    const part = parts.get(seat.id)!;
    const player = squad.get(seat.id)!,
      man = dressed(
        athlete,
        q,
        body,
        player,
        start.visuals?.looks[seat.id],
        player.natural_position === "GK" ? (part.activity === "gloves" ? keeper : bare) : outfield,
        sheet.captain_id === seat.id,
      );
    people.add(man.mesh);
    const state = setup.state(seat.id);
    const sitter = new Sitter(seat, man.mesh.skeleton.bones, man.profile, man.surface, state, part);
    man.mesh.boundingSphere = new T.Sphere(new T.Vector3(seat.x, 1, seat.z), part.standing ? 1.8 : 1.25);
    if (man.pelt) man.pelt.boundingSphere = man.mesh.boundingSphere;
    return { ...man, seat, sitter, played: state.played, props: new T.Group() };
  });
  const byId = new Map(men.map((m) => [m.seat.id, m]));
  const equipment = new T.Group();
  people.add(equipment);
  scrap.push(() => release(equipment));
  sidelines(equipment, mood, outfield.shirt);
  const jobs = men.map((man) => {
    const partner = man.sitter.part.partner;
    equipment.add(man.props);
    return business(man.props, man, partner === undefined ? undefined : byId.get(partner), outfield.shirt);
  });
  const patient = men.find((m) => ["massage", "ice"].includes(m.sitter.part.activity));
  const physio = patient ? start.visuals?.bench_staff?.[side].find((p) => p.station === "physio") : undefined;
  const staff = men.length && (patient || mood === "prepare") ? dressed(
    athlete, q, body, physio ?? { id: -101 - side }, physio?.look,
    { ...outfield, front: undefined, tracksuit: true, shirt: "#253446", shorts: "#171d29", socks: "#1a2130", pattern: "plain" },
    false,
  ) : undefined;
  if (staff) {
    people.add(staff.mesh);
    staff.mesh.frustumCulled = false;
    if (staff.pelt) staff.pelt.frustumCulled = false;
    jobs.push(attendant(equipment, staff, patient));
  }
  const castMembers = staff ? [...men, staff] : men;
  scrap.push(() => {
    for (const { mesh, surface, pelt } of castMembers) {
      mesh.skeleton.dispose();
      surface.dispose();
      (pelt?.material as T.Material | undefined)?.dispose();
    }
    freeAthlete(athlete);
  });

  // The room
  const surfaces = palette(budget, () => {});
  scrap.push(surfaces.dispose);
  const { level } = setup.room.lots.find((p) => p.row.kind === "locker_room")!.row,
    bench = seatHeight(level);
  const trip = visit(start, side, phase, snapshot.period);
  const returning = !still && trip.fresh() ? entrants(men, snapshot.players, new Set(
    men.filter((m) => m === patient || m.sitter.part.partner !== undefined).map((m) => m.seat.id),
  )) : [];
  const walks = returning.map((m, i) => walk(m, i, returning.length, mood, bench,
    (emotion?.lead ?? snapshot.score[side] - snapshot.score[1 - side]) < 0, (emotion?.anger ?? 0) > 0.55));
  let walking = walks.length > 0, elapsed = 0, settledAt = 0;
  const team: Team = {
    walkIn: walking,
    primary: outfield.shirt,
    secondary: outfield.trim,
    numbers: plates(seats, (id) => squad.get(id)?.number),
    taken: new Set(seats.map((s) => s.place)),
    people,
  };
  const camera = new T.PerspectiveCamera(40, 1, 0.09, 60);
  const attention = new Attention();
  const place: Parameters<Sitter["step"]>[1] = { time: 0, seat: bench, manager: HOME.clone(), attention };
  let voice = false, waiting = false;
  const listen = () => attention.update(place.time, voice || waiting || !!place.speaker);
  for (const man of men) {
    if (!man.sitter.part.standing) man.surface.sit(bench + 0.008);
    man.sitter.step(0, place, still);
  }
  for (const job of jobs) job(0);
  const room = await dressingRoom(renderer, setup.room, surfaces, budget, () => !disposed, team);
  if (disposed) {
    room.dispose();
    release(room.scene);
    return;
  }
  scrap.push(() => {
    people.removeFromParent();
    release(room.scene);
    room.dispose();
  });
  const { scene } = room;
  let doorway = walking ? passage(scene, team.primary, sheet.name, side === 0) : null;
  const inside = walking ? men.filter((man) => !returning.includes(man)) : men;
  function showRoom(on: boolean) {
    for (const man of inside) man.mesh.visible = on;
    if (staff) staff.mesh.visible = on;
    equipment.visible = on;
  }
  if (walking) showRoom(false);
  function enter() {
    if (!walking) return;
    settledAt = Math.min(roomStart, elapsed);
    walking = false;
    elapsed = walkSeconds;
    cut = true;
    events.walking?.(false);
  }
  const sound = roomAudio(mood, start.attendance ?? 0, men, own.signal);
  scene.add(
    contact(
      seats.filter((s) => !parts.get(s.id)!.standing).map(({ x, z, yaw }) => (Math.abs(Math.sin(yaw)) > 0.5 ? [x, z, 0.62, 0.52] : [x, z, 0.52, 0.62])),
      bench + 0.004,
    ),
  );
  const ground = contactShadows(
    scene,
    castMembers.map((m) => m.mesh),
    [],
    [],
    { sun: 0, lamps: 0, direction: new T.Vector3(0, 1, 0), places: [] } as unknown as Parameters<typeof contactShadows>[4],
    true,
  );
  const lens = broadcastLens(renderer, camera, q, undefined, {
    bloom: budget.bloom,
    // Folds of cloth and the men on the bench up close, the lockers from across the room.
    reach: [0.4, 1.4, 0.02, 64],
    frames: budget.settle,
  });
  scrap.push(lens.dispose);
  const { grade, glow } = room.look();
  lens.grade(grade, glow);

  // The view
  let width = 1,
    height = 1,
    /** Share of the picture that the words cover, from below. */
    covered = 0;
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
  let chosen: Id | null = null,
    speaker: Id | null = null,
    until = 0,
    pace = PACE,
    cut = true;
  /** How far the manager has turned his head and leant in, with the mouse. */
  const turned = { yaw: 0, pitch: 0, zoom: 1 };
  const eye = { at: HOME.clone(), to: new T.Vector3(0, 1, -4), fov: 40 },
    wish = { at: HOME.clone(), to: new T.Vector3(0, 1, -4), fov: 40 };
  const way = new T.Vector3(),
    spot = new T.Vector3();
  /** Where the manager looks: at the team, at the man who speaks, or into the eyes of the one he talks to. */
  function aim() {
    // The wall with the eleven fills the width, on a narrow screen as far as the height allows.
    const wide = T.MathUtils.radToDeg(2 * Math.atan(Math.tan(0.6) / camera.aspect));
    wish.fov = T.MathUtils.clamp(wide, 27, 54);
    wish.at.copy(HOME);
    wish.to.set(0, 1.11, -4);
    const one = chosen === null ? undefined : byId.get(chosen),
      talks = speaker === null ? undefined : byId.get(speaker);
    if (one) {
      const { head } = one.sitter,
        { yaw } = one.seat;
      // In front of him, on the side where the room is.
      way.set(HOME.x - head.x, 0, HOME.z - head.z).normalize().multiplyScalar(0.55);
      way.x += Math.sin(yaw);
      way.z += Math.cos(yaw);
      way.normalize().multiplyScalar(camera.aspect < 1.2 ? 2.2 : 1.85);
      wish.at.set(T.MathUtils.clamp(head.x + way.x, -4.2, 4.2), 1.5, T.MathUtils.clamp(head.z + way.z, -2.7, 3.2));
      wish.to.copy(head).y -= 0.17;
      wish.fov = 38;
    } else if (talks) {
      const { head } = talks.sitter;
      wish.to.copy(head).y -= 0.2;
      wish.at.lerp(spot.set(head.x, HOME.y, head.z), 0.3);
      wish.at.y = 1.58;
      wish.fov *= 0.72;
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
    const route = walking ? progress(elapsed) : null;
    if (route) {
      wish.at.set(route.x, route.y, route.z);
      wish.to.set(route.x, 1.32, route.z - 3.4).lerp(spot.set(0, 1.11, -4), route.through);
      wish.fov = T.MathUtils.lerp(56, wish.fov, route.settle);
    }
    const k = cut || still || walking ? 1 : 1 - Math.exp(-dt * 3.4);
    eye.at.lerp(wish.at, k);
    eye.to.lerp(wish.to, k);
    eye.fov = T.MathUtils.lerp(eye.fov, wish.fov, k);
    camera.fov = eye.fov;
    camera.updateProjectionMatrix();
    camera.position.copy(eye.at);
    camera.lookAt(eye.to);
    // Whatever matters goes to the middle of the part that no words cover.
    camera.rotateX(-Math.atan(Math.tan(T.MathUtils.degToRad(eye.fov / 2)) * covered * (route?.settle ?? 1)));
    camera.updateMatrixWorld();
  }
  function where(id: Id): [number, number] | null {
    if (walking) return null;
    const man = byId.get(id);
    if (!man) return null;
    spot.copy(man.sitter.head).y += 0.2;
    spot.project(camera);
    // The name may be above the picture while the head is still in it.
    if (spot.z > 1 || Math.abs(spot.x) > 1 || spot.y < -1 || spot.y > 1.4) return null;
    return [(spot.x * 0.5 + 0.5) * width, (0.5 - spot.y * 0.5) * height];
  }

  let last = performance.now(),
    clock = 0,
    told = false;
  function advance(dt: number) {
    // The men already inside remain in motion through the open door.
    place.time += dt;
    if (walking) {
      elapsed += dt;
      if (elapsed >= walkSeconds) enter();
    }
  }
  function draw(dt: number) {
    renderer.info.reset();
    advance(dt);
    if (speaker !== null && place.time > until) speaker = null;
    const talks = speaker === null ? undefined : byId.get(speaker);
    place.speaker = talks?.sitter.speaking(place.time) ? talks.sitter.head : undefined;
    listen();
    look(dt);
    place.manager.copy(eye.at);
    const tall = height * renderer.getPixelRatio() * 0.91 * camera.projectionMatrix.elements[5];
    // While the door is closed no seated player needs a pose, prop solve or LOD update.
    if (doorway && !equipment.visible && elapsed >= 0.84) showRoom(true);
    if (equipment.visible) {
      for (const man of men) man.sitter.step(dt, place, still);
      for (const job of jobs) job(still ? 0 : place.time);
    }
    if (doorway && walks.length) {
      doorway(progress(elapsed));
      for (const move of walks) move(elapsed);
      if (!walking) {
        walks.length = 0;
        doorway = null;
      }
    }
    for (const man of equipment.visible ? men : returning) man.detail(tall / Math.max(0.7, camera.position.distanceTo(man.sitter.head)));
    const heard = walking ? Math.max(0, elapsed - roomStart) : place.time - settledAt;
    sound?.(heard, voice || waiting || !!place.speaker, walking ? elapsed : undefined);
    if (staff) staff.detail(tall / Math.max(0.7, camera.position.distanceTo(staff.mesh.skeleton.bones[0].position)));
    ground();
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
      // Keep gestures in real time through GPU stalls, without fast-forwarding
      // the whole room after a suspended tab or a window restore.
      draw((gap >= 1000 ? due : gap) / 1000);
    } catch (e) {
      fail(e);
    }
  }

  // The mouse
  const ray = new T.Raycaster(),
    pointer = new T.Vector2(),
    near = new T.Vector3(),
    from = new T.Vector3(),
    top = new T.Vector3();
  function under(e: PointerEvent): Id | null {
    if (walking) return null;
    const box = canvas.getBoundingClientRect();
    pointer.set(((e.clientX - box.left) / box.width) * 2 - 1, 1 - ((e.clientY - box.top) / box.height) * 2);
    ray.setFromCamera(pointer, camera);
    let best: Id | null = null,
      least = Infinity;
    for (const { seat, sitter } of men) {
      from.copy(sitter.hips).y = 0.55;
      top.copy(sitter.head);
      const d = Math.sqrt(ray.ray.distanceSqToSegment(from, top, near)),
        far = near.distanceTo(ray.ray.origin);
      if (d < 0.3 && far < least) {
        least = far;
        best = seat.id;
      }
    }
    return best;
  }
  let drag: { x: number; y: number; yaw: number; pitch: number; moved: boolean } | null = null,
    over: Id | null = null;
  function hover(id: Id | null) {
    if (over === id) return;
    over = id;
    canvas.style.cursor = id === null ? "grab" : "pointer";
    events.hover(id);
  }
  const on = <K extends keyof HTMLElementEventMap>(kind: K, act: (e: HTMLElementEventMap[K]) => void) =>
    canvas.addEventListener(kind, act, { signal: own.signal, passive: false });
  on("pointerdown", (e) => {
    if (e.button) return;
    if (walking) return enter();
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
    const turn = T.MathUtils.degToRad(camera.fov) / height,
      limit = chosen === null ? 1.5 : 0.5;
    turned.yaw = T.MathUtils.clamp(drag.yaw + dx * turn * 1.15, -limit, limit);
    turned.pitch = T.MathUtils.clamp(drag.pitch + dy * turn, -0.4, 0.4);
  });
  on("pointerup", (e) => {
    const was = drag;
    drag = null;
    canvas.style.cursor = over === null ? "grab" : "pointer";
    if (was && !was.moved) events.pick(under(e));
  });
  on("pointercancel", () => (drag = null));
  on("pointerleave", () => hover(null));
  on("wheel", (e) => {
    e.preventDefault();
    if (walking) return;
    turned.zoom = T.MathUtils.clamp(turned.zoom * Math.exp(e.deltaY * 0.0011), 0.5, 1.15);
  });

  const observer = new ResizeObserver(resize);
  observer.observe(canvas.parentElement ?? canvas);
  scrap.push(() => observer.disconnect());
  resize();
  resolution();
  try {
    draw(0);
    if (walking) {
      trip.entered();
      events.walking?.(true);
    }
  } catch (e) {
    fail(e);
    return;
  }
  frame = requestAnimationFrame(loop);

  return {
    enter,
    /** How he sits from now on. */
    feel(id: Id, spirit: number, posture: Posture) {
      byId.get(id)?.sitter.feel(spirit, posture);
    },
    own: (id: Id) => byId.get(id)?.sitter.own ?? 0.5,
    /** `after` are the seconds until he begins. */
    react(id: Id, kind: Reaction, after = 0, strength = 1) {
      enter();
      byId.get(id)?.sitter.react(kind, place.time, after, strength);
    },
    /** He says something of so many seconds, and the others look at him. */
    speak(id: Id, after: number, seconds: number) {
      enter();
      const man = byId.get(id);
      if (!man) return;
      man.sitter.speak(place.time, after, seconds);
      speaker = id;
      until = place.time + after + seconds + 0.4;
    },
    choose(id: Id | null) {
      if (id !== null) enter();
      if (chosen === id) return;
      chosen = id;
      Object.assign(turned, { yaw: 0, pitch: 0, zoom: 1 });
    },
    /** The AI writes. It gets more of the graphics card. */
    thinking(on: boolean) {
      if (on) enter();
      pace = on ? THINKING : PACE;
      waiting = on;
      listen();
    },
    listening(on: boolean) {
      if (on) enter();
      voice = on;
      listen();
    },
    cover(share: number) {
      covered = T.MathUtils.clamp(share, 0, 0.6);
    },
    stats: () => ({ calls: renderer.info.render.calls, triangles: renderer.info.render.triangles, scale: governor.scale }),
    /** For pictures: go on by so many seconds at once. */
    skip(seconds: number) {
      let remaining = seconds;
      while (remaining > 0.1) {
        advance(0.1);
        listen();
        for (const man of men) man.sitter.step(0.1, place, still);
        remaining -= 0.1;
      }
      cut = true;
      draw(remaining);
    },
    dispose,
  };
}
export type TalkRoomView = NonNullable<Awaited<ReturnType<typeof mountTalk>>>;

/** Frees what only this scene holds. */
export function release(scene: T.Object3D) {
  const gpu = new Set<{ dispose(): void }>();
  scene.traverse((o) => {
    if (!(o instanceof T.Mesh)) return;
    if (o instanceof T.InstancedMesh) gpu.add(o);
    gpu.add(o.geometry);
    for (const material of [o.material].flat() as T.Material[]) {
      if (material.userData.shared) continue;
      for (const map of Object.values(material)) if (map instanceof T.Texture) gpu.add(map);
      gpu.add(material);
    }
  });
  gpu.forEach((thing) => thing.dispose());
  scene.clear();
}
