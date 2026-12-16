import test from "node:test";
import assert from "node:assert/strict";
import { suggestMentoringGroup } from "./mentoringSuggest";
import type { DynPlayer } from "./types";

function makePlayer(overrides: Partial<DynPlayer> & { id: number; name: string }): DynPlayer {
  return {
    id: overrides.id,
    name: overrides.name,
    position: overrides.position ?? "CM",
    age: overrides.age ?? 21,
    number: overrides.number ?? overrides.id,
    tier: overrides.tier ?? "other",
    influence: overrides.influence ?? 35,
    captain: overrides.captain ?? false,
    years_at_club: overrides.years_at_club ?? 1.5,
    happiness: overrides.happiness ?? 4,
    mood_word: overrides.mood_word ?? "settled",
    trend: 0,
    heading: 4,
    factors: [],
    clique: overrides.clique === undefined ? null : overrides.clique,
    role: overrides.role ?? "squad player",
    on_loan: false,
  };
}

test("suggestMentoringGroup pairs top senior mentor with matching-unit and fringe youngsters", () => {
  const players: DynPlayer[] = [
    makePlayer({ id: 1, name: "Danny Welbeck", position: "ST", age: 35, tier: "team_leader", influence: 103, clique: 0 }),
    makePlayer({ id: 2, name: "Reece James", position: "RB", age: 26, tier: "highly_influential", influence: 81, captain: true, clique: 1 }),
    makePlayer({ id: 10, name: "Estêvão", position: "RW", age: 19, tier: "other", influence: 22, clique: null }),
    makePlayer({ id: 11, name: "Kendry Páez", position: "LW", age: 19, tier: "other", influence: 20, clique: null }),
    makePlayer({ id: 12, name: "Emmanuel Emegha", position: "ST", age: 22, tier: "other", influence: 30, clique: null }),
    makePlayer({ id: 13, name: "Gabriel Slonina", position: "GK", age: 22, tier: "other", influence: 18, clique: 1 }),
  ];

  const suggestion = suggestMentoringGroup(players, []);
  assert.ok(suggestion);
  assert.equal(suggestion.mentor.name, "Danny Welbeck");
  assert.equal(suggestion.mentees.length, 3);
  assert.ok(suggestion.mentees.some((m) => m.name === "Estêvão"));
  assert.ok(suggestion.mentees.some((m) => m.name === "Kendry Páez"));
  assert.match(suggestion.rationale, /Danny Welbeck/);
});

test("suggestMentoringGroup skips already-assigned mentors and mentees", () => {
  const players: DynPlayer[] = [
    makePlayer({ id: 1, name: "Danny Welbeck", position: "ST", age: 35, tier: "team_leader", influence: 103 }),
    makePlayer({ id: 2, name: "Jordan Henderson", position: "CM", age: 36, tier: "highly_influential", influence: 70 }),
    makePlayer({ id: 10, name: "Estêvão", position: "RW", age: 19 }),
    makePlayer({ id: 11, name: "Roméo Lavia", position: "CM", age: 22 }),
  ];

  const suggestion = suggestMentoringGroup(players, [
    { id: 1, mentor_id: 1, mentor_name: "Danny Welbeck", mentees: [[10, "Estêvão", 19]], started: "2026-07-01" },
  ]);
  assert.ok(suggestion);
  assert.equal(suggestion.mentor.name, "Jordan Henderson");
  assert.deepEqual(
    suggestion.mentees.map((m) => m.name),
    ["Roméo Lavia"],
  );
});
