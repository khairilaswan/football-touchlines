/** Wind in the leaves. It blows while somebody moves about, and dies down soon after, so that a view at rest needs no more frames. */
export class Breeze {
  /** Seconds of wind so far. */
  time = 0;
  /** 0 to 1. */
  strength = 0;
  private quiet = Infinity;
  /** Somebody walks or looks around. */
  stir() {
    this.quiet = 0;
  }
  /** Advance by some seconds. True while anything still moves. */
  next(seconds: number) {
    const step = Math.min(0.1, seconds);
    this.quiet += step;
    this.strength = this.quiet < 2 ? Math.min(1, this.strength + step / 1.5) : Math.max(0, this.strength - step / 2.5);
    if (this.strength) this.time += step;
    return this.strength > 0;
  }
  /** At once, for a view without wind. */
  stop() {
    this.strength = 0;
    this.quiet = Infinity;
  }
}
