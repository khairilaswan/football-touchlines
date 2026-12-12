import type { DayCell, EntryView, Kind, Slot } from "./types";
import { SLOT_START, clockOf } from "./types";

export interface ActivityMeta {
  icon: string;
  color: string;
  bg: string;
  shortLabel: string;
}

export const ACTIVITY_META: Record<Kind | "match" | "recovery", ActivityMeta> = {
  training: { icon: "🏃", color: "#22c55e", bg: "rgba(34, 197, 94, 0.14)", shortLabel: "Training" },
  academy: { icon: "🎓", color: "#14b8a6", bg: "rgba(20, 184, 166, 0.14)", shortLabel: "Academy" },
  match: { icon: "⚽", color: "#f59e0b", bg: "rgba(245, 158, 11, 0.18)", shortLabel: "Match" },
  team_meeting: { icon: "👥", color: "#8b5cf6", bg: "rgba(139, 92, 246, 0.15)", shortLabel: "Team" },
  club_meeting: { icon: "📋", color: "#38bdf8", bg: "rgba(56, 189, 248, 0.15)", shortLabel: "Staff" },
  board_meeting: { icon: "🏛️", color: "#a855f7", bg: "rgba(168, 85, 247, 0.15)", shortLabel: "Board" },
  press_conference: { icon: "🎙️", color: "#06b6d4", bg: "rgba(6, 182, 212, 0.15)", shortLabel: "Press" },
  media_spot: { icon: "📺", color: "#0ea5e9", bg: "rgba(14, 165, 233, 0.15)", shortLabel: "Media" },
  travel: { icon: "✈️", color: "#6366f1", bg: "rgba(99, 102, 241, 0.15)", shortLabel: "Travel" },
  trip: { icon: "🔭", color: "#2dd4bf", bg: "rgba(45, 212, 191, 0.15)", shortLabel: "Scout / Visit" },
  office: { icon: "💼", color: "#64748b", bg: "rgba(100, 116, 139, 0.16)", shortLabel: "Office" },
  club_event: { icon: "🎉", color: "#f43f5e", bg: "rgba(244, 63, 94, 0.15)", shortLabel: "Event" },
  day_off: { icon: "💤", color: "#94a3b8", bg: "rgba(148, 163, 184, 0.14)", shortLabel: "Day off" },
  recovery: { icon: "🩺", color: "#fb7185", bg: "rgba(251, 113, 133, 0.14)", shortLabel: "Recovery" },
};

export const DURATION_MINUTES: Record<Kind, number> = {
  training: 60,
  academy: 90,
  office: 120,
  day_off: 480,
  club_meeting: 60,
  board_meeting: 60,
  team_meeting: 60,
  press_conference: 45,
  trip: 120,
  travel: 60,
  club_event: 90,
  media_spot: 60,
};

export function activityMeta(kind: Kind | "match" | "recovery"): ActivityMeta {
  return ACTIVITY_META[kind] ?? ACTIVITY_META.office;
}

/** Determine which broad day slot a minute-after-midnight belongs to. */
export function slotForMinute(minute: number): Slot {
  if (minute < 12 * 60) return "morning";
  if (minute < 18 * 60) return "afternoon";
  return "evening";
}

/** Exact start minute for an EntryView (falling back to slot start). */
export function entryStartMinute(e: EntryView): number {
  return e.minute !== null ? e.minute : SLOT_START[e.slot];
}

/** Exact end minute for an EntryView. */
export function entryEndMinute(e: EntryView): number {
  return entryStartMinute(e) + (DURATION_MINUTES[e.kind] ?? 60);
}

/** Return all active entries for a specific date and slot, sorted chronologically. */
export function entriesInCell(date: string, slot: Slot, entries: EntryView[]): EntryView[] {
  return entries
    .filter((e) => e.date === date && e.status !== "cancelled" && slotForMinute(entryStartMinute(e)) === slot)
    .sort((a, b) => entryStartMinute(a) - entryStartMinute(b) || a.id - b.id);
}

/** Candidate start minutes inside each broad slot (hourly). */
const SLOT_HOURS: Record<Slot, number[]> = {
  morning: [9 * 60, 10 * 60, 11 * 60, 8 * 60],
  afternoon: [14 * 60, 15 * 60, 16 * 60, 13 * 60, 17 * 60, 12 * 60],
  evening: [19 * 60, 20 * 60, 18 * 60, 21 * 60],
};

/**
 * Pick the next non-overlapping hourly start minute inside `slot` for `date`
 * so a user can schedule e.g. Training at 14:00 and a Meeting at 15:00 in the same afternoon.
 */
export function suggestNextFreeMinute(date: string, slot: Slot, entries: EntryView[], durationMin = 60): number | null {
  const dayEntries = entries.filter((e) => e.date === date && e.status === "planned");
  const candidates = SLOT_HOURS[slot];
  for (const m of candidates) {
    const mEnd = m + durationMin;
    const clashes = dayEntries.some((e) => {
      const s = entryStartMinute(e);
      const sEnd = entryEndMinute(e);
      return m < sEnd && s < mEnd;
    });
    if (!clashes) return m;
  }
  return null;
}

export interface ClubSuggestion {
  date: string;
  slot: Slot;
  minute: number;
  kind: Kind;
  styleKind: Kind | "recovery";
  title: string;
  subtitle: string;
}

/** Parse YYYY-MM-DD weekday (0=Sun..6=Sat) in UTC to avoid TZ drift. */
function isoWeekday(iso: string): number {
  const parts = iso.split("-").map(Number);
  if (parts.length !== 3 || parts.some(Number.isNaN)) return 1;
  return new Date(Date.UTC(parts[0], parts[1] - 1, parts[2])).getUTCDay();
}

/**
 * Derive realistic default club schedule suggestions (squad training, match prep,
 * post-match recovery) for days where the manager hasn't explicitly booked training yet.
 * Users can click any club session to attend it directly.
 */
export function clubSuggestionsForDay(dayIndex: number, week: DayCell[], entries: EntryView[]): ClubSuggestion[] {
  const day = week[dayIndex];
  if (!day || day.matchday) return [];

  const dayEntries = entries.filter((e) => e.date === day.date && e.status !== "cancelled");
  const hasTrainingOrOff = dayEntries.some((e) => e.kind === "training" || e.kind === "day_off");
  if (hasTrainingOrOff) return [];

  const prevWasMatch = dayIndex > 0 && week[dayIndex - 1]?.matchday;
  const twoAfterMatch = dayIndex > 1 && week[dayIndex - 2]?.matchday;
  const nextIsMatch = dayIndex + 1 < week.length && week[dayIndex + 1]?.matchday;
  const twoBeforeMatch = dayIndex + 2 < week.length && week[dayIndex + 2]?.matchday;
  const matchWithin3 = [1, 2, 3].some((o) => dayIndex + o < week.length && week[dayIndex + o]?.matchday);
  const wd = isoWeekday(day.date); // 0=Sun, 6=Sat

  if (prevWasMatch) {
    // +1MD: Recovery for starters + sharpness top-up for non-starters (09:00–12:00)
    const freeMin = suggestNextFreeMinute(day.date, "morning", entries, 60);
    if (freeMin === null) return [];
    return [
      {
        date: day.date,
        slot: "morning",
        minute: freeMin,
        kind: "training",
        styleKind: "recovery",
        title: "Recovery session",
        subtitle: "+1MD · Starters recover, non-starters top-up",
      },
    ];
  }

  if (twoAfterMatch && !matchWithin3) {
    // +2MD auto rest day when next fixture is 4+ days away
    return [];
  }

  if (nextIsMatch) {
    // -1MD: Light sharpness & set-piece walkthrough before matchday
    const freeMin = suggestNextFreeMinute(day.date, "morning", entries, 60);
    if (freeMin === null) return [];
    return [
      {
        date: day.date,
        slot: "morning",
        minute: freeMin,
        kind: "training",
        styleKind: "training",
        title: "Match prep training",
        subtitle: "-1MD · Light sharpness · Click to attend",
      },
    ];
  }

  if (twoBeforeMatch) {
    // -2MD: Tactical opponent prep
    const freeMin = suggestNextFreeMinute(day.date, "morning", entries, 60);
    if (freeMin === null) return [];
    return [
      {
        date: day.date,
        slot: "morning",
        minute: freeMin,
        kind: "training",
        styleKind: "training",
        title: "Opponent prep (-2MD)",
        subtitle: "Tactical & game plan · Click to attend",
      },
    ];
  }

  // Standard weekday club training (Mon–Fri, 09:00–12:00 morning block)
  if (wd >= 1 && wd <= 5) {
    const freeMin = suggestNextFreeMinute(day.date, "morning", entries, 60);
    if (freeMin === null) return [];
    const focus = wd === 1 ? "Fitness & sharp" : wd === 3 ? "Tactical shape" : wd === 5 ? "Set pieces" : "Squad training";
    return [
      {
        date: day.date,
        slot: "morning",
        minute: freeMin,
        kind: "training",
        styleKind: "training",
        title: focus,
        subtitle: "09:00–12:00 block · Click to attend",
      },
    ];
  }

  return [];
}

export const HOURLY_ROWS = [8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21] as const;

export interface HourlyCellState {
  hour: number;
  clock: string;
  entries: EntryView[];
  suggestion: ClubSuggestion | null;
  isMatchWindow: boolean;
  isMatchStart: boolean;
  isPast: boolean;
}

/**
 * Build the hourly state for a single day across 08:00–21:00 so the Hybrid Hourly Week
 * view shows exact timed blocks (e.g. 14:00 Training, 15:00 Meeting) and clickable free hours.
 */
export function buildDayHourlyCells(
  dayIndex: number,
  week: DayCell[],
  entries: EntryView[],
  nowDate: string,
  nowMinute: number,
  dayOver: boolean,
): HourlyCellState[] {
  const day = week[dayIndex];
  const dayEntries = entries.filter((e) => e.date === day.date && e.status !== "cancelled");
  const suggestions = clubSuggestionsForDay(dayIndex, week, entries);

  return HOURLY_ROWS.map((hour) => {
    const mStart = hour * 60;
    const mEnd = mStart + 60;
    const matched = dayEntries.filter((e) => {
      const s = entryStartMinute(e);
      return s >= mStart && s < mEnd;
    });
    const suggestion =
      matched.length === 0
        ? (suggestions.find((sg) => sg.minute >= mStart && sg.minute < mEnd) ?? null)
        : null;
    const isMatchWindow = day.matchday && hour >= 13 && hour <= 17;
    const isMatchStart = day.matchday && hour === 15;
    const isPast = day.date === nowDate && (dayOver || mStart < nowMinute);
    return {
      hour,
      clock: clockOf(mStart),
      entries: matched.sort((a, b) => entryStartMinute(a) - entryStartMinute(b)),
      suggestion,
      isMatchWindow,
      isMatchStart,
      isPast,
    };
  });
}
