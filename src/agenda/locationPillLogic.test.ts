import test from "node:test";
import assert from "node:assert/strict";
import { computeCompactLocationPill } from "./locationPillLogic";
import type { MatchPillState } from "./matchdayGuard";

const baseView = {
  now: {
    date: "2026-07-16",
    slot: "evening" as const,
    minute: 18 * 60,
    place: "training_ground" as const,
    away: null,
    day_over: false,
  },
  town: "London",
  clock: "18:00",
  ongoing: null,
  coming_up: null as [string, string] | null,
};

test("normal free time renders place and town without urgent dot", () => {
  const pill = computeCompactLocationPill(baseView, null);
  assert.equal(pill.tone, "normal");
  assert.equal(pill.showStatusDot, false);
  assert.equal(pill.primaryText, "Training ground · London");
  assert.equal(pill.nextUpLabel, null);
});

test("routine NEXT event stays calm in Tier 2 and exposes nextUpLabel for popover", () => {
  const pill = computeCompactLocationPill(
    {
      ...baseView,
      clock: "08:00",
      coming_up: ["10:00", "Tactical Briefing"],
    },
    null,
  );
  assert.equal(pill.tone, "normal");
  assert.equal(pill.showStatusDot, false);
  assert.equal(pill.primaryText, "Training ground · London");
  assert.equal(pill.nextUpLabel, "Tactical Briefing · 10:00");
  assert.match(pill.tooltip, /Tactical Briefing · 10:00/);
});

test("ongoing live meeting surfaces inside the fixed pill with ongoing tone", () => {
  const pill = computeCompactLocationPill(
    {
      ...baseView,
      clock: "09:15",
      ongoing: {
        entry: 42,
        title: "Staff Meeting",
        ends: "10:00",
        remaining: 45,
        can_hand_over: true,
        urgent: false,
      },
    },
    null,
  );
  assert.equal(pill.tone, "ongoing");
  assert.equal(pill.showStatusDot, true);
  assert.equal(pill.primaryText, "NOW · Staff Meeting");
  assert.equal(pill.nextUpLabel, null);
});

test("pre-match alert surfaces with urgent tone inside fixed pill", () => {
  const matchPill: MatchPillState = {
    severity: "prematch",
    kicker: "PRE-MATCH",
    label: "Matchday",
    timeLabel: "15:00",
    tooltip: "Kick-off at 15:00 — head to the stadium.",
    actionDirectToMatch: true,
    lateMinutes: 0,
    summary: "Kick-off vs Nottingham Forest at 15:00",
    targetKind: "match",
    actionLabel: "Go to match",
  };
  const pill = computeCompactLocationPill(
    { ...baseView, clock: "13:30" },
    matchPill,
  );
  assert.equal(pill.tone, "urgent");
  assert.equal(pill.showStatusDot, true);
  assert.equal(pill.primaryText, "PRE-MATCH · London");
});

test("late or absent alert escalates to critical tone", () => {
  const matchPill: MatchPillState = {
    severity: "late",
    kicker: "LATE",
    label: "Matchday",
    timeLabel: "15:00",
    tooltip: "You are late for kick-off!",
    actionDirectToMatch: true,
    lateMinutes: 15,
    summary: "Running 15 min late for kick-off",
    targetKind: "match",
    actionLabel: "Go to match now",
  };
  const pill = computeCompactLocationPill(
    { ...baseView, clock: "14:55" },
    matchPill,
  );
  assert.equal(pill.tone, "critical");
  assert.equal(pill.showStatusDot, true);
  assert.equal(pill.primaryText, "LATE · Matchday");
});

test("derives morning, afternoon, evening, and day-over period labels from current time", () => {
  const morning = computeCompactLocationPill(
    {
      ...baseView,
      now: { ...baseView.now, slot: "morning", minute: 10 * 60 + 45 },
      clock: "10:45",
    },
    null,
  );
  assert.equal(morning.period, "morning");
  assert.equal(morning.periodLabel, "Morning");

  const afternoon = computeCompactLocationPill(
    {
      ...baseView,
      now: { ...baseView.now, slot: "afternoon", minute: 14 * 60 + 15 },
      clock: "14:15",
    },
    null,
  );
  assert.equal(afternoon.period, "afternoon");
  assert.equal(afternoon.periodLabel, "Afternoon");

  const evening = computeCompactLocationPill(
    {
      ...baseView,
      now: { ...baseView.now, slot: "evening", minute: 19 * 60 },
      clock: "19:00",
    },
    null,
  );
  assert.equal(evening.period, "evening");
  assert.equal(evening.periodLabel, "Evening");

  const dayOver = computeCompactLocationPill(
    {
      ...baseView,
      now: { ...baseView.now, slot: "evening", minute: 23 * 60, day_over: true },
      clock: "23:00",
    },
    null,
  );
  assert.equal(dayOver.period, "evening");
  assert.equal(dayOver.periodLabel, "Day over");
});
