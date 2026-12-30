import type { ClashStatus, NpcScheduleBlock, Session } from "../types";
import type { DayCell, EntryView, Kind } from "./types";
import { entryEndMinute, entryStartMinute, SESSION_LABELS } from "./plannerHelpers";
import { HOUR_STARTS } from "./routineHelpers";

export type PlaceKey =
  | "training_ground"
  | "academy"
  | "office"
  | "boardroom"
  | "press_room"
  | "stadium"
  | "town"
  | "home"
  | "hotel";

const PLACE_SITE: Record<PlaceKey, number> = {
  office: 0,
  boardroom: 0,
  press_room: 0,
  stadium: 0,
  training_ground: 1,
  academy: 1,
  home: 2,
  hotel: 3,
  town: 4,
};

export const PLACE_LABELS: Record<PlaceKey, string> = {
  training_ground: "Training ground",
  academy: "Youth academy",
  office: "Club office",
  boardroom: "Boardroom",
  press_room: "Press room",
  stadium: "Stadium",
  town: "In town",
  home: "Home",
  hotel: "Hotel",
};

/** Format minutes after midnight as HH:MM. */
export function formatClockMin(minute: number): string {
  const clamped = Math.max(0, Math.floor(minute));
  const h = Math.floor(clamped / 60) % 24;
  const m = clamped % 60;
  return `${String(h).padStart(2, "0")}:${String(m).padStart(2, "0")}`;
}

/** Normalize a venue key or place display string into a canonical PlaceKey. */
export function normalizePlaceKey(raw: string | null | undefined): PlaceKey {
  const s = (raw ?? "").trim().toLowerCase();
  if (s === "training_ground" || s.includes("training")) return "training_ground";
  if (s === "academy" || s.includes("academy")) return "academy";
  if (s === "boardroom" || s.includes("board")) return "boardroom";
  if (s === "press_room" || s.includes("press") || s.includes("media")) return "press_room";
  if (s === "stadium" || s.includes("stadium") || s.includes("arena")) return "stadium";
  if (s === "town" || s.includes("town") || s.includes("city")) return "town";
  if (s === "hotel" || s.includes("hotel")) return "hotel";
  if (s === "home" || s.includes("home")) return "home";
  return "office";
}

/** Canonical place key for a manager diary entry kind (falls back to entry.place if provided). */
export function placeKeyForEntryKind(kind: Kind, placeLabel?: string | null): PlaceKey {
  if (placeLabel && placeLabel.trim().length > 0) {
    return normalizePlaceKey(placeLabel);
  }
  switch (kind) {
    case "training":
    case "team_meeting":
    case "club_meeting":
      return "training_ground";
    case "academy":
      return "academy";
    case "board_meeting":
      return "boardroom";
    case "press_conference":
    case "media_spot":
      return "press_room";
    case "club_event":
    case "appointment":
    case "trip":
      return "town";
    case "day_off":
      return "home";
    case "travel":
      return "hotel";
    case "office":
    default:
      return "office";
  }
}

/**
 * Exact mirror of Rust `agenda::local_minutes(from, to)`:
 * - 0m same place
 * - 5m same site (e.g. Office <-> Boardroom <-> PressRoom <-> Stadium, or TrainingGround <-> Academy)
 * - 15m club <-> town
 * - 20m cross-site club (e.g. TrainingGround <-> Boardroom/Office/PressRoom/Stadium) or town <-> home
 * - 30m club <-> home
 */
export function localTravelMinutes(fromRaw: string, toRaw: string): number {
  const from = normalizePlaceKey(fromRaw);
  const to = normalizePlaceKey(toRaw);
  if (from === to) return 0;
  if (PLACE_SITE[from] === PLACE_SITE[to]) return 5;
  if (from === "town" || to === "town") {
    return from === "home" || to === "home" ? 20 : 15;
  }
  if (from === "home" || to === "home") return 30;
  return 20;
}

export interface ManagerTravelWarning {
  /** Key of the affected item ("entry:<id>" or "squad:<minute>"). */
  itemKey: string;
  fromPlace: PlaceKey;
  toPlace: PlaceKey;
  fromLabel: string;
  toLabel: string;
  travelMinutes: number;
  prevEndMin: number;
  startMin: number;
  arriveMin: number;
  lateMinutes: number;
  /** Suggested clean :30 (or :00) start minute that clears the travel warning. */
  suggestedStartMin: number;
}

interface TimelineStop {
  key: string;
  start: number;
  end: number;
  place: PlaceKey;
}

/**
 * Detects back-to-back cross-venue travel conflicts across a manager's day
 * (combining active First Team squad hours at Training Ground and personal diary entries).
 * Whenever `prevEnd + travelMinutes > nextStart`, returns a ManagerTravelWarning.
 */
export function computeManagerTravelConflicts(
  day: DayCell,
  entries: EntryView[],
): Map<string, ManagerTravelWarning> {
  const out = new Map<string, ManagerTravelWarning>();
  const dayEntries = entries.filter((e) => e.date === day.date && e.status !== "cancelled");
  const hasDayOff = dayEntries.some((e) => e.kind === "day_off");

  const stops: TimelineStop[] = [];

  // Add personal diary entries (excluding full-day day_off).
  for (const e of dayEntries) {
    if (e.kind === "day_off") continue;
    stops.push({
      key: `entry:${e.id}`,
      start: entryStartMinute(e),
      end: entryEndMinute(e),
      place: placeKeyForEntryKind(e.kind, e.place),
    });
  }

  // Add non-overridden First Team squad hours (at training_ground).
  if (day.planned !== false && !day.rest_day && !day.matchday && !hasDayOff && day.squad_hours) {
    for (const sq of day.squad_hours) {
      const sqEnd = sq.minute + 60;
      const overlapped = dayEntries.some((e) => {
        if (e.kind === "day_off") return true;
        const s = entryStartMinute(e);
        const sEnd = entryEndMinute(e);
        return sq.minute < sEnd && s < sqEnd;
      });
      if (!overlapped) {
        stops.push({
          key: `squad:${sq.minute}`,
          start: sq.minute,
          end: sqEnd,
          place: "training_ground",
        });
      }
    }
  }

  stops.sort((a, b) => a.start - b.start || a.end - b.end);

  for (let i = 1; i < stops.length; i++) {
    const prev = stops[i - 1];
    const curr = stops[i];
    if (curr.start < prev.end) continue; // direct overlap handled separately by conflict banner
    const travel = localTravelMinutes(prev.place, curr.place);
    if (travel <= 0) continue;
    const arrive = prev.end + travel;
    if (arrive > curr.start) {
      const late = arrive - curr.start;
      // Round arrive up to the nearest :00 or :30 slot.
      const suggested = Math.ceil(arrive / 30) * 30;
      out.set(curr.key, {
        itemKey: curr.key,
        fromPlace: prev.place,
        toPlace: curr.place,
        fromLabel: PLACE_LABELS[prev.place],
        toLabel: PLACE_LABELS[curr.place],
        travelMinutes: travel,
        prevEndMin: prev.end,
        startMin: curr.start,
        arriveMin: arrive,
        lateMinutes: late,
        suggestedStartMin: suggested,
      });
    }
  }

  return out;
}

export interface NpcPersonalCommitment {
  playerId: number;
  playerName: string;
  date: string;
  activity: string;
  label: string;
  /** Start time in minutes after midnight (:00 or :30). */
  startMin: number;
  /** Duration in whole hours (1, 2, or 3). */
  durationHours: 1 | 2 | 3;
  placeKey: PlaceKey;
  important: boolean;
  clashStatus: ClashStatus;
}

function isActivePlayerSession(s: Session | undefined): boolean {
  return Boolean(s && s !== "rest" && s !== "free_easy" && s !== "staff_briefing");
}

/**
 * Pure TypeScript mirror of Rust `life::player_day_schedule`:
 * Combines 1-hour training sessions, travel transit windows, 1h/2h/3h NPC personal blocks,
 * and both-ways lateness (`late_minutes` arriving to personal event OR club training).
 */
export function buildNpcDaySchedule(
  trainingHourly: Session[],
  commitment: NpcPersonalCommitment | null,
  opts?: { restDay?: boolean; matchToday?: string | null; matchKickoff?: number | null },
): NpcScheduleBlock[] {
  const blocks: NpcScheduleBlock[] = [];
  const restDay = Boolean(opts?.restDay);
  const matchToday = opts?.matchToday ?? null;

  const commEnd = commitment ? commitment.startMin + commitment.durationHours * 60 : 0;
  const activeIntervals: Array<[number, number, Session]> = [];

  if (matchToday) {
    const ko = opts?.matchKickoff ?? 15 * 60;
    blocks.push({
      start_min: ko - 90,
      end_min: ko + 120,
      label: `Matchday: ${matchToday}`,
      kind: "match",
      place_key: "stadium",
      place_label: PLACE_LABELS.stadium,
      late_minutes: 0,
      travel_minutes: 0,
      clash_status: "none",
      activity: null,
      duration_hours: 3,
    });
  } else if (!restDay) {
    for (let idx = 0; idx < trainingHourly.length && idx < HOUR_STARTS.length; idx++) {
      const s = trainingHourly[idx];
      if (!isActivePlayerSession(s)) continue;
      const st = HOUR_STARTS[idx];
      const end = st + 60;
      activeIntervals.push([st, end, s]);
    }
  }

  // Compute both-ways lateness for the personal commitment.
  let lateToPersonal = 0;
  let lateToClub = 0;
  let prevTrainingEnd: number | null = null;
  let nextTrainingStart: number | null = null;

  if (commitment && commitment.clashStatus !== "cancelled") {
    const travelOut = localTravelMinutes("training_ground", commitment.placeKey);
    const travelBack = localTravelMinutes(commitment.placeKey, "training_ground");
    for (const [ts, te] of activeIntervals) {
      const excused = commitment.clashStatus === "excused" && ts < commEnd && commitment.startMin < te;
      if (excused) continue;
      if (te <= commitment.startMin) {
        if (prevTrainingEnd === null || te > prevTrainingEnd) prevTrainingEnd = te;
        if (travelOut > 0 && te + travelOut > commitment.startMin) {
          lateToPersonal = Math.max(lateToPersonal, te + travelOut - commitment.startMin);
        }
      }
      if (commEnd <= ts) {
        if (nextTrainingStart === null || ts < nextTrainingStart) nextTrainingStart = ts;
        if (travelBack > 0 && commEnd + travelBack > ts) {
          lateToClub = Math.max(lateToClub, commEnd + travelBack - ts);
        }
      }
    }
  }

  // Emit club training blocks (marking excused or club-late arrivals).
  for (const [st, end, s] of activeIntervals) {
    const excused =
      commitment !== null &&
      commitment.clashStatus === "excused" &&
      st < commEnd &&
      commitment.startMin < end;
    const clubLate =
      commitment !== null &&
      commitment.clashStatus !== "cancelled" &&
      lateToClub > 0 &&
      nextTrainingStart === st
        ? lateToClub
        : 0;
    const label = SESSION_LABELS[s] ?? s;
    blocks.push({
      start_min: st,
      end_min: end,
      label: excused ? `${label} (Excused)` : label,
      kind: "training",
      place_key: "training_ground",
      place_label: PLACE_LABELS.training_ground,
      late_minutes: clubLate,
      travel_minutes: clubLate > 0 && commitment ? localTravelMinutes(commitment.placeKey, "training_ground") : 0,
      clash_status: excused ? "excused" : "none",
      activity: null,
      duration_hours: 1,
    });
  }

  // Emit transit + personal commitment block.
  if (commitment) {
    const travelOut = prevTrainingEnd !== null ? localTravelMinutes("training_ground", commitment.placeKey) : 0;
    if (
      commitment.clashStatus !== "cancelled" &&
      prevTrainingEnd !== null &&
      travelOut > 0 &&
      commitment.startMin - prevTrainingEnd <= 60
    ) {
      blocks.push({
        start_min: prevTrainingEnd,
        end_min: prevTrainingEnd + travelOut,
        label: `Transit to ${PLACE_LABELS[commitment.placeKey]}`,
        kind: "travel",
        place_key: commitment.placeKey,
        place_label: PLACE_LABELS[commitment.placeKey],
        late_minutes: lateToPersonal,
        travel_minutes: travelOut,
        clash_status: "none",
        activity: null,
        duration_hours: 0,
      });
    }
    const travelBack = nextTrainingStart !== null ? localTravelMinutes(commitment.placeKey, "training_ground") : 0;
    if (
      commitment.clashStatus !== "cancelled" &&
      nextTrainingStart !== null &&
      travelBack > 0 &&
      nextTrainingStart - commEnd <= 60
    ) {
      blocks.push({
        start_min: commEnd,
        end_min: commEnd + travelBack,
        label: `Transit to ${PLACE_LABELS.training_ground}`,
        kind: "travel",
        place_key: "training_ground",
        place_label: PLACE_LABELS.training_ground,
        late_minutes: lateToClub,
        travel_minutes: travelBack,
        clash_status: "none",
        activity: null,
        duration_hours: 0,
      });
    }

    blocks.push({
      start_min: commitment.startMin,
      end_min: commEnd,
      label: commitment.label,
      kind: "personal",
      place_key: commitment.placeKey,
      place_label: PLACE_LABELS[commitment.placeKey],
      late_minutes: commitment.clashStatus === "cancelled" ? 0 : lateToPersonal,
      travel_minutes: travelOut,
      clash_status: commitment.clashStatus,
      activity: commitment.activity,
      duration_hours: commitment.durationHours,
    });
  }

  blocks.sort((a, b) => a.start_min - b.start_min || (a.kind === "travel" ? -1 : 1));
  return blocks;
}

/**
 * Pure mirror of Rust `life::detect_training_clashes`:
 * Called whenever a manager edits today's or tomorrow's hourly training grid.
 * If an active training hour overlaps an important pre-booked NPC commitment (or forces >=15m late),
 * marks `clashStatus = "requested"` so the player messages/asks the manager.
 */
export function detectNpcTrainingClashes(
  trainingHourly: Session[],
  commitments: NpcPersonalCommitment[],
): { updated: NpcPersonalCommitment[]; newlyRequested: NpcPersonalCommitment[] } {
  const activeIntervals: Array<[number, number]> = [];
  for (let idx = 0; idx < trainingHourly.length && idx < HOUR_STARTS.length; idx++) {
    if (isActivePlayerSession(trainingHourly[idx])) {
      activeIntervals.push([HOUR_STARTS[idx], HOUR_STARTS[idx] + 60]);
    }
  }
  const lastEnd = activeIntervals.reduce((acc, [, te]) => Math.max(acc, te), 17 * 60);

  const newlyRequested: NpcPersonalCommitment[] = [];
  const updated = commitments.map((c) => {
    if (c.clashStatus === "excused" || c.clashStatus === "cancelled") return c;
    const end = c.startMin + c.durationHours * 60;
    const overlaps = activeIntervals.some(([ts, te]) => ts < end && c.startMin < te);
    const travel = localTravelMinutes("training_ground", c.placeKey);
    const forcedLate = activeIntervals.some(
      ([, te]) => te <= c.startMin && travel > 0 && te + travel - c.startMin >= 15,
    );

    if (overlaps || (forcedLate && c.important)) {
      if (c.important) {
        if (c.clashStatus === "none") {
          const next: NpcPersonalCommitment = { ...c, clashStatus: "requested" };
          newlyRequested.push(next);
          return next;
        }
        return c;
      }
      if (overlaps) {
        const shifted = Math.min(21 * 60 + 30, lastEnd + (travel > 0 ? 30 : 0));
        return { ...c, startMin: shifted };
      }
    }
    return c;
  });

  return { updated, newlyRequested };
}

/** Manager resolves a pending clash request (excuse player from session vs require training). */
export function resolveNpcClash(
  commitments: NpcPersonalCommitment[],
  playerId: number,
  excuse: boolean,
): NpcPersonalCommitment[] {
  return commitments.map((c) =>
    c.playerId === playerId ? { ...c, clashStatus: excuse ? "excused" : "cancelled" } : c,
  );
}
