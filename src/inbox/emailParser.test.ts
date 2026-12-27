import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { buildEmailDocument } from "./emailParser";
import type { EmailTrainingReviewBlock, InboxItem } from "./types";

function makeItem(overrides: Partial<InboxItem>): InboxItem {
  return {
    key: "m1",
    kind: "message",
    category: "squad",
    date: "2026-07-02",
    due: null,
    days_left: null,
    from: "Sebastián Parrilla · Assistant Manager",
    subject: "Training Week In Review - Chelsea",
    body: "",
    read: false,
    flagged: false,
    archived: false,
    urgent: false,
    screen: "training",
    action: null,
    message_id: 1,
    ...overrides,
  };
}

describe("buildEmailDocument — Training Week In Review", () => {
  it("parses structured [TRAINING_REVIEW] payload into a training_review block and hides generic primary CTA", () => {
    const item = makeItem({
      key: "m120",
      body:
        "I have compiled a report on this week's training.\n\n[TRAINING_REVIEW]\n" +
        "squad_key: first_team\n" +
        "squad_title: Chelsea\n" +
        "sessions: General=2, Match Preparation=1, Set Pieces=2, Physical=1, Match Focus=2\n" +
        "intensity_level: Medium\n" +
        "intensity_score: 58\n" +
        "intensity_note: Solid weekly load.\n" +
        "avg_rating: 8.25\n" +
        "performance_note: Strong week on the grass.\n" +
        "best: 101|Cole Palmer|8.80|0.45;102|Moisés Caicedo|8.50|0.20\n" +
        "worst: 104|Pedro Neto|7.00|-0.35\n" +
        "familiarity_pct: 84\n" +
        "familiarity_sessions: 3\n" +
        "familiarity_note: Good tactical cohesion.\n" +
        "gains: Cole Palmer (+1 Vision)\n" +
        "injuries: none\n" +
        "[/TRAINING_REVIEW]",
    });

    const doc = buildEmailDocument(item);
    assert.equal(doc.templateId, "training_review");
    assert.equal(doc.hidePrimaryScreenCta, true);
    assert.equal(doc.blocks.length, 1);

    const block = doc.blocks[0] as EmailTrainingReviewBlock;
    assert.equal(block.type, "training_review");
    assert.equal(block.squadKey, "first_team");
    assert.equal(block.squadTitle, "Chelsea");
    assert.equal(block.sessions.length, 5);
    assert.equal(block.sessions.reduce((s, x) => s + x.count, 0), 8);
    assert.equal(block.intensityLevel, "Medium");
    assert.equal(block.intensityScore, 58);
    assert.equal(block.avgRating, 8.25);
    assert.equal(block.best.length, 2);
    assert.equal(block.best[0]?.name, "Cole Palmer");
    assert.equal(block.best[0]?.delta, 0.45);
    assert.equal(block.worst.length, 1);
    assert.equal(block.worst[0]?.name, "Pedro Neto");
    assert.equal(block.familiarityPct, 84);
    assert.deepEqual(block.gains, ["Cole Palmer (+1 Vision)"]);
    assert.deepEqual(block.injuries, []);
  });
});

describe("buildEmailDocument — Staff Proposal (duty{id})", () => {
  it("hides redundant 'Approve or turn down' primary CTA while keeping inline Approve & Decline actions", () => {
    const item = makeItem({
      key: "duty1",
      kind: "decision",
      category: "staff",
      from: "Austin MacPhee",
      subject: "For your approval: Help Geovany Quenda and his family settle",
      body: "Geovany Quenda moved from abroad 109 days ago. A family liaison helps him feel at home.",
      screen: "duties",
      action: "Approve or turn down",
      message_id: null,
      player_id: 109,
    });

    const doc = buildEmailDocument(item);
    assert.equal(doc.hidePrimaryScreenCta, true);
    const labels = doc.inlineActions.map((a) => a.label);
    assert.ok(labels.includes("Approve Proposal"));
    assert.ok(labels.includes("Decline"));
  });
});
