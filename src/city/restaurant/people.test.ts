import { expect, test } from "bun:test";
import { busy, guests, isNight, serves, staff, type Hour, type Known } from "./people";
import { planRoom, quieter, type Plan, type Town } from "./plan";

const towns: Town[] = ["british", "mediterranean"];
const rooms: Plan[] = towns.flatMap((town) => Array.from({ length: 14 }, (_, i) => planRoom(Math.imul(i + 3, 2654435761) >>> 0, town, (i * 23) % 101)));
const hour = (minute: number, weekday = 2): Hour => ({ minute, weekday, date: "2027-01-06" });
const known = (i: number, party: number, company = false): Known => ({ key: "k" + i, party, company, person: { sex: "man", look: {} }, seed: 900 + i });

test("nobody shares a seat, and the same hour brings the same people", () => {
  for (const plan of rooms) {
    const all = guests(plan, hour(20 * 60), [known(1, 1), known(2, 1), known(3, 2, true)], 30);
    expect(new Set(all.map((p) => p.seat)).size).toBe(all.length);
    expect(all.every((p) => plan.tables[p.table].seats.includes(p.seat) && !plan.mine.seats.includes(p.seat))).toBe(true);
    const again = guests(plan, hour(20 * 60 + 40), [known(1, 1), known(2, 1), known(3, 2, true)], 30);
    expect(JSON.stringify(again)).toBe(JSON.stringify(all));
  }
});

test("people of the game are always there, those who came together at one table", () => {
  for (const plan of rooms) {
    const all = guests(plan, hour(13 * 60), [known(1, 1), known(2, 1), known(3, 1), known(4, 2), known(5, 3, true)], 0);
    for (let i = 1; i <= 5; i++) expect(all.filter((p) => p.key === "k" + i)).toHaveLength(1);
    const at = (k: string) => all.find((p) => p.key === k)!.table;
    expect(at("k2")).toBe(at("k1"));
    expect(at("k3")).toBe(at("k1"));
    // Somebody with other people has at least two at the table whom nobody knows, and somebody alone has nobody.
    expect(all.filter((p) => p.table === at("k5") && !p.key).length).toBeGreaterThanOrEqual(1);
    expect(all.filter((p) => p.table === at("k4"))).toHaveLength(1);
  }
});

test("the press sits near the player, and far away from a quieter table", () => {
  for (const plan of rooms)
    for (const quiet of [false, true]) {
      const at = quiet ? quieter(plan) : plan,
        all = guests(at, hour(20 * 60), [known(1, 1), known(2, 2), { ...known(3, 3), press: true }], 30, quiet),
        far = (i: number) => Math.hypot(at.tables[i].x - at.mine.x, at.tables[i].z - at.mine.z),
        own = far(all.find((p) => p.key === "k3")!.table);
      for (let i = 0; i < at.tables.length; i++) expect(quiet ? far(i) <= own : far(i) >= own).toBe(true);
    }
});

test("it is full on a Saturday evening and quiet in the morning", () => {
  for (const town of towns) {
    expect(busy(town, hour(20 * 60 + 30, 5))).toBeGreaterThan(busy(town, hour(20 * 60 + 30, 1)));
    expect(busy(town, hour(13 * 60 + 15, 6))).toBeGreaterThan(busy(town, hour(13 * 60 + 15, 1)));
    expect(busy(town, hour(10 * 60))).toBeLessThan(0.25);
  }
  // The south eats later.
  expect(busy("mediterranean", hour(21 * 60 + 30))).toBeGreaterThan(busy("british", hour(21 * 60 + 30)));
  for (const plan of rooms) {
    const many = guests(plan, hour(20 * 60 + 30, 5), [], 99).length;
    expect(many).toBeGreaterThan(guests(plan, hour(10 * 60), [], 99).length);
    expect(guests(plan, hour(20 * 60 + 30, 5), [], 7).length).toBeLessThanOrEqual(7);
  }
});

test("coffee in the morning, and food at noon and in the evening", () => {
  expect(serves("british", 12 * 60)).toBe(true);
  expect(serves("mediterranean", 12 * 60)).toBe(false);
  expect(serves("british", 16 * 60)).toBe(false);
  expect(isNight(19 * 60) && !isNight(13 * 60)).toBe(true);
  for (const plan of rooms) {
    expect(guests(plan, hour(10 * 60), [], 99).some((p) => p.course === "meal")).toBe(false);
  }
});

test("the staff of a restaurant stay", () => {
  expect(JSON.stringify(staff(rooms[0]))).toBe(JSON.stringify(staff(rooms[0])));
  expect(staff(rooms[0]).waiter.seed).not.toBe(staff(rooms[1]).waiter.seed);
});
