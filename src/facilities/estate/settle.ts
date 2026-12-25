/** Counts the frames that a still view takes to become smooth, so that it can stop drawing. */
export class Settle {
  private drawn = 0;
  constructor(readonly limit: number) {}
  /** Something changed. The next frame is a moving one. */
  restart() {
    this.drawn = 0;
  }
  /** Place of the coming frame: 0 in motion, then 1 to `limit`. */
  next(moving: boolean) {
    if (moving) this.drawn = 0;
    return this.drawn++;
  }
  get done() {
    return this.drawn > this.limit;
  }
}
