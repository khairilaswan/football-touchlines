import type { AgendaView, PlaceInfo, TodayMatchInfo } from "./types";
import { clockOf } from "./types";

/** Mirrors `crates/fsw-core/src/career/agenda.rs::matchday_presence`. */
export const MATCHDAY_GRACE_MINUTES = 5;
export const MATCHDAY_ABSENT_MINUTES = 85;
export const DAY_END_MINUTE = 22 * 60;

export type MatchPillSeverity = "normal" | "prematch" | "late" | "absent";

export interface MatchPillState {
  severity: MatchPillSeverity;
  /** Short badge kicker: NEXT | PRE-MATCH | LATE | KICKED OFF | MISSED. */
  kicker: string;
  /** Primary bold text on the pill. */
  label: string;
  /** Secondary time text on the pill (always shows actual kick-off). */
  timeLabel: string;
  /** Detailed hover tooltip explaining arrival vs kick-off and lateness. */
  tooltip: string;
  /** True when clicking the pill should jump straight to the match via Continue. */
  actionDirectToMatch: boolean;
  /** Minutes late if leaving for the ground right now (0 if on time). */
  lateMinutes: number;
  /** Status summary line suitable for popovers / schedule headers. */
  summary: string;
}

export interface MatchdayRisk {
  severity: "late" | "absent";
  lateMinutes: number;
  projectedClock: string;
  projectedArriveClock: string;
  kickoff: string;
  opponent: string;
  title: string;
  body: string;
  confirmLabel: string;
}

/**
 * Mirrors `agenda::wait` target calculation, stopping early at both
 * matchday arrival (`ko - 60`) and actual kick-off (`ko`).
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
  };
}

function buildRisk(
  match: TodayMatchInfo,
  actionLabel: string,
  projectedClockMin: number,
  projectedArriveMin: number,
  confirmLabel: string,
): MatchdayRisk | null {
  if (!match.manages) return null;
  const ko = match.kickoff_minute;
  if (projectedArriveMin <= ko + MATCHDAY_GRACE_MINUTES) return null;

  const lateMinutes = Math.max(1, projectedArriveMin - ko);
  const severity: "late" | "absent" = projectedArriveMin >= ko + MATCHDAY_ABSENT_MINUTES ? "absent" : "late";
  const projectedClock = clockOf(Math.min(projectedClockMin, 24 * 60 - 1));
  const projectedArriveClock = clockOf(Math.min(projectedArriveMin, 24 * 60 - 1));

  if (severity === "absent") {
    return {
      severity,
      lateMinutes,
      projectedClock,
      projectedArriveClock,
      kickoff: match.kickoff,
      opponent: match.opponent,
      title: "You will miss today's match",
      body: `Kick-off against ${match.opponent} is at ${match.kickoff}. ${actionLabel} puts you at ${projectedClock} (unable to reach the ground until ${projectedArriveClock}), so your assistant will have to run the entire match alone — costing board confidence and dressing-room trust.`,
      confirmLabel,
    };
  }

  return {
    severity,
    lateMinutes,
    projectedClock,
    projectedArriveClock,
    kickoff: match.kickoff,
    opponent: match.opponent,
    title: "You will be late for kick-off",
    body: `Kick-off against ${match.opponent} is at ${match.kickoff}. ${actionLabel} puts you at ${projectedClock}, leaving you arriving about ${lateMinutes} min late (${projectedArriveClock}) with your assistant starting the match.`,
    confirmLabel,
  };
}

/**
 * Checks whether waiting (`15m`, `30m`, `1h`, or `Until …`) would cause the
 * manager to arrive late for kick-off or miss today's match.
 */
export function evaluateWaitRisk(
  view: Pick<AgendaView, "now" | "match_today">,
  minutes: number | null,
  nextEventMinute?: number | null,
): MatchdayRisk | null {
  const match = view.match_today;
  if (!match || !match.manages) return null;

  const target = computeWaitTarget(view.now.minute, minutes, match, nextEventMinute);
  if (target <= view.now.minute) return null;

  const travelAfter = match.at_stadium ? 0 : match.travel_to_stadium;
  const arrive = target + travelAfter;
  const label = minutes === null ? `Waiting until ${clockOf(target)}` : `Waiting ${minutes} min`;
  return buildRisk(match, label, target, arrive, "Wait anyway");
}

/**
 * Checks whether moving to `placeInfo` would make the manager late for or miss
 * today's match. Moving directly to the match stadium (`minutes_to_match_stadium === 0`)
 * is never blocked so the manager can rush to the ground immediately.
 */
export function evaluateMoveRisk(
  view: Pick<AgendaView, "now" | "town" | "home_town" | "match_today">,
  placeInfo: Pick<PlaceInfo, "place" | "title" | "minutes" | "here_town" | "minutes_to_match_stadium">,
): MatchdayRisk | null {
  const match = view.match_today;
  if (!match || !match.manages) return null;

  const destTown = placeInfo.here_town ? view.town : view.home_town;
  const isMatchStadium = placeInfo.place === "stadium" && destTown === match.venue_town;
  const afterTravel = placeInfo.minutes_to_match_stadium ?? (isMatchStadium ? 0 : match.travel_to_stadium);

  // Never block the manager from heading straight to the match stadium.
  if (isMatchStadium || afterTravel === 0) return null;

  const arriveAtDest = view.now.minute + placeInfo.minutes;
  const arriveAtStadium = arriveAtDest + afterTravel;
  return buildRisk(match, `Heading to ${placeInfo.title}`, arriveAtDest, arriveAtStadium, "Go anyway");
}

/**
 * Checks whether travelling to another club's ground today would make the
 * manager late for or miss their own match.
 */
export function evaluateVisitClubRisk(
  view: Pick<AgendaView, "now" | "match_today">,
  clubName: string,
  travelMinutes: number,
  destTown: string,
): MatchdayRisk | null {
  const match = view.match_today;
  if (!match || !match.manages) return null;

  // Visiting the match venue town itself (e.g. arriving at the away ground).
  if (destTown === match.venue_town) return null;

  const arriveAtClub = view.now.minute + travelMinutes;
  // Minimum return trip is at least the outbound travel time when leaving the match town.
  const returnMinutes = Math.max(travelMinutes, match.travel_to_stadium);
  const arriveAtStadium = arriveAtClub + returnMinutes;
  return buildRisk(match, `Travelling to ${clubName}`, arriveAtClub, arriveAtStadium, "Travel anyway");
}

/**
 * Checks whether a timed in-place activity (face-to-face talk, summoning someone,
 * watching training, unwinding, travelling home) would push arrival past kick-off.
 */
export function evaluateActivityRisk(
  view: Pick<AgendaView, "now" | "match_today">,
  actionLabel: string,
  durationMinutes: number,
  confirmLabel = "Continue anyway",
  travelToStadiumAfter?: number,
): MatchdayRisk | null {
  const match = view.match_today;
  if (!match || !match.manages) return null;

  const projectedClock = view.now.minute + durationMinutes;
  const afterTravel = travelToStadiumAfter ?? (match.at_stadium ? 0 : match.travel_to_stadium);
  const arriveAtStadium = projectedClock + afterTravel;
  return buildRisk(match, actionLabel, projectedClock, arriveAtStadium, confirmLabel);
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
