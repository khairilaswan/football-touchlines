import test from "node:test";
import assert from "node:assert/strict";
import type { SquadRow } from "../../../types";
import { academyTrainingCandidate, markPlayerWithFirstTeam } from "./academyTrainingPrompt";

function makePlayer(overrides: Partial<SquadRow> = {}): SquadRow {
  return {
    id: 42,
    name: "Samir Patel",
    number: 34,
    position: "LW",
    other_positions: ["AM"],
    age: 17,
    ability: 48,
    potential_hint: "Could become a star",
    freshness: "fresh",
    condition: 1,
    injury_days: 0,
    suspended: 0,
    yellows: 0,
    apps: 0,
    goals: 0,
    assists: 0,
    average_rating: null,
    wage: 120,
    contract_expires: "2028-06-30",
    youth: true,
    with_first_team: false,
    squad_role: "youth",
    value: 50000,
    listed: false,
    loan_listed: false,
    loan_from: null,
    loaned_to: null,
    release_clause: null,
    leaving: false,
    ...overrides,
  };
}

test("prompts when manually picking a youth player not yet training with the first team", () => {
  const youth = makePlayer();
  const res = academyTrainingCandidate(youth, {
    team: "senior",
    editable: true,
    dismissedIds: new Set(),
  });
  assert.deepEqual(res, { id: 42, name: "Samir Patel", position: "LW" });
});

test("skips prompt for youth already training with first team, senior players, loaned-out, or sub-team tactics", () => {
  const opts = { team: "senior" as const, editable: true, dismissedIds: new Set<number>() };

  assert.equal(academyTrainingCandidate(makePlayer({ with_first_team: true }), opts), null);
  assert.equal(academyTrainingCandidate(makePlayer({ youth: false, squad_role: "senior" }), opts), null);
  assert.equal(academyTrainingCandidate(makePlayer({ loaned_to: "Woking" }), opts), null);
  assert.equal(academyTrainingCandidate(makePlayer(), { ...opts, team: "youth" }), null);
  assert.equal(academyTrainingCandidate(makePlayer(), { ...opts, team: "reserve" }), null);
  assert.equal(academyTrainingCandidate(makePlayer(), { ...opts, editable: false }), null);
  assert.equal(academyTrainingCandidate(makePlayer(), { ...opts, dismissedIds: new Set([42]) }), null);
});

test("markPlayerWithFirstTeam updates only the targeted player immutably", () => {
  const a = makePlayer({ id: 1, name: "A", with_first_team: false });
  const b = makePlayer({ id: 2, name: "B", with_first_team: false });
  const updated = markPlayerWithFirstTeam([a, b], 1, true);
  assert.equal(updated[0].with_first_team, true);
  assert.equal(updated[1].with_first_team, false);
  assert.equal(a.with_first_team, false);
});
