import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
  buildMediationReason,
  buildTelestratorFilmRef,
  buildTelestratorStarter,
  categoryBadge,
  highlightsForPlayer,
  highlightToFilmRef,
  hitTestSlot,
  type TelestratorDot,
} from "./filmHelpers";
import type { MatchFilmView, TapeHighlight } from "../types";

describe("filmHelpers", () => {
  it("hitTestSlot selects nearest dot and prefers user club on near-overlap", () => {
    const dots: TelestratorDot[] = [
      { slot: 14, x: 100, y: 100, info: { slot: 14, id: 201, name: "Away Def", number: 5, us: false } },
      { slot: 7, x: 101, y: 100, info: { slot: 7, id: 101, name: "Carlos Sanchez", number: 7, us: true } },
    ];
    const hit = hitTestSlot(100, 100, dots, 16);
    assert.equal(hit?.info.id, 101);
    assert.equal(hitTestSlot(200, 200, dots, 16), null);
  });

  it("builds natural starter prompts and FilmMomentRef for single and paired selections", () => {
    const single = {
      fixtureId: 9,
      minute: 16,
      label: "Big chance missed",
      actorSlot: 9,
      actorId: 10,
      actorName: "Marcus Bell",
    };
    assert.match(buildTelestratorStarter(single), /minute 16/i);

    const paired = {
      ...single,
      targetSlot: 7,
      targetId: 12,
      targetName: "Carlos Sanchez",
    };
    const starter = buildTelestratorStarter(paired);
    assert.match(starter, /Sanchez/);
    assert.match(starter, /minute 16/);

    const ref = buildTelestratorFilmRef(paired);
    assert.equal(ref.fixture_id, 9);
    assert.equal(ref.minute, 16);
    assert.equal(ref.actor_id, 10);
    assert.equal(ref.target_id, 12);
    assert.match(ref.summary ?? "", /Bell → Sanchez/);
  });

  it("converts highlights, mediation reasons, and player filters cleanly", () => {
    const h1: TapeHighlight = {
      fixture_id: 55,
      minute: 16,
      second: 24,
      category: "wasteful_shot",
      verdict_tag: "CLEAR_MISS",
      actor_id: 10,
      actor_name: "Marcus Bell",
      target_id: 12,
      target_name: "Carlos Sanchez",
      title: "16' — Bell shot instead of squaring to Sanchez",
      detail: "Took a 0.06 xG shot while Sanchez was unmarked.",
      starter_question: "Why did you shoot at minute 16?",
      severity: 3,
      can_mediate: true,
    };
    const h2: TapeHighlight = {
      ...h1,
      minute: 62,
      category: "standout_play",
      actor_id: 20,
      actor_name: "Liam Cole",
      target_id: null,
      target_name: null,
      can_mediate: false,
    };

    assert.equal(highlightToFilmRef(h1).minute, 16);
    assert.equal(categoryBadge("wasteful_shot").tone, "bad");
    assert.equal(categoryBadge("standout_play").tone, "good");
    assert.match(buildMediationReason("Marcus Bell", "Carlos Sanchez", 16), /16'/);

    const film: MatchFilmView = {
      fixture_id: 55,
      opponent: "Rivals FC",
      score: "1-1",
      has_film_data: true,
      manager_credibility: 12,
      credibility_label: "Respected on tape",
      highlights: [h1, h2],
      slot_players: [],
      active_imprints: [],
    };
    assert.equal(highlightsForPlayer(film, 12).length, 1);
    assert.equal(highlightsForPlayer(film, 999).length, 2);
  });
});
