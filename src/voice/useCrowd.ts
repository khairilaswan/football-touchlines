import { useEffect, useRef } from "react";
import type { MatchEvent } from "../types";
import { voiceApi } from "./api";
import { Crowd } from "./crowd";

/**
 * The crowd for a live match: follows the engine's events as they appear on
 * screen. Off when the player turned the crowd off in Options > Voice and sound.
 */
export function useCrowd({
  events,
  frame,
  playing,
  quiet,
  ended,
  fast,
  awayShare = 0.08,
}: {
  events: MatchEvent[];
  frame: number;
  playing: boolean;
  quiet: boolean;
  ended: boolean;
  fast: boolean;
  awayShare?: number;
}) {
  const crowd = useRef<Crowd | null>(null);
  const seen = useRef(-1);

  useEffect(() => {
    let gone = false;
    voiceApi
      .config()
      .then((c) => {
        if (!gone && c.crowd && c.crowd_volume > 0) crowd.current = new Crowd(c.crowd_volume, awayShare);
      })
      .catch(() => {});
    return () => {
      gone = true;
      crowd.current?.stop();
      crowd.current = null;
    };
  }, []);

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
}
