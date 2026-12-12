import type { Id, MatchEvent, Note } from "../../../types";
import type { OffsideMark } from "./commentary";

export type ReplayTriggerKind =
  | "goal"
  | "penalty"
  | "red"
  | "offside_chance"
  | "woodwork"
  | "big_save"
  | "flair"
  | "free_kick"
  | "corner"
  | "yellow"
  | "foul"
  | "injury"
  | "offside_all";

export type ReplaySpeed = 0.5 | 0.75 | 1;

export interface ReplayTriggerMeta {
  kind: ReplayTriggerKind;
  label: string;
  tip: string;
  group: "core" | "moments" | "discipline";
  priority: number;
}

export const REPLAY_TRIGGERS: readonly ReplayTriggerMeta[] = [
  // Core match-changing
  { kind: "goal", label: "Goals", tip: "Replay every goal and own goal with 9s of build-up", group: "core", priority: 100 },
  { kind: "penalty", label: "Penalties & appeals", tip: "Replay awarded penalties, waved-away appeals, and dives", group: "core", priority: 95 },
  { kind: "red", label: "Red cards", tip: "Replay straight red cards and second-yellow sendings-off", group: "core", priority: 90 },
  { kind: "offside_chance", label: "Big offside chances", tip: "Replay through-on-goal offside calls with the offside line", group: "core", priority: 85 },
  // Big moments & set pieces
  { kind: "woodwork", label: "Woodwork", tip: "Replay shots striking the post or crossbar", group: "moments", priority: 75 },
  { kind: "big_save", label: "Big saves & clearances", tip: "Replay double saves and heroic goal-line clearances", group: "moments", priority: 74 },
  { kind: "flair", label: "Skill & flair", tip: "Replay bicycle kicks, scorpion kicks, nutmegs, Panenkas, and Olympic goals", group: "moments", priority: 70 },
  { kind: "free_kick", label: "Free kicks", tip: "Replay free kicks and their delivery or strike", group: "moments", priority: 55 },
  { kind: "corner", label: "Corners", tip: "Replay corner kicks and the ensuing box action", group: "moments", priority: 50 },
  // Discipline, physical & offsides
  { kind: "injury", label: "Injuries", tip: "Replay the challenge or moment a player goes down injured", group: "discipline", priority: 80 },
  { kind: "yellow", label: "Yellow cards", tip: "Replay bookable offences and yellow cards", group: "discipline", priority: 65 },
  { kind: "foul", label: "Fouls & tactical fouls", tip: "Replay regular fouls, shirt pulls, and counter-stopping fouls", group: "discipline", priority: 45 },
  { kind: "offside_all", label: "All offsides", tip: "Replay every offside flag with the offside line drawn", group: "discipline", priority: 40 },
] as const;

export const REPLAY_GROUPS: readonly { key: ReplayTriggerMeta["group"]; title: string }[] = [
  { key: "core", title: "Match-changing" },
  { key: "moments", title: "Chances & set pieces" },
  { key: "discipline", title: "Discipline & physical" },
];

export const REPLAY_SPEEDS: readonly { value: ReplaySpeed; label: string }[] = [
  { value: 0.5, label: "0.5×" },
  { value: 0.75, label: "0.75×" },
  { value: 1, label: "1×" },
];

export const DEFAULT_REPLAY_TRIGGERS: ReplayTriggerKind[] = [
  "goal",
  "penalty",
  "red",
  "offside_chance",
];

export const REPLAY_PRESETS: Record<string, { label: string; triggers: ReplayTriggerKind[] }> = {
  off: { label: "Off", triggers: [] },
  goals: { label: "Goals only", triggers: ["goal"] },
  key: { label: "Key", triggers: ["goal", "penalty", "red", "offside_chance"] },
  broadcast: {
    label: "Broadcast",
    triggers: ["goal", "penalty", "red", "offside_chance", "woodwork", "big_save", "flair", "injury"],
  },
  all: { label: "Everything", triggers: REPLAY_TRIGGERS.map((t) => t.kind) },
};

const VALID_KINDS = new Set<string>(REPLAY_TRIGGERS.map((t) => t.kind));

export function normalizeReplayTriggers(
  raw: unknown,
  legacyAutoReplay?: boolean,
): ReplayTriggerKind[] {
  if (Array.isArray(raw)) {
    const out: ReplayTriggerKind[] = [];
    for (const item of raw) {
      if (typeof item === "string" && VALID_KINDS.has(item) && !out.includes(item as ReplayTriggerKind)) {
        out.push(item as ReplayTriggerKind);
      }
    }
    return out;
  }
  if (legacyAutoReplay === false) return [];
  return [...DEFAULT_REPLAY_TRIGGERS];
}

export function normalizeReplaySpeed(raw: unknown): ReplaySpeed {
  if (raw === 0.5 || raw === 0.75 || raw === 1) return raw;
  return 1;
}

export interface ReplayCandidate {
  trigger: ReplayTriggerKind;
  priority: number;
  at: number;
  from: number;
  to: number;
  label: string;
  offside?: OffsideMark;
}

export function collectReplayCandidates(opts: {
  freshEvents: MatchEvent[];
  freshNotes: Note[];
  enabled: readonly ReplayTriggerKind[];
  fps: number;
  name: (id: Id) => string;
  teamName: (team: number) => string;
}): ReplayCandidate[] {
  const { freshEvents, freshNotes, enabled, fps, name, teamName } = opts;
  if (enabled.length === 0) return [];
  const on = new Set<ReplayTriggerKind>(enabled);
  const out: ReplayCandidate[] = [];

  for (const e of freshEvents) {
    const k = e.kind;
    if (k.type === "goal" && on.has("goal")) {
      out.push({
        trigger: "goal",
        priority: 100,
        at: e.frame + fps * 2.5,
        from: Math.max(0, e.frame - fps * 9),
        to: e.frame + fps * 1.5,
        label: k.own_goal ? `Replay: ${name(k.scorer)} own goal` : `Replay: ${name(k.scorer)} scores`,
      });
    } else if (k.type === "red" && on.has("red")) {
      out.push({
        trigger: "red",
        priority: 90,
        at: e.frame + fps * 2.5,
        from: Math.max(0, e.frame - fps * 7),
        to: e.frame + fps * 1,
        label: `Replay: ${name(k.player)} is sent off`,
      });
    } else if (k.type === "injury" && on.has("injury")) {
      out.push({
        trigger: "injury",
        priority: 80,
        at: e.frame + fps * 2.0,
        from: Math.max(0, e.frame - fps * 6),
        to: e.frame + fps * 1.5,
        label: `Replay: ${name(k.player)} injury`,
      });
    } else if (k.type === "yellow" && on.has("yellow")) {
      out.push({
        trigger: "yellow",
        priority: 65,
        at: e.frame + fps * 2.0,
        from: Math.max(0, e.frame - fps * 6),
        to: e.frame + fps * 1,
        label: `Replay: ${name(k.player)} booked`,
      });
    }
  }

  for (const n of freshNotes) {
    const k = n.kind;
    if (k.type === "penalty" && on.has("penalty")) {
      out.push({
        trigger: "penalty",
        priority: 95,
        at: n.frame + fps * 2.2,
        from: Math.max(0, n.frame - fps * 7),
        to: n.frame + fps * 1,
        label: `Replay: Penalty awarded to ${teamName(n.team)}`,
      });
    } else if (k.type === "penalty_waved" && on.has("penalty")) {
      out.push({
        trigger: "penalty",
        priority: 88,
        at: n.frame + fps * 2.0,
        from: Math.max(0, n.frame - fps * 6),
        to: n.frame + fps * 1,
        label: `Replay: ${teamName(n.team)} penalty appeal waved away`,
      });
    } else if (k.type === "simulation" && on.has("penalty")) {
      out.push({
        trigger: "penalty",
        priority: 92,
        at: n.frame + fps * 2.2,
        from: Math.max(0, n.frame - fps * 6.5),
        to: n.frame + fps * 1,
        label: k.booked ? `Replay: ${name(k.player)} booked for diving` : `Replay: Controversial penalty (${name(k.player)})`,
      });
    } else if (k.type === "offside" && k.line && k.pass_frame) {
      if ((k.chance && on.has("offside_chance")) || on.has("offside_all")) {
        const isChance = !!k.chance;
        out.push({
          trigger: isChance ? "offside_chance" : "offside_all",
          priority: isChance ? 85 : 40,
          at: n.frame + fps * 2,
          from: Math.max(0, k.pass_frame - fps * 4),
          to: n.frame + fps * 1,
          label: `Replay: ${name(k.player)} offside`,
          offside: { player: k.player, line: k.line, pass: k.pass_frame },
        });
      }
    } else if (k.type === "woodwork" && on.has("woodwork")) {
      out.push({
        trigger: "woodwork",
        priority: 75,
        at: n.frame + fps * 2.2,
        from: Math.max(0, n.frame - fps * 6),
        to: n.frame + fps * 1.5,
        label: `Replay: ${name(k.player)} hits the ${k.bar ? "crossbar" : "post"}`,
      });
    } else if (k.type === "double_save" && on.has("big_save")) {
      out.push({
        trigger: "big_save",
        priority: 74,
        at: n.frame + fps * 2.2,
        from: Math.max(0, n.frame - fps * 6),
        to: n.frame + fps * 1.5,
        label: `Replay: ${name(k.keeper)} double save`,
      });
    } else if (k.type === "goal_line_clearance" && on.has("big_save")) {
      out.push({
        trigger: "big_save",
        priority: 74,
        at: n.frame + fps * 2.2,
        from: Math.max(0, n.frame - fps * 6),
        to: n.frame + fps * 1.5,
        label: `Replay: ${name(k.defender)} goal-line clearance`,
      });
    } else if (
      on.has("flair") &&
      (k.type === "bicycle_kick" ||
        k.type === "scorpion_kick" ||
        k.type === "nutmeg" ||
        k.type === "panenka" ||
        k.type === "olympic_goal")
    ) {
      const label =
        k.type === "bicycle_kick"
          ? `Replay: ${name(k.shooter)} bicycle kick`
          : k.type === "scorpion_kick"
            ? `Replay: ${name(k.shooter)} scorpion kick`
            : k.type === "nutmeg"
              ? `Replay: ${name(k.attacker)} nutmegs ${name(k.defender)}`
              : k.type === "panenka"
                ? `Replay: ${name(k.taker)} Panenka`
                : `Replay: ${name(k.taker)} Olympic goal`;
      out.push({
        trigger: "flair",
        priority: 70,
        at: n.frame + fps * 2.2,
        from: Math.max(0, n.frame - fps * 5.5),
        to: n.frame + fps * 1.5,
        label,
      });
    } else if (k.type === "free_kick" && on.has("free_kick")) {
      out.push({
        trigger: "free_kick",
        priority: 55,
        at: n.frame + fps * 5.2,
        from: Math.max(0, n.frame - fps * 1.5),
        to: n.frame + fps * 4.5,
        label: `Replay: ${name(k.taker)} free kick`,
      });
    } else if (k.type === "corner" && on.has("corner")) {
      out.push({
        trigger: "corner",
        priority: 50,
        at: n.frame + fps * 5.2,
        from: Math.max(0, n.frame - fps * 1.5),
        to: n.frame + fps * 4.5,
        label: `Replay: ${name(k.taker)} corner`,
      });
    } else if (
      on.has("foul") &&
      (k.type === "foul" || k.type === "tactical_foul" || k.type === "shirt_pull")
    ) {
      const label =
        k.type === "tactical_foul"
          ? `Replay: ${name(k.offender)} tactical foul`
          : k.type === "shirt_pull"
            ? `Replay: ${name(k.offender)} shirt pull on ${name(k.victim)}`
            : `Replay: ${name(k.offender)} foul on ${name(k.victim)}`;
      out.push({
        trigger: "foul",
        priority: k.type === "tactical_foul" ? 48 : 45,
        at: n.frame + fps * 1.8,
        from: Math.max(0, n.frame - fps * 5.5),
        to: n.frame + fps * 1,
        label,
      });
    }
  }

  return out;
}

/**
 * Merges newly detected replay candidates against an existing queued replay,
 * keeping the highest-priority incident so a foul -> penalty or flair -> goal
 * plays a single clean replay rather than overlapping back-to-back clips.
 */
export function pickBestReplay(
  current: ReplayCandidate | null,
  candidates: readonly ReplayCandidate[],
  lastPlayedAtFrame: number,
  cooldownFrames: number,
): ReplayCandidate | null {
  let best = current;
  for (const c of candidates) {
    if (c.at - lastPlayedAtFrame < cooldownFrames && c.priority < 90) {
      // Suppress lower-priority back-to-back replays inside cooldown,
      // while always letting goals, penalties, and red cards through.
      continue;
    }
    if (!best) {
      best = c;
    } else if (c.priority > best.priority) {
      best = c;
    } else if (c.priority === best.priority && c.at > best.at) {
      best = c;
    }
  }
  return best;
}
