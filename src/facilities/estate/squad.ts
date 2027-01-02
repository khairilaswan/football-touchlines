import * as T from "three";
import type { MatchLook, MatchPlayer } from "../../types";
import { sampleMatch, stageMatch, type Pitch } from "../../screens/career/live/matchFrame";
import { createOfficialsState } from "../../screens/career/live/pitchDraw";
import { freeAthlete, loadAthlete } from "../../screens/career/live/three/athleteModel";
import type { Outfit } from "../../screens/career/live/three/athleteSurface";
import { shirtFronts } from "../../screens/career/live/three/brand";
import { loadBrands } from "../../screens/career/live/three/brandArt";
import { act, hold, type Act } from "../../screens/career/live/three/celebrations";
import { contactShadows } from "../../screens/career/live/three/contactShadows";
import { ballMesh } from "../../screens/career/live/three/pitch";
import { buildPlayers, type Side } from "../../screens/career/live/three/players";
import type { Practice, TrainingGroundView } from "../types";
import { GROUP, LENGTH, rehearse, WIDTH, type Programme, type Role } from "./drills";
import type { Plot } from "./plan";
import { stretch } from "./stretches";
import type { Live, Stage } from "./viewer";

// The real squad on the training pitch, with the bodies of the match view.
// A plan (drills.ts) or the match engine says where everybody is.

export interface Person {
  /** Of the player, or minus that of a member of staff, less a thousand. */
  id: number;
  player?: MatchPlayer;
  look?: MatchLook;
  role: Role;
  wears: "shirt" | "keeper" | "tracksuit" | "staff";
  /** 0 fresh, 1 worn out. */
  tired: number;
  /** -100 to 100. */
  mood: number;
}
/** What to show: a programme, and perhaps a practice match in the middle of it. */
export interface Show {
  programme: Programme;
  people: Person[];
  practice?: Practice;
  /** The coach who referees the practice match. */
  referee?: Person;
}

export type SquadArt = Awaited<ReturnType<typeof loadSquadArt>>;
export async function loadSquadArt(ground: TrainingGroundView, signal: AbortSignal) {
  const sheet = { club_id: ground.club_id, kit: ground.kit },
    { brand } = ground;
  const [athlete, brands] = await Promise.all([
    loadAthlete(signal),
    // A plain shirt is better than none.
    brand ? loadBrands({ home: sheet, away: sheet, visuals: { brands: [brand, brand] } }, signal).catch(() => undefined) : undefined,
  ]);
  return {
    athlete,
    brands,
    dispose: () => freeAthlete(athlete),
  };
}

const dark = "#1a2331";
/** Bibs in the colour that differs most from the training top. */
export function bibColour(shirt: string) {
  const own = new T.Color(shirt).getHSL({ h: 0, s: 0, l: 0 });
  // A grey, white or black shirt has no hue to keep away from.
  const apart = (c: string) => {
    const d = Math.abs(new T.Color(c).getHSL({ h: 0, s: 0, l: 0 }).h - own.h);
    return own.s < 0.15 ? 0 : Math.min(d, 1 - d);
  };
  return ["#ff6a13", "#d6ee2b", "#ff4f9a", "#35b6f2"].reduce((best, c) => (apart(c) > apart(best) + 0.02 ? c : best));
}

/** How he carries himself, on top of what the plan has him do. */
export function bearing(p: Person, t: number, yaw: number): Act {
  const a = act(),
    low = T.MathUtils.clamp((-p.mood - 14) / 40, 0, 1),
    worn = T.MathUtils.clamp((p.tired - 0.35) / 0.5, 0, 1);
  // Everybody looks where he goes or whom he faces. There is no ball to follow.
  a.look = yaw;
  a.watch = 1;
  a.nod = 0.55 * low + 0.16 * worn;
  a.lean = 0.16 * low + 0.13 * worn;
  a.upset = 0.5 * low;
  a.joy = 0;
  if (p.role === "coach" || p.role === "physio") {
    // Hands on the hips for a while, a clap now and then.
    const own = t + 7.3 * (Math.abs(p.id) % 9),
      beat = own % 23,
      rise = (from: number, to: number) => T.MathUtils.smoothstep(beat, from, from + 0.6) * (1 - T.MathUtils.smoothstep(beat, to - 0.6, to));
    const claps = rise(2, 5.2),
      hips = rise(8, 19);
    for (const arm of a.arms) {
      if (claps && p.role === "coach") hold(arm, "clap", claps, 0.5 + 0.5 * Math.cos(own * 15));
      else if (hips) hold(arm, "hip", hips);
    }
  }
  return a;
}

/** Where the pitch of the training ground is: the middle of the plot, a little above the lawn. */
export function placement(plot: Pick<Plot, "x" | "z" | "turn">) {
  return new T.Matrix4()
    .makeRotationY((plot.turn * Math.PI) / 2)
    .setPosition(plot.x, 0.24, plot.z)
    .multiply(new T.Matrix4().makeTranslation(-LENGTH / 2, 0, -WIDTH / 2));
}

const nobody: Side = { starters: [], bench: [], kit_primary: "#ffffff", kit_secondary: "#000000", kit: undefined, captain_id: undefined };
const REFEREE = 22;
/** One group of at most 22, drawn like the two teams of a match. */
interface Cast {
  people: (Person | undefined)[];
  players: ReturnType<typeof buildPlayers>;
  shadow: () => void;
  move(dt: number): void;
}

/** What everybody wears for training. */
export function trainingClothes(ground: TrainingGroundView, fronts: ReturnType<typeof shirtFronts>): Record<Person["wears"] | "bib", Outfit> {
  const top = (shirt: string, trim: string, more: Partial<Outfit> = {}): Outfit => {
    const outfit: Outfit = {
      ...{ shirt, trim, pattern: "plain", shorts: dark, socks: dark, crest: ground.kit.crest, keeper: false, official: false },
      ...more,
    };
    outfit.front = fronts.of(0, outfit, true);
    return outfit;
  };
  const { kit_primary: shirt, kit_secondary: trim, kit } = ground;
  return {
    shirt: top(shirt, trim),
    // A bib leaves the sleeves of the training top free.
    bib: top(bibColour(shirt), shirt, { pattern: "contrast_sleeves" }),
    keeper: top(kit.keeper_primary || "#dda119", kit.keeper_secondary || "#232331", { keeper: true }),
    tracksuit: top(shirt, trim, { tracksuit: true }),
    staff: top(dark, "#e3ecf4", { tracksuit: true }),
  };
}

/** `clock` is the second of the programme to begin at. */
export function mountSquad(stage: Stage, plot: Plot, ground: TrainingGroundView, show: Show, { athlete, brands }: SquadArt, clock = 0) {
  const { budget } = stage;
  // The match code takes the pitch for the world. So the group only stands at its place on the estate while it is drawn.
  const root = new T.Group();
  root.matrixAutoUpdate = false;
  const place = placement(plot),
    inverse = place.clone().invert();
  const fronts = shirtFronts(brands, budget.detail);
  const clothes = trainingClothes(ground, fronts);
  // All sessions are by day.
  const sun = { sun: 1, lamps: 0, direction: new T.Vector3(), places: [] as [number, number, number][] };
  const portraits = new Image();

  function cast(people: (Person | undefined)[], outfit: (slot: number) => Outfit, balls: T.Object3D[], move: (c: Cast) => Cast["move"]): Cast {
    const known = people.filter((p): p is Person => !!p);
    const side: Side = { ...nobody, starters: known.flatMap((p) => p.player ?? []) };
    const looks = Object.fromEntries(known.flatMap((p) => (p.look ? [[p.id, p.look]] : [])));
    const players = buildPlayers(root, side, nobody, portraits, looks, budget, false, athlete, undefined, undefined, undefined, outfit);
    const c: Cast = { people, players, shadow: contactShadows(root, players.models, [], balls, sun as Parameters<typeof contactShadows>[4], stage.shadows), move() {} };
    c.move = move(c);
    return c;
  }
  /** The bodies for a moment of a recording. */
  function sample(pitch: Pitch, data: ArrayLike<number>, track: object, seconds: number) {
    const periods = [{ frame: 0, start_minute: 0, length_minutes: 45 }];
    return sampleMatch(pitch, data, periods, [], seconds * pitch.fps, track)!;
  }

  const casts: Cast[] = [];
  const { people, practice, referee } = show;
  const rehearsal = rehearse(
    show.programme,
    people.map(({ role, tired }) => ({ role, tired })),
  );
  for (let first = 0; first < people.length; first += GROUP) {
    const group = people.slice(first, first + GROUP);
    const { pitch, data, track } = rehearsal.record(
      first,
      Array.from({ length: GROUP }, (_, i) => group[i]?.id ?? 0),
    );
    casts.push(
      cast(
        group,
        (slot) => clothes[group[slot]?.wears ?? "staff"],
        [],
        ({ players }) => {
          const state = createOfficialsState(LENGTH, WIDTH),
            acts = new Map<number, Act>();
          return (dt) => {
            const now = clock % rehearsal.seconds,
              f = sample(pitch, data, track, now);
            const [cx, cz] = rehearsal.centre(now);
            f.coords.forEach((p, i) => {
              const person = group[i];
              if (!p || !person) return;
              // Nobody guards a goal here.
              p.gk = false;
              const watching = (person.role === "coach" || person.role === "watch") && p.speed < 0.5;
              acts.set(i, bearing(person, clock, watching ? Math.atan2(cx - p.xm, cz - p.ym) : Math.PI / 2 - p.angle));
            });
            players.step(f, stageMatch(f, [], [], state), [], dt, acts);
            group.forEach((_, i) => {
              const pose = rehearsal.stretch(first + i, now),
                mesh = players.models[i];
              if (!pose) return;
              stretch(mesh.skeleton.bones, pose, clock * 1.6 + i, players.grips[i]);
              mesh.boundingSphere!.center.copy(mesh.skeleton.bones[0].position);
            });
            for (let i = REFEREE; i < players.models.length; i++) players.models[i].visible = false;
          };
        },
      ),
    );
  }

  const ball = practice && ballMesh(false, ground.club_id);
  if (practice && ball) {
    root.add(ball);
    const { home, away, replay, guests } = practice;
    const known = new Map([...ground.players, ...guests].map((p) => [p.player.id, p]));
    const team: (Person | undefined)[] = [...home.starters, ...away.starters].map((player) => ({
      ...{ id: player.id, player, look: known.get(player.id)?.look, role: "squad", wears: "shirt" },
      ...{ tired: 1 - player.condition, mood: known.get(player.id)?.mood ?? 0 },
    }));
    // The match code numbers the referee so.
    team[REFEREE] = referee && { ...referee, id: -REFEREE };
    const turn = new T.Vector3(),
      from = new T.Vector3();
    casts.push(
      cast(
        team,
        (slot) => (slot >= REFEREE ? clothes.staff : slot % 11 === 0 ? clothes.keeper : slot < 11 ? clothes.shirt : clothes.bib),
        [ball],
        ({ players }) => {
          const state = createOfficialsState(LENGTH, WIDTH),
            seconds = replay.frames.length / replay.frame_len / replay.fps - 0.2;
          let last = -1;
          return (step) => {
            const now = clock % seconds,
              dt = now < last ? -1 : step;
            last = now;
            const f = sampleMatch(replay, replay.frames, replay.periods, [], now * replay.fps, replay)!;
            const acts = new Map<number, Act>();
            team.forEach((p, i) => {
              if (!p || i >= REFEREE || p.mood > -15) return;
              const a = bearing(p, clock, 0);
              // In a game he does watch the ball.
              a.look = a.watch = undefined;
              acts.set(i, a);
            });
            players.step(f, stageMatch(f, [], [], state), [], dt, acts);
            for (let i = team[REFEREE] ? REFEREE + 1 : REFEREE; i < players.models.length; i++) players.models[i].visible = false;
            const held = players.handBall;
            from.copy(ball.position);
            ball.position.set(held?.x ?? f.bm, held?.y ?? f.bz + 0.119, held?.z ?? f.bym);
            turn.set(ball.position.z - from.z, 0, from.x - ball.position.x);
            const roll = turn.length() / 0.119;
            if (!held && dt > 0 && roll > 0 && roll < 12) ball.rotateOnWorldAxis(turn.normalize(), roll);
          };
        },
      ),
    );
  }

  // Shows who is chosen: a ring at his feet and an arrow over his head.
  const mark = new T.Group(),
    ink = new T.MeshBasicMaterial({ color: 0xffd23f, transparent: true, depthWrite: false });
  const ring = new T.Mesh(new T.RingGeometry(0.5, 0.6, 40).rotateX(-Math.PI / 2), ink),
    arrow = new T.Mesh(new T.ConeGeometry(0.1, 0.2, 4).rotateX(Math.PI), ink);
  ring.position.y = 0.03;
  arrow.position.y = 2.2;
  mark.add(ring, arrow);
  mark.visible = false;
  root.add(mark);
  stage.scene.add(root);
  stage.receive(root);

  let playing = true,
    chosen: number | undefined;
  const at = new T.Vector3(),
    near = new T.Vector3();
  /** His pelvis, on the pitch. */
  function find(id: number) {
    for (const { people, players } of casts) {
      const i = people.findIndex((p) => p?.id === id);
      if (i >= 0 && players.models[i].visible) return players.centres[i];
    }
  }
  function pose(dt: number) {
    // The tour also shows the estate at dusk.
    sun.direction.copy(stage.sunWay).transformDirection(inverse);
    root.matrix.identity();
    root.matrixWorld.identity();
    for (const { players } of casts) for (const mesh of players.models) mesh.matrixWorld.identity();
    clock += Math.max(0, dt);
    for (const c of casts) c.move(dt);
    for (const c of casts) c.shadow();
    root.matrix.copy(place);
    root.matrixWorldNeedsUpdate = true;
  }
  pose(-1);

  const eye = { position: new T.Vector3(), projectionMatrix: new T.Matrix4() };
  return {
    step(dt: number) {
      if (!playing) return false;
      // After a pause of the page they go on from where they were.
      pose(Math.min(0.1, Math.max(0.001, dt)));
      return true;
    },
    prepare(camera: T.PerspectiveCamera, height: number) {
      eye.position.copy(camera.position).applyMatrix4(inverse);
      eye.projectionMatrix = camera.projectionMatrix;
      for (const { players } of casts) players.detail(eye, height);
      const where = chosen === undefined ? undefined : find(chosen);
      mark.visible = !!where;
      if (where) mark.position.set(where.x, 0, where.z);
      // Small enough beside him, and still to be seen from afar.
      arrow.scale.setScalar(Math.max(1, eye.position.distanceTo(mark.position) / 22));
    },
    pick(ray: T.Ray, limit = Infinity) {
      const local = ray.clone().applyMatrix4(inverse);
      let best: number | undefined,
        least = limit;
      for (const { people, players } of casts) {
        people.forEach((p, i) => {
          if (!p?.player || !players.models[i].visible) return;
          const { x, y, z } = players.centres[i];
          // From the shins to the head, and never too small for a finger.
          const d = Math.sqrt(local.distanceSqToSegment(at.set(x, 0.3, z), new T.Vector3(x, Math.max(0.5, y + 0.75), z), near)),
            far = near.distanceTo(local.origin);
          if (d < Math.max(0.36, far * 0.012) && far < least) {
            least = far;
            best = p.id;
          }
        });
      }
      return best;
    },
    choose(id: number | undefined) {
      chosen = id;
    },
    play(on: boolean) {
      playing = on;
    },
    /** The second of the programme. */
    time: () => clock,
    /** The one who is chosen, else the ball, else the squad. The free camera goes along with one alone. */
    focus() {
      const one = chosen === undefined ? undefined : find(chosen),
        [x, z, size] = one
          ? [one.x, one.z, 5]
          : ball
            ? [ball.position.x, ball.position.z, 14]
            : [...rehearsal.centre(clock % rehearsal.seconds), 17];
      return { at: new T.Vector3(x, 1.2, z).applyMatrix4(place), size, along: !!one };
    },
    dispose() {
      stage.scene.remove(root);
      fronts.dispose();
      const shared = new Set(athlete.geometries.values());
      root.traverse((o) => {
        if (o instanceof T.SkinnedMesh) o.skeleton.dispose();
        if (!(o instanceof T.Mesh)) return;
        if (!shared.has(o.geometry)) o.geometry.dispose();
        for (const material of [o.material].flat() as T.Material[]) {
          (material.userData.prints as T.Texture | undefined)?.dispose();
          for (const map of Object.values(material)) if (map instanceof T.Texture) map.dispose();
          material.dispose();
        }
      });
    },
  } satisfies Live & Record<string, unknown>;
}
export type Squad = ReturnType<typeof mountSquad>;
