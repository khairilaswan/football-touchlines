// The view a match opens in. A player who has never picked one starts in 3D,
// unless the PC is too weak for it.
import type { AiAllocation } from "../../../types";
import { CAMERA_MODES, type CameraMode } from "./three/cameras";

export type ViewMode = "flat" | CameraMode;
const known = new Set<string>(["flat", ...CAMERA_MODES.map((m) => m.id)]);

export function savedView(value: string | null): ViewMode | null {
  return value && known.has(value) ? (value as ViewMode) : null;
}

/** `software` says whether WebGL runs without a graphics card. It opens a test
 * canvas, so ask only when nothing is saved. */
export function openingView(saved: string | null, software: () => boolean, first: ViewMode = "director"): ViewMode {
  return savedView(saved) ?? (first !== "flat" && software() ? "flat" : first);
}

/** A small PC whose memory leaves room for Low detail at best. A bigger PC can
 * be held to Low too, by a large local AI model, and still draws 3D well. */
export function shortOfMemory(plan: Pick<AiAllocation, "profile" | "quality"> | null | undefined): boolean {
  return plan?.profile === "compact" && plan.quality === "low";
}
