import type { Plan } from "./plan";
import { ways } from "./spread";
export const cameras = ["Orbit", "Drone", "Walk", "Manager", "Cinema", "Guided", "Works", "Inside"] as const;
/** The tour offers all of `cameras`. "Training" is the touchline of the training ground, for its own view. */
export type CameraMode = (typeof cameras)[number] | "Training";
export type Sky = "Day" | "Dusk" | "Overcast";

export function stops(plan: Plan) {
  return plan.lots.filter((p) => p.row.level || p.works).sort((a, b) => Number(!!b.works) - Number(!!a.works));
}
export function walkingSpace(plan: Plan, x: number, z: number) {
  if (Math.abs(x - plan.frame.x) > plan.frame.width / 2 || z > 118 || z < ways(plan.spread).Z(-118)) return false;
  return !plan.lots.some((p) => {
    if (!p.row.level || p.row.kind === "pitch" || p.row.kind === "training_ground") return false;
    const [w, d] = p.turn % 2 ? [p.depth, p.width] : [p.width, p.depth];
    return (
      Math.abs(p.x - x) < w * (p.row.kind === "stadium" ? 0.49 : 0.39) && Math.abs(p.z - z) < d * (p.row.kind === "stadium" ? 0.49 : 0.39)
    );
  });
}
