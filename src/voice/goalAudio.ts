import { goalWaveStart, type GoalReaction } from "../goalReaction";
import { bankCut, banks, supporterCuts, type Bank, type Population } from "./crowdBanks";
import type { CrowdMoment, Layer } from "./matchTakes";
import { sections, type Section, type SupporterStyle } from "./supporters";

type GoalLayer = Omit<Layer, "stem"> & {
  stem: Exclude<Bank, "stadium"> | "support" | "eruption" | "applause" | Section;
  release: number;
  supporter: boolean;
};

// Alternate the leading section, source region and pitch together. Keep the
// first crest of the stadium recording close to the ball crossing the line.
const takes = [
  { offset: 0.14, rate: 1.01, pan: -0.29, lag: 0.12 },
  { offset: 0.31, rate: 0.96, pan: 0.21, lag: 0.19 },
  { offset: 0.22, rate: 1.04, pan: 0.34, lag: 0.15 },
  { offset: 0.38, rate: 0.99, pan: -0.17, lag: 0.23 },
];
export const goalTakeCount = takes.length;

/** The live screen delivers a check in the same update as the goal, then
 * sends a home-relative verdict later. Matchday retains the last goal much
 * longer, so that alone cannot identify a card or a disallowed strike. */
export class GoalReview {
  private scored?: GoalReaction;
  private checking?: GoalReaction;

  nextFrame() {
    this.scored = undefined;
  }

  onMoment(event: CrowdMoment, goal?: GoalReaction) {
    if (event === "goal_home" || event === "goal_away") {
      this.scored = goal;
      this.checking = undefined;
    } else if (event === "var_check") {
      this.checking = this.scored;
      this.scored = undefined;
      return this.checking;
    } else if (event === "var_roar" || event === "var_boo") {
      const checked = this.checking;
      this.checking = undefined;
      if (checked && (checked.team === 0) === (event === "var_roar")) return checked;
    }
  }
}

/** Relative gains only. Match volume, goal importance and end size are
 * applied once by Crowd. Delays are in audio seconds, even at fast playback. */
export function goalAudio(goal: GoalReaction, group: Population, style: SupporterStyle, take: number, fast: boolean) {
  const layers: GoalLayer[] = [];
  const { offset, rate, pan, lag } = takes[take];
  const { sideline, local, stand, stadium } = group.banks;
  const { kind, surge, participation } = goal;
  const add = (stem: GoalLayer["stem"], offset: number, length: number, delay: number, gain: number,
    rate: number, pan: number, attack: number, release: number, supporter = false) => {
    if (gain > 0) layers.push({ stem, offset, length, delay, gain, rate, pan, attack, release, supporter });
  };
  if (!sideline && !local && !stand && !stadium) return layers;

  if (kind === "consolation") {
    // A few individuals, never the club's synchronised clap pattern.
    const [start, width, count] = supporterCuts.closeClap;
    const times = [lag, 0.44 + lag * 2, 1.23 - lag, 1.62 + lag];
    const hits = fast ? 1 : stand || stadium ? 4 : 2;
    for (let i = 0; i < hits; i++) {
      add("support", start + ((i + take) % count) * width, width - 0.035, times[i],
        i % 2 ? 0.94 : 1.35, i % 2 ? 0.94 : rate, i % 2 ? pan : -pan, 0.003, 0.08, true);
    }
    return layers;
  }

  const urgent = kind === "pursuit";
  const brief = urgent || kind === "rout" || kind === "insurance";
  const winner = kind === "go_ahead" && surge > 0.28;
  const wave = goalWaveStart(lag * 2);
  const equaliser = kind === "equaliser";
  const burst = fast ? 1.35 : brief ? 1.2 + 2.3 * participation : equaliser ? 3.2 + surge : 4.4 + 1.5 * surge;
  // Start with the populated banks only. Small away sections must never
  // inherit the home stadium's sound, even on a stoppage-time goal.
  add("eruption", offset, burst, 0.04, stadium * ((equaliser ? 0.69 : 0.88) + 0.24 * surge), rate, pan, 0.03, 1.1);
  for (const bank of banks) {
    if (bank === "stadium" || !group.banks[bank]) continue;
    const cheer = bankCut(bank, "cheer", take);
    add(bank, cheer.offset, Math.min(burst, cheer.length), 0.05, group.banks[bank], rate, pan, 0.03, 0.64);
    if (fast) continue;
    const clap = bankCut(bank, "clap", take + 1);
    add(bank, clap.offset, clap.length, urgent ? 0.36 : 0.95, 0.55 * group.banks[bank], 2 - rate, -pan, 0.08, 0.55);
    if (winner) {
      const answer = bankCut(bank, "cheer", take + 1);
      add(bank, answer.offset, answer.length, wave, group.banks[bank] * surge, 2 - rate, -pan, 0.1, 0.84);
    }
  }
  if (fast || !stadium) return layers;

  add("applause", equaliser ? 1.14 : 0.7, brief ? 2.35 : 3, urgent || equaliser ? 0.22 : 0.56, stadium * (urgent || equaliser ? 0.82 : 0.49),
    2 - rate, -pan, 0.12, 0.52);
  if (brief) return layers;

  // The near and far stands rise a fraction apart. An equaliser releases
  // into sustained applause. A big lead change gets another full roar.
  add("ovation", 0.79 + lag, 3.65, lag, stadium * (0.48 + surge * 0.43), 2 - rate, -pan, 0.08, 0.75);
  const chant = (section: Section, delay: number, length: number, gain: number, direction: number) => {
    const source = sections[section];
    const start = source.offset + (source.length - length) * take / goalTakeCount;
    add(section, start, length, delay, stadium * gain * source.level, rate, direction, 0.65, 1.4, true);
  };
  if (winner) {
    add("eruption", 1.82 + lag, 3.2, lag + 0.12, stadium * 0.84 * surge, 0.87 / rate, -pan * 1.6, 0.14, 1.05);
    add("eruption", 0.58 + lag, 3.6 + 2.6 * surge, wave, stadium * (0.4 + 0.82 * surge),
      0.94 / rate, -pan, 0.14, 1.9);
    chant(style.lead, wave + 0.37, 5 + 3.4 * surge, 0.77, pan);
    const reply = style.answer === "protest" ? style.lead : style.answer;
    chant(reply, wave + style.replyDelay, 4.1 + 3 * surge, 0.66 * surge, -pan);
  } else {
    chant(style.lead, 2.2, 4.1 + 2.4 * surge, 0.53, pan);
    if (equaliser) add("support", supporterCuts.applause[0], 3.9, 1.65, stadium * 0.84, rate, -pan, 0.28, 0.9, true);
  }
  return layers;
}
