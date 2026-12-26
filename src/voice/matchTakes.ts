import type { SoundOccasion } from "./matchSoundConfig";

export type PitchSfx = "kick" | "post" | "net" | "header" | "glove" | "bounce" | "tackle";
export type CrowdMoment = Exclude<SoundOccasion, "ambient" | `sfx_${string}`>;
export type StemKey = "ambient" | "eruption" | "protest" | "groan" | "ovation" | "terrace" | "applause";

// One draw per audible event. A fresh permutation must start with a
// different take even if it happens to shuffle into the previous order.
export class TakeRotation {
  private bags = new Map<string, { left: number[]; last: number }>();
  constructor(private random = Math.random) {}

  next(key: string, count: number) {
    let bag = this.bags.get(key);
    if (!bag) {
      bag = { left: [], last: -1 };
      this.bags.set(key, bag);
    }
    if (!bag.left.length) {
      const a = bag.left;
      for (let i = 0; i < count; i++) {
        const j = Math.floor(this.random() * (i + 1));
        a[i] = j === i ? i : a[j];
        a[j] = i;
      }
      if (count > 1 && a[count - 1] === bag.last) {
        const swap = Math.floor(this.random() * (count - 1));
        [a[count - 1], a[swap]] = [a[swap], a[count - 1]];
      }
    }
    return (bag.last = bag.left.pop()!);
  }
}

// Cut and layer the licensed recordings in memory. Times are seconds in
// the source, except for delay and fade-in which use the playback clock.
function layer(stem: StemKey, start = 0) {
  return (gain: number, offset: number, length: number, delay = 0, rate = 1, pan = 0, attack = 0.07) => ({
    stem,
    gain,
    offset: start + offset,
    length,
    delay,
    rate,
    pan,
    attack,
  });
}
const stand = layer("ambient"),
  clap = layer("applause"),
  roar = layer("eruption"),
  visitors = layer("terrace", 3.4),
  gasp = layer("groan", 1.35),
  groan = layer("groan"),
  ovation = layer("ovation"),
  terrace = layer("terrace"),
  jeer = layer("protest", 6.2);
export type Layer = ReturnType<typeof stand>;
function take(name: string, ...layers: Layer[]) {
  return { name, layers };
}
type Take = ReturnType<typeof take>;
type Choices = [Take, Take, Take, ...Take[]];

// Leave room for the small timing and pitch changes applied in a match.
export const reactions: Record<CrowdMoment | "ambient", Choices> = {
  ambient: [
    take("Terrace swell", stand(0.42, 8.1, 5.1, 0, 0.96, -0.34, 0.8)),
    take("Scattered clapping", stand(0.26, 3.1, 4.6, 0, 1.02, 0.35, 0.7), clap(0.22, 1.4, 2.5, 0.5, 0.95, -0.35, 0.5)),
    take("Travelling end", stand(0.29, 0.6, 4.3, 0, 0.98, -0.12, 0.75), visitors(0.17, 0.8, 2.4, 0.42, 1.03, 0.58, 0.67)),
    take("Clap and answer", clap(0.17, 0.84, 1.35, 0, 0.98, -0.45, 0.3), clap(0.22, 1.76, 1.9, 1.17, 1.03, 0.32, 0.35)),
  ],
  goal_home: [
    take("Instant eruption", roar(1.04, 0, 7.9, 0, 1, -0.12, 0.035), clap(0.54, 0.6, 3.5, 0.52, 1.03, 0.26)),
    take(
      "Two stands rising",
      visitors(0.6, 0.12, 3.44, 0, 1.04, 0.37),
      roar(0.93, 0.96, 6.9, 0.16, 0.965, -0.32, 0.16),
      stand(0.3, 15.45, 2.45, 1.68),
    ),
    take(
      "Gasp then release",
      gasp(0.52, 0.15, 1.36, 0, 1.03),
      roar(1, 0.43, 6.2, 0.22, 1.03, -0.1),
      clap(0.66, 1.02, 3.08, 1.87, 0.97, 0.26),
    ),
    take("Sustained roar", roar(0.84, 1.33, 4.03, 0, 1.015, -0.29, 0.04), roar(0.56, 4.14, 5.28, 1.46, 0.94, 0.39, 0.4)),
  ],
  goal_away: [
    take("Away end only", visitors(1.15, 0.03, 5.9, 0, 1, 0.46)),
    take("Groan and cheer", jeer(0.26, 1.34, 1.74, 0, 0.93, -0.44), visitors(1.02, 0.46, 3.45, 0.17, 1.04, 0.52)),
    take("Distant surge", roar(0.78, 1.85, 5.46, 0, 0.97, 0.54), clap(0.31, 1.15, 2.76, 1.07, 1, 0.32)),
  ],
  chance_home: [
    take("Sharp intake", gasp(0.78, 0.04, 1.57, 0, 1.035, -0.23)),
    take("Rolling excitement", stand(0.52, 15.25, 2.52), gasp(0.58, 0.44, 1.9, 0.13, 0.97, -0.3)),
    take("Rising shouts", visitors(0.6, 0.29, 1.27, 0, 1.08, -0.33), gasp(0.48, 0.12, 1.76, 0.25, 1.02, 0.21)),
  ],
  chance_away: [
    take("Anxious murmur", stand(0.52, 10.57, 1.63, 0, 0.94, -0.18), gasp(0.29, 0.61, 1.52, 0.1, 0.95)),
    take("Away shouts", visitors(0.74, 0.3, 1.63, 0, 1.05, 0.55)),
    take("Collective gasp", gasp(0.51, 0.03, 2.2, 0, 0.92, -0.27), stand(0.34, 16.79, 1.12, 0.39, 0.96, 0.48)),
  ],
  miss: [
    take("Over the bar", groan(0.83, 1.08, 4, 0.15)),
    take("Just wide", groan(0.7, 1.57, 3.16, 0.21, 1.06), clap(0.29, 1.1, 1.85, 1.54)),
    take("Heads in hands", gasp(0.35, 0.26, 1.1), groan(0.78, 1.82, 3.6, 0.38, 0.94)),
  ],
  rescue: [
    take("Off the line", groan(0.6, 1.93, 1.56), terrace(0.78, 3.51, 4.9, 0.25)),
    take("Acclaim", ovation(0.88, 0.6, 4.7), clap(0.51, 0.55, 2.8, 0.54)),
    take("Saved again", gasp(0.52, 0.2, 1.3), roar(0.48, 1.1, 2.78, 0.34), clap(0.41, 1.2, 2.7, 0.76)),
  ],
  save: [
    take("Quick applause", clap(0.62, 0.85, 2.25, 0, 1.05)),
    take("Relief", gasp(0.33, 1.04, 1.23, 0, 0.93), clap(0.5, 0.5, 3.45, 0.23, 0.98, -0.25)),
    take("Keeper salute", visitors(0.47, 0.52, 1.33, 0, 1.02, -0.23), clap(0.68, 1.74, 2.36, 0.39, 1, 0.28)),
  ],
  woodwork: [
    take("Sudden gasp", gasp(0.88, 0.12, 2.25, 0, 1.035)),
    take("Disbelief", stand(0.62, 15.4, 2.51), jeer(0.33, 1.56, 1.66, 0.34, 0.92, -0.23)),
    take("Ripple of voices", gasp(0.59, 0.49, 1.8, 0, 0.97, 0.31), visitors(0.53, 0.17, 2.6, 0.13, 0.94, -0.29)),
  ],
  card: [
    take("Short protest", jeer(0.48, 0.08, 1.88, 0, 1.04)),
    take("Split opinion", clap(0.41, 1.15, 1.95, 0, 1, -0.29), jeer(0.35, 0.73, 2.35, 0.14, 0.98, 0.42)),
    take("Mutter", stand(0.49, 15.43, 2.45), jeer(0.35, 1.27, 1.9, 0.24, 0.94)),
  ],
  red: [
    take("Uproar", jeer(0.89, 0.04, 3.29), stand(0.49, 15.12, 2.74, 0.6)),
    take("Shock then boos", gasp(0.61, 0.08, 1.72), jeer(0.81, 0.52, 2.6, 0.34, 0.95, -0.3)),
    take("Opposing ends", jeer(0.73, 0.25, 2.9, 0, 1.03, -0.34), visitors(0.73, 0.38, 3.44, 0.41, 1, 0.48)),
  ],
  decision_against_away: [
    take("Travelling protest", jeer(0.58, 0.33, 2.06, 0, 1.02, 0.44)),
    take("Appeal", groan(0.51, 1.72, 1.9, 0, 1, 0.35), jeer(0.37, 0.6, 1.65, 0.3, 1.04, 0.49)),
    take("Whistles", ovation(0.51, 4.2, 2.59, 0, 1, 0.47), jeer(0.45, 0.4, 2.26, 0.13, 0.95, 0.52)),
  ],
  steal_away: [
    take("Travelling cheer", visitors(0.6, 0.4, 1.4, 0, 1.01, 0.49)),
    take("Quick reply", terrace(0.51, 3.79, 1.28, 0, 1.05, 0.5)),
    take("Away applause", clap(0.56, 1.17, 1.78, 0, 1, 0.46), visitors(0.4, 1.1, 1.28, 0.09, 0.98, 0.52)),
  ],
  set_piece_away: [
    take("Away corner", visitors(0.56, 0.4, 2.7, 0, 1.01, 0.51, 0.4)),
    take("Urging on", terrace(0.46, 1.07, 2.86, 0, 1.02, 0.48, 0.34)),
    take("Claps behind goal", clap(0.47, 0.61, 2.8, 0, 1, 0.36), ovation(0.52, 2.95, 2.4, 0.45, 1.03, 0.54)),
  ],
  decision_against_home: [
    take("Sharp jeers", jeer(0.72, 0.02, 2.17, 0, 1.045, -0.2)),
    take("Long dissent", jeer(0.68, 0.57, 2.76, 0, 0.93), stand(0.46, 16.7, 1.23, 0.66, 0.95, 0.31)),
    take("Disputed call", gasp(0.37, 0.31, 1.34), jeer(0.61, 1.04, 2.27, 0.18, 0.98, -0.36)),
  ],
  steal_home: [
    take("Brief cheer", roar(0.32, 2.28, 1.03, 0, 1.08, -0.25, 0.12), clap(0.35, 1.47, 1.6, 0.19)),
    take("Clapping", clap(0.53, 1.06, 1.45, 0, 1.05, -0.22)),
    take("Approval", stand(0.47, 8.81, 1.34), visitors(0.35, 0.32, 1.32, 0.12, 1.06, 0.3)),
  ],
  penalty_home: [
    take("Penalty won", roar(0.63, 0.29, 2.55, 0.08), clap(0.46, 0.8, 2.92, 0.34)),
    take("Anticipation", gasp(0.63, 0.21, 1.9), visitors(0.67, 0.18, 3.6, 0.36, 1.05, -0.29)),
    take("Stand ovation", clap(0.72, 0.65, 3.52), roar(0.54, 1.76, 3.47, 0.23, 0.98, -0.22)),
  ],
  penalty_away: [
    take("Angry terrace", jeer(0.87, 0.04, 3.23, 0.08, 0.94, -0.25)),
    take("Shock and dissent", gasp(0.56, 0.12, 1.4), jeer(0.72, 0.46, 2.72, 0.29)),
    take("Divided stands", visitors(0.62, 0.18, 2.75, 0.04, 1, 0.5), jeer(0.73, 0.84, 2.39, 0.24, 0.96, -0.43)),
  ],
  set_piece_home: [
    take("Building pressure", clap(0.41, 0.6, 2.66, 0, 0.97, -0.19, 0.25), gasp(0.27, 0.18, 1.76, 0.37, 0.95, 0.18, 0.28)),
    take("Rolling encouragement", stand(0.54, 15, 2.87, 0, 1, -0.34, 0.3), clap(0.32, 1.68, 2.33, 0.47, 0.96, 0.25)),
    take("Rising voices", visitors(0.38, 0.03, 2.72, 0, 0.97, -0.29, 0.42), stand(0.47, 8.63, 2.16, 0.53)),
  ],
  kickoff: [
    take("Opening applause", clap(0.69, 0.31, 3.57), stand(0.36, 15.03, 2.9, 0.21)),
    take("Teams away", visitors(0.5, 0.28, 2.69, 0, 1.02, 0.31), clap(0.49, 1.17, 2.87, 0.37, 0.98, -0.37)),
    take("Rising terrace", stand(0.63, 15.38, 2.52), roar(0.34, 2.48, 2.81, 0.26, 1.03, -0.15, 0.35)),
  ],
  half_time: [
    take("Interval applause", clap(0.58, 0.65, 3.46, 0.35)),
    take("Half-time murmur", stand(0.55, 9.67, 3.46, 0.24, 0.96), clap(0.32, 1.2, 2.73, 0.74, 1, 0.3)),
    take("Encouragement", visitors(0.4, 0.6, 2.4, 0.32, 1, -0.38), clap(0.48, 1.61, 2.4, 0.93)),
  ],
  full_time: [
    take("Final applause", clap(0.85, 0.51, 3.62, 0.5), stand(0.4, 15.1, 2.77, 0.94)),
    take("Salute", visitors(0.64, 0.17, 3.78, 0.39, 0.98, 0.27), clap(0.72, 0.84, 3.29, 0.99, 0.98, -0.34)),
    take("Sustained applause", clap(0.62, 0.41, 3.17, 0.12, 0.95, -0.31), clap(0.55, 1.06, 3.02, 1.37, 1.045, 0.33)),
  ],
  sub: [
    take("Welcome", clap(0.49, 0.93, 2.29, 0, 1.03)),
    take("Send-off", clap(0.5, 0.55, 3.46, 0, 0.97, -0.21), stand(0.3, 10.72, 1.81, 0.39)),
    take("Polite applause", clap(0.38, 2.12, 1.94), clap(0.24, 1.31, 1.7, 0.41, 1.05, 0.23)),
  ],
  injury: [
    take("Concern", stand(0.29, 4.7, 3.13, 0, 0.94, -0.27, 0.42)),
    take("Nervous gasp", gasp(0.22, 1.17, 1.24, 0, 0.91), stand(0.22, 7.31, 2.54, 0.57, 0.96, 0.24)),
    take("Quiet support", stand(0.24, 12.26, 2.5), clap(0.17, 2.06, 1.93, 1.16, 0.96, -0.29, 0.32)),
  ],
  var_check: [
    take("Tense hush", stand(0.31, 4.96, 3.65, 0, 0.92, -0.26)),
    take("Uncertain voices", gasp(0.31, 0.56, 1.84, 0, 0.88), stand(0.29, 10.42, 2.5, 0.58)),
    take("Uneasy stands", stand(0.37, 8.73, 2.53, 0, 0.95), visitors(0.15, 1.31, 2.51, 0.64, 0.92, 0.26)),
  ],
  var_roar: [
    take("Relief", roar(0.79, 1.17, 4.04, 0, 1.03), clap(0.42, 0.9, 3.17, 0.34)),
    take("Yes from the stands", visitors(0.76, 0.18, 3.65), roar(0.62, 2, 3.33, 0.19, 0.99, -0.34)),
    take("Swell and applause", clap(0.64, 0.64, 3.41), roar(0.73, 0.44, 3.61, 0.36, 0.97, 0.27, 0.22)),
  ],
  var_boo: [
    take("Denied", jeer(0.88, 0.11, 3.22, 0, 0.94)),
    take("Delayed anger", stand(0.51, 16.67, 1.31), jeer(0.83, 0.44, 2.75, 0.28, 1.02, -0.29)),
    take("Appeals", jeer(0.71, 0.72, 2.52, 0, 0.96, -0.33), gasp(0.44, 0.25, 1.53, 0.48, 0.95, 0.28)),
  ],
};
