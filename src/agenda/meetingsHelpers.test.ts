import { describe, it } from "node:test";
import assert from "node:assert/strict";
import type { EntryView } from "./types";
import {
  filterMeetings,
  groupUpcomingMeetings,
  meetingBucketOf,
  meetingCategoryOf,
} from "./meetingsHelpers";

function makeEntry(patch: Partial<EntryView> & { id: number }): EntryView {
  return {
    id: patch.id,
    date: patch.date ?? "2026-07-03",
    slot: patch.slot ?? "morning",
    kind: patch.kind ?? "club_meeting",
    invitees: patch.invitees ?? [],
    urgent: patch.urgent ?? false,
    routine: patch.routine ?? true,
    auto: patch.auto ?? false,
    status: patch.status ?? "planned",
    outcome: patch.outcome ?? null,
    alerted: false,
    club: null,
    fixture: null,
    reached: false,
    minute: patch.minute ?? 600,
    at: null,
    announced: false,
    conv: null,
    warned: false,
    report: patch.report ?? null,
    title: patch.title ?? "Weekly staff meeting",
    place: patch.place ?? "office",
    invitee_names: patch.invitee_names ?? ["Sebastián Parrilla"],
    topics: patch.topics ?? [],
  };
}

describe("meetingsHelpers", () => {
  it("categorizes meeting kinds into press, board, squad, and staff", () => {
    assert.equal(meetingCategoryOf("press_conference"), "press");
    assert.equal(meetingCategoryOf("media_spot"), "press");
    assert.equal(meetingCategoryOf("board_meeting"), "board");
    assert.equal(meetingCategoryOf("team_meeting"), "squad");
    assert.equal(meetingCategoryOf("club_meeting"), "staff");
  });

  it("assigns date buckets relative to today", () => {
    assert.equal(meetingBucketOf("2026-07-03", "2026-07-03"), "today");
    assert.equal(meetingBucketOf("2026-07-05", "2026-07-03"), "week");
    assert.equal(meetingBucketOf("2026-07-10", "2026-07-03"), "week");
    assert.equal(meetingBucketOf("2026-07-11", "2026-07-03"), "later");
  });

  it("filters by category, specialOnly, hideRoutine, and search text", () => {
    const entries = [
      makeEntry({ id: 1, title: "Pre-match press conference", kind: "press_conference", routine: true }),
      makeEntry({ id: 2, title: "Board summer transfer review", kind: "board_meeting", routine: false, invitee_names: ["Reece Sadler"] }),
      makeEntry({ id: 3, title: "Urgent injury crisis briefing", kind: "club_meeting", routine: true, urgent: true }),
    ];

    assert.deepEqual(
      filterMeetings(entries, { category: "press", specialOnly: false, hideRoutine: false, query: "" }).map((e) => e.id),
      [1],
    );
    assert.deepEqual(
      filterMeetings(entries, { category: "all", specialOnly: true, hideRoutine: false, query: "" }).map((e) => e.id),
      [2, 3],
    );
    assert.deepEqual(
      filterMeetings(entries, { category: "all", specialOnly: false, hideRoutine: true, query: "" }).map((e) => e.id),
      [2],
    );
    assert.deepEqual(
      filterMeetings(entries, { category: "all", specialOnly: false, hideRoutine: false, query: "reece" }).map((e) => e.id),
      [2],
    );
  });

  it("groups upcoming meetings into non-empty buckets in chronological order", () => {
    const entries = [
      makeEntry({ id: 1, date: "2026-07-03" }),
      makeEntry({ id: 2, date: "2026-07-07" }),
      makeEntry({ id: 3, date: "2026-07-16" }),
    ];
    const groups = groupUpcomingMeetings(entries, "2026-07-03");
    assert.deepEqual(
      groups.map((g) => [g.key, g.items.map((i) => i.id)]),
      [
        ["today", [1]],
        ["week", [2]],
        ["later", [3]],
      ],
    );
  });
});
