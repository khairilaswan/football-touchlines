import { isStrike, movesBetween } from "../screens/career/live/tracking";
import { periodIndexAt } from "../talk/filmHelpers";
import type { MatchEvent, MatchMove, MatchTrack, Note, PeriodMark } from "../types";
import type { CrowdMoment, PitchSfx } from "./matchTakes";
import type { Impact, WhistleCall } from "./pitchSounds";
import { locate, touchline, type Listener } from "./stadiumAcoustics";
import type { End } from "./supporters";

export interface MatchAudio {
  sfx(kind: PitchSfx, impact?: Impact): void;
  whistle(call: WhistleCall, impact?: Impact): void;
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
  pitchWidth?: number;
  stride?: number;
  listener?: Listener;
}

/** Use the selected camera, with a touchline fallback for the tactical view.
 * Both axes reverse after each period, just as in the match renderer. */
export function pitchLocation(data: Interval, frame: number, point?: MatchMove["contact"]): Impact {
  const { track, pitchLength = 105, pitchWidth = 68, stride = 47, periods } = data;
  const i = frame * stride;
  const coord = (k: number) => (point ? point[k] / 100 : (track?.frames[i + k] ?? NaN) / 10);
  const x = coord(0),
    y = coord(1),
    z = coord(2);
  if (![x, y, z].every(Number.isFinite) || pitchLength <= 0 || pitchWidth <= 0) return {};
  const flip = periodIndexAt(periods, frame) % 2 === 1;
  return locate(data.listener ?? touchline(pitchLength, pitchWidth), flip ? pitchLength - x : x, z, flip ? pitchWidth - y : y);
}

function contact(c: MatchAudio, m: MatchMove, data: Interval) {
  const location = pitchLocation(data, m.frame, m.contact);
  const speed = m.speed ?? (m.kind === "shot" || m.kind === "clear" ? 26 : 15);
  const power = Math.max(0, Math.min(1, speed / 30));
  if (isStrike(m)) {
    const strike = speed < 7 ? "touch" : speed >= 21 || (m.surface === "instep" && speed >= 17) ? "drive" : "pass";
    c.sfx("kick", { ...location, strike, gain: 0.32 + power * 0.88, pitch: 1.025 - power * 0.06 });
  } else if (m.kind === "woodwork") {
    c.sfx("post", { ...location, gain: 0.66 + power * 0.55, surface: m.surface === "bar" ? "bar" : "post" });
  } else if (m.kind === "net") {
    c.sfx("net", { ...location, gain: 0.7 + power * 0.58 });
  } else if (m.kind === "keeper_touch") {
    const firm = m.save === "parry" || m.save === "punch" || m.save === "tip";
    c.sfx("glove", { ...location, gain: firm ? 1.15 : 0.75, pitch: firm ? 1.12 : 0.93 });
  } else if (m.kind === "header") {
    c.sfx("header", location);
  } else if (m.kind === "bounce" && speed >= 6) {
    c.sfx("bounce", { ...location, gain: 0.25 + power * 0.68 });
  } else if (m.kind === "tackle") {
    c.sfx("tackle", location);
  } else if (m.kind === "control" || m.kind === "carry" || m.kind === "touch") {
    // Older recordings include possession changes without physical touches.
    if (m.speed && m.contact && m.surface !== "glove" && m.surface !== "head" && m.surface !== "chest") {
      c.sfx("kick", { ...location, strike: "touch", gain: 0.12 + Math.min(0.26, m.speed * 0.024) });
    }
    if (m.kind !== "control" || m.slot % 11 === 0 || m.frame <= 0) return;
    const states = data.track?.ball_state;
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
      k.type === "half_time" || (k.type === "full_time" && lastFrame !== undefined && e.frame === lastFrame + 1) ? e.frame - 1 : e.frame;
    const opening = k.type === "kickoff" && at === 0 && from === 0;
    if ((!opening && at <= from) || at > frame) continue;
    const team = e.team === 1 ? 1 : 0;
    switch (k.type) {
      case "goal":
        if (fast || !hasContact(at, "net", fps)) c.sfx("net", pitchLocation(data, at));
        c.moment(team ? "goal_away" : "goal_home", fast, team);
        break;
      case "shot": {
        if (fast) break;
        if (!track?.moves?.length) c.sfx("kick", { ...pitchLocation(data, at), strike: "drive" });
        // A strike and its outcome can arrive together at higher speeds.
        if (
          events.some(
            (v) => v.frame >= at && v.frame <= Math.min(frame, at + fps * 2) && (v.kind.type === "goal" || v.kind.type === "save"),
          )
        )
          break;
        if (!k.on_target && notes.some((n) => n.kind.type === "woodwork" && n.team === team && n.frame >= at && n.frame <= at + fps * 2))
          break;
        if (!k.on_target && k.xg >= 0.18) c.moment("miss", false, team, 0.72 + Math.min(k.xg, 0.55));
        else if (k.on_target || k.xg >= 0.12) c.moment(team ? "chance_away" : "chance_home", false, team, 0.64 + Math.min(k.xg, 0.55));
        break;
      }
      case "save":
        if (!fast && !hasContact(at, "keeper_touch")) c.sfx("glove", pitchLocation(data, at));
        if (!notes.some((n) => n.frame === at && n.kind.type === "double_save")) c.moment("save", fast, team);
        break;
      case "yellow":
        if (!fast) c.whistle("booking", pitchLocation(data, at));
        c.moment("card", fast, team);
        break;
      case "red":
        c.whistle("booking", pitchLocation(data, at));
        c.moment("red", fast, team);
        break;
      case "substitution":
      case "injury":
        c.moment(k.type === "substitution" ? "sub" : k.type, fast, team);
        break;
      case "kickoff":
      case "half_time":
      case "full_time":
        if (k.type !== "kickoff") c.whistle(k.type, pitchLocation(data, at));
        c.moment(k.type, fast);
        break;
    }
  }
  for (const n of notes) {
    if (n.frame <= from || n.frame > frame) continue;
    const k = n.kind;
    const team = n.team === 1 ? 1 : 0;
    if (k.type === "penalty") {
      c.whistle("penalty", pitchLocation(data, n.frame));
      c.moment(team ? "penalty_away" : "penalty_home", fast, team);
      continue;
    }
    if (fast) continue;
    const decision = team ? "decision_against_away" : "decision_against_home";
    switch (k.type) {
      case "woodwork":
        if (!hasContact(n.frame, "woodwork")) c.sfx("post", { ...pitchLocation(data, n.frame), surface: k.bar ? "bar" : "post" });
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
          c.whistle("foul", pitchLocation(data, n.frame));
          c.moment(decision, false, team, k.type === "foul" ? 0.68 : 1);
        }
        break;
      case "simulation":
        if (k.booked) c.whistle("booking", pitchLocation(data, n.frame));
        break;
      case "offside":
        c.whistle("offside", pitchLocation(data, n.frame));
        if (k.chance) c.moment(decision, false, team);
        break;
      case "kick_off":
        c.whistle("restart", pitchLocation(data, n.frame));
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
