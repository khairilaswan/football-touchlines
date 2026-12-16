import test from "node:test";
import assert from "node:assert/strict";
import {
  filterYouthFixtures,
  formatScoreline,
  getRecentResults,
  getUniqueRounds,
  getUpcomingFixtures,
  type YouthFixtureView,
} from "./youthCompsHelpers";

const KIT = { primary: "#034694", secondary: "#ffffff", pattern: "solid" as const, crest: 1, code: "CHE" };

function makeFix(overrides: Partial<YouthFixtureView> & { id: number; date: string }): YouthFixtureView {
  return {
    id: overrides.id,
    date: overrides.date,
    round: overrides.round ?? 1,
    stage: overrides.stage ?? "league",
    round_label: overrides.round_label ?? "Matchday 1",
    group: overrides.group ?? 0,
    home_id: overrides.home_id ?? 1,
    home_name: overrides.home_name ?? "Chelsea U21",
    home_kit: KIT,
    away_id: overrides.away_id ?? 2,
    away_name: overrides.away_name ?? "Arsenal U21",
    away_kit: KIT,
    home_goals: overrides.home_goals === undefined ? null : overrides.home_goals,
    away_goals: overrides.away_goals === undefined ? null : overrides.away_goals,
    penalties: overrides.penalties ?? null,
    extra_time: overrides.extra_time ?? false,
    involves_mine: overrides.involves_mine ?? false,
  };
}

test("getUpcomingFixtures and getRecentResults prioritize user club matches when present", () => {
  const list: YouthFixtureView[] = [
    makeFix({ id: 1, date: "2026-08-14", round_label: "Matchday 1", home_goals: 2, away_goals: 1, involves_mine: true }),
    makeFix({ id: 2, date: "2026-08-15", round_label: "Matchday 1", home_goals: 0, away_goals: 0, involves_mine: false }),
    makeFix({ id: 3, date: "2026-08-21", round_label: "Matchday 2", involves_mine: false }),
    makeFix({ id: 4, date: "2026-08-22", round_label: "Matchday 2", involves_mine: true }),
  ];

  const up = getUpcomingFixtures(list, true, 4);
  assert.deepEqual(up.map((f) => f.id), [4]);

  const recent = getRecentResults(list, true, 4);
  assert.deepEqual(recent.map((f) => f.id), [1]);
});

test("filterYouthFixtures filters by club, round, and status cleanly", () => {
  const list: YouthFixtureView[] = [
    makeFix({ id: 1, date: "2026-08-14", round_label: "Matchday 1", home_goals: 3, away_goals: 1, involves_mine: true }),
    makeFix({ id: 2, date: "2026-08-22", round_label: "Matchday 2", involves_mine: true }),
    makeFix({ id: 3, date: "2026-08-22", round_label: "Matchday 2", involves_mine: false }),
  ];

  assert.deepEqual(getUniqueRounds(list), ["Matchday 1", "Matchday 2"]);
  assert.deepEqual(
    filterYouthFixtures(list, { myClubOnly: true, roundLabel: "Matchday 2", status: "upcoming" }).map((f) => f.id),
    [2],
  );
  assert.equal(formatScoreline(list[0]), "3 – 1");
  assert.equal(formatScoreline(list[1]), "v");
});
