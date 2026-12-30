import type { DayCell, EntryView, Kind, Slot, SquadHourItem } from "./types";
import { SLOT_START, clockOf } from "./types";
import type { DayPlan, Session } from "../types";
import { HOUR_STARTS, exceptionVenueTag, venueIconFor } from "./routineHelpers";
export { exceptionVenueTag, venueIconFor };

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
  appointment: { icon: "🍽️", color: "#f59e0b", bg: "rgba(245, 158, 11, 0.15)", shortLabel: "In town" },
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
  appointment: 90,
};

export const SESSION_LABELS: Record<Session, string> = {
  rest: "Rest",
  free_easy: "Free & easy",
  recovery: "Recovery",
  endurance: "Endurance",
  power: "Power",
  speed: "Speed",
  ball_mastery: "Ball mastery",
  finishing: "Finishing",
  defending: "Defending",
  attacking_play: "Attacking play",
  shape: "Team shape",
  game_reading: "Game reading",
  set_pieces: "Set pieces",
  match_practice: "Practice match",
  opponent_review: "Opponent review",
  team_bonding: "Team bonding",
  attacking_shape: "Attacking movement",
  defensive_shape: "Defensive shape",
  pressing_drills: "Pressing drills",
  build_up_play: "Build-up play",
  transitions: "Transitions",
  post_match_review: "Post-match review",
  game_plan_meeting: "Opponent & game plan",
  squad_meeting: "Squad meeting",
  staff_briefing: "Staff briefing",
};

/** Convert a training DayPlan's 13-hour schedule into SquadHourItem entries for the manager's personal planner. */
export function squadHoursFromDayPlan(plan: DayPlan): SquadHourItem[] {
  if (plan.planned === false) return [];
  const hourly = plan.hourly ?? [];
  const items: SquadHourItem[] = [];
  for (let idx = 0; idx < hourly.length && idx < HOUR_STARTS.length; idx++) {
    const s = hourly[idx];
    if (!s || s === "rest" || s === "free_easy") continue;
    const kind: SquadHourItem["kind"] =
      s === "recovery"
        ? "recovery"
        : s === "post_match_review" || s === "game_plan_meeting" || s === "squad_meeting"
          ? "team_meeting"
          : s === "staff_briefing"
            ? "club_meeting"
            : "training";
    const changed = plan.hourly_changed?.find(([ci]) => ci === idx)?.[1] ?? null;
    items.push({
      minute: HOUR_STARTS[idx],
      title: SESSION_LABELS[s] ?? s,
      kind,
      detail: changed,
    });
  }
  return items;
}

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
 * Fallback club schedule suggestions when a DayCell does NOT carry live First Team `squad_hours`
 * (e.g. non-manager seats). When `squad_hours` is provided, the manager follows First Team directly.
 */
export function clubSuggestionsForDay(dayIndex: number, week: DayCell[], entries: EntryView[]): ClubSuggestion[] {
  const day = week[dayIndex];
  if (!day || day.matchday || day.planned === false || day.squad_hours !== undefined || day.rest_day) return [];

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
    return [];
  }

  if (nextIsMatch) {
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

/** True when a personal agenda entry duplicates a First Team squad meeting at the same hour. */
function isDuplicateMeetingEntry(sq: SquadHourItem, matched: EntryView[]): boolean {
  if (sq.kind !== "team_meeting" && sq.kind !== "club_meeting") return false;
  return matched.some((e) => e.kind === sq.kind);
}

/** Return First Team squad schedule hours inside a broad slot that aren't overridden by a personal diary entry. */
export function squadHoursInSlot(
  day: DayCell,
  slot: Slot,
  entries: EntryView[],
): { following: SquadHourItem[]; covered: SquadHourItem[] } {
  if (!day.squad_hours || day.squad_hours.length === 0) {
    return { following: [], covered: [] };
  }
  const dayEntries = entries.filter((e) => e.date === day.date && e.status !== "cancelled");
  const hasDayOff = dayEntries.some((e) => e.kind === "day_off");
  const following: SquadHourItem[] = [];
  const covered: SquadHourItem[] = [];

  for (const sq of day.squad_hours) {
    if (slotForMinute(sq.minute) !== slot) continue;
    const hEnd = sq.minute + 60;
    const overlapping = dayEntries.filter((e) => {
      const s = entryStartMinute(e);
      const sEnd = entryEndMinute(e);
      return sq.minute < sEnd && s < hEnd;
    });
    if (isDuplicateMeetingEntry(sq, overlapping)) continue;
    if (hasDayOff || overlapping.length > 0) {
      covered.push(sq);
    } else {
      following.push(sq);
    }
  }
  return { following, covered };
}

export const HOURLY_ROWS = [8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21] as const;

export interface HourlyCellState {
  hour: number;
  clock: string;
  entries: EntryView[];
  /** Active First Team Squad Schedule module the manager follows at this hour. */
  squadSession: SquadHourItem | null;
  /** First Team Squad Schedule module covered by assistant while manager is at a personal/club exception. */
  squadCoveredByAsst: SquadHourItem | null;
  /** Fallback club suggestion when `squad_hours` is not attached (non-manager seats). */
  suggestion: ClubSuggestion | null;
  isSquadRestDay: boolean;
  isMatchWindow: boolean;
  isMatchStart: boolean;
  isPast: boolean;
}

/**
 * Build the hourly state for a single day across 08:00–21:00 so the Hybrid Hourly Week
 * mirrors the First Team Squad Schedule hour-by-hour, with personal activities & board/press
 * meetings taking priority and flagging concurrent training hours as assistant-covered.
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
  const hasDayOff = dayEntries.some((e) => e.kind === "day_off");
  const isUnplanned = day.planned === false;
  const hasLiveSquad = isUnplanned || day.squad_hours !== undefined || Boolean(day.rest_day);
  const suggestions = hasLiveSquad ? [] : clubSuggestionsForDay(dayIndex, week, entries);
  const koHour = day.match_kickoff ? Math.floor(day.match_kickoff / 60) : 15;

  return HOURLY_ROWS.map((hour) => {
    const mStart = hour * 60;
    const mEnd = mStart + 60;
    const matched = dayEntries.filter((e) => {
      const s = entryStartMinute(e);
      return s >= mStart && s < mEnd;
    });
    const overlapping = dayEntries.filter((e) => {
      const s = entryStartMinute(e);
      const sEnd = entryEndMinute(e);
      return mStart < sEnd && s < mEnd;
    });
    const sq = isUnplanned ? null : (day.squad_hours?.find((item) => item.minute >= mStart && item.minute < mEnd) ?? null);

    let squadSession: SquadHourItem | null = null;
    let squadCoveredByAsst: SquadHourItem | null = null;
    if (sq && !isDuplicateMeetingEntry(sq, overlapping)) {
      if (hasDayOff || overlapping.length > 0) {
        squadCoveredByAsst = sq;
      } else {
        squadSession = sq;
      }
    }

    const suggestion =
      !hasLiveSquad && matched.length === 0
        ? (suggestions.find((sg) => sg.minute >= mStart && sg.minute < mEnd) ?? null)
        : null;
    const isMatchWindow = day.matchday && hour >= Math.max(8, koHour - 2) && hour <= Math.min(21, koHour + 2);
    const isMatchStart = day.matchday && hour === koHour;
    const isPast = day.date === nowDate && (dayOver || mStart < nowMinute);
    return {
      hour,
      clock: clockOf(mStart),
      entries: matched.sort((a, b) => entryStartMinute(a) - entryStartMinute(b)),
      squadSession,
      squadCoveredByAsst,
      suggestion,
      isSquadRestDay: Boolean(!isUnplanned && day.rest_day && hour === 9 && matched.length === 0),
      isMatchWindow,
      isMatchStart,
      isPast,
    };
  });
}
