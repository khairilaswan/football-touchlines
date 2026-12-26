import type { CrowdMoment } from "./matchTakes";
import type { population } from "./supporters";

export type Population = ReturnType<typeof population>;
export type Bank = keyof Population["banks"];
export const banks: Bank[] = ["sideline", "local", "stand", "stadium"];

// The local and stand recordings start with 18 seconds of background.
// The sideline contains only isolated voices and claps, no looping crowd.
const clips = {
  cheer: [18, 4, 0],
  gasp: [26, 2, 3],
  clap: [30, 3, 6],
  appeal: [36, 2, 9],
} as const;
export type Response = keyof typeof clips;
export function bankCut(bank: Exclude<Bank, "stadium">, response: Response, take: number) {
  const [start, size, single] = clips[response];
  const length = bank === "sideline" ? 1.5 : size;
  const offset = (bank === "sideline" ? single : start) + (take % 2) * length;
  return { offset, length: length - 0.04 };
}

// Preserve the timing and layering of the full stadium arrangements separately.
export const responses: Record<CrowdMoment, [Response, number, Response?]> = {
  goal_home: ["cheer", 1, "clap"],
  goal_away: ["cheer", 1, "clap"],
  chance_home: ["gasp", 0.6],
  chance_away: ["gasp", 0.6],
  miss: ["gasp", 0.85],
  woodwork: ["gasp", 0.99, "appeal"],
  save: ["clap", 0.72],
  rescue: ["cheer", 0.75],
  penalty_home: ["cheer", 0.7],
  penalty_away: ["appeal", 0.77, "gasp"],
  card: ["appeal", 0.58],
  red: ["appeal", 0.86, "gasp"],
  decision_against_home: ["appeal", 0.55],
  decision_against_away: ["appeal", 0.55],
  var_check: ["gasp", 0.26],
  var_roar: ["cheer", 0.94, "clap"],
  var_boo: ["appeal", 0.92, "gasp"],
  steal_home: ["clap", 0.42],
  steal_away: ["clap", 0.42],
  set_piece_home: ["appeal", 0.42],
  set_piece_away: ["appeal", 0.42],
  kickoff: ["clap", 0.57],
  half_time: ["clap", 0.46],
  full_time: ["clap", 0.76],
  sub: ["clap", 0.48],
  injury: ["gasp", 0.25],
};

// Start, width and number of takes in the support bank.
export const supporterCuts = {
  closeClap: [0, 0.4, 4],
  groupClap: [1.6, 0.4, 4],
  fewBoos: [3.2, 2, 1],
  localBoos: [5.2, 2, 1],
  standBoos: [7.2, 2, 1],
  fewGasps: [9.2, 1, 1],
  standGasps: [10.2, 2, 1],
  localGoal: [12.2, 4, 1],
  applause: [16.2, 4, 1],
} as const;
export type SupporterCut = keyof typeof supporterCuts;
