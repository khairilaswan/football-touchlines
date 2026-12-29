// These ceilings bound work in drawing pixels, not CSS pixels. The tactics
// canvas keeps its own resolution so labels never track the adaptive scale.
export const presets = {
  low: {
    label: "Low",
    pixels: 740000,
    dpr: 1,
    msaa: 0,
    shadow: 0,
    turf: 1536,
    atlas: 256,
    blades: 0,
    taps: 0,
    spectators: 0,
    rows: 0,
    detail: 0,
  },
  medium: {
    label: "Medium",
    pixels: 1450000,
    dpr: 1.25,
    msaa: 0,
    shadow: 1024,
    turf: 2048,
    atlas: 384,
    blades: 0,
    taps: 6,
    spectators: 440,
    rows: 4,
    detail: 1,
  },
  high: {
    label: "High",
    pixels: 2600000,
    dpr: 1.65,
    msaa: 4,
    shadow: 2048,
    turf: 3072,
    atlas: 512,
    blades: 24000,
    taps: 12,
    spectators: 1400,
    rows: 8,
    detail: 2,
  },
  ultra: {
    label: "Ultra",
    pixels: 4100000,
    dpr: 2,
    msaa: 4,
    shadow: 4096,
    turf: 4096,
    atlas: 768,
    blades: 70000,
    taps: 22,
    spectators: 3000,
    rows: 14,
    detail: 3,
  },
} as const;
export type Quality = keyof typeof presets;
export type Budget = (typeof presets)[Quality];
export function savedQuality(value: string | null, cores: number): Quality {
  if (value && Object.hasOwnProperty.call(presets, value)) return value as Quality;
  return cores > 0 && cores <= 4 ? "medium" : "high";
}
export function pixelRatio(q: Budget, w: number, h: number, dpr: number, maxSize: number) {
  return Math.min(dpr || 1, q.dpr, maxSize / Math.max(1, w, h), Math.sqrt(q.pixels / Math.max(1, w * h)));
}

// Avoid reallocating the colour and depth buffers after isolated expensive
// frames, seeks, pauses or time in the background. Settle at a discrete scale.
export class ResolutionGovernor {
  private start = 0;
  private last = 0;
  private frames = 0;
  private tier = 0;
  private fast = 0;
  private slow = 0;
  get scale() {
    return [1, 0.86, 0.72][this.tier];
  }
  /** Three readings in a row under 24 frames a second at the smallest size. */
  get overloaded() {
    return this.slow >= 3;
  }
  observe(now: number, playing: boolean) {
    const gap = now - this.last;
    this.last = now;
    if (!playing || !this.frames || gap > 1000 || gap < 0) {
      this.start = now;
      this.frames = playing ? 1 : 0;
      this.fast = 0;
      return;
    }
    if (++this.frames < 46) return;
    const ms = (now - this.start) / (this.frames - 1);
    this.slow = this.tier === 2 && ms > 42 ? this.slow + 1 : 0;
    if (ms > 38) this.tier = Math.min(2, this.tier + 1);
    this.fast = ms < 21 ? this.fast + 1 : 0;
    if (this.fast === 3) {
      this.tier = Math.max(0, this.tier - 1);
      this.fast = 0;
    }
    this.start = now;
    this.frames = 1;
  }
}

// While a live match plays, the screen redraws the moment it already shows
// about ten times a second. That is no pause, and must not restart the readings
// above. A picture that stays put for a quarter of a second is one.
export class PlayClock {
  private shown = -Infinity;
  /** `step` is how far the match moved since the last drawing, below 0 for a jump. */
  read(now: number, step: number): "playing" | "again" | "paused" {
    if (step > 0) return "playing";
    return step === 0 && now - this.shown < 250 ? "again" : "paused";
  }
  /** Call when a new moment is drawn. Counting from its end allows for slow PCs. */
  drawn(now: number) {
    this.shown = now;
  }
}

// Hysteresis stops a player on the boundary flickering between two meshes.
export function playerLevel(px: number, detail: number, previous: number) {
  const size = px * [0.63, 0.8, 1, 1.25][detail];
  if (detail >= 2 && size > (previous === -1 ? 222 : 265)) return -1;
  if (detail > 0 && size > (previous <= 0 ? 82 : 96)) return 0;
  if (detail < 2 && size < (previous === 3 ? 25 : 21)) return 3;
  return size > (previous === 2 ? 39 : 32) ? 1 : 2;
}
