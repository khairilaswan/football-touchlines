import * as T from "three";
import { freeAthlete, loadAthlete } from "../../screens/career/live/three/athleteModel";
import type { Outfit } from "../../screens/career/live/three/athleteSurface";
import { shirtFronts } from "../../screens/career/live/three/brand";
import { loadBrands } from "../../screens/career/live/three/brandArt";
import { contactShadows } from "../../screens/career/live/three/contactShadows";
import { broadcastLens } from "../../screens/career/live/three/lens";
import { pixelRatio, presets, ResolutionGovernor, type Quality } from "../../screens/career/live/three/quality";
import { dressed, release } from "../../screens/career/live/dressing/room";
import type { Reaction, Scene } from "../../talk/press3d/guest";
import { solid } from "../../talk/press3d/props";
import type { Id } from "../../types";
import { budgets } from "../estate/budget";
import { palette } from "../estate/materials";
import type { Canteen } from "../types";
import { Cook, Diner, type Body } from "./diner";
import { COOKS, latecomers, settings, type Setting } from "./plan";
import { canteenRoom } from "./stage";
import { DISHES, fork, hat, ladle, meal, tumbler } from "./things";

// Lunch in the canteen, with the real squad. Seen from the door, from beside a
// table, or from the manager's own chair at the end of it.

/** Frames a second: while people eat, while the AI writes, and without movement that nobody needs. */
const PACE = 30,
  THINKING = 22,
  STILL = 12;
/** How many still stand at the counter when somebody looks in. */
const LATE: Record<Quality, number> = { low: 1, medium: 2, high: 3, ultra: 3 };

/** Somebody at a table. Staff and players have numbers of their own. */
export interface Eater {
  staff: boolean;
  id: Id;
}
export const keyOf = ({ staff, id }: Eater) => (staff ? "s" : "p") + id;

export type CanteenArt = Awaited<ReturnType<typeof loadCanteen>>;
export async function loadCanteen({ club_id, kit, brand }: Canteen, signal: AbortSignal) {
  const side = { club_id, kit } as Parameters<typeof loadBrands>[0]["home"];
  const [athlete, brands] = await Promise.all([
    loadAthlete(signal),
    // A plain shirt is better than none.
    brand ? loadBrands({ home: side, away: side, visuals: { brands: [brand, brand] } }, signal).catch(() => undefined) : undefined,
  ]);
  return { athlete, brands };
}
export const forget = ({ athlete }: CanteenArt) => freeAthlete(athlete);

export interface CanteenEvents {
  /** A click on somebody, or beside everybody. */
  pick(who: Eater | null): void;
  hover(who: Eater | null): void;
  /** After each picture. `table` gives the place above a table and `person` above a head, in pixels, or null when it is out of sight. */
  drawn(where: { table(i: number): [number, number] | null; person(who: Eater): [number, number] | null }): void;
  /** This PC does not keep up, even with fewer pixels. */
  slow(): void;
  /** The picture is gone and does not come back. */
  lost(): void;
}

/** Everybody at one table. They talk in turns, and the others look at whoever does. */
interface Company {
  setting: Setting;
  table: number;
  people: Diner[];
  mood: number;
  speaker: number;
  until: number;
}

/** `joined` is the table at which the manager sits for a chat. */
export async function mountCanteen(canvas: HTMLCanvasElement, canteen: Canteen, art: CanteenArt, options: { quality: Quality; still: boolean; joined?: number }, events: CanteenEvents, signal: AbortSignal) {
  const { quality, still, joined } = options;
  const q = presets[quality],
    budget = budgets[quality],
    // The light of the room falls only on the materials from Medium on.
    skin = q.detail ? q : presets.medium;
  const renderer = new T.WebGLRenderer({ canvas, antialias: !budget.settle, alpha: false, powerPreference: "high-performance" });
  renderer.shadowMap.enabled = false;
  renderer.info.autoReset = false;
  const scrap: (() => void)[] = [() => forget(art)];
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
    console.warn("The canteen closes", why);
    dispose();
    events.lost();
  }
  signal.addEventListener("abort", dispose, { once: true });
  const own = new AbortController();
  scrap.push(() => own.abort());
  canvas.addEventListener("webglcontextlost", (e) => (e.preventDefault(), fail("context lost")), { signal: own.signal });

  // ---------------------------------------------------------- people
  const { athlete, brands } = art,
    fronts = shirtFronts(brands, q.detail);
  scrap.push(fronts.dispose);
  const dark = "#1a2331";
  const top = (shirt: string, trim: string, more: Partial<Outfit> = {}): Outfit => {
    const outfit: Outfit = { shirt, trim, pattern: "plain", shorts: dark, socks: dark, crest: canteen.kit.crest, keeper: false, official: false, ...more };
    outfit.front = fronts.of(0, outfit, true);
    return outfit;
  };
  const { kit_primary: shirt, kit_secondary: trim } = canteen;
  const clothes = {
    shirt: top(shirt, trim),
    tracksuit: top(shirt, trim, { tracksuit: true }),
    staff: top(dark, "#e3ecf4", { tracksuit: true }),
    cook: { ...top("#e9e9e4", "#e9e9e4", { tracksuit: true, shorts: "#2c3034", crest: null }), front: undefined },
  };
  const group = new T.Group(),
    things = solid();
  scrap.push(() => things.dispose());
  function body(person: Parameters<typeof dressed>[3], look: Parameters<typeof dressed>[4], outfit: Outfit): Body {
    const { mesh, pelt, profile, surface, detail } = dressed(athlete, q, skin, person, look, outfit, false);
    group.add(mesh);
    const fur = pelt?.material as T.Material | undefined;
    return {
      ...{ mesh, profile, surface, detail },
      bones: mesh.skeleton.bones,
      materials: [surface.material, ...(fur ? [fur] : [])],
      holds(ball) {
        mesh.boundingSphere = ball;
        if (pelt) pelt.boundingSphere = ball;
      },
      dispose() {
        mesh.skeleton.dispose();
        surface.dispose();
        fur?.dispose();
      },
    };
  }

  const tables = settings(canteen.tables),
    day = [...canteen.date].reduce((sum, c) => (sum * 31 + c.charCodeAt(0)) >>> 0, canteen.club_id),
    // Everybody has sat down where the manager joins them, and nothing moves for those who want it so.
    late = still ? [] : latecomers(tables.map((t) => (joined !== undefined && t.table === joined ? { ...t, chairs: [] } : t)), LATE[quality], day);
  const byKey = new Map<string, { diner: Diner; company: Company }>();
  const companies = tables.flatMap((setting, s): Company[] => {
    if (setting.table === undefined) return [];
    const { seats, staff, alone, mood } = canteen.tables[setting.table];
    const company: Company = { setting, table: setting.table, people: [], mood, speaker: -1, until: 1 + (s * 1.7) % 4 };
    seats.forEach((id, i) => {
      const player = staff ? undefined : canteen.players.find((p) => p.player.id === id),
        member = staff ? canteen.staff.find((p) => p.id === id) : undefined,
        luck = (id * 0.6180339887) % 1;
      const diner = new Diner(
        setting.chairs[i],
        player ? body(player.player, player.look, luck < 0.45 ? clothes.tracksuit : clothes.shirt) : body({ id: -1000 - id }, member?.look, clothes.staff),
        luck,
        Math.floor(luck * 997) % DISHES,
        late.find((l) => l.setting === s && l.seat === i),
      );
      diner.guest.alone = alone;
      diner.guest.warmth = T.MathUtils.clamp((player?.mood ?? 20) / 100, -1, 1);
      company.people.push(diner);
      byKey.set(keyOf({ staff, id }), { diner, company });
    });
    return [company];
  });
  const diners = companies.flatMap((c) => c.people),
    spoon = ladle(-1),
    cap = hat();
  const cooks = COOKS.map((x, i) => {
    const cook = new Cook(x, body({ id: -7100 - canteen.club_id * 7 - i }, undefined, clothes.cook), 0.23 + i * 0.41);
    cook.body.bones[2].add(new T.Mesh(cap, things));
    cook.body.bones[8].add(new T.Mesh(spoon, things));
    return cook;
  });
  const bodies = [...diners, ...cooks].map((p) => p.body);
  scrap.push(() => {
    bodies.forEach((b) => b.dispose());
    spoon.dispose();
    cap.dispose();
  });

  // ---------------------------------------------------------- the room
  const surfaces = palette(budget, () => {});
  scrap.push(surfaces.dispose);
  // Trays, glasses and forks, each in one draw
  const sets: { mesh: T.InstancedMesh; of: Diner[]; at: (d: Diner) => T.Matrix4 }[] = [];
  const many = (geometry: T.BufferGeometry, of: Diner[], at: (d: Diner) => T.Matrix4) => {
    const mesh = new T.InstancedMesh(geometry, things, Math.max(1, of.length));
    mesh.count = of.length;
    mesh.frustumCulled = false;
    mesh.instanceMatrix.setUsage(T.DynamicDrawUsage);
    group.add(mesh);
    sets.push({ mesh, of, at });
  };
  const club = { name: canteen.club, primary: shirt, secondary: trim, brand: brands?.[0] };
  const shared: Scene = { time: 0, manager: new T.Vector3(0, 1.2, 0), heat: 0 };
  for (const d of diners) d.step(0, shared, true);
  const room = await canteenRoom(renderer, { club, level: T.MathUtils.clamp(canteen.level, 1, 5), condition: canteen.condition }, tables, surfaces, budget, group, things, () => !disposed);
  if (disposed) {
    room.dispose();
    release(room.scene);
    return;
  }
  for (let dish = 0; dish < DISHES; dish++) {
    const of = diners.filter((d) => d.dish === dish);
    for (const part of meal(dish, room.tray)) many(part, of, (d) => d.meal);
  }
  many(tumbler(), diners, (d) => d.glass);
  many(fork(-1), diners, (d) => d.fork);
  scrap.push(() => {
    group.removeFromParent();
    release(room.scene);
    sets.forEach(({ mesh }) => (mesh.geometry.dispose(), mesh.dispose()));
    room.dispose();
  });
  const { scene } = room;
  const shadows = contactShadows(
    scene,
    bodies.map((b) => b.mesh),
    [],
    [],
    { sun: 0, lamps: 0, direction: new T.Vector3(0, 1, 0), places: [] } as unknown as Parameters<typeof contactShadows>[4],
    true,
  );
  const camera = new T.PerspectiveCamera(50, 1, 0.07, 80);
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
  let near: number | undefined = joined,
    pace = still ? STILL : PACE,
    cut = true;
  const turned = { yaw: 0, pitch: 0, zoom: 1 };
  const eye = { at: new T.Vector3(), to: new T.Vector3(), fov: 50 },
    wish = { at: new T.Vector3(), to: new T.Vector3(), fov: 50 };
  const way = new T.Vector3(),
    spot = new T.Vector3();
  /** Half an angle across the picture, as the angle from its foot to its top. */
  const wide = (half: number, from: number, to: number) => T.MathUtils.clamp(T.MathUtils.radToDeg(2 * Math.atan(Math.tan(half) / camera.aspect)), from, to);
  const at = (table: number | undefined) => companies.find((c) => c.table === table);
  function aim() {
    const company = at(near);
    if (!company) {
      // At the door: the whole room, to the counter and the windows
      wish.at.set(-5.85, 2.3, 5.1);
      wish.to.set(0.6, 0.55, -0.7);
      wish.fov = wide(0.7, 40, 68);
    } else {
      const { setting } = company,
        e = setting.mine.z > setting.z ? 1 : -1,
        seated = joined !== undefined;
      if (setting.small) {
        wish.at.set(setting.mine.x + (seated ? 0 : 0.5), seated ? 1.2 : 1.5, setting.mine.z + e * (seated ? 0.3 : 0.55));
        wish.to.set(setting.x, 0.92, setting.z - e * 0.62);
        wish.fov = wide(0.5, 32, 54);
      } else {
        wish.at.set(setting.x + (seated ? 0 : 0.28), seated ? 1.27 : 1.72, setting.mine.z + (seated ? 0.24 : 0.75));
        wish.to.set(setting.x, seated ? 0.95 : 0.85, setting.z - 0.45);
        wish.fov = wide(0.68, 40, 64);
      }
      const talks = company.people[company.speaker];
      if (seated && talks && !setting.small) wish.to.lerp(spot.copy(talks.guest.head).setY(wish.to.y), 0.16);
    }
    if (turned.yaw || turned.pitch) {
      way.subVectors(wish.to, wish.at);
      const far = way.length(),
        yaw = Math.atan2(way.x, way.z) + turned.yaw,
        pitch = T.MathUtils.clamp(Math.asin(way.y / far) + turned.pitch, -0.95, 0.6);
      wish.to.set(Math.sin(yaw) * Math.cos(pitch), Math.sin(pitch), Math.cos(yaw) * Math.cos(pitch)).multiplyScalar(far).add(wish.at);
    }
    wish.fov *= turned.zoom;
  }
  function look(dt: number) {
    aim();
    const k = cut || still ? 1 : 1 - Math.exp(-dt * 3);
    eye.at.lerp(wish.at, k);
    eye.to.lerp(wish.to, k);
    eye.fov = T.MathUtils.lerp(eye.fov, wish.fov, k);
    camera.fov = eye.fov;
    camera.updateProjectionMatrix();
    camera.position.copy(eye.at);
    camera.lookAt(eye.to);
    camera.updateMatrixWorld();
  }
  function pixels(p: T.Vector3): [number, number] | null {
    p.project(camera);
    if (p.z > 1 || Math.abs(p.x) > 1 || p.y < -1 || p.y > 1.3) return null;
    return [(p.x * 0.5 + 0.5) * width, (0.5 - p.y * 0.5) * height];
  }
  const where: Parameters<CanteenEvents["drawn"]>[0] = {
    table(i) {
      const c = at(i);
      return c ? pixels(spot.set(c.setting.x, 1.42, c.setting.z)) : null;
    },
    person(who) {
      const one = byKey.get(keyOf(who));
      return one ? pixels(spot.copy(one.diner.guest.head).setY(one.diner.guest.head.y + 0.2)) : null;
    },
  };

  // ---------------------------------------------------------- what happens
  let time = 0,
    last = 0,
    clock = 0,
    told = false;
  const views = new Map(diners.map((d) => [d, { time: 0, manager: new T.Vector3(), heat: 0 } as Scene]));
  /** Who talks at a table. Those in a good mood have more to say, and laugh about it. */
  function director(c: Company, k: number) {
    const ready = c.people.filter((d) => d.seated);
    if (c.table === joined || ready.length < 2 || time < c.until) return;
    if (c.speaker >= 0) {
      const merry = c.mood >= 10 && random() < 0.4;
      if (merry) c.people.forEach((d, i) => i !== c.speaker && d.seated && random() < 0.8 && d.guest.react("laugh", time, 0.1 + random() * 0.4, 0.6 + 0.4 * random()));
      else if (random() < 0.5) c.people.forEach((d, i) => i !== c.speaker && random() < 0.5 && d.guest.react("nod", time, random() * 0.5, 0.8));
      c.speaker = -1;
      // A table in a bad mood is a quiet one.
      c.until = time + (merry ? 2.6 : 1.2) + random() * (c.mood <= -15 ? 9 : 3.5) + k * 0.05;
      return;
    }
    const next = ready[Math.floor(random() * ready.length)],
      seconds = 2.2 + random() * 3.6;
    c.speaker = c.people.indexOf(next);
    next.guest.speak(time, seconds);
    c.until = time + seconds;
  }
  const random = Math.random;
  function watch(c: Company, d: Diner, i: number) {
    const view = views.get(d)!,
      talker = c.people[c.speaker];
    view.time = time;
    view.asker = undefined;
    if (c.table === joined) {
      // They look at the manager, or at whoever speaks.
      view.manager.copy(eye.at);
      if (talker && talker !== d) view.asker = talker.guest.head;
    } else if (talker && talker !== d) view.manager.copy(talker.guest.head);
    else if (c.people.length > 1) {
      // Opposite, or beside that one
      const other = c.people[(i ^ 1) < c.people.length && Math.sin(time * 0.21 + i * 2.1) > -0.4 ? i ^ 1 : (i + 2) % c.people.length];
      view.manager.copy((other === d ? c.people[0] : other).guest.head);
    } else view.manager.set(d.seat.x + 1.6 * Math.sin(d.seat.yaw), 0.86, d.seat.z + 1.6 * Math.cos(d.seat.yaw));
    return view;
  }
  const backs = new Map<Diner, number>();
  function step(dt: number) {
    time += dt;
    companies.forEach((c, k) => {
      director(c, k);
      c.people.forEach((d, i) => {
        d.step(dt, watch(c, d, i), still);
        if (backs.get(d) !== d.back) {
          backs.set(d, d.back);
          room.slide(d.seat, d.back);
        }
      });
    });
    for (const cook of cooks) cook.step(still ? 0 : dt, still ? 1 : time);
    for (const { mesh, of, at } of sets) {
      of.forEach((d, i) => mesh.setMatrixAt(i, at(d)));
      mesh.instanceMatrix.needsUpdate = true;
    }
  }
  function draw(dt: number) {
    renderer.info.reset();
    look(dt);
    step(dt);
    const tall = height * renderer.getPixelRatio() * 0.91 * camera.projectionMatrix.elements[5];
    for (const { guest, body } of [...diners, ...cooks]) body.detail(tall / Math.max(0.5, camera.position.distanceTo(guest.head)));
    shadows();
    lens.render(scene, "broadcast", 20, cut ? -1 : dt, undefined, 0);
    cut = false;
    events.drawn(where);
  }
  function loop(now: number) {
    frame = requestAnimationFrame(loop);
    const gap = now - last,
      due = 1000 / pace;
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
    close = new T.Vector3(),
    from = new T.Vector3();
  function under(e: PointerEvent): Eater | null {
    const box = canvas.getBoundingClientRect();
    pointer.set(((e.clientX - box.left) / box.width) * 2 - 1, 1 - ((e.clientY - box.top) / box.height) * 2);
    ray.setFromCamera(pointer, camera);
    let best: Eater | null = null,
      least = Infinity;
    for (const [key, { diner }] of byKey) {
      const { head, chair } = diner.guest;
      from.set(chair.x, 0.5, chair.z);
      const d = Math.sqrt(ray.ray.distanceSqToSegment(from, spot.copy(head).setY(head.y + 0.1), close)),
        far = close.distanceTo(ray.ray.origin);
      if (d < 0.25 && far < least) {
        least = far;
        best = { staff: key[0] === "s", id: +key.slice(1) };
      }
    }
    return best;
  }
  let drag: { x: number; y: number; yaw: number; pitch: number; moved: boolean } | null = null,
    over: Eater | null = null;
  function hover(who: Eater | null) {
    if (over === who || (over && who && keyOf(over) === keyOf(who))) return;
    over = who;
    canvas.style.cursor = who ? "pointer" : "grab";
    events.hover(who);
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
    turned.yaw = T.MathUtils.clamp(drag.yaw + dx * turn * 1.15, near === undefined ? -0.55 : -1.3, near === undefined ? 0.75 : 1.3);
    turned.pitch = T.MathUtils.clamp(drag.pitch + dy * turn, -0.4, 0.35);
  });
  on("pointerup", (e) => {
    const was = drag;
    drag = null;
    canvas.style.cursor = over ? "pointer" : "grab";
    if (was && !was.moved) events.pick(under(e));
  });
  on("pointercancel", () => (drag = null));
  on("pointerleave", () => hover(null));
  on("wheel", (e) => {
    e.preventDefault();
    turned.zoom = T.MathUtils.clamp(turned.zoom * Math.exp(e.deltaY * 0.0011), 0.35, 1.12);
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

  const guestOf = (who: Eater) => byKey.get(keyOf(who));
  return {
    /** Goes to a table, or back to the door. */
    goTo(table: number | undefined) {
      if (near === table) return;
      near = table;
      Object.assign(turned, { yaw: 0, pitch: 0, zoom: 1 });
    },
    /** From -1 (cannot stand the manager) to 1 (a friend). */
    feel(who: Eater, warmth: number) {
      const one = guestOf(who);
      if (one) one.diner.guest.warmth = warmth;
    },
    react(who: Eater, kind: Reaction, after = 0, strength = 1) {
      guestOf(who)?.diner.guest.react(kind, time, after, strength);
    },
    /** Somebody says something of so many seconds. */
    speak(who: Eater, seconds: number) {
      const one = guestOf(who);
      if (!one) return;
      one.company.people.forEach((d) => d.guest.quiet(time));
      one.diner.guest.speak(time, seconds);
      one.company.speaker = one.company.people.indexOf(one.diner);
      one.company.until = time + seconds;
    },
    hush() {
      const company = at(joined);
      company?.people.forEach((d) => d.guest.quiet(time));
      if (company) company.speaker = -1;
    },
    /** The AI writes. It gets more of the graphics card. */
    thinking(on: boolean) {
      if (!still) pace = on ? THINKING : PACE;
    },
    stats: () => ({ calls: renderer.info.render.calls, triangles: renderer.info.render.triangles, scale: governor.scale, programs: renderer.info.programs?.length }),
    /** For pictures: go on by so many seconds at once. */
    skip(seconds: number) {
      for (let t = 0; t < seconds; t += 0.05) step(0.05);
      cut = true;
      draw(0.01);
    },
    dispose,
  };
}
export type CanteenView = NonNullable<Awaited<ReturnType<typeof mountCanteen>>>;
