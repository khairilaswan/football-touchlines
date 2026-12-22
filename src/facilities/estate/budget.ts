import type { Quality } from "../../screens/career/live/three/quality";

// What the estate spends per preset, beside the match budgets in `presets`.
export const budgets = {
  low: { maps: 0, anisotropy: 1, reflections: false, blend: false, rooms: false },
  medium: { maps: 512, anisotropy: 4, reflections: true, blend: false, rooms: false },
  high: { maps: 1024, anisotropy: 8, reflections: true, blend: true, rooms: true },
  ultra: { maps: 1024, anisotropy: 16, reflections: true, blend: true, rooms: true },
} satisfies Record<
  Quality,
  {
    /** Side of a surface map in pixels. 0 keeps plain colours. */
    maps: number;
    anisotropy: number;
    /** Light and mirror surfaces with the sky map. */
    reflections: boolean;
    /** Read each map twice at shifted places, so that no pattern repeats. */
    blend: boolean;
    /** Furnished rooms behind the windows. */
    rooms: boolean;
  }
>;
export type EstateBudget = (typeof budgets)[Quality];
