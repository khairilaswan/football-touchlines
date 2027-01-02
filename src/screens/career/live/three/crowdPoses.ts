import { MathUtils } from "three";
import type { CrowdCue } from "./atmosphere";
import type { Matchday } from "../../../../matchday";
import { goalMovement } from "./crowdCelebrations";

const { smoothstep: ease } = MathUtils;
const { sin, cos, max, PI } = Math;
const fract = (x: number) => x - Math.floor(x);

// Use one portrait for the whole match. An adjacent fan may share a team
// shirt, but shouldn't have the same face even if the shirt is different.
export function unlike(fan: number, neighbour: number, noise: () => number) {
  return fan === neighbour ? (fan + 1 + Math.floor(noise() * 23)) % 24 : fan;
}

// A few hundred shared skeletons, independent of ground capacity. Each
// section has its own place in the chant, with independent rhythms inside it.
const sections = 8;
export const people = 24;
export const perEnd = sections * people;

// Split the existing pairs between standard and wider rows. Each reach
// has at least two different section timings, without adding rig rows.
const pairWidths = [0.56, 0.56, 0.70, 0.84, 0.84, 0.70, 0.56, 0.56];
export function pairSection(index: number, width: number) {
  const current = Math.floor(index / people) % sections;
  const band = width < 0.63 ? Math.min(1, Math.min(current, 7 - current)) : width < 0.77 ? 2 : 3;
  const section = current < 4 ? band : 7 - band;
  return { first: Math.floor(index / perEnd) * perEnd + section * people, width: pairWidths[section] };
}

export function poseIndex(x: number, z: number, team: number, seed: number) {
  const section = Math.floor(fract(x * 0.017 + z * 0.013) * sections);
  // Reserve the first four rows for matched neighbours. Unpaired seats can
  // never receive half of a high five or reach across an empty seat.
  const first = team * perEnd + section * people;
  const rank = exitRank(seed);
  // The first groups out are casual supporters and families. Reserve
  // scarves and paired poses for people remaining in the section.
  if (rank <= 0.36) {
    const slot = rank < 0.13 ? 20 : rank < 0.23 ? 16 : 12;
    return first + slot + Math.floor(seed * 3.999);
  }
  const core = section === 0 || section === 4;
  const family = section === 2 || section === 6;
  return first + (core ? 4 + Math.floor(seed * 10) : family ? 12 + Math.floor(seed * 10) : 4 + Math.floor(seed * 19.999));
}

export const exitRank = (seed: number) => fract(seed * 83.23);

export const carriesScarf = (index: number) => index % people === 4 || index % people === 5;

export function temperament(index: number) {
  const team = Math.floor(index / perEnd);
  const block = Math.floor((index % perEnd) / people);
  const section = block * (2 * PI / sections);
  const seed = fract((index + 1) * 0.618033989);
  const slot = index % people;
  const kind = slot < 4 ? "regular" : slot < 8 ? "organised" : slot < 12 ? "diehard" :
    slot < 16 ? "regular" : slot < 20 ? "family" : "casual";
  return {
    team, section, kind,
    partner: index % people < 4 ? (index % 2 === 0 ? 1 : -1) : 0,
    extraReach: pairWidths[block] - 0.56,
    highFive: index % people === 2 || index % people === 3,
    scarf: carriesScarf(index),
    phase: seed * 2 * PI,
    delay: 0.12 + 0.29 * fract(seed * 11.3) + 0.12 * (1 + sin(section)),
    enthusiasm: fract(seed * 17.12),
    style: fract(seed * 49.53),
    tempo: fract(seed * 23.71),
    lead: fract(seed * 6.24) < 0.5 ? -1 : 1,
  };
}
export type Person = ReturnType<typeof temperament>;

/** Continuous weights, sampled from match time. There is no previous frame
 * to reset on a replay seek, camera cut, change of speed or pause. */
export function reaction(person: Person, time: number, cues: readonly CrowdCue[], welcome: number, teams?: Matchday["teams"]) {
  const { team, section, phase, delay, enthusiasm: keen, style, tempo } = person;
  const chant = ease(sin(time * 0.31 - section + team * PI + 0.26 * sin(phase)), 0.61, 0.99);
  const mood = teams?.[team];
  let movement: ReturnType<typeof goalMovement>;
  let build = mood?.anticipation ?? 0, dread = mood?.dread ?? 0;
  let routine = 1, standingChant = 1;
  for (const cue of cues) {
    const goal = cue.type === "goal" ? teams?.[cue.team]?.goal : undefined;
    if (goal) {
      const until = goal.duration;
      routine *= 1 - ease(cue.age, 0, 0.44) * (1 - ease(cue.age, until - 1, until + 1)) * cue.release;
      // A fan already on their feet stops singing first. Stay up through
      // the result, then sit if the reaction doesn't keep them standing.
      standingChant *= 1 - ease(cue.age - delay, 0.4, 1.25) * (1 - ease(cue.age, until - 1, until + 1)) * cue.release;
    }
    const before = cue.leadIn?.[team];
    if (!before) continue;
    const hold = cue.release * (1 - ease(cue.age - delay, 0.3, 0.94));
    build = max(build, before.anticipation * hold);
    dread = max(dread, before.dread * hold);
  }
  const watching = ease(max(build, dread) + 0.14 * keen, 0.15, 0.88);
  const backing = mood ? 0.28 + 0.51 * mood.hope + 0.32 * mood.excitement : 1;
  const organised = person.kind === "organised", loyal = person.kind === "diehard";
  const family = person.kind === "family", casual = person.kind === "casual";
  const band = organised ? (mood?.terrace.organised ? 1.4 : 1.16) : loyal ? 1.05 : family ? 0.51 : casual ? 0.25 : 1;
  const campaign = mood?.campaign, response = mood?.response;
  const quiet = campaign?.kind === "silence" || campaign?.kind === "backs";
  const singing = quiet ? 0 : Math.min(1, chant * band * (organised || loyal ? 1 : ease(keen, 0.24, 0.89)) *
    (loyal ? 1 : backing) * (1 + 0.19 * (mood?.terrace.passion ?? 0))) * (1 - 0.93 * watching) * routine;
  // A brief adjustment and then a hold, rather than rocking the whole
  // row back and forth. Keep these changes tied to the replay clock.
  const period = 6.4 + 5.8 * tempo;
  const rest = time + phase * 1.86;
  const cycle = Math.floor(rest / period);
  const tRest = rest - cycle * period;
  const restEnd = 1.1 + 1.9 * fract(phase + cycle * 0.618);
  const fidget = ease(tRest, 0, 0.56) * (1 - ease(tRest, restEnd, restEnd + 0.68)) * (1 - watching);
  const glance = person.lead * (fract(cycle * 0.37 + style) < 0.45 ? -1 : 1) *
    ease(tRest, 0.14, 0.45) * (1 - ease(tRest, 0.76 + tempo, 1.13 + tempo)) * (1 - watching);
  // Willingness determines who stands, never the height of their hips.
  const join = keen > (organised ? 0.56 : loyal ? 0.69 : 0.85);
  let up = max(keen > 0.44 ? welcome : 0, join && !quiet ? ease(chant, 0.22, 0.57) * standingChant : 0),
    clap = max(welcome * (0.7 + 0.3 * keen), singing * (style < 0.6 ? 1 : 0.22)),
    pump = style >= 0.6 ? singing : 0,
    roar = 0, slump = 0, appeal = 0, tense = max((mood?.anxiety ?? 0) * keen * 0.36, watching);
  // A staggered rise from the keenest spectators. Hold the fists and applause
  // until an outcome is visible. The threatened end leans in, mostly seated.
  const threshold = 0.82 - 0.55 * keen + 0.06 * sin(section) + (casual ? 0.12 : loyal || organised ? -0.09 : 0);
  up = max(up, ease(build + 0.52 * dread, threshold, threshold + 0.32));
  for (const cue of cues) {
    const t = cue.age - delay;
    if (t <= 0) continue;
    const theirSide = cue.team === team;
    const rise = ease(t, 0, 0.44 + 0.26 * tempo) * cue.release;
    if (cue.type === "goal") {
      // Keep individual timing and gestures. A few diehards will still stand
      // for a consolation, while most of the end stays in its seats.
      const goal = teams?.[cue.team]?.goal;
      const surge = goal?.surge ?? 0;
      const shared = person.partner !== 0 && goal && goal.kind !== "pursuit" && goal.participation > 0.73;
      const response = goal && !shared ? ease(keen + goal.participation, 0.91, 1.01) : 1;
      const peak = goal ? goal.peak * (0.69 + 0.54 * keen) : 3.5 + 5 * keen;
      const settle = goal ? goal.duration * (0.8 + 0.2 * keen) : 12 + 5 * keen;
      const burst = ease(t, 0, (0.44 + 0.26 * tempo) * (1 - 0.15 * surge)) * cue.release;
      if (theirSide) {
        // Fists first, then a mix of chants and applause as the end settles.
        const party = style < 0.19 - 0.14 * surge || goal?.kind === "consolation"
          ? 0 : response * burst * (1 - ease(t, peak, peak + 1.2));
        const sustain = response * burst * (1 - ease(t, settle, settle + 1.5));
        const stand = response >= 0.5 ? burst * (1 - ease(t, settle + 0.24 * tempo, settle + 0.82 + 0.38 * tempo)) : 0;
        up = max(up, stand);
        roar = max(roar, party);
        const seated = goal?.kind === "consolation" && keen > 0.57 ? rise * (1 - ease(t, 1, 2.7)) : 0;
        clap = max(clap, seated, sustain * (1 - party));
        if (goal?.kind !== "consolation") {
          pump = max(pump, sustain * (style > 0.57 - 0.34 * surge ? 1 : 0));
          if (goal && sustain > 0) movement = goalMovement(person, goal, cue.age, sustain, true);
        }
      } else {
        const shock = 2 + 4 * keen + 6 * surge;
        const dismay = response * burst * (1 - ease(t, shock, shock + 1.4));
        slump = max(slump, dismay);
        if (goal && dismay > 0 && goal.kind !== "consolation") movement = goalMovement(person, goal, cue.age, dismay, false);
        if (style > 0.83 && response >= 0.5) up = max(up, burst * (1 - ease(t, shock, shock + 0.94)));
      }
    } else {
      const short = rise * (1 - ease(t, 0.8 + keen, 2.3 + keen));
      if (cue.type === "shot") {
        tense = max(tense, short);
        if (theirSide && keen > 0.76) up = max(up, short);
      } else if (cue.type === "yellow" || cue.type === "red") {
        if (!theirSide && keen > 0.29) appeal = max(appeal, short);
        if (theirSide && keen > 0.64) clap = max(clap, short);
      } else if (theirSide && !(cue.type === "substitution" && response)) {
        clap = max(clap, short);
        if (cue.type === "save" && keen > 0.53) pump = max(pump, short);
      } else if (cue.type === "save") {
        slump = max(slump, short * (0.5 + 0.5 * keen));
      }
    }
  }
  let turn = 0;
  const wave = (age: number, duration: number) => ease(age - delay, 0, 0.64) * (1 - ease(age, duration - 1, duration));
  if (mood && response) {
    const w = wave(mood.seconds - response.start, response.duration);
    if (response.kind === "boo" || response.kind === "sub_boos") {
      if (!family && !casual) appeal = max(appeal, w);
    } else if (response.kind === "groan") slump = max(slump, w * (loyal ? 0.4 : 1));
    else {
      clap = max(clap, w);
      if (response.kind === "ovation" || (response.kind === "welcome" && !casual)) up = max(up, w);
      if (response.kind === "chant" && (organised || loyal)) {
        up = max(up, w);
        pump = max(pump, w * (0.6 + 0.4 * sin((mood.seconds - response.start) * PI / response.rhythm)));
      }
    }
  } else if (campaign && !casual && !family) {
    const w = wave(campaign.age, campaign.length) * (1 - watching);
    if (campaign.kind === "chant") {
      up = max(up, w);
      appeal = max(appeal, w);
    } else if (campaign.kind === "sarcasm") clap = max(clap, w);
    else if (campaign.kind === "backs" && (organised || loyal || keen > 0.62)) {
      up = max(up, w);
      turn = w * w * PI;
    }
  }
  clap *= (1 - slump) * (1 - appeal) * (1 - roar);
  pump *= (1 - slump) * (1 - appeal);
  const beat = campaign?.kind === "sarcasm" ? time * 7.25 + 0.18 * phase :
    organised ? time * 13.4 - section + 0.13 * phase : time * (12.4 + tempo * 4.1) + phase;
  const bounce = 0.5 - 0.5 * cos(time * (8.4 + tempo * 2.5) + phase);
  // Palms meet briefly. The backswing occupies most of the beat.
  const accent = 0.5 + 0.5 * sin(beat * 0.24 + phase);
  const gap = ease(0.5 - 0.5 * cos(beat + 0.24 * sin(beat) + 0.31 * (accent - 0.5)), 0.04, 0.93) * (0.81 + 0.19 * accent);
  const sway = person.lead * (0.029 + 0.027 * style) * fidget +
    singing * 0.059 * sin(time * 3.15 - section + 0.35 * sin(phase)) + 0.042 * roar * sin(time * 4.3 + phase);
  return { up, clap, pump, roar, slump, appeal, tense, gap, bounce, sway, fidget, glance, movement, turn };
}
