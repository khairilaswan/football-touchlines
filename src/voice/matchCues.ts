import { isStrike, movesBetween } from "../screens/career/live/tracking";
import { periodIndexAt } from "../talk/filmHelpers";
import type { MatchEvent, MatchMove, MatchTrack, Note, PeriodMark } from "../types";
import type { CrowdMoment, PitchSfx } from "./matchTakes";
import type { Impact, WhistleCall } from "./pitchSounds";
import type { End } from "./supporters";

export interface MatchAudio {
  sfx(kind: PitchSfx, impact?: Impact): void;
  whistle(call: WhistleCall): void;
  moment(id: CrowdMoment, fast: boolean, team?: End, strength?: number): void;
}
interface Interval {
  track?: MatchTrack;
  events: MatchEvent[];
  notes: Note[];
  from: number;
  frame: number;
  lastFrame?: number;
  fps: number;
  fast: boolean;
  periods?: PeriodMark[];
  pitchLength?: number;
  stride?: number;
}

function contact(c: MatchAudio, m: MatchMove, data: Interval) {
  const { track, pitchLength = 105, stride = 47, periods } = data;
  // Contact coordinates are cm, legacy frames are dm. Match the end
  // change used by the broadcast camera. Centre unlocated impacts.
  const x = m.contact ? m.contact[0] / 100 : (track?.frames[m.frame * stride] ?? NaN) / 10;
  const sign = periodIndexAt(periods, m.frame) % 2 ? -1 : 1;
  const pan = Number.isFinite(x) ? sign * Math.max(-0.64, Math.min(0.64, (x / pitchLength - 0.5) * 1.28)) : 0;
  const speed = m.speed ?? (m.kind === "shot" ? 26 : 15);
  const power = Math.min(1, speed / 30);
  if (isStrike(m)) {
    c.sfx("kick", { pan, gain: 0.36 + power * 0.86, pitch: 1.09 - power * 0.17 });
  } else if (m.kind === "woodwork") {
    c.sfx("post", { pan, gain: 0.66 + power * 0.55, surface: m.surface === "bar" ? "bar" : "post" });
  } else if (m.kind === "net") {
    c.sfx("net", { pan, gain: 0.7 + power * 0.58 });
  } else if (m.kind === "keeper_touch") {
    const firm = m.save === "parry" || m.save === "punch" || m.save === "tip";
    c.sfx("glove", { pan, gain: firm ? 1.15 : 0.75, pitch: firm ? 1.12 : 0.93 });
  } else if (m.kind === "header") {
    c.sfx("header", { pan });
  } else if (m.kind === "bounce" && speed >= 6) {
    c.sfx("bounce", { pan, gain: 0.25 + power * 0.68 });
  } else if (m.kind === "tackle") {
    c.sfx("tackle", { pan });
  } else if (m.kind === "control" && m.slot % 11 !== 0 && m.frame > 0) {
    const states = track?.ball_state;
    const team = m.slot < 11 ? 0 : 1;
    if (states && (states[m.frame - 1] & 6) === (1 - team) * 4 && states[m.frame] >> 3 === m.slot + 1) {
      c.moment(team ? "steal_away" : "steal_home", false, team);
    }
  }
}

/** Live and replay contacts share the same open-left interval. */
export function playMatchInterval(c: MatchAudio, data: Interval) {
  const { track, events, notes, from, frame, fps, lastFrame, fast } = data;
  if (from < 0 || frame <= from || frame - from > fps * 6) return;
  if (!fast) {
    for (const move of movesBetween(track?.moves, from, frame, fps)) contact(c, move, data);
  }
  // Goals are logged before the mesh is hit. Use the real contact where
  // available, with a fallback for recordings that only have events.
  const hasContact = (at: number, kind: MatchMove["kind"], after = 0) =>
    movesBetween(track?.moves, at - 1, at + after, fps).some((m) => m.kind === kind);

  for (const e of events) {
    const k = e.kind;
    const at =
      k.type === "half_time" || (k.type === "full_time" && lastFrame !== undefined && e.frame === lastFrame + 1)
        ? e.frame - 1
        : e.frame;
    const opening = k.type === "kickoff" && at === 0 && from === 0;
    if ((!opening && at <= from) || at > frame) continue;
    const team = e.team === 1 ? 1 : 0;
    switch (k.type) {
      case "goal":
        if (fast || !hasContact(at, "net", fps)) c.sfx("net");
        c.moment(team ? "goal_away" : "goal_home", fast, team);
        break;
      case "shot": {
        if (fast) break;
        if (!track?.moves?.length) c.sfx("kick");
        // A strike and its outcome can arrive together at higher speeds.
        if (
          events.some(
            (v) => v.frame >= at && v.frame <= Math.min(frame, at + fps * 2) && (v.kind.type === "goal" || v.kind.type === "save"),
          )
        )
          break;
        if (
          !k.on_target &&
          notes.some((n) => n.kind.type === "woodwork" && n.team === team && n.frame >= at && n.frame <= at + fps * 2)
        )
          break;
        if (!k.on_target && k.xg >= 0.18) c.moment("miss", false, team, 0.72 + Math.min(k.xg, 0.55));
        else if (k.on_target || k.xg >= 0.12) c.moment(team ? "chance_away" : "chance_home", false, team, 0.64 + Math.min(k.xg, 0.55));
        break;
      }
      case "save":
        if (!fast && !hasContact(at, "keeper_touch")) c.sfx("glove");
        if (!notes.some((n) => n.frame === at && n.kind.type === "double_save")) c.moment("save", fast, team);
        break;
      case "yellow":
        if (!fast) c.whistle("booking");
        c.moment("card", fast, team);
        break;
      case "red":
      case "substitution":
      case "injury":
        c.moment(k.type === "substitution" ? "sub" : k.type, fast, team);
        break;
      case "kickoff":
      case "half_time":
      case "full_time":
        c.moment(k.type, fast);
        break;
    }
  }
  for (const n of notes) {
    if (n.frame <= from || n.frame > frame) continue;
    const k = n.kind;
    const team = n.team === 1 ? 1 : 0;
    if (k.type === "penalty") {
      c.moment(team ? "penalty_away" : "penalty_home", fast, team);
      continue;
    }
    if (fast) continue;
    const decision = team ? "decision_against_away" : "decision_against_home";
    switch (k.type) {
      case "woodwork":
        if (!hasContact(n.frame, "woodwork")) c.sfx("post", { surface: k.bar ? "bar" : "post" });
        c.moment("woodwork", false, team);
        break;
      case "penalty_waved":
        c.moment(decision, false, team, 1.2);
        break;
      case "foul":
      case "tactical_foul":
        // The engine includes a regular foul alongside its tactical note.
        if (k.type === "foul" && notes.some((v) => v.frame === n.frame && v.kind.type === "tactical_foul")) break;
        if (
          !events.some((e) => e.frame === n.frame && (e.kind.type === "yellow" || e.kind.type === "red")) &&
          !notes.some((v) => v.frame === n.frame && v.kind.type === "penalty")
        ) {
          c.whistle("foul");
          c.moment(decision, false, team, k.type === "foul" ? 0.68 : 1);
        }
        break;
      case "simulation":
        if (k.booked) c.whistle("booking");
        break;
      case "offside":
        c.whistle("offside");
        if (k.chance) c.moment(decision, false, team);
        break;
      case "kick_off":
        c.whistle("restart");
        break;
      case "throw_in":
        if (k.long) c.moment(team ? "set_piece_away" : "set_piece_home", false, team, 0.75);
        break;
      case "keeper_up":
      case "corner":
      case "free_kick":
        c.moment(team ? "set_piece_away" : "set_piece_home", false, team, k.type === "keeper_up" ? 1.2 : 1);
        break;
      case "double_save":
      case "goal_line_clearance":
        c.moment("rescue", false, team);
        break;
      case "nutmeg":
      case "backheel":
        c.moment(team ? "steal_away" : "steal_home", false, team, k.type === "nutmeg" ? 1.15 : 0.65);
        break;
      case "bicycle_kick":
      case "scorpion_kick":
      case "diving_header":
        c.moment(team ? "chance_away" : "chance_home", false, team, 1.15);
        break;
      case "panenka":
        if (!k.scored) c.moment("miss", false, team);
        break;
    }
  }
}
