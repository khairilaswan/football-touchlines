import type { EntryView, Kind } from "./types";
import { clockOf } from "./types";
import { entryStartMinute } from "./plannerHelpers";
import { formatShortDayDate } from "./routineHelpers";

export interface FastForwardTarget {
  date: string;
  minute: number;
  label?: string;
  entryId?: number;
}

const MEETING_KINDS = new Set<Kind>([
  "club_meeting",
  "board_meeting",
  "team_meeting",
  "press_conference",
]);

/** Returns true when `(targetDate, targetMinute)` is strictly ahead of the current clock. */
export function isFutureSlot(
  nowDate: string,
  nowMinute: number,
  dayOver: boolean,
  targetDate: string,
  targetMinute: number,
): boolean {
  if (targetDate > nowDate) return true;
  if (targetDate < nowDate) return false;
  if (dayOver) return false;
  return targetMinute > nowMinute;
}

/**
 * Finds all planned, non-delegated meetings scheduled strictly before the target slot
 * (and at or after the current clock), sorted chronologically.
 */
export function findInterveningMeetings(
  entries: EntryView[],
  nowDate: string,
  nowMinute: number,
  targetDate: string,
  targetMinute: number,
  excludeEntryId?: number,
): EntryView[] {
  const seen = new Set<number>();
  const matches: { entry: EntryView; startMin: number }[] = [];

  for (const e of entries) {
    if (seen.has(e.id)) continue;
    seen.add(e.id);
    if (e.id === excludeEntryId) continue;
    if (e.status !== "planned") continue;
    if (e.auto) continue;
    if (!MEETING_KINDS.has(e.kind)) continue;

    const startMin = entryStartMinute(e);

    // Must be at or after "now"
    if (e.date < nowDate) continue;
    if (e.date === nowDate && startMin < nowMinute) continue;

    // Must be strictly before the target slot
    if (e.date > targetDate) continue;
    if (e.date === targetDate && startMin >= targetMinute) continue;

    matches.push({ entry: e, startMin });
  }

  matches.sort((a, b) => {
    if (a.entry.date !== b.entry.date) return a.entry.date.localeCompare(b.entry.date);
    return a.startMin - b.startMin;
  });

  return matches.map((m) => m.entry);
}

/** Formats a target diary slot concisely, e.g. "Fri 3 Jul · 14:00". */
export function formatSlotTarget(date: string, minute: number): string {
  const short = formatShortDayDate(date).full;
  return `${short} · ${clockOf(minute)}`;
}
