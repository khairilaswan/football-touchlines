import type { Pitch } from "../../screens/career/live/matchFrame";
import type { MatchTrack } from "../../types";

// What everybody on the training ground does, second by second: a recording
// like that of a match, but made from a plan. The same people always do the
// same, and the end leads into the beginning, so it can run for as long as
// somebody watches. Metres on the pitch: x along it, z across, the dugouts
// beyond z = 65.

export const LENGTH = 100,
  WIDTH = 65;
const RATE = 30;
/** People in one recording, as in a match. */
export const GROUP = 22;

/** "beside" is for those who are not in the practice match. */
export type Programme = "warm_up" | "endurance" | "speed" | "recovery" | "beside";
export type Role =
  /** With the group. */
  | "squad"
  /** Light work alone, along the far touchline. */
  | "light"
  /** Injured, beside the pitch with the physio. */
  | "hurt"
  | "physio"
  | "coach"
  /** Waiting beside the pitch. */
  | "watch";

export interface Member {
  role: Role;
  /** 0 fresh, 1 worn out. */
  tired: number;
}

export type Exercise = "quad" | "lunge" | "side" | "toes" | "sit" | "straddle" | "back";
export interface Stretch {
  kind: Exercise;
  /** The leg at work: 1 left, -1 right. */
  side: 1 | -1;
  weight: number;
}

/** Where somebody wants to be and at most how fast. `face` turns him another way than he runs, `rest` once he stands. */
interface Goal {
  x: number;
  z: number;
  pace: number;
  face?: number;
  rest?: number;
}
interface Phase {
  seconds: number;
  goal(rank: number, t: number, tired: number): Goal;
  stretch?(t: number): Stretch | undefined;
  /** Where the coach stands. */
  coach: [number, number];
}

const { abs, sin, cos, min, max, hypot, atan2, PI, floor } = Math;
const wrap = (a: number) => atan2(sin(a), cos(a));
const smooth = (t: number) => {
  const u = min(1, max(0, t));
  return u * u * (3 - 2 * u);
};

// The four sides of a round, from the one near the dugouts: the way along it, and to its outside.
const WAY = [
    [-1, 0],
    [0, -1],
    [1, 0],
    [0, 1],
  ],
  OUTSIDE = [
    [0, 1],
    [-1, 0],
    [0, -1],
    [1, 0],
  ];
/** A round of a rectangle with round corners about (50, z). It starts in the middle of the side near the dugouts. */
export function round(width: number, depth: number, z: number, r: number) {
  const a = width / 2 - r,
    b = depth / 2 - r,
    bend = (PI * r) / 2;
  const legs = [a, bend, 2 * b, bend, 2 * a, bend, 2 * b, bend, a];
  const length = legs.reduce((sum, l) => sum + l, 0);
  return {
    length,
    /** The place `s` metres along, `out` metres to the outside. */
    at(s: number, out = 0): [number, number] {
      let left = ((s % length) + length) % length,
        k = 0;
      while (k < legs.length - 1 && left > legs[k]) left -= legs[k++];
      const side = floor(k / 2) % 4;
      const [ux, uz] = WAY[side],
        [ox, oz] = OUTSIDE[side];
      if (k % 2) {
        const turn = left / r,
          reach = r + out;
        return [
          50 + (side < 2 ? -a : a) + reach * (ox * cos(turn) + ux * sin(turn)),
          z + (side % 3 ? -b : b) + reach * (oz * cos(turn) + uz * sin(turn)),
        ];
      }
      const along = left - (k ? (side % 2 ? b : a) : 0),
        off = (side % 2 ? a : b) + r + out;
      return [50 + ux * along + ox * off, z + uz * along + oz * off];
    },
  };
}

const lap = round(60, 40, 35, 9),
  wide = round(94, 59, 32.5, 10);

/** Rounds in pairs. A tired man falls behind. `gather` is the time to line up first. */
function rounds(count: number, pace: number, gather: number, path = lap): Phase {
  return {
    seconds: gather + (count * path.length) / pace,
    goal(rank, t, tired) {
      const run = max(0, t - gather) * pace;
      const left = count * path.length - run;
      const lag = 11 * tired * smooth(run / 60) * smooth(left / 25);
      const [x, z] = path.at(run - 1.8 * floor(rank / 2) - lag, rank % 2 ? 0.55 : -0.55);
      return { x, z, pace: max(3.4, pace * 1.35), rest: PI };
    },
    coach: [44.5, 60],
  };
}

const HOLD = 8;
/** Stretches in a circle about the coach. */
function circle(size: number, kinds: Exercise[], hold = HOLD): Phase {
  const radius = max(3.4, (size * 1.5) / (2 * PI)),
    walk = 7,
    middle: [number, number] = [50, 47];
  return {
    seconds: walk + kinds.length * hold + 1,
    goal(rank, _, tired) {
      const a = PI / 2 + (2 * PI * (rank + 0.5)) / size;
      return { x: middle[0] + radius * cos(a), z: middle[1] + radius * sin(a), pace: 3 - tired, rest: a + PI };
    },
    stretch(t) {
      const k = floor((t - walk) / hold);
      if (t < walk || k >= kinds.length) return;
      const kind = kinds[k],
        u = t - walk - k * hold;
      // One leg, then the other. Both legs together need no change.
      const both = kind === "toes" || kind === "sit";
      const half = both ? hold : hold / 2,
        v = u % half;
      return { kind, side: u < half ? 1 : -1, weight: smooth(v / 1.1) * smooth((half - v) / 1.1) };
    },
    coach: middle,
  };
}

const LANES = 6,
  START = 39,
  FAR = 61;
type Run = "jog" | "side" | "back" | "stride";
/** One length of the grid each, a line at a time, and an easy jog back beside the lanes. */
function lanes(size: number, runs: Run[], sprint: number): Phase {
  const ranks = Math.ceil(size / LANES),
    gather = 6,
    gap = 1.7;
  const out = { jog: 3.1, side: 2.5, back: 2.3, stride: sprint };
  const length = (run: Run) => (FAR - START) / out[run] + 2 + (FAR - START + 1.5 * ranks) / 2.7 + gap * (ranks - 1) + 2;
  const times = runs.map(length);
  return {
    seconds: gather + times.reduce((a, b) => a + b, 0),
    goal(rank, t, tired) {
      const lane = rank % LANES,
        row = floor(rank / LANES),
        z = 36 + 3 * lane;
      const queue = { x: START - 1.5 * row, z, pace: 2.7, rest: 0 };
      let u = t - gather,
        k = 0;
      if (u < 0) return { ...queue, pace: 3 };
      while (k < runs.length - 1 && u > times[k]) u -= times[k++];
      const run = runs[k],
        pace = out[run] * (1 - 0.16 * tired);
      const since = u - gap * row,
        there = (FAR - START) / pace + 0.9;
      if (since < 0) return queue;
      if (since < there) return { x: FAR, z, pace, face: run === "side" ? (k % 2 ? -PI / 2 : PI / 2) : run === "back" ? PI : undefined, rest: 0 };
      // Around the outside of the lane, clear of those who still come.
      const back = since - there;
      if (back * 2.7 < FAR - START + 1.5 * row) return { x: max(START - 1.5 * row, FAR - back * 2.7 - 0.6), z: z + 1.5, pace: 2.9, rest: 0 };
      return queue;
    },
    coach: [47, 57.5],
  };
}

function plan(programme: Programme, size: number): Phase[] {
  if (programme === "beside") return [{ seconds: 120, goal: () => ({ x: 50, z: 70, pace: 0 }), coach: [53.4, 68.2] }];
  if (programme === "endurance") return [rounds(2, 3.9, 0, wide)];
  if (programme === "speed") return [circle(size, ["quad", "lunge"]), lanes(size, ["jog", "back", "stride", "stride"], 7.6)];
  if (programme === "recovery") return [rounds(1, 2.3, 6), circle(size, ["sit", "straddle", "back", "toes"], 14)];
  return [rounds(1, 3, 6), circle(size, ["toes", "quad", "lunge", "side"]), lanes(size, ["jog", "side", "back", "stride"], 6)];
}

/** Those who are not with the group. They have their own places. */
function apart(role: Role, k: number, t: number, seconds: number, phase: Phase): Goal {
  if (role === "light") {
    // There and back along the far touchline, a whole number of times.
    const turns = max(1, Math.round(seconds / 62)),
      u = ((t * turns) / seconds + 0.02 * k) % 1;
    return { x: 22 + 56 * (u < 0.5 ? 2 * u : 2 - 2 * u), z: -2.6 - 1.1 * (k % 2), pace: 3, rest: PI / 2 };
  }
  // Clear of the dugout at x = 62, and in sight from the halfway line.
  if (role === "hurt") return { x: 68.8 + 1.9 * k, z: 66.7 + 0.9 * (k % 2), pace: 1.3, rest: PI + 0.35 };
  if (role === "physio") return { x: 67.6 + 4 * k, z: 65.9, pace: 1.3, rest: 0.55 };
  if (role === "watch") return { x: 45.5 - 1.25 * k, z: 66.4 + 0.5 * (k % 2), pace: 1.3, rest: -PI / 2 };
  const [x, z] = phase.coach;
  // The first coach leads. The others look on from between the dugouts, out of the way of the eye on the touchline.
  return k ? { x: 53.6 + 1.1 * k, z: 68.2 + 0.4 * (k % 2), pace: 1.5, rest: -PI / 2 } : { x, z, pace: 1.9, rest: -PI / 2 };
}

export interface Recording {
  pitch: Pitch;
  data: Int16Array;
  track: Pick<MatchTrack, "fine" | "motion" | "ball_state">;
}
export type Rehearsal = ReturnType<typeof rehearse>;

/** Work out who is where for the whole programme. */
export function rehearse(programme: Programme, members: Member[]) {
  const places = new Map<Role, number>();
  // The group lines up with the freshest in front.
  const order = members.map((m, i) => ({ i, tired: m.tired, squad: m.role === "squad" })).sort((a, b) => a.tired - b.tired);
  let size = 0;
  const ranks = new Int32Array(members.length);
  for (const { i, squad } of order) if (squad) ranks[i] = size++;
  members.forEach(({ role }, i) => {
    if (role === "squad") return;
    const k = places.get(role) ?? 0;
    ranks[i] = k;
    places.set(role, k + 1);
  });
  const phases = plan(programme, size),
    total = Math.ceil(phases.reduce((sum, p) => sum + p.seconds, 0));
  // Whole seconds, so that the recording ends on a frame. The last phase waits out the rest.
  phases[phases.length - 1].seconds += total - phases.reduce((sum, p) => sum + p.seconds, 0);
  const frames = total * 10,
    samples = total * RATE;
  const phaseAt = (t: number): [Phase, number] => {
    let k = 0;
    while (k < phases.length - 1 && t >= phases[k].seconds) t -= phases[k++].seconds;
    return [phases[k], t];
  };
  const n = members.length,
    track = new Float32Array(samples * n * 5);
  const x = new Float32Array(n),
    z = new Float32Array(n),
    vx = new Float32Array(n),
    vz = new Float32Array(n),
    face = new Float32Array(n);
  const step = 1 / RATE;
  // The first round only finds out where everybody is when the programme starts again.
  for (let tick = -samples; tick < samples; tick++) {
    const t = ((tick + samples) % samples) * step,
      [phase, u] = phaseAt(t);
    for (let i = 0; i < n; i++) {
      const { role, tired } = members[i];
      const goal = role === "squad" ? phase.goal(ranks[i], u, tired) : apart(role, ranks[i], t, total, phase);
      if (tick === -samples) {
        x[i] = goal.x;
        z[i] = goal.z;
        face[i] = goal.rest ?? 0;
      }
      let wantX = 2.4 * (goal.x - x[i]),
        wantZ = 2.4 * (goal.z - z[i]);
      const wanted = hypot(wantX, wantZ),
        limit = min(1, goal.pace / max(1e-6, wanted));
      wantX *= limit;
      wantZ *= limit;
      for (let j = 0; j < n; j++) {
        if (j === i) continue;
        if (abs(x[i] - x[j]) + abs(z[i] - z[j]) > 5) continue;
        // Where the two will be in a moment.
        const dx = x[i] - x[j] + 0.3 * (vx[i] - vx[j]),
          dz = z[i] - z[j] + 0.3 * (vz[i] - vz[j]),
          d = hypot(dx, dz);
        if (d > 1.05) continue;
        // Keep an arm's length, and pass each other on the same side.
        const push = 6 * (1.05 - d),
          near = max(0.01, d);
        wantX += ((dx - 0.7 * dz) / near) * push;
        wantZ += ((dz + 0.7 * dx) / near) * push;
      }
      const change = hypot(wantX - vx[i], wantZ - vz[i]),
        share = min(0.7, (7 * step) / max(1e-6, change));
      vx[i] += (wantX - vx[i]) * share;
      vz[i] += (wantZ - vz[i]) * share;
      const speed = hypot(vx[i], vz[i]);
      if (speed < 0.04) vx[i] = vz[i] = 0;
      const target = goal.face !== undefined && speed > 0.3 ? goal.face : speed > 0.55 ? atan2(vz[i], vx[i]) : (goal.rest ?? face[i]);
      const turn = wrap(target - face[i]);
      face[i] = wrap(face[i] + max(-6.5 * step, min(6.5 * step, turn * 0.2)));
    }
    for (let i = 0; i < n; i++) {
      x[i] += vx[i] * step;
      z[i] += vz[i] * step;
      if (tick >= 0) track.set([x[i], z[i], face[i], vx[i], vz[i]], (tick * n + i) * 5);
    }
  }

  /** The recording of the people from `first` on. */
  function record(first: number, slots: number[]): Recording {
    const data = new Int16Array(frames * 47).fill(-1),
      fine = new Int16Array(samples * 47).fill(-1),
      motion = new Uint8Array(frames * 66),
      ball_state = new Uint8Array(frames).fill(2);
    for (let s = 0; s < samples; s++) {
      // A match frame holds the last of its three samples.
      const f = floor(s / 3),
        last = s % 3 === 2;
      // The ball is out of the way, at eye level so that nobody looks up or down to it.
      const ball = [LENGTH / 2, -60, 1.55];
      for (let k = 0; k < 3; k++) {
        fine[s * 47 + k] = Math.round(ball[k] * 100);
        if (last) data[f * 47 + k] = Math.round(ball[k] * 10);
      }
      for (let i = 0; i < min(GROUP, n - first); i++) {
        const from = (s * n + first + i) * 5;
        // Places beyond the touchline are negative, which only as a pair means that nobody is there.
        for (let k = 0; k < 2; k++) {
          fine[s * 47 + 3 + i * 2 + k] = Math.round(track[from + k] * 100);
          if (last) data[f * 47 + 3 + i * 2 + k] = Math.round(track[from + k] * 10);
        }
        if (!last) continue;
        motion.set([track[from + 2] * (128 / PI), track[from + 3] * 10, track[from + 4] * 10].map(Math.round), f * 66 + i * 3);
      }
    }
    return { pitch: { frame_len: 47, fps: 10, pitch_length: LENGTH, pitch_width: WIDTH, slot_players: slots }, data, track: { fine, motion, ball_state } };
  }

  return {
    seconds: total,
    record,
    /** The exercise somebody does `t` seconds into the programme. */
    stretch(i: number, t: number): Stretch | undefined {
      const { role } = members[i];
      if (role === "hurt") {
        const kinds: Exercise[] = ["sit", "back", "straddle"];
        // They stay on the ground. Only the exercise changes.
        return { kind: kinds[(ranks[i] + floor((3 * t) / total)) % 3], side: floor(t / 6) % 2 ? 1 : -1, weight: 1 };
      }
      if (role !== "squad") return;
      const [phase, u] = phaseAt(t % total);
      // Not all of them move as one.
      return phase.stretch?.(u - 0.35 * sin(ranks[i] * 2.4) ** 2);
    },
    /** The middle of the group, for those who look on. */
    centre(t: number): [number, number] {
      const s = min(samples - 1, floor(t * RATE));
      let sx = 0,
        sz = 0;
      for (let i = 0; i < n; i++) {
        if (members[i].role !== "squad") continue;
        sx += track[(s * n + i) * 5];
        sz += track[(s * n + i) * 5 + 1];
      }
      return size ? [sx / size, sz / size] : [LENGTH / 2, WIDTH / 2];
    },
  };
}
