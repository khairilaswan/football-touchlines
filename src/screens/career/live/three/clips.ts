import type { MatchMove } from "../../../../types";
import type { MatchFrame } from "../matchFrame";
import type { PlayerPose } from "../pitchDraw";
import { curve } from "./gait";
import { eventIndex } from "./swingLibrary";

// Additive skeletal keys. Angles are degrees, pelvis compression is cm.
// Twist and bank are mirrored for the active side. Limb end points are
// constrained separately, so the same clips retarget across body sizes.
type Key = [pitch: number, twist: number, bank: number, drop: number, arm: number, spread: number, elbow: number, nod: number];
const neutral: Key = [0, 0, 0, 0, 0, 0, 0, 0];
function action(before: number, after: number, load: Key, hit: Key, follow: Key) {
  return { before, after, keys: [neutral, load, hit, follow, neutral], loop: false };
}
function loop(start: Key, up: Key, opposite: Key, down: Key) {
  return { before: 0, after: 1, keys: [start, up, opposite, down, start], loop: true };
}

// Authored directly for this rig. Non-looping envelopes are in match seconds
// relative to the event, with separate anticipation and recovery durations.
export const clips = {
  breathe: loop([0, 0, 0, 0, 0, 0, 0, 0], [-1, 0, 0, -0.4, 1, 1, 0, 1], [0, 1, 0, 0, 0, 0, 0, 0], [1, 0, 0, 0.3, -1, 0, -1, -1]),
  walk: loop([1, 5, 2, 1, 0, 0, 0, 0], [0, 0, 1, 0, 0, 1, -2, 0], [1, -5, -2, 1, 0, 0, 0, 0], [0, 0, -1, 0, 0, 1, -2, 0]),
  jog: loop([3, 7, 2, 2, 0, 2, -4, -2], [2, 2, 0, 0, 1, 1, -2, -1], [3, -7, -2, 2, 0, 2, -4, -2], [2, -2, 0, 0, 1, 1, -2, -1]),
  sprint: loop([6, 11, 4, 2, 2, 4, -6, -4], [3, 2, 1, -1, 1, 2, -4, -3], [6, -11, -4, 2, 2, 4, -6, -4], [3, -2, -1, -1, 1, 2, -4, -3]),
  shuffle: loop([6, 3, 6, 6, -5, 13, -4, -3], [4, 0, 2, 3, -3, 10, -3, -1], [6, -3, -2, 5, -5, 12, -3, -3], [5, 0, 0, 4, -5, 10, -2, -2]),
  backpedal: loop([-5, -5, 2, 3, 3, 9, -6, 3], [-4, 1, 0, 2, 3, 8, -2, 2], [-5, 5, -2, 3, 3, 9, -6, 3], [-3, -1, 0, 2, 3, 8, -2, 2]),
  // Keep the eyes up between taps. The shoulder follows the stride,
  // leaving the larger braking and cutting poses for a real change of line.
  knockOn: action(0.14, 0.2, [1, -3, -1, 0, 0, 2, -1, 2], [2, 2, 2, 1, -1, 5, -2, 4], [-1, 5, 1, 0, 1, 2, 0, -3]),
  quickFeet: loop([2, 3, 2, 2, -2, 5, -1, 4], [0, 0, 0, 1, -1, 3, -3, 1], [2, -3, -2, 2, -2, 5, -1, 4], [0, 0, 0, 1, -1, 3, -3, 1]),
  openRun: loop([0, 2, 1, 0, 1, 2, -1, 2], [-1, 0, 0, 0, 0, 1, 0, -2], [0, -2, -1, 0, 1, 2, -1, 2], [-1, 0, 0, 0, 0, 1, 0, -2]),
  contain: loop([4, 6, 2, 5, -5, 10, -6, -3], [2, 4, 0, 4, -3, 8, -4, -2], [4, -4, -2, 6, -5, 10, -6, -3], [3, -2, 0, 4, -3, 8, -4, -2]),
  pushAway: loop([3, 6, 4, 3, 2, 6, -4, -2], [5, 3, 3, 1, 0, 5, -3, -1], [2, -5, -1, 1, -2, 3, -1, -3], [1, 0, 1, 1, 0, 4, -2, -1]),
  bank: loop([4, 8, 6, 3, -4, 12, -6, -2], [2, 10, 8, 2, -2, 16, -5, -1], [3, 7, 5, 3, -3, 12, -8, -2], [4, 8, 7, 3, -3, 13, -6, -2]),
  accelerate: loop([8, 4, 2, 3, 3, 2, -4, -5], [5, 0, 0, 2, 4, 1, -1, -4], [8, -4, -2, 3, 3, 2, -4, -5], [5, 0, 0, 2, 4, 1, -1, -4]),
  brake: loop([-8, 6, 2, 8, -6, 15, -5, 5], [-6, 2, 1, 6, -3, 12, -7, 4], [-8, -6, -2, 8, -6, 15, -5, 5], [-6, -2, -1, 6, -3, 12, -7, 4]),
  shield: loop([6, 17, 9, 5, 3, 22, -6, -2], [7, 20, 7, 4, 5, 26, -8, -3], [8, 15, 5, 6, 3, 19, -9, -3], [6, 13, 6, 5, 2, 20, -6, -2]),
  tired: loop([6, 0, 1, 2, 1, 0, 4, 6], [3, 0, 0, 1, 0, 1, 5, 3], [6, 0, -1, 2, 1, 0, 4, 6], [9, 0, 0, 3, 0, 0, 6, 8]),
  gasping: loop([10, 0, 0, 4, 0, 2, 5, 8], [4, 1, 0, 2, -2, 3, 4, 6], [11, 0, 1, 4, 0, 2, 4, 9], [16, -1, 0, 6, -4, 0, 8, 11]),
  rest: loop([19, 0, 0, 6, -12, 4, 3, 10], [15, 0, -2, 5, -10, 3, 4, 6], [20, 0, 0, 6, -12, 4, 3, 11], [24, 0, 2, 7, -13, 4, 3, 13]),

  layoff: action(0.14, 0.22, [2, -4, 1, 1, 1, 2, 0, 6], [4, 6, 3, 2, -1, 7, -2, 9], [3, 8, 2, 1, 0, 4, 0, 6]),
  pass: action(0.24, 0.32, [4, -9, -3, 3, 2, 5, -4, 7], [6, 4, 5, 2, -3, 10, -6, 10], [4, 13, 3, 1, -1, 6, -2, 2]),
  drive: action(0.32, 0.43, [9, -17, -6, 5, 6, 12, -9, 11], [4, 6, 8, 4, -4, 16, -4, 12], [9, 21, 6, 7, -8, 10, -2, 1]),
  switchPlay: action(0.33, 0.45, [6, -13, -7, 4, 8, 10, -7, 8], [-8, 9, 13, 3, -4, 17, -4, 8], [-4, 18, 10, 2, -7, 9, -3, -1]),
  cross: action(0.31, 0.44, [6, -19, -8, 5, 4, 12, -9, 10], [-3, 11, 12, 4, -6, 19, -5, 5], [5, 20, 8, 3, -9, 12, -3, 0]),
  cutback: action(0.23, 0.3, [4, -16, -1, 3, 1, 6, -8, 7], [9, 3, 6, 5, -6, 12, -4, 13], [4, 16, 5, 3, -5, 10, -2, 2]),
  place: action(0.27, 0.36, [2, -12, -3, 3, 4, 6, -7, 5], [5, 8, 6, 4, -4, 10, -6, 11], [6, 14, 4, 3, -7, 7, -4, 0]),
  shoot: action(0.34, 0.46, [7, -23, -7, 5, 6, 11, -9, 10], [10, 5, 9, 6, -8, 18, -7, 12], [16, 25, 8, 7, -9, 14, -3, -3]),
  volley: action(0.3, 0.43, [0, -16, -8, 6, 5, 15, -8, 7], [-15, 18, 16, 2, 2, 25, -4, 18], [8, 27, 11, 6, -9, 16, -3, 3]),
  clear: action(0.28, 0.44, [4, -13, -4, 4, 2, 7, -4, 10], [-11, 4, 9, 3, 5, 15, -6, 8], [-8, 19, 4, 3, -7, 8, -3, -2]),
  punt: action(0.36, 0.48, [7, -12, -3, 6, -9, 8, -3, 8], [-14, 7, 7, 2, 12, 16, -5, 4], [-5, 23, 5, 3, -5, 11, 0, -3]),
  throwIn: action(0.39, 0.35, [-21, 0, 0, 3, 0, 0, 0, 7], [-5, 0, 0, 0, 0, 0, 0, 0], [23, 1, 0, 7, 0, 0, 0, -8]),
  receive: action(0.18, 0.24, [5, -2, -1, 2, -2, 6, -4, 6], [8, 6, 4, 6, 1, 9, -1, 12], [6, 8, 3, 3, 3, 5, 0, 8]),
  cushion: action(0.21, 0.29, [2, -5, -1, 4, -6, 8, -6, 8], [-5, 4, 8, 2, 0, 14, -6, 13], [8, 11, 3, 6, 4, 10, -2, 8]),
  chest: action(0.2, 0.34, [-10, 2, 1, 2, 7, 17, -6, 3], [-15, 0, 0, 1, 11, 23, -5, 8], [11, 0, 0, 6, -3, 12, -5, 13]),
  tap: action(0.13, 0.17, [3, -3, 2, 1, -2, 5, -3, 5], [5, 4, -3, 2, 0, 7, -1, 9], [4, 7, -1, 1, 1, 4, 0, 5]),
  cut: action(0.19, 0.28, [6, -9, -5, 4, 6, 5, -5, 4], [9, 8, 12, 7, -3, 16, -7, 9], [4, 16, 9, 5, -5, 9, -3, 2]),
  jab: action(0.18, 0.32, [5, -6, -1, 4, 4, 8, -8, 7], [-6, 9, 9, 10, 6, 17, -5, 10], [4, 19, 7, 9, -4, 12, -2, 6]),
  lunge: action(0.21, 0.43, [7, -8, -4, 5, 4, 7, -6, 5], [-12, 11, 14, 14, 7, 22, -2, 9], [14, 17, 12, 10, -6, 18, -6, 6]),
  stumble: action(0.09, 0.53, [1, -4, 2, 3, 1, 6, -3, 4], [16, 13, 10, 8, -11, 19, -7, 8], [-3, -8, -8, 4, -8, 14, -3, 2]),
  leap: action(0.29, 0.32, [10, 0, 0, 7, 12, 9, -4, -12], [-9, 2, 1, 0, -18, 31, -18, -7], [6, 4, 0, 4, -9, 15, -6, 4]),
  header: action(0.26, 0.32, [-12, -6, 1, 3, 6, 15, -8, -9], [6, 3, 0, 0, 1, 21, -6, 2], [21, 9, 2, 5, -9, 14, -3, 14]),
  flick: action(0.19, 0.27, [7, -9, 2, 3, -8, 13, -5, 1], [-6, 14, 8, 1, 6, 17, -8, -9], [-9, 24, 5, 3, 7, 12, -6, -13]),
  risingHeader: action(0.32, 0.34, [5, -10, 1, 5, 9, 12, -13, -14], [-6, 9, 2, 0, -11, 34, -18, -8], [15, 19, 4, 4, -9, 19, -9, 8]),
  stoop: action(0.23, 0.35, [8, -3, -1, 3, 7, 9, -7, -3], [25, 7, 6, 10, 15, 19, -8, 5], [33, 9, 5, 12, -5, 16, -5, 9]),

  set: loop([3, 0, 0, 2, -6, 4, -4, -3], [2, 0, 2, 1, -5, 5, -5, -1], [3, 0, 0, 2, -6, 4, -4, -3], [2, 0, -2, 1, -5, 5, -5, -1]),
  rush: loop([7, 3, 1, 5, -7, 15, -3, -3], [5, 0, 0, 4, -5, 17, -6, -1], [7, -3, -1, 5, -7, 15, -3, -3], [5, 0, 0, 4, -5, 17, -6, -1]),
  pushOff: action(0.19, 0.29, [5, 0, -3, 5, 7, 8, -4, 0], [13, 4, 7, 12, 3, 16, -8, -7], [2, 2, 9, 2, -9, 18, -3, -3]),
  highDive: action(0.15, 0.46, [5, 3, 4, 3, 0, 9, -4, -3], [-9, 6, 7, -7, -13, 16, -7, -6], [-5, 4, 8, -4, -8, 11, -3, -3]),
  lowDive: action(0.11, 0.4, [10, 0, 1, 5, -6, 9, -5, 4], [16, 6, 9, 11, -19, 17, -6, 8], [8, 2, 4, 8, -8, 12, -4, 3]),
  catch: action(0.25, 0.47, [4, 0, 0, 2, -14, 6, -10, -3], [1, 0, 0, 1, -39, 8, -17, 7], [9, 0, 0, 4, -25, 1, -48, 14]),
  claim: action(0.28, 0.45, [8, -2, 0, 6, -12, 11, -12, -9], [-12, 0, 0, -9, -82, 15, -12, -14], [6, 2, 0, 4, -37, 4, -35, 9]),
  scoop: action(0.28, 0.44, [12, -3, 1, 8, -12, 9, -5, 5], [33, 0, 0, 19, -21, 2, -3, 11], [21, 3, 0, 13, -19, 1, -41, 12]),
  parry: action(0.19, 0.32, [2, -8, 3, 3, -8, 9, -6, 2], [-6, 12, 8, 1, -31, 15, -3, -5], [-11, 21, 9, 5, -16, 18, -8, -6]),
  tip: action(0.22, 0.37, [3, -7, 2, 4, -9, 9, -7, -4], [-16, 8, 9, -8, -61, 17, -4, -11], [-9, 13, 7, 3, -28, 20, -9, -10]),
  block: action(0.16, 0.39, [6, -3, 1, 4, -6, 8, -4, 3], [13, 7, 5, 13, -15, 24, -5, 9], [7, 14, 3, 9, -19, 16, -12, 5]),
  land: action(0.18, 0.35, [-4, -3, 2, 0, -3, 9, -2, 2], [8, 12, 7, 2, -12, 3, -18, 8], [16, 15, 5, 1, -14, 1, -20, 6]),
  rise: action(0.22, 0.42, [12, 12, 6, 3, -12, 8, -13, 4], [21, 7, 2, 8, -18, 14, -9, 7], [9, 2, 0, 6, -9, 11, -6, -1]),

  soleRoll: action(0.16, 0.24, [4, 6, 4, 3, 0, 7, 0, 3], [12, -12, 10, 6, -6, 15, -5, 9], [5, -14, -7, 3, 0, 8, 0, 3]),
  dragBack: action(0.18, 0.29, [9, 6, -2, 2, 0, 7, 0, 5], [15, 16, 9, 8, 4, 20, -4, 12], [-6, -18, 6, 4, -6, 13, -8, 3]),
  feint: action(0.15, 0.21, [4, 13, 12, 4, -6, 10, 0, 0], [11, 21, -15, 8, 0, 23, -8, -5], [10, -17, -10, 4, 8, 10, 0, -4]),
  acrossBody: action(0.21, 0.28, [3, -16, 5, 4, -6, 9, 0, 4], [7, 6, 7, 5, 0, 16, 0, 8], [5, 21, -6, 3, 3, 12, 0, 3]),
  protect: action(0.16, 0.27, [6, 9, 5, 2, 0, 8, 0, 0], [9, 19, 9, 6, -14, 29, -11, 2], [7, 14, 6, 4, -10, 22, -3, 0]),
  splitStep: action(0.06, 0.21, [4, 0, 0, 3, -3, 4, 0, 0], [1, 0, 0, -2, -6, 9, -4, 1], [9, 0, 0, 7, -11, 15, -5, -5]),
  spread: action(0.14, 0.46, [8, 3, 3, 5, -5, 15, 0, -3], [7, 4, 2, 18, -12, 48, 10, -6], [14, 6, 2, 12, -10, 35, 3, -8]),
  punch: action(0.25, 0.38, [4, 13, 6, 5, -14, 16, -34, 1], [-5, -23, 5, 0, -81, 24, 18, -10], [10, -27, -5, 8, -52, 17, -11, -3]),
  regain: action(0.16, 0.4, [5, 4, 2, 2, 4, 6, 1, 0], [13, 10, 7, 7, -7, 14, -8, 3], [5, -5, -3, 4, 0, 9, 0, 0]),
  salute: loop([-5, 8, 3, 0, 0, 8, 0, -8], [-8, 0, 1, 0, 0, 16, 0, -11], [-6, -8, -3, 0, 0, 6, 0, -7], [-3, 0, 0, 2, 0, -5, 0, -3]),
  celebrate: loop([3, 12, 6, 2, 0, 6, 0, 1], [-11, 1, 0, -1, 0, 19, 0, -15], [2, -11, -6, 2, 0, 3, 0, 1], [-5, -2, 0, 1, 0, -13, 0, -11]),
  cheer: loop([6, 6, 0, 3, 0, -9, 0, 1], [-7, 4, 2, 0, 0, 9, 0, -6], [5, 1, 0, 4, 0, -11, 0, 4], [-8, -5, -2, 0, 0, 8, 0, -7]),
  disbelief: loop([-5, 5, 1, 0, 0, 0, 0, -7], [0, 0, 0, 2, 0, 0, 0, 0], [7, -5, -1, 4, 0, 0, 0, 8], [10, 0, 0, 4, 0, 0, 0, 13]),
  dejected: loop([8, 0, 0, 3, 0, 0, 0, 11], [11, 2, 1, 4, 0, 0, 0, 15], [9, 0, 0, 3, 0, 0, 0, 10], [6, -2, -1, 2, 0, 0, 0, 7]),
  cover: loop([3, 8, 2, 0, -9, 3, -8, 7], [9, 12, 5, 0, -14, 1, -13, 9], [4, 9, 2, 0, -9, 4, -11, 6], [1, 5, 1, 0, -4, 6, -6, 4]),
};
export type ClipName = keyof typeof clips;

// Small additive takes for the trunk, shoulders and head. Keep the
// recorded action (e.g. a stooping header or a low catch) as the base.
// The neutral entry retains the original motion in each rotation.
const headers = [
  undefined,
  action(0.21, 0.32, [-3, 8, 4, 3, 8, -5, -2, -3], [4, -9, -5, 1, -6, 6, -6, 6], [6, -13, -3, 4, -7, 8, -2, 2]),
  action(0.26, 0.28, [7, -5, -2, 3, -4, 9, -6, 2], [-5, 3, 5, 0, 5, -3, 1, -2], [3, 9, 3, 2, 9, 4, -3, -6]),
  action(0.22, 0.31, [-7, -9, 0, 2, -8, 15, -6, 3], [6, 6, 3, 0, 4, 10, -3, 4], [10, 15, 2, 3, 12, 0, 1, -3]),
  action(0.18, 0.25, [2, 13, -6, 1, 3, -4, 2, -5], [-3, -4, 6, -1, -3, 4, -6, 2], [1, -17, 9, 1, 4, 10, -7, 5]),
  action(0.27, 0.34, [-6, 3, 3, 4, -6, 8, -8, -7], [-4, 1, -2, -2, 0, 15, 4, -4], [4, -6, -4, 4, -10, 7, 3, 8]),
];
const tackles = [
  undefined,
  action(0.14, 0.31, [4, 7, -3, 1, -2, 6, -6, 3], [5, -4, -5, 3, 7, 9, -4, -3], [-6, -9, 2, 1, -3, -4, 4, 1]),
  action(0.21, 0.4, [1, -8, 3, 2, 4, -4, 3, -1], [-4, 8, 6, 2, -3, 12, -6, 2], [8, 12, -6, 4, -8, 3, -5, 5]),
  action(0.17, 0.34, [2, -4, 0, 3, 1, 5, -2, 0], [9, 17, 6, 5, -11, 14, -3, -4], [5, 11, 5, 2, -5, 3, -9, 4]),
  action(0.2, 0.38, [-6, 12, 5, 2, 0, 4, 2, 3], [-8, -5, -5, 1, 7, 15, -4, 6], [4, -16, -8, 4, -8, 12, -7, -3]),
  action(0.13, 0.26, [5, -6, -2, 1, 7, -3, -6, 0], [1, 8, 3, -2, 8, -4, -9, 3], [-4, 14, 6, 0, -9, 3, -4, 1]),
  action(0.23, 0.42, [4, 5, -4, 4, -4, 7, 1, -5], [7, -14, 9, 6, 4, 18, 0, -4], [9, -20, 8, 4, -12, 9, -3, -6]),
  action(0.16, 0.37, [-3, -9, 3, 2, 3, 1, -3, 2], [3, -11, -8, 4, -10, 8, -5, -2], [-3, 7, 6, 3, 10, 13, 5, 4]),
];
const touches = [
  undefined,
  action(0.15, 0.19, [-2, 4, -2, 1, -1, 6, -2, 2], [3, 5, 6, 2, -4, -3, -5, 3], [2, -8, -4, 1, 4, -1, 1, -4]),
  action(0.19, 0.23, [1, -3, 4, 1, 4, -3, 1, 3], [-2, -8, -3, 1, 5, 6, -4, -2], [5, -12, 2, 3, -4, 8, -6, 1]),
  action(0.17, 0.22, [3, -6, -4, 1, -4, 4, 1, -2], [6, 5, 3, 3, -7, 8, -3, 1], [-3, 12, 4, 1, 3, 5, -4, -3]),
  action(0.18, 0.25, [-4, 10, 2, 0, 5, -3, -4, 3], [-5, -3, -3, 1, 4, 4, -5, 6], [2, -14, -6, 2, -5, 7, 2, 1]),
  action(0.13, 0.18, [1, 3, 4, 1, 4, -2, -6, 4], [-1, 12, 7, -1, 2, -4, -9, 4], [3, 8, 2, 0, 1, 0, -3, -4]),
  action(0.2, 0.26, [3, -8, 2, 3, -3, 9, -2, -1], [4, -11, -5, 4, -3, 12, 1, 0], [6, 4, 5, 2, 5, 4, -3, -3]),
];
const saves = [
  undefined,
  action(0.18, 0.32, [5, -3, 2, 2, 4, 9, -4, 3], [-1, 7, 4, 0, -6, 3, 2, 1], [2, 6, 1, 3, -8, -5, -7, 4]),
  action(0.16, 0.25, [1, 4, -2, 1, -3, -2, -6, -2], [4, -3, -4, 2, 1, 5, -3, 3], [-1, -7, 4, 1, 4, -1, -3, -2]),
  action(0.19, 0.29, [4, 0, -2, 4, -8, 4, -7, 0], [1, 4, 2, 0, -3, 7, 0, 0], [7, 9, 2, 3, -11, -4, -15, 2]),
  action(0.15, 0.36, [-2, 6, 3, 2, -2, 10, 5, -3], [-4, -4, 1, -1, 0, 4, 3, 2], [3, -12, -3, 4, 3, 8, -4, 4]),
  action(0.21, 0.24, [3, -6, 3, 2, 0, -4, -8, 3], [2, 3, -3, 2, 0, -3, -6, -2], [-3, 8, -3, 0, -4, 2, -8, -2]),
];
// Compact release, open shoulders, wrap across the standing foot, or
// lean through the ball. The boot still follows the strike curve.
const releases = [
  undefined,
  action(0.14, 0.21, [2, 4, 2, 0, -2, -2, -2, -2], [-1, -3, 1, 1, 2, -4, 3, 2], [-3, -6, -2, 0, 4, -3, 1, -1]),
  action(0.22, 0.26, [1, -6, -3, 2, 2, 6, -4, 3], [-4, -5, 3, 0, 4, 7, -2, 1], [-1, 5, 1, 1, -2, 3, 2, -3]),
  action(0.19, 0.31, [3, -5, 1, 1, -1, 3, -3, 1], [2, 4, -2, 2, -2, 1, -4, 2], [6, 11, -5, 2, -6, 6, -2, -2]),
  action(0.2, 0.29, [-1, 3, -2, 1, 4, -3, 1, 1], [5, 2, 4, 2, -3, 3, -4, -3], [8, -3, 3, 3, -5, 5, -2, -4]),
];
const variations: Partial<Record<ClipName, typeof headers>> = {
  layoff: releases,
  pass: releases,
  drive: releases,
  switchPlay: releases,
  cross: releases,
  cutback: releases,
  place: releases,
  shoot: releases,
  volley: releases,
  clear: releases,
  punt: releases,
  throwIn: releases,
  leap: headers,
  stoop: headers,
  risingHeader: headers,
  flick: headers,
  header: headers,
  jab: tackles,
  lunge: tackles,
  dragBack: touches,
  soleRoll: touches,
  feint: touches,
  acrossBody: touches,
  protect: touches,
  stumble: touches,
  cut: touches,
  tap: touches,
  knockOn: touches,
  cushion: touches,
  receive: touches,
  chest: touches,
  scoop: saves,
  claim: saves,
  catch: saves,
  tip: saves,
  block: saves,
  parry: saves,
  punch: saves,
  splitStep: saves,
  spread: saves,
  pushOff: saves,
};

// Carry velocity through intermediate keys. Limit tangents at local
// extrema to avoid overshoot and flatten only the ends of one-shot clips.
function slope(a: number, b: number) {
  return a * b <= 0 ? 0 : (2 * a * b) / (a + b);
}
export class Layers {
  values = new Float32Array(8);
  reset() {
    this.values.fill(0);
  }
  add(name: ClipName, time: number, weight = 1, mirror = 1) {
    this.sample(clips[name], time, weight, mirror);
  }
  addMove(name: ClipName, move: MatchMove, seed: number, time: number, weight: number, side: number) {
    this.add(name, time, weight, side);
    const set = variations[name];
    if (!set || time <= -0.27 || time >= 0.42) return;
    // Choose the trunk independently of the boot, including when both
    // have the same take count. Replaying or mirroring keeps the pairing.
    const take = set[eventIndex(move, seed ^ 0x5af2b81d, set.length)];
    if (take) this.sample(take, time, weight, side);
  }
  private sample(clip: ReturnType<typeof action>, time: number, weight: number, mirror: number) {
    if (weight <= 0) return;
    const { keys, loop, before, after } = clip;
    if (!loop && (time <= -before || time >= after)) return;
    const frame = loop ? (time - Math.floor(time)) * 4 : 2 + (2 * time) / (time < 0 ? before : after);
    const k = Math.min(3, Math.floor(frame));
    const t = frame - k;
    const prev = keys[k - 1] ?? keys[loop ? 3 : 0];
    const next = keys[k + 2] ?? keys[loop ? 1 : 4];
    for (let j = 0; j < 8; j++) {
      const a = keys[k][j],
        b = keys[k + 1][j];
      const start = slope(a - prev[j], b - a);
      const end = slope(b - a, next[j] - b);
      // The two halves of an action can have different lengths.
      const ratio = loop ? 1 : 2 / (before + after);
      const v = curve(a, b, k === 2 && !loop ? start * after * ratio : start, k === 1 && !loop ? end * before * ratio : end, t);
      this.values[j] += v * weight * (j === 1 || j === 2 ? mirror : 1) * (j === 3 ? 0.01 : Math.PI / 180);
    }
  }
}

export function keeperCatch(f: MatchFrame, m: MatchMove) {
  if (m.save) return m.save === "catch" || m.save === "claim" || m.save === "smother";
  return f.moves.some((other) => other.slot === m.slot && other.kind === "control" && other.frame === m.frame);
}

export function clipFor(f: MatchFrame, m: MatchMove, speed: number): ClipName | undefined {
  const h = m.contact ? m.contact[2] / 100 : f.at(m.frame, 2) / 10;
  const v = m.speed ?? 0;
  if (m.kind === "keeper_set") return "splitStep";
  if (m.save === "spread") return "spread";
  if (m.save === "set" || m.save === "step") return;
  if (m.save === "punch") return "punch";
  if (m.save === "tip") return "tip";
  if (m.save === "parry") return "parry";
  if (m.control) {
    if (m.kind === "control" && h > 1) return "chest";
    switch (m.control) {
      case "drag":
        return "dragBack";
      case "roll":
        return "soleRoll";
      case "feint":
        return "feint";
      case "across":
        return "acrossBody";
      case "shield":
        return "protect";
      case "heavy":
        return "stumble";
      case "sprint":
        return "knockOn";
      case "close":
        return "tap";
      case "cushion":
        return "cushion";
    }
  }
  switch (m.kind) {
    case "pass":
      return h > 0.43 ? "volley" : v < 10 ? "layoff" : v < 16 ? "pass" : v < 22 ? "drive" : "switchPlay";
    case "cross":
      return v < 15 ? "cutback" : "cross";
    case "shot":
      return h > 0.35 ? "volley" : v < 22 ? "place" : "shoot";
    case "clear":
      return m.slot % 11 === 0 ? "punt" : "clear";
    case "throw":
      return "throwIn";
    case "header":
      return h < 1.45 ? "stoop" : (m.jump ?? 0) > 28 ? "risingHeader" : speed > 4 ? "flick" : "header";
    case "jump":
      return "leap";
    case "tackle":
      return speed > 3 ? "lunge" : "jab";
    case "contact":
      return "stumble";
    case "dive":
      return "pushOff";
    case "keeper_touch":
      return keeperCatch(f, m) ? (h < 0.65 ? "scoop" : h > 1.64 ? "claim" : "catch") : h > 1.65 ? "tip" : h < 0.58 ? "block" : "parry";
    case "touch":
    case "control":
      if (
        f.moves.some(
          (o) => o.slot === m.slot && o.frame === m.frame && (o.left !== undefined || o.kind === "keeper_touch" || o.kind === "header"),
        )
      )
        return;
      if (m.kind === "touch") return speed > 4 ? "cut" : "tap";
      return h > 1 ? "chest" : h > 0.32 ? "cushion" : "receive";
  }
}
export function reaction(pose: PlayerPose | undefined, keeper: boolean, flair: number): ClipName | undefined {
  if (pose === "arms_up") return flair > 0 ? "celebrate" : "salute";
  if (pose === "jump") return "cheer";
  if (pose === "hands_head") return keeper ? "dejected" : "disbelief";
  if (pose === "down") return "cover";
}
