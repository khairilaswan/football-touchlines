import { type Clip, type Motion, Pose } from "./capture";
import { ease } from "./motion";

// One phase clock for all the clips that can contribute to a step. The match
// advances that clock by distance. A change of clip must not change which
// foot lands, even when looking at a recording in a mirror.
interface Cycle {
  clip: Clip;
  speed: number;
  left: number;
  skew: number;
}

const cycles = new WeakMap<Clip, Cycle>();

function cycle(clip: Clip): Cycle {
  const cached = cycles.get(clip);
  if (cached) return cached;
  const { data, frames } = clip;
  const frame = data.length / frames;
  // The last two samples of each frame are the left and right boot loads.
  function landing(foot: number) {
    const down = (i: number) => data[(i + 1) * frame - 2 + foot] > 500;
    for (let i = 0; i < frames; i++) {
      if (down(i) && !down((i + frames - 1) % frames)) return i / frames;
    }
    throw new Error("Stride has no landing");
  }
  const left = landing(0);
  const skew = (landing(1) - left + 1) % 1 - 0.5;
  // Beyond this limit the correction could briefly play the take backwards.
  if (Math.abs(skew) * Math.PI >= 1) throw new Error("Incompatible stride contacts");
  const c = { clip, left, skew, speed: (clip.length * clip.fps) / frames };
  cycles.set(clip, c);
  return c;
}

function sample(c: Cycle, phase: number, out: Pose) {
  // A side step's trailing boot lands later than halfway round. Ease the
  // clock through that offset, with equal velocity on both sides of the seam.
  const shift = c.skew ? c.skew * Math.sin(Math.PI * phase) ** 2 : 0;
  return out.read(c.clip, phase + c.left + shift);
}

/** Follows a value the way a body does, without a jerk at either end. */
export class Spring {
  value = 0;
  private speed = 0;

  to(target: number, rate: number, dt: number, reset: boolean) {
    if (reset) {
      this.speed = 0;
      return (this.value = target);
    }
    const gap = this.value - target;
    const pull = (this.speed + rate * gap) * dt;
    const keep = Math.exp(-rate * dt);
    this.speed = (this.speed - rate * pull) * keep;
    return (this.value = target + (gap + pull) * keep);
  }
}

const other = new Pose();

/** Same speed curve for the distance clock and the body. */
export class Gait {
  private readonly steps;

  constructor(motion: Motion, names: string[]) {
    this.steps = names.map((name) => ({ cycle: cycle(motion[name]), legs: new Spring(), arms: new Spring() }));
    this.advance(0, 0, true);
  }

  private interval(speed: number) {
    const steps = this.steps;
    let i = 0;
    while (i < steps.length - 2 && speed > steps[i + 1].cycle.speed) i++;
    return i;
  }

  private fraction(speed: number, i: number) {
    const a = this.steps[i].cycle, b = this.steps[i + 1].cycle;
    return ease((speed - a.speed) / (b.speed - a.speed));
  }

  length(speed: number) {
    const i = this.interval(speed);
    const a = this.steps[i].cycle.clip.length, b = this.steps[i + 1].cycle.clip.length;
    return a + (b - a) * this.fraction(speed, i);
  }

  advance(speed: number, dt: number, reset: boolean) {
    const i = this.interval(speed), fraction = this.fraction(speed, i);
    // Follow contributions, not the speed itself. A braking player can pass
    // through a narrow speed band in one frame without snapping between takes.
    for (let j = 0; j < this.steps.length; j++) {
      const w = j === i ? 1 - fraction : j === i + 1 ? fraction : 0;
      const step = this.steps[j];
      step.legs.to(w, 26, dt, reset);
      step.arms.to(w, 16, dt, reset);
    }
  }

  read(phase: number, out: Pose, mirror = false) {
    let length = 0, legs = 0, arms = 0;
    for (const step of this.steps) {
      const l = step.legs.value, a = step.arms.value;
      if (Math.max(l, a) < 0.001) continue;
      sample(step.cycle, mirror ? phase + 0.5 : phase, other);
      length += l * step.cycle.clip.length;
      legs += l;
      arms += a;
      if (legs === l && arms === a) out.copy(other);
      else out.mix(other, l / legs, a / arms);
    }
    if (mirror) out.mirror();
    return length / legs;
  }
}

/** Stable choices per player and pace, independent of shirt number parity. */
export function gaits(motion: Motion, seed: number) {
  let bits = Math.imul(seed ^ (seed >>> 16), 0x7feb352d);
  bits = Math.imul(bits ^ (bits >>> 15), 0x846ca68b);
  bits ^= bits >>> 16;
  const forward = new Gait(motion, [
    ["stroll", "easy", "stroll3"][(bits >>> 0) % 3],
    ["walk", "walk2", "walk3", "walk4"][(bits >>> 2) & 3],
    ["jog", "jog2", "jog3", "jog4"][(bits >>> 4) & 3],
    ["run", "run2", "run3", "run4"][(bits >>> 6) & 3],
    bits & 256 ? "drive" : "drive2",
    bits & 512 ? "quick" : "quick2",
    bits & 512 ? "sprint" : "sprint2",
  ]);
  const side = new Gait(motion, [bits & 1024 ? "side" : "side2", "shuffle"]);
  const back = new Gait(motion, [bits & 2048 ? "retreat" : "retreat2", "backjog"]);
  return { forward, side, back };
}
