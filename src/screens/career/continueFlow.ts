import type { CareerHeader } from "../../types";
import type { AgendaView } from "../../agenda/types";
import {
  type ContinueMode,
  type ContinuePrefs,
  computeContinuePlan,
} from "../../agenda/continueLogic";

export type ContinueHeaderSlice = Pick<
  CareerHeader,
  "date" | "match_today" | "out_of_work" | "next_fixture" | "seat"
>;

/**
 * Determines whether clicking Continue with `mode` is expected to roll over to
 * a new calendar day (or fast-forward across multiple days) vs. stay within the
 * current day.
 *
 * Intra-day steps only animate the Continue button inline (no full-screen
 * 7-day ProcessingCalendarOverlay and no artificial 380ms beat).
 */
export function willStepRollDay(opts: {
  mode: ContinueMode;
  header: ContinueHeaderSlice;
  agendaView: AgendaView | null;
  prefs: ContinuePrefs;
}): boolean {
  const { mode, header, agendaView, prefs } = opts;
  if (header.out_of_work) return true;
  if (header.seat.person) return !header.match_today;
  if (mode === "next_day") return true;
  if (mode === "evening") return false;
  if (mode === "matchday") return !header.match_today;

  // Smart mode: inspect the already-loaded agenda HUD plan.
  if (!agendaView || !agendaView.active) return !header.match_today;
  if (agendaView.ongoing) return false;
  if (agendaView.trip_home) return false;
  if (header.match_today) return false;

  const plan = computeContinuePlan(agendaView, header, prefs);
  if (plan.label === "Next Day") return true;
  if (plan.label === "Matchday" && !header.match_today) return true;
  return false;
}

/**
 * Whether the full-screen 7-day ProcessingCalendarOverlay should be shown for
 * an in-flight Continue operation. Only day rolls / multi-day fast-forwards use
 * the full-screen overlay; intra-day steps animate the Continue button inline.
 */
export function shouldShowProcessingOverlay(opts: {
  isAdvancing: boolean;
  fastMatchday: boolean;
  rollsDay: boolean;
}): boolean {
  if (!opts.isAdvancing) return false;
  if (opts.fastMatchday) return false;
  return opts.rollsDay;
}

/** Whether a completed step crossed into a new calendar date. */
export function didDateAdvance(prevDate: string, nextDate: string): boolean {
  return prevDate !== nextDate;
}

/** Maps an Agenda place key to its topbar navigation label. */
export const PLACE_NAV_LABELS: Record<string, string> = {
  office: "Club Office",
  training_ground: "Training Ground",
  academy: "Youth Academy",
  boardroom: "Boardroom",
  press_room: "Press Room",
  stadium: "Stadium",
  town: "In Town",
  home: "Home",
  hotel: "Away",
  club_shop: "Club Shop",
};

export function placeNavLabel(place: string | null | undefined): string {
  if (!place) return "Club Office";
  return PLACE_NAV_LABELS[place] ?? "Club Office";
}
