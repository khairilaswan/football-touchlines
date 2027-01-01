import test from "node:test";
import assert from "node:assert/strict";
import type { MatchEvent, Note } from "../../../types";
import {
  VAR_CONFIRM_CHECK_MS,
  VAR_CONFIRM_VERDICT_MS,
  VAR_DISALLOWED_CHECK_MS,
  VAR_DISALLOWED_VERDICT_MS,
  advanceVarBanner,
  clampVarDurationMs,
  detectVarBanner,
} from "./varBannerState";

function seq() {
  let n = 1;
  return () => n++;
}

test("var_disallowed flows check -> verdict -> null with hold/resume and crowd cues", () => {
  const nextKey = seq();
  const notes: Note[] = [
    {
      minute: 41,
      stoppage: 0,
      frame: 410,
      team: 1,
      kind: { type: "var_disallowed", scorer: 9, reason: "Foul in the build-up" },
    },
  ];
  const detected = detectVarBanner({
    from: 400,
    frame: 415,
    varEnabled: true,
    effSpeed: 1,
    replayActive: false,
    playing: true,
    notes,
    events: [],
    playerName: (id) => (id === 9 ? "Cole Palmer" : "?"),
    nextKey,
  });

  assert.ok(detected);
  assert.equal(detected.holdPlayback, true);
  assert.equal(detected.banner.phase, "check");
  assert.equal(detected.banner.tone, "check");
  assert.equal(detected.banner.durationMs, VAR_DISALLOWED_CHECK_MS);
  assert.equal(detected.banner.text, "VAR CHECK — Reviewing Cole Palmer's goal…");
  assert.equal(detected.banner.next?.crowdMoment, "var_roar");
  assert.equal(detected.banner.next?.resumePlayback, true);

  const verdict = advanceVarBanner(detected.banner, nextKey);
  assert.ok(verdict);
  assert.equal(verdict.phase, "verdict");
  assert.equal(verdict.tone, "bad");
  assert.equal(verdict.text, "NO GOAL! VAR DISALLOWED — Foul in the build-up");
  assert.equal(verdict.durationMs, VAR_DISALLOWED_VERDICT_MS);
  assert.equal(verdict.next, undefined);
  assert.notEqual(verdict.key, detected.banner.key);

  const dismissed = advanceVarBanner(verdict, nextKey);
  assert.equal(dismissed, null);
});

test("home var_disallowed triggers var_boo and does not hold playback when speed > 4 or paused", () => {
  const nextKey = seq();
  const notes: Note[] = [
    {
      minute: 12,
      stoppage: 0,
      frame: 120,
      team: 0,
      kind: { type: "var_disallowed", scorer: 10, reason: "Offside" },
    },
  ];
  const detected = detectVarBanner({
    from: 100,
    frame: 125,
    varEnabled: true,
    effSpeed: 8,
    replayActive: false,
    playing: true,
    notes,
    events: [],
    playerName: () => "McBurnie",
    nextKey,
  });

  assert.ok(detected);
  assert.equal(detected.holdPlayback, false);
  assert.equal(detected.banner.next?.crowdMoment, "var_boo");
  assert.equal(detected.banner.next?.resumePlayback, false);
});

test("goal and red card VAR confirmation banners advance and dismiss cleanly", () => {
  const nextKey = seq();
  const events: MatchEvent[] = [
    {
      minute: 22,
      stoppage: 0,
      frame: 220,
      team: 0,
      kind: { type: "goal", scorer: 11, assist: null, penalty: false, own_goal: false },
    },
  ];
  const goalCheck = detectVarBanner({
    from: 210,
    frame: 225,
    varEnabled: true,
    effSpeed: 1,
    replayActive: false,
    playing: true,
    notes: [],
    events,
    playerName: () => "Striker",
    nextKey,
  });
  assert.ok(goalCheck);
  assert.equal(goalCheck.banner.durationMs, VAR_CONFIRM_CHECK_MS);
  const goalVerdict = advanceVarBanner(goalCheck.banner, nextKey);
  assert.ok(goalVerdict);
  assert.equal(goalVerdict.tone, "good");
  assert.equal(goalVerdict.text, "VAR CONFIRMED — Goal stands!");
  assert.equal(goalVerdict.durationMs, VAR_CONFIRM_VERDICT_MS);
  assert.equal(advanceVarBanner(goalVerdict, nextKey), null);

  const redEvents: MatchEvent[] = [
    {
      minute: 55,
      stoppage: 0,
      frame: 550,
      team: 0,
      kind: { type: "red", player: 4, second_yellow: false },
    },
  ];
  const redCheck = detectVarBanner({
    from: 540,
    frame: 555,
    varEnabled: true,
    effSpeed: 2,
    replayActive: false,
    playing: true,
    notes: [],
    events: redEvents,
    playerName: () => "Defender",
    nextKey,
  });
  assert.ok(redCheck);
  const redVerdict = advanceVarBanner(redCheck.banner, nextKey);
  assert.ok(redVerdict);
  assert.equal(redVerdict.tone, "bad");
  assert.equal(redVerdict.text, "VAR CONFIRMED — Red card stands");
  assert.equal(advanceVarBanner(redVerdict, nextKey), null);
});

test("detectVarBanner respects gating (varEnabled, effSpeed, replay, monotonic frame)", () => {
  const nextKey = seq();
  const notes: Note[] = [
    { minute: 10, stoppage: 0, frame: 100, team: 0, kind: { type: "var_disallowed", scorer: 9, reason: "Offside" } },
  ];
  const base = {
    from: 90,
    frame: 105,
    varEnabled: true,
    effSpeed: 1,
    replayActive: false,
    playing: true,
    notes,
    events: [] as MatchEvent[],
    playerName: () => "A",
    nextKey,
  };
  assert.equal(detectVarBanner({ ...base, varEnabled: false }), null);
  assert.equal(detectVarBanner({ ...base, effSpeed: 16 }), null);
  assert.equal(detectVarBanner({ ...base, replayActive: true }), null);
  assert.equal(detectVarBanner({ ...base, from: 105, frame: 105 }), null);
});

test("clampVarDurationMs guarantees a safe finite timeout", () => {
  assert.equal(clampVarDurationMs(Number.NaN), VAR_CONFIRM_VERDICT_MS);
  assert.equal(clampVarDurationMs(-50), VAR_CONFIRM_VERDICT_MS);
  assert.equal(clampVarDurationMs(20), 100);
  assert.equal(clampVarDurationMs(2400), 2400);
  assert.equal(clampVarDurationMs(999_999), 10_000);
});
