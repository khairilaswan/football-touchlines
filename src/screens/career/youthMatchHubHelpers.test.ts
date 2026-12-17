import test from "node:test";
import assert from "node:assert/strict";
import { buildYouthMatchHubModel, findYouthCompForTeam } from "./youthMatchHubHelpers";
import { SAMPLE_YOUTH_COMPS_HUB } from "./ft10PreviewData";

test("findYouthCompForTeam selects U21 vs U18 competitions accurately", () => {
  const u21 = findYouthCompForTeam(SAMPLE_YOUTH_COMPS_HUB, "reserve");
  const u18 = findYouthCompForTeam(SAMPLE_YOUTH_COMPS_HUB, "youth");
  assert.ok(u21, "expected a U21 competition");
  assert.ok(u18, "expected a U18 competition");
  assert.match(u21.age, /21|23/i);
  assert.match(u18.age, /18|19/i);
  assert.notEqual(u21.id, u18.id);
});

test("buildYouthMatchHubModel extracts standing, next match hero, recent results, and top performers", () => {
  const model = buildYouthMatchHubModel(SAMPLE_YOUTH_COMPS_HUB, "reserve");
  assert.ok(model.comp);
  assert.ok(model.group);
  assert.ok(model.standing?.is_mine);
  assert.ok(model.nextMatch, "expected an upcoming next match hero");
  assert.ok(model.upcoming.length >= 1);
  assert.ok(model.recent.length >= 1);
  assert.ok(["W", "D", "L"].includes(model.recent[0].outcome));
  assert.ok(model.topPerformers.length >= 1);
  // Top performers sorted descending by avg_rating
  if (model.topPerformers.length >= 2) {
    assert.ok((model.topPerformers[0].avg_rating ?? 0) >= (model.topPerformers[1].avg_rating ?? 0));
  }
});

test("buildYouthMatchHubModel handles null hub gracefully", () => {
  const empty = buildYouthMatchHubModel(null, "youth");
  assert.equal(empty.comp, null);
  assert.equal(empty.standing, null);
  assert.equal(empty.nextMatch, null);
  assert.deepEqual(empty.upcoming, []);
  assert.deepEqual(empty.recent, []);
  assert.deepEqual(empty.topPerformers, []);
});
