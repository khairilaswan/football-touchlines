/** Seconds into the walk-out. The 3D scenes, their cameras and the 2D pitch all cut on these. */
export const WALKOUT_PROCESSION_CUT = 4.7;
export const WALKOUT_PROCESSION_END = 9.0;
export const WALKOUT_LINEUP_CUT = 10.9;
export const WALKOUT_LINEUP_END = 12.8;
export const WALKOUT_HUDDLE_END = 16.0;
export const WALKOUT_TOTAL_DURATION = 16.2;

export type WalkoutBeat = "procession" | "lineup" | "huddle" | "done";

export function walkoutBeatAt(elapsedSec: number): WalkoutBeat {
  if (elapsedSec < WALKOUT_PROCESSION_END) return "procession";
  if (elapsedSec < WALKOUT_LINEUP_END) return "lineup";
  if (elapsedSec < WALKOUT_HUDDLE_END) return "huddle";
  return "done";
}
