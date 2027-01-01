/** The live buffer, an older replay or a stadium frame. Positions are in
 * engine orientation and decimetres, including after the cameras switch ends. */
export interface PlayView {
  frames: ArrayLike<number>;
  ball_state?: Uint8Array;
  pitch_length: number;
  pitch_width: number;
  frame_len: number;
}

const unit = (v: number) => Math.min(1, Math.max(0, v));

/** Frames after a strike until the ball is held or dead, or crosses the
 * goal line. A miss must not be inferred from the shot record in midair. */
export function shotEnd(play: PlayView, strike: number, frame: number, fps: number) {
  const states = play.ball_state;
  if (!states?.length) return;
  const limit = Math.min(frame, strike + 3 * fps, states.length - 1);
  for (let i = strike + 1; i <= limit; i++) {
    const x = play.frames[i * play.frame_len] / 10;
    const state = states[i] & 3;
    if (state >= 2 || x < 0 || x > play.pitch_length) return { frame: i, out: true };
    if (state === 0) return { frame: i, out: false };
  }
}

/** Signed danger from what a spectator could see at this instant. Positive
 * means home attacking. Never read the next ball sample, target or outcome. */
function danger(play: PlayView, at: number, fps: number, start: number) {
  const { frames, ball_state: states, frame_len: stride, pitch_length: L, pitch_width: W } = play;
  const state = states?.[at], row = at * stride;
  if (state === undefined || (state & 3) >= 2 || row + stride > frames.length) return 0;
  const x = frames[row] / 10, y = frames[row + 1] / 10;
  if (!(x >= 0 && x <= L && y >= 0 && y <= W)) return 0;
  const away = (state & 4) !== 0, direction = away ? -1 : 1;
  const toGoal = away ? x : L - x, ownGoal = L - toGoal;
  const width = Math.abs(y - W / 2);
  if (toGoal > 48 && ownGoal > 25) return 0;
  const free = (state & 3) === 1;
  const from = Math.max(start, at - Math.max(1, Math.round(fps * 0.36)));
  const old = states?.[from];
  const dt = (at - from) / fps;
  const moving = dt > 0 && old !== undefined && (old & 3) < 2;
  const dx = moving ? direction * (x - frames[from * stride] / 10) / dt : 0;
  const inside = moving ? (Math.abs(frames[from * stride + 1] / 10 - W / 2) - width) / dt : 0;
  const turnover = moving && ((old ^ state) & 4) !== 0;
  let cover = 0, nearest = Infinity, runners = 0, pressure = Infinity;
  for (let slot = 0; slot < 22; slot++) {
    const k = row + 3 + slot * 2;
    if (k + 1 >= row + stride) break;
    const px = frames[k] / 10, py = frames[k + 1] / 10;
    if (!(px >= 0 && py >= 0)) continue;
    const ahead = direction * (px - x);
    const lateral = Math.abs(py - y);
    if ((slot >= 11) === away) {
      if (ahead > 0.5 && ahead < 20 && lateral < 14 && Math.abs(py - W / 2) < 15) runners++;
    } else {
      pressure = Math.min(pressure, Math.hypot(ahead, lateral));
      if (slot % 11 === 0) continue; // The keeper is the last opponent in a one-on-one.
      const lane = y + (W / 2 - y) * unit(ahead / Math.max(1, toGoal));
      if (ahead > -0.5 && ahead < 22 && Math.abs(py - lane) < 5.5) cover++;
      nearest = Math.min(nearest, Math.hypot(ahead, lateral));
    }
  }

  if (ownGoal <= 25) {
    // A pressured back-pass endangers the side still recorded in possession.
    // A safe pass back to an unchallenged keeper does not excite the away end.
    const pressed = unit((7 - pressure) / 5);
    const risk = (free ? unit((-dx - 1) / 8) : unit((3 - pressure) / 2.4)) * pressed;
    return -direction * risk * unit((25 - ownGoal) / 12) * unit((25 - width) / 15);
  }

  const central = unit((24 - width) / 17);
  const near = unit((42 - toGoal) / 32);
  const speed = unit((dx - 1) / (free ? 11 : 5));
  const open = (1 / (1 + 0.72 * cover)) * (0.55 + 0.45 * unit((nearest - 1) / 4));
  const entry = unit((48 - toGoal) / 19);
  const breakaway = speed * open * entry * (0.16 + 0.38 * central);
  const through = free && runners ? 0.24 * speed * entry * (0.5 + 0.5 * open) : 0;
  const cross = free ? 0.46 * unit((inside - 2) / 9) * unit((27 - toGoal) / 13) : 0;
  const counter = turnover ? 0.31 * near : 0;
  const retreat = 1 - 0.7 * unit((-dx - 1) / 6);
  const location = near * (0.17 + 0.4 * central + 0.23 * central * open) * retreat;
  return direction * unit(location + breakaway + through + cross + counter);
}

/** One short, causal window for the whole stadium. Weight the newest samples
 * most. A partial clock tick blends from the previous tick, never the next one.
 * A clearance or tackle lets the stand settle over roughly a second. */
export function anticipation(play: PlayView, frame: number, fps: number, start: number): [number, number] {
  const sum: [number, number] = [0, 0];
  if (!play.ball_state?.length || !(fps > 0) || frame < start) return sum;
  const last = Math.floor(frame);
  const fraction = frame - last;
  const window = Math.max(2, Math.round(fps * 1.2));
  let total = 0;
  for (let back = 0; back <= window; back++) {
    const weight = back === 0 ? window * fraction : window - back + 1 - fraction;
    total += weight;
    if (last - back < start || weight <= 0) continue;
    const sample = danger(play, last - back, fps, start);
    sum[sample < 0 ? 1 : 0] += Math.abs(sample) * weight;
  }
  return [sum[0] / total, sum[1] / total];
}
