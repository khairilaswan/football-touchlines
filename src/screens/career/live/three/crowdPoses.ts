import { MathUtils } from "three";
import type { CrowdCue } from "./atmosphere";
import type { Matchday } from "../../../../matchday";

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
const sections = 8, people = 24;
export const perEnd = sections * people;

export function poseIndex(x: number, z: number, team: number, seed: number) {
  const section = Math.floor(fract(x * 0.017 + z * 0.013) * sections);
  return team * perEnd + section * people + Math.floor(seed * people);
}

export function temperament(index: number) {
  const team = Math.floor(index / perEnd);
  const section = Math.floor((index % perEnd) / people) * (2 * PI / sections);
  const seed = fract((index + 1) * 0.618033989);
  return {
    team, section,
    phase: seed * 2 * PI,
    delay: 0.12 + 0.29 * fract(seed * 11.3) + 0.12 * (1 + sin(section)),
    enthusiasm: fract(seed * 17.12),
    style: fract(seed * 49.53),
    tempo: fract(seed * 23.71),
    lead: fract(seed * 6.24) < 0.5 ? -1 : 1,
  };
}
type Person = ReturnType<typeof temperament>;

/** Continuous weights, sampled from match time. There is no previous frame
 * to reset on a replay seek, camera cut, change of speed or pause. */
export function reaction(person: Person, time: number, cues: readonly CrowdCue[], welcome: number, teams?: Matchday["teams"]) {
  const { team, section, phase, delay, enthusiasm: keen, style, tempo } = person;
  const chant = ease(sin(time * 0.31 - section + team * PI + 0.26 * sin(phase)), 0.61, 0.99);
  const mood = teams?.[team];
  const backing = mood ? 0.28 + 0.51 * mood.hope + 0.32 * mood.excitement : 1;
  const singing = chant * ease(keen, 0.24, 0.89) * Math.min(1, backing);
  const fidget = ease(sin(time * (0.39 + tempo * 0.23) + phase), 0.42, 0.99);
  let up = max(welcome * ease(keen, 0.27, 0.65), singing * ease(keen, 0.78, 0.96)),
    clap = max(welcome * (0.7 + 0.3 * keen), singing * (style < 0.6 ? 1 : 0.22)),
    pump = style >= 0.6 ? singing : 0,
    roar = 0, slump = 0, appeal = 0, tense = (mood?.anxiety ?? 0) * keen * 0.36;
  for (const cue of cues) {
    const t = cue.age - delay;
    if (t <= 0) continue;
    const theirSide = cue.team === team;
    const rise = ease(t, 0, 0.44 + 0.26 * tempo) * cue.release;
    if (cue.type === "goal") {
      // Keep individual timing and gestures. A few diehards will still stand
      // for a consolation, while most of the end stays in its seats.
      const joy = teams?.[cue.team]?.euphoria;
      const response = joy === undefined ? 1 : ease(keen + joy * 1.35, 0.93, 1.04);
      if (theirSide) {
        // Fists first, then a mix of chants and applause as the end settles.
        const party = style < 0.19 ? 0 : response * rise * (1 - ease(t, 3.5 + 5 * keen, 4.7 + 5 * keen));
        const sustain = response * rise * (1 - ease(t, 12 + 5 * keen, 13.5 + 5 * keen));
        up = max(up, sustain);
        roar = max(roar, party);
        clap = max(clap, sustain * (1 - party));
        pump = max(pump, sustain * (style > 0.57 ? 1 : 0));
      } else {
        const dismay = response * rise * (1 - ease(t, 2 + 4 * keen, 3.4 + 4 * keen));
        slump = max(slump, dismay);
        if (style > 0.83) up = max(up, dismay);
      }
    } else {
      const short = rise * (1 - ease(t, 0.8 + keen, 2.3 + keen));
      if (cue.type === "shot") {
        tense = max(tense, short);
        if (theirSide && keen > 0.76) up = max(up, short);
      } else if (cue.type === "yellow" || cue.type === "red") {
        if (!theirSide && keen > 0.29) appeal = max(appeal, short);
        if (theirSide && keen > 0.64) clap = max(clap, short);
      } else if (theirSide) {
        clap = max(clap, short);
        if (cue.type === "save" && keen > 0.53) pump = max(pump, short);
      } else if (cue.type === "save") {
        slump = max(slump, short * (0.5 + 0.5 * keen));
      }
    }
  }
  clap *= (1 - slump) * (1 - appeal) * (1 - roar);
  pump *= (1 - slump) * (1 - appeal);
  const beat = time * (12.4 + tempo * 4.1) + phase;
  const bounce = 0.5 - 0.5 * cos(time * (8.4 + tempo * 2.5) + phase);
  // Palms meet briefly. The backswing occupies most of the beat.
  const gap = ease(0.5 - 0.5 * cos(beat + 0.24 * sin(beat)), 0.055, 1);
  const sway = sin(time * (0.98 + 0.23 * tempo) + phase) * 0.017 +
    singing * 0.059 * sin(time * 3.15 - section + 0.35 * sin(phase)) + 0.042 * roar * sin(time * 4.3 + phase);
  return { up, clap, pump, roar, slump, appeal, tense, gap, bounce, sway, fidget };
}
