import { useCallback, useEffect, useRef } from "react";
import { isStrike, movesBetween } from "../screens/career/live/tracking";
import type { MatchEvent, MatchTrack, Note } from "../types";
import { voiceApi, type VoiceConfig } from "./api";
import { Crowd, stopAllCrowds, type CrowdMoment, type PitchSfx } from "./crowd";

/**
 * The crowd for a live match: follows the engine's events and notes as they
 * appear on screen, with live volume/mute overrides, late-match tension,
 * granular home/away reactions, and subtle on-pitch micro-SFX.
 */
export function useCrowd({
  track, fps = 10,
  events,
  notes = [],
  frame,
  lastFrame,
  minute = 0,
  scoreDiff = 0,
  playing,
  quiet,
  ended,
  speed,
  awayShare = 0.08,
  atmosphere = 1.0,
  volume,
  muted = false,
}: {
  track?: MatchTrack;
  fps?: number;
  events: MatchEvent[];
  notes?: Note[];
  frame: number;
  lastFrame?: number;
  minute?: number;
  scoreDiff?: number;
  playing: boolean;
  quiet: boolean;
  ended: boolean;
  speed: number;
  awayShare?: number;
  atmosphere?: number;
  /** Optional live volume override (0..1); falls back to Voice settings. */
  volume?: number;
  muted?: boolean;
}) {
  const crowd = useRef<Crowd | null>(null);
  const seen = useRef(-1);
  const wasPlaying = useRef(false);
  // The latest settings, for the voice settings answer that arrives later.
  const latest = useRef({ volume, muted, awayShare, atmosphere });
  latest.current = { volume, muted, awayShare, atmosphere };

  // One crowd per match. Both the volume and the voice settings answer can
  // start it, whichever comes first; the other then only sets the volume.
  // Starting a second one would leave the first playing after the match.
  const start = useCallback((vol: number) => {
    if (crowd.current) return;
    crowd.current = new Crowd(vol, latest.current.awayShare, latest.current.atmosphere);
  }, []);

  useEffect(() => {
    let gone = false;
    // Anything an earlier match screen left behind.
    stopAllCrowds();
    const fromConfig = (c: VoiceConfig | null) => {
      if (gone || crowd.current) return;
      const { volume: v, muted: m } = latest.current;
      if (v === undefined && !c?.crowd) return;
      start(m ? 0 : (v ?? c?.crowd_volume ?? 0));
    };
    voiceApi.config().then(fromConfig, () => fromConfig(null));
    return () => {
      gone = true;
      crowd.current?.stop();
      crowd.current = null;
      stopAllCrowds();
    };
  }, [start]);

  useEffect(() => {
    if (volume === undefined && !muted) return;
    const v = muted ? 0 : (volume ?? 0.55);
    if (crowd.current) crowd.current.setVolume(v);
    else if (v > 0) start(v);
  }, [volume, muted, start]);

  useEffect(() => {
    crowd.current?.setMatchContext(minute, scoreDiff);
  }, [minute, scoreDiff]);

  useEffect(() => {
    crowd.current?.hush(!playing || quiet);
  }, [playing, quiet]);

  useEffect(() => {
    if (ended) crowd.current?.stop();
  }, [ended]);

  useEffect(() => {
    const c = crowd.current;
    const from = seen.current;
    const reachedEnd = wasPlaying.current && lastFrame !== undefined && frame >= lastFrame;
    wasPlaying.current = playing;
    seen.current = frame;
    // Seeking is silent. A rewind resets the cursor so playing again will
    // fire a cue once, even if a number of frames pass between renders.
    if (!c || from < 0 || frame <= from || (!playing && !reachedEnd) || quiet || frame - from > fps * 6) return;
    const fast = c.isFast(speed);
    const tracked = !!track?.motion?.length;
    if (tracked && !fast) {
      const moves = movesBetween(track?.moves, from, frame, fps);
      if (moves.some(isStrike)) c.sfx("kick");
      const states = track?.ball_state;
      if (states && moves.some(m => m.kind === "control" && m.slot > 0 && m.slot < 11 && m.frame > 0 &&
          (states[m.frame - 1] & 6) === 4 && states[m.frame] >> 3 === m.slot + 1)) c.moment("steal_home", false);
    }
    for (const e of events) {
      // Period whistles are stamped after the last recorded tick. The live
      // clock stops before the next frame, and a replay pauses on its last one.
      const type = e.kind.type;
      const at = type === "half_time" || (type === "full_time" && lastFrame !== undefined && e.frame === lastFrame + 1)
        ? e.frame - 1 : e.frame;
      const opening = type === "kickoff" && at === 0 && from === 0;
      if ((!opening && at <= from) || at > frame) continue;
      const home = e.team === 0;
      const k = e.kind;
      switch (k.type) {
        case "goal":
          c.moment(home ? "goal_home" : "goal_away", fast);
          break;
        case "shot":
          if (!fast && !tracked) c.sfx("kick");
          if (k.on_target || k.xg >= 0.15) c.moment(home ? "chance_home" : "chance_away", fast);
          break;
        case "save":
          c.moment("save", fast);
          break;
        case "yellow":
          // One sharp, long blast for a booking.
          if (!fast) c.whistle("booking");
          c.moment(home ? "decision_against_home" : "card", fast);
          break;
        case "red":
          c.moment("red", fast);
          break;
        case "kickoff":
          c.moment("kickoff", fast);
          break;
        case "half_time":
          c.moment("half_time", fast);
          break;
        case "full_time":
          c.moment("full_time", fast);
          break;
        case "substitution":
          c.moment("sub", fast);
          break;
        case "injury":
          c.moment("injury", fast);
          break;
      }
    }
    for (const n of notes) {
      if (n.frame <= from || n.frame > frame) continue;
      const home = n.team === 0;
      const k = n.kind;
      switch (k.type) {
        case "woodwork":
          c.moment("woodwork", fast);
          break;
        case "penalty":
          c.moment(home ? "penalty_home" : "penalty_away", fast);
          break;
        case "penalty_waved":
          // Home side denied a penalty shout -> instant stadium roar of indignation!
          if (home) c.moment("decision_against_home", fast);
          break;
        case "foul":
        case "tactical_foul":
          // The referee blows for the foul (advantage is a separate note and
          // stays silent: play goes on). Against the home team the home crowd jeers.
          if (!fast) c.whistle("foul");
          if (home) c.moment("decision_against_home", fast);
          break;
        case "simulation":
          if (k.booked && !fast) c.whistle("booking");
          break;
        case "offside":
          // The flag goes up and the referee blows.
          if (!fast) c.whistle("offside");
          if (home && k.chance) c.moment("decision_against_home", fast);
          break;
        case "kick_off":
          // Each half, and play restarting after a goal.
          if (!fast) c.whistle("restart");
          break;
        case "corner":
        case "free_kick":
          if (home) c.moment("set_piece_home", fast);
          break;
      }
    }
  }, [events, notes, frame, lastFrame, speed, quiet, playing, fps, track]);

  const trigger = useCallback(
    (m: CrowdMoment) => {
      crowd.current?.moment(m, false);
    },
    [],
  );

  const sfx = useCallback((kind: PitchSfx) => {
    crowd.current?.sfx(kind);
  }, []);

  return Object.assign(trigger, { sfx });
}
