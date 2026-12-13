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

test("buildDayHourlyCells mirrors First Team squad_hours while letting board/press/personal activities take priority", () => {
  const weekWithSquad: DayCell[] = [
    {
      date: "2026-08-18",
      slots: [null, null, null],
      entry_ids: [null, null, null],
      matchday: false,
      squad_hours: [
        { minute: 9 * 60, title: "Staff briefing", kind: "club_meeting" },
        { minute: 10 * 60, title: "Team shape", kind: "training" },
        { minute: 14 * 60, title: "Finishing", kind: "training" },
      ],
    },
    {
      date: "2026-08-17",
      slots: [null, null, null],
      entry_ids: [null, null, null],
      matchday: false,
      md_tag: "+2MD",
      rest_day: true,
      squad_hours: [],
    },
  ];
  const personalEntries: EntryView[] = [
    makeEntry({ id: 1, date: "2026-08-18", slot: "afternoon", minute: 14 * 60, kind: "board_meeting", title: "Board meeting" }),
    makeEntry({ id: 2, date: "2026-08-18", slot: "morning", minute: 9 * 60, kind: "club_meeting", title: "Weekly staff meeting" }),
  ];

  const cells = buildDayHourlyCells(0, weekWithSquad, personalEntries, "2026-08-16", 8 * 60, false);
  // 09:00 matching club_meeting deduplicates cleanly (no duplicate squadSession or Asst. covering)
  const h9 = cells.find((c) => c.hour === 9)!;
  assert.equal(h9.entries.length, 1);
  assert.equal(h9.squadSession, null);
  assert.equal(h9.squadCoveredByAsst, null);

  // 10:00 follows First Team Team shape directly
  const h10 = cells.find((c) => c.hour === 10)!;
  assert.equal(h10.squadSession?.title, "Team shape");
  assert.equal(h10.squadCoveredByAsst, null);

  // 14:00 Board meeting takes precedence and Finishing shows as assistant-covered
  const h14 = cells.find((c) => c.hour === 14)!;
  assert.equal(h14.entries[0].title, "Board meeting");
  assert.equal(h14.squadSession, null);
  assert.equal(h14.squadCoveredByAsst?.title, "Finishing");

  // +2MD rest day shows Squad rest day indicator and zero fake weekday suggestions
  const restCells = buildDayHourlyCells(1, weekWithSquad, [], "2026-08-16", 8 * 60, false);
  assert.equal(restCells.find((c) => c.hour === 9)?.isSquadRestDay, true);
  assert.equal(restCells.every((c) => c.suggestion === null), true);
});

test("buildDayHourlyCells on unplanned Week 3+ dates renders confirmed meetings & matches only (no fake training)", () => {
  const week3: DayCell[] = [
    {
      date: "2026-09-02",
      slots: [null, "Board meeting", null],
      entry_ids: [null, 99, null],
      matchday: false,
      planned: false,
      venue: "Boardroom",
      venue_key: "boardroom",
      squad_hours: [],
    },
    {
      date: "2026-09-05",
      slots: [null, "Match", null],
      entry_ids: [null, null, null],
      matchday: true,
      planned: false,
      match_label: "@ ARS",
      match_kickoff: 17 * 60,
      venue: "Away · ARS",
      venue_key: "away_stadium",
      squad_hours: [],
    },
  ];
  const entries: EntryView[] = [
    makeEntry({
      id: 99,
      date: "2026-09-02",
      slot: "afternoon",
      minute: 14 * 60,
      kind: "board_meeting",
      title: "Monthly board review",
      place: "boardroom",
    }),
  ];

  const wedCells = buildDayHourlyCells(0, week3, entries, "2026-08-16", 8 * 60, false);
  assert.equal(wedCells.find((c) => c.hour === 14)?.entries[0].title, "Monthly board review");
  assert.equal(wedCells.every((c) => c.squadSession === null && c.suggestion === null && !c.isSquadRestDay), true);

  const satCells = buildDayHourlyCells(1, week3, entries, "2026-08-16", 8 * 60, false);
  assert.equal(satCells.find((c) => c.hour === 17)?.isMatchStart, true);
  assert.equal(satCells.every((c) => c.squadSession === null && c.suggestion === null), true);
});


