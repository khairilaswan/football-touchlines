import assert from "node:assert/strict";
import test from "node:test";
import { applyLocationPreviewAction, createInitialLocationPreviewState } from "./locationPreviewData";

test("real travel advances clock, updates current venue, and refreshes people here", () => {
  const initial = createInitialLocationPreviewState();
  assert.equal(initial.view.now.place, "training_ground");
  assert.equal(initial.view.clock, "08:00");
  assert.equal(initial.view.here.length, 2);

  const atAcademy = applyLocationPreviewAction(initial, { kind: "go", place: "academy" });
  assert.equal(atAcademy.view.now.place, "academy");
  assert.equal(atAcademy.view.clock, "08:05");
  assert.equal(atAcademy.view.here.length, 3);
  assert.ok(atAcademy.notice?.includes("Youth academy"));
});

test("handing over a scheduled meeting marks it done with a readable report and clears coming_up", () => {
  const initial = createInitialLocationPreviewState();
  const after = applyLocationPreviewAction(initial, { kind: "handOver", entryId: 2 });
  const meeting = after.view.today.find((e) => e.id === 2);
  assert.equal(meeting?.status, "done");
  assert.ok(meeting?.report);
  assert.equal(after.view.coming_up, null);
});

test("inviting a candidate brings them into Here With You and advances clock by 10 min", () => {
  const initial = createInitialLocationPreviewState();
  const candidate = initial.candidates.find((c) => c.name === "Bryce Cavanagh");
  assert.ok(candidate);

  const after = applyLocationPreviewAction(initial, {
    kind: "summon",
    who: candidate.who,
    place: "training_ground",
  });
  assert.equal(after.view.clock, "08:10");
  assert.ok(after.view.here.some((p) => p.name === "Bryce Cavanagh"));
});

test("owner arrives at training ground during morning training with a VIP alert, and routes to club office on rest days (Option A)", () => {
  const trainingDay = createInitialLocationPreviewState({ restDay: false });
  assert.equal(trainingDay.view.vip_arrivals?.length ?? 0, 0);

  const at0900 = applyLocationPreviewAction(trainingDay, { kind: "wait", minutes: 60 });
  const at0930 = applyLocationPreviewAction(at0900, { kind: "wait", minutes: 30 });
  assert.equal(at0930.view.clock, "09:30");
  const ownerHere = at0930.view.here.find((p) => p.who.kind === "owner");
  assert.ok(ownerHere, "Owner should arrive at training ground during active morning training");
  assert.equal(ownerHere.doing, "Watching training closely");
  assert.equal(at0930.view.vip_arrivals?.length, 1);
  assert.equal(at0930.view.vip_arrivals?.[0].place, "training_ground");
  assert.equal(at0930.view.vip_arrivals?.[0].same_place, true);

  const restDay = createInitialLocationPreviewState({ restDay: true });
  const rest0930 = applyLocationPreviewAction(
    applyLocationPreviewAction(restDay, { kind: "wait", minutes: 60 }),
    { kind: "wait", minutes: 30 },
  );
  assert.equal(rest0930.view.here.some((p) => p.who.kind === "owner"), false, "Owner must not watch training on a rest day");
  assert.equal(rest0930.view.vip_arrivals?.length, 1);
  assert.equal(rest0930.view.vip_arrivals?.[0].place, "office");
  assert.equal(rest0930.view.vip_arrivals?.[0].doing, "Visiting the club office");
  const assistant = rest0930.view.here.find((p) => p.who.kind === "staff" && p.who.id === 102);
  assert.ok(assistant?.doing.toLowerCase().includes("rest day"));
});
