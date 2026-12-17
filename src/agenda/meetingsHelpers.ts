import { PLACE_TITLE, type EntryView, type Kind } from "./types";
import { daysBetweenIso, formatShortDayDate } from "./routineHelpers";

export type MeetingCategory = "all" | "press" | "staff" | "squad" | "board";
export type MeetingBucket = "today" | "week" | "later";

export interface MeetingFilterState {
  category: MeetingCategory;
  specialOnly: boolean;
  hideRoutine: boolean;
  query: string;
}

export interface MeetingGroup {
  key: MeetingBucket;
  label: string;
  items: EntryView[];
}

export function meetingCategoryOf(kind: Kind): Exclude<MeetingCategory, "all"> {
  if (kind === "press_conference" || kind === "media_spot") return "press";
  if (kind === "board_meeting") return "board";
  if (kind === "team_meeting" || kind === "training" || kind === "academy" || kind === "club_event") return "squad";
  return "staff";
}

export function meetingCategoryLabel(cat: Exclude<MeetingCategory, "all">): string {
  switch (cat) {
    case "press":
      return "Press";
    case "board":
      return "Board";
    case "squad":
      return "Squad";
    case "staff":
      return "Staff";
  }
}

export function meetingBucketOf(entryDate: string, todayDate: string): MeetingBucket {
  const diff = daysBetweenIso(todayDate, entryDate);
  if (diff <= 0) return "today";
  if (diff <= 7) return "week";
  return "later";
}

export function formatMeetingDate(iso: string): string {
  if (!iso || !/^\d{4}-\d{2}-\d{2}$/.test(iso)) return iso;
  return formatShortDayDate(iso).full;
}

export function filterMeetings(entries: EntryView[], filters: MeetingFilterState): EntryView[] {
  const q = filters.query.trim().toLowerCase();
  return entries.filter((e) => {
    if (filters.category !== "all" && meetingCategoryOf(e.kind) !== filters.category) return false;
    if (filters.specialOnly && e.routine && !e.urgent) return false;
    if (filters.hideRoutine && e.routine) return false;
    if (q) {
      const placeLabel = PLACE_TITLE[e.place] ?? e.place;
      const hay = [e.title, placeLabel, e.outcome ?? "", ...e.invitee_names].join(" ").toLowerCase();
      if (!hay.includes(q)) return false;
    }
    return true;
  });
}

export function groupUpcomingMeetings(entries: EntryView[], todayDate: string): MeetingGroup[] {
  const buckets: Record<MeetingBucket, EntryView[]> = {
    today: [],
    week: [],
    later: [],
  };
  for (const e of entries) {
    buckets[meetingBucketOf(e.date, todayDate)].push(e);
  }
  const todayLabel = `Today · ${formatMeetingDate(todayDate)}`;
  const groups: MeetingGroup[] = [
    { key: "today", label: todayLabel, items: buckets.today },
    { key: "week", label: "This Week", items: buckets.week },
    { key: "later", label: "Later", items: buckets.later },
  ];
  return groups.filter((g) => g.items.length > 0);
}
