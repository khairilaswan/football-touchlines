import test from "node:test";
import assert from "node:assert/strict";
import type { ClubChoice, LeagueChoice } from "./types";
import {
  applyLeaguePreset,
  calculateAge,
  canAdvanceStep,
  canSignContractNow,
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
  {
    id: 5,
    name: "Milltown Rovers",
    town: "Rotherham",
    kit: { primary: "#991b1b", secondary: "#ffffff", pattern: "plain", crest: 5, code: "MTR" },
    competition_id: 20,
    competition: "Championship",
    nation_name: "England",
    tier: 2,
    reputation: 45,
    stadium: "Mill Park",
    capacity: 12000,
    squad_strength: 60,
    squad_value: 18_000_000,
    balance: 3_000_000,
    transfer_budget: 1_500_000,
    wage_budget: 190_000,
    expected_position: 22,
    league_size: 24,
    expectation: "Avoid relegation",
    owner_wealth: 60_000_000,
    price: 35_000_000,
  },
];

const sampleLeagues: LeagueChoice[] = [
  { id: 10, name: "Premier Division", nation: "ENG", nation_name: "England", tier: 1, clubs: 20, players: 640, playable: true, default_on: true },
  { id: 20, name: "Championship", nation: "ENG", nation_name: "England", tier: 2, clubs: 24, players: 760, playable: true, default_on: true },
  { id: 30, name: "Primera Liga", nation: "ESP", nation_name: "Spain", tier: 1, clubs: 20, players: 620, playable: true, default_on: false },
  { id: 40, name: "Segunda", nation: "ESP", nation_name: "Spain", tier: 2, clubs: 22, players: 680, playable: false, default_on: false },
  { id: 50, name: "Eredivisie", nation: "NED", nation_name: "Netherlands", tier: 1, clubs: 18, players: 520, playable: true, default_on: false },
];

test("filterAndSortClubs applies top-flight all-leagues filters and league-relative filters accurately", () => {
  // All playable leagues: Title contenders are top-flight only
  const contendersAll = filterAndSortClubs(sampleClubs, { league: "all", query: "", challenge: "contenders", sort: "reputation" });
  assert.deepEqual(contendersAll.map((c) => c.id), [1]);

  // Specific tier-2 league (Championship): Title contenders & Underdogs are relative to Championship
  const contendersChamp = filterAndSortClubs(sampleClubs, { league: 20, query: "", challenge: "contenders", sort: "reputation" });
  assert.deepEqual(contendersChamp.map((c) => c.id), [4]);

  const underdogsChamp = filterAndSortClubs(sampleClubs, { league: 20, query: "", challenge: "underdogs", sort: "reputation" });
  assert.deepEqual(underdogsChamp.map((c) => c.id), [5]);

  const midtable = filterAndSortClubs(sampleClubs, { league: "all", query: "", challenge: "midtable", sort: "reputation" });
  assert.deepEqual(midtable.map((c) => c.id), [2]);

  const byTown = filterAndSortClubs(sampleClubs, { league: "all", query: "bristol", challenge: "all", sort: "name" });
  assert.deepEqual(byTown.map((c) => c.id), [2]);
});

test("applyLeaguePreset selects Big 5 nations (all tiers) for Recommended and preserves club league", () => {
  const rec = applyLeaguePreset(sampleLeagues, "recommended", 50);
  // England (10, 20), Spain (30, 40), plus required club league Netherlands (50)
  assert.deepEqual([...rec].sort((a, b) => a - b), [10, 20, 30, 40, 50]);

  const recNoReq = applyLeaguePreset(sampleLeagues, "recommended");
  assert.deepEqual([...recNoReq].sort((a, b) => a - b), [10, 20, 30, 40]);

  const topTiers = applyLeaguePreset(sampleLeagues, "top_tiers");
  assert.deepEqual([...topTiers].sort((a, b) => a - b), [10, 30, 50]);

  const all = applyLeaguePreset(sampleLeagues, "all");
  assert.equal(all.size, 5);

  const load = computeSimLoad([sampleLeagues[0]], sampleLeagues);
  assert.equal(load.activeCount, 1);
  assert.equal(load.speedLabel, "Fast");
});

test("validateProfile, canAdvanceStep, and Option A canSignContractNow enforce 3-step gating", () => {
  assert.equal(calculateAge("1986-03-15", "2026-08-08"), 40);
  assert.equal(calculateAge("1986-10-15", "2026-08-08"), 39);

  assert.ok(validateProfile({ first_name: "", last_name: "Silva", birth_date: "1986-03-15" }, "2026-08-08"));
  assert.ok(validateProfile({ first_name: "Alex", last_name: "Silva", birth_date: "2015-03-15" }, "2026-08-08"));
  assert.equal(validateProfile({ first_name: "Alex", last_name: "Silva", birth_date: "1986-03-15" }, "2026-08-08"), null);

  const readyState = { hasWorld: true, hasClub: true, profileError: null, hasPlayableLeague: true };
  assert.equal(canAdvanceStep(0, { ...readyState, hasClub: false }).valid, false);
  assert.equal(canAdvanceStep(1, { ...readyState, profileError: "Missing name" }).valid, false);
  assert.equal(canAdvanceStep(2, readyState).valid, true);

  // Option A: cannot sign from Step 0 or Step 1 even when profile & club are valid
  assert.equal(canSignContractNow(0, readyState).allowed, false);
  assert.equal(canSignContractNow(1, readyState).allowed, false);
  assert.equal(canSignContractNow(2, { ...readyState, profileError: "Missing" }).allowed, false);
  assert.equal(canSignContractNow(2, readyState).allowed, true);
});
