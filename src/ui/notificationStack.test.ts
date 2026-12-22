import test from "node:test";
import assert from "node:assert/strict";
import {
  computeUnifiedStackRects,
  hasAnyVerticalOverlap,
  orderBottomRightItems,
} from "./notificationStack";

test("orders notifications so urgent incoming call sits directly above Phone FAB and VIP above it", () => {
  const ordered = orderBottomRightItems([
    { id: "phone", kind: "phone_fab" as const },
    { id: "vip", kind: "vip" as const },
    { id: "call", kind: "incoming_call" as const },
    { id: "note", kind: "step_note" as const },
  ]);
  assert.deepEqual(
    ordered.map((x) => x.id),
    ["note", "vip", "call", "phone"],
  );
});

test("unified stack computes strictly non-overlapping bounds for simultaneous VIP, incoming call, step note, and Phone FAB", () => {
  const rects = computeUnifiedStackRects(
    [
      { id: "note", kind: "step_note", height: 64 },
      { id: "vip", kind: "vip", height: 112 },
      { id: "call", kind: "incoming_call", height: 136 },
      { id: "phone", kind: "phone_fab", height: 40 },
    ],
    50,
    10,
  );
  assert.equal(hasAnyVerticalOverlap(rects), false);
  const byId = new Map(rects.map((r) => [r.id, r]));
  assert.equal(byId.get("phone")?.bottom, 50);
  assert.equal(byId.get("call")?.bottom, 100);
  assert.equal(byId.get("vip")?.bottom, 246);
  assert.equal(byId.get("note")?.bottom, 368);
});
