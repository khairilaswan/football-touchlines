import assert from "node:assert/strict";
import test from "node:test";
import {
  buildPostMatchSteps,
  countIndividualTalks,
  dressingRoomContextNote,
  hasGivenPostMatchTalk,
  nextPostMatchStep,
  postMatchPrimaryAction,
  prevPostMatchStep,
  resolveActivePostMatchStep,
} from "./postMatchSequence";

test("manager with tunnel encounters gets 3 chronological post-match steps", () => {
  const steps = buildPostMatchSteps({
    controls: true,
    hasTunnel: true,
    whistleCount: 0,
    talked: false,
    individualTalkCount: 0,
    tunnelTotal: 2,
    tunnelDone: 0,
  });

  assert.deepEqual(
    steps.map((s) => [s.step, s.id, s.label]),
    [
      [1, "report", "Report & Pitch"],
      [2, "dressing_room", "Dressing Room"],
      [3, "tunnel", "In the Tunnel"],
    ],
  );
  assert.equal(steps[1].attention, true);
  assert.equal(steps[1].statusText, "Waiting");
  assert.equal(steps[2].attention, true);
  assert.equal(steps[2].statusText, "2 waiting");
});

test("manager without tunnel encounters gets 2 steps (Report & Pitch -> Dressing Room)", () => {
  const steps = buildPostMatchSteps({
    controls: true,
    hasTunnel: false,
    whistleCount: 1,
    talked: true,
    individualTalkCount: 2,
    tunnelTotal: 0,
    tunnelDone: 0,
  });

  assert.equal(steps.length, 2);
  assert.equal(steps[0].done, true);
  assert.equal(steps[0].statusText, "1 pitch action");
  assert.equal(steps[1].done, true);
  assert.equal(steps[1].attention, false);
  assert.equal(steps[1].statusText, "Spoken · 2 1-on-1");
});

test("spectator mode (controls = false) only shows Full-Time Report and finishes directly", () => {
  const steps = buildPostMatchSteps({
    controls: false,
    hasTunnel: true,
    whistleCount: 0,
    talked: false,
    individualTalkCount: 0,
    tunnelTotal: 2,
    tunnelDone: 0,
  });

  assert.equal(steps.length, 1);
  assert.equal(steps[0].id, "report");
  assert.deepEqual(postMatchPrimaryAction(steps, "report", false), {
    label: "Continue",
    intent: "finish",
    targetStep: null,
  });
});

test("primary footer CTA guides manager through Dressing Room before Continue", () => {
  const steps3 = buildPostMatchSteps({
    controls: true,
    hasTunnel: true,
    whistleCount: 0,
    talked: false,
    individualTalkCount: 0,
    tunnelTotal: 2,
    tunnelDone: 1,
  });

  assert.deepEqual(postMatchPrimaryAction(steps3, "report", false), {
    label: "Dressing Room →",
    intent: "advance",
    targetStep: "dressing_room",
  });
  assert.deepEqual(postMatchPrimaryAction(steps3, "dressing_room", false), {
    label: "In the Tunnel →",
    intent: "advance",
    targetStep: "tunnel",
  });
  assert.deepEqual(postMatchPrimaryAction(steps3, "tunnel", false), {
    label: "Continue",
    intent: "finish",
    targetStep: null,
  });
  assert.deepEqual(postMatchPrimaryAction(steps3, "report", true), {
    label: "Saving…",
    intent: "finish",
    targetStep: null,
  });

  const steps2 = buildPostMatchSteps({
    controls: true,
    hasTunnel: false,
    whistleCount: 0,
    talked: false,
    individualTalkCount: 0,
    tunnelTotal: 0,
    tunnelDone: 0,
  });
  assert.deepEqual(postMatchPrimaryAction(steps2, "dressing_room", false), {
    label: "Continue",
    intent: "finish",
    targetStep: null,
  });
});

test("step navigation helpers move forward, backward, and clamp missing steps", () => {
  const steps = buildPostMatchSteps({
    controls: true,
    hasTunnel: true,
    whistleCount: 0,
    talked: false,
    individualTalkCount: 0,
    tunnelTotal: 1,
    tunnelDone: 0,
  });

  assert.equal(prevPostMatchStep(steps, "report"), null);
  assert.equal(nextPostMatchStep(steps, "report"), "dressing_room");
  assert.equal(prevPostMatchStep(steps, "dressing_room"), "report");
  assert.equal(nextPostMatchStep(steps, "dressing_room"), "tunnel");
  assert.equal(prevPostMatchStep(steps, "tunnel"), "dressing_room");
  assert.equal(nextPostMatchStep(steps, "tunnel"), null);

  const stepsNoTunnel = steps.slice(0, 2);
  assert.equal(resolveActivePostMatchStep(stepsNoTunnel, "tunnel"), "dressing_room");
});

test("talk detection and dressing room context notes reflect team, individual, and guest talks", () => {
  assert.equal(hasGivenPostMatchTalk({ team: null, players: {}, guest: null }), false);
  assert.equal(hasGivenPostMatchTalk({ team: "Good shift.", players: {}, guest: null }), true);
  assert.equal(hasGivenPostMatchTalk({ team: null, players: { 101: "Well played" }, guest: null }), true);
  assert.equal(hasGivenPostMatchTalk({ team: null, players: {}, guest: "Reece James" }), true);
  assert.equal(countIndividualTalks({ players: { 101: "a", 102: "b" } }), 2);

  assert.match(
    dressingRoomContextNote({
      talked: false,
      teamSpoken: false,
      guestName: null,
      individualCount: 0,
      hasNextStep: true,
    }),
    /waiting/i,
  );
  assert.equal(
    dressingRoomContextNote({
      talked: true,
      teamSpoken: true,
      guestName: null,
      individualCount: 1,
      hasNextStep: true,
    }),
    "Team addressed · 1 individual word — head to the tunnel when ready.",
  );
  assert.equal(
    dressingRoomContextNote({
      talked: true,
      teamSpoken: false,
      guestName: "Reece James",
      individualCount: 0,
      hasNextStep: false,
    }),
    "Reece James spoke — continue when ready.",
  );
});
