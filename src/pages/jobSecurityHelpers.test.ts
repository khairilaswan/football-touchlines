import test from "node:test";
import assert from "node:assert/strict";
import {
  filterAndSortJobSecurity,
  financeTone,
  jobStatusTone,
  ordinalPos,
  reputationToHalfStars,
  type JobSecurityRow,
} from "./jobSecurityHelpers";

const SAMPLE_KIT = {
  primary: "#1e40af",
  secondary: "#ffffff",
  pattern: "solid" as const,
  crest: 101,
  code: "TST",
};

function makeRow(overrides: Partial<JobSecurityRow> & { club_id: number; club: string }): JobSecurityRow {
  return {
    club_id: overrides.club_id,
    club: overrides.club,
    kit: SAMPLE_KIT,
    manager_id: overrides.manager_id ?? null,
    manager_name: overrides.manager_name ?? "Coach Name",
    reputation: overrides.reputation ?? 70,
    nation: overrides.nation ?? "ENG",
    nation_name: overrides.nation_name ?? "England",
    competition_id: overrides.competition_id ?? 1,
    division: overrides.division ?? "Premier League",
    tier: overrides.tier ?? 1,
    position: overrides.position ?? 5,
    played: overrides.played ?? 10,
    points: overrides.points ?? 18,
    form: overrides.form ?? ["W", "D", "W", "L", "W"],
    confidence: overrides.confidence ?? 62,
    status: overrides.status ?? "Secure",
    finances: overrides.finances ?? "Rich",
    is_mine: overrides.is_mine ?? false,
    open_vacancy: overrides.open_vacancy ?? false,
    applied: overrides.applied ?? false,
  };
}

test("reputationToHalfStars maps 1..100 cleanly into 1..10 half-star steps", () => {
  assert.equal(reputationToHalfStars(95), 10);
  assert.equal(reputationToHalfStars(82), 8);
  assert.equal(reputationToHalfStars(67), 7);
  assert.equal(reputationToHalfStars(5), 1);
  assert.equal(reputationToHalfStars(120), 10);
});

test("ordinalPos formats 1st, 2nd, 3rd, 11th, 12th, 13th, 21st cleanly", () => {
  assert.equal(ordinalPos(0), "—");
  assert.equal(ordinalPos(1), "1st");
  assert.equal(ordinalPos(2), "2nd");
  assert.equal(ordinalPos(3), "3rd");
  assert.equal(ordinalPos(11), "11th");
  assert.equal(ordinalPos(12), "12th");
  assert.equal(ordinalPos(13), "13th");
  assert.equal(ordinalPos(21), "21st");
});

test("filterAndSortJobSecurity filters by nation, watchlist, and search and sorts by status", () => {
  const rows: JobSecurityRow[] = [
    makeRow({ club_id: 1, club: "West Brom", manager_name: "Sammy Huggins", nation: "ENG", division: "Championship", status: "Untouchable", confidence: 92, reputation: 68 }),
    makeRow({ club_id: 2, club: "Club Brugge", manager_name: "Barak Bachar", nation: "BEL", division: "Jupiler Pro League", status: "Insecure", confidence: 31, reputation: 74 }),
    makeRow({ club_id: 3, club: "Leeds", manager_name: "Vacant", nation: "ENG", division: "Championship", status: "Vacant", confidence: 20, open_vacancy: true, reputation: 72 }),
  ];

  const watchlist = filterAndSortJobSecurity(
    rows,
    { search: "", nation: "", division: "", status: "", onlyWatchlist: true },
    "status",
    "asc",
  );
  assert.deepEqual(watchlist.map((r) => r.club), ["Leeds", "Club Brugge"]);

  const engOnly = filterAndSortJobSecurity(
    rows,
    { search: "west", nation: "ENG", division: "", status: "", onlyWatchlist: false },
    "rating",
    "desc",
  );
  assert.deepEqual(engOnly.map((r) => r.club), ["West Brom"]);

  assert.equal(jobStatusTone("Vacant"), "vacant");
  assert.equal(jobStatusTone("Precarious"), "bad");
  assert.equal(financeTone("Rich"), "good");
  assert.equal(financeTone("In Debt"), "bad");
});
