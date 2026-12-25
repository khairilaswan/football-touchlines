import { PLACE_TITLE, type AgendaView } from "./types";
import type { MatchPillState } from "./matchdayGuard";

export type CompactPillTone = "normal" | "urgent" | "ongoing" | "critical";

export interface CompactLocationPillState {
  tone: CompactPillTone;
  /** True when the pill should display a live/urgent pulse dot instead of the location pin. */
  showStatusDot: boolean;
  /** Primary single-line label rendered inside the fixed-width 248px Tier-2 pill. */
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
 */
export function computeCompactLocationPill(
  view: Pick<AgendaView, "now" | "town" | "clock" | "ongoing" | "coming_up">,
  matchPill: MatchPillState | null,
): CompactLocationPillState {
  const placeName = PLACE_TITLE[view.now.place];
  const baseLocation = `${placeName} · ${view.town}`;

  if (view.ongoing) {
    return {
      tone: "ongoing",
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
    showStatusDot: false,
    primaryText: baseLocation,
    tooltip: nextUpLabel
      ? `${baseLocation} (${view.clock}) — Next up: ${nextUpLabel}. Click for travel, wait, or full Location.`
      : "Quick travel, wait here (+10m / +30m / +1h), or open the full Location view.",
    nextUpLabel,
  };
}
