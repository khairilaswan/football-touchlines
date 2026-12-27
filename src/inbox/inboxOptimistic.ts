import type { InboxCategory, InboxChange, InboxItem, InboxView } from "./types";

export type InboxFilter = "all" | "unread" | "decision" | "deadline" | "message" | "flagged" | "archived";

const CATEGORY_ORDER: InboxCategory[] = [
  "board",
  "staff",
  "squad",
  "transfers",
  "scouting",
  "money",
  "media",
  "matches",
  "diary",
  "other",
];

const CATEGORY_TITLES: Record<InboxCategory, string> = {
  board: "Board",
  staff: "Staff",
  squad: "Squad and medical",
  transfers: "Transfers and contracts",
  scouting: "Scouting",
  money: "Money and sponsors",
  media: "Media",
  matches: "Matches and competitions",
  diary: "Diary and meetings",
  other: "Other",
};

/**
 * Extracts the player name from a scouting report or references inbox subject
 * such as "Report: Triston Rowe" or "References: Triston Rowe".
 * Excludes non-player reports (e.g. "Report: Post-match video review (26 Jul)").
 */
export function extractScoutReportPlayerName(item: Pick<InboxItem, "subject" | "from" | "category" | "body">): string | null {
  const m = /^(?:Report|References):\s*(.+)$/i.exec(item.subject.trim());
  if (!m) return null;
  const candidate = m[1].trim();
  if (!candidate) return null;

  // Exclude meeting/match reports like "Report: Post-match video review (26 Jul)" or "Report: Weekly staff meeting"
  if (
    /\b(meeting|debrief|review|briefing|post-match|pre-match|recruitment|weekly|monthly|season)\b/i.test(candidate) ||
    /\(\d{1,2}\s+[A-Za-z]{3}\)/.test(candidate)
  ) {
    return null;
  }

  const fromLower = item.from.toLowerCase();
  const bodyLower = item.body.toLowerCase();
  const isScoutSender =
    item.category === "scouting" ||
    fromLower.includes("scout") ||
    bodyLower.includes("scouting report") ||
    bodyLower.includes("report on ") ||
    bodyLower.includes("former coaches and teammates");
  if (!isScoutSender) return null;

  return candidate;
}

/**
 * Pure filter predicate for the inbox list.
 * In the "unread" filter, only strictly unread messages appear — plus optionally
 * the single currently-open message (`pinnedUnreadKey`) that was just marked read
 * on click so the reader pane does not yank it out from under the user while reading.
 */
export function matchesInboxItem(
  i: InboxItem,
  filter: InboxFilter,
  category: InboxCategory | "",
  queryLower: string,
  pinnedUnreadKey: string | null,
): boolean {
  if (filter === "archived" ? !i.archived : i.archived) return false;
  if (filter === "unread" && i.read && i.key !== pinnedUnreadKey) return false;
  if (filter === "flagged" && !i.flagged) return false;
  if ((filter === "decision" || filter === "deadline" || filter === "message") && i.kind !== filter) return false;
  if (category && i.category !== category) return false;
  if (queryLower) {
    const text = `${i.from} ${i.subject} ${i.body}`.toLowerCase();
    if (!queryLower.split(/\s+/).every((w) => text.includes(w))) return false;
  }
  return true;
}

/**
 * Applies an inbox read/flag/archive change optimistically on the client so
 * clicking through messages updates in 0ms without blocking on a full backend rebuild.
 */
export function applyInboxChangeLocally(view: InboxView, change: InboxChange): InboxView {
  let changed = false;
  const items = view.items.map((item) => {
    switch (change.kind) {
      case "read":
        if (item.message_id === change.id && item.read !== change.read) {
          changed = true;
          return { ...item, read: change.read };
        }
        return item;
      case "flag":
        if (item.message_id === change.id) {
          const nextArchived = change.flagged ? false : item.archived;
          if (item.flagged !== change.flagged || item.archived !== nextArchived) {
            changed = true;
            return { ...item, flagged: change.flagged, archived: nextArchived };
          }
        }
        return item;
      case "archive":
        if (item.message_id === change.id) {
          const nextRead = change.archived ? true : item.read;
          const nextFlagged = change.archived ? false : item.flagged;
          if (item.archived !== change.archived || item.read !== nextRead || item.flagged !== nextFlagged) {
            changed = true;
            return { ...item, archived: change.archived, read: nextRead, flagged: nextFlagged };
          }
        }
        return item;
      case "read_all":
        if (!item.read && item.message_id !== null) {
          changed = true;
          return { ...item, read: true };
        }
        return item;
      case "archive_read":
        if (item.message_id !== null && item.read && !item.flagged && !item.archived) {
          changed = true;
          return { ...item, archived: true };
        }
        return item;
      case "send_assistant_press":
        return item;
    }
  });

  if (!changed) return view;

  const live = items.filter((i) => !i.archived);
  const titleByCat = new Map(view.categories.map((c) => [c.category, c.title]));
  const categories = CATEGORY_ORDER.map((category) => ({
    category,
    title: titleByCat.get(category) ?? CATEGORY_TITLES[category],
    count: live.filter((i) => i.category === category).length,
  })).filter((c) => c.count > 0);

  return {
    ...view,
    items,
    unread: live.filter((i) => !i.read).length,
    decisions: live.filter((i) => i.kind === "decision").length,
    deadlines: live.filter((i) => i.kind === "deadline").length,
    flagged: live.filter((i) => i.flagged).length,
    archived: items.filter((i) => i.archived).length,
    categories,
  };
}

/**
 * Returns true when an InboxChange only affects read/flag/archive flags
 * and does not require a full career reload (world name index, squad, agenda).
 */
export function isLightweightInboxChange(change: InboxChange): boolean {
  return change.kind !== "send_assistant_press";
}
