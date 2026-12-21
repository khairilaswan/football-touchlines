import type { LiveChunk, MatchMove, PlayedMatch, Replay, SavedMatch } from "./types";

// Same low-nibble-first predictor as matchsim/replay_codec.rs. Decode once,
// before the payload enters React state, including recordings from older saves.
// Fitness and burst reserve are recorded per slot every ten absolute frames.
// A chunk can start or end partway through a sampling interval.
export const conditionInterval = 10;
const conditionStride = 44;
const conditionBytes = (frames: number) => Math.ceil(frames / conditionInterval) * conditionStride;

type WireStream = string | number[];
export type WireTrack<T> = Omit<T, "fine" | "frames" | "ball_state" | "motion" | "condition"> & {
  frames: WireStream;
  fine?: WireStream;
  ball_state?: WireStream;
  motion?: WireStream;
  condition?: WireStream;
};
type WithReplay<T> = Omit<T, "replay"> & { replay: WireTrack<Replay> | null };
export type WirePlayed = Omit<PlayedMatch, "outcome"> & { outcome: WithReplay<PlayedMatch["outcome"]> };
export type WireSaved = Omit<SavedMatch, "played"> & { played: WirePlayed };
export type WireLab<T> = WithReplay<T>;

export function unpack(data: WireStream, stride: number, wide: true): Int16Array;
export function unpack(data: WireStream, stride: number, wide: false): Uint8Array;
export function unpack(data: WireStream, stride: number, wide: boolean) {
  const ArrayType = wide ? Int16Array : Uint8Array;
  if (typeof data !== "string") return new ArrayType(data);
  if (!data.startsWith("R1:")) throw new Error("Unknown replay format");
  const raw = atob(data.slice(3));
  const count = new DataView(Uint8Array.from(raw.slice(0, 4), (c) => c.charCodeAt(0)).buffer).getUint32(0, true);
  if (count > (raw.length - 4) * 2) throw new Error("Invalid replay length");
  let pos = 8;
  const read = () => {
    if (pos >= raw.length * 2) throw new Error("Truncated replay sample");
    const b = raw.charCodeAt(pos >> 1);
    return pos++ & 1 ? b >> 4 : b & 15;
  };
  const out = new ArrayType(count);
  for (let i = 0; i < count; i++) {
    const code = read();
    if (code === 15) {
      const lo = read() | (read() << 4);
      out[i] = wide ? lo | (read() << 8) | (read() << 12) : lo;
    } else {
      const value = (i < stride ? 0 : out[i - stride]) + code - 7;
      out[i] = value;
      if (out[i] !== value) throw new Error("Replay sample overflow");
    }
  }
  if (Math.ceil(pos / 2) !== raw.length) throw new Error("Extra replay data");
  return out;
}

export function decodeTrack<T extends LiveChunk | Replay>(input: WireTrack<T>): T {
  const frames = unpack(input.frames, 47, true);
  const fine = input.fine?.length ? unpack(input.fine, 47, true) : undefined;
  const ball_state = input.ball_state?.length ? unpack(input.ball_state, 1, false) : undefined;
  const motion = input.motion?.length ? unpack(input.motion, 66, false) : undefined;
  const condition = input.condition?.length ? unpack(input.condition, conditionStride, false) : undefined;
  const first = "first_frame" in input ? Number(input.first_frame) : 0;
  const stride = "frame_len" in input ? Number(input.frame_len) : 47;
  const n = frames.length / stride;
  if (
    !Number.isInteger(n) ||
    (fine && fine.length !== n * 141) ||
    (condition && condition.length !== conditionBytes(first + n) - conditionBytes(first)) ||
    (ball_state && ball_state.length !== n) ||
    (motion && motion.length !== n * 66)
  )
    throw new Error("Misaligned replay tracks");
  return { ...input, frames, fine, ball_state, motion, condition } as T;
}

export function decodePlayed(input: WirePlayed): PlayedMatch {
  const { outcome } = input;
  return { ...input, outcome: { ...outcome, replay: outcome.replay && decodeTrack<Replay>(outcome.replay) } };
}

// Grow geometrically. Only the filled prefix is visible to sampling, seeking
// and heatmaps. Subarrays share the allocation, even during extra time.
function append<T extends Int16Array | Uint8Array>(view: T, chunk: T): T {
  const size = view.length + chunk.length;
  const ArrayType = view instanceof Int16Array ? Int16Array : Uint8Array;
  let storage = new ArrayType(view.buffer);
  if (storage.length < size) {
    storage = new ArrayType(Math.max(size, Math.ceil(storage.length * 1.25)));
    storage.set(view);
  }
  storage.set(chunk, view.length);
  return storage.subarray(0, size) as T;
}

export class MatchBuffer {
  fine: Int16Array = new Int16Array();
  frames: Int16Array = new Int16Array();
  motion: Uint8Array = new Uint8Array();
  ball_state: Uint8Array = new Uint8Array();
  condition: Uint8Array = new Uint8Array();
  moves: MatchMove[] = [];
  scans?: [number, number, number][];
  constructor(readonly stride: number) {}

  push(chunk: Pick<LiveChunk, "fine" | "first_frame" | "frames" | "ball_state" | "motion" | "condition" | "moves" | "scans">) {
    const count = chunk.frames.length / this.stride;
    const first = chunk.first_frame;
    if (first !== this.frames.length / this.stride || !Number.isInteger(count)) throw new Error("Live frames arrived out of order");
    if (!count) return;
    if (
      ((this.condition.length || chunk.condition) &&
        (this.condition.length !== conditionBytes(first) ||
          this.condition.length + (chunk.condition?.length ?? 0) !== conditionBytes(first + count))) ||
      (chunk.fine ? chunk.fine.length !== count * 141 || this.fine.length !== first * 141 : this.fine.length) ||
      (chunk.motion ? chunk.motion.length !== count * 66 || this.motion.length !== first * 66 : this.motion.length) ||
      (chunk.ball_state ? chunk.ball_state.length !== count || this.ball_state.length !== first : this.ball_state.length)
    )
      throw new Error("Live tracking data is incomplete");
    this.frames = append(this.frames, chunk.frames);
    if (chunk.fine) this.fine = append(this.fine, chunk.fine);
    if (chunk.condition) this.condition = append(this.condition, chunk.condition);
    if (chunk.motion) this.motion = append(this.motion, chunk.motion);
    if (chunk.ball_state) this.ball_state = append(this.ball_state, chunk.ball_state);
    if (chunk.scans) {
      const scans = (this.scans ??= []);
      for (const look of chunk.scans) scans.push(look);
    }
    for (const m of chunk.moves ?? []) this.moves.push(m);
  }
}
