import { useCallback, useEffect, useRef } from "react";
import type { MatchEvent } from "../types";
import { voiceApi } from "./api";
import { Crowd, type CrowdMoment } from "./crowd";

/**
 * The crowd for a live match: follows the engine's events as they appear on
 * screen, with live volume/mute overrides and atmosphere intensity scaling.
 */
export function useCrowd({
  events,
  frame,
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
  frame: number;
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
          if (k.on_target || k.xg >= 0.15) c.moment(home ? "chance_home" : "chance_away", fast);
          break;
        case "save":
          c.moment("save", fast);
          break;
        case "yellow":
          c.moment("card", fast);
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
  }, [frame, events, fast]);

  return useCallback((m: CrowdMoment) => {
    crowd.current?.moment(m, false);
  }, []);
}
