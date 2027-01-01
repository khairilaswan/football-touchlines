import { expect, test } from "bun:test";
import type { Turn } from "../../types";
import { aboutRoom, attendance, beats, CHAIRS, crowd, fondness, GUEST, isWoman, MANAGER, officerAt, openingPressView, photographers, roomCues, savedPressView, spoken, TABLE, takes, televisions, tension, whoSays } from "./plan";

const reporters = [
  { id: 7, name: "Gareth Poole", medium: "Newspaper" },
  { id: 8, name: "Sofia Brandt", medium: "TV" },
  { id: 9, name: "Ray Dunn", medium: "Fan site" },
  { id: 10, name: "Ivan Petit", medium: "Radio" },
  { id: 11, name: "Tom Ashby", medium: "Online" },
  { id: 12, name: "Luis Prado", medium: "Newspaper" },
];
const face = () => ({ skin_tone: 2, hair_style: "Short crop" });
const turn = (t: Partial<Turn>) => ({ user: false, text: "", tone: null, speaker: null, ...t }) as Turn;

test("everybody has a place of their own, and the reporters of the game sit in front", () => {
  for (const reputation of [1, 30, 55, 70, 100]) {
    for (let seed = 0; seed < 40; seed++) {
      const all = attendance(reporters, face, { reputation, seed });
      expect(new Set(all.map((a) => `${a.chair.x} ${a.chair.z}`)).size).toBe(all.length);
      expect(all.length).toBe(reporters.length + crowd(reputation));
      expect(all.slice(0, 6).map((a) => a.reporter)).toEqual([0, 1, 2, 3, 4, 5]);
      expect(Math.min(...all.slice(0, 6).map((a) => a.chair.z))).toBeGreaterThanOrEqual(CHAIRS[6].z);
      expect(all.slice(6).every((a) => a.reporter === undefined)).toBe(true);
      expect(all.filter((a) => a.job === "camera").length).toBeLessThanOrEqual(photographers(reputation));
    }
  }
});

test("the same conference looks the same when it is opened again", () => {
  const one = attendance(reporters, face, { reputation: 60, seed: 5 });
  expect(attendance(reporters, face, { reputation: 60, seed: 5 })).toEqual(one);
  // A reporter keeps face and sex at the next one.
  const next = attendance(reporters, face, { reputation: 60, seed: 6 });
  expect(next.slice(0, 6).map((a) => [a.person.seed, a.person.sex])).toEqual(one.slice(0, 6).map((a) => [a.person.seed, a.person.sex]));
});

test("a slow PC gets fewer strangers, never fewer reporters", () => {
  const all = attendance(reporters, face, { reputation: 100, seed: 3, most: 4 });
  expect(all.length).toBe(10);
  expect(attendance(reporters.slice(0, 3), face, { reputation: 1, seed: 3, most: 0 }).length).toBe(3);
});

test("a big club draws more of the press", () => {
  for (const count of [crowd, photographers, televisions]) {
    for (let r = 2; r <= 100; r++) expect(count(r)).toBeGreaterThanOrEqual(count(r - 1));
    expect(count(100)).toBeGreaterThan(count(1));
  }
  // Everybody who can come has a place.
  expect(attendance(reporters, face, { reputation: 100, seed: 1 }).length).toBe(6 + crowd(100));
});

test("a reporter with a woman's name is a woman, with hair to match", () => {
  expect(isWoman("Sofia Brandt")).toBe(true);
  expect(isWoman(" Emma  Stone")).toBe(true);
  expect(isWoman("Gareth Poole")).toBe(false);
  expect(isWoman("Andrew Anna")).toBe(false);
  const all = attendance(reporters, face, { reputation: 50, seed: 2 });
  expect(all[1].person.sex).toBe("woman");
  expect(all[1].person.look.hair_style).not.toBe("Short crop");
  expect(all[0].person).toMatchObject({ sex: "man", look: { hair_style: "Short crop" } });
});

test("women are among the strangers", () => {
  const strangers = Array.from({ length: 60 }, (_, seed) => attendance([], face, { reputation: 90, seed })).flat();
  const share = strangers.filter((a) => a.person.sex === "woman").length / strangers.length;
  expect(share).toBeGreaterThan(0.35);
  expect(share).toBeLessThan(0.55);
});

test("hardly anybody wears what the one in the next chair wears", () => {
  const look = (a: ReturnType<typeof attendance>[number]) => `${a.person.top.kind} ${a.person.top.colour}`;
  let same = 0,
    pairs = 0;
  for (let seed = 0; seed < 60; seed++) {
    const all = attendance(reporters, face, { reputation: 80, seed });
    for (const a of all)
      for (const b of all)
        if (a !== b && a.chair.z === b.chair.z && b.chair.x > a.chair.x && b.chair.x - a.chair.x < 0.7) {
          pairs++;
          same += Number(look(a) === look(b));
        }
  }
  expect(pairs).toBeGreaterThan(300);
  expect(same / pairs).toBeLessThan(0.02);
});

test("mood runs from relaxed to hostile, and from cold to friendly", () => {
  expect(tension(-10)).toBe(0);
  expect(tension(10)).toBe(1);
  expect(tension(4)).toBeGreaterThan(tension(0));
  expect(fondness(-10)).toBe(-1);
  expect(fondness(0)).toBe(0);
  expect(fondness(10)).toBe(1);
});

test("the room does what the game says about it", () => {
  const kinds = (line: string) => roomCues(line).map((c) => c.kind);
  expect(kinds("The room laughs.")).toContain("laugh");
  expect(kinds("Cameras flash.")).toContain("flash");
  expect(kinds("Pens scribble.")).toContain("scribble");
  expect(kinds("Nothing special.")).toEqual([]);
  // Without a word about the room, the change of mood tells.
  expect(takes(["The room laughs."], 5)).toEqual(roomCues("The room laughs."));
  expect(takes([], 3).some((c) => c.kind === "mutter")).toBe(true);
  expect(takes([], -2).some((c) => c.kind === "nod")).toBe(true);
  expect(takes([], 0).length).toBeGreaterThan(0);
});

test("only new lines about the room count", () => {
  const turns = [turn({ tone: "room", text: "old" }), turn({ user: true, tone: "room", text: "mine" }), turn({ tone: "room", text: "new" }), turn({ tone: "room", text: "named", speaker: "Ray Dunn" }), turn({ text: "question" })];
  expect(aboutRoom(turns, 1)).toEqual(["new"]);
});

test("a line belongs to whoever says it", () => {
  expect(whoSays(turn({ user: true }), reporters, 2)).toBe("manager");
  expect(whoSays(turn({ speaker: "Sofia Brandt · Channel 9" }), reporters, 2)).toBe(1);
  expect(whoSays(turn({ speaker: "Someone", speaker_who: { kind: "journalist", id: 9 } as never }), reporters, 0)).toBe(2);
  expect(whoSays(turn({ tone: "room" }), reporters, 2)).toBeNull();
  expect(whoSays(turn({}), reporters, 2)).toBe(2);
  expect(whoSays(turn({ speaker: "Press officer" }), reporters, 2)).toBeNull();
});

test("lines follow each other and nobody talks over somebody else", () => {
  const turns = [turn({ user: true, text: "We were the better side today and we deserved it." }), turn({ tone: "room", text: "The room laughs." }), turn({ text: "And the penalty?", speaker: "Ray Dunn" })];
  const { beats: list, landed } = beats(turns, reporters, 0, false);
  expect(list.map((b) => b.who)).toEqual(["manager", 2]);
  expect(list[1].at).toBeGreaterThan(list[0].at + list[0].seconds);
  expect(landed).toBeCloseTo(list[0].at + list[0].seconds);
  // The manager has said it already, so the room answers at once.
  const after = beats(turns, reporters, 0, true);
  expect(after.beats.map((b) => b.who)).toEqual([2]);
  expect(after.landed).toBeLessThan(0.5);
  expect(beats([], reporters, null, false).beats).toEqual([]);
});

test("long answers take longer, within reason", () => {
  expect(spoken("No.")).toBeLessThan(spoken("No, because we had eleven men behind the ball all night."));
  expect(spoken("word ".repeat(500))).toBeLessThanOrEqual(14);
  expect(spoken("")).toBeGreaterThan(0);
});

test("the room opens by itself only where a graphics card with enough memory can draw it", () => {
  expect(openingPressView(null, false, false)).toBe("room");
  expect(openingPressView(null, true, false)).toBe("text");
  expect(openingPressView(null, false, true)).toBe("text");
  expect(openingPressView("room", true, true)).toBe("room");
  expect(openingPressView("text", false, false)).toBe("text");
  expect(savedPressView("nonsense")).toBeNull();
  expect(savedPressView("text")).toBe("text");
});

test("whoever sits beside the manager has a voice and a place of their own", () => {
  const guest = { who: { kind: "player" as const, id: 11 } };
  const theirs = { user: false, tone: "calm", speaker: "Kofi Mensah · Captain", speaker_who: guest.who, text: "We stand behind the manager." } as never;
  expect(whoSays(theirs, reporters, 1, guest)).toBe("guest");
  // The same words without anybody there belong to nobody in the room.
  expect(whoSays(theirs, reporters, 1)).toBeNull();
  const turns = [{ user: true, tone: null, speaker: null, speaker_who: null, text: "You take this one." }, theirs, { user: false, tone: null, speaker: "Sofia Brandt · Channel 9", speaker_who: null, text: "Thank you." }] as never[];
  const { beats: list, landed } = beats(turns, reporters, 0, true, guest);
  expect(list.map((b) => b.who)).toEqual(["guest", 1]);
  expect(landed).toBeCloseTo(list[0].at + list[0].seconds);
  // Three chairs fit at the table, with room for the elbows.
  const seats = [MANAGER.x, GUEST.x, officerAt(true).x];
  for (const [i, x] of seats.entries()) {
    expect(Math.abs(x) + 0.25).toBeLessThan(TABLE.width / 2 + 0.05);
    if (i) expect(x - seats[i - 1]).toBeGreaterThan(0.75);
  }
});
