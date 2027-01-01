import test from "node:test";
import assert from "node:assert/strict";
import {
  defaultAttireForWho,
  describeSuggestedTactic,
  humanizeSnakeTokens,
  matchingPeople,
  pressSuggestionsFor,
  resolveAvatarSource,
  resolveTurnSpeakerName,
  shouldShowSpeakerLabel,
  userAvatarLabel,
} from "./chatHelpers";
import type { Presser, SuggestedReply } from "../types";

test("userAvatarLabel extracts manager initials and falls back cleanly to You", () => {
  assert.deepEqual(userAvatarLabel("Alex Ferguson"), { text: "AF", isInitials: true, title: "Alex Ferguson" });
  assert.deepEqual(userAvatarLabel("Pep"), { text: "P", isInitials: true, title: "Pep" });
  assert.deepEqual(userAvatarLabel("  "), { text: "You", isInitials: false, title: "You" });
  assert.deepEqual(userAvatarLabel(null), { text: "You", isInitials: false, title: "You" });
  assert.deepEqual(userAvatarLabel("You"), { text: "You", isInitials: false, title: "You" });
});

test("resolveAvatarSource prioritizes Image Studio art, then procedural Face, then initials only when unknown", () => {
  assert.equal(resolveAvatarSource({ studioUrl: "asset://studio/owner-1.png", who: { kind: "owner", id: 1 } }), "studio");
  assert.equal(resolveAvatarSource({ studioUrl: "data:image/png;base64,abc", who: { kind: "user" } }), "studio");
  assert.equal(resolveAvatarSource({ studioUrl: null, who: { kind: "owner", id: 1 } }), "face");
  assert.equal(resolveAvatarSource({ studioUrl: "", who: { kind: "user" } }), "face");
  assert.equal(resolveAvatarSource({ studioUrl: null, who: null }), "initials");
});

test("defaultAttireForWho assigns suit to owners/agents/journalists, knit to staff, tracksuit to players/manager", () => {
  assert.equal(defaultAttireForWho({ kind: "owner", id: 1 }), "suit");
  assert.equal(defaultAttireForWho({ kind: "agent", id: 2 }), "suit");
  assert.equal(defaultAttireForWho({ kind: "journalist", id: 3 }), "suit");
  assert.equal(defaultAttireForWho({ kind: "staff", id: 4 }), "knit");
  assert.equal(defaultAttireForWho({ kind: "player", id: 5 }), "tracksuit");
  assert.equal(defaultAttireForWho({ kind: "user" }), "tracksuit");
});

test("resolveTurnSpeakerName and shouldShowSpeakerLabel show full names in 1-on-1 and group chats", () => {
  const ctx = { withName: "Todd Boehly", userName: "Khairil Aswan" };
  const turns = [
    { user: false, speaker: null, tone: "calm" },
    { user: true, speaker: null, tone: null },
    { user: false, speaker: null, tone: "calm" },
    { user: false, speaker: null, tone: "calm" },
    { user: false, speaker: "Reece Sadler · Director of Football", tone: "calm" },
  ];
  assert.equal(resolveTurnSpeakerName(turns[0], ctx), "Todd Boehly");
  assert.equal(resolveTurnSpeakerName(turns[1], ctx), "Khairil Aswan");
  assert.equal(resolveTurnSpeakerName(turns[4], ctx), "Reece Sadler · Director of Football");

  assert.equal(shouldShowSpeakerLabel(turns, 0, ctx), true);
  assert.equal(shouldShowSpeakerLabel(turns, 1, ctx), true);
  assert.equal(shouldShowSpeakerLabel(turns, 2, ctx), true);
  assert.equal(shouldShowSpeakerLabel(turns, 3, ctx), false);
  assert.equal(shouldShowSpeakerLabel(turns, 4, ctx), true);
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

test("humanizeSnakeTokens strips raw snake_case keys across promises, notes, and memories", () => {
  assert.equal(humanizeSnakeTokens("Track_back"), "Track back");
  assert.equal(humanizeSnakeTokens("You promised: track_back."), "You promised: track back.");
  assert.equal(humanizeSnakeTokens("3 Jul you said: track_back (happy)"), "3 Jul you said: track back (happy)");
  assert.equal(humanizeSnakeTokens("Already clean text."), "Already clean text.");
});

test("describeSuggestedTactic formats formation, style, and sliders cleanly", () => {
  assert.equal(
    describeSuggestedTactic({ formation: "4-3-3", style: "High press", pressing: 85 }),
    "4-3-3 · High press · Pressing 85",
  );
  assert.equal(describeSuggestedTactic({}), "Tactical adjustment");
});

test("resolveTurnSpeakerName preserves stamped speaker identity when room target switches", () => {
  const opener = { user: false, speaker: "Tyler Newby", tone: null };
  // Even after view.with_name switches to Kamani McFarlane, Turn 0 stays Tyler Newby.
  assert.equal(resolveTurnSpeakerName(opener, { withName: "Kamani McFarlane", userName: "Khai" }), "Tyler Newby");
});

test("people beside the manager are found by name or position, with or without accents", () => {
  const people = [
    { name: "Sekou Traoré", role: "Centre-back" },
    { name: "Callum Reid", role: "Midfielder" },
    { name: "Reid Mason", role: "Goalkeeper" },
  ];
  const names = (typed: string) => matchingPeople(people, typed).map((p) => p.name);
  assert.equal(names("").length, 3);
  assert.deepEqual(names("traore"), ["Sekou Traoré"]);
  assert.deepEqual(names("TRAORÉ"), ["Sekou Traoré"]);
  assert.deepEqual(names("reid"), ["Callum Reid", "Reid Mason"]);
  assert.deepEqual(names("reid mid"), ["Callum Reid"]);
  assert.deepEqual(names("nobody like that"), []);
});
