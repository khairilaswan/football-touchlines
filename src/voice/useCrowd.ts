import { useCallback, useEffect, useRef } from "react";
import type { MatchEvent, Note } from "../types";
import { voiceApi } from "./api";
import { Crowd, type CrowdMoment, type PitchSfx } from "./crowd";

/**
 * The crowd for a live match: follows the engine's events and notes as they
 * appear on screen, with live volume/mute overrides, late-match tension,
 * granular home/away reactions, and subtle on-pitch micro-SFX.
 */
export function useCrowd({
  events,
  notes = [],
  frame,
  minute = 0,
  scoreDiff = 0,
  playing,
  quiet,
  ended,
  fast,
  awayShare = 0.08,
  atmosphere = 1.0,
  volume,
  muted = false,
}: {
  events: MatchEvent[];
  notes?: Note[];
  frame: number;
  minute?: number;
  scoreDiff?: number;
  playing: boolean;
  quiet: boolean;
  ended: boolean;
  fast: boolean;
  awayShare?: number;
  atmosphere?: number;
  /** Optional live volume override (0..1); falls back to Voice settings. */
  volume?: number;
  muted?: boolean;
}) {
  const crowd = useRef<Crowd | null>(null);
  const seen = useRef(-1);

  useEffect(() => {
    let gone = false;
    voiceApi
      .config()
      .then((c) => {
        if (gone) return;
        const initialVol = volume ?? (c.crowd ? c.crowd_volume : 0);
        if (c.crowd || volume !== undefined) {
          crowd.current = new Crowd(muted ? 0 : initialVol, awayShare, atmosphere);
        }
      })
      .catch(() => {
        if (!gone && volume !== undefined) {
          crowd.current = new Crowd(muted ? 0 : volume, awayShare, atmosphere);
        }
      });
    return () => {
      gone = true;
      crowd.current?.stop();
      crowd.current = null;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    if (volume === undefined && !muted) return;
    if (!crowd.current && !muted && (volume ?? 0) > 0) {
      crowd.current = new Crowd(volume ?? 0.55, awayShare, atmosphere);
      return;
    }
    crowd.current?.setVolume(muted ? 0 : (volume ?? 0.55));
  }, [volume, muted, awayShare, atmosphere]);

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
    if (frame <= from) return;
    seen.current = frame;
    if (!c || from < 0) return;
    for (const e of events) {
      if (e.frame <= from || e.frame > frame) continue;
      const home = e.team === 0;
      const k = e.kind;
      switch (k.type) {
        case "goal":
          c.moment(home ? "goal_home" : "goal_away", fast);
          break;
        case "shot":
          if (!fast) c.sfx("kick");
          if (k.on_target || k.xg >= 0.15) c.moment(home ? "chance_home" : "chance_away", fast);
          break;
        case "save":
          c.moment("save", fast);
          break;
        case "yellow":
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
          // Foul called against the home team (n.team === 0 means offender is home) -> home crowd jeers.
          if (home) c.moment("decision_against_home", fast);
          break;
        case "offside":
          if (home && k.chance) c.moment("decision_against_home", fast);
          break;
        case "corner":
        case "free_kick":
          if (home) c.moment("set_piece_home", fast);
          break;
      }
    }
  }, [events, notes, frame, fast]);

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
