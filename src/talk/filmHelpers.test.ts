import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
  buildMediationReason,
  buildTelestratorFilmRef,
  buildTelestratorStarter,
  buildThumbnailGeometry,
  categoryBadge,
  credibilityMeter,
  formatCredibilityText,
  formatStaffByline,
  highlightsForPlayer,
  highlightToFilmRef,
  highlightToReplayWindow,
  hitTestSlot,
  isAttackingRight,
  minuteToReplayWindow,
  periodIndexAt,
  stripLeadingMinute,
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

  it("maps 1-indexed match minutes across halves and exact frames into bounded replay clip windows", () => {
    const periods = [
      { start_minute: 0, length_minutes: 45, frame: 0 },
      { start_minute: 45, length_minutes: 45, frame: 28000 },
    ];
    // 6th minute, 20s = 5m 20s elapsed (NOT 6m 20s which would show 7').
    const win1 = minuteToReplayWindow(periods, 10, 56000, 6, 20, 4, 5);
    assert.equal(win1.focusFrame, (5 * 60 + 20) * 10);
    assert.equal(win1.startFrame, win1.focusFrame - 40);
    assert.equal(win1.endFrame, win1.focusFrame + 50);

    // 45th minute still belongs to 1st half (start_minute 0), not 2nd half.
    const win45 = minuteToReplayWindow(periods, 10, 56000, 45, 10, 4, 5);
    assert.equal(win45.focusFrame, (44 * 60 + 10) * 10);

    // 49th minute = 3m elapsed into 2nd half (start_minute 45).
    const win2 = minuteToReplayWindow(periods, 10, 56000, 49, 0, 4, 5);
    assert.equal(win2.focusFrame, 28000 + 3 * 60 * 10);
    assert.ok(win2.startFrame < win2.focusFrame && win2.endFrame > win2.focusFrame);

    // Explicit engine frame takes priority over minute/second estimate.
    const exact = highlightToReplayWindow(periods, 10, 56000, { minute: 49, second: 0, frame: 29123 }, 4, 5);
    assert.equal(exact.focusFrame, 29123);
    assert.equal(exact.startFrame, 29083);
    assert.equal(exact.endFrame, 29173);

    // Strips redundant minute prefix cleanly.
    assert.equal(stripLeadingMinute("6' — Missed open run by Gusto", 6), "Missed open run by Gusto");
    assert.equal(stripLeadingMinute("Missed open run by Gusto", 6), "Missed open run by Gusto");
  });

  it("builds mini-pitch thumbnail geometry from explicit coordinates or fallback zones", () => {
    const withPos: TapeHighlight = {
      fixture_id: 55,
      minute: 15,
      second: 0,
      category: "missed_pass",
      verdict_tag: "CLEAR_MISS",
      actor_id: 10,
      actor_name: "Malo Gusto",
      target_id: 25,
      target_name: "Moisés Caicedo",
      title: "15' — Missed open run by Caicedo",
      detail: "Gusto passed while Caicedo had 5.0m of space on the right.",
      starter_question: "Why didn't you pass to Caicedo at minute 15?",
      severity: 2,
      can_mediate: true,
      actor_pos: [0.6, 0.3],
      target_pos: [0.8, 0.7],
      open_space_m: 5.0,
      action_kind: "pass",
    };
    const g1 = buildThumbnailGeometry(withPos);
    assert.ok(g1.actor.x > 50 && g1.actor.x < 95);
    assert.ok(g1.target && g1.target.x > g1.actor.x);
    assert.equal(g1.shotGoal, null);
    assert.equal(g1.openSpaceM, 5.0);

    const legacyShot: TapeHighlight = {
      ...withPos,
      category: "wasteful_shot",
      actor_pos: null,
      target_pos: null,
      action_kind: null,
    };
    const g2 = buildThumbnailGeometry(legacyShot);
    assert.ok(g2.shotGoal && g2.shotGoal.x === 96);
    assert.ok(g2.target !== null);

    assert.equal(formatCredibilityText("Unproven in the film room"), "Film credibility: Unproven in the film room");
  });

  it("maps credibility scores across all five visual meter tiers", () => {
    assert.deepEqual(credibilityMeter(-30, "Known to misread footage"), {
      tier: 0,
      tone: "bad",
      score: -30,
      label: "Film credibility: Known to misread footage",
    });
    assert.equal(credibilityMeter(-12, "Questioned on details").tier, 1);
    assert.equal(credibilityMeter(0, "Unproven in the film room").tier, 2);
    assert.equal(credibilityMeter(14, "Respected on tape").tier, 3);
    assert.equal(credibilityMeter(28, "Sharp eye for detail").tier, 4);
  });

  it("computes half-accurate attacking direction and flips thumbnail geometry 180° for right-to-left halves", () => {
    const periods = [
      { start_minute: 0, length_minutes: 45, frame: 0 },
      { start_minute: 45, length_minutes: 45, frame: 28000 },
    ];
    assert.equal(periodIndexAt(periods, 1000), 0);
    assert.equal(periodIndexAt(periods, 29000), 1);

    // Home attacks right in 1st half, left in 2nd half.
    assert.equal(isAttackingRight(true, periods, { minute: 12, frame: 6000 }), true);
    assert.equal(isAttackingRight(true, periods, { minute: 48, frame: 29500 }), false);
    // Away attacks left in 1st half, right in 2nd half.
    assert.equal(isAttackingRight(false, periods, { minute: 12, frame: 6000 }), false);
    assert.equal(isAttackingRight(false, periods, { minute: 48, frame: 29500 }), true);
    // Fallback without periods uses minute boundaries.
    assert.equal(isAttackingRight(true, undefined, { minute: 45, frame: null }), true);
    assert.equal(isAttackingRight(true, undefined, { minute: 46, frame: null }), false);

    const shot: TapeHighlight = {
      fixture_id: 55,
      minute: 48,
      second: 10,
      category: "wasteful_shot",
      verdict_tag: "CLEAR_MISS",
      actor_id: 18,
      actor_name: "Danny Welbeck",
      target_id: 25,
      target_name: "Moisés Caicedo",
      title: "Asst. Manager Parrilla suggests Welbeck shot instead of squaring to Caicedo in minute 48",
      detail: "Took a 0.04 xG shot while Caicedo was unmarked.",
      starter_question: "Asst. Manager Parrilla flagged this minute 48 clip.",
      severity: 2,
      can_mediate: true,
      actor_pos: [0.85, 0.80],
      target_pos: [0.80, 0.45],
      open_space_m: 12.1,
      action_kind: "shot",
      staff_role: "Asst. Manager",
      staff_name: "Parrilla",
    };

    const gRight = buildThumbnailGeometry(shot, true);
    const gLeft = buildThumbnailGeometry(shot, false);
    assert.equal(gRight.attacksRight, true);
    assert.equal(gLeft.attacksRight, false);
    assert.equal(gRight.shotGoal?.x, 96);
    assert.equal(gLeft.shotGoal?.x, 4);
    assert.ok(gRight.actor.x > 70 && gLeft.actor.x < 30);
    assert.ok(gRight.actor.y > 40 && gLeft.actor.y < 24);

    const lapse: TapeHighlight = {
      ...shot,
      category: "off_ball_lapse",
      target_id: null,
      target_name: null,
      target_pos: null,
      action_kind: "tracking",
      open_space_m: null,
    };
    const gLapse = buildThumbnailGeometry(lapse, false);
    assert.equal(gLapse.isOffBall, true);
    assert.equal(gLapse.shotGoal, null);

    assert.equal(formatStaffByline({ staff_role: "Asst. Manager", staff_name: "Parrilla" }), "Asst. Manager Parrilla");
    assert.equal(formatStaffByline({ staff_role: "Performance Analyst", staff_name: null }), "Performance Analyst");
    assert.equal(formatStaffByline({ staff_role: null, staff_name: null }), null);
  });
});
