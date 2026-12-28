import type { MatchEvent, Note } from "../../../types";
import type { MomentKind } from "./commentary";

/** FM-style live match watch modes replacing "Key moments at 1×". */
export type WatchMode = "key" | "extended" | "comprehensive" | "full";

/** Speeds available for the 2D between-highlights view (16× default). */
export const BETWEEN_SPEEDS = [2, 8, 16, 36] as const;
export type BetweenSpeed = (typeof BETWEEN_SPEEDS)[number];
export const DEFAULT_BETWEEN_SPEED: BetweenSpeed = 16;

/** Speeds available in Full Match mode. */
export const FULL_MATCH_SPEEDS = [1, 2, 4, 8, 16, 36] as const;
export type FullMatchSpeed = (typeof FULL_MATCH_SPEEDS)[number];
export const DEFAULT_FULL_MATCH_SPEED: FullMatchSpeed = 4;

export interface WatchModeMeta {
  id: WatchMode;
  label: string;
  shortLabel: string;
  tip: string;
}

export const WATCH_MODES: readonly WatchModeMeta[] = [
  {
    id: "key",
    label: "Key Highlights",
    shortLabel: "Key",
    tip: "Goals, big chances, woodwork, penalties, red cards, injuries, and set pieces that lead to chances (plus occasional decoys).",
  },
  {
    id: "extended",
    label: "Extended Highlights",
    shortLabel: "Extended",
    tip: "Key highlights plus shots, saves, yellow cards, flair moments, big offsides, and dangerous set pieces.",
  },
  {
    id: "comprehensive",
    label: "Comprehensive",
    shortLabel: "Comprehensive",
    tip: "Every attacking sequence, set piece, card, offside, and major foul with dead-ball waits hard-cut.",
  },
  {
    id: "full",
    label: "Full Match",
    shortLabel: "Full Match",
    tip: "Watch the full match continuously at your chosen speed.",
  },
] as const;

export const DEFAULT_WATCH_MODE: WatchMode = "key";

/** Highlight timing constants (seconds of match time). */
export const HIGHLIGHT_MIN_LEAD_SEC = 20;
export const HIGHLIGHT_TARGET_LEAD_SEC = 25;
export const HIGHLIGHT_MAX_LEAD_SEC = 30;
export const DEAD_BALL_CUT_MIN_SEC = 3.5;
export const RESTART_PREROLL_SEC = 2.5;
export const DEAD_BALL_TAIL_SEC = 1.5;
export const POST_ACTION_SEC = 3.0;
export const POST_LIVE_EXTEND_MAX_SEC = 7.0;
export const POST_GOAL_CELEBRATION_SEC = 6.0;
/**
 * Lookahead buffer required in Highlight Mode so set-piece dead-ball waits
 * (up to 45s for a penalty, 30s for corners/free kicks) plus the 25–30s
 * open-play lead-in are known BEFORE the playhead reaches clip.startFrame.
 */
export const HIGHLIGHT_LOOKAHEAD_SEC = 62;

export interface DeadBallSpan {
  /** First dead-ball frame (inclusive). */
  start: number;
  /** First non-dead frame after the span (the restart kick), or total frames if still dead. */
  end: number;
  /** True when the ball has already come back into play at `end`. */
  resolved: boolean;
}

export interface HardCut {
  /** Frame where the dead-ball wait is hard-cut away. */
  from: number;
  /** Target frame immediately before the restart kick (e.g. kick - 2.5s). */
  to: number;
  /** Short broadcast label for the cut (e.g. "Corner", "Free kick", "Penalty"). */
  reason: string;
}

export interface HighlightClip {
  /** Stable identifier derived from the anchor frame. */
  id: number;
  /** Frame where the highlight cuts in (20–30s of live play before the key moment, or restart - 2.5s). */
  startFrame: number;
  /** Frame where the highlight exits back to the 2D overview/commentary view. */
  endFrame: number;
  /** Primary trigger frame (e.g. goal, big chance, kick, card). */
  triggerFrame: number;
  /** True when the clip contains a goal (used internally for celebration tail, NEVER shown as a spoiler). */
  hasGoal: boolean;
  /** True when this clip was included as a suspense decoy. */
  decoy: boolean;
  /** Mid-clip hard cuts that skip dead-ball waits (e.g. shot -> corner wait -> corner kick). */
  cuts: HardCut[];
}

export function normalizeWatchMode(raw: unknown, legacySmart?: unknown): WatchMode {
  if (raw === "key" || raw === "extended" || raw === "comprehensive" || raw === "full") {
    return raw;
  }
  if (legacySmart === false) return "full";
  return DEFAULT_WATCH_MODE;
}

export function normalizeBetweenSpeed(raw: unknown): BetweenSpeed {
  const n = Number(raw);
  if ((BETWEEN_SPEEDS as readonly number[]).includes(n)) return n as BetweenSpeed;
  return DEFAULT_BETWEEN_SPEED;
}

export function normalizeFullMatchSpeed(raw: unknown): FullMatchSpeed {
  const n = Number(raw);
  if ((FULL_MATCH_SPEEDS as readonly number[]).includes(n)) return n as FullMatchSpeed;
  if (n === 32) return 36;
  return DEFAULT_FULL_MATCH_SPEED;
}

/** Commentary "Key moments" filter kinds matching each FM watch preset. */
export function momentsForWatchMode(mode: WatchMode): MomentKind[] {
  switch (mode) {
    case "key":
      return ["goal", "chance", "save", "woodwork", "penalty", "card", "injury"];
    case "extended":
      return ["goal", "chance", "save", "woodwork", "penalty", "free_kick", "corner", "card", "offside", "injury"];
    case "comprehensive":
    case "full":
      return ["goal", "chance", "save", "woodwork", "penalty", "free_kick", "corner", "card", "foul", "offside", "injury", "sub"];
  }
}

/** Deterministic 0..1 hash so decoy picks stay stable across renders without RNG. */
export function stableHash01(frame: number, salt = 0): number {
  const h = Math.imul((Math.round(frame) + salt * 7919) ^ 0x9e3779b9, 2654435761) >>> 0;
  return h / 0xffffffff;
}

export function isDeadState(ballState: Uint8Array | undefined, frame: number): boolean {
  if (!ballState || frame < 0 || frame >= ballState.length) return false;
  return (ballState[frame] & 3) === 2;
}

/**
 * Extracts all dead-ball stretches lasting at least `minSec` seconds from `ball_state`.
 */
export function findDeadBallSpans(
  ballState: Uint8Array | undefined,
  fps: number,
  minSec = DEAD_BALL_CUT_MIN_SEC,
): DeadBallSpan[] {
  if (!ballState || ballState.length === 0) return [];
  const minFrames = Math.max(1, Math.round(minSec * fps));
  const spans: DeadBallSpan[] = [];
  let start = -1;
  for (let f = 0; f < ballState.length; f++) {
    const dead = (ballState[f] & 3) === 2;
    if (dead && start < 0) {
      start = f;
    } else if (!dead && start >= 0) {
      if (f - start >= minFrames) {
        spans.push({ start, end: f, resolved: true });
      }
      start = -1;
    }
  }
  if (start >= 0 && ballState.length - start >= minFrames) {
    spans.push({ start, end: ballState.length, resolved: false });
  }
  return spans;
}

function deadReasonAt(notes: readonly Note[], events: readonly MatchEvent[], spanStart: number, fps: number): string {
  const window = fps * 3;
  for (let i = events.length - 1; i >= 0; i--) {
    const e = events[i];
    if (e.frame < spanStart - window) break;
    if (e.frame <= spanStart + window && e.kind.type === "goal") return "Kick-off";
  }
  for (let i = notes.length - 1; i >= 0; i--) {
    const n = notes[i];
    if (n.frame < spanStart - window) break;
    if (n.frame > spanStart + window) continue;
    const t = n.kind.type;
    if (t === "penalty") return "Penalty";
    if (t === "corner") return "Corner";
    if (t === "free_kick") return "Free kick";
    if (t === "throw_in") return n.kind.long ? "Long throw" : "Throw-in";
    if (t === "goal_kick") return "Goal kick";
    if (t === "offside") return "Free kick";
    if (t === "foul" || t === "tactical_foul" || t === "shirt_pull") return "Free kick";
  }
  return "Restart";
}

interface RawTrigger {
  frame: number;
  kind:
    | "goal"
    | "penalty"
    | "red"
    | "injury"
    | "var"
    | "woodwork"
    | "big_save"
    | "chance"
    | "save"
    | "set_piece"
    | "card"
    | "flair"
    | "offside"
    | "foul";
  isGoal: boolean;
  isSetPiece: boolean;
  decoy: boolean;
  /** Optional explicit start override (e.g. set-piece decoy anchored on kick frame). */
  setPieceKickFrame?: number;
}

/** Finds the restart kick frame (`end` of the dead-ball span) starting near `noteFrame`. */
function findRestartKickFrame(spans: readonly DeadBallSpan[], noteFrame: number, fps: number): DeadBallSpan | null {
  const tol = fps * 3;
  for (const s of spans) {
    if (s.start >= noteFrame - tol && s.start <= noteFrame + tol) return s;
    if (s.start <= noteFrame && s.end > noteFrame) return s;
  }
  return null;
}

function hasChanceAfter(
  events: readonly MatchEvent[],
  notes: readonly Note[],
  fromFrame: number,
  toFrame: number,
  keyOnly: boolean,
): boolean {
  for (const e of events) {
    if (e.frame < fromFrame || e.frame > toFrame) continue;
    const k = e.kind;
    if (k.type === "goal") return true;
    if (k.type === "shot") {
      if (!keyOnly || k.xg >= 0.14 || k.on_target) return true;
    }
    if (k.type === "save") return true;
  }
  for (const n of notes) {
    if (n.frame < fromFrame || n.frame > toFrame) continue;
    const t = n.kind.type;
    if (
      t === "woodwork" ||
      t === "penalty" ||
      t === "double_save" ||
      t === "goal_line_clearance" ||
      t === "var_disallowed" ||
      t === "olympic_goal"
    ) {
      return true;
    }
  }
  return false;
}

/**
 * Computes a clean highlight start frame 20–30s of live football before `triggerFrame`,
 * clamping cleanly to the end of any long dead-ball wait so dead-ball setup is never watched.
 */
function computeLeadStartFrame(
  triggerFrame: number,
  spans: readonly DeadBallSpan[],
  ballState: Uint8Array | undefined,
  fps: number,
  targetLeadSec = HIGHLIGHT_TARGET_LEAD_SEC,
  minLeadSec = HIGHLIGHT_MIN_LEAD_SEC,
): number {
  const targetLiveFrames = Math.round(targetLeadSec * fps);
  const minLiveBeforeClamp = Math.round(Math.min(10, minLeadSec * 0.5) * fps);
  const preroll = Math.round(RESTART_PREROLL_SEC * fps);
  const maxBackFrames = Math.round((HIGHLIGHT_MAX_LEAD_SEC + 55) * fps);

  if (!ballState || ballState.length === 0) {
    return Math.max(0, Math.round(triggerFrame - targetLiveFrames));
  }

  let liveCount = 0;
  let f = Math.min(Math.floor(triggerFrame), ballState.length - 1);
  const floorFrame = Math.max(0, Math.floor(triggerFrame) - maxBackFrames);

  // Build quick lookup from end-1 of a long dead-ball span to its span
  const spanByEnd = new Map<number, DeadBallSpan>();
  for (const sp of spans) {
    if (sp.resolved && sp.end <= triggerFrame) {
      spanByEnd.set(sp.end, sp);
    }
  }

  while (f > floorFrame && liveCount < targetLiveFrames) {
    const sp = spanByEnd.get(f);
    if (sp) {
      // We reached a restart kick `sp.end` while walking backwards!
      // If we already have a meaningful open-play spell (>= 10s), start right before this kick.
      // Even if shorter (e.g. corner -> header goal 4s later), start right before the corner kick
      // unless the dead span was a penalty (handled separately).
      if (liveCount >= minLiveBeforeClamp || triggerFrame - sp.end <= fps * 14) {
        return Math.max(sp.start, sp.end - preroll);
      }
      // Otherwise jump across the dead span and keep accumulating live frames (mid-clip cut will skip it)
      f = sp.start - 1;
      continue;
    }
    if (!isDeadState(ballState, f)) {
      liveCount++;
    }
    f--;
  }

  // Never land inside the middle of a long dead-ball span
  for (const sp of spans) {
    if (f >= sp.start && f < sp.end - preroll) {
      return Math.max(sp.start, sp.end - preroll);
    }
  }

  return Math.max(0, f);
}

/**
 * Computes when a highlight should end:
 * - Goals: keep ~6s of celebration, then exit before the 50-65s kick-off wait.
 * - Non-goals: keep at least `POST_ACTION_SEC`, extending up to `POST_LIVE_EXTEND_MAX_SEC`
 *   while play stays live, or stopping ~1.5s after play goes dead.
 */
function computeClipEndFrame(
  triggerFrame: number,
  isGoal: boolean,
  ballState: Uint8Array | undefined,
  totalFrames: number,
  fps: number,
): number {
  const maxFrame = Math.max(0, totalFrames - 1);
  if (isGoal) {
    const target = Math.min(maxFrame, Math.round(triggerFrame + POST_GOAL_CELEBRATION_SEC * fps));
    // Stop before the next kick-off if ball came back alive earlier
    if (ballState) {
      let sawDead = false;
      for (let f = Math.floor(triggerFrame); f <= target && f < ballState.length; f++) {
        const dead = (ballState[f] & 3) === 2;
        if (dead) sawDead = true;
        else if (sawDead && f > triggerFrame + fps * 2) return Math.max(triggerFrame + fps * 2, f - 1);
      }
    }
    return target;
  }

  const minEnd = Math.min(maxFrame, Math.round(triggerFrame + POST_ACTION_SEC * fps));
  const maxEnd = Math.min(maxFrame, Math.round(triggerFrame + POST_LIVE_EXTEND_MAX_SEC * fps));
  if (!ballState || ballState.length === 0) return minEnd;

  // If ball goes dead right after the moment, finish ~1.5s after it goes dead (never linger in a 30s wait)
  for (let f = Math.floor(triggerFrame); f <= maxEnd && f < ballState.length; f++) {
    if ((ballState[f] & 3) === 2) {
      const minAfterTrigger = Math.round(triggerFrame + DEAD_BALL_TAIL_SEC * fps);
      return Math.min(maxFrame, Math.max(minAfterTrigger, Math.round(f + DEAD_BALL_TAIL_SEC * fps)));
    }
  }
  return maxEnd;
}

/**
 * Builds the ordered, merged list of highlight clips for the buffered portion of a match.
 * Each clip starts 20–30s before the key moment (or 2.5s before a set-piece kick) and
 * contains explicit `cuts` for any long dead-ball waits inside the sequence.
 */
export function buildHighlightClips(opts: {
  mode: WatchMode;
  events: readonly MatchEvent[];
  notes: readonly Note[];
  ballState: Uint8Array | undefined;
  totalFrames: number;
  fps: number;
}): HighlightClip[] {
  const { mode, events, notes, ballState, totalFrames, fps } = opts;
  if (mode === "full" || totalFrames <= 1) return [];

  const spans = findDeadBallSpans(ballState, fps);
  const triggers: RawTrigger[] = [];

  // Track goals so shots/saves that are literally part of a goal don't create duplicate low-priority triggers
  const goalFrames = events.filter((e) => e.kind.type === "goal").map((e) => e.frame);
  const nearGoal = (f: number) => goalFrames.some((g) => g >= f && g - f <= fps * 3);

  // 1. Match events
  for (const e of events) {
    const k = e.kind;
    if (k.type === "goal") {
      triggers.push({ frame: e.frame, kind: "goal", isGoal: true, isSetPiece: false, decoy: false });
    } else if (k.type === "red") {
      triggers.push({ frame: e.frame, kind: "red", isGoal: false, isSetPiece: false, decoy: false });
    } else if (k.type === "injury") {
      triggers.push({ frame: e.frame, kind: "injury", isGoal: false, isSetPiece: false, decoy: false });
    } else if (k.type === "shot") {
      if (nearGoal(e.frame)) continue;
      if (mode === "key") {
        if (k.xg >= 0.2 || (k.on_target && k.xg >= 0.12)) {
          triggers.push({ frame: e.frame, kind: "chance", isGoal: false, isSetPiece: false, decoy: false });
        } else if ((k.xg >= 0.08 || k.on_target) && stableHash01(e.frame, 17) < 0.35) {
          // Occasional non-goal decoy chance so highlights aren't goal spoilers
          triggers.push({ frame: e.frame, kind: "chance", isGoal: false, isSetPiece: false, decoy: true });
        }
      } else if (mode === "extended") {
        if (k.xg >= 0.06 || k.on_target) {
          triggers.push({ frame: e.frame, kind: "chance", isGoal: false, isSetPiece: false, decoy: false });
        }
      } else {
        triggers.push({ frame: e.frame, kind: "chance", isGoal: false, isSetPiece: false, decoy: false });
      }
    } else if (k.type === "save") {
      if (nearGoal(e.frame)) continue;
      if (mode === "extended" || mode === "comprehensive") {
        triggers.push({ frame: e.frame, kind: "save", isGoal: false, isSetPiece: false, decoy: false });
      }
    } else if (k.type === "yellow") {
      if (mode === "extended" || mode === "comprehensive") {
        triggers.push({ frame: e.frame, kind: "card", isGoal: false, isSetPiece: false, decoy: false });
      }
    }
  }

  // 2. Match notes (penalties, woodwork, VAR, big saves, set pieces, flair, offsides)
  for (const n of notes) {
    const k = n.kind;
    if (k.type === "penalty") {
      const sp = findRestartKickFrame(spans, n.frame, fps);
      triggers.push({
        frame: sp && sp.resolved ? sp.end : n.frame,
        kind: "penalty",
        isGoal: false,
        isSetPiece: true,
        decoy: false,
        setPieceKickFrame: sp && sp.resolved ? sp.end : undefined,
      });
    } else if (k.type === "penalty_waved" || k.type === "simulation") {
      triggers.push({ frame: n.frame, kind: "penalty", isGoal: false, isSetPiece: false, decoy: false });
    } else if (k.type === "var_disallowed") {
      triggers.push({ frame: n.frame, kind: "var", isGoal: false, isSetPiece: false, decoy: false });
    } else if (k.type === "woodwork") {
      triggers.push({ frame: n.frame, kind: "woodwork", isGoal: false, isSetPiece: false, decoy: false });
    } else if (k.type === "double_save" || k.type === "goal_line_clearance") {
      triggers.push({ frame: n.frame, kind: "big_save", isGoal: false, isSetPiece: false, decoy: false });
    } else if (k.type === "corner" || k.type === "free_kick") {
      const sp = findRestartKickFrame(spans, n.frame, fps);
      if (!sp || !sp.resolved) {
        // Set piece has not been kicked yet in the lookahead buffer; wait until kick is buffered
        continue;
      }
      const kickFrame = sp.end;
      const followWindow = Math.round(14 * fps);
      const leadsToChance = hasChanceAfter(events, notes, kickFrame, kickFrame + followWindow, mode === "key");
      if (leadsToChance) {
        // Anchored right on the kick so the 25–30s dead wait is hard-cut completely!
        triggers.push({
          frame: kickFrame,
          kind: "set_piece",
          isGoal: false,
          isSetPiece: true,
          decoy: false,
          setPieceKickFrame: kickFrame,
        });
      } else if (mode === "comprehensive") {
        triggers.push({
          frame: kickFrame,
          kind: "set_piece",
          isGoal: false,
          isSetPiece: true,
          decoy: false,
          setPieceKickFrame: kickFrame,
        });
      } else if (mode === "extended") {
        // Show ~32% of non-chance corners/free kicks as suspense decoys in Extended
        if (stableHash01(kickFrame, k.type === "corner" ? 31 : 43) < 0.32) {
          triggers.push({
            frame: kickFrame,
            kind: "set_piece",
            isGoal: false,
            isSetPiece: true,
            decoy: true,
            setPieceKickFrame: kickFrame,
          });
        }
      } else if (mode === "key") {
        // Requirement #4: in Key mode, only set pieces that lead to a chance/goal,
        // plus occasional decoys (~16% corners, ~22% direct free kicks) so goals aren't spoiled.
        const decoyRate = k.type === "free_kick" ? 0.22 : 0.16;
        if (stableHash01(kickFrame, k.type === "corner" ? 53 : 67) < decoyRate) {
          triggers.push({
            frame: kickFrame,
            kind: "set_piece",
            isGoal: false,
            isSetPiece: true,
            decoy: true,
            setPieceKickFrame: kickFrame,
          });
        }
      }
    } else if (
      k.type === "bicycle_kick" ||
      k.type === "scorpion_kick" ||
      k.type === "nutmeg" ||
      k.type === "panenka" ||
      k.type === "olympic_goal"
    ) {
      if (k.type === "olympic_goal" || mode === "extended" || mode === "comprehensive") {
        triggers.push({ frame: n.frame, kind: "flair", isGoal: false, isSetPiece: false, decoy: false });
      }
    } else if (k.type === "offside") {
      if ((k.chance && (mode === "extended" || mode === "comprehensive")) || mode === "comprehensive") {
        triggers.push({ frame: n.frame, kind: "offside", isGoal: false, isSetPiece: false, decoy: false });
      }
    } else if (k.type === "tactical_foul" || k.type === "shirt_pull" || k.type === "hospital_pass") {
      if (mode === "comprehensive") {
        triggers.push({ frame: n.frame, kind: "foul", isGoal: false, isSetPiece: false, decoy: false });
      }
    } else if (k.type === "throw_in" && k.long && mode === "comprehensive") {
      const sp = findRestartKickFrame(spans, n.frame, fps);
      if (sp && sp.resolved) {
        triggers.push({
          frame: sp.end,
          kind: "set_piece",
          isGoal: false,
          isSetPiece: true,
          decoy: false,
          setPieceKickFrame: sp.end,
        });
      }
    }
  }

  if (triggers.length === 0) return [];
  triggers.sort((a, b) => a.frame - b.frame);

  // 3. Build raw windows
  const preroll = Math.round(RESTART_PREROLL_SEC * fps);
  const rawClips: HighlightClip[] = triggers.map((tr) => {
    let startFrame: number;
    if (tr.isSetPiece && tr.setPieceKickFrame !== undefined) {
      // Hard-cut straight to 2.5s before the corner / free kick / penalty strike!
      startFrame = Math.max(0, tr.setPieceKickFrame - preroll);
    } else {
      startFrame = computeLeadStartFrame(tr.frame, spans, ballState, fps);
    }
    const endFrame =
      tr.isSetPiece && tr.decoy
        ? Math.min(Math.max(0, totalFrames - 1), Math.round(tr.frame + 7.5 * fps))
        : computeClipEndFrame(tr.frame, tr.isGoal, ballState, totalFrames, fps);

    return {
      id: Math.round(tr.frame),
      startFrame,
      endFrame: Math.max(startFrame + Math.round(fps * 2), endFrame),
      triggerFrame: tr.frame,
      hasGoal: tr.isGoal,
      decoy: tr.decoy,
      cuts: [],
    };
  });

  // 4. Merge overlapping or adjacent clips (e.g. shot -> corner -> goal)
  rawClips.sort((a, b) => a.startFrame - b.startFrame || a.triggerFrame - b.triggerFrame);
  const mergeGap = Math.round(4 * fps);
  const merged: HighlightClip[] = [];
  for (const c of rawClips) {
    const prev = merged[merged.length - 1];
    if (prev && c.startFrame <= prev.endFrame + mergeGap) {
      prev.endFrame = Math.max(prev.endFrame, c.endFrame);
      prev.hasGoal = prev.hasGoal || c.hasGoal;
      prev.decoy = prev.decoy && c.decoy;
      if (c.hasGoal) prev.triggerFrame = c.triggerFrame;
    } else {
      merged.push({ ...c, cuts: [] });
    }
  }

  // 5. Attach hard-cuts for any long dead-ball wait strictly inside a merged clip
  const minCutSave = Math.round(2 * fps);
  const tailFrames = Math.round(DEAD_BALL_TAIL_SEC * fps);
  const goalTailFrames = Math.round(POST_GOAL_CELEBRATION_SEC * fps);

  for (const clip of merged) {
    for (const sp of spans) {
      if (!sp.resolved) continue;
      if (sp.end <= clip.startFrame || sp.start >= clip.endFrame) continue;

      // If this span starts right after a goal, preserve the celebration before cutting
      const goalRightBefore = goalFrames.some((g) => g >= sp.start - fps * 2.5 && g <= sp.start + fps * 1);
      const cutFrom = Math.max(clip.startFrame, sp.start + (goalRightBefore ? goalTailFrames : tailFrames));
      const cutTo = Math.min(clip.endFrame, sp.end - preroll);
      if (cutTo - cutFrom >= minCutSave) {
        clip.cuts.push({
          from: cutFrom,
          to: cutTo,
          reason: deadReasonAt(notes, events, sp.start, fps),
        });
      }
    }
  }

  return merged;
}

/**
 * Finds the active highlight clip at `frame` (excluding clips the user explicitly skipped).
 */
export function findActiveHighlight(
  clips: readonly HighlightClip[],
  frame: number,
  skippedIds?: ReadonlySet<number>,
): HighlightClip | null {
  for (const c of clips) {
    if (skippedIds?.has(c.id)) continue;
    if (frame >= c.startFrame - 0.01 && frame < c.endFrame - 0.01) {
      return c;
    }
  }
  return null;
}

/**
 * Checks whether advancing to `nextFrame` hits a hard-cut dead-ball skip:
 * - Inside a highlight: uses the clip's exact `cuts` (preserving goal celebrations & 2.5s pre-roll).
 * - Between highlights (in Highlight Mode): skips long dead-ball waits > 3.5s so the 2D view
 *   never stalls on 30-45s set-piece waits (and never overshoots an upcoming highlight's `startFrame`).
 */
export function resolveHardCut(opts: {
  mode: WatchMode;
  prevFrame: number;
  nextFrame: number;
  activeClip: HighlightClip | null;
  clips: readonly HighlightClip[];
  deadSpans: readonly DeadBallSpan[];
  notes: readonly Note[];
  events: readonly MatchEvent[];
  fps: number;
  breakAt: number | null;
  incidentFrame: number | null;
  skippedIds?: ReadonlySet<number>;
}): { frame: number; cut: HardCut | null } {
  const { mode, prevFrame, nextFrame, activeClip, clips, deadSpans, notes, events, fps, breakAt, incidentFrame, skippedIds } = opts;
  if (mode === "full" || nextFrame <= prevFrame) {
    return { frame: nextFrame, cut: null };
  }

  // Clamp before any break or incident
  let stopAt = Infinity;
  if (breakAt !== null && breakAt > prevFrame) stopAt = Math.min(stopAt, breakAt);
  if (incidentFrame !== null && incidentFrame > prevFrame) stopAt = Math.min(stopAt, incidentFrame);

  // 1. Inside an active highlight: honor its pre-computed dead-ball hard cuts
  if (activeClip) {
    for (const cut of activeClip.cuts) {
      if (nextFrame >= cut.from && nextFrame < cut.to) {
        const target = Math.min(cut.to, stopAt);
        if (target > nextFrame) {
          return { frame: target, cut: { ...cut, to: target } };
        }
      }
    }
    return { frame: Math.min(nextFrame, stopAt), cut: null };
  }

  // 2. Between highlights: never overshoot the start of the next unskipped highlight!
  let nextHighlightStart = Infinity;
  for (const c of clips) {
    if (skippedIds?.has(c.id)) continue;
    if (c.startFrame > prevFrame - 0.01) {
      nextHighlightStart = c.startFrame;
      break;
    }
  }
  const hardLimit = Math.min(stopAt, nextHighlightStart);

  // If advancing between highlights crosses into an upcoming highlight, land cleanly on its startFrame
  if (nextFrame >= nextHighlightStart && nextHighlightStart <= stopAt) {
    return { frame: nextHighlightStart, cut: null };
  }

  // Hard-cut long dead-ball waits between highlights too (landing at restart - 2.5s or nextHighlightStart),
  // including when emerging from a clip (e.g. post-goal celebration or saved shot) already inside the wait.
  const tailFrames = Math.round(DEAD_BALL_TAIL_SEC * fps);
  const preroll = Math.round(RESTART_PREROLL_SEC * fps);
  const minCutSave = Math.round(2 * fps);

  for (const sp of deadSpans) {
    if (!sp.resolved) continue;
    const cutFrom = sp.start + tailFrames;
    const cutTo = Math.min(sp.end - preroll, hardLimit);
    if (nextFrame >= cutFrom && nextFrame < cutTo && cutTo - nextFrame >= minCutSave) {
      return {
        frame: cutTo,
        cut: {
          from: Math.max(cutFrom, Math.floor(prevFrame)),
          to: cutTo,
          reason: deadReasonAt(notes, events, sp.start, fps),
        },
      };
    }
  }

  return { frame: Math.min(nextFrame, hardLimit), cut: null };
}
