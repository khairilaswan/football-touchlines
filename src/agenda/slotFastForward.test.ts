import test from "node:test";
import assert from "node:assert/strict";
import { findInterveningMeetings, formatSlotTarget, isFutureSlot } from "./slotFastForward";
import type { EntryView } from "./types";

function makeEntry(overrides: Partial<EntryView> & { id: number; date: string }): EntryView {
  return {
    id: overrides.id,
    date: overrides.date,
    slot: overrides.slot ?? "morning",
    kind: overrides.kind ?? "team_meeting",
    invitees: [],
    urgent: false,
    routine: false,
    auto: overrides.auto ?? false,
    status: overrides.status ?? "planned",
    outcome: null,
    alerted: false,
    club: null,
    fixture: null,
    reached: false,
    minute: overrides.minute ?? 600,
    at: null,
    announced: false,
    conv: null,
    warned: false,
    report: null,
    title: overrides.title ?? "Team meeting",
    place: overrides.place ?? "training_ground",
    invitee_names: [],
    topics: [],
  };
}

test("isFutureSlot distinguishes past, current, and future slots accurately", () => {
  assert.equal(isFutureSlot("2026-07-02", 480, false, "2026-07-02", 480), false);
  assert.equal(isFutureSlot("2026-07-02", 480, false, "2026-07-02", 420), false);
  assert.equal(isFutureSlot("2026-07-02", 480, false, "2026-07-02", 600), true);
  assert.equal(isFutureSlot("2026-07-02", 480, true, "2026-07-02", 600), false);
  assert.equal(isFutureSlot("2026-07-02", 1140, true, "2026-07-03", 480), true);
  assert.equal(isFutureSlot("2026-07-02", 480, false, "2026-07-01", 900), false);
});

test("findInterveningMeetings returns only planned non-delegated meetings strictly before target", () => {
  const entries: EntryView[] = [
    // Already past
    makeEntry({ id: 1, date: "2026-07-02", minute: 450, title: "Early brief" }),
    // Non-delegated meeting today at 10:00 -> should be included
    makeEntry({ id: 2, date: "2026-07-02", minute: 600, kind: "press_conference", title: "Press conference" }),
    // Auto-delegated meeting today at 11:00 -> excluded
    makeEntry({ id: 3, date: "2026-07-02", minute: 660, auto: true, title: "Delegated staff sync" }),
    // Non-meeting (training) today at 14:00 -> excluded
    makeEntry({ id: 4, date: "2026-07-02", minute: 840, kind: "training", title: "Training" }),
    // Meeting tomorrow at 11:00 -> included
    makeEntry({ id: 5, date: "2026-07-03", minute: 660, kind: "club_meeting", title: "Squad meeting" }),
    // Meeting AT the target slot (tomorrow 14:00) -> excluded (we are jumping TO it)
    makeEntry({ id: 6, date: "2026-07-03", minute: 840, kind: "board_meeting", title: "Board review" }),
    // Cancelled meeting -> excluded
    makeEntry({ id: 7, date: "2026-07-03", minute: 540, status: "cancelled", title: "Cancelled" }),
    // Duplicate id (can happen when today & upcoming overlap) -> deduped
    makeEntry({ id: 2, date: "2026-07-02", minute: 600, kind: "press_conference", title: "Press conference" }),
  ];

  const result = findInterveningMeetings(entries, "2026-07-02", 480, "2026-07-03", 840);
  assert.deepEqual(
    result.map((e) => e.id),
    [2, 5],
  );
});

test("formatSlotTarget produces compact date and clock label", () => {
  assert.equal(formatSlotTarget("2026-07-03", 840), "Fri 3 Jul · 14:00");
  assert.equal(formatSlotTarget("2026-07-02", 630), "Thu 2 Jul · 10:30");
});
