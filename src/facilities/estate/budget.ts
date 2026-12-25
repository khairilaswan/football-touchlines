import type { Quality } from "../../screens/career/live/three/quality";

// What the estate spends per preset, beside the match budgets in `presets`.
export const budgets = {
  low: {
    ...{ maps: 0, anisotropy: 1, reflections: false, blend: false, rooms: false, mirror: 0 },
    ...{ cascades: 0, shadowSize: 0, shadowTaps: 0, softShadows: false, clouds: 1536, bloom: false, settle: 0 },
    ...{ trees: 0, cards: 0.08, leaves: 128, wind: false, near: 0, air: 8 },
  },
  medium: {
    ...{ maps: 512, anisotropy: 4, reflections: true, blend: false, rooms: false, mirror: 256 },
    ...{ cascades: 1, shadowSize: 2048, shadowTaps: 8, softShadows: false, clouds: 1536, bloom: false, settle: 8 },
    ...{ trees: 12, cards: 0.13, leaves: 256, wind: false, near: 40, air: 14 },
  },
  high: {
    ...{ maps: 1024, anisotropy: 8, reflections: true, blend: true, rooms: true, mirror: 512 },
    ...{ cascades: 3, shadowSize: 2048, shadowTaps: 10, softShadows: false, clouds: 3072, bloom: true, settle: 12 },
    ...{ trees: 40, cards: 0.18, leaves: 512, wind: true, near: 55, air: 17 },
  },
  ultra: {
    ...{ maps: 1024, anisotropy: 16, reflections: true, blend: true, rooms: true, mirror: 1024 },
    ...{ cascades: 4, shadowSize: 2048, shadowTaps: 16, softShadows: true, clouds: 3072, bloom: true, settle: 16 },
    ...{ trees: 90, cards: 0.18, leaves: 512, wind: true, near: 90, air: 20 },
  },
} satisfies Record<
  Quality,
  {
    /** Side of a surface map in pixels. 0 keeps plain colours. */
    maps: number;
    anisotropy: number;
    /** Light and mirror surfaces with the sky and the estate around them. */
    reflections: boolean;
    /** Read each map twice at shifted places, so that no pattern repeats. */
    blend: boolean;
    /** Furnished rooms behind the windows. */
    rooms: boolean;
    /** Side of the picture of the surroundings that glass mirrors. */
    mirror: number;
    /** Shadow maps of the sun: see cascades.ts. */
    cascades: number;
    shadowSize: number;
    /** Samples per shadow. */
    shadowTaps: number;
    /** Shadows blur with the distance to what throws them. */
    softShadows: boolean;
    /** Width of the cloud map. */
    clouds: number;
    /** Glow around lamps and glints. */
    bloom: boolean;
    /** Frames that smooth a still picture before the view stops drawing. */
    settle: number;
    /** Trees with all their leaves, the nearest ones. The others keep this share of their leaf cards. */
    trees: number;
    cards: number;
    /** Side of the picture of one spray of leaves, in pixels. */
    leaves: number;
    /** Leaves and grass that move while somebody walks or looks around. */
    wind: boolean;
    /** Metres to which small parts are drawn: frames, gutters, handles, and the full shape of cars and people. 0 leaves them out. */
    near: number;
    /** Points per metre at which the light in the dressing room is known, see roomLight.ts. */
    air: number;
  }
>;
export type EstateBudget = (typeof budgets)[Quality];
