import test from "node:test";
import assert from "node:assert/strict";
import type { ClubChoice, LeagueChoice } from "./types";
import {
  applyLeaguePreset,
  calculateAge,
  canAdvanceStep,
  computeSimLoad,
  filterAndSortClubs,
  validateProfile,
} from "./wizardLogic";

const sampleClubs: ClubChoice[] = [
  {
    id: 1,
    name: "Northbridge Athletic",
    town: "Manchester",
    kit: { primary: "#c8102e", secondary: "#ffffff", pattern: "stripes", crest: 1, code: "NBA" },
    competition_id: 10,
    competition: "Premier Division",
    nation_name: "England",
    tier: 1,
    reputation: 92,
    stadium: "Northbridge Park",
    capacity: 64000,
    squad_strength: 86,
    squad_value: 520_000_000,
    balance: 140_000_000,
    transfer_budget: 95_000_000,
    wage_budget: 2_800_000,
    expected_position: 2,
    league_size: 20,
    expectation: "Challenge for the title",
    owner_wealth: 4_000_000_000,
    price: 1_900_000_000,
  },
  {
    id: 2,
    name: "Westvale Wanderers",
    town: "Bristol",
    kit: { primary: "#1f5aa6", secondary: "#f2c94c", pattern: "plain", crest: 2, code: "WVW" },
    competition_id: 10,
    competition: "Premier Division",
    nation_name: "England",
    tier: 1,
    reputation: 68,
    stadium: "Vale Ground",
    capacity: 31000,
    squad_strength: 73,
    squad_value: 145_000_000,
    balance: 24_000_000,
    transfer_budget: 22_000_000,
    wage_budget: 920_000,
    expected_position: 10,
    league_size: 20,
    expectation: "Finish in mid-table",
    owner_wealth: 500_000_000,
    price: 380_000_000,
  },
  {
    id: 3,
    name: "Harbour Town",
    town: "Plymouth",
    kit: { primary: "#1f7a4a", secondary: "#ffffff", pattern: "hoops", crest: 3, code: "HBT" },
    competition_id: 10,
    competition: "Premier Division",
    nation_name: "England",
    tier: 1,
    reputation: 54,
    stadium: "Harbour Bowl",
    capacity: 19500,
    squad_strength: 65,
    squad_value: 62_000_000,
    balance: 8_000_000,
    transfer_budget: 6_500_000,
    wage_budget: 480_000,
    expected_position: 18,
    league_size: 20,
    expectation: "Avoid relegation",
    owner_wealth: 180_000_000,
    price: 120_000_000,
  },
  {
    id: 4,
    name: "Ironworks United",
    town: "Sheffield",
    kit: { primary: "#222222", secondary: "#e5a93c", pattern: "halves", crest: 4, code: "IWU" },
    competition_id: 20,
    competition: "Championship",
    nation_name: "England",
    tier: 2,
    reputation: 61,
    stadium: "Foundry Park",
    capacity: 28000,
    squad_strength: 69,
    squad_value: 78_000_000,
    balance: 15_000_000,
    transfer_budget: 14_000_000,
    wage_budget: 560_000,
    expected_position: 3,
    league_size: 24,
    expectation: "Push for promotion",
    owner_wealth: 300_000_000,
    price: 165_000_000,
  },
];

const sampleLeagues: LeagueChoice[] = [
  { id: 10, name: "Premier Division", nation: "ENG", nation_name: "England", tier: 1, clubs: 20, players: 640, playable: true, default_on: true },
  { id: 20, name: "Championship", nation: "ENG", nation_name: "England", tier: 2, clubs: 24, players: 760, playable: true, default_on: true },
  { id: 30, name: "Primera Liga", nation: "ESP", nation_name: "Spain", tier: 1, clubs: 20, players: 620, playable: true, default_on: false },
  { id: 40, name: "Segunda", nation: "ESP", nation_name: "Spain", tier: 2, clubs: 22, players: 680, playable: false, default_on: false },
];

test("filterAndSortClubs applies challenge presets, search query, and sorting accurately", () => {
  const contenders = filterAndSortClubs(sampleClubs, { league: "all", query: "", challenge: "contenders", sort: "reputation" });
  assert.deepEqual(contenders.map((c) => c.id), [1]);

  const midtable = filterAndSortClubs(sampleClubs, { league: "all", query: "", challenge: "midtable", sort: "reputation" });
  assert.deepEqual(midtable.map((c) => c.id), [2]);

  const underdogs = filterAndSortClubs(sampleClubs, { league: "all", query: "", challenge: "underdogs", sort: "reputation" });
  assert.deepEqual(underdogs.map((c) => c.id), [4, 3]);

  const byTown = filterAndSortClubs(sampleClubs, { league: "all", query: "bristol", challenge: "all", sort: "name" });
  assert.deepEqual(byTown.map((c) => c.id), [2]);

  const byBudget = filterAndSortClubs(sampleClubs, { league: "all", query: "", challenge: "all", sort: "budget" });
  assert.deepEqual(byBudget.map((c) => c.id), [1, 2, 4, 3]);
});

test("applyLeaguePreset preserves the chosen club league and computes simulation load", () => {
  const rec = applyLeaguePreset(sampleLeagues, "recommended", 30);
  assert.deepEqual([...rec].sort((a, b) => a - b), [10, 20, 30]);

  const topTiers = applyLeaguePreset(sampleLeagues, "top_tiers");
  assert.deepEqual([...topTiers].sort((a, b) => a - b), [10, 20, 30]);

  const all = applyLeaguePreset(sampleLeagues, "all");
  assert.equal(all.size, 4);

  const load = computeSimLoad([sampleLeagues[0]], sampleLeagues);
  assert.equal(load.activeCount, 1);
  assert.equal(load.speedLabel, "Fast");

  const heavyLoad = computeSimLoad(sampleLeagues, sampleLeagues);
  assert.equal(heavyLoad.pct, 100);
  assert.equal(heavyLoad.speedLabel, "Heavy");
});

test("validateProfile and canAdvanceStep enforce required contract fields", () => {
  assert.equal(calculateAge("1986-03-15", "2026-08-08"), 40);
  assert.equal(calculateAge("1986-10-15", "2026-08-08"), 39);

  assert.ok(validateProfile({ first_name: "", last_name: "Silva", birth_date: "1986-03-15" }, "2026-08-08"));
  assert.ok(validateProfile({ first_name: "Alex", last_name: "Silva", birth_date: "2015-03-15" }, "2026-08-08"));
  assert.equal(validateProfile({ first_name: "Alex", last_name: "Silva", birth_date: "1986-03-15" }, "2026-08-08"), null);

  assert.equal(canAdvanceStep(0, { hasWorld: true, hasClub: false, profileError: null, hasPlayableLeague: true }).valid, false);
  assert.equal(canAdvanceStep(0, { hasWorld: true, hasClub: true, profileError: null, hasPlayableLeague: true }).valid, true);
  assert.equal(canAdvanceStep(1, { hasWorld: true, hasClub: true, profileError: "Missing name", hasPlayableLeague: true }).valid, false);
  assert.equal(canAdvanceStep(2, { hasWorld: true, hasClub: true, profileError: null, hasPlayableLeague: false }).valid, false);
  assert.equal(canAdvanceStep(2, { hasWorld: true, hasClub: true, profileError: null, hasPlayableLeague: true }).valid, true);
});
