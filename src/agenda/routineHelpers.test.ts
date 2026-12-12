import test from "node:test";
import assert from "node:assert/strict";
import {
  DEFAULT_DAILY_BLOCKS,
  DEFAULT_TRAINING_RULES,
  SESSION_LOAD_MAP,
  applyPresetToCards,
  buildManagerRoutineCards,
  cadenceSummaryText,
  computeMicrocycleDays,
  formatBlockRange,
  groupRoutineCards,
  patchRoutineCard,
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

test("DEFAULT_DAILY_BLOCKS uses 09:00-12:00, 12:00-14:00 Free & easy, 14:00-17:00, and optional 18:00-20:00 off by default", () => {
  assert.equal(formatBlockRange(DEFAULT_DAILY_BLOCKS.morning_start, DEFAULT_DAILY_BLOCKS.morning_end), "09:00–12:00");
  assert.equal(formatBlockRange(DEFAULT_DAILY_BLOCKS.break_start, DEFAULT_DAILY_BLOCKS.break_end), "12:00–14:00");
  assert.equal(formatBlockRange(DEFAULT_DAILY_BLOCKS.afternoon_start, DEFAULT_DAILY_BLOCKS.afternoon_end), "14:00–17:00");
  assert.equal(formatBlockRange(DEFAULT_DAILY_BLOCKS.extra_start, DEFAULT_DAILY_BLOCKS.extra_end), "18:00–20:00");
  assert.equal(DEFAULT_DAILY_BLOCKS.extra_enabled, false);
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

  // Mon 2026-03-16 = +1MD (starters recover + non-starters sharpness top-up)
  const plus1 = byDate.get("2026-03-16")!;
  assert.equal(plus1.md_tag, "+1MD");
  assert.equal(plus1.after_match, true);
  assert.equal(plus1.non_starter_topup, true);
  assert.equal(plus1.sessions[0], "recovery");

  // Tue 2026-03-17 = +2MD (auto squad rest day since next match is 5 days away)
  const plus2 = byDate.get("2026-03-17")!;
  assert.equal(plus2.md_tag, "+2MD");
  assert.equal(plus2.rest_day, true);
  assert.deepEqual(plus2.sessions, ["rest", "rest", "rest"]);

  // Wed 2026-03-18: optional extra slot (team_bonding) is suppressed when extra_enabled is false
  const wed = byDate.get("2026-03-18")!;
  assert.equal(wed.sessions[2], "rest");

  // Fri 2026-03-20 = -2MD (Opponent review injected)
  const minus2 = byDate.get("2026-03-20")!;
  assert.equal(minus2.md_tag, "-2MD");
  assert.ok(minus2.sessions.includes("opponent_review"));
});

test("computeMicrocycleDays respects optional extra_enabled toggle and congested-week auto-trim", () => {
  // Congested week: matches on 2026-03-21 (Sat) and 2026-03-24 (Tue) -> Wed 2026-03-18 is in 7d window if another match is 2026-03-15
  const daysExtraOn = computeMicrocycleDays({
    startDate: "2026-03-15",
    daysCount: 10,
    matches: { "2026-03-15": "MRY", "2026-03-19": "BAR", "2026-03-22": "AVL" },
    schedule: STANDARD_SCHEDULE,
    intensity: "normal",
    rules: DEFAULT_TRAINING_RULES,
    dailyBlocks: { ...DEFAULT_DAILY_BLOCKS, extra_enabled: true },
    sessionLoads: SESSION_LOAD_MAP,
  });

  const byDate = new Map(daysExtraOn.map((d) => [d.date, d]));
  // Tue 2026-03-17 is +2MD after 15th, BUT match on 19th is only 2 days away -> NO rest day, becomes -2MD!
  const tue = byDate.get("2026-03-17")!;
  assert.equal(tue.rest_day, false);
  assert.equal(tue.md_tag, "-2MD");
  assert.equal(tue.congested, true);

  // Wed 2026-03-18 has extra_enabled=true so slot 2 team_bonding stays intact
  const wed = byDate.get("2026-03-18")!;
  assert.equal(wed.sessions[2], "team_bonding");
});
