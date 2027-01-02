import * as T from "three";
import { broadcastLens } from "../../screens/career/live/three/lens";
import { contactShadows } from "../../screens/career/live/three/contactShadows";
import { pixelRatio, presets, ResolutionGovernor, type Quality } from "../../screens/career/live/three/quality";
import { release } from "../../screens/career/live/dressing/room";
import { budgets } from "../../facilities/estate/budget";
import { palette } from "../../facilities/estate/materials";
import { fork, hat, held } from "../../facilities/canteen/things";
import { Guest, hold, type Reaction, type Scene } from "../../talk/press3d/guest";
import { apron } from "./apron";
import { dress, type Dressed, type Person } from "../../talk/press3d/person";
import { solid } from "../../talk/press3d/props";
import { forget, loadPress, type Loaded } from "../../talk/press3d/room";
import { lookOf } from "./look";
import { COUNTER, facing, place, planRoom, quieter, SEAT, TOP, townOf, type Seat, type Way } from "./plan";
import { guests, isNight, serves, staff, type Course, type Hour, type Known } from "./people";
import { restaurantRoom } from "./stage";
import { coffee, dinner, DISHES, drink, glassAt, served } from "./things";
import type { Style } from "../types";

// An hour in the restaurant: the player at a table with a guest, whoever else
// is in, and a waiter between the tables. Seen from the door, from the
// player's own chair, or from beside the table of somebody they know.

const { sin, cos, min, max, exp, hypot, atan2, PI } = Math;
const { smoothstep, lerp, clamp } = T.MathUtils;

/** Frames a second: as long as people eat, while the AI writes, and without movement that nobody needs. */
const PACE = 30,
  THINKING = 22,
  STILL = 12;
/** How many strangers this PC has the time for. */
const CROWD: Record<Quality, number> = { low: 5, medium: 11, high: 17, ultra: 22 };

export { forget, loadPress as loadWardrobe };

export interface Setup {
  name: string;
  seed: number;
  style: Style;
  /** Of the town, 0 to 100. */
  size: number;
  hour: Hour;
  known: Known[];
  /** At the player's table. */
  company: { key: string; person: Person; warmth: number }[];
  /** What stands before them. */
  course: Course;
  /** The player sits where the press does not see them. */
  quiet?: boolean;
}
export type Spot = "door" | "table" | { key: string };
export interface Events {
  /** A click on somebody of the game, or beside everybody. */
  pick(key: string | null): void;
  hover(key: string | null): void;
  /** After each picture: where the place above a head is, in pixels, or null when it is out of sight. */
  drawn(person: (key: string) => [number, number] | null): void;
  /** The camera has come to where it was sent. */
  arrived(spot: Spot): void;
  slow(): void;
  lost(): void;
}

/** Somebody at a table, with what is before them. */
class Diner {
  guest: Guest;
  readonly plate = new T.Matrix4();
  readonly glass = new T.Matrix4();
  readonly fork = new T.Matrix4();
  private before: { turns: T.Quaternion[]; from: number } | null = null;
  constructor(
    readonly seat: Seat,
    readonly body: Dressed,
    readonly own: number,
    public course: Course,
    readonly dish: number,
    readonly key?: string,
  ) {
    this.guest = this.sits();
    body.surface.sit(SEAT + 0.008);
    this.plate.makeRotationY(seat.yaw).setPosition(seat.x, TOP + 0.001, seat.z);
  }
  private sits() {
    return new Guest({ ...this.seat }, this.course === "meal" ? "meal" : "table", this.body, this.own, TOP);
  }
  /** The food comes, or the coffee. */
  has(course: Course, time: number) {
    if (course === this.course) return;
    const { warmth } = this.guest;
    this.course = course;
    this.before = { turns: this.body.bones.map((b) => b.quaternion.clone()), from: time };
    this.guest = this.sits();
    this.guest.warmth = warmth;
  }
  step(dt: number, scene: Scene, calm: boolean) {
    const { guest, body, before } = this;
    guest.step(dt, scene, calm);
    if (before) {
      // From the one pose to the other, not in one picture.
      const k = smoothstep(scene.time - before.from, 0, 0.9);
      if (k >= 1 || calm) this.before = null;
      else {
        body.bones.forEach((b, i) => b.quaternion.slerpQuaternions(before.turns[i], own.copy(b.quaternion), k));
        body.bones[0].updateMatrixWorld(true);
      }
    }
    if (guest.drinks) this.glass.copy(body.bones[14].matrixWorld).multiply(held(1));
    else this.glass.copy(this.plate).multiply(shift.makeTranslation(glassAt));
    if (this.course === "meal") this.fork.copy(body.bones[8].matrixWorld);
    else this.fork.makeScale(0, 0, 0);
  }
}
const own = new T.Quaternion(),
  shift = new T.Matrix4();

const turnTo = (from: number, to: number) => atan2(sin(to - from), cos(to - from));

/** The waiter takes a plate to one table after the other. */
class Waiter {
  readonly guest: Guest;
  readonly plate = new T.Matrix4();
  private path: T.CatmullRomCurve3 | null = null;
  private long = 0;
  private gone = 0;
  private walked = 0;
  private yaw = 0;
  private since = 0;
  private brings = false;
  private at = new T.Vector3();
  private goal = 0;
  constructor(
    readonly body: Dressed,
    own: number,
    home: [number, number],
    private readonly stops: { way: T.CatmullRomCurve3; yaw: number }[],
    private readonly luck: () => number,
  ) {
    this.guest = new Guest({ x: home[0], z: home[1], floor: 0, seat: SEAT, yaw: 0 }, "table", body, own, TOP);
    this.at.set(home[0], 0, home[1]);
    this.goal = this.yaw = PI;
    this.since = 1.5;
    this.next = 0;
  }
  private next: number;
  step(dt: number, time: number, calm: boolean) {
    const { guest, stops } = this;
    let speed = 0;
    if (!calm && stops.length) {
      if (!this.path && time > this.since) {
        // To a table with a plate, or back without one
        if (!this.brings) this.next = Math.floor(this.luck() * stops.length);
        const { way, yaw } = stops[this.next];
        this.brings = !this.brings;
        this.path = this.brings ? way : new T.CatmullRomCurve3([...way.points].reverse(), false, "centripetal");
        this.goal = this.brings ? yaw : yaw + PI;
        this.long = this.path.getLength();
        this.gone = 0;
      }
      if (this.path) {
        const left = this.long - this.gone;
        speed = 1.15 * min(1, 0.25 + this.gone / 0.5, 0.14 + left / 0.55);
        this.gone = min(this.long, this.gone + speed * dt);
        this.walked += speed * dt;
        const u = this.gone / max(0.01, this.long);
        this.path.getPointAt(u, this.at);
        const way = this.path.getTangentAt(min(0.999, u), tangent);
        this.yaw += turnTo(this.yaw, left < 0.35 ? this.goal : atan2(way.x, way.z)) * (1 - exp(-dt * 6));
        if (left < 0.01) {
          this.path = null;
          this.since = time + (this.brings ? 3.6 : 4 + 5 * this.luck());
        }
      } else this.yaw += turnTo(this.yaw, this.goal) * (1 - exp(-dt * 6));
    }
    const there = this.brings && !this.path,
      left = this.since - time,
      // Down with the plate, and up without it
      bends = there ? smoothstep(3.6 - left, 0.1, 0.9) * smoothstep(left, 0.6, 1.5) : 0,
      carries = this.brings && (!there || left > 2.5);
    guest.stand(dt, time, { x: this.at.x, z: this.at.z, yaw: this.yaw, distance: this.walked, speed, bent: 0.75 * bends }, (e) => {
      if (e < 0 && this.brings && (!there || left > 1.6)) return hold([-0.16, lerp(1.07, TOP + 0.07, bends), lerp(0.3, 0.52, bends)], [0.3, 0.05, 1], [0.15, 1, 0], 0.15);
      // The other hand swings beside the body.
      return hold([e * 0.25, 0.86, 0.04 + 0.05 * e * sin(this.walked * 4.2)], [0, -1, 0.12], [-e, 0, 0], 0.3);
    });
    if (carries) this.plate.makeRotationY(this.yaw).setPosition(hand.setFromMatrixPosition(this.body.bones[8].matrixWorld).add(tangent.set(sin(this.yaw) * 0.1, 0.035, cos(this.yaw) * 0.1)));
    else this.plate.makeScale(0, 0, 0);
  }
}
const tangent = new T.Vector3(),
  hand = new T.Vector3();

export async function mountRestaurant(canvas: HTMLCanvasElement, setup: Setup, wardrobe: Loaded, options: { quality: Quality; still: boolean; from: Spot }, events: Events, signal: AbortSignal) {
  const { quality, still } = options;
  const q = presets[quality],
    budget = budgets[quality],
    // The light of the room falls only on the materials from Medium on.
    skin = q.detail ? q : presets.medium;
  const renderer = new T.WebGLRenderer({ canvas, antialias: !budget.settle, alpha: false, powerPreference: "high-performance" });
  renderer.shadowMap.enabled = false;
  renderer.info.autoReset = false;
  const scrap: (() => void)[] = [() => forget(wardrobe)];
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
    console.warn("The restaurant closes", why);
    dispose();
    events.lost();
  }
  signal.addEventListener("abort", dispose, { once: true });
  const ownStop = new AbortController();
  scrap.push(() => ownStop.abort());
  canvas.addEventListener("webglcontextlost", (e) => (e.preventDefault(), fail("context lost")), { signal: ownStop.signal });

  // ---------------------------------------------------------- who is here
  const town = townOf(setup.style),
    first = planRoom(setup.seed, town, setup.size, max(1, setup.company.length)),
    plan = setup.quiet ? quieter(first) : first,
    look = lookOf(setup.seed, town),
    night = isNight(setup.hour.minute),
    random = Math.random;
  const group = new T.Group(),
    things = solid();
  scrap.push(() => things.dispose());
  const bodyOf = (person: Person) => {
    const body = dress(wardrobe, q, skin, person);
    group.add(body.mesh);
    return body;
  };
  const dishes = DISHES(town);
  const patrons = guests(plan, setup.hour, setup.known, CROWD[quality], setup.quiet);
  /** Everybody at one table. They talk in turns, and the others look at whoever does. */
  interface Party {
    people: Diner[];
    mine: boolean;
    speaker: number;
    until: number;
  }
  const byKey = new Map<string, Diner>(),
    parties = new Map<number, Party>();
  const join = (table: number, d: Diner) => {
    const party = parties.get(table) ?? { people: [], mine: table < 0, speaker: -1, until: 0.5 + ((table * 1.7) % 4) };
    party.people.push(d);
    parties.set(table, party);
    if (d.key) byKey.set(d.key, d);
  };
  for (const p of patrons) join(p.table, new Diner(p.seat, bodyOf(p.person), p.own, p.course, Math.floor(p.own * 997) % dishes, p.key));
  // Across from the player first
  const across = [1, 3, 2].filter((i) => plan.mine.seats[i]);
  setup.company.slice(0, across.length).forEach(({ key, person, warmth }, i) => {
    const luck = ((person.seed % 9973) * 0.6180339887) % 1,
      d = new Diner(plan.mine.seats[across[i]], bodyOf(person), luck, setup.course, Math.floor(luck * 997) % dishes, key);
    d.guest.warmth = warmth;
    join(-1, d);
  });
  const diners = [...parties.values()].flatMap((p) => p.people),
    me = plan.mine.seats[0],
    mine = parties.get(-1);
  for (const { people } of parties.values()) if (people.length === 1 && people !== mine?.people) people[0].guest.alone = true;

  // ---------------------------------------------------------- those who work here
  const crew = staff(plan),
    far = plan.floor.from(...plan.pass),
    counter = plan.features.find((f) => f.kind === "bar" || f.kind === "kitchen")!;
  const stops = plan.tables.flatMap((t, i) => {
    const at = parties.has(i) && plan.floor.beside(t.x, t.z, far, 1.45),
      way = at && plan.floor.way(plan.pass, at);
    return way && way.length > 1 ? [{ way: curve(way), yaw: atan2(t.x - at[0], t.z - at[1]) }] : [];
  });
  const waiter = new Waiter(bodyOf(crew.waiter), 0.37, plan.pass, still ? [] : stops, random);
  const post = bodyOf(crew.post),
    keeper = new Guest({ ...plan.post }, "table", post, 0.61, TOP),
    cooks = counter.kind === "kitchen";
  const extra: T.BufferGeometry[] = [],
    linen = solid();
  linen.side = T.DoubleSide;
  scrap.push(() => linen.dispose());
  extra.push(apron(waiter.body, town === "british" ? 0x3a3d40 : look.accent, linen).geometry, apron(post, cooks ? 0xe9e6dd : town === "british" ? 0x3a3d40 : look.accent, linen).geometry);
  if (cooks) {
    const cap = hat();
    extra.push(cap);
    post.bones[2].add(new T.Mesh(cap, things));
  } else {
    const glass = drink(0xaebfc4, true);
    extra.push(glass);
    const inHand = new T.Mesh(glass, things);
    inHand.applyMatrix4(held(1));
    post.bones[14].add(inHand);
  }
  function works(dt: number, time: number) {
    const u = (time * 0.16) % 1,
      // Along the counter and back
      walk = (counter.width / 2 - 0.9) * 0.5 * sin(time * 0.09),
      [x, z] = place([plan.w, plan.d], counter.wall, counter.c + walk, COUNTER.back + COUNTER.way / 2 + 0.04);
    const over = smoothstep(u, 0.25, 0.4) * (1 - smoothstep(u, 0.7, 0.85));
    keeper.stand(dt, time, { x, z, yaw: facing[counter.wall] + 0.25 * sin(time * 0.17), distance: 0, speed: 0, bent: cooks ? 0.2 : 0.05 }, (e) =>
      cooks
        ? e < 0
          ? hold([-0.12 + 0.2 * over, COUNTER.height + 0.13 + 0.02 * sin(time * 6) * (1 - over), 0.38], [0.25, -0.5, 0.85], [0.6, -0.7, -0.2], 0.55)
          : hold([0.2, COUNTER.height + 0.07, 0.36], [-0.35, -0.1, 0.9], [-0.1, -1, 0], 0.25)
        : e > 0
          ? hold([0.1, 1.18, 0.3], [-0.45, 0.25, 0.85], [-0.85, 0, -0.35], 0.55)
          : hold([-0.03 + 0.015 * sin(time * 5), 1.25 + 0.02 * cos(time * 5), 0.33], [0.75, -0.1, 0.5], [0.3, -0.6, -0.6], 0.5),
    );
  }
  const bodies = [...diners.map((d) => d.body), waiter.body, post];
  scrap.push(() => {
    bodies.forEach((b) => b.dispose());
    extra.forEach((g) => g.dispose());
  });

  // ---------------------------------------------------------- the room
  const surfaces = palette(budget, () => {});
  scrap.push(surfaces.dispose);
  // Plates, glasses and forks, each kind in one draw. What somebody does not have has no size.
  const sets: { mesh: T.InstancedMesh; of: Diner[]; at: (d: Diner) => T.Matrix4 | null }[] = [];
  const many = (geometry: T.BufferGeometry, of: Diner[], at: (d: Diner) => T.Matrix4 | null) => {
    const mesh = new T.InstancedMesh(geometry, things, max(1, of.length));
    mesh.count = of.length;
    mesh.frustumCulled = false;
    mesh.instanceMatrix.setUsage(T.DynamicDrawUsage);
    group.add(mesh);
    sets.push({ mesh, of, at });
  };
  const shared: Scene = { time: 0, manager: new T.Vector3(0, 1.2, 0), heat: 0 };
  for (const d of diners) d.step(0, shared, true);
  waiter.step(0, 0, true);
  works(0, 0);
  for (let dish = 0; dish < dishes; dish++) {
    const of = diners.filter((d) => d.dish === dish);
    if (of.length) many(dinner(town, dish, look.linen), of, (d) => (d.course === "meal" ? d.plate : null));
  }
  many(coffee(), diners, (d) => (d.course === "coffee" ? d.plate : null));
  // At lunch it is mostly water, and in the evening wine or beer.
  const glass = (d: Diner) => {
    const u = (d.own * 13.7) % 1;
    return night ? (u < 0.45 ? 0 : u < 0.75 ? 1 : 2) : u < 0.66 ? 2 : 1;
  };
  const drinks: [number, boolean][] = town === "british" ? [[0x5a1420, true], [0xb8782a, false], [0xb7c8cc, false]] : [[0x5a1420, true], [0xd9c67a, true], [0xb7c8cc, false]];
  drinks.forEach(([colour, stem], i) => {
    const of = diners.filter((d) => glass(d) === i);
    if (of.length) many(drink(colour, stem), of, (d) => (d.course === "coffee" ? null : d.glass));
  });
  many(fork(-1), diners, (d) => d.fork);
  const plate = new T.Mesh(served(town), things);
  plate.matrixAutoUpdate = false;
  plate.frustumCulled = false;
  group.add(plate);
  extra.push(plate.geometry);

  const taken = new Set<Seat>([me, ...diners.map((d) => d.seat)]);
  const month = +setup.hour.date.slice(5, 7);
  const room = await restaurantRoom(
    renderer,
    plan,
    look,
    { name: setup.name, night, fire: night || (town === "british" && (month >= 10 || month <= 4)), taken },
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
  const camera = new T.PerspectiveCamera(50, 1, 0.06, 90);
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
    width = max(1, box.clientWidth);
    height = max(1, box.clientHeight);
    renderer.setSize(width, height, false);
    camera.aspect = width / height;
    cut = true;
  }
  const doorway = plan.floor.from(...plan.entry);
  /** Where somebody stands who comes to a table, and sees the face of `to`. */
  function standing(x: number, z: number, to?: Seat): [number, number] {
    if (!to) return plan.floor.beside(x, z, doorway, 1.9) ?? plan.entry;
    // In front of a face rather than behind a back, and far enough to see the table too
    let best = plan.entry,
      least = Infinity;
    const [s, c] = [sin(to.yaw), cos(to.yaw)];
    for (const far of [0.8, 1.3, 1.8])
      for (const side of [-1.1, -0.5, 0, 0.5, 1.1]) {
        const at = plan.floor.beside(x + s * far + c * side, z + c * far - s * side, doorway, 1);
        if (!at) continue;
        const [dx, dz] = [at[0] - x, at[1] - z],
          turn = Math.abs(turnTo(to.yaw, atan2(dx, dz))),
          cost = Math.abs(hypot(dx, dz) - 1.55) + 0.55 * max(0, turn - 0.5);
        if (cost < least) [best, least] = [at, cost];
      }
    return best;
  }
  const mySpot = standing(plan.mine.x, plan.mine.z);
  let spot: Spot = options.from,
    pace = still ? STILL : PACE,
    cut = true;
  const turned = { yaw: 0, pitch: 0, zoom: 1 };
  const eye = { at: new T.Vector3(), to: new T.Vector3(), fov: 50 },
    wish = { at: new T.Vector3(), to: new T.Vector3(), fov: 50 };
  /** On the way from one place to the next, at the height of the eyes. */
  let trip: { curve: T.CatmullRomCurve3; long: number; gone: number; from: T.Vector3; look: T.Vector3 } | null = null;
  const line = new T.Vector3(),
    p0 = new T.Vector3();
  /** Half an angle across the picture, as the angle from its foot to its top. */
  const wide = (half: number, from: number, to: number) => clamp(T.MathUtils.radToDeg(2 * Math.atan(Math.tan(half) / camera.aspect)), from, to);
  const EYES = 1.62;
  /** Where the feet are. */
  const feet = (s: Spot): [number, number] => {
    if (s === "door") return plan.entry;
    if (s === "table") return mySpot;
    const d = byKey.get(s.key);
    return d ? (d.seat === me || mine?.people.includes(d) ? mySpot : standing(d.seat.x, d.seat.z, d.seat)) : plan.entry;
  };
  // From the door, towards where there is most to see
  const sight = new T.Vector3();
  {
    const all = [plan.mine, ...plan.tables];
    for (const t of all) sight.add(p0.set(t.x, 0, t.z));
    sight.divideScalar(all.length);
    sight.x = lerp(sight.x, -plan.entry[0] * 0.35, 0.5);
    sight.z = lerp(sight.z, -plan.d * 0.55, 0.45);
  }
  function aim() {
    if (spot === "door") {
      wish.at.set(plan.entry[0], 1.72, plan.entry[1] + 0.22);
      wish.to.set(sight.x, 0.98, sight.z);
      wish.fov = wide(0.68, 46, 74);
    } else {
      const key = typeof spot === "object" ? spot.key : undefined,
        who = key ? byKey.get(key) : undefined;
      if (spot === "table" || !who || mine?.people.includes(who)) {
        // On the player's own chair
        const ahead = -0.1;
        wish.at.set(me.x + sin(me.yaw) * ahead, 1.22, me.z + cos(me.yaw) * ahead);
        const people = mine?.people ?? [];
        if (people.length) {
          line.set(0, 0, 0);
          for (const d of people) line.add(d.guest.head);
          line.divideScalar(people.length);
          const talks = people[mine!.speaker];
          if (talks && people.length > 1) line.lerp(talks.guest.head, 0.3);
          wish.to.set(line.x, 1.05, line.z);
          wish.fov = people.length > 1 ? wide(0.7, 48, 68) : wide(0.6, 46, 60);
        } else {
          wish.to.set(me.x + sin(me.yaw) * 2.4, 0.95, me.z + cos(me.yaw) * 2.4);
          wish.fov = wide(0.66, 44, 68);
        }
      } else {
        const [x, z] = feet(spot),
          { head } = who.guest;
        wish.at.set(x, 1.56, z);
        // Mostly the face, and some of the table and of whoever else sits there
        wish.to.set(head.x, head.y - 0.14, head.z).lerp(line.set(who.seat.x + 0.45 * sin(who.seat.yaw), 1, who.seat.z + 0.45 * cos(who.seat.yaw)), 0.3);
        wish.fov = wide(0.46, 38, 56);
      }
    }
    if (turned.yaw || turned.pitch) {
      line.subVectors(wish.to, wish.at);
      const away = line.length(),
        yaw = atan2(line.x, line.z) + turned.yaw,
        pitch = clamp(Math.asin(line.y / away) + turned.pitch, -1.1, 0.7);
      wish.to.set(sin(yaw) * cos(pitch), sin(pitch), cos(yaw) * cos(pitch)).multiplyScalar(away).add(wish.at);
    }
    wish.fov *= turned.zoom;
  }
  const ahead = new T.Vector3();
  function look_(dt: number) {
    aim();
    if (trip && !cut) {
      const { curve: c, long } = trip,
        left = long - trip.gone;
      trip.gone = min(long, trip.gone + dt * 2.1 * min(1, 0.25 + trip.gone / 0.8, 0.2 + left / 0.9));
      const u = trip.gone / long;
      c.getPointAt(u, line);
      c.getTangentAt(min(0.999, u), ahead);
      // Up from the chair at first, and down to the next one in the end
      const k = smoothstep(trip.gone, 0, 0.9),
        end = smoothstep(left, 0, 1.1);
      eye.at.copy(line).setY(EYES + 0.012 * sin(trip.gone * 8.4));
      eye.at.lerp(p0.copy(trip.from), 1 - k).lerp(p0.copy(wish.at), 1 - end);
      // The eyes go ahead of the feet, and to the goal when it is near.
      p0.copy(eye.at).addScaledVector(ahead, 2.2).setY(1.2);
      p0.lerp(wish.to, 1 - smoothstep(left, 0.6, 2.6));
      trip.look.lerp(p0, 1 - exp(-dt * 3.4));
      eye.to.copy(trip.look);
      eye.fov = lerp(eye.fov, lerp(wish.fov, 58, end), 1 - exp(-dt * 3));
      if (left < 0.02) {
        trip = null;
        events.arrived(spot);
      }
    } else {
      const k = cut || still ? 1 : 1 - exp(-dt * 3.4);
      eye.at.lerp(wish.at, k);
      eye.to.lerp(wish.to, k);
      eye.fov = lerp(eye.fov, wish.fov, k);
      trip = null;
    }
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
  const above = new T.Vector3();
  const where = (key: string) => {
    const d = byKey.get(key);
    return d ? pixels(above.copy(d.guest.head).setY(d.guest.head.y + 0.2)) : null;
  };

  // ---------------------------------------------------------- what happens
  let time = 0,
    last = 0,
    clock = 0,
    told = false;
  const views = new Map(diners.map((d) => [d, { time: 0, manager: new T.Vector3(), heat: 0 } as Scene]));
  /** At their table the player is noticed. */
  const visited = () => (typeof spot === "object" && !trip ? byKey.get(spot.key) : undefined);
  function director(c: Party) {
    if (c.mine || c.people.length < 2 || time < c.until) return;
    if (c.speaker >= 0) {
      const merry = random() < 0.3;
      if (merry) c.people.forEach((d, i) => i !== c.speaker && random() < 0.8 && d.guest.react("laugh", time, 0.1 + random() * 0.4, 0.6 + 0.4 * random()));
      else if (random() < 0.5) c.people.forEach((d, i) => i !== c.speaker && random() < 0.5 && d.guest.react("nod", time, random() * 0.5, 0.8));
      c.speaker = -1;
      c.until = time + (merry ? 2.6 : 1.2) + random() * 4;
      return;
    }
    const seconds = 2.2 + random() * 3.8;
    c.speaker = Math.floor(random() * c.people.length);
    c.people[c.speaker].guest.speak(time, seconds);
    c.until = time + seconds;
  }
  function watch(c: Party, d: Diner, i: number) {
    const view = views.get(d)!,
      talker = c.people[c.speaker];
    view.time = time;
    view.asker = undefined;
    d.guest.met = !c.mine && visited() === d;
    if (c.mine || d.guest.met) {
      view.manager.copy(c.mine && spot === "door" && !trip ? line.set(me.x, 1.18, me.z) : eye.at);
      if (c.mine && talker && talker !== d) view.asker = talker.guest.head;
    } else if (talker && talker !== d) view.manager.copy(talker.guest.head);
    else if (c.people.length > 1) {
      const other = c.people[(i ^ 1) < c.people.length && sin(time * 0.21 + i * 2.1) > -0.4 ? i ^ 1 : (i + 2) % c.people.length];
      view.manager.copy((other === d ? c.people[(i + 1) % c.people.length] : other).guest.head);
    } else view.manager.set(d.seat.x + 1.6 * sin(d.seat.yaw + 0.5 * sin(time * 0.13 + d.own * 9)), 0.95, d.seat.z + 1.6 * cos(d.seat.yaw + 0.5 * sin(time * 0.13 + d.own * 9)));
    return view;
  }
  const nothing = new T.Matrix4().makeScale(0, 0, 0);
  function step(dt: number) {
    time += dt;
    for (const c of parties.values()) {
      director(c);
      c.people.forEach((d, i) => d.step(dt, watch(c, d, i), still));
    }
    waiter.step(still ? 0 : dt, time, still);
    works(still ? 0 : dt, still ? 1 : time);
    plate.matrix.copy(waiter.plate);
    for (const { mesh, of, at } of sets) {
      of.forEach((d, i) => mesh.setMatrixAt(i, at(d) ?? nothing));
      mesh.instanceMatrix.needsUpdate = true;
    }
    room.moves(still ? 0 : time);
  }
  function draw(dt: number) {
    renderer.info.reset();
    look_(dt);
    step(dt);
    const tall = height * renderer.getPixelRatio() * 0.91 * camera.projectionMatrix.elements[5];
    for (const { guest, body } of [...diners, waiter, { guest: keeper, body: post }]) body.detail(tall / max(0.5, camera.position.distanceTo(guest.head)));
    // Nobody sees the player's own things from the inside of a head.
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
      clock += max(1, gap - due + 1000 / 60);
      governor.observe(clock, gap < 1000);
      if (governor.overloaded && !told) {
        told = true;
        events.slow();
      }
      resolution();
      draw(clamp(gap / 1000, 0.001, 0.1));
    } catch (e) {
      fail(e);
    }
  }

  // ---------------------------------------------------------- the mouse
  const ray = new T.Raycaster(),
    pointer = new T.Vector2(),
    close = new T.Vector3(),
    foot = new T.Vector3(),
    crown = new T.Vector3();
  function under(e: PointerEvent): string | null {
    const box = canvas.getBoundingClientRect();
    pointer.set(((e.clientX - box.left) / box.width) * 2 - 1, 1 - ((e.clientY - box.top) / box.height) * 2);
    ray.setFromCamera(pointer, camera);
    let best: string | null = null,
      least = Infinity;
    for (const [key, { guest }] of byKey) {
      foot.set(guest.chair.x, 0.5, guest.chair.z);
      const d = Math.sqrt(ray.ray.distanceSqToSegment(foot, crown.copy(guest.head).setY(guest.head.y + 0.1), close)),
        away = close.distanceTo(ray.ray.origin);
      if (d < 0.27 && away < least) [least, best] = [away, key];
    }
    return best;
  }
  let drag: { x: number; y: number; yaw: number; pitch: number; moved: boolean } | null = null,
    over: string | null = null;
  function hover(key: string | null) {
    if (over === key) return;
    over = key;
    canvas.style.cursor = key ? "pointer" : "grab";
    events.hover(key);
  }
  const on = <K extends keyof HTMLElementEventMap>(kind: K, act: (e: HTMLElementEventMap[K]) => void) => canvas.addEventListener(kind, act, { signal: ownStop.signal, passive: false });
  on("pointerdown", (e) => {
    if (e.button) return;
    drag = { x: e.clientX, y: e.clientY, yaw: turned.yaw, pitch: turned.pitch, moved: false };
    canvas.setPointerCapture(e.pointerId);
  });
  on("pointermove", (e) => {
    if (!drag) return hover(under(e));
    const [dx, dy] = [e.clientX - drag.x, e.clientY - drag.y];
    if (!drag.moved && hypot(dx, dy) < 5) return;
    drag.moved = true;
    canvas.style.cursor = "grabbing";
    // The room follows the hand.
    const turn = T.MathUtils.degToRad(camera.fov) / height,
      reach = spot === "door" ? 1.1 : 1.5;
    turned.yaw = clamp(drag.yaw + dx * turn * 1.15, -reach, reach);
    turned.pitch = clamp(drag.pitch + dy * turn, -0.55, 0.45);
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
    turned.zoom = clamp(turned.zoom * exp(e.deltaY * 0.0011), 0.4, 1.15);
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
    /** Walks to the player's table, back to the door, or over to somebody. */
    goTo(next: Spot) {
      const same = typeof next === "object" && typeof spot === "object" ? next.key === spot.key : next === spot;
      Object.assign(turned, { yaw: 0, pitch: 0, zoom: 1 });
      if (same) return;
      const from = feet(spot);
      spot = next;
      const way = plan.floor.way(from, feet(next));
      if (still || !way || way.length < 2) {
        cut ||= still;
        trip = null;
        events.arrived(next);
        return;
      }
      const c = curve(way);
      trip = { curve: c, long: c.getLength(), gone: 0, from: eye.at.clone(), look: eye.to.clone() };
    },
    /** From -1 (cannot stand the manager) to 1 (a friend). */
    feel(key: string, warmth: number) {
      const d = byKey.get(key);
      if (d) d.guest.warmth = warmth;
    },
    react(key: string, kind: Reaction, after = 0, strength = 1) {
      byKey.get(key)?.guest.react(kind, time, after, strength);
    },
    /** Somebody says something of so many seconds. */
    speak(key: string, seconds: number) {
      const d = byKey.get(key),
        party = d && [...parties.values()].find((c) => c.people.includes(d));
      if (!d || !party) return;
      party.people.forEach((o) => o.guest.quiet(time));
      d.guest.speak(time, seconds);
      party.speaker = party.people.indexOf(d);
      party.until = time + seconds;
    },
    hush() {
      for (const c of parties.values()) {
        if (!c.mine && !c.people.includes(visited()!)) continue;
        c.people.forEach((d) => d.guest.quiet(time));
        c.speaker = -1;
        c.until = time + 1.5;
      }
    },
    /** What is on the player's table now. */
    serve(course: Course) {
      for (const d of mine?.people ?? []) d.has(course, time);
    },
    /** The AI writes. It gets more of the graphics card. */
    thinking(on: boolean) {
      if (!still) pace = on ? THINKING : PACE;
    },
    eats: () => serves(town, setup.hour.minute),
    stats: () => ({
      ...{ calls: renderer.info.render.calls, triangles: renderer.info.render.triangles, scale: governor.scale, programs: renderer.info.programs?.length },
      ...{ lamps: room.lamps, people: bodies.length, plan: plan.name },
    }),
    /** For pictures: go on by so many seconds at once. */
    skip(seconds: number) {
      for (let t = 0; t < seconds; t += 0.05) {
        if (trip) look_(0.05);
        step(0.05);
      }
      if (!trip) cut = true;
      draw(0.01);
    },
    dispose,
  };
}
export type RestaurantRoom = NonNullable<Awaited<ReturnType<typeof mountRestaurant>>>;

function curve(way: Way) {
  const points = way.map(([x, z]) => new T.Vector3(x, 0, z));
  // Round the corners a little, but stay near the free way.
  const soft = points.flatMap((p, i) => {
    const [a, b] = [points[i - 1], points[i + 1]];
    if (!a || !b) return [p];
    const cut = (o: T.Vector3) => p.clone().lerp(o, min(0.5, 0.22 / max(0.01, p.distanceTo(o))));
    return [cut(a), cut(b)];
  });
  return new T.CatmullRomCurve3(soft.length > 1 ? soft : [points[0], points[0].clone().addScalar(0.001)], false, "centripetal");
}
