import test from "node:test";
import assert from "node:assert/strict";
import {
  DAY_START_TIME_OPTIONS,
  DEFAULT_DAILY_BLOCKS,
  DEFAULT_DAY_START_MINUTE,
  DEFAULT_TRAINING_RULES,
  HOURLY_PRESETS,
  SESSION_LOAD_MAP,
  applyPresetToCards,
  buildManagerRoutineCards,
  cadenceSummaryText,
  collapseHourlyRuns,
  computeDayPrimaryVenue,
  computeHourlyDayLoad,
  computeMicrocycleDays,
  computePresenceSummary,
  effectiveDayStart,
  exceptionVenueTag,
  formatBlockRange,
  formatDateRangeLabel,
  formatDayStartSummary,
  groupRoutineCards,
  mondayOfIso,
  patchRoutineCard,
  pickVacantMeetingMinute,
  planAssistantWeek,
  repeatWeight,
  resolvePreviewDayStart,
  validateDailyBlocks,
} from "./routineHelpers";
import type { Session } from "../types";

const STANDARD_SCHEDULE: Session[][] = [
  ["endurance", "ball_mastery", "rest"],
  ["shape", "finishing", "rest"],
  ["speed", "defending", "team_bonding"],
  ["attacking_play", "match_practice", "rest"],
  ["game_reading", "set_pieces", "rest"],
  ["opponent_review", "shape", "rest"],
  ["recovery", "rest", "rest"],
];

test("DEFAULT_DAILY_BLOCKS uses 09:00-12:00, 12:00-14:00 Free & easy, 14:00-18:00 Afternoon, and 18:00-22:00 Extra hours", () => {
  assert.equal(formatBlockRange(DEFAULT_DAILY_BLOCKS.morning_start, DEFAULT_DAILY_BLOCKS.morning_end), "09:00–12:00");
  assert.equal(formatBlockRange(DEFAULT_DAILY_BLOCKS.break_start, DEFAULT_DAILY_BLOCKS.break_end), "12:00–14:00");
  assert.equal(formatBlockRange(DEFAULT_DAILY_BLOCKS.afternoon_start, DEFAULT_DAILY_BLOCKS.afternoon_end), "14:00–18:00");
  assert.equal(formatBlockRange(DEFAULT_DAILY_BLOCKS.extra_start, DEFAULT_DAILY_BLOCKS.extra_end), "18:00–22:00");
  assert.equal(DEFAULT_DAILY_BLOCKS.extra_enabled, true);
  assert.equal(validateDailyBlocks(DEFAULT_DAILY_BLOCKS), null);
});

test("validateDailyBlocks rejects overlapping or out-of-range hours", () => {
  assert.ok(validateDailyBlocks({ ...DEFAULT_DAILY_BLOCKS, morning_start: 5 * 60 }));
  assert.ok(validateDailyBlocks({ ...DEFAULT_DAILY_BLOCKS, morning_end: 13 * 60, break_start: 12 * 60 }));
  assert.ok(validateDailyBlocks({ ...DEFAULT_DAILY_BLOCKS, afternoon_end: 19 * 60, extra_start: 18 * 60 }));
  assert.ok(validateDailyBlocks({ ...DEFAULT_DAILY_BLOCKS, extra_end: 23 * 60 }));
});

test("groupRoutineCards organises all 14 manager routines across Press, Staff, Squad, Board, and Training", () => {
  const cards = buildManagerRoutineCards(true, false);
  assert.equal(cards.length, 14);
  const groups = groupRoutineCards(cards);
  assert.deepEqual(
    groups.map((g) => [g.section.id, g.cards.length]),
    [
      ["press", 3],
      ["staff", 5],
      ["squad", 4],
      ["board", 1],
      ["training", 1],
    ],
  );
  // Every routine has a unique canonical key matching the Rust backend
  const keys = new Set(cards.map((c) => c.routine.key));
  assert.equal(keys.size, 14);
  for (const expected of [
    "press_pre_match",
    "press_tunnel",
    "press_milestones",
    "staff_weekly",
    "staff_pre_match",
    "staff_post_match",
    "staff_recruitment",
    "staff_academy",
    "squad_weekly",
    "squad_game_plan",
    "squad_post_review",
    "squad_leadership",
    "board_monthly",
    "training_daily",
  ]) {
    assert.ok(keys.has(expected), `missing canonical routine key ${expected}`);
  }
});

test("presets configure Recommended, Hands-on, Light, and Off consistently", () => {
  const base = buildManagerRoutineCards(true, false);

  const off = applyPresetToCards(base, "off", true);
  assert.ok(off.every((c) => !c.routine.on));

  const handsOn = applyPresetToCards(base, "hands_on", true);
  assert.ok(handsOn.every((c) => c.routine.on && !c.routine.auto && c.routine.attendance === "always"));

  const light = applyPresetToCards(base, "light", true);
  const activeLight = light.filter((c) => c.routine.on).map((c) => c.routine.key);
  assert.ok(activeLight.includes("press_pre_match"));
  assert.ok(activeLight.includes("board_monthly"));
  assert.ok(!activeLight.includes("staff_weekly"));

  const rec = applyPresetToCards(base, "recommended", true);
  const tunnel = rec.find((c) => c.routine.key === "press_tunnel");
  assert.equal(tunnel?.routine.attendance, "big_games");
});

test("patchRoutineCard updates a single routine by key without affecting sibling routines of the same Kind", () => {
  const base = buildManagerRoutineCards(true, false);
  const recruit = base.find((c) => c.routine.key === "staff_recruitment")!;
  const updated = patchRoutineCard(
    base,
    { ...recruit.routine, cadence: { every: "monthly" }, window_boost: false },
    true,
  );
  const nextRecruit = updated.find((c) => c.routine.key === "staff_recruitment")!;
  const weeklyStaff = updated.find((c) => c.routine.key === "staff_weekly")!;
  assert.equal(nextRecruit.routine.cadence.every, "monthly");
  assert.equal(nextRecruit.window_boost_active, false);
  assert.equal(weeklyStaff.routine.cadence.every, "weekly");
});

test("cadenceSummaryText reflects window boost and congested auto-trim notes", () => {
  assert.match(cadenceSummaryText({ every: "twice_monthly" }, true, true, true), /Boosted to weekly/);
  assert.match(cadenceSummaryText({ every: "weekly_if_quiet", weekday: 3 }, true, false, false), /Thu if quiet for 7 days.*Auto-trimmed/);
});

test("computeMicrocycleDays applies MD, +1MD recovery + non-starter top-up, +2MD auto rest day, -2MD opponent prep, and -1MD sharpness", () => {
  // Single match on Sun 2026-03-15, next match Sun 2026-03-22 (7 days gap -> +2MD rest day on Tue 2026-03-17)
  const days = computeMicrocycleDays({
    startDate: "2026-03-14",
    daysCount: 10,
    matches: { "2026-03-15": "MRY", "2026-03-22": "AVL" },
    schedule: STANDARD_SCHEDULE,
    hourly: HOURLY_PRESETS.standard,
    intensity: "normal",
    rules: DEFAULT_TRAINING_RULES,
    dailyBlocks: DEFAULT_DAILY_BLOCKS,
    sessionLoads: SESSION_LOAD_MAP,
  });

  const byDate = new Map(days.map((d) => [d.date, d]));

  // Sat 2026-03-14 = -1MD
  assert.equal(byDate.get("2026-03-14")?.md_tag, "-1MD");

  // Sun 2026-03-15 = MD
  const md = byDate.get("2026-03-15")!;
  assert.equal(md.md_tag, "MD");
  assert.equal(md.match_today, "MRY");

  // Mon 2026-03-16 = +1MD (starters recover 2h + post-match review + non-starters sharpness top-up)
  const plus1 = byDate.get("2026-03-16")!;
  assert.equal(plus1.md_tag, "+1MD");
  assert.equal(plus1.after_match, true);
  assert.equal(plus1.non_starter_topup, true);
  assert.equal(plus1.sessions[0], "recovery");
  assert.deepEqual(plus1.hourly?.slice(0, 5), ["recovery", "recovery", "post_match_review", "free_easy", "free_easy"]);

  // Tue 2026-03-17 = +2MD (auto squad rest day since next match is 5 days away)
  const plus2 = byDate.get("2026-03-17")!;
  assert.equal(plus2.md_tag, "+2MD");
  assert.equal(plus2.rest_day, true);
  assert.deepEqual(plus2.sessions, ["rest", "rest", "rest"]);

  // Wed 2026-03-18: Extra hours are always enabled (18:00 team_bonding stays at index 9)
  const wed = byDate.get("2026-03-18")!;
  assert.equal(wed.sessions[2], "team_bonding");
  assert.equal(wed.hourly?.[9], "team_bonding");

  // Fri 2026-03-20 = -2MD (Opponent review / game plan injected)
  const minus2 = byDate.get("2026-03-20")!;
  assert.equal(minus2.md_tag, "-2MD");
  assert.ok(minus2.sessions.includes("opponent_review"));
});

test("computeMicrocycleDays handles congested-week auto-trim and 13-hour Extra hours", () => {
  const daysCongested = computeMicrocycleDays({
    startDate: "2026-03-15",
    daysCount: 10,
    matches: { "2026-03-15": "MRY", "2026-03-19": "BAR", "2026-03-22": "AVL" },
    schedule: STANDARD_SCHEDULE,
    hourly: HOURLY_PRESETS.standard,
    intensity: "normal",
    rules: DEFAULT_TRAINING_RULES,
    dailyBlocks: DEFAULT_DAILY_BLOCKS,
    sessionLoads: SESSION_LOAD_MAP,
  });

  const byDate = new Map(daysCongested.map((d) => [d.date, d]));
  const tue = byDate.get("2026-03-17")!;
  assert.equal(tue.rest_day, false);
  assert.equal(tue.md_tag, "-2MD");
  assert.equal(tue.congested, true);

  // Wed 2026-03-18 keeps 18:00 team_bonding intact (index 9)
  const wed = byDate.get("2026-03-18")!;
  assert.equal(wed.sessions[2], "team_bonding");
  assert.equal(wed.hourly?.[9], "team_bonding");
});

test("1-hour stackable modules apply diminishing returns, back-to-back heavy strain, and late-night heavy drill warnings", () => {
  assert.equal(repeatWeight(0), 1.0);
  assert.equal(repeatWeight(1), 0.75);
  assert.equal(repeatWeight(2), 0.55);

  // Monday stack: 09:00 Recovery, 10:00 Recovery, 11:00 Post-match review, 12:00 & 13:00 Free & easy
  const mon: Session[] = ["recovery", "recovery", "post_match_review", "free_easy", "free_easy", "rest", "rest", "rest", "rest", "rest", "rest", "rest", "rest"];
  const monRes = computeHourlyDayLoad(mon);
  assert.equal(monRes.load, 0.28);
  assert.deepEqual(monRes.heavyStackIndices, []);
  assert.deepEqual(monRes.lateNightIndices, []);

  // Adjacent identical modules collapse cleanly for summary timelines
  const runs = collapseHourlyRuns(mon);
  assert.equal(runs.length, 2);
  assert.equal(runs[0].session, "recovery");
  assert.equal(runs[0].count, 2);
  assert.equal(runs[0].startMin, 9 * 60);
  assert.equal(runs[0].endMin, 11 * 60);
  assert.equal(runs[1].session, "post_match_review");

  // Back-to-back heavy physical drills (Endurance at 09:00 + Speed at 10:00) trigger surcharge & warning index
  const heavyDay: Session[] = ["endurance", "speed", "rest", "free_easy", "free_easy", "rest", "rest", "rest", "rest", "rest", "rest", "rest", "rest"];
  const heavyRes = computeHourlyDayLoad(heavyDay);
  assert.equal(heavyRes.load, 2.55);
  assert.deepEqual(heavyRes.heavyStackIndices, [1]);

  // Separating Endurance and Speed with Defensive Shape removes the consecutive heavy surcharge
  const smartWed: Session[] = ["endurance", "defensive_shape", "speed", "free_easy", "free_easy", "rest", "rest", "rest", "rest", "rest", "rest", "rest", "rest"];
  const wedRes = computeHourlyDayLoad(smartWed);
  assert.deepEqual(wedRes.heavyStackIndices, []);

  // Heavy physical drill at 20:00 (idx 11) triggers late-night surcharge & warning; Team bonding at 21:00 (idx 12) does not
  const lateDay: Session[] = ["rest", "rest", "rest", "free_easy", "free_easy", "rest", "rest", "rest", "rest", "rest", "rest", "endurance", "team_bonding"];
  const lateRes = computeHourlyDayLoad(lateDay);
  // 1.2 (endurance) + 0.25 (late-night surcharge) + 0.2 (team_bonding) = 1.65
  assert.equal(lateRes.load, 1.65);
  assert.deepEqual(lateRes.lateNightIndices, [11]);
});

test("manager presence vs delegation: full attendance = 100%, excused duties avoid trust penalty, chronic unexcused absence triggers trust risk", () => {
  // Delegating schedule planning while attending pitch still gives 100% efficiency
  const delegatedPresent = computePresenceSummary({
    scheduledHours: 16,
    presentHours: 16,
    excusedHours: 0,
    unexcusedHours: 0,
    assistantName: "Marco Silva",
    assistantRating: 75,
    delegateSchedule: true,
  });
  assert.equal(delegatedPresent.efficiency, 1.0);
  assert.equal(delegatedPresent.trust_risk, false);
  assert.match(delegatedPresent.note, /plans the weekly schedule/i);

  // Excused club duties (press conference / board meeting): ~87% coverage on missed hours, ZERO trust risk
  const excusedOnly = computePresenceSummary({
    scheduledHours: 16,
    presentHours: 12,
    excusedHours: 4,
    unexcusedHours: 0,
    assistantName: "Marco Silva",
    assistantRating: 75,
    delegateSchedule: false,
  });
  assert.ok(excusedOnly.efficiency > 0.94 && excusedOnly.efficiency < 1.0);
  assert.equal(excusedOnly.trust_risk, false);
  assert.match(excusedOnly.note, /no trust penalty/i);

  // Chronic unexcused absence (5 of 16 hours = 31% >= 25% and >= 4h): lower efficiency + trust_risk true
  const chronicAbsent = computePresenceSummary({
    scheduledHours: 16,
    presentHours: 11,
    excusedHours: 0,
    unexcusedHours: 5,
    assistantName: "Marco Silva",
    assistantRating: 75,
    delegateSchedule: true,
  });
  assert.ok(chronicAbsent.efficiency < excusedOnly.efficiency);
  assert.equal(chronicAbsent.trust_risk, true);
  assert.match(chronicAbsent.note, /trust dip/i);
});

test("planAssistantWeek visibly customises 1-hour slots by opponent, weaknesses, personality, and smooths heavy stacks", () => {
  const plan = planAssistantWeek({
    assistantName: "Marco Silva",
    bias: "tactical",
    competence: 78,
    matchesInWeek: 1,
    matchWeekdays: [false, false, false, false, false, true, false],
    avgJaded: 0.2,
    avgSharpness: 0.88,
    familiarity: 0.91,
    cohesion: 0.84,
    setPiecesDrilled: 1,
    drilled: {
      in_possession: 0.88,
      out_of_possession: 0.85,
      pressing: 0.91,
      build_up: 0.87,
      transition: 0.84,
      set_pieces: 0.72,
    },
    ourRep: 76,
    nextOpponent: { name: "Aston Villa", rep: 82 },
  });

  // Even in a normal 1-match league week, assistant visibly customises specific slots!
  assert.ok(plan.assistantTweaks.length >= 2, `expected >= 2 tweaks, got ${plan.assistantTweaks.length}`);
  assert.match(plan.assistantNote, /Marco Silva/);
  assert.match(plan.assistantNote, /Aston Villa/);
  // Stronger opponent triggers defensive_shape + transitions prep on Wednesday afternoon
  assert.equal(plan.hourly[2][5], "defensive_shape");
  assert.equal(plan.hourly[2][6], "transitions");
  // Competent assistant (78 >= 55) breaks up Thursday's default back-to-back MatchPractice stack (10:00 + 11:00)
  assert.equal(computeHourlyDayLoad(plan.hourly[3]).heavyStackIndices.length, 0);

  // Equal-rep opponent + tactical bias must NEVER overwrite each other's slot
  const equalPlan = planAssistantWeek({
    assistantName: "Sebastián Parrilla",
    bias: "tactical",
    competence: 80,
    matchesInWeek: 1,
    matchWeekdays: [false, false, false, false, false, true, false],
    avgJaded: 0.2,
    avgSharpness: 0.72,
    familiarity: 0.9,
    cohesion: 0.85,
    setPiecesDrilled: 2,
    drilled: {
      in_possession: 0.85,
      out_of_possession: 0.85,
      pressing: 0.85,
      build_up: 0.70,
      transition: 0.85,
      set_pieces: 0.85,
    },
    ourRep: 78,
    nextOpponent: { name: "Aston Villa", rep: 79 },
  });
  assert.equal(equalPlan.hourly[1][6], "build_up_play");
  assert.equal(equalPlan.hourly[1][7], "game_reading");
});

test("pickVacantMeetingMinute moves press, staff, and recruitment meetings out of active pitch hours into vacant slots", () => {
  // Friday standard schedule: 09:00 Shape, 10:00 Set pieces, 11:00 Squad meeting, 12:00-14:00 Free & easy, 14:00 Opp review, 15:00 Recovery, 16:00 Rest
  const friday = HOURLY_PRESETS.standard[4];

  // Morning staff briefing should skip busy 09:00-11:00 pitch slots and land on vacant 12:00 (Free & easy)
  const staffMin = pickVacantMeetingMinute({ hours: friday, preferredSlot: "morning" });
  assert.equal(staffMin, 12 * 60);

  // Afternoon press conference should skip busy 14:00 & 15:00 and land on vacant 16:00 (Rest)
  const pressMin = pickVacantMeetingMinute({ hours: friday, preferredSlot: "afternoon" });
  assert.equal(pressMin, 16 * 60);

  // A second afternoon meeting (e.g. recruitment) when 16:00 is already taken moves to vacant 13:00 (midday Free & easy)
  const recruitMin = pickVacantMeetingMinute({
    hours: friday,
    preferredSlot: "afternoon",
    busyRanges: [[16 * 60, 17 * 60]],
  });
  assert.equal(recruitMin, 13 * 60);
});

test("rolling 2-week horizon keeps Week 3+ training unplanned while preserving confirmed matches, events, and early-plan unlocking", () => {
  const days = computeMicrocycleDays({
    startDate: "2026-03-14",
    daysCount: 28,
    matches: {
      "2026-03-15": "MRY",
      "2026-03-22": "AVL",
      "2026-03-29": "ARS",
      "2026-04-05": "NEW",
    },
    matchMeta: {
      "2026-03-15": { opponent: "MRY", away: false, kickoff: 15 * 60 },
      "2026-03-29": { opponent: "ARS", away: true, kickoff: 16 * 60 },
    },
    eventsByDate: {
      "2026-04-01": [
        { minute: 14 * 60, title: "Monthly board review", kind: "board_meeting", place_key: "boardroom", place_label: "Boardroom" },
      ],
    },
    schedule: STANDARD_SCHEDULE,
    hourly: HOURLY_PRESETS.standard,
    intensity: "normal",
    rules: DEFAULT_TRAINING_RULES,
    dailyBlocks: DEFAULT_DAILY_BLOCKS,
    sessionLoads: SESSION_LOAD_MAP,
  });

  // Day 13 (last day of Week 2) is planned; Day 14 (first day of Week 3) is unplanned
  assert.equal(days[13].planned, true);
  assert.equal(days[14].planned, false);
  assert.equal(days[14].load, 0);
  assert.ok(days[14].hourly?.every((s) => s === "rest"));

  // Week 3 away match (2026-03-29) & Week 3 confirmed board meeting (2026-04-01) stay visible even though training is unplanned
  const arsMatch = days.find((d) => d.date === "2026-03-29")!;
  assert.equal(arsMatch.planned, false);
  assert.equal(arsMatch.match_today, "ARS");
  assert.equal(arsMatch.match_away, true);
  assert.equal(arsMatch.venue, "Away · ARS");
  assert.equal(arsMatch.venue_key, "away_stadium");

  const boardDay = days.find((d) => d.date === "2026-04-01")!;
  assert.equal(boardDay.planned, false);
  assert.equal(boardDay.events?.length, 1);
  assert.equal(boardDay.events?.[0].title, "Monthly board review");

  // Clicking "Plan week early" for the week of 2026-03-30 unlocks Mon 30 Mar – Sun 5 Apr while leaving Week 4+ unplanned
  const earlyUnlocked = computeMicrocycleDays({
    startDate: "2026-03-14",
    daysCount: 35,
    matches: { "2026-03-15": "MRY", "2026-03-29": "ARS", "2026-04-05": "NEW" },
    earlyPlannedWeeks: [mondayOfIso("2026-04-01")],
    schedule: STANDARD_SCHEDULE,
    hourly: HOURLY_PRESETS.standard,
    intensity: "normal",
    rules: DEFAULT_TRAINING_RULES,
    dailyBlocks: DEFAULT_DAILY_BLOCKS,
    sessionLoads: SESSION_LOAD_MAP,
  });
  const unlockedWed = earlyUnlocked.find((d) => d.date === "2026-04-01")!;
  assert.equal(unlockedWed.planned, true);
  assert.ok(unlockedWed.load > 0);
  const stillUnplanned = earlyUnlocked.find((d) => d.date === "2026-04-08")!;
  assert.equal(stillUnplanned.planned, false);
});

test("Idea 1 venue display computes primary day venues and shows exception micro-tags ONLY when off-site", () => {
  assert.deepEqual(computeDayPrimaryVenue({ hasTraining: true }), { venue: "Training Ground", venueKey: "training_ground" });
  assert.deepEqual(computeDayPrimaryVenue({ matchToday: "MRY", matchAway: false }), { venue: "Home Stadium", venueKey: "stadium" });
  assert.deepEqual(computeDayPrimaryVenue({ matchToday: "AVL", matchAway: true }), { venue: "Away · AVL", venueKey: "away_stadium" });
  assert.deepEqual(computeDayPrimaryVenue({ restDay: true }), { venue: "Rest Day", venueKey: "home" });
  assert.deepEqual(
    computeDayPrimaryVenue({
      hasTraining: true,
      events: [{ minute: 19 * 60, title: "Travel", kind: "travel", place_key: "hotel", place_label: "Hotel" }],
    }),
    { venue: "Training Ground → Away", venueKey: "training_ground" },
  );

  // Matching venue -> null (zero clutter on routine training slots)
  assert.equal(exceptionVenueTag("training_ground", "training_ground"), null);
  assert.equal(exceptionVenueTag("stadium", "stadium"), null);
  assert.equal(exceptionVenueTag("stadium", "away_stadium"), null);

  // Non-primary venue -> compact exception tag
  assert.equal(exceptionVenueTag("boardroom", "training_ground"), "Boardroom");
  assert.equal(exceptionVenueTag("press_room", "training_ground"), "Press Room");
  assert.equal(exceptionVenueTag("office", "training_ground"), "Office");
  assert.equal(exceptionVenueTag("hotel", "training_ground"), "Away Hotel");

  assert.equal(formatDateRangeLabel("2026-03-14", "2026-03-20"), "14–20 Mar 2026");
  assert.equal(formatDateRangeLabel("2026-03-28", "2026-04-03"), "28 Mar – 3 Apr 2026");
});

test("computeMicrocycleDays sets rest_day=true on any planned non-match day with zero active player sessions", () => {
  const allRestSunday = HOURLY_PRESETS.standard.map((row, idx) =>
    idx === 6 ? row.map(() => "rest" as const) : row,
  );
  const days = computeMicrocycleDays({
    startDate: "2026-07-06", // Monday
    daysCount: 7,
    matches: {}, // No matches at all (so no +2MD trigger)
    schedule: STANDARD_SCHEDULE,
    hourly: allRestSunday,
    intensity: "normal",
    rules: DEFAULT_TRAINING_RULES,
    dailyBlocks: DEFAULT_DAILY_BLOCKS,
    sessionLoads: SESSION_LOAD_MAP,
  });
  const sunday = days.find((d) => d.date === "2026-07-12")!;
  assert.equal(sunday.rest_day, true);
  assert.equal(sunday.venue, "Rest Day");
  const monday = days.find((d) => d.date === "2026-07-06")!;
  assert.equal(monday.rest_day, false);
});

test("day-start helpers default to FirstEvent, start home matchdays at 09:00 Stadium, stay in morning on rest days, and format Custom overrides", () => {
  assert.equal(DEFAULT_DAY_START_MINUTE, 9 * 60);
  assert.equal(DAY_START_TIME_OPTIONS[0], 8 * 60);
  assert.equal(DAY_START_TIME_OPTIONS[DAY_START_TIME_OPTIONS.length - 1], 12 * 60);

  assert.deepEqual(
    effectiveDayStart({ day_start: undefined, start_place: null, start_default: "training_ground" }),
    { mode: "first_event" },
  );
  assert.deepEqual(
    effectiveDayStart({ day_start: undefined, start_place: "office", start_default: "training_ground" }),
    { mode: "custom", minute: 9 * 60, place: "office" },
  );

  const normalDay = resolvePreviewDayStart({ mode: "first_event" }, "training_ground", { matchday: false, rest_day: false });
  assert.equal(normalDay.clock, "09:00");
  assert.equal(normalDay.place, "training_ground");
  assert.equal(formatDayStartSummary({ mode: "first_event" }, normalDay), "First event (09:00 · Training ground)");

  const homeMatch = resolvePreviewDayStart(
    { mode: "first_event" },
    "training_ground",
    { matchday: true, match_label: "v Liverpool", rest_day: false },
  );
  assert.equal(homeMatch.clock, "09:00");
  assert.equal(homeMatch.place, "stadium");
  assert.equal(formatDayStartSummary({ mode: "first_event" }, homeMatch), "First event (09:00 · Stadium)");

  const awayMatch = resolvePreviewDayStart(
    { mode: "first_event" },
    "training_ground",
    { matchday: true, match_label: "@ Arsenal", rest_day: false },
  );
  assert.equal(awayMatch.clock, "09:00");
  assert.equal(awayMatch.place, "training_ground");

  const restDay = resolvePreviewDayStart({ mode: "first_event" }, "training_ground", { matchday: false, rest_day: true });
  assert.equal(restDay.clock, "09:00");
  assert.equal(restDay.place, "training_ground");

  const custom = resolvePreviewDayStart({ mode: "custom", minute: 8 * 60 + 30, place: "home" }, "training_ground");
  assert.equal(custom.clock, "08:30");
  assert.equal(custom.place, "home");
  assert.equal(formatDayStartSummary({ mode: "custom", minute: 8 * 60 + 30, place: "home" }, custom), "Custom (08:30 · Home)");
});

