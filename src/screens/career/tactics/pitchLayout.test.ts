import test from "node:test";
import assert from "node:assert/strict";
import type { Position, Slot } from "../../../types";
import { resolvePitchTokenPositions } from "./pitchLayout";
import { PITCH_SPOTS } from "../../../ui/pitchSpots";

const s = (position: Position, x: number, y: number): Slot => ({ position, x, y });

// Mirror of Rust `snap_to_spots` in crates/fsw-core/src/tactics.rs so we test the EXACT coordinates the live engine sends.
function snapToSpots(slots: Slot[]): Slot[] {
  const dist = (ax: number, ay: number, bx: number, by: number) =>
    Math.hypot((ax - bx) / 0.82, ay - by);
  const taken = new Array(PITCH_SPOTS.length).fill(false);
  return slots.map((slot) => {
    let bestIdx = -1;
    let bestDist = Infinity;
    for (let i = 0; i < PITCH_SPOTS.length; i++) {
      const p = PITCH_SPOTS[i];
      if (p.position !== slot.position || taken[i]) continue;
      const d = dist(p.x, p.y, slot.x, slot.y);
      if (d < bestDist) {
        bestDist = d;
        bestIdx = i;
      }
    }
    if (bestIdx >= 0) {
      taken[bestIdx] = true;
      return { ...slot, x: PITCH_SPOTS[bestIdx].x, y: PITCH_SPOTS[bestIdx].y };
    }
    return slot;
  });
}

const GK_SLOT = s("GK", 0.04, 0.5);
const BACK_FOUR = [s("LB", 0.22, 0.12), s("CB", 0.2, 0.38), s("CB", 0.2, 0.62), s("RB", 0.22, 0.88)];

const ALL_FORMATIONS: Record<string, Slot[]> = {
  "4-4-2": snapToSpots([GK_SLOT, ...BACK_FOUR, s("LW", 0.45, 0.12), s("CM", 0.42, 0.38), s("CM", 0.42, 0.62), s("RW", 0.45, 0.88), s("ST", 0.66, 0.4), s("ST", 0.66, 0.6)]),
  "4-3-3": snapToSpots([GK_SLOT, ...BACK_FOUR, s("DM", 0.33, 0.5), s("CM", 0.43, 0.32), s("CM", 0.43, 0.68), s("LW", 0.62, 0.15), s("ST", 0.68, 0.5), s("RW", 0.62, 0.85)]),
  "4-2-3-1": snapToSpots([GK_SLOT, ...BACK_FOUR, s("DM", 0.34, 0.38), s("DM", 0.34, 0.62), s("LW", 0.56, 0.15), s("AM", 0.55, 0.5), s("RW", 0.56, 0.85), s("ST", 0.68, 0.5)]),
  "4-1-4-1": snapToSpots([GK_SLOT, ...BACK_FOUR, s("DM", 0.33, 0.5), s("LW", 0.47, 0.12), s("CM", 0.45, 0.38), s("CM", 0.45, 0.62), s("RW", 0.47, 0.88), s("ST", 0.67, 0.5)]),
  "3-5-2": snapToSpots([GK_SLOT, s("CB", 0.2, 0.28), s("CB", 0.19, 0.5), s("CB", 0.2, 0.72), s("LB", 0.4, 0.08), s("DM", 0.34, 0.5), s("CM", 0.43, 0.33), s("CM", 0.43, 0.67), s("RB", 0.4, 0.92), s("ST", 0.66, 0.4), s("ST", 0.66, 0.6)]),
  "3-4-3": snapToSpots([GK_SLOT, s("CB", 0.2, 0.28), s("CB", 0.19, 0.5), s("CB", 0.2, 0.72), s("LB", 0.4, 0.1), s("CM", 0.4, 0.38), s("CM", 0.4, 0.62), s("RB", 0.4, 0.9), s("LW", 0.62, 0.18), s("ST", 0.68, 0.5), s("RW", 0.62, 0.82)]),
  "5-3-2": snapToSpots([GK_SLOT, s("LB", 0.26, 0.08), s("CB", 0.19, 0.3), s("CB", 0.18, 0.5), s("CB", 0.19, 0.7), s("RB", 0.26, 0.92), s("CM", 0.4, 0.3), s("DM", 0.36, 0.5), s("CM", 0.4, 0.7), s("ST", 0.64, 0.4), s("ST", 0.64, 0.6)]),
  "4-4-1-1": snapToSpots([GK_SLOT, ...BACK_FOUR, s("LW", 0.45, 0.12), s("CM", 0.42, 0.38), s("CM", 0.42, 0.62), s("RW", 0.45, 0.88), s("AM", 0.56, 0.5), s("ST", 0.68, 0.5)]),
  "4-3-1-2": snapToSpots([GK_SLOT, ...BACK_FOUR, s("DM", 0.33, 0.5), s("CM", 0.42, 0.3), s("CM", 0.42, 0.7), s("AM", 0.55, 0.5), s("ST", 0.67, 0.4), s("ST", 0.67, 0.6)]),
  "4-2-4": snapToSpots([GK_SLOT, ...BACK_FOUR, s("CM", 0.42, 0.35), s("CM", 0.42, 0.65), s("LW", 0.6, 0.12), s("ST", 0.69, 0.38), s("ST", 0.69, 0.62), s("RW", 0.6, 0.88)]),
  "3-4-2-1": snapToSpots([GK_SLOT, s("CB", 0.2, 0.3), s("CB", 0.2, 0.5), s("CB", 0.2, 0.7), s("LB", 0.36, 0.1), s("CM", 0.42, 0.35), s("CM", 0.42, 0.65), s("RB", 0.36, 0.9), s("AM", 0.55, 0.32), s("AM", 0.55, 0.68), s("ST", 0.72, 0.5)]),
  "5-4-1": snapToSpots([GK_SLOT, s("LB", 0.26, 0.1), s("CB", 0.2, 0.3), s("CB", 0.2, 0.5), s("CB", 0.2, 0.7), s("RB", 0.26, 0.9), s("LW", 0.46, 0.12), s("CM", 0.43, 0.35), s("CM", 0.43, 0.65), s("RW", 0.46, 0.88), s("ST", 0.7, 0.5)]),
  "4-5-1": snapToSpots([GK_SLOT, ...BACK_FOUR, s("LW", 0.45, 0.1), s("CM", 0.43, 0.3), s("CM", 0.43, 0.5), s("CM", 0.43, 0.7), s("RW", 0.45, 0.9), s("ST", 0.72, 0.5)]),
  "4-1-2-1-2": snapToSpots([GK_SLOT, ...BACK_FOUR, s("DM", 0.33, 0.5), s("CM", 0.43, 0.3), s("CM", 0.43, 0.7), s("AM", 0.54, 0.5), s("ST", 0.69, 0.38), s("ST", 0.69, 0.62)]),
  "3-4-1-2": snapToSpots([GK_SLOT, s("CB", 0.2, 0.3), s("CB", 0.2, 0.5), s("CB", 0.2, 0.7), s("LB", 0.36, 0.1), s("CM", 0.43, 0.35), s("CM", 0.43, 0.65), s("RB", 0.36, 0.9), s("AM", 0.54, 0.5), s("ST", 0.69, 0.38), s("ST", 0.69, 0.62)]),
};

function assertNoOverlaps(
  label: string,
  boxes: { left: number; top: number; right: number; bottom: number }[],
  width: number,
  height: number,
) {
  for (let i = 0; i < boxes.length; i++) {
    const b = boxes[i];
    assert.ok(b.left >= -0.5, `${label} slot ${i} clips left (${b.left})`);
    assert.ok(b.right <= width + 0.5, `${label} slot ${i} clips right (${b.right} > ${width})`);
    assert.ok(b.top >= -0.5, `${label} slot ${i} clips top (${b.top})`);
    assert.ok(b.bottom <= height + 0.5, `${label} slot ${i} clips bottom (${b.bottom} > ${height})`);
  }

  for (let i = 0; i < boxes.length; i++) {
    for (let j = i + 1; j < boxes.length; j++) {
      const a = boxes[i];
      const b = boxes[j];
      const overlapX = Math.min(a.right, b.right) - Math.max(a.left, b.left);
      const overlapY = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top);
      assert.ok(
        !(overlapX > 0.5 && overlapY > 0.5),
        `${label}: slots ${i} and ${j} overlap by ${overlapX.toFixed(1)}x${overlapY.toFixed(1)}px`,
      );
    }
  }
}

test("all 15 Rust formations resolve with zero overlap across standard and compact pitch sizes", () => {
  const sizes: [string, number, number][] = [
    ["1920x1080 pitch", 760, 740],
    ["1440x900 pitch", 620, 580],
    ["1280x720 pitch", 480, 460],
  ];

  for (const [sizeName, width, height] of sizes) {
    for (const [formation, slots] of Object.entries(ALL_FORMATIONS)) {
      const resolved = resolvePitchTokenPositions(slots, { width, height });
      assert.equal(resolved.positions.length, 11);
      assertNoOverlaps(`${formation} @ ${sizeName}`, resolved.boxes, width, height);
    }
  }
});

test("3-5-2 keeps DM clearly above middle CB and keeps GK anchored at bottom", () => {
  const slots = ALL_FORMATIONS["3-5-2"];
  const { positions, boxes } = resolvePitchTokenPositions(slots, { width: 620, height: 580 });
  const gkIdx = 0;
  const midCbIdx = 2; // CB at (0.20, 0.50)
  const dmIdx = 5; // CDM at (0.33, 0.50)

  assert.ok(boxes[dmIdx].bottom < boxes[midCbIdx].top, "DM bottom should sit clearly above middle CB top");
  assert.ok(boxes[midCbIdx].bottom < boxes[gkIdx].top, "Middle CB bottom should sit clearly above GK top");
  assert.ok(positions[gkIdx].top > 85, `GK should remain near bottom goal line (got ${positions[gkIdx].top.toFixed(1)}%)`);
});

test("mismatch extra height on DM/CB still resolves without overlap", () => {
  const slots = ALL_FORMATIONS["3-5-2"];
  const extraHeights = slots.map((_, idx) => (idx === 2 || idx === 5 ? 18 : 0));
  const resolved = resolvePitchTokenPositions(slots, {
    width: 620,
    height: 560,
    extraHeights,
  });
  assertNoOverlaps("3-5-2 with mismatch badges", resolved.boxes, 620, 560);
});
