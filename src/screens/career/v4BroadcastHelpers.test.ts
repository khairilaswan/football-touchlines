import assert from "node:assert/strict";
import test from "node:test";
import {
  backdropForTab,
  computeMatchdayHeroModel,
  computePortalV4Kpis,
  computeTrainingReadiness,
  computeTransfersPulse,
} from "./v4BroadcastHelpers";

test("backdropForTab maps every career screen family to its matching club photo", () => {
  assert.equal(backdropForTab("home"), "/v2/stadium.jpg");
  assert.equal(backdropForTab("fixtures"), "/v2/stadium.jpg");
  assert.equal(backdropForTab("tactics"), "/v2/training.jpg");
  assert.equal(backdropForTab("training"), "/v2/training.jpg");
  assert.equal(backdropForTab("squad"), "/v2/training.jpg");
  assert.equal(backdropForTab("transfers"), "/v2/boardroom.jpg");
  assert.equal(backdropForTab("board"), "/v2/boardroom.jpg");
  assert.equal(backdropForTab("competitions"), "/v2/press.jpg");
  assert.equal(backdropForTab("news"), "/v2/press.jpg");
  assert.equal(backdropForTab("inbox"), "/v2/office.jpg");
  assert.equal(backdropForTab("location"), "/v2/training.jpg");
  assert.equal(backdropForTab("team_overview"), "/v2/training.jpg");
  assert.equal(backdropForTab("academy_overview"), "/v2/training.jpg");
  assert.equal(backdropForTab("competitions_overview"), "/v2/stadium.jpg");
  assert.equal(backdropForTab("data_overview"), "/v2/press.jpg");
  assert.equal(backdropForTab("transfers_overview"), "/v2/boardroom.jpg");
  assert.equal(backdropForTab("club_overview"), "/v2/boardroom.jpg");
  assert.equal(backdropForTab("social_overview"), "/v2/press.jpg");
  assert.equal(backdropForTab("world_overview"), "/v2/press.jpg");
});

test("computePortalV4Kpis derives 4 broadcast KPIs from live career data", () => {
  const kpis = computePortalV4Kpis(
    {
      club_id: 1,
      board_confidence: 82,
      balance: 45_000_000,
      played: 28,
      points: 68,
      position: 1,
      expected_position: 3,
    },
    {
      transfer_budget: 84_500_000,
      wage_budget_weekly: 4_200_000,
      player_wages_weekly: 2_100_000,
      staff_wages_weekly: 180_000,
    },
    {
      cohesion: 0.84,
      players: [
        { sharpness: 0.94, injury_days: 0 } as never,
        { sharpness: 0.90, injury_days: 0 } as never,
        { sharpness: 0.40, injury_days: 12 } as never,
      ],
    },
    {
      competition_id: 10,
      name: "Premier Division",
      rows: [
        {
          position: 1,
          club_id: 1,
          club: "North London FC",
          played: 28,
          won: 21,
          drawn: 5,
          lost: 2,
          goals_for: 64,
          goals_against: 23,
          goal_difference: 41,
          points: 68,
          form: "WWDWW",
          zone: "champions",
        },
      ],
    },
  );

  assert.equal(kpis.length, 4);
  assert.equal(kpis[0].value, "84%");
  assert.equal(kpis[1].value, "£84.5M");
  assert.equal(kpis[2].value, "2.29 GF/G");
  assert.equal(kpis[3].value, "92%");
  assert.match(kpis[3].sub, /2 fit · 1 injured/);
});

test("computeMatchdayHeroModel handles live matchday, upcoming countdown, and off-season states", () => {
  const upcoming = computeMatchdayHeroModel(
    {
      club: "North London FC",
      club_id: 1,
      date: "2026-03-12",
      competition: "Premier Division",
      position: 1,
      points: 68,
      match_today: false,
      next_fixture: {
        id: 99,
        date: "2026-03-15",
        competition_id: 10,
        competition: "Premier Division",
        kind: "league",
        round_name: "Matchweek 29",
        round: 29,
        home_id: 1,
        home: "North London FC",
        home_kit: { primary: "#dc2626", secondary: "#ffffff", pattern: "plain", crest: 1, code: "NLD" },
        away_id: 2,
        away: "Merseyside Reds",
        away_kit: { primary: "#b91c1c", secondary: "#facc15", pattern: "plain", crest: 2, code: "MRY" },
        neutral: false,
        venue: "Ashburton Park",
        home_goals: null,
        away_goals: null,
        penalties: null,
        extra_time: false,
        attendance: null,
        leg: 0,
        aggregate: null,
        kickoff: "16:30",
        kickoff_set: true,
      },
    },
    null,
  );
  assert.equal(upcoming.badgeText, "PRE-MATCH · 3D");
  assert.equal(upcoming.isMatchToday, false);
  assert.equal(upcoming.kickoff, "16:30");

  const offSeason = computeMatchdayHeroModel(
    {
      club: "North London FC",
      club_id: 1,
      date: "2026-06-04",
      competition: "Premier Division",
      position: null,
      points: 0,
      match_today: false,
      next_fixture: null,
    },
    null,
  );
  assert.equal(offSeason.badgeText, "STUDIO BRIEF");
  assert.equal(offSeason.fixture, null);
});

test("computeTrainingReadiness and computeTransfersPulse summarize broadcast telemetry", () => {
  const readiness = computeTrainingReadiness({
    formation: "4-3-3",
    familiarity: [["4-3-3", 0.88]],
    cohesion: 0.82,
    players: [
      { sharpness: 0.9, condition: 0.94, injury_days: 0, risk: "Low" } as never,
      { sharpness: 0.86, condition: 0.88, injury_days: 0, risk: "Raised" } as never,
    ],
  });
  assert.equal(readiness.familiarityPct, 88);
  assert.equal(readiness.avgSharpnessPct, 88);
  assert.equal(readiness.statusLabel, "MATCHDAY SHARP");

  const pulse = computeTransfersPulse({
    window_open: true,
    deals: [
      { stage: "club" } as never,
      { stage: "done" } as never,
    ],
    wage_budget: 2_000_000,
    wage_room: 500_000,
    installments_due_to_us: 12_000_000,
    installments_owed: 4_000_000,
  });
  assert.equal(pulse.liveDealsCount, 1);
  assert.equal(pulse.finishedDealsCount, 1);
  assert.equal(pulse.wageUsedPct, 75);
  assert.equal(pulse.netInstallments, 8_000_000);
});
