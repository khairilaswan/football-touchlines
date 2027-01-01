import type { TerraceFacts, MatchEvent } from "./types";
import type { GoalReaction } from "./goalReaction";

const unit = (n: number) => Math.min(1, Math.max(0, n));
const centred = (value?: number) => ((value || 50) - 50) / 50;

export function terrace(facts?: TerraceFacts) {
  // A bad score alone never starts an organised campaign.
  const board = (facts?.board_grievance ?? 0) / 100;
  const pressure = unit(-0.45 * centred(facts?.confidence) - (facts?.sentiment ?? 0) / 175 -
    (facts?.credit ?? 0) / 115 - 0.09 * centred(facts?.patience) + 0.33 * board);
  return {
    loyalty: centred(facts?.loyalty), passion: centred(facts?.passion), organised: !!facts?.organised,
    players: new Map(facts?.players.map(p => [p.id, p])),
    pressure, target: board >= 0.36 ? "board" : "manager",
  } as const;
}
export type Terrace = ReturnType<typeof terrace>;
export interface Departure {
  from: number;
  to: number;
  start: number;
  end: number;
  recall?: number;
}
export type ProtestKind = "chant" | "silence" | "backs" | "sarcasm" | "walkout";

/** Identical clocks for banners, poses and audio. An improvement on the
 * pitch can defuse discontent without erasing the club's longer history. */
export function protest(end: Terrace, second: number, lead: number, hope: number, sinceGoal: number) {
  if (end.pressure < 0.4 || lead > 0 || sinceGoal < 18) return;
  const strength = unit(end.pressure * (lead < 0 ? 1.08 - 0.48 * hope : 0.61) - 0.09 * end.loyalty);
  if (strength < 0.42) return;
  const cycle = 263;
  const phase = (second + (end.target === "board" ? 71 : 0)) % cycle;
  const start = second - phase;
  const action = (kind: ProtestKind, from: number, length: number) =>
    ({ kind, strength, target: end.target, start: start + from, age: phase - from, length });
  if (phase < 26) return action("chant", 0, 26);
  if (phase >= 62 && phase < 89) return action("silence", 62, 27);
  if (phase >= 107 && phase < 128 && strength > 0.6) return action("backs", 107, 21);
  if (phase >= 154 && phase < 162 && lead < 0) return action("sarcasm", 154, 8);
  if (phase >= 189 && phase < 229 && strength > 0.72 && lead < 0 && second >= 3600)
    return action("walkout", 189, 40);
}

type Response = "ovation" | "welcome" | "encourage" | "chant" | "boo" | "groan" | "sympathy" | "sub_boos";
export interface PlayerResponse {
  kind: Response;
  player: number;
  name?: string;
  start: number;
  duration: number;
  rhythm: number;
  source: "sub" | "injury" | "ambient";
}

export function playerReactions(ends: readonly Terrace[], now: number) {
  const active: (PlayerResponse | undefined)[] = [undefined, undefined];
  const goals = new Map<number, number>(), waste = new Map<number, number>();
  const injured = new Set<number>();
  function event(e: MatchEvent, at: number, lead: number, goal?: GoalReaction) {
    const k = e.kind, side = e.team, other = 1 - side;
    const us = ends[side], players = us.players;
    function respond(end: number, kind: Response, player: number, duration: number, wait = 0) {
      const start = at + wait;
      if (start > now || start + duration <= now) return;
      const current = active[end];
      if (current && (current.start > start || (current.kind === "sympathy" && kind !== "sympathy"))) return;
      active[end] = { kind, player, name: players.get(player)?.name, start, duration,
        source: k.type === "substitution" ? "sub" : k.type === "injury" ? "injury" : "ambient",
        rhythm: 0.32 + ((Math.imul(player, 2654435761) >>> 16) % 7) * 0.024 };
    }
    if (k.type === "injury") {
      injured.add(k.player);
      respond(side, "sympathy", k.player, 7);
      respond(other, "sympathy", k.player, 5);
      return;
    }
    if (k.type === "goal") {
      active[0] = active[1] = undefined;
      if (k.own_goal) return;
      const total = (goals.get(k.scorer) ?? 0) + 1;
      goals.set(k.scorer, total);
      if (lead >= 0 && (total > 1 || players.get(k.scorer)?.favourite))
        respond(side, "chant", k.scorer, 7, Math.max(6, goal?.peak ?? 0));
      return;
    }
    if (k.type !== "substitution" && k.type !== "shot" && k.type !== "save") return;
    const id = k.type === "substitution" ? k.on : k.type === "shot" ? k.player : k.keeper;
    const p = players.get(id);
    if (p?.resented || (p?.former && (ends[other].pressure > 0.28 || ends[other].passion > 0.25)))
      respond(other, "boo", id, 4);
    else if (p?.former && k.type === "substitution") respond(other, "welcome", id, 4);
    if (k.type === "substitution") {
      const off = players.get(k.off);
      const star = off?.favourite || (goals.get(k.off) ?? 0) > 0;
      const outgoing = injured.has(k.off) ? "sympathy" : star ? (lead < 0 && us.pressure > 0.48 ? "sub_boos" : "ovation")
        : off?.struggling && lead < 0 ? "groan" : undefined;
      const wait = outgoing === "sympathy" ? 5 : outgoing === "ovation" ? 7 : outgoing ? 4 : 0;
      if (outgoing) respond(side, outgoing, k.off, wait);
      if (p?.returning) respond(side, "welcome", id, 6, wait);
      else if (p?.academy_debut) respond(side, "encourage", id, 6, wait);
      else if (p?.favourite) respond(side, "chant", id, 8, wait);
    } else if (k.type === "shot" && !k.on_target) {
      const missed = (waste.get(id) ?? 0) + k.xg;
      waste.set(id, missed);
      if (p?.academy_debut) respond(side, "encourage", id, 4);
      else if (lead <= 0 && !goals.has(id) && (missed >= 0.85 || (p?.struggling && k.xg >= 0.2)))
        respond(side, "groan", id, 3);
    } else if (p?.returning || p?.academy_debut) respond(side, p.returning ? "welcome" : "encourage", id, 5);
    else if (p?.favourite && k.type === "save") respond(side, "chant", id, 6);
  }
  return { active, event };
}
