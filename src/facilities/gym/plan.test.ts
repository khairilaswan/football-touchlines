import { expect, test } from "bun:test";
import type { GroundSession, GroundTask, TrainingGroundView } from "../types";
import { cast, flat, gymPlan, sights, viewOf, within, type Station } from "./plan";

const plans = [1, 2, 3, 4, 5].map(gymPlan);
const players = (n: number) => Array.from({ length: n }, (_, i) => ({ player: { id: i + 1, name: "P" + i, natural_position: i % 9 ? "CM" : "GK", condition: 0.9 }, look: {} }));
const staff = [
  { id: 7, station: "physio" },
  { id: 8, station: "assistant" },
  { id: 9, station: "coach" },
  { id: 10, station: "doctor" },
];
const ground = (n: number) => ({ date: "2026-08-04", players: players(n), staff }) as unknown as TrainingGroundView;
const session = (tasks: GroundTask[], start = 540) => ({ start, tasks: tasks.map((t) => [t, ""]) }) as unknown as GroundSession;
const all = (n: number, task: GroundTask): GroundTask[] => Array(n).fill(task);
const far = (a: Station, b: Station) => Math.hypot(a.x - b.x, a.z - b.z);

test("everything and everybody fits into the room", () => {
  for (const { level, size, fixtures, work, light, care, physios, coaches } of plans) {
    for (const { kind, x, z, yaw, size: s } of fixtures) {
      const [fw, fd] = Math.abs(Math.sin(yaw)) > 0.5 ? [s[1], s[0]] : s;
      expect([level, kind, Math.abs(x) + fw / 2 <= size.w, Math.abs(z) + fd / 2 <= size.d]).toEqual([level, kind, true, true]);
    }
    for (const s of [...work, ...light, ...care, ...physios, ...coaches]) expect([level, s.move, Math.abs(s.x) < size.w - 0.3, Math.abs(s.z) < size.d - 0.3]).toEqual([level, s.move, true, true]);
  }
});

test("machines stand apart from each other", () => {
  for (const { level, fixtures } of plans)
    fixtures.forEach((f, i) =>
      fixtures.slice(i + 1).forEach((o) => {
        const [aw, ad] = Math.abs(Math.sin(f.yaw)) > 0.5 ? [f.size[1], f.size[0]] : f.size,
          [bw, bd] = Math.abs(Math.sin(o.yaw)) > 0.5 ? [o.size[1], o.size[0]] : o.size;
        if (f.kind === "turf") return;
        const apart = Math.abs(f.x - o.x) >= (aw + bw) / 2 - 0.01 || Math.abs(f.z - o.z) >= (ad + bd) / 2 - 0.01;
        expect([level, f.kind, o.kind, apart]).toEqual([level, f.kind, o.kind, true]);
      }),
    );
});

test("nobody stands in a machine of somebody else, or in another player", () => {
  const own: Partial<Record<Station["move"], string[]>> = { squat: ["rack"], deadlift: ["platform"], bench: ["bench"], spot: ["bench"], bike: ["bike"], row: ["rower"], pulldown: ["tower"], stretch: ["mat"], table: ["table"], treat: ["table"] };
  for (const { level, fixtures, work, coaches, physios } of plans) {
    const people = [...work, ...physios, ...coaches];
    for (const s of people) {
      const hit = fixtures.filter((f) => within(f, s) && !own[s.move]?.includes(f.kind) && !flat.includes(f.kind));
      expect([level, s.move, hit.map((f) => f.kind)]).toEqual([level, s.move, []]);
    }
    people.forEach((a, i) => people.slice(i + 1).forEach((b) => expect([level, a.move, b.move, far(a, b) > 0.8]).toEqual([level, a.move, b.move, true])));
  }
});

test("a better gym has more places, and the pool comes with level 4", () => {
  const places = plans.map((p) => p.work.length);
  expect(places).toEqual([...places].sort((a, b) => a - b));
  expect(places[0]).toBeGreaterThanOrEqual(12);
  expect(places[3]).toBeGreaterThanOrEqual(26);
  expect(plans.map((p) => p.fixtures.filter((f) => f.kind === "pool").length)).toEqual([0, 0, 0, 1, 1]);
  expect(plans.map((p) => p.fixtures.filter((f) => f.kind === "tub").length)).toEqual([0, 0, 2, 0, 0]);
});

test("each player has one place, and the hurt ones are with the physio", () => {
  const tasks: GroundTask[] = ["physio", "recover", "away", "physio", ...all(20, "train")];
  const guests = cast(plans[3], ground(24), session(tasks));
  expect(new Set(guests.map((g) => g.id)).size).toBe(guests.length);
  guests.forEach((a, i) => guests.slice(i + 1).forEach((b) => expect(far(a.station, b.station)).toBeGreaterThan(0.6)));
  const at = (id: number) => guests.find((g) => g.id === id)?.station.move;
  expect([at(1), at(4), at(2), at(3)]).toEqual(["table", "table", "bike", undefined]);
  // The physio is there, and so are the two who lead. The doctor has nothing to do.
  expect(guests.filter((g) => !g.player).map((g) => [g.id, g.station.move])).toEqual([[-1007, "treat"], [-1008, "lead"], [-1009, "lead"]]);
  expect(guests.filter((g) => g.task === "train").length).toBe(20);
  // Nobody helps at an empty bench.
  for (const g of guests.filter((g) => g.station.move === "spot")) expect(guests.some((o) => o.station.move === "bench" && o.station.x === g.station.x)).toBe(true);
});

test("with nobody hurt the physio is not there, and a full small gym overflows quietly", () => {
  const guests = cast(plans[0], ground(40), session(all(40, "train")));
  expect(guests.some((g) => g.id === -1007)).toBe(false);
  expect(guests.filter((g) => g.player).length).toBe(plans[0].work.length);
});

test("another day begins with other exercises", () => {
  const who = (start: number) => cast(plans[2], ground(20), session(all(20, "train"), start)).map((g) => g.id + g.station.move);
  expect(who(540)).toEqual(who(540));
  expect(who(540)).not.toEqual(who(600));
});

test("the eye is always inside the room", () => {
  for (const plan of plans) {
    const guests = cast(plan, ground(25), session(["physio", ...all(24, "train")]));
    for (const { at } of sights(plan, guests)) expect([Math.abs(at[0]) < plan.size.w - 0.1, at[1] < plan.size.h, Math.abs(at[2]) < plan.size.d - 0.1]).toEqual([true, true, true]);
    for (const g of guests) {
      const eye = viewOf(plan, guests, g);
      expect([Math.abs(eye.x) < plan.size.w, Math.abs(eye.z) < plan.size.d]).toEqual([true, true]);
      expect(Math.hypot(eye.x - g.station.x, eye.z - g.station.z)).toBeGreaterThan(1.5);
    }
  }
});
