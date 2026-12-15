import test from "node:test";
import assert from "node:assert/strict";
import {
  DAY_END_MINUTE,
  canSwitchTalkToPhone,
  computeWaitTarget,
  evaluateActivityRisk,
  evaluateMoveRisk,
  evaluatePostActionAlert,
  evaluateTalkFinishRisk,
  evaluateTalkStartRisk,
  evaluateVisitClubRisk,
  evaluateWaitRisk,
  getEventPillState,
  getMatchPillState,
  getWaitUntilButton,
  isTimedTalkStart,
} from "./matchdayGuard";
import type { AgendaView, EntryView, PlaceInfo, TodayMatchInfo } from "./types";

function makeMatch(overrides: Partial<TodayMatchInfo> = {}): TodayMatchInfo {
  return {
    fixture_id: 42,
    opponent: "Arsenal",
    kickoff_minute: 12 * 60 + 30, // 12:30
    kickoff: "12:30",
    arrival_minute: 11 * 60 + 30, // 11:30
    arrival: "11:30",
    venue_town: "London",
    away: true,
    travel_to_stadium: 0,
    at_stadium: true,
    manages: true,
    ...overrides,
  };
}

function makeEntry(overrides: Partial<EntryView> = {}): EntryView {
  return {
    id: 1,
    date: "2026-08-15",
    slot: "afternoon",
    kind: "board_meeting",
    invitees: [],
    urgent: false,
    routine: false,
    auto: false,
    status: "planned",
    outcome: null,
    alerted: false,
    club: null,
    fixture: null,
    reached: false,
    minute: 14 * 60, // 14:00
    at: "boardroom",
    announced: false,
    conv: null,
    warned: false,
    report: null,
    title: "Board meeting",
    place: "boardroom",
    invitee_names: ["Chairman"],
    topics: [],
    ...overrides,
  };
}

function makePlace(overrides: Partial<PlaceInfo> = {}): PlaceInfo {
  return {
    place: "office",
    title: "Office",
    blurb: "Club office",
    people: 3,
    minutes: 10,
    here_town: true,
    situational: false,
    active_event: null,
    status_hint: null,
    minutes_to_match_stadium: 15,
    ...overrides,
  };
}

function makeView(overrides: Partial<AgendaView> = {}): AgendaView {
  return {
    active: true,
    now: { date: "2026-08-15", slot: "morning", minute: 12 * 60, place: "office", away: null, day_over: false },
    clock: "12:00",
    town: "London",
    home_town: "London",
    places: [
      makePlace({ place: "office", title: "Office", minutes: 0 }),
      makePlace({ place: "boardroom", title: "Boardroom", minutes: 5 }),
      makePlace({ place: "training_ground", title: "Training ground", minutes: 15 }),
      makePlace({ place: "press_room", title: "Press room", minutes: 10 }),
      makePlace({ place: "town", title: "Town", minutes: 20 }),
      makePlace({ place: "stadium", title: "Stadium", minutes: 15, minutes_to_match_stadium: 0 }),
    ],
    here: [],
    today: [],
    upcoming: [],
    next_match: null,
    match_today: null,
    coming_up: null,
    tonight: null,
    trip_home: null,
    ongoing: null,
    in_person: [],
    kinds: [],
    presets: [],
    routines: [],
    scout_match_here: null,
    scouted_today: false,
    ...overrides,
  };
}

test("DAY_END_MINUTE matches Rust agenda::DAY_END (23:00)", () => {
  assert.equal(DAY_END_MINUTE, 23 * 60);
});

test("getMatchPillState escalates through normal -> prematch -> late -> absent", () => {
  const match = makeMatch();

  const beforeArrival = getMatchPillState(10 * 60, match, true);
  assert.equal(beforeArrival?.severity, "normal");
  assert.equal(beforeArrival?.timeLabel, "KO 12:30");

  const prematch = getMatchPillState(11 * 60 + 45, match, true);
  assert.equal(prematch?.severity, "prematch");
  assert.equal(prematch?.kicker, "PRE-MATCH");
  assert.equal(prematch?.actionDirectToMatch, true);

  const late = getMatchPillState(12 * 60 + 50, match, true);
  assert.equal(late?.severity, "late");
  assert.equal(late?.kicker, "KICKED OFF");
  assert.equal(late?.lateMinutes, 20);

  const absent = getMatchPillState(14 * 60, match, true);
  assert.equal(absent?.severity, "absent");
  assert.equal(absent?.kicker, "MISSED");
});

test("evaluateTalkStartRisk blocks face-to-face at 12:30 on 12:30 KO, allows phone (0 min)", () => {
  const view = makeView({
    now: { date: "2026-08-15", slot: "afternoon", minute: 12 * 60 + 30, place: "stadium", away: null, day_over: false },
    match_today: makeMatch({ at_stadium: true, travel_to_stadium: 0 }),
  });

  // Default opening (null/undefined) is face-to-face -> conflicts with kick-off!
  const riskDefault = evaluateTalkStartRisk(view, { kind: "player", player: 7 }, null);
  assert.ok(riskDefault);
  assert.equal(riskDefault.conflictKind, "match_late");
  assert.equal(riskDefault.severity, "late");
  assert.equal(riskDefault.isMatch, true);
  assert.equal(riskDefault.goNowLabel, "Go to match now");

  // Explicit phone call -> 0 minutes, zero conflict!
  const riskPhone = evaluateTalkStartRisk(view, { kind: "player", player: 7 }, { method: "phone" });
  assert.equal(riskPhone, null);

  // Press conference -> 0 minutes, zero conflict!
  assert.equal(isTimedTalkStart({ kind: "press", fixture: null }, null), false);
  assert.equal(evaluateTalkStartRisk(view, { kind: "press", fixture: null }, null), null);

  // Can switch to phone for individual talks, not team/press.
  assert.equal(canSwitchTalkToPhone({ kind: "player", player: 7 }), true);
  assert.equal(canSwitchTalkToPhone({ kind: "staff", staff: 2 }), true);
  assert.equal(canSwitchTalkToPhone({ kind: "team" }), false);
  assert.equal(canSwitchTalkToPhone({ kind: "press", fixture: null }), false);
});

test("evaluateTalkStartRisk warns for mandatory meetings today even with no match", () => {
  const board = makeEntry({ id: 10, title: "Board meeting", kind: "board_meeting", auto: false, minute: 14 * 60, place: "boardroom" });
  const view = makeView({
    now: { date: "2026-08-15", slot: "afternoon", minute: 13 * 60 + 45, place: "office", away: null, day_over: false },
    today: [board],
  });

  // 13:45 + 30m face-to-face + 5m to boardroom = 14:20 -> 20m late for 14:00 Board meeting!
  const risk = evaluateTalkStartRisk(view, { kind: "player", player: 9 }, null);
  assert.ok(risk);
  assert.equal(risk.conflictKind, "mandatory_meeting_late");
  assert.equal(risk.severity, "late");
  assert.equal(risk.isMatch, false);
  assert.equal(risk.goNowLabel, "Go to Board meeting");
  assert.match(risk.title, /late for Board meeting/);
});

test("evaluateActivityRisk distinguishes mandatory missed vs delegated meetings and diary events", () => {
  const delegated = makeEntry({ id: 20, title: "Staff briefing", kind: "club_meeting", auto: true, minute: 10 * 60, place: "office" });
  const media = makeEntry({ id: 21, title: "TV / radio interview", kind: "media_spot", auto: false, minute: 15 * 60, place: "press_room" });

  // Delegated meeting clash
  const viewDel = makeView({
    now: { date: "2026-08-15", slot: "morning", minute: 9 * 60 + 50, place: "office", away: null, day_over: false },
    today: [delegated],
  });
  const delRisk = evaluateActivityRisk(viewDel, "Watching training (60 min)", 60, "Watch anyway");
  assert.ok(delRisk);
  assert.equal(delRisk.conflictKind, "delegated_meeting");
  assert.match(delRisk.body, /without you/);

  // Non-meeting diary event missed (14:50 + 90m = 16:20 > 16:00 end of 60m media_spot)
  const viewMedia = makeView({
    now: { date: "2026-08-15", slot: "afternoon", minute: 14 * 60 + 50, place: "office", away: null, day_over: false },
    today: [media],
  });
  const mediaRisk = evaluateActivityRisk(viewMedia, "Watching academy (90 min)", 90, "Watch anyway");
  assert.ok(mediaRisk);
  assert.equal(mediaRisk.conflictKind, "event_missed");
  assert.equal(mediaRisk.severity, "absent");

  // Excluding the entry itself (e.g. opening that meeting) produces no self-conflict
  const selfExcluded = evaluateActivityRisk(viewMedia, "Attending interview", 60, "Attend", { excludeEntryId: 21 });
  assert.equal(selfExcluded, null);
});

test("multi-conflict prioritization headlines match and lists secondary meetings", () => {
  const match = makeMatch({ kickoff_minute: 15 * 60, kickoff: "15:00", arrival_minute: 14 * 60, arrival: "14:00", at_stadium: false, travel_to_stadium: 20 });
  const presser = makeEntry({ id: 30, title: "Press conference", kind: "press_conference", auto: false, minute: 14 * 60, place: "press_room" });
  const view = makeView({
    now: { date: "2026-08-15", slot: "afternoon", minute: 14 * 60 + 40, place: "office", away: null, day_over: false },
    match_today: match,
    today: [presser],
  });

  const risk = evaluateActivityRisk(view, "Unwinding at home", 120, "Unwind anyway");
  assert.ok(risk);
  assert.equal(risk.conflictKind, "match_absent");
  assert.equal(risk.secondaryConflicts.length, 1);
  assert.match(risk.secondaryConflicts[0], /Press conference/);
});

test("evaluateActivityRisk flags live scout match at current stadium", () => {
  const view = makeView({
    now: { date: "2026-08-15", slot: "afternoon", minute: 14 * 60 + 45, place: "stadium", away: "Chelsea", day_over: false },
    scout_match_here: {
      fixture_id: 99,
      date: "2026-08-15",
      home_id: 1,
      away_id: 2,
      home_name: "Chelsea",
      away_name: "Spurs",
      competition: "Premier League",
      town: "London",
      km: 12,
      minutes: 25,
      kickoff: "15:00",
      targets: [],
      loanees: [],
      next_opponent: false,
    },
    scouted_today: false,
  });

  const risk = evaluateTalkStartRisk(view, { kind: "agent", player: 5 }, null);
  assert.ok(risk);
  assert.equal(risk.conflictKind, "scout_match");
  assert.match(risk.body, /Chelsea vs Spurs/);
});

test("evaluateMoveRisk allows heading directly to event venue or match stadium", () => {
  const board = makeEntry({ id: 40, title: "Board meeting", kind: "board_meeting", auto: false, minute: 14 * 60, place: "boardroom" });
  const view = makeView({
    now: { date: "2026-08-15", slot: "afternoon", minute: 14 * 60 + 10, place: "office", away: null, day_over: false },
    today: [board],
  });

  // Moving directly to boardroom -> allowed!
  assert.equal(
    evaluateMoveRisk(view, { place: "boardroom", title: "Boardroom", minutes: 5, here_town: true, minutes_to_match_stadium: null }),
    null,
  );
  // Moving away to town -> warns about Board meeting!
  const riskTown = evaluateMoveRisk(view, { place: "town", title: "Town", minutes: 20, here_town: true, minutes_to_match_stadium: null });
  assert.ok(riskTown);
  assert.equal(riskTown.conflictKind, "mandatory_meeting_late");
});

test("evaluateTalkFinishRisk warns when 2nd half (+15m/+30m) would clash", () => {
  const view = makeView({
    now: { date: "2026-08-15", slot: "afternoon", minute: 12 * 60 + 25, place: "stadium", away: null, day_over: false },
    match_today: makeMatch({ kickoff_minute: 12 * 60 + 30, kickoff: "12:30", at_stadium: true, travel_to_stadium: 0 }),
  });

  // Timed 1-on-1 finish (+15m -> 12:40) is 10m late for 12:30 KO!
  const finishRisk = evaluateTalkFinishRisk(view, true, false);
  assert.ok(finishRisk);
  assert.equal(finishRisk.conflictKind, "match_late");
  assert.equal(finishRisk.confirmLabel, "End normally (+15m)");

  // Non-timed (phone) talk finish -> 0m, no risk!
  assert.equal(evaluateTalkFinishRisk(view, false, false), null);
});

test("getEventPillState escalates for overdue and imminent meetings when no match today", () => {
  const board = makeEntry({ id: 50, title: "Board meeting", kind: "board_meeting", auto: false, minute: 14 * 60, place: "boardroom" });

  // 10 minutes before start -> SOON (amber prematch style)
  const soonView = makeView({
    now: { date: "2026-08-15", slot: "afternoon", minute: 13 * 60 + 50, place: "office", away: null, day_over: false },
    today: [board],
  });
  const soonPill = getEventPillState(soonView);
  assert.equal(soonPill?.severity, "prematch");
  assert.equal(soonPill?.kicker, "SOON");
  assert.equal(soonPill?.label, "Board meeting");

  // 20 minutes past start -> OVERDUE (red late style)
  const lateView = makeView({
    now: { date: "2026-08-15", slot: "afternoon", minute: 14 * 60 + 20, place: "office", away: null, day_over: false },
    today: [board],
  });
  const latePill = getEventPillState(lateView);
  assert.equal(latePill?.severity, "late");
  assert.equal(latePill?.kicker, "OVERDUE");
  assert.ok(evaluatePostActionAlert(lateView));
});

test("evaluateWaitRisk & evaluateVisitClubRisk still guard matchday and wait targets stop at arrival & KO", () => {
  const match = makeMatch({ at_stadium: false, travel_to_stadium: 30, venue_town: "London" });
  const view = makeView({
    now: { date: "2026-08-15", slot: "morning", minute: 11 * 60 + 45, place: "office", away: null, day_over: false },
    match_today: match,
  });

  assert.equal(computeWaitTarget(11 * 60 + 15, 60, match, null), 11 * 60 + 30);
  assert.equal(computeWaitTarget(12 * 60, 60, match, null), 12 * 60 + 30);

  const waitRisk = evaluateWaitRisk(view, 30);
  assert.ok(waitRisk);
  assert.equal(waitRisk.conflictKind, "match_late");

  const clubRisk = evaluateVisitClubRisk(view, "Liverpool", 90, "Liverpool");
  assert.ok(clubRisk);
  assert.equal(clubRisk.severity, "absent");

  const btn = getWaitUntilButton(12 * 60 + 50, ["12:30", "Match"], match);
  assert.equal(btn?.isGoToMatch, true);
  assert.equal(btn?.label, "Go to match");
});
