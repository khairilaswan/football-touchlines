import test from "node:test";
import assert from "node:assert/strict";
import { countPeopleCategories, filterAndGroupContacts, needsAttention, trustMeta } from "./peopleHelpers";
import type { Contact } from "./types";

const SAMPLE: Contact[] = [
  {
    who: { kind: "owner", id: 1 },
    name: "Todd Boehly",
    role: "owner of Chelsea",
    group: "board",
    kind: null,
    mood: null,
    trust: 10,
    on_leave: false,
    injured: false,
    wants_talk: false,
    talks_this_week: 0,
  },
  {
    who: { kind: "staff", id: 2 },
    name: "Alberto Encinas",
    role: "coach at Chelsea",
    group: "staff",
    kind: null,
    mood: -20,
    trust: -3,
    on_leave: false,
    injured: false,
    wants_talk: false,
    talks_this_week: 0,
  },
  {
    who: { kind: "player", id: 3 },
    name: "Cole Palmer",
    role: "CAM · Star player",
    group: "squad",
    kind: null,
    mood: 35,
    trust: 44,
    on_leave: false,
    injured: false,
    wants_talk: false,
    talks_this_week: 1,
  },
  {
    who: { kind: "player", id: 4 },
    name: "Reece James",
    role: "RB · Captain",
    group: "squad",
    kind: null,
    mood: 10,
    trust: 22,
    on_leave: false,
    injured: false,
    wants_talk: true,
    talks_this_week: 0,
  },
];

test("trustMeta classifies trust bands and normalizes percentage", () => {
  assert.deepEqual(trustMeta(-18), { band: "strained", label: "Strained", pct: 41, signed: "-18" });
  assert.deepEqual(trustMeta(-3), { band: "cool", label: "Wary", pct: 49, signed: "-3" });
  assert.deepEqual(trustMeta(10), { band: "neutral", label: "Neutral", pct: 55, signed: "+10" });
  assert.deepEqual(trustMeta(19), { band: "warm", label: "Warm", pct: 60, signed: "+19" });
  assert.deepEqual(trustMeta(45), { band: "loyal", label: "Strong", pct: 73, signed: "+45" });
});

test("filterAndGroupContacts orders Squad before Staff before Board and prioritizes wants_talk", () => {
  const sections = filterAndGroupContacts(SAMPLE, "all", "");
  assert.deepEqual(
    sections.map((s) => s.group),
    ["squad", "staff", "board"],
  );
  // Reece James wants a word so he appears first in Squad ahead of Cole Palmer
  assert.equal(sections[0].contacts[0].name, "Reece James");
  assert.equal(sections[0].contacts[1].name, "Cole Palmer");
});

test("countPeopleCategories and attention filter identify people needing attention", () => {
  const counts = countPeopleCategories(SAMPLE);
  assert.equal(counts.all, 4);
  assert.equal(counts.squad, 2);
  assert.equal(counts.staff, 1);
  assert.equal(counts.board, 1);
  assert.equal(counts.attention, 2); // Alberto Encinas (trust -3) + Reece James (wants_talk)

  const attn = filterAndGroupContacts(SAMPLE, "attention", "");
  assert.deepEqual(
    attn.flatMap((s) => s.contacts.map((c) => c.name)),
    ["Reece James", "Alberto Encinas"],
  );
  assert.equal(needsAttention(SAMPLE[0]), false);
  assert.equal(needsAttention(SAMPLE[1]), true);
});
