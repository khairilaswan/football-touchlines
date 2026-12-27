import { describe, it } from "node:test";
import assert from "node:assert/strict";
import {
  applyInboxChangeLocally,
  extractScoutReportPlayerName,
  isLightweightInboxChange,
  matchesInboxItem,
} from "./inboxOptimistic";
import type { InboxItem, InboxView } from "./types";

function makeItem(overrides: Partial<InboxItem>): InboxItem {
  return {
    key: "m1",
    kind: "message",
    category: "scouting",
    date: "2026-07-30",
    due: null,
    days_left: null,
    from: "Chief scout",
    subject: "Report: Triston Rowe",
    body: "The report on Triston Rowe is ready.",
    read: false,
    flagged: false,
    archived: false,
    urgent: false,
    screen: "recruitment",
    action: "Open Scouting",
    message_id: 1,
    ...overrides,
  };
}

function makeView(items: InboxItem[]): InboxView {
  const live = items.filter((i) => !i.archived);
  return {
    today: "2026-07-30",
    items,
    unread: live.filter((i) => !i.read).length,
    decisions: live.filter((i) => i.kind === "decision").length,
    deadlines: live.filter((i) => i.kind === "deadline").length,
    flagged: live.filter((i) => i.flagged).length,
    archived: items.filter((i) => i.archived).length,
    categories: [{ category: "scouting", title: "Scouting", count: live.length }],
  };
}

describe("inboxOptimistic", () => {
  it("optimistically marks a single message read and decrements unread count", () => {
    const view = makeView([
      makeItem({ key: "m1", message_id: 1, read: false }),
      makeItem({ key: "m2", message_id: 2, read: false }),
    ]);

    const next = applyInboxChangeLocally(view, { kind: "read", id: 1, read: true });
    assert.equal(next.unread, 1);
    assert.equal(next.items[0].read, true);
    assert.equal(next.items[1].read, false);
  });

  it("optimistically marks all messages read without affecting non-message decisions", () => {
    const view = makeView([
      makeItem({ key: "m1", message_id: 1, read: false }),
      makeItem({ key: "d1", kind: "decision", message_id: null, read: false }),
    ]);

    const next = applyInboxChangeLocally(view, { kind: "read_all" });
    assert.equal(next.items[0].read, true);
    assert.equal(next.items[1].read, false);
    assert.equal(next.unread, 1);
  });

  it("optimistically flags, archives, and archives read messages", () => {
    const view = makeView([
      makeItem({ key: "m1", message_id: 1, read: true, flagged: false }),
      makeItem({ key: "m2", message_id: 2, read: true, flagged: true }),
    ]);

    const flagged = applyInboxChangeLocally(view, { kind: "flag", id: 1, flagged: true });
    assert.equal(flagged.flagged, 2);

    const archivedRead = applyInboxChangeLocally(view, { kind: "archive_read" });
    assert.equal(archivedRead.archived, 1);
    assert.equal(archivedRead.items[0].archived, true);
    assert.equal(archivedRead.items[1].archived, false);
  });

  it("strictly filters unread tab to unread items plus at most one pinned open item", () => {
    const unread = makeItem({ key: "m1", read: false });
    const pinnedRead = makeItem({ key: "m2", read: true });
    const otherRead = makeItem({ key: "m3", read: true });

    assert.equal(matchesInboxItem(unread, "unread", "", "", "m2"), true);
    assert.equal(matchesInboxItem(pinnedRead, "unread", "", "", "m2"), true);
    assert.equal(matchesInboxItem(otherRead, "unread", "", "", "m2"), false);
    assert.equal(matchesInboxItem(pinnedRead, "unread", "", "", null), false);
  });

  it("classifies lightweight changes accurately", () => {
    assert.equal(isLightweightInboxChange({ kind: "read", id: 1, read: true }), true);
    assert.equal(isLightweightInboxChange({ kind: "read_all" }), true);
    assert.equal(isLightweightInboxChange({ kind: "flag", id: 1, flagged: true }), true);
    assert.equal(isLightweightInboxChange({ kind: "archive", id: 1, archived: true }), true);
    assert.equal(isLightweightInboxChange({ kind: "archive_read" }), true);
    assert.equal(isLightweightInboxChange({ kind: "send_assistant_press" }), false);
  });

  it("extracts player names from player scout report subjects and rejects meeting reports", () => {
    assert.equal(
      extractScoutReportPlayerName(makeItem({ subject: "Report: Triston Rowe", category: "scouting" })),
      "Triston Rowe",
    );
    assert.equal(
      extractScoutReportPlayerName(makeItem({ subject: "References: João Simões", category: "scouting" })),
      "João Simões",
    );
    assert.equal(
      extractScoutReportPlayerName(makeItem({ subject: "Report: Post-match video review (26 Jul)", category: "scouting" })),
      null,
    );
    assert.equal(
      extractScoutReportPlayerName(makeItem({ subject: "Report: Weekly staff meeting (21 Jul)", category: "scouting" })),
      null,
    );
    assert.equal(
      extractScoutReportPlayerName(makeItem({ subject: "Report: Recruitment meeting (window active) (22 Jul)", category: "scouting" })),
      null,
    );
    assert.equal(
      extractScoutReportPlayerName(makeItem({ subject: "Scouting assignment", category: "scouting" })),
      null,
    );
  });
});
