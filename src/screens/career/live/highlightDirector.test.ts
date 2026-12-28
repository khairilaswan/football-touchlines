import test from "node:test";
import assert from "node:assert/strict";
import {
  BETWEEN_SPEEDS,
  DEFAULT_BETWEEN_SPEED,
  DEFAULT_WATCH_MODE,
  HIGHLIGHT_MAX_LEAD_SEC,
  HIGHLIGHT_MIN_LEAD_SEC,
  RESTART_PREROLL_SEC,
  buildHighlightClips,
  findActiveHighlight,
  findDeadBallSpans,
  normalizeBetweenSpeed,
  normalizeFullMatchSpeed,
  normalizeWatchMode,
  resolveHardCut,
} from "./highlightDirector";
import type { MatchEvent, Note } from "../../../types";

const FPS = 10;

function makeBallState(totalSec: number, deadRangesSec: [number, number][] = []): Uint8Array {
  const arr = new Uint8Array(Math.round(totalSec * FPS));
  arr.fill(0); // held / live play
  for (const [s, e] of deadRangesSec) {
    const a = Math.max(0, Math.round(s * FPS));
    const b = Math.min(arr.length, Math.round(e * FPS));
    for (let f = a; f < b; f++) arr[f] = 2; // dead
  }
  return arr;
}

test("normalizeWatchMode & speed normalizers enforce defaults and migrate legacy smart pref", () => {
  assert.equal(normalizeWatchMode(undefined, undefined), DEFAULT_WATCH_MODE);
  assert.equal(normalizeWatchMode(undefined, true), "key");
  assert.equal(normalizeWatchMode(undefined, false), "full");
  assert.equal(normalizeWatchMode("extended", false), "extended");
  assert.equal(normalizeWatchMode("comprehensive", true), "comprehensive");
  assert.equal(normalizeWatchMode("full", true), "full");

  assert.deepEqual([...BETWEEN_SPEEDS], [2, 8, 16, 36]);
  assert.equal(normalizeBetweenSpeed(undefined), DEFAULT_BETWEEN_SPEED);
  assert.equal(normalizeBetweenSpeed(16), 16);
  assert.equal(normalizeBetweenSpeed(36), 36);
  assert.equal(normalizeBetweenSpeed(4), 16); // unsupported between speed falls back to 16x

  assert.equal(normalizeFullMatchSpeed(32), 36);
  assert.equal(normalizeFullMatchSpeed(8), 8);
});

test("findDeadBallSpans ignores brief stoppages and captures long set-piece waits", () => {
  const state = makeBallState(120, [
    [10, 12], // 2s pause - ignored
    [30, 60], // 30s corner wait - captured
    [80, 110], // 30s free kick wait - captured
  ]);
  const spans = findDeadBallSpans(state, FPS);
  assert.equal(spans.length, 2);
  assert.deepEqual(spans[0], { start: 300, end: 600, resolved: true });
  assert.deepEqual(spans[1], { start: 800, end: 1100, resolved: true });
});

test("open-play goal starts 20-30 seconds before the moment and preserves ~6s celebration", () => {
  const state = makeBallState(150, [[90, 145]]); // 55s post-goal kick-off wait
  const events: MatchEvent[] = [
    { frame: 895, minute: 2, stoppage: 0, team: 0, kind: { type: "goal", scorer: 9, assist: 10, penalty: false, own_goal: false } },
  ];

  const clips = buildHighlightClips({
    mode: "key",
    events,
    notes: [],
    ballState: state,
    totalFrames: state.length,
    fps: FPS,
  });

  assert.equal(clips.length, 1);
  const clip = clips[0];
  const leadSec = (895 - clip.startFrame) / FPS;
  assert.ok(
    leadSec >= HIGHLIGHT_MIN_LEAD_SEC && leadSec <= HIGHLIGHT_MAX_LEAD_SEC,
    `expected 20-30s lead-in, got ${leadSec}s`,
  );
  // Ends ~6s after goal (955), well before the 55s kick-off wait finishes at 1450
  assert.ok(clip.endFrame >= 945 && clip.endFrame <= 965, `unexpected endFrame ${clip.endFrame}`);
  assert.equal(clip.hasGoal, true);
});

test("open-play goal after a dead-ball wait clamps highlight start cleanly to restart kick - 2.5s", () => {
  // 30s goal kick wait at 40s..70s, then open play 70s..85s, then goal at 85s (frame 850)
  const state = makeBallState(120, [[40, 70]]);
  const events: MatchEvent[] = [
    { frame: 850, minute: 2, stoppage: 0, team: 0, kind: { type: "goal", scorer: 9, assist: null, penalty: false, own_goal: false } },
  ];

  const clips = buildHighlightClips({
    mode: "key",
    events,
    notes: [{ frame: 400, team: 0, kind: { type: "goal_kick", taker: 1 } }],
    ballState: state,
    totalFrames: state.length,
    fps: FPS,
  });

  assert.equal(clips.length, 1);
  const expectedStart = 700 - Math.round(RESTART_PREROLL_SEC * FPS); // 675
  assert.equal(clips[0].startFrame, expectedStart);
});

test("Key mode includes corners/free kicks that lead to a chance/goal and skips the 30s wait", () => {
  // Corner awarded at 20s (frame 200), 30s dead-ball wait 20s..50s, kick at 50s (frame 500), goal at 54s (frame 540)
  const state = makeBallState(120, [
    [20, 50],
    [55, 110],
  ]);
  const notes: Note[] = [{ frame: 200, team: 0, kind: { type: "corner", taker: 7 } }];
  const events: MatchEvent[] = [
    { frame: 540, minute: 1, stoppage: 0, team: 0, kind: { type: "goal", scorer: 4, assist: 7, penalty: false, own_goal: false } },
  ];

  const clips = buildHighlightClips({
    mode: "key",
    events,
    notes,
    ballState: state,
    totalFrames: state.length,
    fps: FPS,
  });

  assert.equal(clips.length, 1);
  // Starts 2.5s before corner kick (frame 475), skipping the entire 27.5s setup wait!
  assert.equal(clips[0].startFrame, 475);
  assert.equal(clips[0].hasGoal, true);
});

test("Key mode filters non-chance corners to occasional decoys (not all, not zero across many)", () => {
  const deadRanges: [number, number][] = [];
  const notes: Note[] = [];
  for (let i = 0; i < 40; i++) {
    const startSec = 10 + i * 45;
    deadRanges.push([startSec, startSec + 30]);
    notes.push({ frame: startSec * FPS, team: i % 2, kind: { type: "corner", taker: 7 } });
  }
  const state = makeBallState(1900, deadRanges);

  const keyClips = buildHighlightClips({
    mode: "key",
    events: [],
    notes,
    ballState: state,
    totalFrames: state.length,
    fps: FPS,
  });
  const compClips = buildHighlightClips({
    mode: "comprehensive",
    events: [],
    notes,
    ballState: state,
    totalFrames: state.length,
    fps: FPS,
  });

  assert.equal(compClips.length, 40, "Comprehensive includes every corner");
  assert.ok(keyClips.length > 0 && keyClips.length < 18, `Key should only keep occasional decoys, got ${keyClips.length}/40`);
  assert.ok(keyClips.every((c) => c.decoy === true));
  // Each decoy starts 2.5s before the kick, not at the dead-ball note start
  for (const c of keyClips) {
    assert.equal(c.startFrame, c.triggerFrame - Math.round(RESTART_PREROLL_SEC * FPS));
  }
});

test("chained shot -> 30s corner wait -> goal merges into one clip with a mid-clip hard cut", () => {
  // Open play 0..40s, big shot saved at 40s (400), dead ball 41s..71s (410..710), corner kicked at 71s (710), goal at 75s (750)
  const state = makeBallState(140, [
    [41, 71],
    [76, 130],
  ]);
  const events: MatchEvent[] = [
    { frame: 400, minute: 1, stoppage: 0, team: 0, kind: { type: "shot", player: 9, on_target: true, xg: 0.34 } },
    { frame: 405, minute: 1, stoppage: 0, team: 1, kind: { type: "save", keeper: 12 } },
    { frame: 750, minute: 2, stoppage: 0, team: 0, kind: { type: "goal", scorer: 5, assist: 7, penalty: false, own_goal: false } },
  ];
  const notes: Note[] = [{ frame: 410, team: 0, kind: { type: "corner", taker: 7 } }];

  const clips = buildHighlightClips({
    mode: "key",
    events,
    notes,
    ballState: state,
    totalFrames: state.length,
    fps: FPS,
  });

  // Shot clip ends ~425, corner clip starts at 685 -> two distinct clips, OR if gap <= 4s merged.
  // Between clips, resolveHardCut jumps straight across the 410..710 dead-ball wait to 685!
  const spans = findDeadBallSpans(state, FPS);
  const res = resolveHardCut({
    mode: "key",
    prevFrame: 424,
    nextFrame: 426,
    activeClip: findActiveHighlight(clips, 426),
    clips,
    deadSpans: spans,
    notes,
    events,
    fps: FPS,
    breakAt: null,
    incidentFrame: null,
  });
  assert.equal(res.frame, 685, "should hard-cut straight to 2.5s before corner kick");
  assert.equal(res.cut?.reason, "Corner");
});

test("between-highlights playback lands cleanly on upcoming highlight startFrame without overshooting", () => {
  const state = makeBallState(120, []);
  const events: MatchEvent[] = [
    { frame: 700, minute: 1, stoppage: 0, team: 0, kind: { type: "goal", scorer: 9, assist: null, penalty: false, own_goal: false } },
  ];
  const clips = buildHighlightClips({
    mode: "key",
    events,
    notes: [],
    ballState: state,
    totalFrames: state.length,
    fps: FPS,
  });
  assert.equal(clips.length, 1);
  const start = clips[0].startFrame; // 450

  // Simulating a fast 36x step crossing from 440 to 476
  const res = resolveHardCut({
    mode: "key",
    prevFrame: 440,
    nextFrame: 476,
    activeClip: null,
    clips,
    deadSpans: [],
    notes: [],
    events,
    fps: FPS,
    breakAt: null,
    incidentFrame: null,
  });
  assert.equal(res.frame, start, "must land exactly on clip.startFrame with zero overshoot or rewind");
  assert.ok(findActiveHighlight(clips, res.frame) !== null);
});

test("Full Match mode returns no highlight clips and performs no hard cuts", () => {
  const state = makeBallState(100, [[20, 50]]);
  const events: MatchEvent[] = [
    { frame: 550, minute: 1, stoppage: 0, team: 0, kind: { type: "goal", scorer: 9, assist: null, penalty: false, own_goal: false } },
  ];
  const clips = buildHighlightClips({
    mode: "full",
    events,
    notes: [],
    ballState: state,
    totalFrames: state.length,
    fps: FPS,
  });
  assert.equal(clips.length, 0);
  const res = resolveHardCut({
    mode: "full",
    prevFrame: 214,
    nextFrame: 218,
    activeClip: null,
    clips: [],
    deadSpans: findDeadBallSpans(state, FPS),
    notes: [],
    events,
    fps: FPS,
    breakAt: null,
    incidentFrame: null,
  });
  assert.equal(res.frame, 218);
  assert.equal(res.cut, null);
});
