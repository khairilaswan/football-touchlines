import { PLACE_TITLE, type AgendaView, type Slot } from "./types";
import type { MatchPillState } from "./matchdayGuard";

export type CompactPillTone = "normal" | "urgent" | "ongoing" | "critical";
export type DayPeriod = "morning" | "afternoon" | "evening";

export const DAY_PERIOD_LABEL: Record<DayPeriod, string> = {
  morning: "Morning",
  afternoon: "Afternoon",
  evening: "Evening",
};

/**
 * Classifies the current moment into Morning (< 12:00), Afternoon (12:00–17:59), or Evening (>= 18:00).
 * Uses exact clock minute when valid, falling back to the agenda slot.
 */
export function getDayPeriod(slot: Slot, minute?: number): DayPeriod {
  if (typeof minute === "number" && Number.isFinite(minute)) {
    if (minute < 12 * 60) return "morning";
    if (minute < 18 * 60) return "afternoon";
    return "evening";
  }
  return slot;
}

export interface CompactLocationPillState {
  tone: CompactPillTone;
  /** Time-of-day period driving subtle warm/cool/indigo ambient pill tinting. */
  period: DayPeriod;
  /** Concise current-moment period word ("Morning", "Afternoon", "Evening", or "Day over"). */
  periodLabel: string;
  /** True when the pill should display a live/urgent pulse dot instead of the location pin. */
  showStatusDot: boolean;
  /** Primary single-line label rendered inside the fixed-width Tier-2 pill. */
  primaryText: string;
  /** Accessible / hover tooltip explaining the current location and any active event. */
  tooltip: string;
  /** Optional subtle routine next-up line shown inside the Location dropdown popover. */
  nextUpLabel: string | null;
}

/**
 * Pure presentation helper for Option 1 ("Fixed Tier 1 + Clean Tier 2"):
 * - Routine NEXT events stay off Tier 2 (they live on Tier 1's Continue CTA and inside
 *   the Location popover) so the right cluster never shifts width.
 * - Live ongoing meetings and urgent matchday/late alerts surface inside the fixed-width
 *   Location pill via tone + status dot + concise inline label.
 * - Time-of-day period + high-contrast clock anchor "where & when you are right now".
 */
export function computeCompactLocationPill(
  view: Pick<AgendaView, "now" | "town" | "clock" | "ongoing" | "coming_up">,
  matchPill: MatchPillState | null,
): CompactLocationPillState {
  const placeName = PLACE_TITLE[view.now.place];
  const baseLocation = `${placeName} · ${view.town}`;
  const period = getDayPeriod(view.now.slot, view.now.minute);
  const periodLabel = view.now.day_over ? "Day over" : DAY_PERIOD_LABEL[period];

  if (view.ongoing) {
    return {
      tone: "ongoing",
      period,
      periodLabel,
      showStatusDot: true,
      primaryText: `NOW · ${view.ongoing.title}`,
      tooltip: `Live now: ${view.ongoing.title} (until ${view.ongoing.ends}). Click to open Location menu or rejoin.`,
      nextUpLabel: null,
    };
  }

  if (matchPill) {
    const isCritical = matchPill.severity === "late" || matchPill.severity === "absent";
    const isUrgentMatch =
      matchPill.severity === "prematch" || matchPill.targetKind === "match";

    if (isCritical) {
      return {
        tone: "critical",
        period,
        periodLabel,
        showStatusDot: true,
        primaryText: `${matchPill.kicker} · ${matchPill.label}`,
        tooltip: matchPill.tooltip,
        nextUpLabel: null,
      };
    }

    if (isUrgentMatch) {
      const kicker = matchPill.kicker === "NEXT" ? "Matchday" : matchPill.kicker;
      return {
        tone: "urgent",
        period,
        periodLabel,
        showStatusDot: true,
        primaryText: `${kicker} · ${view.town}`,
        tooltip: matchPill.tooltip,
        nextUpLabel: null,
      };
    }
  }

  const nextUpLabel = view.coming_up
    ? `${view.coming_up[1]} · ${view.coming_up[0]}`
    : null;

  return {
    tone: "normal",
    period,
    periodLabel,
    showStatusDot: false,
    primaryText: baseLocation,
    tooltip: nextUpLabel
      ? `Now: ${baseLocation} · ${periodLabel} ${view.clock} — Next up: ${nextUpLabel}. Click for travel, wait, or full Location.`
      : `Now: ${baseLocation} · ${periodLabel} ${view.clock}. Click for quick travel, wait here (+10m / +30m / +1h), or full Location.`,
    nextUpLabel,
  };
}
