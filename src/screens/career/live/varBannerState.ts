import type { Id, MatchEvent, Note } from "../../../types";

export type VarCrowdVerdict = "var_roar" | "var_boo";

export interface VarVerdictFlash {
  title: string;
  sub: string;
  tone: "red";
}

export interface VarBannerVerdict {
  text: string;
  tone: "good" | "bad";
  dismissMs: number;
  crowdMoment: VarCrowdVerdict;
  flash?: VarVerdictFlash;
  resumePlayback?: boolean;
}

export interface VarBannerState {
  /** Monotonic identifier unique per phase so animations and dismiss checks never collide. */
  key: number;
  phase: "check" | "verdict";
  text: string;
  tone: "check" | "good" | "bad";
  /** Auto-advance (check -> verdict) or auto-dismiss (verdict -> null) timeout in ms. */
  durationMs: number;
  next?: VarBannerVerdict;
}

export const VAR_DISALLOWED_CHECK_MS = 1450;
export const VAR_DISALLOWED_VERDICT_MS = 2400;
export const VAR_CONFIRM_CHECK_MS = 1500;
export const VAR_CONFIRM_VERDICT_MS = 1600;

export function detectVarBanner(opts: {
  from: number;
  frame: number;
  varEnabled: boolean;
  effSpeed: number;
  replayActive: boolean;
  playing: boolean;
  notes: readonly Note[];
  events: readonly MatchEvent[];
  playerName: (id: Id) => string;
  nextKey: () => number;
}): { banner: VarBannerState; holdPlayback: boolean } | null {
  const { from, frame, varEnabled, effSpeed, replayActive, playing, notes, events, playerName, nextKey } = opts;
  if (frame <= from || !varEnabled || effSpeed > 8 || replayActive) return null;

  const disallowed = notes.find((n) => n.frame > from && n.frame <= frame && n.kind.type === "var_disallowed");
  if (disallowed && disallowed.kind.type === "var_disallowed") {
    const reason = disallowed.kind.reason;
    const homeScoring = disallowed.team === 0;
    const scorerName = playerName(disallowed.kind.scorer);
    const holdPlayback = playing && effSpeed <= 4;
    return {
      holdPlayback,
      banner: {
        key: nextKey(),
        phase: "check",
        text: `VAR CHECK — Reviewing ${scorerName}'s goal…`,
        tone: "check",
        durationMs: VAR_DISALLOWED_CHECK_MS,
        next: {
          text: `NO GOAL! VAR DISALLOWED — ${reason}`,
          tone: "bad",
          dismissMs: VAR_DISALLOWED_VERDICT_MS,
          crowdMoment: homeScoring ? "var_boo" : "var_roar",
          flash: {
            title: "NO GOAL!",
            sub: `VAR rules out ${scorerName}'s strike · ${reason}`,
            tone: "red",
          },
          resumePlayback: holdPlayback,
        },
      },
    };
  }

  const hit = events.find((e) => e.frame > from && e.frame <= frame && (e.kind.type === "goal" || e.kind.type === "red"));
  if (!hit) return null;

  const isGoal = hit.kind.type === "goal";
  const homeEvent = hit.team === 0;
  const label = isGoal ? "Checking possible offside / foul in build-up…" : "Reviewing serious foul play…";
  const verdict = isGoal ? "VAR CONFIRMED — Goal stands!" : "VAR CONFIRMED — Red card stands";
  const goodForHome = homeEvent === isGoal;

  return {
    holdPlayback: false,
    banner: {
      key: nextKey(),
      phase: "check",
      text: `VAR CHECK — ${label}`,
      tone: "check",
      durationMs: VAR_CONFIRM_CHECK_MS,
      next: {
        text: verdict,
        tone: goodForHome ? "good" : "bad",
        dismissMs: VAR_CONFIRM_VERDICT_MS,
        crowdMoment: goodForHome ? "var_roar" : "var_boo",
      },
    },
  };
}

/**
 * Advances a VAR banner after its current phase timer elapses:
 * - `"check"` with a pending verdict transitions to `"verdict"` with a fresh key and finite dismiss duration.
 * - `"verdict"` (or any banner without a next verdict) transitions to `null` so it always disappears.
 */
export function advanceVarBanner(current: VarBannerState, nextKey: () => number): VarBannerState | null {
  if (current.phase === "check" && current.next) {
    return {
      key: nextKey(),
      phase: "verdict",
      text: current.next.text,
      tone: current.next.tone,
      durationMs: clampVarDurationMs(current.next.dismissMs),
    };
  }
  return null;
}

export function clampVarDurationMs(ms: number): number {
  if (!Number.isFinite(ms) || ms <= 0) return VAR_CONFIRM_VERDICT_MS;
  return Math.max(100, Math.min(10_000, Math.round(ms)));
}
