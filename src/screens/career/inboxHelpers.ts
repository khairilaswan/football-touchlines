import type { InboxItem } from "../../inbox/types";

export interface InboxBadge {
  label: string;
  tone: "action" | "soon" | "scheduled";
}

/**
 * Formats the date/countdown shown on an inbox list item or reader header.
 * For scheduled events / deadlines with a `due` date, shows the countdown
 * alongside the actual event date (e.g. "Tomorrow · Mon 3 Aug") instead of
 * repeating today's date (`item.date`).
 */
export function formatInboxWhen(
  item: Pick<InboxItem, "kind" | "date" | "due" | "days_left">,
  formatDate: (iso: string, withYear?: boolean) => string,
  verbose = false,
): string {
  if (item.due) {
    const dueLabel = formatDate(item.due, verbose);
    const d = item.days_left;
    if (d === 0) return `Today · ${dueLabel}`;
    if (d === 1) return `Tomorrow · ${dueLabel}`;
    if (typeof d === "number" && d > 1) return `In ${d} days · ${dueLabel}`;
    if (typeof d === "number" && d < 0) return `${Math.abs(d)}d overdue · ${dueLabel}`;
    return dueLabel;
  }
  return formatDate(item.date, verbose);
}

/**
 * Reserves "Action required" strictly for actual decisions (`kind === "decision"`).
 * Upcoming diary meetings & deadlines show a clear schedule/countdown status instead.
 */
export function inboxStatusBadge(
  item: Pick<InboxItem, "kind" | "days_left" | "urgent">,
): InboxBadge | null {
  if (item.kind === "decision") {
    return { label: "Action required", tone: "action" };
  }
  if (item.kind === "deadline") {
    if (item.days_left === 0) return { label: "Today", tone: "soon" };
    if (item.days_left === 1) return { label: "Tomorrow", tone: "soon" };
    return { label: "Scheduled", tone: "scheduled" };
  }
  return null;
}
