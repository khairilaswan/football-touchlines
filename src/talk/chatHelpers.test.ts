import test from "node:test";
import assert from "node:assert/strict";
import { pressSuggestionsFor, userAvatarLabel } from "./chatHelpers";
import type { Presser, SuggestedReply } from "../types";

test("userAvatarLabel extracts manager initials and falls back cleanly to You", () => {
  assert.deepEqual(userAvatarLabel("Alex Ferguson"), { text: "AF", isInitials: true, title: "Alex Ferguson" });
  assert.deepEqual(userAvatarLabel("Pep"), { text: "P", isInitials: true, title: "Pep" });
  assert.deepEqual(userAvatarLabel("  "), { text: "You", isInitials: false, title: "You" });
  assert.deepEqual(userAvatarLabel(null), { text: "You", isInitials: false, title: "You" });
  assert.deepEqual(userAvatarLabel("You"), { text: "You", isInitials: false, title: "You" });
});

test("pressSuggestionsFor replaces legacy post-match platitudes during pre-match tactical questions", () => {
  const legacyGeneric: SuggestedReply[] = [
    { tone: "encouraging", text: "I'm proud of the lads' effort and the fans were brilliant as always." },
    { tone: "passionate", text: "We showed real fight out there and we're ready to take on anyone!" },
  ];

  const preMatchTactics = {
    occasion: "Pre-match",
    current: { angle: "tactics", text: "Is there anything you want to change in the way the side plays?" },
  } as unknown as Presser;

  const suggestions = pressSuggestionsFor(preMatchTactics, legacyGeneric);
  assert.ok(suggestions.length >= 3);
  assert.ok(suggestions.every((s) => !s.text.includes("proud of the lads' effort")));
  assert.ok(suggestions.some((s) => s.text.toLowerCase().includes("tactical") || s.text.toLowerCase().includes("shape")));
});

test("pressSuggestionsFor keeps tailored server suggestions when already angle-specific", () => {
  const custom: SuggestedReply[] = [
    { tone: "calm", text: "We will rotate two midfielders for Burnley." },
  ];
  const preMatchFixture = {
    occasion: "Pre-match",
    current: { angle: "fixture", text: "Burnley in a friendly. What are you expecting?" },
  } as unknown as Presser;

  assert.deepEqual(pressSuggestionsFor(preMatchFixture, custom), custom);
});
