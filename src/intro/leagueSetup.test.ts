import test from "node:test";
import assert from "node:assert/strict";
import type { LeagueChoice } from "./types";
import {
  addNationToActive,
  buildActiveNationRows,
  estimateGameSpeed,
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

test("nation grouping, cumulative depth dropdowns, and club-nation lock work cleanly", () => {
  const groups = groupLeaguesByNation(leagues);
  assert.equal(groups.length, 3);

  const eng = groups.find((g) => g.code === "ENG")!;
  const esp = groups.find((g) => g.code === "ESP")!;

  let active = new Set<number>([10, 11]);
  active = setNationDepth(active, eng, 3, 10);
  assert.deepEqual([...active].sort((a, b) => a - b), [10, 11, 12]);

  // Reducing depth to 1 keeps Premier Division (10) and removes 11 & 12
  active = setNationDepth(active, eng, 1, 10);
  assert.deepEqual([...active], [10]);

  // Cannot remove the player's club nation
  const triedRemove = removeNationFromActive(active, eng, 10);
  assert.deepEqual([...triedRemove], [10]);

  // Adding and removing Spain works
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

test("estimateGameSpeed adjusts based on both active player load and PC hardware spec", () => {
  const heavySet = new Set<number>(leagues.map((l) => l.id));
  const lightSet = new Set<number>([10]);

  const lightFast = estimateGameSpeed(leagues, lightSet, { ramGb: 16, cpuThreads: 12, gpuName: null });
  assert.equal(lightFast.stars, 5);
  assert.equal(lightFast.label, "Very Fast");

  // Same larger database on low-spec PC vs high-spec PC
  const bigLeagues: LeagueChoice[] = Array.from({ length: 14 }, (_, i) => ({
    id: 100 + i,
    name: `League ${i + 1}`,
    nation: `N${i}`,
    nation_name: `Nation ${i + 1}`,
    tier: 1,
    clubs: 20,
    players: 650,
    playable: true,
    default_on: false,
  }));
  const allBig = new Set(bigLeagues.map((l) => l.id));

  const lowSpec = estimateGameSpeed(bigLeagues, allBig, { ramGb: 8, cpuThreads: 4, gpuName: null });
  const highSpec = estimateGameSpeed(bigLeagues, allBig, { ramGb: 32, cpuThreads: 16, gpuName: null });
  assert.ok(highSpec.stars > lowSpec.stars);
  assert.equal(heavySet.size, 6);
});
