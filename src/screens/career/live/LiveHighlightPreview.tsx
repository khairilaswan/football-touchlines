import { useMemo, useRef } from "react";
import type { LiveChunk, LiveSnapshot, MatchEvent, Note } from "../../../types";
import LiveMatchScreen from "../LiveMatchScreen";
import { createMatchdayPreviewData } from "./matchdayPreviewFixture";

const FPS = 10;
const FRAME_LEN = 47;
const PITCH_L = 105;
const PITCH_W = 68;
const TOTAL_SEC = 300; // 5 minutes of rich highlight-mode scenarios

function cm(m: number): number {
  return Math.round(m * 10);
}

/**
 * Builds a deterministic 5-minute match script to visually verify Highlight Mode:
 * - 0..45s: lively open play (between-highlights 2D + Overview + Commentary at 16x)
 * - 45..75s: 30s corner dead-ball wait -> kicked at 75s -> GOAL at 79s -> 50s post-goal reset (80..130s)
 *   Demonstrates: hard cut skipping the 30s corner wait straight to 72.5s, 1x highlight with zero spoiler,
 *   goal flash at 79s, ~6s celebration tail, and hard cut out of the 50s kick-off wait.
 * - 130..175s: open play -> non-chance corner at 175..205s (skipped in Key mode, 30s dead wait hard-cut).
 * - 205..265s: sustained open-play build-up culminating in a big chance & woodwork at 260s
 *   Demonstrates: 20-30s open-play lead-in starting around 235s.
 */
function buildSyntheticStream(baseSnap: LiveSnapshot, homeIds: number[], awayIds: number[]) {
  const totalFrames = TOTAL_SEC * FPS;
  const frames = new Int16Array(totalFrames * FRAME_LEN);
  const ballState = new Uint8Array(totalFrames);

  const homeBase: [number, number][] = [
    [6, 34],
    [22, 12], [20, 27], [20, 41], [22, 56],
    [40, 26], [42, 42],
    [58, 14], [60, 34], [58, 54],
    [74, 34],
  ];
  const awayBase: [number, number][] = [
    [99, 34],
    [83, 12], [85, 27], [85, 41], [83, 56],
    [66, 16], [64, 29], [64, 39], [66, 52],
    [52, 34],
    [38, 34],
  ];

  const isDead = (t: number) =>
    (t >= 45 && t < 75) ||
    (t >= 80 && t < 130) ||
    (t >= 175 && t < 205) ||
    (t >= 263 && t < 280);

  for (let f = 0; f < totalFrames; f++) {
    const t = f / FPS;
    const off = f * FRAME_LEN;
    const dead = isDead(t);
    ballState[f] = dead ? 2 : 0;

    let bx = 52.5 + Math.sin(t * 0.42) * 24;
    let by = 34 + Math.cos(t * 0.65) * 18;
    let bz = 0.2;

    if (t >= 45 && t < 75) {
      // Corner wait in top-right quadrant
      bx = 104.5;
      by = 1.2;
    } else if (t >= 75 && t < 79.5) {
      // Corner delivery swinging into the box and headed into net
      const u = (t - 75) / 4.5;
      bx = 104.5 - u * 10 + (u > 0.65 ? (u - 0.65) * 32 : 0);
      by = 1.2 + u * 31.5;
      bz = Math.sin(u * Math.PI) * 3.6;
      ballState[f] = 1;
    } else if (t >= 80 && t < 130) {
      bx = 52.5;
      by = 34;
    } else if (t >= 175 && t < 205) {
      // Non-chance corner wait
      bx = 104.5;
      by = 66.8;
    } else if (t >= 205 && t < 210) {
      // Cleared harmlessly
      const u = (t - 205) / 5;
      bx = 104.5 - u * 45;
      by = 66.8 - u * 26;
      ballState[f] = 1;
    } else if (t >= 232 && t < 260) {
      // 28s progressive open-play build-up toward away goal
      const u = (t - 232) / 28;
      bx = 34 + u * 64;
      by = 34 + Math.sin(u * Math.PI * 3) * 16;
    } else if (t >= 260 && t < 263) {
      // Strike hitting the crossbar
      const u = (t - 260) / 3;
      bx = 94 + u * 11;
      by = 34 + (u - 0.5) * 3;
      bz = 2.4 * Math.sin(Math.min(1, u * 1.4) * Math.PI);
      ballState[f] = 1;
    }

    frames[off] = cm(Math.max(0.5, Math.min(PITCH_L - 0.5, bx)));
    frames[off + 1] = cm(Math.max(0.5, Math.min(PITCH_W - 0.5, by)));
    frames[off + 2] = cm(Math.max(0, bz));

    const shiftX = (bx - 52.5) * 0.34;
    const shiftY = (by - 34) * 0.24;

    for (let i = 0; i < 11; i++) {
      const [hx, hy] = homeBase[i];
      const wobbleX = Math.sin(t * 0.9 + i * 1.3) * (i === 0 ? 1.2 : 3.2);
      const wobbleY = Math.cos(t * 0.75 + i * 1.7) * (i === 0 ? 2.2 : 3.4);
      const px = i === 0 ? Math.max(2, Math.min(15, hx + shiftX * 0.25)) : Math.max(4, Math.min(101, hx + shiftX + wobbleX));
      const py = Math.max(3, Math.min(65, hy + shiftY + wobbleY));
      frames[off + 3 + i * 2] = cm(px);
      frames[off + 3 + i * 2 + 1] = cm(py);
    }

    for (let i = 0; i < 11; i++) {
      const [ax, ay] = awayBase[i];
      const wobbleX = Math.cos(t * 0.85 + i * 1.1) * (i === 0 ? 1.2 : 3.0);
      const wobbleY = Math.sin(t * 0.7 + i * 1.5) * (i === 0 ? 2.2 : 3.2);
      const px = i === 0 ? Math.max(90, Math.min(103, ax + shiftX * 0.25)) : Math.max(4, Math.min(101, ax + shiftX + wobbleX));
      const py = Math.max(3, Math.min(65, ay + shiftY + wobbleY));
      frames[off + 3 + (11 + i) * 2] = cm(px);
      frames[off + 3 + (11 + i) * 2 + 1] = cm(py);
    }
  }

  const striker = homeIds[10] ?? 111;
  const winger = homeIds[7] ?? 108;
  const creator = homeIds[8] ?? 109;
  const awayGk = awayIds[0] ?? 301;
  const awayDef = awayIds[2] ?? 303;

  const events: MatchEvent[] = [
    { minute: 1, stoppage: 0, team: 0, frame: 0, kind: { type: "kickoff" } },
    { minute: 2, stoppage: 0, team: 0, frame: 78 * FPS, kind: { type: "shot", player: striker, on_target: true, xg: 0.34 } },
    { minute: 2, stoppage: 0, team: 0, frame: 79 * FPS, kind: { type: "goal", scorer: striker, assist: winger, penalty: false, own_goal: false } },
    { minute: 5, stoppage: 0, team: 0, frame: 260 * FPS, kind: { type: "shot", player: creator, on_target: true, xg: 0.29 } },
    { minute: 5, stoppage: 0, team: 1, frame: 261 * FPS, kind: { type: "save", keeper: awayGk } },
  ];

  const notes: Note[] = [
    { minute: 1, stoppage: 0, frame: 45 * FPS, team: 0, kind: { type: "corner", taker: winger } },
    { minute: 3, stoppage: 0, frame: 130 * FPS, team: 1, kind: { type: "kick_off" } },
    { minute: 3, stoppage: 0, frame: 158 * FPS, team: 1, kind: { type: "foul", offender: awayDef, victim: creator } },
    { minute: 3, stoppage: 0, frame: 175 * FPS, team: 0, kind: { type: "corner", taker: winger } },
    { minute: 5, stoppage: 0, frame: 260.5 * FPS, team: 0, kind: { type: "woodwork", player: creator, bar: true } },
  ];

  function snapshotAt(frame: number): LiveSnapshot {
    const scored = frame >= 79 * FPS;
    const chance2 = frame >= 260 * FPS;
    const corners = frame >= 175 * FPS ? 2 : frame >= 45 * FPS ? 1 : 0;
    const fouls = frame >= 158 * FPS ? 1 : 0;
    return {
      ...baseSnap,
      frame,
      minute: Math.max(1, Math.floor(frame / (FPS * 60)) + 1),
      score: [scored ? 1 : 0, 0],
      stats: [
        {
          ...baseSnap.stats[0],
          possession: 61,
          shots: chance2 ? 2 : scored ? 1 : 0,
          on_target: chance2 ? 2 : scored ? 1 : 0,
          xg: chance2 ? 0.63 : scored ? 0.34 : 0.0,
          corners,
          passes: Math.round(frame / 4),
          passes_completed: Math.round(frame / 4.6),
        },
        {
          ...baseSnap.stats[1],
          possession: 39,
          shots: 0,
          on_target: 0,
          xg: 0.0,
          fouls,
          passes: Math.round(frame / 6),
          passes_completed: Math.round(frame / 7.2),
        },
      ],
      players: baseSnap.players.map((p, idx) => ({
        ...p,
        rating: scored && p.id === striker ? 7.8 : p.id === creator ? 7.4 : p.rating,
        fitness: idx === 7 ? 0.68 : p.fitness,
      })),
    };
  }

  return { totalFrames, frames, ballState, events, notes, snapshotAt };
}

export default function LiveHighlightPreview() {
  const { start, stream } = useMemo(() => {
    const fx = createMatchdayPreviewData();
    const fixedStart = {
      ...fx.start,
      fps: FPS,
      frame_len: FRAME_LEN,
      pitch_length: PITCH_L,
      pitch_width: PITCH_W,
    };
    const homeIds = fixedStart.home.starters.map((p: { id: number }) => p.id);
    const awayIds = fixedStart.away.starters.map((p: { id: number }) => p.id);
    return {
      start: fixedStart,
      stream: buildSyntheticStream(fx.snapshot, homeIds, awayIds),
    };
  }, []);

  const cursorRef = useRef(0);

  const stepOverride = async (seconds: number): Promise<LiveChunk> => {
    const first = cursorRef.current;
    const count = Math.max(1, Math.min(stream.totalFrames - first, Math.round(seconds * FPS)));
    const end = first + count;
    cursorRef.current = end;

    const framesSlice = stream.frames.slice(first * FRAME_LEN, end * FRAME_LEN);
    const bsSlice = stream.ballState.slice(first, end);
    const chunkEvents = stream.events.filter((e) => e.frame >= first && e.frame < end);
    const chunkNotes = stream.notes.filter((n) => n.frame >= first && n.frame < end);
    const periods = first === 0 ? [{ frame: 0, start_minute: 0, length_minutes: 45 }] : [];

    return {
      first_frame: first,
      frames: framesSlice,
      ball_state: bsSlice,
      events: chunkEvents,
      notes: chunkNotes,
      periods,
      snapshot: stream.snapshotAt(Math.max(0, end - 1)),
      at_break: false,
      incident: null,
      finished: end >= stream.totalFrames,
    };
  };

  return (
    <LiveMatchScreen
      start={start}
      onDone={() => undefined}
      stepOverride={stepOverride}
      skipPreMatch
    />
  );
}
