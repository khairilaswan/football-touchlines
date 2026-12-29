import test from "node:test";
import assert from "node:assert/strict";
import type { LeagueChoice } from "./types";
import {
  addNationToActive,
  buildActiveNationRows,
  estimateGameSpeed,
  filterNationGroups,
  groupLeaguesByNation,
  removeNationFromActive,
  setNationDepth,
} from "./leagueSetup";

const leagues: LeagueChoice[] = [
  { id: 10, name: "Premier Division", nation: "ENG", nation_name: "England", tier: 1, clubs: 20, players: 640, playable: true, default_on: true },
  { id: 11, name: "Championship", nation: "ENG", nation_name: "England", tier: 2, clubs: 24, players: 760, playable: true, default_on: true },
  { id: 12, name: "League One", nation: "ENG", nation_name: "England", tier: 3, clubs: 24, players: 720, playable: true, default_on: false },
  { id: 20, name: "Primera Liga", nation: "ESP", nation_name: "Spain", tier: 1, clubs: 20, players: 620, playable: true, default_on: false },
  { id: 21, name: "Segunda", nation: "ESP", nation_name: "Spain", tier: 2, clubs: 22, players: 660, playable: true, default_on: false },
  { id: 30, name: "Bundesliga", nation: "GER", nation_name: "Germany", tier: 1, clubs: 18, players: 560, playable: true, default_on: false },
];

test("nation grouping, search filter, cumulative depth dropdowns, and club-nation lock work cleanly", () => {
  const groups = groupLeaguesByNation(leagues);
  assert.equal(groups.length, 3);

  // Search matches by nation name, code, or league name
  assert.deepEqual(filterNationGroups(groups, "bundes").map((g) => g.code), ["GER"]);
  assert.deepEqual(filterNationGroups(groups, "esp").map((g) => g.code), ["ESP"]);

  const eng = groups.find((g) => g.code === "ENG")!;
  const esp = groups.find((g) => g.code === "ESP")!;

  let active = new Set<number>([10, 11]);
  active = setNationDepth(active, eng, 3, 10);
  assert.deepEqual([...active].sort((a, b) => a - b), [10, 11, 12]);

  active = setNationDepth(active, eng, 1, 10);
  assert.deepEqual([...active], [10]);

  const triedRemove = removeNationFromActive(active, eng, 10);
  assert.deepEqual([...triedRemove], [10]);

  active = addNationToActive(active, esp);
  assert.ok(active.has(20));

  const rows = buildActiveNationRows(groups, active, 10);
  assert.equal(rows[0].code, "ENG");
  assert.equal(rows[0].lockedByClub, true);
  assert.equal(rows[1].code, "ESP");
  assert.equal(rows[1].lockedByClub, false);

  active = removeNationFromActive(active, esp, 10);
  assert.equal(active.has(20), false);
});

test("estimateGameSpeed scales accurately to a 67k-player database and PC hardware specs", () => {
  // Simulate full 96-league / ~67,000-player world
  const worldLeagues: LeagueChoice[] = Array.from({ length: 96 }, (_, i) => ({
    id: 100 + i,
    name: `League ${i + 1}`,
    nation: i < 7 ? "ENG" : `N${Math.floor(i / 2)}`,
    nation_name: i < 7 ? "England" : `Nation ${Math.floor(i / 2)}`,
    tier: (i % 4) + 1,
    clubs: 20,
    players: 700,
    playable: true,
    default_on: i < 7,
  }));

  const userPc = { ramGb: 64, cpuThreads: 12, gpuName: "NVIDIA GeForce RTX 5060 Ti" };
  const budgetPc = { ramGb: 8, cpuThreads: 4, gpuName: null };

  // 1 nation (England, 7 tiers = 4,900 players) on 64GB / 12-thread PC -> 5/5 Very Fast
  const engOnly = new Set(worldLeagues.slice(0, 7).map((l) => l.id));
  const oneNationSpeed = estimateGameSpeed(worldLeagues, engOnly, userPc);
  assert.equal(oneNationSpeed.stars, 5);
  assert.equal(oneNationSpeed.label, "Very Fast");

  // Big 5 (~30 leagues = 21,000 players) on 64GB / 12-thread PC -> 4/5 Fast, vs slower on budget PC
  const bigFive = new Set(worldLeagues.slice(0, 30).map((l) => l.id));
  const bigFiveUser = estimateGameSpeed(worldLeagues, bigFive, userPc);
  const bigFiveBudget = estimateGameSpeed(worldLeagues, bigFive, budgetPc);
  assert.equal(bigFiveUser.stars, 4);
  assert.ok(bigFiveUser.stars > bigFiveBudget.stars);

  // All 96 leagues (~67,200 players) -> Heavy (1/5)
  const allLeagues = new Set(worldLeagues.map((l) => l.id));
  const fullWorldUser = estimateGameSpeed(worldLeagues, allLeagues, userPc);
  assert.equal(fullWorldUser.stars, 1);
  assert.equal(fullWorldUser.label, "Heavy");
});

test("estimateGameSpeed reflects Match Detail Level CPU load", () => {
  const worldLeagues: LeagueChoice[] = Array.from({ length: 40 }, (_, i) => ({
    id: 100 + i,
    name: `League ${i + 1}`,
    nation: i < 5 ? "ENG" : `N${Math.floor(i / 2)}`,
    nation_name: i < 5 ? "England" : `Nation ${Math.floor(i / 2)}`,
    tier: (i % 4) + 1,
    clubs: 20,
    players: 700,
    playable: true,
    default_on: i < 5,
  }));
  const engOnly = new Set(worldLeagues.slice(0, 5).map((l) => l.id));
  const budgetPc = { ramGb: 8, cpuThreads: 4, gpuName: null };

  const fast = estimateGameSpeed(worldLeagues, engOnly, budgetPc, "fast");
  const division = estimateGameSpeed(worldLeagues, engOnly, budgetPc, "division_and_key_ties");
  const nation = estimateGameSpeed(worldLeagues, engOnly, budgetPc, "nation_and_majors");

  assert.ok(fast.stars >= division.stars);
  assert.ok(division.stars > nation.stars);
});
