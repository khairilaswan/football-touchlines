import { expect, test } from "bun:test";
import { spread } from "./canteen";
import { BIG, COUNTER, latecomers, ROOM, settings, SMALL, type Setting } from "./plan";

const table = (n: number, more = {}) => ({ seats: Array.from({ length: n }, (_, i) => i + 1), staff: false, alone: false, ...more });
const day = [table(5), table(6), table(4), table(6), table(3), table(2), table(1, { alone: true }), table(1, { alone: true }), table(1, { alone: true }), table(6, { staff: true })];
const chairs = (s: Setting) => [...s.chairs, ...s.free, s.mine];

test("everybody has a chair of his own, and it is inside the room", () => {
  const all = settings(day);
  day.forEach((t, i) => expect(all.find((s) => s.table === i)?.chairs.length).toBe(t.seats.length));
  const every = all.flatMap(chairs);
  every.forEach((a, i) => {
    expect(Math.abs(a.x)).toBeLessThan(ROOM.w - 0.3);
    expect(Math.abs(a.z)).toBeLessThan(ROOM.d - 0.25);
    expect(a.z > COUNTER.front + 1 || (a.x > COUNTER.right + 1 && a.z > COUNTER.front + 0.3)).toBe(true);
    every.slice(i + 1).forEach((b) => expect(Math.hypot(a.x - b.x, a.z - b.z)).toBeGreaterThan(0.5));
  });
});

test("who eats alone sits at a small table, and the staff have theirs", () => {
  const all = settings(day);
  day.forEach((t, i) => expect(all.find((s) => s.table === i)!.small).toBe(t.alone));
  // A quiet day: no small tables, and nobody is lost.
  expect(settings([table(4)]).filter((s) => s.small)).toHaveLength(0);
});

test("latecomers walk around the tables, and end at their own chairs", () => {
  const all = settings(day);
  for (let seed = 1; seed < 40; seed++) {
    const late = latecomers(all, 3, seed);
    expect(late).toHaveLength(3);
    expect(new Set(late.map((l) => l.setting)).size).toBe(3);
    for (const { way, setting, seat } of late) {
      const chair = all[setting].chairs[seat],
        end = way[way.length - 1];
      expect(Math.hypot(end[0] - chair.x, end[1] - chair.z)).toBeLessThan(0.05);
      way.slice(1).forEach(([x, z], i) => {
        for (let t = 0; t <= 1; t += 0.05) {
          const [px, pz] = [way[i][0] + (x - way[i][0]) * t, way[i][1] + (z - way[i][1]) * t];
          for (const s of all) {
            const size = s.small ? SMALL : BIG,
              own = s === all[setting] ? 0.02 : 0.2;
            expect(Math.abs(px - s.x) > size.width / 2 + own || Math.abs(pz - s.z) > size.long / 2 + own).toBe(true);
          }
        }
      });
    }
  }
});

test("names of tables that stand behind each other do not overlap", () => {
  const names = [80, 80, 80, 80].map((offsetWidth) => ({ offsetWidth }) as HTMLElement);
  expect(spread([[100, 200], [120, 190], [400, 195], null], names, 30)).toEqual([[100, 200], [120, 170], [400, 195], null]);
});
