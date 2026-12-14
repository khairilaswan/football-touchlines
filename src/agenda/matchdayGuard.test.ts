import test from "node:test";
import assert from "node:assert/strict";
import type { TodayMatchInfo } from "./types";
import {
  computeWaitTarget,
  evaluateActivityRisk,
  evaluateMoveRisk,
  evaluateVisitClubRisk,
  evaluateWaitRisk,
  getMatchPillState,
  getWaitUntilButton,
} from "./matchdayGuard";

function makeMatch(overrides: Partial<TodayMatchInfo> = {}): TodayMatchInfo {
  return {
    fixture_id: 42,
    opponent: "Liverpool",
    kickoff_minute: 12 * 60 + 30, // 12:30
    kickoff: "12:30",
    arrival_minute: 11 * 60 + 30, // 11:30
    arrival: "11:30",
    venue_town: "London",
    away: false,
    travel_to_stadium: 0,
    at_stadium: true,
    manages: true,
    ...overrides,
  };
}

test("getMatchPillState shows actual kick-off and escalates cleanly across matchday phases", () => {
  // 1. Before arrival window (10:00 for 12:30 KO)
  const early = getMatchPillState(10 * 60, makeMatch(), true);
  assert.ok(early);
  assert.equal(early.severity, "normal");
  assert.equal(early.kicker, "NEXT");
  assert.equal(early.timeLabel, "KO 12:30");
  assert.equal(early.actionDirectToMatch, false);

  // 2. Inside pre-match arrival window (11:45 at stadium)
  const pre = getMatchPillState(11 * 60 + 45, makeMatch(), true);
  assert.ok(pre);
  assert.equal(pre.severity, "prematch");
  assert.equal(pre.kicker, "PRE-MATCH");
  assert.equal(pre.timeLabel, "KO 12:30");
  assert.equal(pre.actionDirectToMatch, true);

  // 3. Before kick-off (12:20) but 30m away from stadium -> already late (20m)
  const lateBeforeKo = getMatchPillState(12 * 60 + 20, makeMatch({ at_stadium: false, travel_to_stadium: 30 }), true);
  assert.ok(lateBeforeKo);
  assert.equal(lateBeforeKo.severity, "late");
  assert.equal(lateBeforeKo.kicker, "LATE");
  assert.equal(lateBeforeKo.lateMinutes, 20);
  assert.equal(lateBeforeKo.actionDirectToMatch, true);

  // 4. Exact user scenario: 12:50 at Stadium London with 12:30 KO -> KICKED OFF, 20m late
  const userCase = getMatchPillState(12 * 60 + 50, makeMatch({ at_stadium: true, travel_to_stadium: 0 }), true);
  assert.ok(userCase);
  assert.equal(userCase.severity, "late");
  assert.equal(userCase.kicker, "KICKED OFF");
  assert.equal(userCase.label, "20m late");
  assert.equal(userCase.timeLabel, "KO 12:30");
  assert.equal(userCase.actionDirectToMatch, true);

  // 5. Past 85m threshold (14:00 for 12:30 KO) -> MISSED
  const missed = getMatchPillState(14 * 60, makeMatch({ at_stadium: true, travel_to_stadium: 0 }), true);
  assert.ok(missed);
  assert.equal(missed.severity, "absent");
  assert.equal(missed.kicker, "MISSED");
  assert.equal(missed.timeLabel, "KO 12:30");
  assert.equal(missed.actionDirectToMatch, true);
});

test("computeWaitTarget stops at both arrival (11:30) and actual kick-off (12:30)", () => {
  const match = makeMatch();
  // Waiting 60m from 11:00 stops at arrival (11:30)
  assert.equal(computeWaitTarget(11 * 60, 60, match), 11 * 60 + 30);
  // Waiting 60m from 11:45 stops at actual kick-off (12:30), not 12:45!
  assert.equal(computeWaitTarget(11 * 60 + 45, 60, match), 12 * 60 + 30);
  // Wait "Until" at 11:45 stops at kick-off (12:30)
  assert.equal(computeWaitTarget(11 * 60 + 45, null, match), 12 * 60 + 30);
  // Past kick-off (12:50), waiting 30m advances to 13:20
  assert.equal(computeWaitTarget(12 * 60 + 50, 30, match), 13 * 60 + 20);
});

test("evaluateWaitRisk warns before waiting pushes arrival past kick-off or into absence", () => {
  // At training ground (20m from stadium) at 12:15 -> waiting 15m hits 12:30 + 20m travel = 12:50 (20m late)
  const lateRisk = evaluateWaitRisk(
    {
      now: { date: "2026-08-15", slot: "afternoon", place: "training_ground", day_over: false, minute: 12 * 60 + 15, away: null },
      match_today: makeMatch({ at_stadium: false, travel_to_stadium: 20 }),
    },
    15,
  );
  assert.ok(lateRisk);
  assert.equal(lateRisk.severity, "late");
  assert.equal(lateRisk.lateMinutes, 20);
  assert.equal(lateRisk.projectedArriveClock, "12:50");

  // Already at stadium at 11:45 -> waiting 30m hits 12:15 (still on time for 12:30 KO)
  const safeWait = evaluateWaitRisk(
    {
      now: { date: "2026-08-15", slot: "morning", place: "stadium", day_over: false, minute: 11 * 60 + 45, away: null },
      match_today: makeMatch({ at_stadium: true, travel_to_stadium: 0 }),
    },
    30,
  );
  assert.equal(safeWait, null);

  // At stadium at 13:10 (40m late) -> waiting 60m pushes to 14:10 (100m late >= 85m => absent)
  const absentRisk = evaluateWaitRisk(
    {
      now: { date: "2026-08-15", slot: "afternoon", place: "stadium", day_over: false, minute: 13 * 60 + 10, away: null },
      match_today: makeMatch({ at_stadium: true, travel_to_stadium: 0 }),
    },
    60,
  );
  assert.ok(absentRisk);
  assert.equal(absentRisk.severity, "absent");
});

test("evaluateMoveRisk blocks leaving away from stadium when late, never blocks heading to match stadium", () => {
  const baseView = {
    now: { date: "2026-08-15", slot: "afternoon" as const, place: "training_ground" as const, day_over: false, minute: 12 * 60 + 20, away: null },
    town: "London",
    home_town: "London",
    match_today: makeMatch({ at_stadium: false, travel_to_stadium: 20 }),
  };

  // Heading straight to the match stadium -> NEVER blocked
  const toStadium = evaluateMoveRisk(baseView, {
    place: "stadium",
    title: "Stadium",
    minutes: 20,
    here_town: true,
    minutes_to_match_stadium: 0,
  });
  assert.equal(toStadium, null);

  // Heading to Town (15m away, then 15m to stadium) -> arrives at 12:50 (20m late) -> BLOCKED with warning!
  const toTown = evaluateMoveRisk(baseView, {
    place: "town",
    title: "In town",
    minutes: 15,
    here_town: true,
    minutes_to_match_stadium: 15,
  });
  assert.ok(toTown);
  assert.equal(toTown.severity, "late");
  assert.equal(toTown.lateMinutes, 20);
});

test("evaluateVisitClubRisk and evaluateActivityRisk guard matchday trips and talks", () => {
  const view = {
    now: { date: "2026-08-15", slot: "morning" as const, place: "office" as const, day_over: false, minute: 11 * 60 + 30, away: null },
    match_today: makeMatch({ at_stadium: false, travel_to_stadium: 20 }),
  };

  // Travelling 90m each way to another city -> arrives 14:30 (120m late -> absent)
  const tripRisk = evaluateVisitClubRisk(view, "Manchester Utd", 90, "Manchester");
  assert.ok(tripRisk);
  assert.equal(tripRisk.severity, "absent");

  // Starting a 30m talk at 12:00 when 20m from stadium -> arrives 12:50 (20m late)
  const talkRisk = evaluateActivityRisk(
    {
      ...view,
      now: { ...view.now, minute: 12 * 60 },
    },
    "Talking face to face (30 min)",
    30,
    "Talk anyway",
  );
  assert.ok(talkRisk);
  assert.equal(talkRisk.severity, "late");
  assert.equal(talkRisk.lateMinutes, 20);

  // Non-manager seat (e.g. director/owner) is not blocked by touchline penalties
  const directorRisk = evaluateActivityRisk(
    {
      ...view,
      now: { ...view.now, minute: 12 * 60 },
      match_today: makeMatch({ at_stadium: false, travel_to_stadium: 20, manages: false }),
    },
    "Talking face to face (30 min)",
    30,
  );
  assert.equal(directorRisk, null);
});

test("getWaitUntilButton switches cleanly from arrival -> KO -> Go to match", () => {
  const match = makeMatch();
  const beforeArrival = getWaitUntilButton(10 * 60, ["12:30", "Match"], match);
  assert.equal(beforeArrival?.label, "Until 11:30");
  assert.equal(beforeArrival?.isGoToMatch, false);

  const preMatch = getWaitUntilButton(11 * 60 + 45, ["12:30", "Match"], match);
  assert.equal(preMatch?.label, "Until KO 12:30");
  assert.equal(preMatch?.isGoToMatch, false);

  const afterKo = getWaitUntilButton(12 * 60 + 50, ["12:30", "Match"], match);
  assert.equal(afterKo?.label, "Go to match");
  assert.equal(afterKo?.isGoToMatch, true);
});
