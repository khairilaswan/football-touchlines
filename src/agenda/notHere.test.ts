import test from "node:test";
import assert from "node:assert/strict";
import type { PersonHere } from "./types";
import { filterNotHere } from "./locationHelpers";

const SAMPLE_NOT_HERE: PersonHere[] = [
  {
    who: { kind: "player", id: 7 },
    name: "Leo Sery",
    role: "Left winger",
    short_role: "Left winger",
    group: "Not on site",
    group_order: 9,
    doing: "Away on personal leave",
    injured: false,
    walk_in: false,
    spoken: false,
  },
  {
    who: { kind: "player", id: 19 },
    name: "Jack Roles",
    role: "Central midfielder",
    short_role: "Central midfielder",
    group: "Not on site",
    group_order: 9,
    doing: "Away on international duty (Cyprus)",
    injured: false,
    walk_in: false,
    spoken: false,
  },
  {
    who: { kind: "player", id: 88 },
    name: "Samir Patel",
    role: "Striker · Youth",
    short_role: "Striker · Youth",
    group: "Not on site",
    group_order: 9,
    doing: "With the academy",
    injured: false,
    walk_in: false,
    spoken: false,
  },
];

test("filterNotHere returns all absent players when query is blank and handles undefined", () => {
  assert.deepEqual(filterNotHere(undefined, ""), []);
  assert.equal(filterNotHere(SAMPLE_NOT_HERE, "   ").length, 3);
});

test("filterNotHere matches by name, role, or absence reason", () => {
  assert.deepEqual(
    filterNotHere(SAMPLE_NOT_HERE, "cyprus").map((p) => p.name),
    ["Jack Roles"],
  );
  assert.deepEqual(
    filterNotHere(SAMPLE_NOT_HERE, "academy").map((p) => p.name),
    ["Samir Patel"],
  );
  assert.deepEqual(
    filterNotHere(SAMPLE_NOT_HERE, "sery").map((p) => p.name),
    ["Leo Sery"],
  );
  assert.deepEqual(filterNotHere(SAMPLE_NOT_HERE, "goalkeeper"), []);
});
