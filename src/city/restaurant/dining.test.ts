import { expect, test } from "bun:test";
import type { TalkView, Who } from "../../types";
import type { Diner, Dining } from "../types";
import { atDinner, roomKey } from "./dining";

const player = (id: number): Who => ({ kind: "player", id });
const diner = (id: number, more: Partial<Diner> = {}): Diner => ({ who: player(id), name: "P" + id, role: "CM", mine: false, party: id, company: false, press: false, ...more });
const dining = (people: Diner[], more: Partial<Dining> = {}): Dining => ({ name: "Salt Lane", seed: 5, style: "british", size: 40, date: "2027-01-02", weekday: 5, minute: 1200, people, quiet: false, ...more });
const talk = (...ids: number[]) =>
  ({
    method: "face_to_face",
    place: "town",
    with: player(ids[0]),
    with_name: "P" + ids[0],
    with_role: "CM",
    room: ids.length > 1 ? { members: ids.map((id) => ({ who: player(id), name: "P" + id, role: "CM", tension: 0, strain: 0, left: false })) } : null,
  }) as unknown as TalkView;
const names = (view: TalkView, d: Dining) => atDinner(view, d, () => 0).map((p) => p.name);

test("a talk is at the table when everybody in it is in the restaurant", () => {
  const room = dining([diner(1, { mine: true }), diner(2), diner(3), diner(4)]);
  expect(names(talk(1), room)).toEqual(["P1"]);
  expect(names(talk(2, 3), room)).toEqual(["P2", "P3"]);
  expect(names(talk(9), room)).toEqual([]);
  expect(names(talk(2, 9), room)).toEqual([]);
  // Nobody has to stand.
  expect(names(talk(1, 2, 3, 4), room)).toEqual([]);
});

test("the room is only built again for other people, another evening or another table", () => {
  const room = dining([diner(1, { mine: true }), diner(2)]),
    same = roomKey(room);
  expect(roomKey({ ...room, minute: 1290 })).toBe(same);
  expect(roomKey({ ...room, minute: 900 })).not.toBe(same);
  expect(roomKey({ ...room, quiet: true })).not.toBe(same);
  expect(roomKey(dining([diner(1, { mine: true })]))).not.toBe(same);
  expect(roomKey({ ...room, seed: 6 })).not.toBe(same);
});
