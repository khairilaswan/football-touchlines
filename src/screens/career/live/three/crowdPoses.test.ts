import { expect, test } from "bun:test";
import { LOOKS, unlike } from "./crowdPoses";
import { randomStream } from "./surfaces";

// What each picture on `crowd.webp` shows, row by row.
const calm = [3, 6, 7, 10, 13, 17, 19];
const clasped = [8, 14, 16, 20, 22]; // hands together and a quiet face, so they also pass for watching
const clapping = [0, 2, 5, 11, 23, ...clasped];
const fists = [4, 21];
const raised = [1, 9, 15, 18];
const picture = (look: number) => look % 32;

test("far fans watch, clap and celebrate with a picture that shows it", () => {
  expect(LOOKS).toHaveLength(24);
  for (const [watch, clap, celebrate] of LOOKS) {
    expect([...calm, ...clasped]).toContain(picture(watch));
    expect([...clapping, ...fists]).toContain(picture(clap));
    expect([...raised, ...fists, 2, 14]).toContain(picture(celebrate));
  }
});

test("nobody holds their head but in despair, and only a few do then", () => {
  expect(LOOKS.flatMap((looks) => looks.slice(0, 3)).map(picture)).not.toContain(12);
  const heads = LOOKS.filter((looks) => picture(looks[3]) === 12);
  expect(heads.length).toBeGreaterThan(1);
  expect(heads.length).toBeLessThan(6);
});

test("no picture fills a pose for more than a quarter of the crowd", () => {
  for (const pose of [0, 1, 2]) {
    const uses = new Map<number, number>();
    for (const looks of LOOKS) uses.set(picture(looks[pose]), (uses.get(picture(looks[pose])) ?? 0) + 1);
    expect(Math.max(...uses.values())).toBeLessThanOrEqual(6);
  }
});

test("neighbours never look like twins, and everybody still gets a seat", () => {
  const noise = randomStream(7);
  const seen = new Set<number>();
  let previous = -1;
  for (let i = 0; i < 4000; i++) {
    const fan = unlike(Math.floor(noise() * 24), previous, noise);
    if (previous >= 0) {
      expect(fan % 12).not.toBe(previous % 12);
      LOOKS[fan].forEach((look, pose) => expect(look).not.toBe(LOOKS[previous][pose]));
    }
    seen.add((previous = fan));
  }
  expect(seen.size).toBe(24);
});
