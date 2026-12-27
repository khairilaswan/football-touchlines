import test from "node:test";
import assert from "node:assert/strict";
import {
  createStepNoteMeta,
  shouldClearStepNoteForAgenda,
  shouldClearStepNoteForEntryAction,
  shouldClearStepNoteOnConversationClose,
  stepNoteAutoDismissMs,
} from "./stepNoteLifecycle";
import type { AgendaView, EntryView } from "./types";

function makeEntry(overrides: Partial<EntryView>): EntryView {
  return {
    id: 10,
    date: "2026-07-02",
    slot: "morning",
    kind: "press_conference",
    invitees: [],
    urgent: true,
    routine: false,
    auto: false,
    status: "planned",
    outcome: null,
    alerted: false,
    club: null,
    fixture: null,
    reached: false,
    minute: 10 * 60,
    at: "press_room",
    announced: true,
    conv: null,
    warned: false,
    report: null,
    title: "New appointment press conference",
    place: "press_room",
    invitee_names: [],
    topics: [],
    ...overrides,
  };
}

function makeAgendaSlice(
  overrides: Partial<Pick<AgendaView, "now" | "today" | "recent" | "ongoing">> = {},
): Pick<AgendaView, "now" | "today" | "recent" | "ongoing"> {
  return {
    now: {
      date: "2026-07-02",
      slot: "morning",
      place: "press_room",
      day_over: false,
      minute: 10 * 60 + 45,
      away: null,
    },
    today: [],
    recent: [],
    ongoing: null,
    ...overrides,
  };
}

test("keeps event toast while linked entry is still planned today", () => {
  const meta = createStepNoteMeta({ entryId: 10, date: "2026-07-02", isEventNotice: true });
  const view = makeAgendaSlice({ today: [makeEntry({ id: 10, status: "planned" })] });
  assert.equal(shouldClearStepNoteForAgenda(meta, view), false);
});

test("clears event toast once linked entry is marked done, missed, or cancelled", () => {
  const meta = createStepNoteMeta({ entryId: 10, date: "2026-07-02", isEventNotice: true });
  for (const status of ["done", "missed", "cancelled"] as const) {
    const view = makeAgendaSlice({ today: [makeEntry({ id: 10, status })] });
    assert.equal(shouldClearStepNoteForAgenda(meta, view), true, `expected clear for status=${status}`);
  }
});

test("clears event toast once linked entry moves to recent history or disappears from today", () => {
  const meta = createStepNoteMeta({ entryId: 10, date: "2026-07-02", isEventNotice: true });
  const viewRecent = makeAgendaSlice({ recent: [makeEntry({ id: 10, status: "done" })] });
  assert.equal(shouldClearStepNoteForAgenda(meta, viewRecent), true);

  const viewGone = makeAgendaSlice({ today: [], recent: [] });
  assert.equal(shouldClearStepNoteForAgenda(meta, viewGone), true);
});

test("clears event toast when the calendar date rolls over", () => {
  const meta = createStepNoteMeta({ entryId: 10, date: "2026-07-02", isEventNotice: true });
  const nextDayView = makeAgendaSlice({
    now: {
      date: "2026-07-03",
      slot: "morning",
      place: "training_ground",
      day_over: false,
      minute: 8 * 60,
      away: null,
    },
    today: [makeEntry({ id: 10, date: "2026-07-03", status: "planned" })],
  });
  assert.equal(shouldClearStepNoteForAgenda(meta, nextDayView), true);
});

test("does not clear generic non-event toast on agenda refresh", () => {
  const meta = createStepNoteMeta({ isEventNotice: false });
  const view = makeAgendaSlice({ today: [], recent: [] });
  assert.equal(shouldClearStepNoteForAgenda(meta, view), false);
});

test("clears event toast when matching conversation closes or entry action fires", () => {
  const meta = createStepNoteMeta({ entryId: 10, convId: 99, date: "2026-07-02", isEventNotice: true });
  assert.equal(shouldClearStepNoteOnConversationClose(meta, 99, false), true);
  assert.equal(shouldClearStepNoteOnConversationClose(meta, 44, false), false);
  assert.equal(shouldClearStepNoteOnConversationClose(meta, 44, true), true);
  assert.equal(shouldClearStepNoteForEntryAction(meta, 10), true);
  assert.equal(shouldClearStepNoteForEntryAction(meta, 11), false);
});

test("stepNoteAutoDismissMs returns 4s for passive notes, 5s for warnings, and null for interactive prompts", () => {
  assert.equal(stepNoteAutoDismissMs(null, false), null);
  assert.equal(stepNoteAutoDismissMs("Evening (18:00). Free time until you move to tomorrow.", false), 4000);
  assert.equal(stepNoteAutoDismissMs("Warning: Player fatigue is high.", false), 5000);
  assert.equal(stepNoteAutoDismissMs("Someone is knocking at your door.", true), null);
});
