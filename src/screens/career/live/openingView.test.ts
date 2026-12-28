import assert from "node:assert/strict";
import test from "node:test";
import { openingView, savedView, shortOfMemory } from "./openingView";

test("a player who never picked a view starts in 3D, unless there is no graphics card", () => {
  assert.equal(openingView(null, () => false), "director");
  assert.equal(openingView(null, () => true), "flat");
  assert.equal(openingView("an old camera", () => false), "director");
});

test("a saved view always wins, without testing the graphics card", () => {
  const never = () => assert.fail("tested the graphics card");
  assert.equal(openingView("flat", never), "flat");
  assert.equal(openingView("managerPov", never), "managerPov");
  assert.equal(savedView(""), null);
  assert.equal(savedView("toString"), null);
});

test("the match lab still starts in 2D", () => {
  assert.equal(
    openingView(null, () => assert.fail("tested the graphics card"), "flat"),
    "flat",
  );
});

test("only a small PC held to Low detail counts as short of memory", () => {
  assert.equal(shortOfMemory({ profile: "compact", quality: "low" }), true);
  assert.equal(shortOfMemory({ profile: "compact", quality: "medium" }), false);
  assert.equal(shortOfMemory({ profile: "balanced", quality: "low" }), false);
  assert.equal(shortOfMemory({ profile: "custom", quality: "manual" }), false);
  assert.equal(shortOfMemory(null), false);
  assert.equal(shortOfMemory(undefined), false);
});
