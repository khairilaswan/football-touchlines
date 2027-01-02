import { expect, test } from "bun:test";
import * as T from "three";
import { stageMatch, sampleMatch } from "../../screens/career/live/matchFrame";
import { createOfficialsState } from "../../screens/career/live/pitchDraw";
import type { GroundPlayer, GroundScene, GroundSession, GroundTask, Practice, TrainingGroundView } from "../types";
import { rehearse, round, type Member, type Programme } from "./drills";
import { onNow, showOf } from "./roster";
import { bearing, bibColour, placement, type Person } from "./squad";

const programmes: Programme[] = ["warm_up", "endurance", "speed", "recovery", "beside"];
const squad: Member[] = [
  ...Array.from({ length: 20 }, (_, i): Member => ({ role: "squad", tired: i === 4 ? 0.9 : 0 })),
  ...(["light", "hurt", "hurt", "coach", "coach", "physio"] as const).map((role): Member => ({ role, tired: 0 })),
];
/** Where everybody is, from the recording itself. */
function follow(programme: Programme) {
  const plan = rehearse(programme, squad),
    fine = [0, 22].map((first) => plan.record(first, []).track.fine!);
  return {
    plan,
    samples: plan.seconds * 30,
    at: (i: number, s: number): [number, number] => [0, 1].map((k) => fine[i < 22 ? 0 : 1][s * 47 + 3 + (i % 22) * 2 + k] / 100) as [number, number],
  };
}

test("everybody keeps his distance, and the end of a programme leads into its beginning", () => {
  for (const programme of programmes) {
    const { samples, at } = follow(programme);
    let nearest = Infinity;
    for (let s = 0; s < samples; s += 15) {
      const all = squad.map((_, i) => at(i, s));
      if (programme === "beside") all.splice(0, 20);
      all.forEach((p, i) => all.slice(i + 1).forEach((q) => (nearest = Math.min(nearest, Math.hypot(p[0] - q[0], p[1] - q[1])))));
    }
    expect(nearest, programme).toBeGreaterThan(0.3);
    squad.forEach((_, i) => {
      const [a, b] = [at(i, samples - 1), at(i, 0)];
      expect(Math.hypot(a[0] - b[0], a[1] - b[1]), programme).toBeLessThan(0.4);
    });
  }
});

test("a tired player falls behind on the laps, and the injured stay beside the pitch", () => {
  const { plan, at } = follow("warm_up");
  const path = round(60, 40, 35, 9);
  /** Metres run since the start of the lap. */
  const along = (i: number) => {
    const [x, z] = at(i, 25 * 30);
    let best = 0,
      least = Infinity;
    for (let s = 0; s < path.length; s += 0.5) {
      const [px, pz] = path.at(s),
        d = Math.hypot(px - x, pz - z);
      if (d < least) [best, least] = [s, d];
    }
    return best;
  };
  const others = squad.flatMap((m, i) => (m.role === "squad" && i !== 4 ? [along(i)] : []));
  expect(along(4)).toBeLessThan(Math.min(...others) - 2);
  for (let s = 0; s < plan.seconds * 30; s += 90) {
    for (const i of [21, 22]) expect(at(i, s)[1]).toBeGreaterThan(65);
  }
  expect(plan.stretch(21, 10)?.weight).toBe(1);
});

test("the match view can read a recording", () => {
  const { pitch, data, track } = rehearse("speed", squad).record(0, squad.slice(0, 22).map((_, i) => i + 1));
  const f = sampleMatch(pitch, data, [{ frame: 0, start_minute: 0, length_minutes: 45 }], [], 300, track)!;
  const staged = stageMatch(f, [], [], createOfficialsState(pitch.pitch_length, pitch.pitch_width));
  expect(f.coords.filter(Boolean)).toHaveLength(22);
  expect(staged).toBeTruthy();
});

const player = (id: number, more: Partial<GroundPlayer> = {}, position = "CM") =>
  ({ player: { id, name: "P" + id, natural_position: position, condition: 1 }, look: {}, freshness: "fresh", mood: 0, ...more }) as GroundPlayer;
const session = (scene: GroundScene, start: number, tasks: GroundTask[] = []) =>
  ({ scene, start, tasks: tasks.map((t) => [t, ""]), empty: null }) as unknown as GroundSession;
const ground = (sessions: GroundSession[], minute = 600) =>
  ({
    sessions,
    minute,
    players: [player(1, {}, "GK"), player(2, { freshness: "jaded" }), player(3), player(4), player(5)],
    staff: [
      { id: 9, station: "coach" },
      { id: 8, station: "assistant" },
      { id: 7, station: "physio" },
    ],
  }) as unknown as TrainingGroundView;

test("each player does what the plan and his state say", () => {
  const s = session("ball", 600, ["train", "train", "recover", "physio", "away"]);
  const show = showOf(ground([s]), s)!;
  expect(show.programme).toBe("warm_up");
  expect(show.people.map((p) => [p.id, p.role, p.wears])).toEqual([
    [1, "squad", "keeper"],
    [2, "squad", "shirt"],
    [3, "light", "tracksuit"],
    [4, "hurt", "tracksuit"],
    [-1008, "coach", "staff"],
    [-1009, "coach", "staff"],
    [-1007, "physio", "staff"],
  ]);
  expect(show.people[1].tired).toBeGreaterThan(show.people[0].tired);
  expect(showOf(ground([]), session("indoors", 600))).toBeNull();
});

test("in a practice match the others look on and a coach referees", () => {
  const s = session("match", 600, ["train", "train", "train", "train", "train"]);
  const show = showOf(ground([s]), s, { replay: { slot_players: [1, 2, 3] } } as Practice)!;
  expect(show.programme).toBe("beside");
  expect(show.people.map((p) => p.role)).toEqual(["watch", "watch", "coach"]);
  expect(show.referee?.id).toBe(-1009);
});

test("the view opens with the session that is on, or the next one on the pitch", () => {
  const day = [session("ball", 540), session("indoors", 600), session("recovery", 660)];
  expect([500, 560, 610, 700, 900].map((minute) => onNow(ground(day, minute))?.start)).toEqual([540, 540, 660, 660, 540]);
  // A visit opens with the session that he came for, whatever the time is afterwards.
  expect(onNow(ground(day, 750), 660)?.start).toBe(660);
  expect(onNow(ground(day, 750), 540)?.start).toBe(540);
  // The estate shows only the pitch, and the window the gym too.
  const power = [session("gym", 540), session("speed", 600)];
  expect([onNow(ground(power, 500)), onNow(ground(power, 500), undefined, true)].map((s) => s?.start)).toEqual([600, 540]);
});

test("mood and tiredness show in how somebody carries himself", () => {
  const person = (mood: number, tired: number) => bearing({ id: 1, role: "squad", wears: "shirt", mood, tired } as Person, 0, 0);
  expect(person(-60, 0).nod).toBeGreaterThan(person(0, 0).nod + 0.3);
  expect(person(0, 0.9).lean).toBeGreaterThan(person(0, 0).lean);
  expect(person(40, 0).nod).toBe(0);
});

test("bibs never look like the training top", () => {
  const hue = (c: string) => new T.Color(c).getHSL({ h: 0, s: 0, l: 0 }).h;
  for (const shirt of ["#ff6a13", "#d6ee2b", "#35b6f2", "#e02020", "#0b7a3b"]) {
    const d = Math.abs(hue(bibColour(shirt)) - hue(shirt));
    expect(Math.min(d, 1 - d)).toBeGreaterThan(0.12);
  }
});

test("the pitch lies on its plot, whichever way that is turned", () => {
  for (const turn of [0, 1, 2, 3]) {
    const place = placement({ x: 80, z: -50, turn } as Parameters<typeof placement>[0]);
    expect(new T.Vector3(50, 0, 32.5).applyMatrix4(place).distanceTo(new T.Vector3(80, 0.24, -50))).toBeLessThan(1e-6);
  }
});
