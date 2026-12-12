import type { LiveSnapshot, MatchEvent, MatchTrack, Note, PeriodMark } from "../../../types";
import type { Sample } from "./commentary";
import { sampleMatch, stageMatch, type Pitch } from "./matchFrame";
import type { OfficialsState } from "./pitchDraw";
import { possessionAt } from "./tracking";

/** Both viewers sample the same clock and stage the same actors before choosing a camera. */
export function presentMatch(
  pitch: Pitch,
  track: MatchTrack,
  periods: PeriodMark[],
  events: MatchEvent[],
  notes: Note[],
  frame: number,
  officials: OfficialsState,
) {
  const sample = sampleMatch(pitch, track.frames, periods, events, frame, track);
  if (!sample) return null;
  return { sample, actors: stageMatch(sample, events, notes, officials) };
}

export function minuteParts(periods: PeriodMark[], fps: number, frame: number): [number, number] {
  if (periods.length === 0) return [Math.floor(frame / fps / 60) + 1, 0];
  let m = periods[0];
  for (const p of periods) if (p.frame <= frame) m = p;
  const elapsed = (frame - m.frame) / fps / 60;
  if (elapsed >= m.length_minutes) return [m.start_minute + m.length_minutes, Math.floor(elapsed - m.length_minutes) + 1];
  return [m.start_minute + Math.floor(elapsed) + 1, 0];
}

export function clock(periods: PeriodMark[], fps: number, frame: number) {
  const [minute, extra] = minuteParts(periods, fps, frame);
  return extra > 0 ? `${minute}+${extra}'` : `${minute}'`;
}

export function commentarySamples(pitch: Pitch, track: MatchTrack, periods: PeriodMark[], events: MatchEvent[], snapshots: LiveSnapshot[] = []) {
  const { frame_len: fl, fps } = pitch;
  const slots = [...pitch.slot_players];
  const subs = events.filter((e) => e.kind.type === "substitution");
  const samples: Sample[] = [];
  let ei = 0,
    si = 0;
  for (let f = 0; f < track.frames.length / fl; f += Math.max(1, Math.round(fps))) {
    while (ei < subs.length && subs[ei].frame <= f) {
      const { kind } = subs[ei++];
      if (kind.type === "substitution") {
        const k = slots.indexOf(kind.off);
        if (k >= 0) slots[k] = kind.on;
      }
    }
    while (si + 1 < snapshots.length && snapshots[si + 1].frame <= f) si++;
    const snap = snapshots[si];
    const [minute, stoppage] = minuteParts(periods, fps, f);
    const base = f * fl;
    const { carrierIdx, phase } = possessionAt(track.frames, fl, f, track.ball_state);
    samples.push({
      frame: f,
      minute,
      stoppage,
      phase,
      ball: [track.frames[base] / 10, track.frames[base + 1] / 10],
      height: track.frames[base + 2] / 10,
      holder: slots[carrierIdx] ?? null,
      holderSlot: carrierIdx >= 0 ? carrierIdx : undefined,
      possession: snap?.stats ? [snap.stats[0].possession, snap.stats[1].possession] : null,
      stats: snap?.stats ?? null,
      players: snap?.players ?? null,
    });
  }
  return samples;
}
