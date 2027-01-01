import { describe, expect, test } from "bun:test";
import { firstLook } from "../home/looks";
import { officeOf } from "../home/plans";
import type { OfficeView } from "../home/types";
import type { TalkView, Who } from "../types";
import { factsOf, officeHome, screenOf, signsOf } from "./office";
import { warmthOf, whoSits } from "./visitors";

const header = { date: "2027-01-01", club_id: 7, next_fixture: null } as Parameters<typeof factsOf>[0];
const mail = (subject: string, read: boolean, archived = false) => ({ subject, read, archived }) as Parameters<typeof factsOf>[1][number];

describe("what the things in the office show", () => {
  test("unread messages come first, and archived ones never", () => {
    const { unread, subjects } = factsOf(header, [mail("old", true), mail("new", false), mail("gone", false, true)], null, null);
    expect([unread, subjects]).toEqual([1, ["new", "old"]]);
  });

  test("the calendar has the day of the career, and an office without news still has words", () => {
    const facts = factsOf(header, [], null, null),
      signs = signsOf(facts);
    expect(facts.day).toEqual(["Friday", "1", "January 2027"]);
    expect(signs.inbox).toMatchObject({ sub: "Nothing new", badge: undefined });
    expect(Object.values(signs).every((s) => s.title && s.sub)).toBe(true);
  });

  test("the notes open the preparation only when there is a match", () => {
    expect([screenOf("match", true), screenOf("match", false)]).toEqual(["page:prep", "fixtures"]);
  });
});

test("furniture from another level is moved, the rest stays as it was saved", () => {
  const facts = factsOf(header, [], null, null),
    look = firstLook(officeOf(2)),
    view = { club: "Castleton City", level: 2, made_for: 2, look } as OfficeView;
  expect(officeHome(view, facts).look).toBe(look);
  const grown = officeHome({ ...view, level: 4 }, facts);
  expect(grown.office).toBe(4);
  expect(grown.look!.rooms.map((r) => r.room)).toEqual(firstLook(officeOf(4)).rooms.map((r) => r.room));
  expect(officeHome({ ...view, level: 4, look: null }, facts).look).toBeNull();
});

describe("who sits across the desk", () => {
  const who = (id: number): Who => ({ kind: "player", id }),
    member = (id: number) => ({ who: who(id), name: `P${id}`, role: "Winger", tension: 0, strain: 0, left: false }),
    talk = (x: object) => ({ method: "face_to_face", place: "office", room: null, with: who(1), with_name: "P1", with_role: "Winger", tension: 0, strain: 0, walked_out: false, ...x }) as unknown as TalkView,
    sits = (x: object) => whoSits(talk(x), () => undefined).map((s) => s.name);

  test("only people who came to the office, and only when each has a chair", () => {
    expect(sits({})).toEqual(["P1"]);
    expect(sits({ room: { members: [member(1), member(2)] } })).toEqual(["P1", "P2"]);
    expect(sits({ room: { members: [1, 2, 3, 4].map(member) } })).toEqual([]);
    expect(sits({ method: "phone" })).toEqual([]);
    expect(sits({ place: "training_ground" })).toEqual([]);
  });

  test("faces follow how they took it", () => {
    expect(warmthOf()).toBe(0);
    expect(warmthOf(2)).toBeGreaterThan(0.5);
    expect(warmthOf(-2, 3)).toBe(-1);
    expect(warmthOf(0, -5)).toBeGreaterThan(0);
    expect(warmthOf(1, 0, 2)).toBeLessThan(warmthOf(1));
  });
});
