import test from "node:test";
import assert from "node:assert/strict";
import { formatInboxWhen, inboxStatusBadge } from "./inboxHelpers";

const fmt = (iso: string, withYear = false) => (withYear ? `${iso} (yr)` : iso);

test("shows due countdown and actual event date for scheduled diary reminders", () => {
  assert.equal(
    formatInboxWhen({ kind: "deadline", date: "2026-08-02", due: "2026-08-02", days_left: 0 }, fmt),
    "Today · 2026-08-02",
  );
  assert.equal(
    formatInboxWhen({ kind: "deadline", date: "2026-08-02", due: "2026-08-03", days_left: 1 }, fmt),
    "Tomorrow · 2026-08-03",
  );
  assert.equal(
    formatInboxWhen({ kind: "deadline", date: "2026-08-02", due: "2026-08-05", days_left: 3 }, fmt),
    "In 3 days · 2026-08-05",
  );
});

test("falls back to item.date for standard messages without a due date", () => {
  assert.equal(
    formatInboxWhen({ kind: "message", date: "2026-08-02", due: null, days_left: null }, fmt),
    "2026-08-02",
  );
});

test("reserves Action required strictly for decisions, never routine diary deadlines", () => {
  assert.deepEqual(
    inboxStatusBadge({ kind: "decision", days_left: null, urgent: false }),
    { label: "Action required", tone: "action" },
  );
  assert.deepEqual(
    inboxStatusBadge({ kind: "deadline", days_left: 0, urgent: true }),
    { label: "Today", tone: "soon" },
  );
  assert.deepEqual(
    inboxStatusBadge({ kind: "deadline", days_left: 1, urgent: true }),
    { label: "Tomorrow", tone: "soon" },
  );
  assert.deepEqual(
    inboxStatusBadge({ kind: "deadline", days_left: 4, urgent: false }),
    { label: "Scheduled", tone: "scheduled" },
  );
  assert.equal(
    inboxStatusBadge({ kind: "message", days_left: null, urgent: true }),
    null,
  );
});
