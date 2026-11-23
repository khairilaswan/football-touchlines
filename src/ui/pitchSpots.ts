import type { Position } from "../types";

/**
 * The named spots on a pitch, used by the tactics board (players snap to
 * them) and by the position picker in the player search. x runs up the
 * pitch (0 own goal line), y across it (0 the left touchline), in the
 * tactics board's units. `position` is the game's position for the spot.
 */
export interface PitchSpot {
  key: string;
  label: string;
  name: string;
  position: Position;
  x: number;
  y: number;
}

const L = 0.1;
const LC = 0.3;
const C = 0.5;
const RC = 0.7;
const R = 0.9;

export const PITCH_SPOTS: PitchSpot[] = [
  { key: "GK", label: "GK", name: "Goalkeeper", position: "GK", x: 0.04, y: C },

  { key: "LB", label: "LB", name: "Left back", position: "LB", x: 0.22, y: L },
  { key: "LCB", label: "LCB", name: "Left centre-back", position: "CB", x: 0.2, y: LC },
  { key: "CB", label: "CB", name: "Centre-back", position: "CB", x: 0.2, y: C },
  { key: "RCB", label: "RCB", name: "Right centre-back", position: "CB", x: 0.2, y: RC },
  { key: "RB", label: "RB", name: "Right back", position: "RB", x: 0.22, y: R },

  { key: "LWB", label: "LWB", name: "Left wing-back", position: "LB", x: 0.35, y: L },
  { key: "LDM", label: "LDM", name: "Left defensive midfielder", position: "DM", x: 0.33, y: LC },
  { key: "CDM", label: "CDM", name: "Defensive midfielder", position: "DM", x: 0.33, y: C },
  { key: "RDM", label: "RDM", name: "Right defensive midfielder", position: "DM", x: 0.33, y: RC },
  { key: "RWB", label: "RWB", name: "Right wing-back", position: "RB", x: 0.35, y: R },

  { key: "LM", label: "LM", name: "Left midfielder", position: "LW", x: 0.45, y: L },
  { key: "LCM", label: "LCM", name: "Left central midfielder", position: "CM", x: 0.43, y: LC },
  { key: "CM", label: "CM", name: "Central midfielder", position: "CM", x: 0.43, y: C },
  { key: "RCM", label: "RCM", name: "Right central midfielder", position: "CM", x: 0.43, y: RC },
  { key: "RM", label: "RM", name: "Right midfielder", position: "RW", x: 0.45, y: R },

  { key: "LW", label: "LW", name: "Left winger", position: "LW", x: 0.58, y: L },
  { key: "LAM", label: "LAM", name: "Left attacking midfielder", position: "AM", x: 0.54, y: LC },
  { key: "CAM", label: "CAM", name: "Attacking midfielder", position: "AM", x: 0.54, y: C },
  { key: "RAM", label: "RAM", name: "Right attacking midfielder", position: "AM", x: 0.54, y: RC },
  { key: "RW", label: "RW", name: "Right winger", position: "RW", x: 0.58, y: R },

  { key: "SS", label: "SS", name: "Second striker", position: "ST", x: 0.62, y: C },
  { key: "LCF", label: "LCF", name: "Left centre-forward", position: "ST", x: 0.69, y: 0.38 },
  { key: "ST", label: "ST", name: "Striker", position: "ST", x: 0.73, y: C },
  { key: "RCF", label: "RCF", name: "Right centre-forward", position: "ST", x: 0.69, y: 0.62 },
];

const dist = (a: { x: number; y: number }, b: { x: number; y: number }) => Math.hypot((a.x - b.x) / 0.82, a.y - b.y);

/** The nearest named spot to a point, optionally only spots of one position. */
export function nearestSpot(x: number, y: number, position?: Position): PitchSpot {
  const pool = position ? PITCH_SPOTS.filter((s) => s.position === position) : PITCH_SPOTS;
  const list = pool.length ? pool : PITCH_SPOTS;
  return list.reduce((best, s) => (dist(s, { x, y }) < dist(best, { x, y }) ? s : best), list[0]);
}

/** The name to show for a slot: its nearest named spot of the same position. */
export function spotLabel(x: number, y: number, position: Position): string {
  return nearestSpot(x, y, position).label;
}
