import { expect, test } from "bun:test";
import { plates, seating } from "./seats";

const men = (n: number, from = 1) => Array.from({ length: n }, (_, i) => from + i);

test("the eleven sit side by side around the wall that the manager faces", () => {
  const seats = seating(men(11), men(7, 12));
  expect(seats.map((s) => s.id)).toEqual(men(18));
  expect(new Set(seats.map((s) => s.place)).size).toBe(18);
  const wall = seats.slice(0, 11).filter((s) => s.yaw === 0);
  expect(wall.length).toBe(8);
  // From his left to his right in the order of the team sheet.
  expect(wall.map((s) => s.x)).toEqual(wall.map((s) => s.x).sort((a, b) => a - b));
  // Everybody looks into the room.
  for (const { x, z, yaw } of seats) expect(x * Math.sin(yaw) + z * Math.cos(yaw)).toBeLessThan(0);
});

test("nobody sits on another man, however many there are", () => {
  for (const [first, subs] of [[11, 0], [11, 7], [11, 9], [11, 12], [11, 15], [7, 3], [0, 0]]) {
    const seats = seating(men(first), men(subs, 100));
    expect(seats.length).toBe(first + subs);
    seats.forEach((a, i) => {
      for (const b of seats.slice(i + 1)) expect(Math.hypot(a.x - b.x, a.z - b.z)).toBeGreaterThan(0.5);
    });
  }
});

test("a short team sits in the middle", () => {
  const seats = seating(men(9), []),
    full = seating(men(11), []).map((s) => s.place);
  expect(seats.map((s) => s.place)).toEqual(full.slice(1, 10));
});

test("each plate has the number of the man below it", () => {
  const seats = seating([7, 8], [9]),
    all = plates(seats, (id) => (id === 8 ? undefined : id + 20));
  expect(all.length).toBe(18);
  expect(all[seats[0].place - 1]).toBe("27");
  expect(all[seats[1].place - 1]).toBe("");
  expect(all.filter(Boolean).sort()).toEqual(["27", "29"]);
});
