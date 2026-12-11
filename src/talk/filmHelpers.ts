import type { FilmMomentRef, Id, MatchFilmView, SlotPlayerInfo, TapeHighlight } from "../types";

export interface TelestratorDot {
  slot: number;
  x: number;
  y: number;
  info: SlotPlayerInfo;
}

export interface TelestratorSelection {
  fixtureId?: number;
  minute: number;
  label: string;
  actorSlot: number;
  actorId: Id;
  actorName: string;
  targetSlot?: number;
  targetId?: Id;
  targetName?: string;
}

export function shortSurname(full: string): string {
  const parts = full.trim().split(/\s+/);
  return parts[parts.length - 1] || full;
}

/**
 * Finds the nearest interactive player dot within `maxRadius` CSS pixels.
 * Slightly prefers user-club dots when two dots are tightly overlapping.
 */
export function hitTestSlot(
  px: number,
  py: number,
  dots: TelestratorDot[],
  maxRadius = 18,
): TelestratorDot | null {
  let best: TelestratorDot | null = null;
  let bestScore = Number.POSITIVE_INFINITY;
  for (const d of dots) {
    const dist = Math.hypot(d.x - px, d.y - py);
    if (dist > maxRadius) continue;
    const score = d.info.us ? dist - 2 : dist;
    if (score < bestScore) {
      bestScore = score;
      best = d;
    }
  }
  return best;
}

/**
 * Builds a natural starter question for the manager composer from a 2D
 * Telestrator selection (single carrier or carrier -> unmarked teammate arrow).
 */
export function buildTelestratorStarter(sel: TelestratorSelection): string {
  const min = Math.max(1, Math.round(sel.minute));
  if (sel.targetName) {
    const targetShort = shortSurname(sel.targetName);
    return `Why didn't you pass to ${targetShort} at minute ${min}? Looking at the tape, he looked open.`;
  }
  return `Let's look at minute ${min} (${sel.label.toLowerCase()}) — walk me through what you saw on the ball there.`;
}

/**
 * Converts a Telestrator selection into the structured `FilmMomentRef` sent
 * to Rust inside `ScreenContext.film_moment`.
 */
export function buildTelestratorFilmRef(sel: TelestratorSelection): FilmMomentRef {
  const targetShort = sel.targetName ? shortSurname(sel.targetName) : null;
  return {
    fixture_id: sel.fixtureId ?? null,
    minute: Math.max(1, Math.round(sel.minute)),
    actor_id: sel.actorId,
    target_id: sel.targetId ?? null,
    label: sel.label,
    summary: targetShort
      ? `${sel.minute}' ${shortSurname(sel.actorName)} → ${targetShort} (${sel.label})`
      : `${sel.minute}' ${shortSurname(sel.actorName)} (${sel.label})`,
  };
}

/**
 * Converts an auto-flagged Coach's Tape highlight into a `FilmMomentRef`.
 */
export function highlightToFilmRef(h: TapeHighlight): FilmMomentRef {
  return {
    fixture_id: h.fixture_id,
    minute: h.minute,
    actor_id: h.actor_id,
    target_id: h.target_id ?? null,
    label: h.title,
    summary: h.detail,
  };
}

/**
 * Builds the topic summary for a 3-Way Film Room mediation session between
 * carrier and teammate.
 */
export function buildMediationReason(
  actorName: string,
  targetName: string,
  minute: number,
  summary?: string,
): string {
  const base = `Film-room review of minute ${minute}' between ${shortSurname(actorName)} and ${shortSurname(targetName)}`;
  return summary ? `${base}: ${summary}` : `${base} — getting on the same wavelength in the final third.`;
}

export function categoryBadge(category: string): { label: string; tone: "warn" | "bad" | "good" | "muted" } {
  switch (category) {
    case "wasteful_shot":
      return { label: "Shot vs open pass", tone: "bad" };
    case "missed_pass":
      return { label: "Missed option", tone: "warn" };
    case "off_ball_lapse":
      return { label: "Off-ball tracking", tone: "warn" };
    case "standout_play":
      return { label: "Standout play", tone: "good" };
    default:
      return { label: "Match tape", tone: "muted" };
  }
}

/**
 * Filters Coach's Tape highlights relevant to a specific player (as actor or
 * target), falling back to all match highlights if none specifically name them.
 */
export function highlightsForPlayer(film: MatchFilmView | null, playerId: Id): TapeHighlight[] {
  if (!film || film.highlights.length === 0) return [];
  const direct = film.highlights.filter((h) => h.actor_id === playerId || h.target_id === playerId);
  return direct.length > 0 ? direct : film.highlights;
}

export interface ReplayWindow {
  startFrame: number;
  focusFrame: number;
  endFrame: number;
}

/**
 * Converts a 1-indexed match minute + second into a replay frame window
 * `[startFrame, focusFrame, endFrame]` using the replay's period markers and FPS.
 * Engine minutes are 1-indexed (e.g. minute 6, second 12 = 5m 12s elapsed).
 */
export function minuteToReplayWindow(
  periods: { start_minute: number; length_minutes: number; frame: number }[],
  fps: number,
  totalFrames: number,
  minute: number,
  second = 0,
  leadSeconds = 4,
  trailSeconds = 5,
): ReplayWindow {
  if (totalFrames <= 0 || fps <= 0) {
    return { startFrame: 0, focusFrame: 0, endFrame: 0 };
  }
  const elapsedMatchMin = Math.max(0, minute - 1);
  const safeSec = Math.max(0, Math.min(59, second));

  // Find the matching period mark (e.g. 1st half start_minute 0 covers 1'–45'; 2nd half start_minute 45 covers 46'–90').
  let mark = periods[0];
  for (const p of periods) {
    if (p.start_minute <= elapsedMatchMin) {
      mark = p;
    }
  }
  const focusRaw = mark
    ? mark.frame + ((elapsedMatchMin - mark.start_minute) * 60 + safeSec) * fps
    : (elapsedMatchMin * 60 + safeSec) * fps;

  const focusFrame = Math.max(0, Math.min(totalFrames - 1, Math.round(focusRaw)));
  const startFrame = Math.max(0, focusFrame - Math.round(leadSeconds * fps));
  const endFrame = Math.min(totalFrames - 1, focusFrame + Math.round(trailSeconds * fps));
  return { startFrame, focusFrame, endFrame };
}

/**
 * Resolves a Coach's Tape highlight to its exact replay clip window, preferring
 * the engine's recorded `frame` when available and falling back to 1-indexed minute math.
 */
export function highlightToReplayWindow(
  periods: { start_minute: number; length_minutes: number; frame: number }[],
  fps: number,
  totalFrames: number,
  highlight: Pick<TapeHighlight, "minute" | "second" | "frame">,
  leadSeconds = 4,
  trailSeconds = 5,
): ReplayWindow {
  if (totalFrames <= 0 || fps <= 0) {
    return { startFrame: 0, focusFrame: 0, endFrame: 0 };
  }
  if (typeof highlight.frame === "number" && highlight.frame > 0) {
    const focusFrame = Math.max(0, Math.min(totalFrames - 1, Math.round(highlight.frame)));
    const startFrame = Math.max(0, focusFrame - Math.round(leadSeconds * fps));
    const endFrame = Math.min(totalFrames - 1, focusFrame + Math.round(trailSeconds * fps));
    return { startFrame, focusFrame, endFrame };
  }
  return minuteToReplayWindow(periods, fps, totalFrames, highlight.minute, highlight.second, leadSeconds, trailSeconds);
}

/** Removes redundant leading minute stamps like "6' — " when the minute is already displayed as a badge. */
export function stripLeadingMinute(title: string, minute?: number): string {
  const trimmed = title.trim();
  const stripped = trimmed.replace(/^\d+(?:\+\d+)?'\s*[—–\-:·]\s*/, "");
  if (stripped && stripped !== trimmed) return stripped;
  if (minute !== undefined) {
    const exact = new RegExp(`^${minute}'\\s*`);
    return trimmed.replace(exact, "").trim() || trimmed;
  }
  return trimmed;
}

/** Returns which match period a frame belongs to (0 = 1st half, 1 = 2nd half, 2/3 = ET). */
export function periodIndexAt(
  periods: { start_minute: number; length_minutes: number; frame: number }[] | undefined,
  frame: number,
): number {
  if (!periods || periods.length === 0) return 0;
  let k = 0;
  for (let i = 0; i < periods.length; i++) {
    if (periods[i].frame <= frame) k = i;
  }
  return k;
}

/**
 * Computes whether the user's team is attacking left-to-right (`true`) or
 * right-to-left (`false`) on the 2D pitch at the moment of a Coach's Tape clip,
 * matching the half-time / extra-time end swaps on the live & post-match replay.
 */
export function isAttackingRight(
  userIsHome: boolean,
  periods: { start_minute: number; length_minutes: number; frame: number }[] | undefined,
  highlight: Pick<TapeHighlight, "minute" | "frame">,
): boolean {
  let periodIdx = 0;
  if (periods && periods.length > 0) {
    if (typeof highlight.frame === "number" && highlight.frame > 0) {
      periodIdx = periodIndexAt(periods, highlight.frame);
    } else {
      const elapsedMin = Math.max(0, highlight.minute - 1);
      for (let i = 0; i < periods.length; i++) {
        if (periods[i].start_minute <= elapsedMin) periodIdx = i;
      }
    }
  } else {
    // Fallback when replay periods aren't loaded: standard halves (46'–90' = 2nd half, 106'+ = 2nd ET).
    if (highlight.minute >= 46 && highlight.minute <= 90) {
      periodIdx = 1;
    } else if (highlight.minute >= 106) {
      periodIdx = 3;
    } else {
      periodIdx = 0;
    }
  }
  const swapped = periodIdx % 2 === 1;
  return userIsHome !== swapped;
}

/** Formats the staff attribution byline ("Asst. Manager Parrilla") when present. */
export function formatStaffByline(h: Pick<TapeHighlight, "staff_role" | "staff_name">): string | null {
  const role = h.staff_role?.trim();
  const name = h.staff_name?.trim();
  if (role && name) return `${role} ${name}`;
  if (role) return role;
  return null;
}

export interface ThumbnailGeometry {
  actor: { x: number; y: number };
  target: { x: number; y: number } | null;
  shotGoal: { x: number; y: number } | null;
  openSpaceM: number | null;
  isPositive: boolean;
  isOffBall: boolean;
  attacksRight: boolean;
}

/**
 * Produces normalized SVG coordinates (0..100 x, 0..64 y) for a Coach's Tape
 * mini-pitch thumbnail, optionally flipped 180° when the team attacks right-to-left
 * in that half so the thumbnail matches the 2D replay pitch orientation.
 */
export function buildThumbnailGeometry(h: TapeHighlight, attacksRight = true): ThumbnailGeometry {
  const clamp01 = (v: number) => Math.max(0.08, Math.min(0.94, v));
  const toSvg = ([rawX, rawY]: [number, number]) => {
    const nx = attacksRight ? rawX : 1 - rawX;
    const ny = attacksRight ? rawY : 1 - rawY;
    return {
      x: 6 + clamp01(nx) * 88,
      y: 4 + clamp01(ny) * 56,
    };
  };

  // Fallback normalized positions if backend didn't attach coordinates yet.
  const detailLower = h.detail.toLowerCase();
  const yFromText = detailLower.includes("left")
    ? 0.24
    : detailLower.includes("right")
      ? 0.76
      : 0.48;
  const fallbackActor: [number, number] =
    h.category === "wasteful_shot"
      ? [0.76, yFromText]
      : h.category === "standout_play"
        ? [0.80, 0.46]
        : h.category === "off_ball_lapse"
          ? [0.42, 0.50]
          : [0.64, yFromText < 0.5 ? 0.64 : 0.36];
  const fallbackTarget: [number, number] | null = h.target_name
    ? [
        h.category === "wasteful_shot" ? 0.84 : 0.78,
        yFromText < 0.5 ? 0.24 : 0.74,
      ]
    : null;

  const actor = toSvg(h.actor_pos ?? fallbackActor);
  const target = h.target_pos
    ? toSvg(h.target_pos)
    : fallbackTarget
      ? toSvg(fallbackTarget)
      : null;

  const isShot = h.category === "wasteful_shot" || h.action_kind === "shot";
  const shotGoal = isShot ? { x: attacksRight ? 96 : 4, y: 32 } : null;

  return {
    actor,
    target,
    shotGoal,
    openSpaceM: h.open_space_m ?? null,
    isPositive: h.category === "standout_play",
    isOffBall: h.category === "off_ball_lapse",
    attacksRight,
  };
}

/** Clearer film-room credibility prefix so players immediately know what the badge measures. */
export function formatCredibilityText(label: string): string {
  const trimmed = label.trim();
  if (!trimmed) return "Film credibility: Unproven";
  return `Film credibility: ${trimmed}`;
}

export interface CredibilityMeter {
  /** 0..4 tier index matching film.rs credibility_label thresholds. */
  tier: 0 | 1 | 2 | 3 | 4;
  tone: "bad" | "warn" | "neutral" | "good" | "great";
  score: number;
  label: string;
}

/** Maps manager_credibility score into a 5-segment visual gauge model. */
export function credibilityMeter(score: number, label: string): CredibilityMeter {
  const tier: 0 | 1 | 2 | 3 | 4 =
    score >= 25 ? 4 : score >= 8 ? 3 : score >= -7 ? 2 : score >= -24 ? 1 : 0;
  const tone: CredibilityMeter["tone"] =
    tier === 4 ? "great" : tier === 3 ? "good" : tier === 2 ? "neutral" : tier === 1 ? "warn" : "bad";
  return {
    tier,
    tone,
    score,
    label: formatCredibilityText(label),
  };
}


