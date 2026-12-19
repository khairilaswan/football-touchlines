import type { MatchMove } from "../../../../types";
import type { techniques } from "./kicks";

// Artist keys relative to the pelvis. Times in milliseconds either side of
// contact, boot locations in cm (forward, up, out), body angles in degrees.
// The third key, at time zero, belongs to the recorded ball and foot.
type Boot = [forward: number, height: number, out: number];
type Body = [lean: number, rotation: number, freeArm: number, kneeDip: number];
const rad = Math.PI / 180;
function swing(name: string, load: number, finish: number, back: Boot, through: Boot, body: Body) {
  return {
    name,
    load: load / 1000,
    follow: finish / 1000,
    back: back[0] / 100,
    heel: back[1] / 100,
    out: back[2] / 100,
    reach: through[0] / 100,
    rise: through[1] / 100,
    finishOut: through[2] / 100,
    lean: body[0] * rad,
    rotation: body[1] * rad,
    freeArm: body[2] * rad,
    dip: body[3] / 100,
  };
}
export type Swing = ReturnType<typeof swing>;

// Keep compatible choices together. The names describe the form of the
// strike, never a request to change the trajectory or outcome.
export const shots = {
  placed: [
    swing("Open hip", 240, 350, [-31, 18, 14], [42, 15, -6], [-5, 13, 21, 2]),
    swing("Short side-foot", 160, 260, [-18, 11, 5], [31, 9, 3], [4, -5, -9, 1]),
    swing("Across the body", 285, 380, [-37, 20, 18], [44, 23, -16], [3, 19, 12, 4]),
    swing("Guided finish", 190, 335, [-23, 14, 9], [46, 12, 2], [-3, 5, 8, -1]),
    swing("Quick snap", 175, 285, [-29, 23, 4], [33, 19, -4], [8, 3, -7, 3]),
    swing("Leaning sweep", 270, 390, [-32, 25, 20], [40, 28, -12], [-11, 16, 24, 1]),
    swing("Checked finish", 225, 270, [-35, 16, 12], [24, 10, -3], [10, -6, 6, 5]),
    swing("Upright push", 210, 365, [-21, 12, 3], [49, 20, 7], [-8, -3, -5, 0]),
  ],
  power: [
    swing("Full laces", 320, 460, [-53, 38, 6], [57, 39, -5], [7, 12, 12, 4]),
    swing("Compact drive", 230, 325, [-38, 26, 2], [47, 21, 1], [10, -5, -14, 1]),
    swing("High follow-through", 295, 450, [-45, 35, 11], [48, 54, -9], [-9, 16, 17, 1]),
    swing("Low follow-through", 270, 380, [-49, 29, 6], [55, 16, -4], [13, 4, 4, 5]),
    swing("Whip across", 290, 410, [-44, 31, 17], [51, 34, -17], [2, 21, 16, 3]),
    swing("Straight swing", 255, 395, [-41, 34, 2], [60, 32, 4], [-4, -7, -8, 0]),
    swing("Deep plant", 310, 425, [-54, 32, 10], [46, 27, -8], [12, 14, 6, 7]),
    swing("Quick release", 205, 340, [-35, 24, 8], [48, 31, -12], [4, 8, -18, 2]),
  ],
  outside: [
    swing("Outside snap", 180, 280, [-25, 16, -5], [35, 13, 10], [4, -7, -9, 2]),
    swing("Outside drive", 285, 405, [-44, 30, -3], [53, 28, 14], [10, -14, 12, 5]),
    swing("Trivela", 270, 430, [-35, 23, -7], [42, 37, 22], [-8, -18, 23, 1]),
    swing("Outside push", 165, 300, [-17, 12, 1], [40, 11, 8], [-3, 4, -4, 0]),
    swing("Outside lift", 230, 365, [-30, 20, -2], [38, 33, 15], [-10, -5, 13, 3]),
    swing("Outside punch", 220, 310, [-37, 27, -6], [34, 19, 4], [12, 6, 4, 4]),
  ],
  volley: [
    swing("Side volley", 305, 440, [-38, 33, 22], [44, 52, -17], [-12, 22, 19, 3]),
    swing("Rising volley", 275, 425, [-34, 28, 7], [50, 58, 2], [-10, 4, 4, 1]),
    swing("Short volley", 190, 290, [-23, 22, 6], [34, 35, -3], [6, -4, -12, 2]),
    swing("Swinging volley", 320, 455, [-45, 40, 16], [51, 49, -13], [-3, 18, 15, 4]),
    swing("Checked volley", 240, 330, [-33, 33, 10], [31, 27, 6], [11, 6, -6, 5]),
    swing("Straight volley", 260, 385, [-40, 29, 3], [57, 43, 1], [1, -6, 10, 0]),
    swing("Hooked volley", 285, 425, [-28, 37, 25], [36, 48, -18], [-8, 25, 23, 3]),
    swing("Guided volley", 225, 350, [-21, 19, 15], [46, 36, -7], [-5, 12, -3, 1]),
  ],
};
export const passes = {
  redirect: [
    swing("One-touch layoff", 110, 215, [-10, 6, 4], [20, 6, 1], [2, -4, -5, 0]),
    swing("Cushioned push", 150, 245, [-14, 8, 6], [23, 5, -4], [-2, 6, 5, 1]),
    swing("Quick flick", 115, 240, [-12, 11, 2], [20, 15, -3], [-6, 2, -2, 0]),
    swing("Open layoff", 155, 265, [-16, 9, 12], [28, 7, -6], [0, 10, 9, 1]),
    swing("Short stab", 130, 205, [-18, 12, 1], [22, 8, 2], [7, -3, -4, 3]),
    swing("Feathered touch", 145, 225, [-7, 5, 7], [17, 9, 4], [-3, 3, 3, -1]),
  ],
  sidefoot: [
    swing("Square push", 205, 320, [-25, 13, 8], [38, 10, 0], [1, 0, 2, 1]),
    swing("Open pass", 235, 345, [-27, 16, 15], [42, 14, -6], [-4, 13, 13, 0]),
    swing("Firm pass", 225, 310, [-33, 18, 4], [44, 12, 2], [7, 4, -6, 4]),
    swing("Short punch", 165, 270, [-22, 15, 3], [31, 9, -3], [6, -5, -9, 2]),
    swing("Extended push", 245, 380, [-24, 12, 8], [50, 18, 4], [-5, 6, 5, -1]),
  ],
  sweep: [
    swing("Low sweep", 245, 355, [-33, 15, 17], [44, 11, -12], [5, 16, 10, 3]),
    swing("High sweep", 275, 410, [-37, 23, 15], [46, 29, -9], [-9, 12, 16, 1]),
    swing("Short sweep", 175, 280, [-19, 11, 13], [28, 12, -9], [3, 8, -8, 2]),
    swing("Wraparound", 280, 375, [-36, 19, 23], [39, 19, -17], [0, 22, 19, 1]),
    swing("Flat diagonal", 255, 360, [-40, 21, 11], [51, 16, -5], [8, 4, 2, 4]),
  ],
  drive: [
    swing("Laces pass", 255, 380, [-42, 27, 4], [51, 22, -3], [5, 5, 8, 3]),
    swing("Quick drive", 190, 310, [-31, 20, 2], [41, 14, 3], [9, -4, -7, 2]),
    swing("Long swing", 310, 450, [-49, 32, 11], [56, 32, -10], [-4, 15, 14, 1]),
    swing("Punched diagonal", 230, 340, [-36, 25, 12], [47, 17, -13], [11, 19, 6, 5]),
    swing("Clipped drive", 270, 415, [-34, 18, 6], [46, 38, 5], [-11, -3, 10, 0]),
  ],
  outside: [
    swing("Outside nudge", 145, 220, [-14, 8, -3], [23, 7, 6], [4, -2, -6, 1]),
    swing("Outside release", 195, 295, [-26, 17, -6], [38, 14, 11], [-3, -12, 9, 2]),
    swing("Outside whip", 245, 370, [-36, 23, -7], [45, 26, 19], [-6, -19, 17, 0]),
    swing("Outside jab", 180, 255, [-25, 18, 1], [28, 11, 5], [8, 4, -3, 3]),
  ],
  heel: [
    swing("Heel tap", 135, 210, [16, 7, 3], [-22, 11, 2], [2, 3, -3, 0]),
    swing("Heel flick", 160, 280, [19, 14, 5], [-33, 29, 8], [9, -9, 10, 4]),
    swing("Reverse sweep", 205, 330, [26, 12, 14], [-39, 19, -7], [6, 18, 15, 2]),
  ],
  volley: [
    swing("Air redirect", 155, 270, [-16, 17, 11], [32, 31, -6], [-3, 9, 3, 2]),
    swing("Volley pass", 260, 385, [-33, 29, 10], [48, 44, -8], [-7, 15, 13, 3]),
  ],
};
export const crosses = {
  cutback: [
    swing("Quick cutback", 185, 290, [-24, 14, 12], [34, 12, -9], [6, 9, -6, 3]),
    swing("Driven cutback", 255, 355, [-39, 22, 7], [48, 16, -5], [10, 6, 7, 4]),
    swing("Open cutback", 230, 335, [-28, 18, 18], [38, 17, -14], [-4, 18, 15, 0]),
    swing("Checked cutback", 210, 275, [-31, 15, 11], [26, 9, -6], [8, -3, 0, 5]),
  ],
  loft: [
    swing("Full cross", 310, 435, [-45, 30, 14], [53, 38, -12], [-6, 15, 13, 3]),
    swing("Whipped cross", 270, 385, [-38, 24, 21], [48, 27, -18], [4, 23, 19, 4]),
    swing("Clipped cross", 240, 375, [-27, 17, 8], [41, 40, 1], [-10, 4, 6, 0]),
    swing("Fast delivery", 210, 335, [-34, 21, 4], [48, 20, -4], [7, 1, -7, 2]),
  ],
  outside: [
    swing("Outside cutback", 200, 300, [-25, 13, -5], [34, 11, 9], [5, -6, 2, 1]),
    swing("Outside cross", 290, 420, [-39, 29, -6], [48, 36, 18], [-7, -17, 18, 3]),
  ],
  volley: [
    swing("First-time cross", 195, 310, [-24, 18, 11], [41, 32, -8], [4, 8, -3, 1]),
    swing("Volley cross", 295, 415, [-38, 30, 19], [51, 48, -16], [-6, 19, 14, 3]),
  ],
};

type Technique = keyof typeof techniques;
export function swingSet(kind: MatchMove["kind"], technique: Technique): readonly Swing[] | undefined {
  if (technique === "heel" || technique === "poke") return kind === "pass" && technique === "heel" ? passes.heel : undefined;
  if (kind === "shot")
    return technique === "shot"
      ? shots.power
      : technique === "volley"
        ? shots.volley
        : technique === "outside"
          ? shots.outside
          : shots.placed;
  if (kind === "cross")
    return technique === "loft"
      ? crosses.loft
      : technique === "volley"
        ? crosses.volley
        : technique === "outside"
          ? crosses.outside
          : crosses.cutback;
  if (kind === "pass" && technique in passes) return passes[technique as keyof typeof passes];
}

// Selection must give the same answer on a scrub, camera change or replay
// at a different frame rate. Use immutable event data, never renderer time.
export function eventIndex(move: MatchMove, seed: number, count: number) {
  let n = seed ^ Math.imul(move.frame, 0x45d9f3b) ^ Math.imul(move.early_ms ?? 0, 0x9e3779b1);
  n = Math.imul(n ^ (n >>> 16), 0x7feb352d);
  n = Math.imul(n ^ (n >>> 15), 0x846ca68b);
  return ((n ^ (n >>> 16)) >>> 0) % count;
}

export function swingFor(move: MatchMove, seed: number, technique: Technique) {
  const set = swingSet(move.kind, technique);
  return set?.[eventIndex(move, seed, set.length)];
}
