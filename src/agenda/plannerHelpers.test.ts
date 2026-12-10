import test from "node:test";
import assert from "node:assert/strict";
import {
  activityMeta,
  buildDayHourlyCells,
  clubSuggestionsForDay,
  entriesInCell,
  slotForMinute,
  suggestNextFreeMinute,
} from "./plannerHelpers";
import type { DayCell, EntryView } from "./types";

function makeEntry(overrides: Partial<EntryView> & { id: number; date: string }): EntryView {
  return {
    slot: "afternoon",
    minute: 14 * 60,
    kind: "training",
    title: "Training",
    status: "planned",
    mandatory: false,
    routine: false,
    place: "Training ground",
    guests: [],
    note: "",
    ...overrides,
  };
}

const SAMPLE_WEEK: DayCell[] = [
  { date: "2026-07-03", label: "Fri 3 Jul", matchday: false, morning: null, afternoon: null, evening: null },
  { date: "2026-07-04", label: "Sat 4 Jul", matchday: true, morning: null, afternoon: null, evening: null },
  { date: "2026-07-05", label: "Sun 5 Jul", matchday: false, morning: null, afternoon: null, evening: null },
  { date: "2026-07-06", label: "Mon 6 Jul", matchday: false, morning: null, afternoon: null, evening: null },
];

test("activityMeta provides distinct colors and icons per activity type", () => {
  const tr = activityMeta("training");
  const mt = activityMeta("team_meeting");
  const pr = activityMeta("press_conference");
  const ma = activityMeta("match");
  assert.notEqual(tr.color, mt.color);
  assert.notEqual(mt.color, pr.color);
  assert.notEqual(tr.icon, ma.icon);
  assert.ok(tr.icon.length > 0 && ma.icon.length > 0);
});

test("entriesInCell stacks multiple timed activities in the same afternoon slot in chronological order", () => {
  const entries: EntryView[] = [
    makeEntry({ id: 2, date: "2026-07-06", slot: "afternoon", minute: 15 * 60, kind: "team_meeting", title: "Team meeting" }),
    makeEntry({ id: 1, date: "2026-07-06", slot: "afternoon", minute: 14 * 60, kind: "training", title: "Training" }),
    makeEntry({ id: 3, date: "2026-07-06", slot: "afternoon", minute: 16 * 60, kind: "club_meeting", title: "Cancelled", status: "cancelled" }),
  ];

  assert.equal(slotForMinute(14 * 60), "afternoon");
  assert.equal(slotForMinute(15 * 60), "afternoon");

  const cell = entriesInCell("2026-07-06", "afternoon", entries);
  assert.deepEqual(
    cell.map((e) => [e.minute, e.title]),
    [
      [14 * 60, "Training"],
      [15 * 60, "Team meeting"],
    ],
  );
});

test("suggestNextFreeMinute allows 14:00 Training followed by 15:00 Meeting without conflict", () => {
  const entries: EntryView[] = [
    makeEntry({ id: 1, date: "2026-07-06", slot: "afternoon", minute: 14 * 60, kind: "training", title: "Training" }),
  ];
  assert.equal(suggestNextFreeMinute("2026-07-06", "afternoon", entries, 60), 15 * 60);

  const withMeeting: EntryView[] = [
    ...entries,
    makeEntry({ id: 2, date: "2026-07-06", slot: "afternoon", minute: 15 * 60, kind: "team_meeting", title: "Meeting" }),
  ];
  assert.equal(suggestNextFreeMinute("2026-07-06", "afternoon", withMeeting, 60), 16 * 60);
});

test("clubSuggestionsForDay populates match prep before matchday, recovery after matchday, and weekday training", () => {
  // Fri 3 Jul (day before Sat 4 Jul matchday) -> Match prep training
  const fri = clubSuggestionsForDay(0, SAMPLE_WEEK, []);
  assert.equal(fri.length, 1);
  assert.equal(fri[0].title, "Match prep training");
  assert.equal(fri[0].styleKind, "training");

  // Sat 4 Jul (matchday) -> no extra suggestion
  assert.equal(clubSuggestionsForDay(1, SAMPLE_WEEK, []).length, 0);

  // Sun 5 Jul (day after matchday) -> Recovery session
  const sun = clubSuggestionsForDay(2, SAMPLE_WEEK, []);
  assert.equal(sun.length, 1);
  assert.equal(sun[0].title, "Recovery session");
  assert.equal(sun[0].styleKind, "recovery");

  // Mon 6 Jul -> suppressed once user books training
  const monWithTraining = clubSuggestionsForDay(3, SAMPLE_WEEK, [
    makeEntry({ id: 10, date: "2026-07-06", slot: "morning", minute: 10 * 60, kind: "training" }),
  ]);
  assert.equal(monWithTraining.length, 0);
});

test("buildDayHourlyCells places 14:00 training and 15:00 meeting in distinct hourly cells", () => {
  const entries: EntryView[] = [
    makeEntry({ id: 1, date: "2026-07-06", slot: "afternoon", minute: 14 * 60, kind: "training", title: "Training" }),
    makeEntry({ id: 2, date: "2026-07-06", slot: "afternoon", minute: 15 * 60, kind: "team_meeting", title: "Team meeting" }),
  ];
  const cells = buildDayHourlyCells(3, SAMPLE_WEEK, entries, "2026-07-03", 9 * 60, false);
  const h14 = cells.find((c) => c.hour === 14);
  const h15 = cells.find((c) => c.hour === 15);
  assert.equal(h14?.entries.length, 1);
  assert.equal(h14?.entries[0].title, "Training");
  assert.equal(h15?.entries.length, 1);
  assert.equal(h15?.entries[0].title, "Team meeting");
});
