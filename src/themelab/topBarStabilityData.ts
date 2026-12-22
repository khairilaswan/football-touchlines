export type HudOptionId = "current" | "option1" | "option2";

export type Tier2EventKind = "none" | "next" | "match" | "ongoing";

export interface HudStepState {
  id: string;
  shortLabel: string;
  videoStamp: string;
  dateLabel: string;
  opponent: string;
  whenLabel: string;
  isMatchToday: boolean;
  seasonTag: string;
  busyLabel: string | null;
  continueLabel: string;
  continueBadge: string | null;
  locationPlace: string;
  locationTown: string;
  clock: string;
  tier2EventKind: Tier2EventKind;
  tier2Kicker: string | null;
  tier2Title: string | null;
  tier2Time: string | null;
  /** Raw bug label observed in video for Current comparison (e.g. "ClubMeeting"). */
  rawCurrentTitle: string | null;
  /** Number of Tier-2 bookmark icons visible on current pillar (changes between Portal & Team). */
  bookmarkCount: number;
  activePillar: "PORTAL" | "TEAM";
  activeSubtab: string;
  note: string;
}

/**
 * Exact sequence observed in the user's screen recording (Chelsea vs Nottingham Forest, July 2026)
 * covering normal day, busy advancing state, routine meeting, evening pause, matchday eve,
 * matchday morning, and live ongoing meeting.
 */
export const HUD_PREVIEW_STEPS: readonly HudStepState[] = [
  {
    id: "tue-evening",
    shortLabel: "1. Tue 18:00",
    videoStamp: "00:00",
    dateLabel: "TUE 16 JUL, 2026",
    opponent: "Nottingham Forest",
    whenLabel: "in 3 days",
    isMatchToday: false,
    seasonTag: "S26",
    busyLabel: null,
    continueLabel: "Next Day",
    continueBadge: "Wed",
    locationPlace: "Training ground",
    locationTown: "London",
    clock: "18:00",
    tier2EventKind: "none",
    tier2Kicker: null,
    tier2Title: null,
    tier2Time: null,
    rawCurrentTitle: null,
    bookmarkCount: 4,
    activePillar: "PORTAL",
    activeSubtab: "Overview",
    note: "Baseline state: no Tier-2 event pill, Continue shows Next Day [Wed].",
  },
  {
    id: "advancing",
    shortLabel: "2. Advancing…",
    videoStamp: "00:04",
    dateLabel: "TUE 16 JUL, 2026",
    opponent: "Nottingham Forest",
    whenLabel: "in 3 days",
    isMatchToday: false,
    seasonTag: "S26",
    busyLabel: "Advancing…",
    continueLabel: "Next Day",
    continueBadge: "Wed",
    locationPlace: "Training ground",
    locationTown: "London",
    clock: "18:00",
    tier2EventKind: "none",
    tier2Kicker: null,
    tier2Title: null,
    tier2Time: null,
    rawCurrentTitle: null,
    bookmarkCount: 4,
    activePillar: "PORTAL",
    activeSubtab: "Overview",
    note: "Current drops the badge and » chevron while busy, shrinking the Continue button and pulling Date + Icons right.",
  },
  {
    id: "wed-morning-mtg",
    shortLabel: "3. Wed 08:00 (Mtg)",
    videoStamp: "00:08",
    dateLabel: "WED 17 JUL, 2026",
    opponent: "Nottingham Forest",
    whenLabel: "in 2 days",
    isMatchToday: false,
    seasonTag: "S26",
    busyLabel: null,
    continueLabel: "Staff Mtg",
    continueBadge: "09:00",
    locationPlace: "Training ground",
    locationTown: "London",
    clock: "08:00",
    tier2EventKind: "next",
    tier2Kicker: "NEXT",
    tier2Title: "Club meeting",
    tier2Time: "09:00",
    rawCurrentTitle: "ClubMeeting",
    bookmarkCount: 4,
    activePillar: "PORTAL",
    activeSubtab: "Overview",
    note: "Current mounts the NEXT ClubMeeting 09:00 pill in Tier 2, violently shoving Location + bookmarks ~175px left.",
  },
  {
    id: "wed-evening",
    shortLabel: "4. Wed 18:00",
    videoStamp: "00:13",
    dateLabel: "WED 17 JUL, 2026",
    opponent: "Nottingham Forest",
    whenLabel: "in 2 days",
    isMatchToday: false,
    seasonTag: "S26",
    busyLabel: null,
    continueLabel: "Evening",
    continueBadge: "18:00",
    locationPlace: "Training ground",
    locationTown: "London",
    clock: "18:00",
    tier2EventKind: "none",
    tier2Kicker: null,
    tier2Title: null,
    tier2Time: null,
    rawCurrentTitle: null,
    bookmarkCount: 4,
    activePillar: "PORTAL",
    activeSubtab: "Overview",
    note: "Current unmounts the NEXT pill and narrows Continue to Evening [18:00], snapping both rows back right.",
  },
  {
    id: "fri-matchday-eve",
    shortLabel: "5. Fri (Match Eve)",
    videoStamp: "00:16",
    dateLabel: "FRI 19 JUL, 2026",
    opponent: "Nottingham Forest",
    whenLabel: "Tomorrow",
    isMatchToday: false,
    seasonTag: "S26",
    busyLabel: null,
    continueLabel: "Matchday",
    continueBadge: "Sat",
    locationPlace: "Training ground",
    locationTown: "London",
    clock: "18:00",
    tier2EventKind: "none",
    tier2Kicker: null,
    tier2Title: null,
    tier2Time: null,
    rawCurrentTitle: null,
    bookmarkCount: 4,
    activePillar: "PORTAL",
    activeSubtab: "Overview",
    note: "Date sub-line changes to 'Tomorrow' and Continue widens to Matchday [Sat].",
  },
  {
    id: "sat-matchday",
    shortLabel: "6. Sat Matchday",
    videoStamp: "00:36",
    dateLabel: "SAT 20 JUL, 2026",
    opponent: "Nottingham Forest",
    whenLabel: "Today",
    isMatchToday: true,
    seasonTag: "S26",
    busyLabel: null,
    continueLabel: "Matchday",
    continueBadge: "15:00",
    locationPlace: "Training ground",
    locationTown: "London",
    clock: "08:00",
    tier2EventKind: "match",
    tier2Kicker: "MATCH",
    tier2Title: "Nottingham Forest",
    tier2Time: "15:00",
    rawCurrentTitle: "Match",
    bookmarkCount: 3,
    activePillar: "TEAM",
    activeSubtab: "Weekly Timetable",
    note: "On Matchday + Team pillar: bookmark count changes, Date shrinks ('Today'), and Match pill pops back in.",
  },
  {
    id: "ongoing-meeting",
    shortLabel: "7. Live Meeting",
    videoStamp: "Live",
    dateLabel: "SAT 20 JUL, 2026",
    opponent: "Nottingham Forest",
    whenLabel: "Today",
    isMatchToday: true,
    seasonTag: "S26",
    busyLabel: null,
    continueLabel: "Rejoin Meeting",
    continueBadge: "10:00",
    locationPlace: "Club office",
    locationTown: "London",
    clock: "09:15",
    tier2EventKind: "ongoing",
    tier2Kicker: "NOW",
    tier2Title: "Team talk",
    tier2Time: "until 10:00",
    rawCurrentTitle: "Team talk",
    bookmarkCount: 4,
    activePillar: "PORTAL",
    activeSubtab: "Overview",
    note: "Longest Continue label ('Rejoin Meeting [10:00]') + urgent NOW meeting badge.",
  },
];

export function nextHudStepIndex(current: number, total = HUD_PREVIEW_STEPS.length): number {
  if (total <= 0) return 0;
  return (current + 1) % total;
}

export function prevHudStepIndex(current: number, total = HUD_PREVIEW_STEPS.length): number {
  if (total <= 0) return 0;
  return (current - 1 + total) % total;
}

/**
 * Estimates horizontal pixel widths of the right-aligned Tier-1 & Tier-2 clusters
 * under each design option so we can measure and test exact layout stability (ΔX shift).
 */
export interface ClusterWidthEstimate {
  tier1RightWidthPx: number;
  tier2RightWidthPx: number;
}

const FIXED_DATE_BOX_PX = 196;
const FIXED_CONTINUE_SPLIT_PX = 204; // 176px main + 28px caret
const FIXED_TIER1_CHROME_PX = 248; // Search + 5 icon buttons + gaps
const FIXED_LOCATION_PILL_PX = 248;
const FIXED_BOOKMARKS_SLOT_PX = 132; // 4 x 30px + 3 x 4px
const FIXED_OPTION2_EVENT_SLOT_PX = 196;

export function estimateClusterWidths(step: HudStepState, option: HudOptionId): ClusterWidthEstimate {
  if (option === "option1") {
    // Tier 1: locked Date Box + locked Continue Split button.
    // Tier 2: locked bookmark track + locked Location pill (routine NEXT hidden; urgent NOW/MATCH overlays inside fixed badge rail or compact indicator without pushing Location).
    return {
      tier1RightWidthPx: FIXED_TIER1_CHROME_PX + FIXED_DATE_BOX_PX + FIXED_CONTINUE_SPLIT_PX,
      tier2RightWidthPx: FIXED_BOOKMARKS_SLOT_PX + 10 + FIXED_LOCATION_PILL_PX,
    };
  }

  if (option === "option2") {
    // Tier 1: identical fixed widths.
    // Tier 2: fixed bookmark track + fixed Location pill + fixed 196px Event Status slot (shows quiet "No events" when empty).
    return {
      tier1RightWidthPx: FIXED_TIER1_CHROME_PX + FIXED_DATE_BOX_PX + FIXED_CONTINUE_SPLIT_PX,
      tier2RightWidthPx: FIXED_BOOKMARKS_SLOT_PX + 10 + FIXED_LOCATION_PILL_PX + 8 + FIXED_OPTION2_EVENT_SLOT_PX,
    };
  }

  // "current": dynamic auto widths matching existing CSS
  const dateLine1W = Math.ceil(step.dateLabel.length * 7.2);
  const dateLine2W = Math.ceil((step.opponent.length + 1 + step.whenLabel.length) * 6.4);
  const dateBoxW = Math.max(dateLine1W, dateLine2W) + 52; // padding + season tag

  const continueW = step.busyLabel
    ? Math.max(132, Math.ceil(step.busyLabel.length * 8.2) + 28) + 28
    : Math.max(
        132,
        Math.ceil(step.continueLabel.length * 8.2) +
          (step.continueBadge ? Math.ceil(step.continueBadge.length * 6.8) + 18 : 0) +
          46,
      ) + 28;

  const bookmarksW = step.bookmarkCount * 30 + Math.max(0, step.bookmarkCount - 1) * 4;
  const locW = Math.ceil((step.locationPlace.length + step.locationTown.length + step.clock.length) * 6.8) + 56;
  const eventPillW =
    step.tier2EventKind === "none"
      ? 0
      : 8 +
        Math.ceil(
          ((step.tier2Kicker?.length ?? 0) +
            (step.rawCurrentTitle?.length ?? step.tier2Title?.length ?? 0) +
            (step.tier2Time?.length ?? 0)) *
            6.8,
        ) +
        42;

  return {
    tier1RightWidthPx: FIXED_TIER1_CHROME_PX + dateBoxW + continueW,
    tier2RightWidthPx: bookmarksW + 12 + locW + eventPillW,
  };
}

export interface StabilitySummary {
  tier1MaxShiftPx: number;
  tier2MaxShiftPx: number;
}

export function computeMaxHorizontalShift(
  option: HudOptionId,
  steps: readonly HudStepState[] = HUD_PREVIEW_STEPS,
): StabilitySummary {
  if (steps.length <= 1) return { tier1MaxShiftPx: 0, tier2MaxShiftPx: 0 };
  const widths = steps.map((s) => estimateClusterWidths(s, option));
  const t1Vals = widths.map((w) => w.tier1RightWidthPx);
  const t2Vals = widths.map((w) => w.tier2RightWidthPx);
  return {
    tier1MaxShiftPx: Math.max(...t1Vals) - Math.min(...t1Vals),
    tier2MaxShiftPx: Math.max(...t2Vals) - Math.min(...t2Vals),
  };
}
