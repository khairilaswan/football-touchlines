export type BottomRightItemKind =
  | "step_note"
  | "tour"
  | "vip"
  | "incoming_call"
  | "phone_fab";

export interface StackLayoutItem {
  id: string;
  kind: BottomRightItemKind;
  height: number;
}

export interface StackedRect {
  id: string;
  kind: BottomRightItemKind;
  bottom: number;
  top: number;
}

/**
 * Priority order from top of the bottom-right flex stack to bottom anchor:
 * general info toast -> tour card -> VIP arrival -> incoming call -> Phone FAB.
 */
export const STACK_TOP_TO_BOTTOM_ORDER: Record<BottomRightItemKind, number> = {
  step_note: 10,
  tour: 20,
  vip: 30,
  incoming_call: 40,
  phone_fab: 50,
};

export function orderBottomRightItems<T extends { kind: BottomRightItemKind }>(items: readonly T[]): T[] {
  return [...items].sort(
    (a, b) => STACK_TOP_TO_BOTTOM_ORDER[a.kind] - STACK_TOP_TO_BOTTOM_ORDER[b.kind],
  );
}

/**
 * Computes vertical non-overlapping bounds (distance from viewport bottom) for
 * a unified bottom-right flex-column stack with fixed gap.
 */
export function computeUnifiedStackRects(
  items: readonly StackLayoutItem[],
  baseBottom = 50,
  gap = 10,
): StackedRect[] {
  const ordered = orderBottomRightItems(items);
  // Bottom-most item sits at `baseBottom`; each earlier item stacks above it.
  const rects: StackedRect[] = [];
  let cursor = baseBottom;
  for (let i = ordered.length - 1; i >= 0; i--) {
    const item = ordered[i];
    const bottom = cursor;
    const top = bottom + item.height;
    rects.unshift({ id: item.id, kind: item.kind, bottom, top });
    cursor = top + gap;
  }
  return rects;
}

export function hasAnyVerticalOverlap(rects: readonly StackedRect[]): boolean {
  for (let i = 0; i < rects.length; i++) {
    for (let j = i + 1; j < rects.length; j++) {
      const a = rects[i];
      const b = rects[j];
      if (a.bottom < b.top && b.bottom < a.top) {
        return true;
      }
    }
  }
  return false;
}
