import type { DailyBlocks, DayEvent, DayPlan, HourConflict, PresenceSummary, Session, TeamIntensity, TrainingRules } from "../types";
import type { AgendaView, Attendance, Cadence, DayStart, DayStartPreview, Place, Preset, Routine, RoutineCard, RoutineCategory } from "./types";
import { PLACE_TITLE, clockOf } from "./types";

export const HOUR_STARTS: number[] = [
  9 * 60,
  10 * 60,
  11 * 60,
  12 * 60,
  13 * 60,
  14 * 60,
  15 * 60,
  16 * 60,
  17 * 60,
  18 * 60,
  19 * 60,
  20 * 60,
  21 * 60,
];

export const DEFAULT_DAILY_BLOCKS: DailyBlocks = {
  morning_start: 9 * 60,
  morning_end: 12 * 60,
  break_start: 12 * 60,
  break_end: 14 * 60,
  afternoon_start: 14 * 60,
  afternoon_end: 18 * 60,
  extra_start: 18 * 60,
  extra_end: 22 * 60,
  extra_enabled: true,
};

export const DEFAULT_TRAINING_RULES: Required<TrainingRules> = {
  recover_after_match: true,
  ease_before_match: true,
  rest_below: 70,
  microcycle_auto: true,
  non_starter_topup: true,
  auto_rest_day: true,
  auto_trim_congested: true,
};

export const CADENCE_OPTIONS: Record<Cadence["every"], { label: string; tip: string; hasWeekday?: boolean }> = {
  weekly: { label: "Every week", tip: "On the same day each week", hasWeekday: true },
  weekly_if_quiet: { label: "Weekly if quiet", tip: "Only runs if no squad meeting has happened in the last 7 days", hasWeekday: true },
  fortnightly: { label: "Every 2 weeks", tip: "On the same day every other week", hasWeekday: true },
  twice_monthly: { label: "Twice a month", tip: "Runs around the 1st and 15th of each month" },
  monthly: { label: "Monthly", tip: "First free weekday of each month" },
  pre_match: { label: "-1MD (Pre-match)", tip: "The day before each fixture; switches to the away ground on overnight trips" },
  match_prep: { label: "-2/-1MD (Game plan)", tip: "Two days before each match, sliding to -1MD in tight turnarounds" },
  post_match: { label: "+1MD (Post-match)", tip: "The morning after each match" },
  post_match_review: { label: "+1MD (Video review)", tip: "Day after each match; merges into prep during congested weeks" },
  match_day: { label: "Match day", tip: "Short broadcast interview on matchdays" },
  milestones: { label: "Milestones", tip: "Season launch, new appointment, marquee signings, deadline day, season finale" },
};

export const ATTENDANCE_OPTIONS: [Attendance, string, string][] = [
  ["always", "Always attend", "You handle every media duty yourself"],
  ["big_games", "Big games & crises", "You take derbies, cups, TV clashes & milestones; your assistant handles routine games"],
  ["delegate", "Delegate to assistant", "Your assistant handles media by default (high-stakes milestones still notify you)"],
];

export interface RoutineSectionInfo {
  id: RoutineCategory;
  title: string;
  subtitle: string;
  note?: string;
}

export const ROUTINE_SECTIONS: RoutineSectionInfo[] = [
  {
    id: "press",
    title: "Press Conferences & Media",
    subtitle: "Season milestones, -1MD pre-match pressers (moving to away ground on overnight trips), matchday tunnel hits, and post-match media.",
    note: "Post-match press conferences follow your Pre-match Press attendance policy automatically after every full-time whistle.",
  },
  {
    id: "staff",
    title: "Staff Meetings",
    subtitle: "Weekly check-ins, -1MD selection & medical briefing, +1MD debrief, recruitment (monthly/twice-monthly, auto-weekly in windows), and academy pathway.",
  },
  {
    id: "squad",
    title: "Squad Meetings",
    subtitle: "Weekly fallback (if quiet for 7 days), -2/-1MD opponent scouting & game plan, +1MD video review, and senior leadership check-in.",
    note: "Matchday dressing-room talks (pre-match, half-time, and post-match) are anchored directly into the live matchday flow.",
  },
  {
    id: "board",
    title: "Boardroom",
    subtitle: "Monthly review covering league progress, finances, facilities, and upcoming transfer window strategy.",
  },
  {
    id: "training",
    title: "Training Ground Presence",
    subtitle: "Your daily routine follows the First Team Squad Schedule by default (1-hour stackable modules across morning, midday free & easy, afternoon, and extra hours).",
  },
];

export function inferCategory(card: RoutineCard): RoutineCategory {
  if (card.category) return card.category;
  const k = card.routine.kind;
  if (k === "press_conference" || k === "media_spot") return "press";
  if (k === "club_meeting") return "staff";
  if (k === "team_meeting") return "squad";
  if (k === "board_meeting") return "board";
  return "training";
}

export function groupRoutineCards(cards: RoutineCard[]): { section: RoutineSectionInfo; cards: RoutineCard[] }[] {
  return ROUTINE_SECTIONS.map((section) => ({
    section,
    cards: cards.filter((c) => inferCategory(c) === section.id),
  })).filter((g) => g.cards.length > 0);
}

export function formatBlockRange(start: number, end: number): string {
  return `${clockOf(start)}–${clockOf(end)}`;
}

export function validateDailyBlocks(b: DailyBlocks): string | null {
  if (b.morning_start < 6 * 60 || b.extra_end > 22 * 60) {
    return "Training hours must fall between 06:00 and 22:00.";
  }
  if (b.morning_start >= b.morning_end) return "Morning end must be after morning start.";
  if (b.morning_end > b.break_start || b.break_start >= b.break_end) return "Midday free & easy block must sit between morning and afternoon.";
  if (b.break_end > b.afternoon_start || b.afternoon_start >= b.afternoon_end) return "Afternoon session must start after midday break.";
  if (b.afternoon_end > b.extra_start || b.extra_start >= b.extra_end) return "Extra evening block must follow the afternoon session.";
  return null;
}

export function cadenceSummaryText(c: Cadence, autoTrim?: boolean, windowBoost?: boolean, windowOpen?: boolean): string {
  const DAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
  let base: string;
  switch (c.every) {
    case "weekly":
      base = `Every ${DAYS[c.weekday] ?? "Mon"}`;
      break;
    case "weekly_if_quiet":
      base = `${DAYS[c.weekday] ?? "Thu"} if quiet for 7 days`;
      break;
    case "fortnightly":
      base = `Every 2nd ${DAYS[c.weekday] ?? "Tue"}`;
      break;
    case "twice_monthly":
      base = "Twice a month (1st & 15th)";
      break;
    case "monthly":
      base = "Monthly";
      break;
    case "pre_match":
      base = "-1MD (day before each match)";
      break;
    case "match_prep":
      base = "-2/-1MD (before each match)";
      break;
    case "post_match":
      base = "+1MD (morning after match)";
      break;
    case "post_match_review":
      base = "+1MD (post-match review)";
      break;
    case "match_day":
      base = "On match days";
      break;
    case "milestones":
      base = "Season & signing milestones";
      break;
  }
  const notes: string[] = [];
  if (windowBoost && windowOpen) notes.push("Boosted to weekly (window open)");
  else if (windowBoost) notes.push("Auto-weekly in transfer windows");
  if (autoTrim) notes.push("Auto-trimmed in 2+ match weeks");
  return notes.length > 0 ? `${base} · ${notes.join(" · ")}` : base;
}

export function addDaysIso(iso: string, delta: number): string {
  const [y, m, d] = iso.split("-").map(Number);
  const dt = new Date(Date.UTC(y, m - 1, d + delta));
  return `${dt.getUTCFullYear()}-${String(dt.getUTCMonth() + 1).padStart(2, "0")}-${String(dt.getUTCDate()).padStart(2, "0")}`;
}

export function mondayFirstWeekday(iso: string): number {
  const [y, m, d] = iso.split("-").map(Number);
  const utcDay = new Date(Date.UTC(y, m - 1, d)).getUTCDay(); // 0=Sun..6=Sat
  return (utcDay + 6) % 7; // 0=Mon..6=Sun
}

/** ISO date of the Monday of the week containing `iso`. */
export function mondayOfIso(iso: string): string {
  return addDaysIso(iso, -mondayFirstWeekday(iso));
}

/** Signed whole-day difference `b - a` between two YYYY-MM-DD dates. */
export function daysBetweenIso(a: string, b: string): number {
  const [ay, am, ad] = a.split("-").map(Number);
  const [by, bm, bd] = b.split("-").map(Number);
  const ta = Date.UTC(ay, am - 1, ad);
  const tb = Date.UTC(by, bm - 1, bd);
  return Math.round((tb - ta) / 86_400_000);
}

const SHORT_MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const SHORT_DAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

export function formatShortDayDate(iso: string): { weekday: string; dayNum: number; month: string; full: string } {
  const [, m, d] = iso.split("-").map(Number);
  const wd = mondayFirstWeekday(iso);
  const month = SHORT_MONTHS[(m ?? 1) - 1] ?? "";
  const weekday = SHORT_DAYS[wd] ?? "";
  return { weekday, dayNum: d ?? 1, month, full: `${weekday} ${d} ${month}` };
}

export function formatDateRangeLabel(startIso: string, endIso: string): string {
  const [sy, sm, sd] = startIso.split("-").map(Number);
  const [ey, em, ed] = endIso.split("-").map(Number);
  const sMon = SHORT_MONTHS[(sm ?? 1) - 1] ?? "";
  const eMon = SHORT_MONTHS[(em ?? 1) - 1] ?? "";
  if (sy === ey && sm === em) {
    return `${sd}–${ed} ${eMon} ${ey}`;
  }
  if (sy === ey) {
    return `${sd} ${sMon} – ${ed} ${eMon} ${ey}`;
  }
  return `${sd} ${sMon} ${sy} – ${ed} ${eMon} ${ey}`;
}

export const PLACE_SHORT_LABEL: Record<string, string> = {
  training_ground: "Training Ground",
  office: "Office",
  academy: "Academy",
  boardroom: "Boardroom",
  press_room: "Press Room",
  stadium: "Stadium",
  away_stadium: "Away Stadium",
  town: "Town",
  home: "Home",
  hotel: "Away Hotel",
};

/** Small icon for primary day venue sub-header (Idea 1). */
export function venueIconFor(venueKey: string): string {
  switch (venueKey) {
    case "stadium":
      return "🏟️";
    case "away_stadium":
    case "hotel":
      return "✈️";
    case "home":
      return "🏠";
    case "boardroom":
      return "🏛️";
    case "press_room":
      return "🎙️";
    case "office":
      return "💼";
    case "academy":
      return "🎓";
    case "town":
      return "🏙️";
    default:
      return "📍";
  }
}

/**
 * Idea 1 Primary Day Venue computation: determines the single venue label shown
 * beneath a day's column date header so routine slots at that venue stay clean.
 */
export function computeDayPrimaryVenue(params: {
  matchToday?: string | null;
  matchAway?: boolean;
  neutralVenue?: string | null;
  restDay?: boolean;
  planned?: boolean;
  hasTraining?: boolean;
  events?: DayEvent[];
}): { venue: string; venueKey: string } {
  const { matchToday, matchAway, neutralVenue, restDay, planned = true, hasTraining = false, events = [] } = params;
  const hasTravel = events.some((e) => e.kind === "travel");
  if (matchToday) {
    if (neutralVenue) return { venue: neutralVenue, venueKey: "stadium" };
    if (matchAway) return { venue: `Away · ${matchToday}`, venueKey: "away_stadium" };
    return { venue: "Home Stadium", venueKey: "stadium" };
  }
  if (restDay) {
    return { venue: "Rest Day", venueKey: "home" };
  }
  if (hasTravel && hasTraining) {
    return { venue: "Training Ground → Away", venueKey: "training_ground" };
  }
  if (hasTravel) {
    return { venue: "Away Travel", venueKey: "hotel" };
  }
  if (hasTraining) {
    return { venue: "Training Ground", venueKey: "training_ground" };
  }
  if (!planned) {
    if (events.length > 0) {
      return { venue: events[0].place_label || PLACE_SHORT_LABEL[events[0].place_key] || "Club", venueKey: events[0].place_key };
    }
    return { venue: "Training Ground", venueKey: "training_ground" };
  }
  return { venue: "Rest Day", venueKey: "home" };
}

/**
 * Idea 1 Exception-Only Micro Tag: returns null when the event's venue matches
 * the day's primary venue (zero visual clutter), and returns a compact label
 * (e.g. "Boardroom", "Press Room", "Office", "Away Hotel") only when different.
 */
export function exceptionVenueTag(eventPlaceKey: string | null | undefined, primaryVenueKey: string | null | undefined): string | null {
  if (!eventPlaceKey) return null;
  const primary = primaryVenueKey || "training_ground";
  if (eventPlaceKey === primary) return null;
  if (primary === "away_stadium" && eventPlaceKey === "stadium") return null;
  return PLACE_SHORT_LABEL[eventPlaceKey] ?? eventPlaceKey;
}

const INTENSITY_MULT: Record<TeamIntensity, number> = {
  light: 0.75,
  normal: 1.0,
  hard: 1.2,
};

export function isMeetingSession(s: Session): boolean {
  return (
    s === "post_match_review" ||
    s === "game_plan_meeting" ||
    s === "squad_meeting" ||
    s === "staff_briefing"
  );
}

export function isActivePlayerSession(s: Session): boolean {
  return s !== "rest" && s !== "free_easy" && s !== "staff_briefing";
}

export function isHeavyHourlySession(s: Session): boolean {
  return (
    s === "endurance" ||
    s === "power" ||
    s === "speed" ||
    s === "match_practice" ||
    s === "pressing_drills"
  );
}

/** True when a heavy physical drill is booked in late-night extra hours (20:00 or 21:00). */
export function isLateNightHeavy(hourIdx: number, s: Session): boolean {
  return hourIdx >= 11 && isHeavyHourlySession(s);
}

export function repeatWeight(occurrenceZeroBased: number): number {
  if (occurrenceZeroBased <= 0) return 1.0;
  if (occurrenceZeroBased === 1) return 0.75;
  return 0.55;
}

export const HOURLY_LOAD_MAP: Record<Session, number> = {
  rest: 0.0,
  free_easy: 0.0,
  staff_briefing: 0.0,
  post_match_review: 0.1,
  game_plan_meeting: 0.1,
  squad_meeting: 0.1,
  recovery: 0.1,
  opponent_review: 0.15,
  team_bonding: 0.2,
  game_reading: 0.25,
  set_pieces: 0.4,
  shape: 0.55,
  defensive_shape: 0.55,
  build_up_play: 0.6,
  attacking_shape: 0.65,
  ball_mastery: 0.75,
  finishing: 0.75,
  defending: 0.8,
  attacking_play: 0.8,
  transitions: 0.85,
  pressing_drills: 0.95,
  power: 1.0,
  speed: 1.1,
  endurance: 1.2,
  match_practice: 1.2,
};

export const HOURLY_PRESETS: Record<string, Session[][]> = {
  standard: [
    ["recovery", "recovery", "post_match_review", "free_easy", "free_easy", "ball_mastery", "rest", "rest", "rest", "rest", "rest", "rest", "rest"],
    ["staff_briefing", "shape", "attacking_shape", "free_easy", "free_easy", "finishing", "ball_mastery", "rest", "rest", "rest", "rest", "rest", "rest"],
    ["endurance", "defensive_shape", "speed", "free_easy", "free_easy", "defending", "transitions", "rest", "rest", "team_bonding", "rest", "rest", "rest"],
    ["attacking_play", "match_practice", "match_practice", "free_easy", "free_easy", "game_plan_meeting", "set_pieces", "rest", "rest", "rest", "rest", "rest", "rest"],
    ["shape", "set_pieces", "squad_meeting", "free_easy", "free_easy", "opponent_review", "recovery", "rest", "rest", "rest", "rest", "rest", "rest"],
    ["recovery", "rest", "rest", "free_easy", "free_easy", "rest", "rest", "rest", "rest", "rest", "rest", "rest", "rest"],
    ["recovery", "rest", "rest", "free_easy", "free_easy", "rest", "rest", "rest", "rest", "rest", "rest", "rest", "rest"],
  ],
  preseason: [
    ["endurance", "endurance", "recovery", "free_easy", "free_easy", "power", "ball_mastery", "rest", "rest", "rest", "rest", "rest", "rest"],
    ["speed", "ball_mastery", "pressing_drills", "free_easy", "free_easy", "shape", "recovery", "rest", "rest", "recovery", "rest", "rest", "rest"],
    ["endurance", "defensive_shape", "speed", "free_easy", "free_easy", "match_practice", "match_practice", "rest", "rest", "rest", "rest", "rest", "rest"],
    ["power", "shape", "squad_meeting", "free_easy", "free_easy", "attacking_play", "build_up_play", "rest", "rest", "team_bonding", "rest", "rest", "rest"],
    ["speed", "transitions", "set_pieces", "free_easy", "free_easy", "match_practice", "recovery", "rest", "rest", "rest", "rest", "rest", "rest"],
    ["endurance", "attacking_play", "game_plan_meeting", "free_easy", "free_easy", "recovery", "rest", "rest", "rest", "rest", "rest", "rest", "rest"],
    ["recovery", "rest", "rest", "free_easy", "free_easy", "rest", "rest", "rest", "rest", "rest", "rest", "rest", "rest"],
  ],
  congested: [
    ["recovery", "recovery", "post_match_review", "free_easy", "free_easy", "game_reading", "rest", "rest", "rest", "rest", "rest", "rest", "rest"],
    ["staff_briefing", "shape", "set_pieces", "free_easy", "free_easy", "game_plan_meeting", "recovery", "rest", "rest", "rest", "rest", "rest", "rest"],
    ["recovery", "rest", "rest", "free_easy", "free_easy", "rest", "rest", "rest", "rest", "rest", "rest", "rest", "rest"],
    ["recovery", "recovery", "post_match_review", "free_easy", "free_easy", "ball_mastery", "rest", "rest", "rest", "rest", "rest", "rest", "rest"],
    ["shape", "set_pieces", "game_plan_meeting", "free_easy", "free_easy", "recovery", "rest", "rest", "rest", "rest", "rest", "rest", "rest"],
    ["recovery", "rest", "rest", "free_easy", "free_easy", "rest", "rest", "rest", "rest", "rest", "rest", "rest", "rest"],
    ["recovery", "rest", "rest", "free_easy", "free_easy", "rest", "rest", "rest", "rest", "rest", "rest", "rest", "rest"],
  ],
  technical: [
    ["recovery", "ball_mastery", "post_match_review", "free_easy", "free_easy", "ball_mastery", "finishing", "rest", "rest", "rest", "rest", "rest", "rest"],
    ["staff_briefing", "attacking_play", "build_up_play", "free_easy", "free_easy", "endurance", "ball_mastery", "rest", "rest", "rest", "rest", "rest", "rest"],
    ["ball_mastery", "defending", "transitions", "free_easy", "free_easy", "finishing", "ball_mastery", "rest", "rest", "rest", "rest", "rest", "rest"],
    ["finishing", "match_practice", "match_practice", "free_easy", "free_easy", "game_plan_meeting", "set_pieces", "rest", "rest", "rest", "rest", "rest", "rest"],
    ["attacking_play", "set_pieces", "squad_meeting", "free_easy", "free_easy", "opponent_review", "recovery", "rest", "rest", "rest", "rest", "rest", "rest"],
    ["recovery", "rest", "rest", "free_easy", "free_easy", "rest", "rest", "rest", "rest", "rest", "rest", "rest", "rest"],
    ["recovery", "rest", "rest", "free_easy", "free_easy", "rest", "rest", "rest", "rest", "rest", "rest", "rest", "rest"],
  ],
  tactical: [
    ["recovery", "game_reading", "post_match_review", "free_easy", "free_easy", "shape", "rest", "rest", "rest", "rest", "rest", "rest", "rest"],
    ["staff_briefing", "defensive_shape", "pressing_drills", "free_easy", "free_easy", "build_up_play", "shape", "rest", "rest", "rest", "rest", "rest", "rest"],
    ["endurance", "defensive_shape", "transitions", "free_easy", "free_easy", "match_practice", "match_practice", "rest", "rest", "rest", "rest", "rest", "rest"],
    ["attacking_shape", "set_pieces", "game_plan_meeting", "free_easy", "free_easy", "game_reading", "shape", "rest", "rest", "team_bonding", "rest", "rest", "rest"],
    ["shape", "set_pieces", "squad_meeting", "free_easy", "free_easy", "opponent_review", "recovery", "rest", "rest", "rest", "rest", "rest", "rest"],
    ["recovery", "rest", "rest", "free_easy", "free_easy", "rest", "rest", "rest", "rest", "rest", "rest", "rest", "rest"],
    ["recovery", "rest", "rest", "free_easy", "free_easy", "rest", "rest", "rest", "rest", "rest", "rest", "rest", "rest"],
  ],
  youth: [
    ["recovery", "ball_mastery", "post_match_review", "free_easy", "free_easy", "game_reading", "rest", "rest", "rest", "rest", "rest", "rest", "rest"],
    ["staff_briefing", "finishing", "speed", "free_easy", "free_easy", "ball_mastery", "build_up_play", "rest", "rest", "rest", "rest", "rest", "rest"],
    ["ball_mastery", "defending", "transitions", "free_easy", "free_easy", "match_practice", "ball_mastery", "rest", "rest", "team_bonding", "rest", "rest", "rest"],
    ["attacking_play", "match_practice", "squad_meeting", "free_easy", "free_easy", "game_plan_meeting", "set_pieces", "rest", "rest", "rest", "rest", "rest", "rest"],
    ["game_reading", "set_pieces", "shape", "free_easy", "free_easy", "opponent_review", "recovery", "rest", "rest", "rest", "rest", "rest", "rest"],
    ["recovery", "rest", "rest", "free_easy", "free_easy", "rest", "rest", "rest", "rest", "rest", "rest", "rest", "rest"],
    ["recovery", "rest", "rest", "free_easy", "free_easy", "rest", "rest", "rest", "rest", "rest", "rest", "rest", "rest"],
  ],
};

export function computeHourlyDayLoad(hours: Session[]): { load: number; heavyStackIndices: number[]; lateNightIndices: number[] } {
  const seen = new Map<Session, number>();
  let total = 0;
  let prevHeavy = false;
  const heavyStackIndices: number[] = [];
  const lateNightIndices: number[] = [];
  for (let i = 0; i < hours.length; i++) {
    const s = hours[i];
    const base = HOURLY_LOAD_MAP[s] ?? 0;
    if (base > 0) {
      const occ = seen.get(s) ?? 0;
      seen.set(s, occ + 1);
      total += base * repeatWeight(occ);
      const heavy = isHeavyHourlySession(s);
      if (heavy && prevHeavy) {
        total += 0.25;
        heavyStackIndices.push(i);
      }
      if (isLateNightHeavy(i, s)) {
        total += 0.25;
        lateNightIndices.push(i);
      }
      prevHeavy = heavy;
    } else {
      prevHeavy = false;
    }
  }
  return { load: Number(total.toFixed(2)), heavyStackIndices, lateNightIndices };
}

export function syncSummaryDay(hours: Session[]): Session[] {
  const pick = (slice: Session[]): Session => {
    let best: Session = "rest";
    let bestLoad = -1;
    for (const s of slice) {
      if (s === "rest" || s === "free_easy") continue;
      const l = HOURLY_LOAD_MAP[s] ?? 0;
      if (l > bestLoad) {
        best = s;
        bestLoad = l;
      }
    }
    return best;
  };
  return [pick(hours.slice(0, 3)), pick(hours.slice(5, 9)), pick(hours.slice(9, 13))];
}

export interface HourlyRun {
  startMin: number;
  endMin: number;
  session: Session;
  count: number;
  indices: number[];
}

/** Merge consecutive identical non-rest hourly slots (e.g. 09:00 + 10:00 Recovery -> 09:00–11:00 Recovery (2h)). */
export function collapseHourlyRuns(hours: Session[], hourStarts: number[] = HOUR_STARTS): HourlyRun[] {
  const runs: HourlyRun[] = [];
  for (let i = 0; i < hours.length; i++) {
    const s = hours[i];
    if (!s || s === "rest" || s === "free_easy") continue;
    const startMin = hourStarts[i] ?? (9 + i) * 60;
    const prev = runs[runs.length - 1];
    if (prev && prev.session === s && prev.endMin === startMin) {
      prev.endMin = startMin + 60;
      prev.count += 1;
      prev.indices.push(i);
    } else {
      runs.push({ startMin, endMin: startMin + 60, session: s, count: 1, indices: [i] });
    }
  }
  return runs;
}

/** Pure TypeScript mirror of Rust manager presence vs delegation efficiency rules. */
export function computePresenceSummary(params: {
  scheduledHours: number;
  presentHours: number;
  excusedHours: number;
  unexcusedHours: number;
  assistantName: string;
  assistantRating: number;
  delegateSchedule: boolean;
}): PresenceSummary {
  const { scheduledHours, presentHours, excusedHours, unexcusedHours, assistantName, assistantRating, delegateSchedule } = params;
  const rating = Math.max(20, Math.min(99, assistantRating));
  const excusedEff = Math.max(0.76, Math.min(0.90, 0.78 + (0.12 * rating) / 100));
  const unexcusedEff = Math.max(0.55, Math.min(0.78, 0.55 + (0.23 * rating) / 100));
  const eff =
    scheduledHours > 0
      ? Number(
          Math.max(
            0.55,
            Math.min(1.0, (presentHours + excusedHours * excusedEff + unexcusedHours * unexcusedEff) / scheduledHours),
          ).toFixed(3),
        )
      : 1.0;
  const unexcusedShare = scheduledHours > 0 ? unexcusedHours / scheduledHours : 0;
  const trustRisk = unexcusedHours >= 4 && unexcusedShare >= 0.25;
  let note: string;
  if (trustRisk) {
    note = `Missed ${unexcusedHours}h unexcused this week — players expect you on the pitch (risk of trust dip).`;
  } else if (unexcusedHours > 0) {
    note = `${assistantName} covered ${unexcusedHours}h while you were away (${Math.round(eff * 100)}% efficiency).`;
  } else if (excusedHours > 0) {
    note = `${assistantName} covered ${excusedHours}h during club/media duties (~${Math.round(excusedEff * 100)}% efficiency, no trust penalty).`;
  } else if (delegateSchedule) {
    note = `${assistantName} plans the weekly schedule — your pitch attendance still unlocks full 100% session effect.`;
  } else {
    note = "Your daily routine follows the First Team squad schedule at 100% pitch presence.";
  }
  return {
    scheduled_hours: scheduledHours,
    present_hours: presentHours,
    excused_hours: excusedHours,
    unexcused_hours: unexcusedHours,
    efficiency: eff,
    assistant_name: assistantName,
    assistant_rating: rating,
    delegate_schedule: delegateSchedule,
    trust_risk: trustRisk,
    note,
  };
}

export type AssistantBias = "tactical" | "fitness" | "attacking" | "defending" | "technical";

export interface AssistantWeekPlanResult {
  plan: string;
  planName: string;
  intensity: TeamIntensity;
  hourly: Session[][];
  schedule: Session[][];
  assistantNote: string;
  assistantTweaks: [number, number][];
}

const PRESET_LABELS: Record<string, string> = {
  standard: "Standard week",
  preseason: "Pre-season block",
  congested: "Busy fixture list",
  technical: "Technical focus",
  tactical: "Tactical focus",
  youth: "Development",
};

/**
 * Pure TypeScript mirror of Rust `delegate_week_inner`: builds an immediate,
 * tailored weekly 1-hour timetable based on fixtures, squad state, weakest
 * tactical area, next opponent, and assistant coaching bias.
 */
export function planAssistantWeek(params: {
  assistantName: string;
  bias: AssistantBias;
  competence: number;
  started?: boolean;
  matchesInWeek: number;
  matchWeekdays?: boolean[];
  avgJaded: number;
  avgSharpness: number;
  familiarity: number;
  cohesion: number;
  setPiecesDrilled: number;
  drilled: {
    in_possession: number;
    out_of_possession: number;
    pressing: number;
    build_up: number;
    transition: number;
    set_pieces: number;
  };
  ourRep: number;
  nextOpponent?: { name: string; rep: number } | null;
}): AssistantWeekPlanResult {
  const {
    assistantName,
    bias,
    competence,
    started = true,
    matchesInWeek,
    matchWeekdays = [false, false, false, false, false, false, false],
    avgJaded,
    avgSharpness,
    familiarity,
    cohesion,
    setPiecesDrilled,
    drilled,
    ourRep,
    nextOpponent,
  } = params;

  let key = "standard";
  let intensity: TeamIntensity = "normal";
  let baseWhy = "a balanced league week";

  if (!started) {
    key = "preseason";
    intensity = competence >= 60 ? "normal" : "hard";
    baseWhy = "pre-season fitness build-up";
  } else if (competence >= 60 && avgJaded >= 0.48) {
    key = "congested";
    intensity = "light";
    baseWhy = "heavy squad legs needing a lighter load";
  } else if (matchesInWeek >= 2) {
    key = "congested";
    intensity = "normal";
    baseWhy = "two or more matches this week";
  } else if (familiarity < 0.72 && competence >= 40) {
    key = "tactical";
    intensity = "normal";
    baseWhy = "building familiarity with the formation";
  } else if (bias === "technical" && competence >= 55 && avgSharpness < 0.85) {
    key = "technical";
    intensity = "normal";
    baseWhy = "sharpening ball work and touch";
  }

  const hourly: Session[][] = (HOURLY_PRESETS[key] ?? HOURLY_PRESETS.standard).map((day) => [...day]);
  const tweaks: [number, number][] = [];
  const reasons: string[] = [];

  const applySwap = (day: number, hour: number, next: Session): boolean => {
    if (day < 0 || day >= 7 || hour < 0 || hour >= 9 || hour === 3 || hour === 4 || matchWeekdays[day]) {
      return false;
    }
    if (tweaks.some(([d, h]) => d === day && h === hour) || hourly[day][hour] === next) return false;
    hourly[day][hour] = next;
    tweaks.push([day, hour]);
    return true;
  };

  // 1. Set-piece protection
  const currentSp = hourly.flat().filter((s) => s === "set_pieces").length;
  if ((setPiecesDrilled < 2 || drilled.set_pieces < 0.78) && currentSp < 2) {
    if (applySwap(3, 6, "set_pieces") || applySwap(1, 6, "set_pieces") || applySwap(3, 7, "set_pieces")) {
      reasons.push("boosted Set pieces");
    }
  }

  // 2. Cohesion lift
  if (cohesion < 0.65 && (applySwap(3, 7, "team_bonding") || applySwap(4, 7, "team_bonding"))) {
    reasons.push("added Team bonding for cohesion");
  }

  // 3. Sharpness top-up
  if (avgSharpness < 0.78 && avgJaded < 0.42 && matchesInWeek <= 1) {
    if (applySwap(1, 5, "ball_mastery") || applySwap(2, 7, "match_practice")) {
      reasons.push("added sharpness top-up");
    }
  }

  // 4. Next opponent & weakest tactical area
  if (nextOpponent) {
    if (nextOpponent.rep > ourRep + 4) {
      let changed = applySwap(2, 5, "defensive_shape");
      changed = applySwap(2, 6, "transitions") || changed;
      if (changed) reasons.push(`defensive & transition prep for ${nextOpponent.name}`);
    } else if (ourRep > nextOpponent.rep + 4) {
      let changed = applySwap(1, 5, "attacking_play");
      changed = applySwap(2, 5, "finishing") || changed;
      if (changed) reasons.push(`attacking prep for ${nextOpponent.name}`);
    } else {
      const areas: [string, number, Session][] = [
        ["pressing", drilled.pressing, "pressing_drills"],
        ["build-up", drilled.build_up, "build_up_play"],
        ["transitions", drilled.transition, "transitions"],
        ["defensive shape", drilled.out_of_possession, "defensive_shape"],
        ["attacking shape", drilled.in_possession, "attacking_shape"],
        ["set pieces", drilled.set_pieces, "set_pieces"],
      ];
      areas.sort((a, b) => a[1] - b[1]);
      const [areaName, , sess] = areas[0];
      if (applySwap(1, 6, sess) || applySwap(2, 5, sess) || applySwap(2, 7, sess)) {
        reasons.push(`drilled ${areaName} ahead of ${nextOpponent.name}`);
      }
    }
  }

  // 5. Assistant personality fingerprint (always picks an unclaimed slot so earlier tweaks stay intact)
  if (bias === "tactical") {
    if (applySwap(1, 6, "game_reading") || applySwap(1, 7, "game_reading") || applySwap(3, 7, "game_reading")) {
      reasons.push("tactical game-reading focus");
    }
  } else if (bias === "fitness") {
    if (avgJaded < 0.45 && matchesInWeek <= 1) {
      if (applySwap(1, 5, "power") || applySwap(2, 0, "speed") || applySwap(1, 7, "power")) {
        reasons.push("physical conditioning focus");
      }
    } else if (applySwap(4, 6, "recovery") || applySwap(4, 7, "recovery")) {
      reasons.push("extra recovery management");
    }
  } else if (bias === "attacking") {
    if (applySwap(1, 6, "attacking_play") || applySwap(3, 0, "finishing") || applySwap(1, 7, "finishing")) {
      reasons.push("attacking drills focus");
    }
  } else if (bias === "defending") {
    if (applySwap(2, 5, "defensive_shape") || applySwap(1, 2, "defending") || applySwap(2, 7, "defending")) {
      reasons.push("defensive organisation focus");
    }
  } else if (bias === "technical") {
    if (applySwap(3, 0, "ball_mastery") || applySwap(1, 2, "build_up_play") || applySwap(1, 7, "ball_mastery")) {
      reasons.push("technical ball-work focus");
    }
  }

  // 6. Competence guardrail: smooth accidental back-to-back heavy stacks
  if (competence >= 55) {
    let smoothed = false;
    for (let d = 0; d < 7; d++) {
      if (matchWeekdays[d]) continue;
      for (let h = 1; h < 9; h++) {
        if (isHeavyHourlySession(hourly[d][h - 1]) && isHeavyHourlySession(hourly[d][h])) {
          hourly[d][h] = avgJaded >= 0.35 ? "recovery" : bias === "technical" || bias === "attacking" ? "ball_mastery" : "shape";
          if (!tweaks.some(([td, th]) => td === d && th === h)) {
            tweaks.push([d, h]);
          }
          smoothed = true;
        }
      }
    }
    if (smoothed) reasons.push("smoothed heavy back-to-back load");
  }

  const schedule = hourly.map((day) => syncSummaryDay(day));
  const planName = PRESET_LABELS[key] ?? "Standard week";
  const reasonText = reasons.length > 0 ? reasons.join(", ") : baseWhy;
  const assistantNote = nextOpponent
    ? `Planned by ${assistantName} (${planName} · vs ${nextOpponent.name}): ${reasonText}.`
    : `Planned by ${assistantName} (${planName}): ${reasonText}.`;

  return { plan: key, planName, intensity, hourly, schedule, assistantNote, assistantTweaks: tweaks };
}

/**
 * Pure TypeScript mirror of Rust `pick_vacant_meeting_slot`: finds a vacant minute
 * that avoids active first-team pitch sessions and existing busy ranges.
 */
export function pickVacantMeetingMinute(params: {
  hours: Session[];
  preferredSlot: "morning" | "afternoon" | "evening";
  duration?: number;
  busyRanges?: [number, number][];
}): number | null {
  const { hours, preferredSlot, duration = 60, busyRanges = [] } = params;
  const dur = Math.max(30, duration);
  const candidates =
    preferredSlot === "morning"
      ? [9 * 60, 10 * 60, 11 * 60, 12 * 60, 8 * 60, 13 * 60, 16 * 60, 15 * 60, 14 * 60, 17 * 60]
      : preferredSlot === "afternoon"
        ? [16 * 60, 15 * 60, 14 * 60, 13 * 60, 17 * 60, 12 * 60, 8 * 60, 9 * 60, 10 * 60, 11 * 60]
        : [18 * 60, 19 * 60, 20 * 60, 17 * 60, 16 * 60, 13 * 60, 12 * 60, 8 * 60, 15 * 60, 14 * 60];

  const overlapsPitch = (m: number) =>
    hours.some((s, idx) => {
      if (idx >= HOUR_STARTS.length || !isActivePlayerSession(s)) return false;
      const hs = HOUR_STARTS[idx];
      return m < hs + 60 && m + dur > hs;
    });

  const overlapsBusy = (m: number) => busyRanges.some(([bs, be]) => m < be && m + dur > bs);

  for (const m of candidates) {
    if (m < 8 * 60 || m + dur > 23 * 60) continue;
    if (!overlapsPitch(m) && !overlapsBusy(m)) return m;
  }
  return null;
}

export interface MatchMeta {
  opponent: string;
  away?: boolean;
  kickoff?: number;
  neutralVenue?: string | null;
}

/**
 * Pure TypeScript mirror of `fsw_core::career::training::day_plan` across the current season.
 * Enforces the rolling 2-week training horizon (`offset < 14` or explicitly early-planned weeks),
 * per-date overrides, Idea 1 primary day venues, and confirmed Week 3+ matches & events.
 */
export function computeMicrocycleDays(params: {
  startDate: string;
  daysCount?: number;
  matches: Record<string, string>; // iso date -> opponent short name
  matchMeta?: Record<string, MatchMeta>;
  schedule: Session[][];
  hourly?: Session[][];
  dateOverrides?: Record<string, Session[]>;
  earlyPlannedWeeks?: string[];
  eventsByDate?: Record<string, DayEvent[]>;
  conflictsByDate?: Record<string, HourConflict[]>;
  intensity: TeamIntensity;
  rules: TrainingRules;
  dailyBlocks: DailyBlocks;
  sessionLoads: Record<Session, number>;
}): DayPlan[] {
  const {
    startDate,
    daysCount = 14,
    matches,
    matchMeta,
    schedule,
    hourly: hourlyTemplate,
    dateOverrides,
    earlyPlannedWeeks = [],
    eventsByDate,
    conflictsByDate,
    intensity,
    rules,
    sessionLoads,
  } = params;
  const r: Required<TrainingRules> = { ...DEFAULT_TRAINING_RULES, ...rules };
  const mult = INTENSITY_MULT[intensity];
  const loadOf = (s: Session) => sessionLoads[s] ?? 0;
  const earlySet = new Set(earlyPlannedWeeks.map((d) => mondayOfIso(d)));

  const out: DayPlan[] = [];
  for (let offset = 0; offset < daysCount; offset++) {
    const date = addDaysIso(startDate, offset);
    const wd = mondayFirstWeekday(date);
    const customRow = dateOverrides?.[date];
    const hasCustom = Boolean(customRow && customRow.length === HOUR_STARTS.length);
    const planned = offset < 14 || earlySet.has(mondayOfIso(date)) || hasCustom;

    const base = schedule[wd] ?? ["rest", "rest", "rest"];
    let sessions: Session[] = planned ? [base[0] ?? "rest", base[1] ?? "rest", base[2] ?? "rest"] : ["rest", "rest", "rest"];
    const hourlyBase = hourlyTemplate?.[wd] ?? HOURLY_PRESETS.standard[wd];
    const hourly: Session[] = planned
      ? hasCustom
        ? [...(customRow as Session[])]
        : [...hourlyBase]
      : HOUR_STARTS.map(() => "rest" as Session);
    const changed: [number, string][] = [];
    const hourlyChanged: [number, string][] = [];

    const meta = matchMeta?.[date];
    const oppToday = meta?.opponent ?? matches[date] ?? null;
    const matchAway = Boolean(meta?.away);
    const matchKickoff = oppToday ? (meta?.kickoff ?? 15 * 60) : null;
    const tomorrow = Boolean(matches[addDaysIso(date, 1)] || matchMeta?.[addDaysIso(date, 1)]);
    const inTwo = Boolean(matches[addDaysIso(date, 2)] || matchMeta?.[addDaysIso(date, 2)]);
    const after = Boolean(matches[addDaysIso(date, -1)] || matchMeta?.[addDaysIso(date, -1)]);
    const twoAfter = Boolean(matches[addDaysIso(date, -2)] || matchMeta?.[addDaysIso(date, -2)]);
    const nextWithin3 = [1, 2, 3].some((d) => Boolean(matches[addDaysIso(date, d)] || matchMeta?.[addDaysIso(date, d)]));
    const matches7d = [-3, -2, -1, 0, 1, 2, 3].filter((d) => Boolean(matches[addDaysIso(date, d)] || matchMeta?.[addDaysIso(date, d)])).length;
    const congested = matches7d >= 2;

    const mdTag = oppToday
      ? "MD"
      : tomorrow
        ? "-1MD"
        : after
          ? "+1MD"
          : inTwo
            ? "-2MD"
            : twoAfter && !nextWithin3
              ? "+2MD"
              : null;

    let restDay = false;
    let nonStarterTopup = false;

    if (planned && hasCustom) {
      sessions = syncSummaryDay(hourly);
      if (!oppToday && hourly.every((s) => !isActivePlayerSession(s))) {
        restDay = true;
      }
    } else if (planned) {
      if (oppToday) {
        for (let i = 0; i < 3; i++) {
          if (loadOf(sessions[i]) > 1.0) {
            sessions[i] = "rest";
            changed.push([i, "Match day"]);
          }
        }
        for (let i = 0; i < hourly.length; i++) {
          if ((HOURLY_LOAD_MAP[hourly[i]] ?? 0) > 0.35 || (i >= 5 && hourly[i] !== "rest" && hourly[i] !== "free_easy")) {
            hourly[i] = "rest";
            hourlyChanged.push([i, "Match day"]);
          }
        }
      } else if (r.microcycle_auto && twoAfter && !nextWithin3 && !after && r.auto_rest_day) {
        restDay = true;
        for (let i = 0; i < 3; i++) {
          if (sessions[i] !== "rest") {
            sessions[i] = "rest";
            changed.push([i, "Squad rest day (+2MD)"]);
          }
        }
        for (let i = 0; i < hourly.length; i++) {
          if (hourly[i] !== "rest" && hourly[i] !== "free_easy") {
            hourly[i] = "rest";
            hourlyChanged.push([i, "Squad rest day (+2MD)"]);
          }
        }
      } else {
        if (after) {
          nonStarterTopup = r.microcycle_auto && r.non_starter_topup;
          if (r.microcycle_auto && r.recover_after_match) {
            if (sessions[0] !== "recovery" && sessions[0] !== "rest") {
              sessions[0] = "recovery";
              changed.push([0, "Starters recover (+1MD)"]);
            }
            if (loadOf(sessions[1]) > 1.6) {
              sessions[1] = "game_reading";
              changed.push([1, "Post-match video & light work (+1MD)"]);
            }
            for (let i = 0; i < 2; i++) {
              if (hourly[i] !== "recovery" && hourly[i] !== "rest" && hourly[i] !== "free_easy") {
                hourly[i] = "recovery";
                hourlyChanged.push([i, "Starters recover (+1MD)"]);
              }
            }
            if (hourly[2] !== "post_match_review") {
              hourly[2] = "post_match_review";
              hourlyChanged.push([2, "Post-match review (+1MD)"]);
            }
            for (let i = 5; i < 9; i++) {
              if ((HOURLY_LOAD_MAP[hourly[i]] ?? 0) > 0.65) {
                hourly[i] = "game_reading";
                hourlyChanged.push([i, "Light afternoon (+1MD)"]);
              }
            }
          }
        }
        if (tomorrow && r.ease_before_match) {
          for (let i = 0; i < 3; i++) {
            if (loadOf(sessions[i]) > 2.0) {
              sessions[i] = "shape";
              changed.push([i, "Matchday -1 sharpness"]);
            }
          }
          if (r.microcycle_auto && loadOf(sessions[1]) > 1.5) {
            sessions[1] = "set_pieces";
            changed.push([1, "Pre-match set pieces (-1MD)"]);
          }
          for (let i = 0; i < hourly.length; i++) {
            if ((HOURLY_LOAD_MAP[hourly[i]] ?? 0) > 0.85) {
              hourly[i] = "shape";
              hourlyChanged.push([i, "Matchday -1 sharpness"]);
            }
          }
          if (r.microcycle_auto && !hourly.includes("set_pieces") && hourly[1] !== "rest") {
            hourly[1] = "set_pieces";
            hourlyChanged.push([1, "Pre-match set pieces (-1MD)"]);
          }
        } else if (r.microcycle_auto && inTwo && !after) {
          if (!sessions.includes("opponent_review") && sessions[1] !== "rest") {
            sessions[1] = "opponent_review";
            changed.push([1, "Opponent scouting & prep (-2MD)"]);
          }
          if (!hourly.includes("game_plan_meeting") && !hourly.includes("opponent_review")) {
            hourly[5] = "game_plan_meeting";
            hourlyChanged.push([5, "Opponent scouting & game plan (-2MD)"]);
          }
        }
        if (r.microcycle_auto && congested && r.auto_trim_congested && !tomorrow && !after) {
          if (loadOf(sessions[1]) >= 2.2) {
            sessions[1] = "recovery";
            changed.push([1, "Auto-trimmed (congested week)"]);
          }
          for (let i = 5; i < hourly.length; i++) {
            if (isHeavyHourlySession(hourly[i])) {
              hourly[i] = "recovery";
              hourlyChanged.push([i, "Auto-trimmed (congested week)"]);
            }
          }
        }
      }
    }

    const events = eventsByDate?.[date] ?? [];
    const hasTraining = planned && hourly.some((s) => isActivePlayerSession(s));
    if (planned && !oppToday && !hasTraining) {
      restDay = true;
    }
    const { venue, venueKey } = computeDayPrimaryVenue({
      matchToday: oppToday,
      matchAway,
      neutralVenue: meta?.neutralVenue,
      restDay,
      planned,
      hasTraining,
      events,
    });

    const baseLoad = !planned
      ? 0
      : hourlyTemplate || hasCustom
        ? computeHourlyDayLoad(hourly).load
        : sessions.reduce((acc, s) => acc + loadOf(s), 0);
    const load = Number((baseLoad * mult).toFixed(2));
    const activeConflicts = planned
      ? (conflictsByDate?.[date] ?? []).filter((c) => isActivePlayerSession(hourly[c.hour_idx] ?? "rest"))
      : [];
    out.push({
      date,
      sessions,
      changed,
      match_today: oppToday,
      after_match: after && r.recover_after_match,
      load,
      md_tag: mdTag,
      non_starter_topup: nonStarterTopup,
      rest_day: restDay,
      congested,
      hourly,
      hourly_changed: hourlyChanged,
      conflicts: activeConflicts,
      planned,
      venue,
      venue_key: venueKey,
      match_away: matchAway,
      match_kickoff: matchKickoff,
      events,
    });
  }
  return out;
}

export const SESSION_LOAD_MAP: Record<Session, number> = {
  rest: 0.0,
  recovery: 0.2,
  endurance: 3.0,
  power: 2.5,
  speed: 2.8,
  ball_mastery: 2.0,
  finishing: 2.0,
  defending: 2.0,
  attacking_play: 2.0,
  shape: 1.4,
  game_reading: 0.6,
  set_pieces: 1.0,
  match_practice: 3.0,
  opponent_review: 0.4,
  team_bonding: 0.5,
  attacking_shape: 1.6,
  defensive_shape: 1.4,
  pressing_drills: 2.4,
  build_up_play: 1.5,
  transitions: 2.2,
  free_easy: 0.0,
  post_match_review: 0.2,
  game_plan_meeting: 0.2,
  squad_meeting: 0.2,
  staff_briefing: 0.0,
};

/** Default manager routine cards for browser preview & deterministic unit testing. */
export function buildManagerRoutineCards(windowOpen = true, congested = false): RoutineCard[] {
  const cards: RoutineCard[] = [
    {
      category: "press",
      routine: { key: "press_milestones", kind: "press_conference", cadence: { every: "milestones" }, slot: "afternoon", on: true, auto: false, topic: "face_press", attendance: "always", auto_trim: false, window_boost: false },
      title: "Season & milestone press conferences",
      place: "press_room",
      meeting: true,
      blurb: "Start of season, new appointment, marquee signing unveilings, deadline day, and end-of-season media.",
      topics: [["face_press", "Face the press", "Set the club narrative with reporters"]],
      chair: "Assistant manager",
      next: ["Mon 16 Mar, 14:00 (Transfer deadline preview)"],
      summary: "Scheduled automatically around key season & signing milestones.",
      allowed_cadences: ["milestones"],
      supports_attendance: false,
      supports_auto_trim: false,
      supports_window_boost: false,
    },
    {
      category: "press",
      routine: { key: "press_pre_match", kind: "press_conference", cadence: { every: "pre_match" }, slot: "afternoon", on: true, auto: true, topic: "face_press", attendance: "always", auto_trim: false, window_boost: false },
      title: "Pre-match press conference (-1MD)",
      place: "press_room",
      meeting: true,
      blurb: "The day before each fixture; moves to the away ground automatically for overnight trips. Also sets your post-match press attendance policy.",
      topics: [["face_press", "Face the press", "Preview the fixture and team news"]],
      chair: "Assistant manager",
      next: ["Sat 14 Mar, 14:00", "Tue 17 Mar, 14:00 (Away stadium)"],
      summary: "The day before each match (-1MD), afternoon. You attend every presser.",
      allowed_cadences: ["pre_match"],
      supports_attendance: true,
      supports_auto_trim: false,
      supports_window_boost: false,
    },
    {
      category: "press",
      routine: { key: "press_tunnel", kind: "media_spot", cadence: { every: "match_day" }, slot: "afternoon", on: true, auto: true, topic: null, attendance: "big_games", auto_trim: false, window_boost: false },
      title: "Matchday tunnel interview",
      place: "stadium",
      meeting: false,
      blurb: "Quick 1–2 question pitchside broadcast hit before kick-off on TV, derby, and knockout fixtures.",
      topics: [],
      chair: "Assistant manager",
      next: ["Sun 15 Mar, 14:45 (vs Merseyside Reds)"],
      summary: "On match days. You take big games & TV clashes; assistant takes routine ties.",
      allowed_cadences: ["match_day"],
      supports_attendance: true,
      supports_auto_trim: false,
      supports_window_boost: false,
    },
    {
      category: "staff",
      routine: { key: "staff_weekly", kind: "club_meeting", cadence: { every: "weekly", weekday: 0 }, slot: "morning", on: true, auto: true, topic: "training_review", attendance: "always", auto_trim: true, window_boost: false },
      title: "Weekly staff meeting",
      place: "office",
      meeting: true,
      blurb: "Monday check-in with coaches, analysts, and medical leads on workload, injuries, and weekly objectives.",
      topics: [
        ["training_review", "Training & workload", "Review training plans and fatigue"],
        ["medical", "Medical room update", "Check knocks, rehabs and jadedness"],
        ["recruitment", "Scouting check-in", "Touch base on targets"],
      ],
      chair: "Assistant manager",
      next: ["Mon 16 Mar, 10:00", "Mon 23 Mar, 10:00"],
      summary: "Every Monday morning. Auto-trimmed in 2+ match weeks.",
      allowed_cadences: ["weekly", "fortnightly"],
      supports_attendance: false,
      supports_auto_trim: true,
      supports_window_boost: false,
      trimmed_note: congested ? "Auto-trimmed this week (2+ fixtures)" : null,
    },
    {
      category: "staff",
      routine: { key: "staff_pre_match", kind: "club_meeting", cadence: { every: "pre_match" }, slot: "morning", on: true, auto: true, topic: "match_prep_brief", attendance: "always", auto_trim: false, window_boost: false },
      title: "Pre-match staff briefing (-1MD)",
      place: "office",
      meeting: true,
      blurb: "Selection, late fitness checks, jadedness flags, and set-piece routines the morning before matchday.",
      topics: [
        ["match_prep_brief", "Pre-match briefing", "Final XI, fitness & set-piece check"],
        ["medical", "Fitness check", "Late injury & condition calls"],
      ],
      chair: "Assistant manager",
      next: ["Sat 14 Mar, 09:30", "Tue 17 Mar, 09:30"],
      summary: "Morning of -1MD before every fixture.",
      allowed_cadences: ["pre_match"],
      supports_attendance: false,
      supports_auto_trim: false,
      supports_window_boost: false,
    },
    {
      category: "staff",
      routine: { key: "staff_post_match", kind: "club_meeting", cadence: { every: "post_match" }, slot: "morning", on: true, auto: true, topic: "match_debrief", attendance: "always", auto_trim: false, window_boost: false },
      title: "Post-match staff debrief (+1MD)",
      place: "office",
      meeting: true,
      blurb: "Morning-after medical knocks, starter recovery plans, and non-starter sharpness top-up groups.",
      topics: [
        ["match_debrief", "Post-match debrief", "Recovery & non-starter top-up split"],
        ["medical", "Injury assessment", "Assess knocks from yesterday"],
      ],
      chair: "Assistant manager",
      next: ["Mon 16 Mar, 09:30", "Thu 19 Mar, 09:30"],
      summary: "Morning of +1MD after every fixture.",
      allowed_cadences: ["post_match"],
      supports_attendance: false,
      supports_auto_trim: false,
      supports_window_boost: false,
    },
    {
      category: "staff",
      routine: { key: "staff_recruitment", kind: "club_meeting", cadence: { every: "twice_monthly" }, slot: "afternoon", on: true, auto: true, topic: "recruitment", attendance: "always", auto_trim: true, window_boost: true },
      title: "Recruitment & scouting meeting",
      place: "office",
      meeting: true,
      blurb: "Shortlists, scout reports, and contract expiries. Set monthly or twice a month; auto-boosts to weekly while a transfer window is open.",
      topics: [["recruitment", "Recruitment review", "Targets, bids & contract renewals"]],
      chair: "Director of Football",
      next: windowOpen ? ["Tue 17 Mar, 14:00 (Window boost)", "Tue 24 Mar, 14:00"] : ["Wed 01 Apr, 14:00", "Wed 15 Apr, 14:00"],
      summary: windowOpen ? "Twice a month (boosted to weekly while transfer window is open)." : "Twice a month, afternoon.",
      allowed_cadences: ["monthly", "twice_monthly", "weekly"],
      supports_attendance: false,
      supports_auto_trim: true,
      supports_window_boost: true,
      window_boost_active: windowOpen,
    },
    {
      category: "staff",
      routine: { key: "staff_academy", kind: "club_meeting", cadence: { every: "monthly" }, slot: "afternoon", on: true, auto: true, topic: "youth_pathway", attendance: "always", auto_trim: true, window_boost: false },
      title: "Academy & youth pathway review",
      place: "academy",
      meeting: true,
      blurb: "Monthly review with the Head of Youth Development on U21/U18 standouts, call-ups, and loan plans.",
      topics: [["youth_pathway", "Youth pathway", "Promotions, loans & academy standouts"]],
      chair: "Head of Youth Development",
      next: ["Wed 01 Apr, 14:00"],
      summary: "Monthly, afternoon at the Youth Academy.",
      allowed_cadences: ["monthly", "twice_monthly"],
      supports_attendance: false,
      supports_auto_trim: true,
      supports_window_boost: false,
    },
    {
      category: "squad",
      routine: { key: "squad_weekly", kind: "team_meeting", cadence: { every: "weekly_if_quiet", weekday: 3 }, slot: "morning", on: true, auto: true, topic: "rally", attendance: "always", auto_trim: true, window_boost: false },
      title: "Weekly squad check-in",
      place: "training_ground",
      meeting: true,
      blurb: "Fallback dressing-room check-in that only books if no squad meeting has happened in the last 7 days (e.g., international breaks).",
      topics: [
        ["rally", "Rally the squad", "Keep spirits and focus sharp"],
        ["praise_effort", "Praise training effort", "Reward high standards"],
        ["demand_more", "Demand higher standards", "Push intensity up"],
        ["clear_the_air", "Clear the air", "Address squad concerns"],
      ],
      chair: "Assistant manager",
      next: ["Skipped this week (game plan & review already scheduled)"],
      summary: "Thursday morning only if no squad meeting occurred in 7 days. Auto-trimmed in busy weeks.",
      allowed_cadences: ["weekly_if_quiet", "weekly"],
      supports_attendance: false,
      supports_auto_trim: true,
      supports_window_boost: false,
    },
    {
      category: "squad",
      routine: { key: "squad_game_plan", kind: "team_meeting", cadence: { every: "match_prep" }, slot: "afternoon", on: true, auto: true, topic: "game_plan", attendance: "always", auto_trim: false, window_boost: false },
      title: "Opponent scouting & game plan (-2/-1MD)",
      place: "training_ground",
      meeting: true,
      blurb: "Walks the squad through the opponent's threats, pressing triggers, and tactical plan two days before matchday (slides to -1MD if tight).",
      topics: [["game_plan", "Opponent game plan", "Tactical walkthrough & set-piece duties"]],
      chair: "Assistant manager",
      next: ["Fri 13 Mar, 14:00", "Tue 17 Mar, 14:00 (-1MD)"],
      summary: "Two days before each match (-2MD), sliding to -1MD in tight turnarounds.",
      allowed_cadences: ["match_prep", "pre_match"],
      supports_attendance: false,
      supports_auto_trim: false,
      supports_window_boost: false,
    },
    {
      category: "squad",
      routine: { key: "squad_post_review", kind: "team_meeting", cadence: { every: "post_match_review" }, slot: "afternoon", on: true, auto: true, topic: "match_review", attendance: "always", auto_trim: true, window_boost: false },
      title: "Post-match video review (+1MD)",
      place: "training_ground",
      meeting: true,
      blurb: "Clip review the day after a match; automatically merges into the next game-plan meeting during congested 2-match weeks.",
      topics: [["match_review", "Post-match review", "Analyse clips and lock in lessons"]],
      chair: "Assistant manager",
      next: ["Mon 16 Mar, 14:00"],
      summary: "Afternoon of +1MD. Auto-merges into prep during congested weeks.",
      allowed_cadences: ["post_match_review"],
      supports_attendance: false,
      supports_auto_trim: true,
      supports_window_boost: false,
      trimmed_note: congested ? "Merged into next opponent prep (congested week)" : null,
    },
    {
      category: "squad",
      routine: { key: "squad_leadership", kind: "team_meeting", cadence: { every: "fortnightly", weekday: 2 }, slot: "afternoon", on: true, auto: false, topic: "leadership_check", attendance: "always", auto_trim: true, window_boost: false },
      title: "Leadership group check-in",
      place: "office",
      meeting: true,
      blurb: "Low-risk pulse check with the club captain and senior dressing-room leaders on squad mood and emerging issues.",
      topics: [["leadership_check", "Leadership pulse check", "Private huddle with senior leaders"]],
      chair: "Club captain",
      next: ["Wed 18 Mar, 15:00", "Wed 01 Apr, 15:00"],
      summary: "Every second Wednesday afternoon. Auto-trimmed in congested weeks.",
      allowed_cadences: ["fortnightly", "monthly", "weekly"],
      supports_attendance: false,
      supports_auto_trim: true,
      supports_window_boost: false,
    },
    {
      category: "board",
      routine: { key: "board_monthly", kind: "board_meeting", cadence: { every: "monthly" }, slot: "afternoon", on: true, auto: false, topic: "progress", attendance: "always", auto_trim: false, window_boost: false },
      title: "Monthly board meeting",
      place: "boardroom",
      meeting: true,
      blurb: "Monthly review with the chairman and directors on table progress, finances, facilities, and transfer window strategy.",
      topics: [
        ["progress", "Progress & table review", "Assess form against board targets"],
        ["window_strategy", "Transfer window strategy", "Align budgets & priority positions"],
        ["ask_funds", "Budget & wage review", "Discuss extra backing"],
        ["facilities", "Facilities & training ground", "Long-term infrastructure upgrades"],
      ],
      chair: "Board",
      next: ["Wed 01 Apr, 14:00"],
      summary: "First free weekday of each month, afternoon.",
      allowed_cadences: ["monthly"],
      supports_attendance: false,
      supports_auto_trim: false,
      supports_window_boost: false,
    },
    {
      category: "training",
      routine: { key: "training_daily", kind: "training", cadence: { every: "weekly", weekday: 1 }, slot: "morning", on: true, auto: false, topic: null, attendance: "always", auto_trim: true, window_boost: false },
      title: "Morning training ground presence",
      place: "training_ground",
      meeting: false,
      blurb: "Lead training pitch-side during the morning block (09:00–12:00); lifts sharpness and lets you catch players face-to-face.",
      topics: [],
      chair: null,
      next: ["Tue 17 Mar, 09:00", "Tue 24 Mar, 09:00"],
      summary: "Every Tuesday morning at the Training Ground.",
      allowed_cadences: ["weekly", "fortnightly"],
      supports_attendance: false,
      supports_auto_trim: true,
      supports_window_boost: false,
    },
  ];
  return cards;
}

export function applyPresetToCards(cards: RoutineCard[], preset: Preset, windowOpen = true): RoutineCard[] {
  return cards.map((card) => {
    const r = { ...card.routine };
    const key = r.key ?? r.kind;
    if (preset === "off") {
      r.on = false;
    } else if (preset === "recommended") {
      r.on = true;
      r.auto = key !== "board_monthly" && key !== "press_milestones" && key !== "squad_leadership" && key !== "training_daily";
      r.attendance = key === "press_tunnel" ? "big_games" : "always";
      r.auto_trim = card.supports_auto_trim ?? false;
      r.window_boost = card.supports_window_boost ?? false;
    } else if (preset === "hands_on") {
      r.on = true;
      r.auto = false;
      r.attendance = "always";
      r.auto_trim = false;
      r.window_boost = card.supports_window_boost ?? false;
    } else if (preset === "light") {
      const essential = ["press_milestones", "press_pre_match", "staff_pre_match", "staff_recruitment", "squad_game_plan", "board_monthly"];
      r.on = essential.includes(key);
      r.auto = true;
      r.attendance = key === "press_pre_match" ? "big_games" : "delegate";
      r.auto_trim = card.supports_auto_trim ?? false;
      r.window_boost = card.supports_window_boost ?? false;
    }
    return rebuildCardSummary({ ...card, routine: r }, windowOpen);
  });
}

export function rebuildCardSummary(card: RoutineCard, windowOpen = true): RoutineCard {
  const r = card.routine;
  const base = cadenceSummaryText(r.cadence, r.auto_trim, r.window_boost, windowOpen);
  let att = "";
  if (card.supports_attendance && r.attendance) {
    if (r.attendance === "always") att = " · You attend all";
    else if (r.attendance === "big_games") att = " · You take big games; assistant handles routine";
    else att = " · Delegated to assistant";
  }
  return {
    ...card,
    window_boost_active: Boolean(r.window_boost && windowOpen),
    summary: r.on ? `${base}${att}.` : "Off — future sessions removed from your diary.",
  };
}

export function patchRoutineCard(cards: RoutineCard[], updated: Routine, windowOpen = true): RoutineCard[] {
  return cards.map((c) => {
    const matches = updated.key ? c.routine.key === updated.key : c.routine.kind === updated.kind;
    if (!matches) return c;
    return rebuildCardSummary({ ...c, routine: { ...c.routine, ...updated } }, windowOpen);
  });
}

export const DEFAULT_DAY_START_MINUTE = 9 * 60;

/** Half-hour custom day-start options (08:00–12:00). */
export const DAY_START_TIME_OPTIONS: number[] = [
  8 * 60,
  8 * 60 + 30,
  9 * 60,
  9 * 60 + 30,
  10 * 60,
  10 * 60 + 30,
  11 * 60,
  11 * 60 + 30,
  12 * 60,
];

/** Active day-start preference from an AgendaView, defaulting to FirstEvent. */
export function effectiveDayStart(
  view: Pick<AgendaView, "day_start" | "start_place" | "start_default">,
): DayStart {
  if (view.day_start) return view.day_start;
  if (view.start_place) {
    return { mode: "custom", minute: DEFAULT_DAY_START_MINUTE, place: view.start_place };
  }
  return { mode: "first_event" };
}

/**
 * Pure client-side preview of tomorrow's start point (mirrors Rust `resolve_day_start`
 * when `view.next_day_start` is absent, e.g. in browser previews).
 */
export function resolvePreviewDayStart(
  dayStart: DayStart,
  defaultPlace: Place,
  nextDay?: { matchday?: boolean; match_label?: string | null; rest_day?: boolean },
  dailyBlocks?: DailyBlocks,
): DayStartPreview {
  const morningBase = Math.min(11 * 60, Math.max(8 * 60, dailyBlocks?.morning_start ?? DEFAULT_DAY_START_MINUTE));
  if (dayStart.mode === "custom") {
    const minute = Math.min(12 * 60, Math.max(8 * 60, dayStart.minute));
    return {
      minute,
      clock: clockOf(minute),
      place: dayStart.place,
      reason: "Custom day start",
    };
  }
  const isHomeMatchday = Boolean(nextDay?.matchday && !nextDay?.match_label?.trim().startsWith("@"));
  if (isHomeMatchday) {
    return {
      minute: DEFAULT_DAY_START_MINUTE,
      clock: clockOf(DEFAULT_DAY_START_MINUTE),
      place: "stadium",
      reason: "Matchday at the stadium",
    };
  }
  return {
    minute: morningBase,
    clock: clockOf(morningBase),
    place: defaultPlace,
    reason: nextDay?.rest_day
      ? "Morning at the training ground"
      : defaultPlace === "training_ground"
        ? "First training session"
        : "Morning at the club office",
  };
}

/** Compact one-line summary for the Diary & Schedule toolbar & Routine strip. */
export function formatDayStartSummary(dayStart: DayStart, preview: DayStartPreview): string {
  if (dayStart.mode === "custom") {
    return `Custom (${clockOf(dayStart.minute)} · ${PLACE_TITLE[dayStart.place]})`;
  }
  return `First event (${preview.clock} · ${PLACE_TITLE[preview.place]})`;
}

