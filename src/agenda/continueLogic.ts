import type { CareerHeader } from "../types";
import type { AgendaView, EntryView, Kind } from "./types";
import { clockOf } from "./types";

export type ContinueMode = "smart" | "evening" | "next_day" | "matchday";

export interface ContinuePrefs {
  /** Option A: run routine non-meeting & delegated items silently in background without popups. */
  autoFlowRoutines: boolean;
  /** Option B: pause at 18:00 evening free time instead of silently jumping straight to tomorrow 08:00. */
  pauseAtEvening: boolean;
}

export const DEFAULT_CONTINUE_PREFS: ContinuePrefs = {
  autoFlowRoutines: true,
  pauseAtEvening: true,
};

export const EVENING_MINUTE = 18 * 60;
const STORAGE_KEY = "fsw_continue_prefs_v1";

export function loadContinuePrefs(): ContinuePrefs {
  if (typeof window === "undefined") return { ...DEFAULT_CONTINUE_PREFS };
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return { ...DEFAULT_CONTINUE_PREFS };
    const parsed = JSON.parse(raw) as Partial<ContinuePrefs>;
    return {
      autoFlowRoutines: typeof parsed.autoFlowRoutines === "boolean" ? parsed.autoFlowRoutines : DEFAULT_CONTINUE_PREFS.autoFlowRoutines,
      pauseAtEvening: typeof parsed.pauseAtEvening === "boolean" ? parsed.pauseAtEvening : DEFAULT_CONTINUE_PREFS.pauseAtEvening,
    };
  } catch {
    return { ...DEFAULT_CONTINUE_PREFS };
  }
}

export function saveContinuePrefs(prefs: ContinuePrefs): void {
  if (typeof window === "undefined") return;
  try {
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(prefs));
  } catch {
    // Ignore storage quota / privacy errors
  }
}

const MEETING_KINDS = new Set<Kind>(["club_meeting", "board_meeting", "team_meeting", "press_conference"]);

export function isMeetingKind(kind: Kind): boolean {
  return MEETING_KINDS.has(kind);
}

/**
 * Option A priority classifier:
 * - Hard Stop (true): manually booked items (!routine), urgent items, or personal meetings (meeting && !auto).
 * - Auto-Flow (false): routine non-meetings (training, office, media spot, club event, day off, travel)
 *   and delegated routine meetings (routine && meeting && auto).
 */
export function isPriorityEntry(entry: EntryView): boolean {
  if (entry.status !== "planned") return false;
  if (entry.conv !== null) return false;
  if (isMeetingKind(entry.kind) && entry.reached) return false;
  if (entry.urgent || !entry.routine) return true;
  if (isMeetingKind(entry.kind) && !entry.auto) return true;
  return false;
}

export function entryStartMinute(entry: EntryView): number {
  if (entry.minute !== null && entry.minute !== undefined) return entry.minute;
  if (entry.slot === "morning") return 10 * 60;
  if (entry.slot === "afternoon") return 14 * 60;
  return 19 * 60;
}

function shortEntryLabel(entry: EntryView): string {
  switch (entry.kind) {
    case "press_conference":
      return "Press Conf";
    case "board_meeting":
      return "Board Mtg";
    case "team_meeting":
      return "Team Mtg";
    case "club_meeting":
      return "Staff Mtg";
    case "trip":
      return "Club Visit";
    case "travel":
      return "Travel";
    case "training":
      return "Training";
    case "academy":
      return "Academy";
    default: {
      const t = entry.title.trim();
      return t.length > 14 ? `${t.slice(0, 13)}…` : t;
    }
  }
}

export interface ContinuePlan {
  /** Short action kicker rendered above the destination label (e.g. "Continue to", "Live now"). */
  kicker: string;
  /** Primary short label inside the Continue CTA (Option B). */
  label: string;
  /** Optional compact badge/time tag (e.g. "10:00", "18:00", "Fri"). */
  badge: string | null;
  /** Tooltip explaining exactly where clicking the primary CTA will stop. */
  tooltip: string;
  /** Which advance mode the primary click executes. */
  mode: ContinueMode;
  /** Number of remaining routine entries today that will auto-flow silently. */
  autoFlowCount: number;
}

function nextDayShortName(isoDate: string | undefined): string | null {
  if (!isoDate) return null;
  const parts = isoDate.split("-").map(Number);
  if (parts.length !== 3 || parts.some((n) => Number.isNaN(n))) return null;
  const d = new Date(Date.UTC(parts[0], parts[1] - 1, parts[2] + 1));
  return d.toLocaleDateString("en-GB", { weekday: "short", timeZone: "UTC" });
}

function daysUntilDate(fromIso: string | undefined, toIso: string | undefined): number | null {
  if (!fromIso || !toIso) return null;
  const a = Date.parse(`${fromIso}T00:00:00Z`);
  const b = Date.parse(`${toIso}T00:00:00Z`);
  if (Number.isNaN(a) || Number.isNaN(b)) return null;
  return Math.round((b - a) / 86400000);
}

/**
 * Computes the explicit dynamic Continue CTA label and stop preview (Option B)
 * taking into account Option A auto-flow rules and evening-pause preference.
 */
export function computeContinuePlan(
  view: AgendaView | null,
  header: Pick<CareerHeader, "date" | "match_today" | "out_of_work" | "next_fixture" | "seat"> | null,
  prefs: ContinuePrefs,
): ContinuePlan {
  if (header?.out_of_work) {
    return {
      kicker: "Continue to",
      label: "Next Day",
      badge: nextDayShortName(header.date),
      tooltip: "Let one day pass while clubs consider decisions (Space)",
      mode: "next_day",
      autoFlowCount: 0,
    };
  }

  // Non-club seats (e.g. player/agent/journalist) keep direct day/match advance
  if (header?.seat?.person) {
    if (header.match_today) {
      return {
        kicker: "Continue to",
        label: "Go to Match",
        badge: null,
        tooltip: "Head straight to today's match (Space)",
        mode: "smart",
        autoFlowCount: 0,
      };
    }
    return {
      kicker: "Continue to",
      label: "Next Day",
      badge: nextDayShortName(header.date),
      tooltip: "Advance to the next day (Space)",
      mode: "next_day",
      autoFlowCount: 0,
    };
  }

  if (!view || !view.active) {
    if (header?.match_today) {
      return {
        kicker: "Continue to",
        label: "Go to Match",
        badge: null,
        tooltip: "Head to today's match (Space)",
        mode: "smart",
        autoFlowCount: 0,
      };
    }
    return {
      kicker: "Continue to",
      label: "Next Day",
      badge: nextDayShortName(header?.date),
      tooltip: "Advance to tomorrow morning at 08:00 (Space)",
      mode: "next_day",
      autoFlowCount: 0,
    };
  }

  if (view.ongoing) {
    return {
      kicker: "Live now",
      label: "Rejoin Meeting",
      badge: view.ongoing.ends,
      tooltip: `${view.ongoing.title} is under way until ${view.ongoing.ends}. Click to rejoin, hand over or skip.`,
      mode: "smart",
      autoFlowCount: 0,
    };
  }

  const nowMin = view.now.minute;
  const plannedToday = view.today
    .filter((e) => e.status === "planned" && e.conv === null && !(isMeetingKind(e.kind) && e.reached))
    .sort((a, b) => entryStartMinute(a) - entryStartMinute(b));

  const hardStops = prefs.autoFlowRoutines ? plannedToday.filter(isPriorityEntry) : plannedToday;
  const autoFlowItems = prefs.autoFlowRoutines ? plannedToday.filter((e) => !isPriorityEntry(e)) : [];

  const nextMatch = view.match_today;
  const nextHard = hardStops[0] ?? null;
  const nextHardMin = nextHard ? entryStartMinute(nextHard) : Number.POSITIVE_INFINITY;
  const matchArrivalMin = nextMatch ? nextMatch.arrival_minute : Number.POSITIVE_INFINITY;

  // Match arrives before any priority meeting today
  if (nextMatch && matchArrivalMin <= nextHardMin) {
    const autoBefore = autoFlowItems.filter((e) => entryStartMinute(e) < matchArrivalMin).length;
    return {
      kicker: "Continue to",
      label: "Matchday",
      badge: nextMatch.kickoff,
      tooltip:
        autoBefore > 0
          ? `Auto-handles ${autoBefore} routine item${autoBefore > 1 ? "s" : ""} and takes you to ${nextMatch.opponent} (KO ${nextMatch.kickoff}).`
          : `Head to today's match vs ${nextMatch.opponent} (KO ${nextMatch.kickoff}).`,
      mode: "smart",
      autoFlowCount: autoBefore,
    };
  }

  // Next priority stop today
  if (nextHard) {
    const timeStr = clockOf(nextHardMin);
    const autoBefore = autoFlowItems.filter((e) => entryStartMinute(e) < nextHardMin).length;
    const eveningBefore = prefs.pauseAtEvening && nowMin < EVENING_MINUTE && nextHardMin > EVENING_MINUTE;
    if (eveningBefore) {
      const autoBeforeEve = autoFlowItems.filter((e) => entryStartMinute(e) <= EVENING_MINUTE).length;
      return {
        kicker: "Continue to",
        label: "Evening",
        badge: "18:00",
        tooltip:
          autoBeforeEve > 0
            ? `Auto-handles ${autoBeforeEve} routine item${autoBeforeEve > 1 ? "s" : ""} and pauses at 18:00 evening free time before ${nextHard.title} (${timeStr}).`
            : `Advance to 18:00 evening free time before ${nextHard.title} (${timeStr}).`,
        mode: "smart",
        autoFlowCount: autoBeforeEve,
      };
    }
    return {
      kicker: "Continue to",
      label: shortEntryLabel(nextHard),
      badge: timeStr,
      tooltip:
        autoBefore > 0
          ? `Auto-handles ${autoBefore} routine item${autoBefore > 1 ? "s" : ""} and stops at ${nextHard.title} (${timeStr}).`
          : `Advance to ${nextHard.title} at ${timeStr}.`,
      mode: "smart",
      autoFlowCount: autoBefore,
    };
  }

  // No hard stops left today. Check whether we should pause at Evening (18:00) before rolling to tomorrow.
  if (prefs.pauseAtEvening && !view.now.day_over && nowMin < EVENING_MINUTE) {
    return {
      kicker: "Continue to",
      label: "Evening",
      badge: "18:00",
      tooltip:
        autoFlowItems.length > 0
          ? `Auto-handles ${autoFlowItems.length} routine item${autoFlowItems.length > 1 ? "s" : ""} and pauses at 18:00 so you still have evening free time.`
          : "Advance to 18:00 evening free time without skipping to tomorrow.",
      mode: "smart",
      autoFlowCount: autoFlowItems.length,
    };
  }

  // Trip home due from another town
  if (view.trip_home) {
    return {
      kicker: "Continue to",
      label: "Travel Home",
      badge: view.trip_home.leave,
      tooltip: `Head home from ${view.trip_home.from} at ${view.trip_home.leave}.`,
      mode: "smart",
      autoFlowCount: autoFlowItems.length,
    };
  }

  // Next day (08:00)
  const tomorrowName = nextDayShortName(view.now.date);
  const daysToNextMatch = daysUntilDate(view.now.date, header?.next_fixture?.date);
  const tomorrowIsMatch = daysToNextMatch === 1;
  return {
    kicker: "Continue to",
    label: tomorrowIsMatch ? "Matchday" : "Next Day",
    badge: tomorrowIsMatch ? tomorrowName : tomorrowName,
    tooltip:
      tomorrowIsMatch
        ? `Wrap up today and move to tomorrow morning (Matchday, ${tomorrowName} 08:00).`
        : autoFlowItems.length > 0
          ? `Auto-handles ${autoFlowItems.length} routine item${autoFlowItems.length > 1 ? "s" : ""} and advances to tomorrow 08:00.`
          : `Wrap up today and move to tomorrow morning (${tomorrowName ?? "08:00"}).`,
    mode: "smart",
    autoFlowCount: autoFlowItems.length,
  };
}

export interface WaitOption {
  /** Minutes to wait, or null to wait right up to the next scheduled event / kick-off today. */
  minutes: number | null;
  label: string;
  title: string;
  disabled: boolean;
}

export interface WaitContext {
  options: WaitOption[];
  /** Helpful contextual hint, e.g. "Club office opens at 08:30" or "Next: Press conference at 10:00". */
  hint: string | null;
}

/**
 * Computes the "Wait here" buttons (+10m, +30m, +1h, Until next) and a subtle hint
 * for both the top-right Location dropdown and the Location page.
 */
export function computeWaitOptions(view: AgendaView): WaitContext {
  const dayOver = view.now.day_over || view.now.minute >= 23 * 60;
  const options: WaitOption[] = [
    { minutes: 10, label: "+10m", title: "Wait 10 minutes at your current location", disabled: dayOver },
    { minutes: 30, label: "+30m", title: "Wait 30 minutes at your current location", disabled: dayOver },
    { minutes: 60, label: "+1h", title: "Wait 1 hour at your current location", disabled: dayOver },
  ];

  // Check if there is an upcoming event or match later today for "Until HH:MM"
  let nextClock: string | null = null;
  let nextTitle: string | null = null;
  let nextMinute: number | null = null;

  const plannedLater = view.today
    .filter((e) => e.status === "planned" && e.conv === null && entryStartMinute(e) > view.now.minute)
    .sort((a, b) => entryStartMinute(a) - entryStartMinute(b))[0];

  if (plannedLater) {
    nextMinute = entryStartMinute(plannedLater);
    nextClock = clockOf(nextMinute);
    nextTitle = plannedLater.title;
  }

  if (view.match_today && view.match_today.arrival_minute > view.now.minute) {
    if (nextMinute === null || view.match_today.arrival_minute < nextMinute) {
      nextMinute = view.match_today.arrival_minute;
      nextClock = view.match_today.arrival;
      nextTitle = `matchday arrival (${view.match_today.opponent})`;
    }
  } else if (!nextClock && view.coming_up) {
    const [hh, mm] = view.coming_up[0].split(":").map(Number);
    const m = !Number.isNaN(hh) && !Number.isNaN(mm) ? hh * 60 + mm : null;
    if (m !== null && m > view.now.minute) {
      nextClock = view.coming_up[0];
      nextTitle = view.coming_up[1];
      nextMinute = m;
    }
  }

  if (nextClock && !dayOver) {
    options.push({
      minutes: null,
      label: `Until ${nextClock}`,
      title: `Wait here until ${nextTitle ?? "your next event"} at ${nextClock}`,
      disabled: false,
    });
  }

  // Contextual hint: highlight any venue that opens soon (e.g. "Opens at 08:30")
  const openingVenue = view.places.find((p) => p.status_hint && /opens at/i.test(p.status_hint));
  let hint: string | null = null;
  if (dayOver) {
    hint = "Day is over — advance to tomorrow when ready.";
  } else if (openingVenue?.status_hint) {
    hint = `${openingVenue.title}: ${openingVenue.status_hint}`;
  } else if (nextClock && nextTitle) {
    hint = `Next today: ${nextTitle} at ${nextClock}`;
  }

  return { options, hint };
}
