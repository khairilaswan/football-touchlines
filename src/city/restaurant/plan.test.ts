import { expect, test } from "bun:test";
import { Floor, footprint, ground, planRoom, quieter, stretches, townOf, variants, type Plan, type Town } from "./plan";

const towns: Town[] = ["british", "mediterranean"];
const made = new Map<string, Plan>();
const one = (town: Town, i: number) => {
  const key = town + i;
  if (!made.has(key)) made.set(key, planRoom(Math.imul(i + 1, 2654435761) >>> 0, town, (i * 37) % 101));
  return made.get(key)!;
};
const many = (town: Town, n = 100): Plan[] => Array.from({ length: n }, (_, i) => one(town, i));
type Rect = ReturnType<typeof ground>;
const touch = (a: Rect, b: Rect) => a[0] < b[2] - 0.001 && b[0] < a[2] - 0.001 && a[1] < b[3] - 0.001 && b[1] < a[3] - 0.001;

test("a restaurant is the same when the player comes back, and its table grows with the company", () => {
  for (const town of towns)
    for (const seed of [1, 99, 123456789, 4294967295]) {
      const strip = ({ floor, mine, ...rest }: Plan) => JSON.stringify(rest);
      expect(strip(planRoom(seed, town, 50))).toBe(strip(planRoom(seed, town, 50)));
      expect(strip(planRoom(seed, town, 50, 2))).toBe(strip(planRoom(seed, town, 50, 1)));
      expect(planRoom(seed, town, 50, 2).mine.seats).toHaveLength(4);
      expect(planRoom(seed, town, 50, 1).mine.seats).toHaveLength(2);
    }
});

test("restaurants differ from each other", () => {
  for (const town of towns) {
    const all = many(town);
    expect(new Set(all.map((p) => p.name)).size).toBe(variants(town));
    expect(new Set(all.map((p) => [p.name, p.door > 0, p.tables.map((t) => t.kind).join()].join("|"))).size).toBeGreaterThan(40);
    expect(new Set(all.map((p) => p.door > 0)).size).toBe(2);
  }
});

test("nothing stands in anything else, and there are enough tables", () => {
  for (const town of towns)
    for (const p of many(town)) {
      const say = `${p.name} ${p.seed}`,
        // A bench belongs to the tables before it, and a pillar stands between them.
        hard = p.features.filter((f) => !["bench", "booths"].includes(f.kind)).map((f) => ground(p, f)),
        sets = [p.mine, ...p.tables].map(footprint);
      hard.forEach((a, i) => hard.slice(i + 1).forEach((b) => expect([say, touch(a, b)]).toEqual([say, false])));
      sets.forEach((a, i) => {
        for (const [x0, z0, x1, z1] of a) expect([say, i, x0 > -p.w && x1 < p.w && z0 > -p.d && z1 < p.d]).toEqual([say, i, true]);
        for (const r of a) for (const h of hard) expect([say, i, touch(r, h)]).toEqual([say, i, false]);
        for (const b of sets.slice(i + 1)) expect([say, i, a.some((r) => b.some((q) => touch(r, q)))]).toEqual([say, i, false]);
      });
      const seats = p.tables.reduce((n, t) => n + t.seats.length, 0);
      expect([say, seats >= 14]).toEqual([say, true]);
      // Windows and doors do not run into each other or off the wall.
      for (const h of p.holes) expect([say, Math.abs(h.c) + h.width / 2 < (h.wall === "n" || h.wall === "s" ? p.w : p.d) - 0.1]).toEqual([say, true]);
      const street = [...p.holes.filter((h) => h.wall === "s").map((h) => [h.c, h.width]), [p.door, 1]].sort((a, b) => a[0] - b[0]);
      street.slice(1).forEach(([c, width], i) => expect([say, c - width / 2 > street[i][0] + street[i][1] / 2]).toEqual([say, true]));
    }
});

test("somebody can walk from the door to every table, to the counter and to the back", () => {
  for (const town of towns)
    for (const p of many(town, 60)) {
      const goals: [number, number][] = [p.pass, ...[p.mine, ...p.tables].map((t): [number, number] => [t.x, t.z])],
        far = p.floor.from(...p.entry);
      for (const [x, z] of goals) {
        const at = p.floor.beside(x, z, far)!;
        expect([p.name, p.seed, !!at]).toEqual([p.name, p.seed, true]);
        const way = p.floor.way(p.entry, at)!;
        expect(Math.hypot(way[way.length - 1][0] - at[0], way[way.length - 1][1] - at[1])).toBeLessThan(0.15);
        way.slice(1).forEach((b, i) => expect([p.name, p.seed, p.floor.sees(way[i], b, 0.17)]).toEqual([p.name, p.seed, true]));
      }
    }
});

test("the player sits across from the guest", () => {
  for (const town of towns)
    for (const p of many(town, 30)) {
      const [me, guest] = p.mine.seats;
      expect(Math.hypot(me.x - guest.x, me.z - guest.z)).toBeGreaterThan(1.2);
      expect(Math.cos(me.yaw - guest.yaw)).toBeCloseTo(-1);
      // The chair faces the table.
      expect((p.mine.x - guest.x) * Math.sin(guest.yaw) + (p.mine.z - guest.z) * Math.cos(guest.yaw)).toBeGreaterThan(0.5);
      expect(guest.bench).toBe(false);
    }
});

test("pictures hang where the wall is free", () => {
  for (const town of towns)
    for (const p of many(town, 40)) {
      let wide = 0;
      for (const wall of ["n", "e", "s", "w"] as const)
        for (const [from, to] of stretches(p, wall)) {
          expect(to).toBeGreaterThan(from);
          wide += to - from;
          for (const h of p.holes.filter((h) => h.wall === wall)) expect(h.c + h.width / 2 <= from || h.c - h.width / 2 >= to).toBe(true);
        }
      expect(wide).toBeGreaterThan(3);
    }
});

test("a quieter table is another one, far from the first, and the room stays as it is", () => {
  for (const town of towns)
    for (let i = 0; i < 40; i++)
      for (const guests of [1, 3]) {
        const first = planRoom(Math.imul(i + 1, 2654435761) >>> 0, town, (i * 37) % 101, guests),
          next = quieter(first);
        expect(next.mine.seats.length).toBeGreaterThanOrEqual(guests > 1 ? 4 : 2);
        expect(Math.hypot(next.mine.x - first.mine.x, next.mine.z - first.mine.z)).toBeGreaterThan(1.5);
        const places = ({ mine, tables }: Plan) => [mine, ...tables].map((t) => [t.kind, t.x, t.z].join()).sort();
        expect(places(next)).toEqual(places(first));
        // The guest is still across from the player.
        const [me, guest] = next.mine.seats;
        expect(Math.cos(me.yaw - guest.yaw)).toBeCloseTo(-1);
        expect(next.floor.beside(next.mine.x, next.mine.z, next.floor.from(...next.entry), 1.9)).not.toBeNull();
      }
});

test("a way around a wall of tables", () => {
  const floor = new Floor(3, 3, [[-3, -0.3, 2, 0.3]]),
    way = floor.way([-2, -2], [-2, 2])!;
  expect(way.some(([x]) => x > 2.1)).toBe(true);
  expect(new Floor(3, 3, [[-3, -0.3, 3, 0.3]]).way([-2, -2], [-2, 2])).toBeNull();
});

test("every town style has a restaurant", () => {
  expect(townOf("nordic")).toBe("british");
  expect(townOf("latin")).toBe("mediterranean");
});
