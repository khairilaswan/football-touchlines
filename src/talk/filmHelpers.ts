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
