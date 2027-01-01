import { useCallback, useEffect, useRef } from "react";
import type { Matchday } from "../matchday";
import { useVoice } from "./player";
import type { Listener } from "./stadiumAcoustics";
import { playMatchInterval, type RefereePosition } from "./matchCues";
import { pressureAt, type StadiumSound } from "./supporters";
import type { MatchEvent, MatchTrack, Note, PeriodMark } from "../types";
import { voiceApi, type VoiceConfig } from "./api";
import { Crowd, stopAllCrowds, type CrowdMoment, type PitchSfx } from "./crowd";

/**
 * The crowd for a live match: follows the engine's events and notes as they
 * appear on screen, with live volume/mute overrides, late-match tension,
 * granular home/away reactions, and subtle on-pitch micro-SFX.
 */
export function useCrowd({
  track,
  fps = 10,
  events,
  notes = [],
  frame,
  lastFrame,
  minute = 0,
  matchday,
  playing,
  quiet,
  ended,
  speed,
  stadium,
  listener,
  referee,
  pitchLength = 105,
  pitchWidth = 68,
  stride = 47,
  periods,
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
  matchday?: Matchday;
  playing: boolean;
  quiet: boolean;
  ended: boolean;
  speed: number;
  stadium?: StadiumSound;
  listener?: Listener;
  referee?: RefereePosition;
  pitchLength?: number;
  pitchWidth?: number;
  stride?: number;
  periods?: PeriodMark[];
  atmosphere?: number;
  /** Optional live volume override (0..1); falls back to Voice settings. */
  volume?: number;
  muted?: boolean;
}) {
  const { speaking } = useVoice();
  const crowd = useRef<Crowd | null>(null);
  const seen = useRef(-1);
  const wasPlaying = useRef(false);
  // The latest settings, for the voice settings answer that arrives later.
  const home = matchday?.teams[0];
  const scoreDiff = home ? home.lead || home.result : 0;
  const current = { speaking, volume, muted, stadium, atmosphere, playing, quiet, ended, minute, scoreDiff, matchday, listener, pitchLength, pitchWidth };
  const latest = useRef(current);
  latest.current = current;

  // One crowd per match. Both the volume and the voice settings answer can
  // start it, whichever comes first; the other then only sets the volume.
  // Starting a second one would leave the first playing after the match.
  const start = useCallback((vol: number) => {
    const state = latest.current;
    if (crowd.current || state.ended) return;
    crowd.current = new Crowd(vol, { ...state.stadium, pitchLength: state.pitchLength, pitchWidth: state.pitchWidth }, state.atmosphere);
    crowd.current.setSpeaking(state.speaking);
    crowd.current.setListener(state.listener);
    crowd.current.setMatchContext(state.minute, state.scoreDiff, state.matchday);
    crowd.current.hush(!state.playing || state.quiet);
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
    crowd.current?.setSpeaking(speaking);
  }, [speaking]);

  useEffect(() => {
    crowd.current?.setListener(listener);
  }, [listener]);

  useEffect(() => {
    crowd.current?.setMatchContext(minute, scoreDiff, matchday);
  }, [minute, scoreDiff, matchday]);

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
    if (c && from >= 0 && (frame < from || frame - from > fps * 6)) c.seek();
    // Seeking is silent. A rewind resets the cursor so playing again will
    // fire a cue once, even if a number of frames pass between renders.
    if (!c || from < 0 || frame <= from || (!playing && !reachedEnd) || quiet || frame - from > fps * 6) return;
    const fast = c.isFast(speed);
    const pressure = matchday ? matchday.teams[0].anticipation - matchday.teams[1].anticipation : pressureAt(track, frame, pitchLength, stride);
    c.setPressure(fast ? 0 : pressure);
    playMatchInterval(c, { track, events, notes, from, frame, lastFrame, fps, fast, pitchLength, pitchWidth, stride, periods, listener, referee });
  }, [events, notes, frame, lastFrame, speed, quiet, playing, fps, track, pitchLength, pitchWidth, stride, periods, listener, referee, matchday]);

  const trigger = useCallback((m: CrowdMoment) => {
    crowd.current?.moment(m, false);
  }, []);

  const sfx = useCallback((kind: PitchSfx) => {
    crowd.current?.sfx(kind);
  }, []);

  return Object.assign(trigger, { sfx });
}
