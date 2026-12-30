import type { AgendaView, EntryView, Kind, Place, PlaceInfo, Slot, TodayMatchInfo } from "./types";
import { clockOf } from "./types";
import type { Opening } from "../comms/types";
import type { TalkKind } from "../types";

/** Mirrors `crates/fsw-core/src/career/agenda.rs::matchday_presence` & `DAY_END`. */
export const MATCHDAY_GRACE_MINUTES = 5;
export const MATCHDAY_ABSENT_MINUTES = 85;
export const EVENT_GRACE_MINUTES = 5;
export const DAY_END_MINUTE = 23 * 60;

/** Mirrors `crates/fsw-core/src/career/agenda.rs::CHAT_HALF` / `MEETING_HALF`. */
export const CHAT_HALF_MINUTES = 15;
export const MEETING_HALF_MINUTES = 30;
export const MEDIATION_OPEN_MINUTES = 15;
export const MEDIATION_TOTAL_MINUTES = 45;
export const SUMMON_MINUTES = 10;

export const SLOT_START_MINUTE: Record<Slot, number> = {
  morning: 10 * 60,
  afternoon: 14 * 60,
  evening: 19 * 60,
};

/** Mirrors `crates/fsw-core/src/career/agenda.rs::Kind::minutes`. */
export const KIND_DURATION_MINUTES: Record<Kind, number> = {
  training: 60,
  academy: 90,
  office: 180,
  day_off: 0,
  trip: 120,
  travel: 0,
  club_event: 90,
  media_spot: 60,
  appointment: 90,
  press_conference: 45,
  club_meeting: 60,
  board_meeting: 60,
  team_meeting: 60,
};

export function isMeetingKind(kind: Kind): boolean {
  return kind === "club_meeting" || kind === "board_meeting" || kind === "team_meeting" || kind === "press_conference";
}

export function entryStartMinute(entry: Pick<EntryView, "minute" | "slot">): number {
  return entry.minute !== null && entry.minute !== undefined ? entry.minute : SLOT_START_MINUTE[entry.slot];
}

export function entryEndMinute(entry: Pick<EntryView, "minute" | "slot" | "kind">): number {
  if (entry.kind === "day_off") return DAY_END_MINUTE;
  const dur = Math.max(30, KIND_DURATION_MINUTES[entry.kind] ?? 60);
  return entryStartMinute(entry) + dur;
}

export function parseClockMinutes(clock: string | null | undefined): number | null {
  if (!clock) return null;
  const m = /^(\d{1,2}):(\d{2})$/.exec(clock.trim());
  if (!m) return null;
  const hh = Number(m[1]);
  const mm = Number(m[2]);
  if (!Number.isFinite(hh) || !Number.isFinite(mm)) return null;
  return hh * 60 + mm;
}

export type MatchPillSeverity = "normal" | "prematch" | "late" | "absent";

export interface MatchPillState {
  severity: MatchPillSeverity;
  /** Short badge kicker: NEXT | PRE-MATCH | DUE NOW | SOON | LATE | KICKED OFF | OVERDUE | MISSED. */
  kicker: string;
  /** Primary bold text on the pill. */
  label: string;
  /** Secondary time text on the pill (always shows actual kick-off or start clock). */
  timeLabel: string;
  /** Detailed hover tooltip explaining timing and lateness. */
  tooltip: string;
  /** True when clicking the pill should jump straight to the match/event via Continue. */
  actionDirectToMatch: boolean;
  /** Minutes late if leaving right now (0 if on time). */
  lateMinutes: number;
  /** Status summary line suitable for popovers / schedule headers. */
  summary: string;
  /** What this pill represents ("match" or "event"). */
  targetKind?: "match" | "event";
  /** Primary button label in the LocationBar alert banner. */
  actionLabel?: string;
}

export type ScheduleConflictKind =
  | "match_absent"
  | "match_late"
  | "mandatory_meeting_missed"
  | "mandatory_meeting_late"
  | "event_missed"
  | "event_late"
  | "scout_match"
  | "delegated_meeting"
  | "day_end";

interface InternalConflict {
  kind: ScheduleConflictKind;
  severity: "late" | "absent";
  priority: number;
  lateMinutes: number;
  projectedClock: string;
  projectedArriveClock: string;
  targetClock: string;
  targetName: string;
  title: string;
  body: string;
  summary: string;
  goNowLabel: string;
  isMatch: boolean;
}

export interface ScheduleRisk {
  severity: "late" | "absent";
  conflictKind: ScheduleConflictKind;
  lateMinutes: number;
  projectedClock: string;
  projectedArriveClock: string;
  /** Match kick-off or commitment start time. */
  kickoff: string;
  /** Match opponent or commitment title. */
  opponent: string;
  title: string;
  body: string;
  confirmLabel: string;
  /** Primary CTA label, e.g. "Go to match now" or "Go to Board meeting". */
  goNowLabel: string;
  /** True when the headline conflict is today's match. */
  isMatch: boolean;
  /** Additional commitments also impacted by the same action. */
  secondaryConflicts: string[];
}

/** Backward-compatible alias for existing callers. */
export type MatchdayRisk = ScheduleRisk;

export type ScheduleCheckView = Pick<AgendaView, "now"> &
  Partial<Pick<AgendaView, "active" | "town" | "home_town" | "match_today" | "today" | "places" | "scout_match_here" | "scouted_today">>;

export interface ActivityRiskOptions {
  confirmLabel?: string;
  travelToStadiumAfter?: number;
  /** Ignore this diary entry id (e.g. when opening that very meeting). */
  excludeEntryId?: number;
  /** Destination place if the activity moves the manager there. */
  destPlace?: Place;
  /** Destination town if the activity moves the manager out of town. */
  destTown?: string;
  /** Minimum return travel minutes if leaving town (e.g. visiting another club). */
  returnTravelMinutes?: number;
}

/**
 * Mirrors `agenda::wait` target calculation, stopping early at scheduled events,
 * matchday arrival (`ko - 60`), and actual kick-off (`ko`).
 */
export function computeWaitTarget(
  nowMinute: number,
  minutes: number | null,
  match: TodayMatchInfo | null | undefined,
  nextEventMinute?: number | null,
): number {
  if (minutes === null) {
    if (nextEventMinute !== null && nextEventMinute !== undefined && nextEventMinute > nowMinute) {
      return Math.min(nextEventMinute, DAY_END_MINUTE);
    }
    if (match) {
      if (match.arrival_minute > nowMinute) return Math.min(match.arrival_minute, DAY_END_MINUTE);
      if (match.kickoff_minute > nowMinute) return Math.min(match.kickoff_minute, DAY_END_MINUTE);
    }
    return nowMinute;
  }

  const clamped = Math.max(5, Math.min(240, minutes));
  let dst = Math.min(nowMinute + clamped, DAY_END_MINUTE);
  if (nextEventMinute !== null && nextEventMinute !== undefined && nextEventMinute > nowMinute && nextEventMinute < dst) {
    dst = nextEventMinute;
  }
  if (match) {
    if (match.arrival_minute > nowMinute && match.arrival_minute < dst) {
      dst = match.arrival_minute;
    }
    if (match.kickoff_minute > nowMinute && match.kickoff_minute < dst) {
      dst = match.kickoff_minute;
    }
  }
  return dst;
}

function estimateTravelToPlace(
  view: ScheduleCheckView,
  targetPlace: Place,
  opts?: Pick<ActivityRiskOptions, "destPlace" | "destTown" | "returnTravelMinutes">,
): number {
  if (opts?.destPlace) {
    // Moving directly to this place (in the home/target town).
    const sameTown = !opts.destTown || !view.home_town || opts.destTown === view.home_town;
    if (opts.destPlace === targetPlace && sameTown) return 0;
    if (!sameTown && opts.returnTravelMinutes !== undefined) return opts.returnTravelMinutes;
    return 10;
  }
  if (view.now.place === targetPlace && !view.now.away) return 0;
  const info = view.places?.find((p) => p.place === targetPlace);
  if (info) return info.minutes;
  return view.now.place === targetPlace ? 0 : 10;
}

function collectMatchConflict(
  view: ScheduleCheckView,
  actionLabel: string,
  projectedClockMin: number,
  opts?: ActivityRiskOptions,
): InternalConflict | null {
  const match = view.match_today;
  if (!match || !match.manages) return null;

  // Never block moving directly to today's match stadium.
  const destTown = opts?.destTown ?? view.town;
  if (opts?.destPlace === "stadium" && destTown === match.venue_town) return null;
  if (opts?.travelToStadiumAfter === 0 && opts?.destPlace) return null;

  const afterTravel =
    opts?.travelToStadiumAfter ??
    (opts?.returnTravelMinutes !== undefined
      ? Math.max(opts.returnTravelMinutes, match.travel_to_stadium)
      : match.at_stadium
        ? 0
        : match.travel_to_stadium);

  const projectedArriveMin = projectedClockMin + afterTravel;
  const ko = match.kickoff_minute;
  if (projectedArriveMin <= ko + MATCHDAY_GRACE_MINUTES) return null;

  const lateMinutes = Math.max(1, projectedArriveMin - ko);
  const severity: "late" | "absent" = projectedArriveMin >= ko + MATCHDAY_ABSENT_MINUTES ? "absent" : "late";
  const projectedClock = clockOf(Math.min(projectedClockMin, 24 * 60 - 1));
  const projectedArriveClock = clockOf(Math.min(projectedArriveMin, 24 * 60 - 1));

  if (severity === "absent") {
    return {
      kind: "match_absent",
      severity: "absent",
      priority: 100,
      lateMinutes,
      projectedClock,
      projectedArriveClock,
      targetClock: match.kickoff,
      targetName: match.opponent,
      title: "You will miss today's match",
      body: `Kick-off against ${match.opponent} is at ${match.kickoff}. ${actionLabel} puts you at ${projectedClock} (unable to reach the ground until ${projectedArriveClock}), so your assistant will have to run the entire match alone — costing board confidence and dressing-room trust.`,
      summary: `Miss match vs ${match.opponent} (KO ${match.kickoff})`,
      goNowLabel: "Go to match now",
      isMatch: true,
    };
  }

  return {
    kind: "match_late",
    severity: "late",
    priority: 90,
    lateMinutes,
    projectedClock,
    projectedArriveClock,
    targetClock: match.kickoff,
    targetName: match.opponent,
    title: "You will be late for kick-off",
    body: `Kick-off against ${match.opponent} is at ${match.kickoff}. ${actionLabel} puts you at ${projectedClock}, leaving you arriving about ${lateMinutes} min late (${projectedArriveClock}) with your assistant starting the match.`,
    summary: `Late for match vs ${match.opponent} (KO ${match.kickoff}, ~${lateMinutes}m late)`,
    goNowLabel: "Go to match now",
    isMatch: true,
  };
}

function collectDiaryConflicts(
  view: ScheduleCheckView,
  actionLabel: string,
  projectedClockMin: number,
  opts?: ActivityRiskOptions,
): InternalConflict[] {
  const entries = (view.today ?? []).filter(
    (e) => e.status === "planned" && !e.reached && e.kind !== "day_off" && e.id !== opts?.excludeEntryId,
  );
  if (entries.length === 0) return [];

  const conflicts: InternalConflict[] = [];
  const projectedClock = clockOf(Math.min(projectedClockMin, 24 * 60 - 1));
  let dayEndBlockedTitles: string[] = [];

  for (const entry of entries) {
    // If moving directly to this entry's venue (in home town), never block the move because of it.
    const sameTown = !opts?.destTown || !view.home_town || opts.destTown === view.home_town;
    if (opts?.destPlace && opts.destPlace === entry.place && sameTown) {
      continue;
    }

    const start = entryStartMinute(entry);
    const end = entryEndMinute(entry);
    const travel = estimateTravelToPlace(view, entry.place, opts);
    const arrive = projectedClockMin + travel;
    const startClock = clockOf(start);
    const arriveClock = clockOf(Math.min(arrive, 24 * 60 - 1));
    const meeting = isMeetingKind(entry.kind);

    if (projectedClockMin >= DAY_END_MINUTE && start < DAY_END_MINUTE) {
      dayEndBlockedTitles.push(`${entry.title} (${startClock})`);
    }

    if (arrive <= start + EVENT_GRACE_MINUTES && projectedClockMin < DAY_END_MINUTE) {
      continue;
    }

    const lateMinutes = Math.max(1, arrive - start);
    const missed = arrive > end || projectedClockMin >= DAY_END_MINUTE;

    if (meeting && entry.auto) {
      conflicts.push({
        kind: "delegated_meeting",
        severity: "late",
        priority: 40,
        lateMinutes,
        projectedClock,
        projectedArriveClock: arriveClock,
        targetClock: startClock,
        targetName: entry.title,
        title: `You will miss ${entry.title}`,
        body: `${entry.title} is scheduled for ${startClock}. ${actionLabel} puts you at ${projectedClock} (reaching it at ${arriveClock}), so your assistant or chair will hold it without you.`,
        summary: `${entry.title} (${startClock}) will be handled without you`,
        goNowLabel: `Go to ${entry.title}`,
        isMatch: false,
      });
      continue;
    }

    if (meeting) {
      if (missed) {
        conflicts.push({
          kind: "mandatory_meeting_missed",
          severity: "absent",
          priority: 80,
          lateMinutes,
          projectedClock,
          projectedArriveClock: arriveClock,
          targetClock: startClock,
          targetName: entry.title,
          title: `You will miss ${entry.title}`,
          body: `${entry.title} is scheduled for ${startClock}. ${actionLabel} puts you at ${projectedClock} (cannot reach it until ${arriveClock}), so you will miss it — costing trust and morale with the attendees.`,
          summary: `Miss ${entry.title} (${startClock})`,
          goNowLabel: `Go to ${entry.title}`,
          isMatch: false,
        });
      } else {
        conflicts.push({
          kind: "mandatory_meeting_late",
          severity: "late",
          priority: 70,
          lateMinutes,
          projectedClock,
          projectedArriveClock: arriveClock,
          targetClock: startClock,
          targetName: entry.title,
          title: `You will be late for ${entry.title}`,
          body: `${entry.title} starts at ${startClock}. ${actionLabel} puts you at ${projectedClock} (reaching it around ${arriveClock}, ~${lateMinutes} min late) — the room will be kept waiting.`,
          summary: `Late for ${entry.title} (${startClock}, ~${lateMinutes}m late)`,
          goNowLabel: `Go to ${entry.title}`,
          isMatch: false,
        });
      }
      continue;
    }

    // Non-meeting diary events (press/media spot, club event, training, academy, trip, travel).
    if (missed) {
      conflicts.push({
        kind: "event_missed",
        severity: "absent",
        priority: 60,
        lateMinutes,
        projectedClock,
        projectedArriveClock: arriveClock,
        targetClock: startClock,
        targetName: entry.title,
        title: `You will miss ${entry.title}`,
        body: `${entry.title} is scheduled for ${startClock}. ${actionLabel} puts you at ${projectedClock} (unable to attend until ${arriveClock}), so it will pass without you.`,
        summary: `Miss ${entry.title} (${startClock})`,
        goNowLabel: `Go to ${entry.title}`,
        isMatch: false,
      });
    } else {
      conflicts.push({
        kind: "event_late",
        severity: "late",
        priority: 50,
        lateMinutes,
        projectedClock,
        projectedArriveClock: arriveClock,
        targetClock: startClock,
        targetName: entry.title,
        title: `Clash with ${entry.title}`,
        body: `${entry.title} starts at ${startClock}. ${actionLabel} puts you at ${projectedClock} (reaching it around ${arriveClock}, ~${lateMinutes} min late).`,
        summary: `Late for ${entry.title} (${startClock}, ~${lateMinutes}m late)`,
        goNowLabel: `Go to ${entry.title}`,
        isMatch: false,
      });
    }
  }

  // If no individual conflict was recorded (e.g. an evening item after 23:00), still flag DAY_END cutoff.
  if (conflicts.length === 0 && dayEndBlockedTitles.length > 0) {
    conflicts.push({
      kind: "day_end",
      severity: "absent",
      priority: 30,
      lateMinutes: Math.max(1, projectedClockMin - DAY_END_MINUTE),
      projectedClock,
      projectedArriveClock: projectedClock,
      targetClock: clockOf(DAY_END_MINUTE),
      targetName: "End of day",
      title: "This will end your day",
      body: `${actionLabel} pushes the clock to ${projectedClock} (23:00 cutoff), locking out remaining scheduled items today: ${dayEndBlockedTitles.join(", ")}.`,
      summary: `Ends the day at 23:00 with planned items remaining`,
      goNowLabel: "Go to next event",
      isMatch: false,
    });
  }

  return conflicts;
}

function collectScoutMatchConflict(
  view: ScheduleCheckView,
  actionLabel: string,
  projectedClockMin: number,
  opts?: ActivityRiskOptions,
): InternalConflict | null {
  const scout = view.scout_match_here;
  if (!scout || view.scouted_today) return null;
  // Moving straight to the stadium here shouldn't be blocked by the scout match.
  if (opts?.destPlace === "stadium" && (!opts.destTown || opts.destTown === view.town)) return null;

  const ko = parseClockMinutes(scout.kickoff);
  if (ko === null) return null;
  if (projectedClockMin <= ko + EVENT_GRACE_MINUTES) return null;

  const lateMinutes = Math.max(1, projectedClockMin - ko);
  const projectedClock = clockOf(Math.min(projectedClockMin, 24 * 60 - 1));
  return {
    kind: "scout_match",
    severity: "late",
    priority: 45,
    lateMinutes,
    projectedClock,
    projectedArriveClock: projectedClock,
    targetClock: scout.kickoff,
    targetName: `${scout.home_name} vs ${scout.away_name}`,
    title: "You will miss the live scouting match",
    body: `${scout.home_name} vs ${scout.away_name} kicks off here at ${scout.kickoff}. ${actionLabel} puts you at ${projectedClock} (${lateMinutes} min past kick-off).`,
    summary: `Miss live scouting match ${scout.home_name} vs ${scout.away_name} (${scout.kickoff})`,
    goNowLabel: "Go to stadium now",
    isMatch: false,
  };
}

function finalizeConflicts(conflicts: InternalConflict[], confirmLabel: string): ScheduleRisk | null {
  if (conflicts.length === 0) return null;
  conflicts.sort((a, b) => b.priority - a.priority || b.lateMinutes - a.lateMinutes);
  const top = conflicts[0];
  const secondaryConflicts = conflicts.slice(1, 4).map((c) => c.summary);
  return {
    severity: top.severity,
    conflictKind: top.kind,
    lateMinutes: top.lateMinutes,
    projectedClock: top.projectedClock,
    projectedArriveClock: top.projectedArriveClock,
    kickoff: top.targetClock,
    opponent: top.targetName,
    title: top.title,
    body: top.body,
    confirmLabel,
    goNowLabel: top.goNowLabel,
    isMatch: top.isMatch,
    secondaryConflicts,
  };
}

function evaluateProjectedClock(
  view: ScheduleCheckView,
  actionLabel: string,
  projectedClockMin: number,
  confirmLabel: string,
  opts?: ActivityRiskOptions,
): ScheduleRisk | null {
  if (view.active === false) return null;
  const conflicts: InternalConflict[] = [];
  const matchConflict = collectMatchConflict(view, actionLabel, projectedClockMin, opts);
  if (matchConflict) conflicts.push(matchConflict);
  conflicts.push(...collectDiaryConflicts(view, actionLabel, projectedClockMin, opts));
  const scoutConflict = collectScoutMatchConflict(view, actionLabel, projectedClockMin, opts);
  if (scoutConflict) conflicts.push(scoutConflict);
  return finalizeConflicts(conflicts, confirmLabel);
}

/**
 * Computes the live top-bar pill state for today's unplayed match.
 * Returns `null` if there is no unplayed match today (or if another earlier
 * diary event is still ahead and we haven't entered the match window yet).
 */
export function getMatchPillState(
  nowMinute: number,
  match: TodayMatchInfo | null | undefined,
  comingUpIsMatch: boolean,
): MatchPillState | null {
  if (!match) return null;

  const arriveNow = nowMinute + (match.at_stadium ? 0 : match.travel_to_stadium);
  const ko = match.kickoff_minute;
  const inMatchWindow = nowMinute >= match.arrival_minute || arriveNow > ko + MATCHDAY_GRACE_MINUTES;

  if (!comingUpIsMatch && !inMatchWindow) return null;

  if (arriveNow >= ko + MATCHDAY_ABSENT_MINUTES) {
    const lateMinutes = Math.max(1, arriveNow - ko);
    return {
      severity: "absent",
      kicker: "MISSED",
      label: `vs ${match.opponent}`,
      timeLabel: `KO ${match.kickoff}`,
      tooltip: `Kick-off against ${match.opponent} was at ${match.kickoff} — it is too late to reach the ground in time and your assistant is in sole charge. Click to resolve the match.`,
      actionDirectToMatch: true,
      lateMinutes,
      summary: `Match vs ${match.opponent} (KO ${match.kickoff}) missed — assistant in charge.`,
      targetKind: "match",
      actionLabel: "Go to match",
    };
  }

  if (arriveNow > ko + MATCHDAY_GRACE_MINUTES) {
    const lateMinutes = Math.max(1, arriveNow - ko);
    const kickedOff = nowMinute >= ko;
    return {
      severity: "late",
      kicker: kickedOff ? "KICKED OFF" : "LATE",
      label: `${lateMinutes}m late`,
      timeLabel: `KO ${match.kickoff}`,
      tooltip: kickedOff
        ? `Kick-off against ${match.opponent} was at ${match.kickoff} — you will reach the dugout about ${lateMinutes} min late while your assistant starts the match. Click to join now.`
        : `Kick-off against ${match.opponent} is at ${match.kickoff}, and from here you will arrive about ${lateMinutes} min late. Click to head to the match now.`,
      actionDirectToMatch: true,
      lateMinutes,
      summary: kickedOff
        ? `Kick-off vs ${match.opponent} was at ${match.kickoff} (${lateMinutes}m late).`
        : `Kick-off vs ${match.opponent} is at ${match.kickoff} — you will arrive ~${lateMinutes}m late.`,
      targetKind: "match",
      actionLabel: "Go to match",
    };
  }

  if (nowMinute >= match.arrival_minute) {
    const minsToKo = Math.max(0, ko - nowMinute);
    return {
      severity: "prematch",
      kicker: "PRE-MATCH",
      label: "Match",
      timeLabel: `KO ${match.kickoff}`,
      tooltip:
        minsToKo > 0
          ? `Pre-match window open for ${match.opponent} — kick-off in ${minsToKo} min at ${match.kickoff}. Click to go to the match.`
          : `Kick-off against ${match.opponent} is right now (${match.kickoff}). Click to go to the match.`,
      actionDirectToMatch: true,
      lateMinutes: 0,
      summary:
        minsToKo > 0
          ? `Pre-match vs ${match.opponent} — kick-off at ${match.kickoff} (in ${minsToKo} min).`
          : `Kick-off vs ${match.opponent} is now (${match.kickoff}).`,
      targetKind: "match",
      actionLabel: "Go to match",
    };
  }

  return {
    severity: "normal",
    kicker: "NEXT",
    label: "Match",
    timeLabel: `KO ${match.kickoff}`,
    tooltip: `Match vs ${match.opponent}: kick-off at ${match.kickoff} (arrive by ${match.arrival}). Click to open Diary & Schedule, or click Continue to go automatically.`,
    actionDirectToMatch: false,
    lateMinutes: 0,
    summary: `Match vs ${match.opponent}: kick-off at ${match.kickoff} (arrive by ${match.arrival}).`,
    targetKind: "match",
    actionLabel: "Go to match",
  };
}

/**
 * Unified top-bar pill evaluator: escalates for today's match AND for any
 * imminent, due-now, late, or overdue planned meeting/event today.
 */
export function getEventPillState(
  view: Pick<AgendaView, "now" | "coming_up" | "match_today" | "today" | "places">,
): MatchPillState | null {
  const matchPill = getMatchPillState(view.now.minute, view.match_today, view.coming_up?.[1] === "Match");
  if (matchPill && matchPill.severity !== "normal") {
    return matchPill;
  }

  const dueToday = (view.today ?? [])
    .filter((e) => e.status === "planned" && !e.reached && e.kind !== "day_off")
    .sort((a, b) => entryStartMinute(a) - entryStartMinute(b));

  for (const entry of dueToday) {
    const start = entryStartMinute(entry);
    const end = entryEndMinute(entry);
    const startClock = clockOf(start);
    const travel = estimateTravelToPlace(view, entry.place);
    const arriveNow = view.now.minute + travel;

    if (arriveNow > end || view.now.day_over) {
      const lateMinutes = Math.max(1, arriveNow - start);
      return {
        severity: entry.auto ? "late" : "absent",
        kicker: entry.auto ? "DELEGATED" : "OVERDUE",
        label: entry.title,
        timeLabel: startClock,
        tooltip: entry.auto
          ? `${entry.title} (${startClock}) has passed — your assistant will handle it if you continue.`
          : `${entry.title} was scheduled for ${startClock} (${lateMinutes}m ago) and is overdue. Click to go now.`,
        actionDirectToMatch: true,
        lateMinutes,
        summary: entry.auto
          ? `${entry.title} (${startClock}) passed — will be handled without you.`
          : `${entry.title} (${startClock}) is overdue (${lateMinutes}m past start).`,
        targetKind: "event",
        actionLabel: "Go now",
      };
    }

    if (arriveNow > start + EVENT_GRACE_MINUTES) {
      const lateMinutes = Math.max(1, arriveNow - start);
      const started = view.now.minute >= start;
      return {
        severity: "late",
        kicker: started ? "OVERDUE" : "LATE",
        label: entry.title,
        timeLabel: startClock,
        tooltip: started
          ? `${entry.title} started at ${startClock} — you are about ${lateMinutes} min late. Click to attend now.`
          : `${entry.title} starts at ${startClock}, and from here you will arrive about ${lateMinutes} min late. Click to head there now.`,
        actionDirectToMatch: true,
        lateMinutes,
        summary: started
          ? `${entry.title} started at ${startClock} (${lateMinutes}m late).`
          : `${entry.title} at ${startClock} — from here you will arrive ~${lateMinutes}m late.`,
        targetKind: "event",
        actionLabel: "Go now",
      };
    }

    if (view.now.minute >= start - 15) {
      const minsLeft = Math.max(0, start - view.now.minute);
      return {
        severity: "prematch",
        kicker: minsLeft === 0 ? "DUE NOW" : "SOON",
        label: entry.title,
        timeLabel: startClock,
        tooltip:
          minsLeft > 0
            ? `${entry.title} starts in ${minsLeft} min at ${startClock}. Click to go now.`
            : `${entry.title} is starting now (${startClock}). Click to attend.`,
        actionDirectToMatch: true,
        lateMinutes: 0,
        summary: minsLeft > 0 ? `${entry.title} starts in ${minsLeft} min (${startClock}).` : `${entry.title} is starting now (${startClock}).`,
        targetKind: "event",
        actionLabel: "Go now",
      };
    }
  }

  return matchPill;
}

/**
 * Checks whether waiting (`15m`, `30m`, `1h`, or `Until …`) would cause the
 * manager to be late for or miss today's match or any scheduled commitment today.
 */
export function evaluateWaitRisk(
  view: ScheduleCheckView,
  minutes: number | null,
  nextEventMinute?: number | null,
): ScheduleRisk | null {
  const earliestPlanned = (view.today ?? [])
    .filter((e) => e.status === "planned" && !e.reached && e.kind !== "day_off")
    .map((e) => entryStartMinute(e))
    .filter((m) => m > view.now.minute)
    .sort((a, b) => a - b)[0];

  const effectiveNext = nextEventMinute !== undefined ? nextEventMinute : earliestPlanned ?? null;
  const target = computeWaitTarget(view.now.minute, minutes, view.match_today, effectiveNext);
  if (target <= view.now.minute) return null;

  const label = minutes === null ? `Waiting until ${clockOf(target)}` : `Waiting ${minutes} min`;
  return evaluateProjectedClock(view, label, target, "Wait anyway");
}

/**
 * Checks whether moving to `placeInfo` would make the manager late for or miss
 * today's match or any scheduled commitment today.
 */
export function evaluateMoveRisk(
  view: ScheduleCheckView,
  placeInfo: Pick<PlaceInfo, "place" | "title" | "minutes" | "here_town" | "minutes_to_match_stadium">,
): ScheduleRisk | null {
  const destTown = placeInfo.here_town ? view.town : view.home_town;
  const arriveAtDest = view.now.minute + placeInfo.minutes;
  return evaluateProjectedClock(view, `Heading to ${placeInfo.title}`, arriveAtDest, "Go anyway", {
    destPlace: placeInfo.place,
    destTown,
    travelToStadiumAfter: placeInfo.minutes_to_match_stadium ?? undefined,
  });
}

/**
 * Checks whether travelling to another club's ground today would make the
 * manager late for or miss their own match or any scheduled commitment today.
 */
export function evaluateVisitClubRisk(
  view: ScheduleCheckView,
  clubName: string,
  travelMinutes: number,
  destTown: string,
  destPlace: Place = "stadium",
): ScheduleRisk | null {
  const arriveAtClub = view.now.minute + travelMinutes;
  // In the centre of the town where today's match is, the ground is across town.
  const nearMatch = destPlace !== "stadium" && view.match_today?.venue_town === destTown;
  return evaluateProjectedClock(view, `Travelling to ${clubName}`, arriveAtClub, "Travel anyway", {
    destPlace,
    destTown,
    returnTravelMinutes: travelMinutes,
    travelToStadiumAfter: nearMatch ? 15 : undefined,
  });
}

/**
 * Checks whether a timed in-place activity (face-to-face talk, summoning someone,
 * watching training, unwinding, mediation, travelling home) clashes with today's
 * match or any scheduled commitment today.
 */
export function evaluateActivityRisk(
  view: ScheduleCheckView,
  actionLabel: string,
  durationMinutes: number,
  confirmLabel = "Continue anyway",
  travelToStadiumAfterOrOpts?: number | ActivityRiskOptions,
): ScheduleRisk | null {
  const opts: ActivityRiskOptions =
    typeof travelToStadiumAfterOrOpts === "number"
      ? { travelToStadiumAfter: travelToStadiumAfterOrOpts }
      : (travelToStadiumAfterOrOpts ?? {});
  const projectedClock = view.now.minute + durationMinutes;
  return evaluateProjectedClock(view, actionLabel, projectedClock, confirmLabel, opts);
}

/** True when opening this conversation will spend diary clock time. */
export function isTimedTalkStart(kind: TalkKind, opening?: Pick<Opening, "method"> | null): boolean {
  if (kind.kind === "press") return false;
  const method = kind.kind === "team" ? "team_meeting" : (opening?.method ?? "face_to_face");
  return method === "face_to_face" || method === "team_meeting";
}

/** True when the player can switch a conflicting face-to-face talk to a 0-minute phone call. */
export function canSwitchTalkToPhone(kind: TalkKind): boolean {
  return kind.kind !== "press" && kind.kind !== "team";
}

/**
 * Checks whether starting a timed conversation (`face_to_face` = 15m upfront / 30m total,
 * `team_meeting` = 30m upfront / 60m total) risks making the manager late for or missing
 * today's match or any scheduled commitment today. Phone/KickChat/press talks take 0m.
 */
export function evaluateTalkStartRisk(
  view: ScheduleCheckView,
  kind: TalkKind,
  opening?: Pick<Opening, "method"> | null,
): ScheduleRisk | null {
  if (!isTimedTalkStart(kind, opening)) return null;
  const isTeam = kind.kind === "team";
  const totalMinutes = isTeam ? MEETING_HALF_MINUTES * 2 : CHAT_HALF_MINUTES * 2;
  const actionLabel = isTeam ? "Holding a team meeting (30–60 min)" : "Talking face to face (15–30 min)";
  const confirmLabel = isTeam ? "Hold meeting anyway" : "Talk face to face anyway";
  return evaluateActivityRisk(view, actionLabel, totalMinutes, confirmLabel);
}

/**
 * Checks whether ending an open timed conversation normally (spending the 2nd half:
 * +15m for 1-on-1, +30m for meetings) would cause a schedule conflict.
 */
export function evaluateTalkFinishRisk(
  view: ScheduleCheckView,
  timed: boolean,
  isMeetingOrRoom: boolean,
): ScheduleRisk | null {
  if (!timed) return null;
  const extra = isMeetingOrRoom ? MEETING_HALF_MINUTES : CHAT_HALF_MINUTES;
  const label = isMeetingOrRoom ? `Ending the meeting normally (+${extra} min)` : `Ending the talk normally (+${extra} min)`;
  return evaluateActivityRisk(view, label, extra, `End normally (+${extra}m)`);
}

/**
 * Safety-net post-action alert: returns a concise toast warning if today's match
 * or any planned event today is currently late, overdue, or missed.
 */
export function evaluatePostActionAlert(
  view: Pick<AgendaView, "active" | "now" | "coming_up" | "match_today" | "today" | "places">,
): string | null {
  if (!view.active) return null;
  const pill = getEventPillState(view);
  if (!pill || (pill.severity !== "late" && pill.severity !== "absent")) return null;
  return `Warning: ${pill.summary}`;
}

/**
 * Label for the "Until ..." wait button in the LocationBar popover.
 * Returns `null` when kick-off has already passed (so the UI shows "Go to match" instead).
 */
export function getWaitUntilButton(
  nowMinute: number,
  comingUp: [string, string] | null,
  match: TodayMatchInfo | null | undefined,
): { label: string; title: string; isGoToMatch: boolean } | null {
  if (match && (!comingUp || comingUp[1] === "Match" || nowMinute >= match.arrival_minute)) {
    if (nowMinute < match.arrival_minute) {
      return {
        label: `Until ${match.arrival}`,
        title: `Wait until matchday arrival (${match.arrival}; kick-off ${match.kickoff})`,
        isGoToMatch: false,
      };
    }
    if (nowMinute < match.kickoff_minute) {
      return {
        label: `Until KO ${match.kickoff}`,
        title: `Wait until kick-off against ${match.opponent} (${match.kickoff})`,
        isGoToMatch: false,
      };
    }
    return {
      label: "Go to match",
      title: `Kick-off against ${match.opponent} was at ${match.kickoff} — go to the match now`,
      isGoToMatch: true,
    };
  }
  if (!comingUp) return null;
  return {
    label: `Until ${comingUp[0]}`,
    title: `Wait until ${comingUp[1]} (${comingUp[0]})`,
    isGoToMatch: false,
  };
}
