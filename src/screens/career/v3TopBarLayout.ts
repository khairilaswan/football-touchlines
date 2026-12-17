export interface TopBarOverflowOptions {
  /** Flex gap in pixels between adjacent pillar items. */
  itemGap?: number;
  /** Reserved pixel width for the "More ▾" overflow trigger button. */
  moreButtonWidth?: number;
  /** Minimum number of pillars kept directly visible when at least one pillar exists. */
  minVisible?: number;
}

/** Logical topbar width below which secondary utility icons fold into the compact Tools menu. */
export const COMPACT_TOOLS_BREAKPOINT = 1600;

/** Extra horizontal safety margin between the primary navigation and right-side toolbar. */
export const TOPBAR_SAFETY_GAP = 16;

/** Returns true when secondary utility icons (Saved Games, Image Studio, AI) should fold into the compact menu. */
export function shouldCompactUtilityTools(topbarWidth: number, threshold = COMPACT_TOOLS_BREAKPOINT): boolean {
  if (!Number.isFinite(topbarWidth) || topbarWidth <= 0) return false;
  return topbarWidth < threshold;
}

/** Conservative fallback width estimate (in CSS px) for a pillar button before it has been measured in the DOM. */
export function estimatePillarWidth(label: string, badgeCount: number, compactStyle: boolean): number {
  const charWidth = compactStyle ? 7.6 : 8.4;
  const baseChrome = compactStyle ? 30 : 38;
  const badgeWidth = badgeCount > 0 ? (badgeCount >= 10 ? 28 : 22) : 0;
  return Math.ceil(label.length * charWidth + baseChrome + badgeWidth);
}

/**
 * Computes how many leading navigation pillars fit inside `availableWidth` without colliding
 * with right-hand controls. If all pillars fit, returns `itemWidths.length` (no "More" menu needed).
 * Otherwise reserves space for the "More ▾" trigger so the last visible pillar + "More ▾" stay strictly within budget.
 */
export function computeVisiblePillarCount(
  availableWidth: number,
  itemWidths: readonly number[],
  options: TopBarOverflowOptions = {},
): number {
  const count = itemWidths.length;
  if (count === 0) return 0;

  const itemGap = options.itemGap ?? 2;
  const moreButtonWidth = options.moreButtonWidth ?? 82;
  const minVisible = Math.max(0, Math.min(count, options.minVisible ?? 1));

  if (!Number.isFinite(availableWidth) || availableWidth <= 0) {
    return minVisible;
  }

  let totalAll = 0;
  for (let i = 0; i < count; i++) {
    totalAll += Math.max(0, itemWidths[i]);
    if (i > 0) totalAll += itemGap;
  }
  if (totalAll <= availableWidth) {
    return count;
  }

  // Reserve room for the trailing "More ▾" button and its preceding gap.
  const budget = availableWidth - moreButtonWidth - itemGap;
  if (budget <= 0) {
    return minVisible;
  }

  let used = 0;
  let visible = 0;
  for (let i = 0; i < count; i++) {
    const needed = Math.max(0, itemWidths[i]) + (i > 0 ? itemGap : 0);
    if (used + needed <= budget) {
      used += needed;
      visible++;
    } else {
      break;
    }
  }

  // If even 1 pillar + More would fit, respect minVisible (never collapse everything if minVisible >= 1).
  return Math.max(minVisible, Math.min(count - 1, visible));
}

/** Conservative width estimate (in CSS px) for a Tier-2 sub-nav link before DOM measurement. */
export function estimateSubLinkWidth(label: string, badgeCount = 0): number {
  const charWidth = 7.2;
  const paddingX = 20;
  const badgeWidth = badgeCount > 0 ? (badgeCount >= 10 ? 26 : 20) : 0;
  return Math.ceil(label.length * charWidth + paddingX + badgeWidth);
}

/**
 * Computes how many Tier-2 sub-bar links fit cleanly inside `availableWidth` without clipping.
 * Overflowing items move into a "More ▾" dropdown menu.
 */
export function computeVisibleSubLinkCount(
  availableWidth: number,
  itemWidths: readonly number[],
  options: TopBarOverflowOptions = {},
): number {
  return computeVisiblePillarCount(availableWidth, itemWidths, {
    itemGap: options.itemGap ?? 2,
    moreButtonWidth: options.moreButtonWidth ?? 74,
    minVisible: options.minVisible ?? 2,
  });
}

/**
 * Hides any quick-access bookmark whose destination already belongs to the currently active
 * navigation pillar (prevents redundant labels like triple "Competitions" in Tier-2).
 */
export function filterQuickBookmarks<T extends { key: string }>(
  bookmarks: readonly T[],
  activePillarKeys: ReadonlySet<string>,
): T[] {
  return bookmarks.filter((bm) => !activePillarKeys.has(bm.key));
}

