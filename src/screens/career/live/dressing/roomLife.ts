import type { TeamEmotion } from "../../../../matchday";
import type { Id, LivePlayer, TalkPhase } from "../../../../types";
import type { Seat } from "./seats";

export type Mood = "prepare" | "interval" | "relaxed" | "wild" | "flat" | "hurt" | "crushed";
export type Activity =
  | "boots" | "pads" | "phones" | "gloves" | "stretch" | "chat" | "nerves" | "lead"
  | "drink" | "wipe" | "recover" | "shirt" | "ice" | "massage"
  | "pump" | "roar" | "applaud" | "comfort" | "congratulate" | "bow" | "disbelief" | "angry" | "rest";

export interface Occasion {
  phase: TalkPhase;
  lead: number;
  derby?: boolean;
  round?: string;
  leg?: number;
  emotion?: Pick<TeamEmotion, "lead" | "result" | "importance" | "euphoria" | "goal">;
}

export function atmosphere({ phase, emotion, lead, derby, round, leg }: Occasion): Mood {
  if (phase === "pre_match") return "prepare";
  if (phase !== "full_time") return "interval";
  const result = emotion?.result ?? Math.sign(lead);
  if (result < 0) return (emotion?.lead ?? lead) <= -3 ? "crushed" : "hurt";
  if (!result) return "flat";
  const goal = emotion?.goal;
  const winner = goal?.kind === "go_ahead" && goal.second >= 85 * 60;
  const final = /\bfinal\b/i.test(round ?? "") && !/semi|quarter|round of|last 16/i.test(round ?? "");
  const big = emotion && (emotion.importance >= 0.86 || (emotion.importance >= 0.68 && emotion.euphoria > 0.84));
  return leg !== 1 && (derby || winner || final || big) ? "wild" : "relaxed";
}

export interface Entry extends Seat {
  starter: boolean;
  keeper: boolean;
  captain: boolean;
  age?: number;
  player?: Pick<LivePlayer, "minutes" | "fitness" | "energy" | "goals" | "assists" | "red" | "rating" | "injured">;
}

export interface Part {
  activity: Activity;
  standing: boolean;
  partner?: Id;
  turn: number;
  seed: number;
  strain: number;
  leading: boolean;
}

const unit = (v: number) => Math.min(1, Math.max(0, v));
const smooth = (t: number) => unit(t) ** 2 * (3 - 2 * unit(t));
function noise(id: number, fixture: number) {
  const a = Math.sin(id * 42.781 + fixture * 0.331) * 43758.545;
  return a - Math.floor(a);
}

/** Decide once at the door. Changes of camera, morale and speaker never reassign props or partners. */
export function cast(entries: Entry[], mood: Mood, fixture: number) {
  const parts = new Map<Id, Part>();
  const available = new Set(entries);
  const front = (e: Entry) => e.yaw === 0;
  function give(e: Entry, activity: Activity, standing = false, partner?: Entry) {
    const p = e.player;
    const strain = mood === "prepare" || !p?.minutes ? 0 :
      unit(p.minutes / 118 + 0.95 * (1 - p.fitness) + 0.35 * (1 - p.energy));
    available.delete(e);
    parts.set(e.id, {
      activity, standing, partner: partner?.id, seed: noise(e.id, fixture), strain,
      turn: partner ? Math.sign((partner.x - e.x) * Math.cos(e.yaw) - (partner.z - e.z) * Math.sin(e.yaw)) : 0,
      leading: e.captain || !!p?.goals,
    });
  }
  const ordered = [...entries].sort((a, b) => Number(front(b)) - Number(front(a)) || noise(a.id, fixture) - noise(b.id, fixture));
  const first = (test: (e: Entry) => boolean) => ordered.find((e) => available.has(e) && test(e));
  const captain = entries.find((e) => e.captain);
  const before = mood === "prepare", interval = mood === "interval";
  if (!before) {
    // One physio. An actual injury always comes first, including a player already taken off.
    const priority = (e: Entry) => (e.player?.injured ? 10 : 0) + (1 - (e.player?.fitness ?? 1)) +
      (1 - (e.player?.energy ?? 1)) * 0.25 + (front(e) ? 0.08 : 0);
    const patient = ordered.filter((e) => e.player?.injured || (interval && (e.player?.minutes ?? e.starter) && !e.captain && !e.player?.red))
      .sort((a, b) => priority(b) - priority(a))[0];
    if (patient) give(patient, patient.player?.injured ? "ice" : "massage");
    for (const e of available) {
      if (e.player?.injured) give(e, "recover");
      else if (e.player?.red) give(e, "disbelief");
    }
  }
  if (before || interval) {
    if (captain && available.has(captain)) give(captain, "lead", true);
    if (before) {
      const keeper = first((e) => e.keeper);
      if (keeper) give(keeper, "gloves", true);
      const young = first((e) => (e.age ?? 99) < 21);
      if (young) give(young, "nerves");
    } else {
      const drinker = first((e) => !!e.player?.minutes) ?? first((e) => e.starter);
      if (drinker) give(drinker, "drink");
    }
  }
  // Pick a real adjacent pair on the same bench. Never reach through a corner or across an empty locker.
  const loss = mood === "hurt" || mood === "crushed";
  const won = mood === "wild" || mood === "relaxed";
  const priority = (e: Entry) => front(e) ? 5 : 0;
  const score = (e: Entry) => priority(e) + (won ? (e.player?.goals ?? 0) * 3 + (e.player?.assists ?? 0) :
    loss ? 7 - (e.player?.rating || 7) : 0);
  for (const e of [...available].sort((a, b) => score(b) - score(a))) {
    const other = first((f) => e !== f && e.yaw === f.yaw && Math.hypot(e.x - f.x, e.z - f.z) < 1.26 &&
      (!interval || (e.starter && f.starter)) && (e.place !== f.place || (!won && !loss)));
    if (!other) continue;
    const up = mood === "wild";
    give(other, loss ? "comfort" : won ? "congratulate" : "chat", up, e);
    give(e, loss ? "bow" : up ? "pump" : "chat", up, other);
    break;
  }
  const actions: Record<Mood, Activity[]> = {
    prepare: ["boots", "phones", "stretch", "pads", "boots", "stretch", "rest"],
    interval: ["wipe", "shirt", "recover", "drink", "pads", "stretch", "recover"],
    wild: ["roar", "applaud", "pump", "roar", "applaud", "wipe", "pump"],
    relaxed: ["rest", "applaud", "wipe", "drink", "rest", "stretch"],
    flat: ["recover", "rest", "drink", "wipe", "rest"],
    hurt: ["angry", "disbelief", "recover", "bow", "wipe", "rest"],
    crushed: ["disbelief", "bow", "angry", "bow", "disbelief", "recover"],
  };
  let i = 0, subs = 0;
  for (const e of ordered) {
    if (!available.has(e)) continue;
    let action: Activity;
    if (interval && !e.starter && !e.player?.minutes) action = subs++ % 2 ? "pads" : "stretch";
    else if (interval && !e.captain && e.player && e.player.rating < 5.6 && e.player.minutes > 0) action = "disbelief";
    else if (mood === "wild" && (e.captain || e.player?.goals)) action = "roar";
    else if (loss && e.player?.minutes && e.player.rating < 5.4) action = "disbelief";
    else action = actions[mood][i++ % actions[mood].length];
    give(e, action, action === "stretch" || action === "roar" || action === "angry" ||
      (mood === "wild" && action === "pump") || (action === "wipe" && front(e)));
  }
  return parts;
}

/** A short line still has time to land. Replies and speech playback can extend the hush. */
export class Attention {
  private since = -100;
  private until = -100;
  private active = false;

  update(time: number, speaking: boolean) {
    if (speaking && !this.active && time > this.until) this.since = time;
    if (speaking) this.until = Math.max(time + 1.25, this.since + 2.6);
    this.active = speaking;
  }

  at(time: number, seed: number) {
    return smooth((time - this.since - 0.55 * seed) / 0.67) *
      (1 - smooth((time - this.until - seed) / 1.25));
  }
}

/** One side at a time, with a break between sets. Change sides only at rest. */
export function stretchSet(seed: number, time: number) {
  const hold = 1.18 + 0.86 * seed;
  const span = 1.78 + hold;
  const period = 2 * span + 1.6 + 1.45 * seed;
  const clock = time + 0.3 + 4.95 * seed;
  const cycle = Math.floor(clock / period);
  const phase = clock - cycle * period;
  const second = phase >= span;
  const t = second ? phase - span : phase;
  const hinge = (cycle + Math.floor(seed * 7)) % 2 === 1;
  const side = second !== (seed < 0.5) ? 1 : -1;
  // Brace, reach, then put weight over the planted leg. Reverse to release.
  const window = (start: number, rise: number, end: number, fall: number) =>
    smooth((t - start) / rise) * (1 - smooth((t - hold - end) / fall));
  return { side, hinge, brace: window(0, 0.38, 1.04, 0.44),
    reach: window(0.09, 0.56, 0.9, 0.51), bend: window(0.36, 0.51, 0.78, 0.39) };
}

/** The quiet part of a cycle varies with the player. A first burst of celebration gives way to shorter cheers. */
export function movement(part: Part, time: number, focus: number) {
  const { activity: a, seed, partner } = part;
  const shared = partner !== undefined;
  const active = a === "massage" || a === "ice" ? 1 : 1 - focus;
  if (a === "stretch") return active * stretchSet(seed, time).brace;
  const burst = a === "roar" || a === "pump" || a === "applaud";
  const cycle = shared ? 8.8 : (burst ? 6 : 9) + seed * 5;
  const t = (time + (shared ? 1.3 : a === "drink" ? 1.35 + seed : 0.4 + 2.8 * seed)) % cycle;
  const duration = a === "drink" ? 4.1 : burst ? 4.8 : 6.2;
  const envelope = smooth(t / 1.05) * (1 - smooth((t - duration + 1.2) / 1.2));
  return active * envelope * (burst ? 0.5 + 0.5 * Math.exp(-time / 22) : 1);
}
