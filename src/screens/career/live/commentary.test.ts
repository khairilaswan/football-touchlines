import assert from "node:assert/strict";
import test from "node:test";
import type { MatchEvent, Note } from "../../../types";
import { buildCommentary, type Who } from "./commentary";

const who: Who = {
  name: (id) => ({ 1: "Tim Iroegbunam", 2: "João Pedro", 3: "Estêvão", 4: "Ivor Pandur" }[id] ?? `Player ${id}`),
  short: (id) => ({ 1: "Iroegbunam", 2: "Pedro", 3: "Estêvão", 4: "Pandur" }[id] ?? `P${id}`),
  team: (t) => (t === 0 ? "Hull" : "Chelsea"),
  sideOf: (id) => (id === 1 || id === 4 ? 0 : 1),
};

test("penalty foul + red card suppresses stray Free kick and open-play shot templates on scored penalty", () => {
  const fps = 10;
  const notes: Note[] = [
    { minute: 2, stoppage: 0, frame: 120, team: 0, kind: { type: "foul", offender: 1, victim: 2 } },
    {
      minute: 2,
      stoppage: 0,
      frame: 120,
      team: 0,
      kind: { type: "tactical", text: "PENALTY & RED CARD! Tim Iroegbunam hauls down João Pedro denying a clear goalscoring opportunity with no attempt on the ball!" },
    },
    { minute: 2, stoppage: 0, frame: 120, team: 1, kind: { type: "penalty", taker: 3 } },
  ];
  const events: MatchEvent[] = [
    { minute: 2, stoppage: 0, frame: 120, team: 0, kind: { type: "red", player: 1 } },
    // Penalty kick struck at frame 180, crosses the line 8 frames (0.8s) later at frame 188.
    { minute: 3, stoppage: 0, frame: 180, team: 1, kind: { type: "shot", player: 3, on_target: true, xg: 0.76 } },
    { minute: 3, stoppage: 0, frame: 188, team: 1, kind: { type: "goal", scorer: 3, assist: null, penalty: true, own_goal: false } },
  ];

  const lines = buildCommentary(events, notes, [{ frame: 120, ball: [11, 34] }, { frame: 180, ball: [11, 34] }], fps, who, 105, 68);
  const allText = lines.map((l) => l.text).join("\n");

  assert.doesNotMatch(allText, /Free kick\./i, "penalty foul must not say Free kick.");
  assert.doesNotMatch(allText, /clean through|edge of the box/i, "scored penalty must not emit open-play shot template");
  assert.match(allText, /PENALTY & RED CARD!/);
  assert.match(allText, /GOAL!/);
});

test("missed or saved penalty kick uses spot-kick wording instead of clean-through edge-of-box template", () => {
  const fps = 10;
  const notes: Note[] = [
    { minute: 10, stoppage: 0, frame: 600, team: 0, kind: { type: "foul", offender: 1, victim: 2 } },
    { minute: 10, stoppage: 0, frame: 600, team: 1, kind: { type: "penalty", taker: 3 } },
  ];
  const events: MatchEvent[] = [
    { minute: 11, stoppage: 0, frame: 660, team: 1, kind: { type: "shot", player: 3, on_target: true, xg: 0.76 } },
    { minute: 11, stoppage: 0, frame: 666, team: 0, kind: { type: "save", keeper: 4 } },
  ];

  const lines = buildCommentary(events, notes, [{ frame: 600, ball: [11, 34] }, { frame: 660, ball: [11, 34] }], fps, who, 105, 68);
  const allText = lines.map((l) => l.text).join("\n");

  assert.doesNotMatch(allText, /Free kick\./i, "penalty box foul must not say Free kick.");
  assert.doesNotMatch(allText, /clean through|edge of the box/i, "saved penalty must not emit open-play shot copy");
  assert.match(allText, /spot|penalty/i);
});
