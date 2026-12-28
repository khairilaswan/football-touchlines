// Unified Match Lab pitch & 3D stadium viewer.
// Reuses the live match engine's `useMatchView` (2D + all 22 3D cameras + quality presets)
// while preserving Match Lab's tactical overlays, frame stepping, player locking,
// screenshot export, and automatic 2D fallback during high-speed fast-forward.
import { type MutableRefObject, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { sampleMatch, stageMatch, tacticalFrame } from "../../screens/career/live/matchFrame";
import { useMatchView } from "../../screens/career/live/MatchView";
import { createOfficialsState, fitPitch } from "../../screens/career/live/pitchDraw";
import type { LiveStart, MatchEvent, MatchTrack, PeriodMark } from "../../types";
import LabPitch, { type Overlays } from "./LabPitch";
import { formatKickoffTime, type LabSceneSettings, shouldAutoFallbackTo2D, stepFrame } from "./labScene";

export interface TrackSource {
  data: ArrayLike<number>;
  /** Frame index corresponding to element 0 in `data` (always 0 for monotonic LabTrackStream / replays). */
  offset: number;
  /** Current frame index in global match coordinates (fallback when `frameRef` is not passed). */
  frame: number;
  /** Highest available global frame index. */
  maxFrame: number;
  periods: PeriodMark[];
  events: MatchEvent[];
  track?: Partial<MatchTrack>;
}

export default function LabStage({
  liveMatch,
  trackSource,
  frameRef,
  externalDrawRef,
  frame2D,
  trail2D,
  pitch,
  kits,
  numbers,
  names,
  overlays,
  width,
  highlight,
  onSelectHighlight,
  scene,
  speed,
  playing,
  onStepFrame,
  expanded,
  onToggleExpanded,
  seedLabel,
}: {
  liveMatch: LiveStart;
  trackSource: TrackSource | null;
  /** Live floating-point global frame updated every rAF so 3D draws smoothly at 60 fps without React commits. */
  frameRef?: MutableRefObject<number>;
  /** Optional ref populated with LabStage's direct 3D draw trigger for the parent's rAF playback loop. */
  externalDrawRef?: MutableRefObject<(() => void) | null>;
  frame2D: number[] | null;
  trail2D?: number[][];
  pitch: [number, number];
  kits: [[string, string], [string, string]];
  numbers?: (number | null)[];
  names?: (string | null)[];
  overlays: Overlays;
  width: number;
  highlight: number | null;
  onSelectHighlight?: (slot: number | null) => void;
  scene: LabSceneSettings;
  speed: number | "fastest";
  playing: boolean;
  onStepFrame?: (nextFrame: number) => void;
  expanded: boolean;
  onToggleExpanded: () => void;
  seedLabel?: string | number;
}) {
  const [showStats, setShowStats] = useState(false);
  const [statsSnap, setStatsSnap] = useState<{
    fps: number;
    draws: number;
    triangles: number;
    nearFans: number;
    resolution: number;
    angle: string;
    stadium: string;
  } | null>(null);
  const [L, W] = pitch;
  const hudCanvasRef = useRef<HTMLCanvasElement>(null);
  const stageWrapRef = useRef<HTMLDivElement>(null);
  const viewport3DRef = useRef<HTMLDivElement>(null);
  const [hostWidth, setHostWidth] = useState<number>(width);

  useEffect(() => {
    const el = stageWrapRef.current;
    if (!el) return;
    const sync = () => {
      const next = Math.round(el.clientWidth);
      if (next >= 320) setHostWidth(next);
    };
    sync();
    const ro = new ResizeObserver(sync);
    ro.observe(el);
    return () => ro.disconnect();
  }, [expanded]);

  const stageWidth = Math.max(360, hostWidth || width);
  const { cssH } = fitPitch(stageWidth, expanded ? stageWidth * 0.5625 : stageWidth * 0.65, L, W);
  const stageH = expanded ? Math.max(360, Math.round(stageWidth * 0.5625)) : Math.max(320, Math.min(Math.round(stageWidth * 0.58), cssH));
  const officialsRef = useRef(createOfficialsState(L, W));
  const lastHitsRef = useRef<{ id: number; x: number; y: number }[]>([]);
  const drawRef = useRef<() => void>(() => {});

  useEffect(() => {
    officialsRef.current = createOfficialsState(L, W);
  }, [L, W, liveMatch]);

  const { stadium, selector, layer, mode, metrics, stadiumCanvas } = useMatchView(
    liveMatch,
    liveMatch,
    drawRef,
    expanded,
    undefined,
    "flat",
  );

  const autoFallback2D = mode !== "flat" && shouldAutoFallbackTo2D(speed, playing);
  const show3D = mode !== "flat" && !autoFallback2D;

  // Map Lab highlight slot -> player id for 3D Player cam / focus highlight.
  const lockedPlayerId = useMemo(() => {
    if (highlight == null || highlight < 0) return null;
    return liveMatch.slot_players[highlight] ?? null;
  }, [highlight, liveMatch.slot_players]);

  const lockedPlayerName = useMemo(() => {
    if (highlight == null || highlight < 0) return null;
    const n = numbers?.[highlight];
    const nm = names?.[highlight];
    if (!nm && n == null) return null;
    return `${n != null ? `#${n} ` : ""}${nm ?? ""}`.trim();
  }, [highlight, numbers, names]);

  const effectiveKits = useMemo<[[string, string], [string, string]]>(
    () => [
      [scene.kitOverrideHome || kits[0][0], kits[0][1]],
      [scene.kitOverrideAway || kits[1][0], kits[1][1]],
    ],
    [kits, scene.kitOverrideHome, scene.kitOverrideAway],
  );

  // Build synthetic neutral kickoff track when no match has started yet so 3D still previews the stadium, sky & crowd!
  const previewTrack = useMemo<TrackSource>(() => {
    const fl = Math.max(47, liveMatch.frame_len);
    const data = new Int16Array(fl * 2);
    const homeBase: [number, number][] = [
      [5, 34], [25, 56], [21, 42], [21, 26], [25, 12],
      [38, 34], [45, 46], [45, 22], [50, 56], [51, 34], [50, 12],
    ];
    const awayBase: [number, number][] = [
      [100, 34], [80, 12], [84, 26], [84, 42], [80, 56],
      [67, 34], [60, 22], [60, 46], [55, 12], [54, 34], [55, 56],
    ];
    for (let f = 0; f < 2; f++) {
      const off = f * fl;
      data[off] = Math.round((L / 2) * 10);
      data[off + 1] = Math.round((W / 2) * 10);
      data[off + 2] = 0;
      for (let i = 0; i < 22; i++) {
        const base = i < 11 ? homeBase[i] : awayBase[i - 11];
        const x = (base[0] / 105) * L;
        const y = (base[1] / 68) * W;
        data[off + 3 + i * 2] = Math.round(x * 10);
        data[off + 4 + i * 2] = Math.round(y * 10);
      }
    }
    return {
      data,
      offset: 0,
      frame: 0,
      maxFrame: 1,
      periods: [{ frame: 0, start_minute: 0, length_minutes: 45 }],
      events: [{ frame: 0, team: 0, minute: 0, stoppage: 0, kind: { type: "kickoff" as const } }],
    };
  }, [L, W, liveMatch.frame_len]);

  const activeTrack = trackSource ?? previewTrack;

  // Keep latest render parameters in a ref so rAF callers draw at 60 fps without stale closures or React re-renders.
  const drawStateRef = useRef({
    show3D,
    stadium,
    liveMatch,
    trackSource,
    activeTrack,
    frameRef,
    overlays,
    lockedPlayerId,
    lockedPlayerName,
    stageWidth,
    stageH,
  });
  drawStateRef.current = {
    show3D,
    stadium,
    liveMatch,
    trackSource,
    activeTrack,
    frameRef,
    overlays,
    lockedPlayerId,
    lockedPlayerName,
    stageWidth,
    stageH,
  };

  const drawNow = useCallback(() => {
    const s = drawStateRef.current;
    if (!s.show3D || !s.stadium) return;
    const hud = hudCanvasRef.current;
    const box = viewport3DRef.current ?? stageWrapRef.current;
    if (!hud || !box) return;
    const ctx = hud.getContext("2d");
    if (!ctx) return;

    const w = Math.max(320, Math.round(box.clientWidth || s.stageWidth));
    const h = Math.max(240, Math.round(box.clientHeight || s.stageH));
    const tr = s.activeTrack;
    const globalFrame = s.trackSource && s.frameRef ? s.frameRef.current : tr.frame;
    const localFrame = Math.max(0, globalFrame - tr.offset);
    const periods =
      tr.offset === 0
        ? tr.periods.length
          ? tr.periods
          : [{ frame: 0, start_minute: 0, length_minutes: 45 }]
        : tr.periods.length
          ? tr.periods.map((p) => ({ ...p, frame: Math.max(0, p.frame - tr.offset) }))
          : [{ frame: 0, start_minute: 0, length_minutes: 45 }];
    const events =
      tr.offset === 0
        ? tr.events
        : tr.events.filter((e) => e.frame >= tr.offset - 120).map((e) => ({ ...e, frame: e.frame - tr.offset }));

    const sample = sampleMatch(s.liveMatch, tr.data, periods, events, localFrame, tr.track);
    if (!sample) return;

    const actors = stageMatch(sample, events, [], officialsRef.current);
    const blockView = s.overlays.block ? "both" : s.overlays.lines ? "lines" : "off";
    const colours = [s.liveMatch.home.kit_primary, s.liveMatch.away.kit_primary];
    const tactics = blockView === "off" ? undefined : tacticalFrame(sample, blockView, 0, colours);

    const hits = s.stadium.draw(ctx, sample, actors, events, {
      width: w,
      height: h,
      names: s.overlays.names ? "all" : "auto",
      side: 0,
      tactics,
      blockLabels: s.overlays.lines || s.overlays.block,
      trails: s.overlays.trails,
      focus:
        s.lockedPlayerId != null
          ? {
              fixture_id: 0,
              minute: 0,
              second: 0,
              category: "standout_play",
              verdict_tag: "focus",
              actor_id: s.lockedPlayerId,
              actor_name: s.lockedPlayerName ?? "",
              target_id: null,
              title: s.lockedPlayerName ?? "",
              detail: "",
              starter_question: "",
              severity: 0,
              can_mediate: false,
            }
          : null,
    });
    lastHitsRef.current = hits;
  }, []);

  drawRef.current = drawNow;
  useEffect(() => {
    if (!externalDrawRef) return;
    externalDrawRef.current = drawNow;
    return () => {
      if (externalDrawRef.current === drawNow) externalDrawRef.current = null;
    };
  }, [externalDrawRef, drawNow]);

  useEffect(() => {
    drawNow();
  }, [
    drawNow,
    show3D,
    stadium,
    liveMatch,
    activeTrack,
    overlays.block,
    overlays.lines,
    overlays.names,
    overlays.trails,
    lockedPlayerId,
    lockedPlayerName,
    stageWidth,
    stageH,
  ]);

  // Poll 3D render metrics gently (2 Hz) only when Stats is toggled open.
  useEffect(() => {
    if (!showStats || !metrics || !show3D) {
      setStatsSnap(null);
      return;
    }
    const sync = () => {
      setStatsSnap({
        fps: metrics.fps,
        draws: metrics.draws,
        triangles: metrics.triangles,
        nearFans: metrics.nearFans,
        resolution: metrics.resolution,
        angle: metrics.angle,
        stadium: stadiumCanvas?.dataset.stadium ?? "procedural",
      });
    };
    sync();
    const id = window.setInterval(sync, 500);
    return () => window.clearInterval(id);
  }, [showStats, metrics, show3D, stadiumCanvas]);

  // Left/Right arrow keys step 1 frame (Shift = 10 frames) when paused and not using interactive WASD/arrow camera rigs.
  useEffect(() => {
    if (!onStepFrame || !trackSource) return;
    const interactive = mode === "managerPov" || mode === "freeDrone";
    if (interactive) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.ctrlKey || e.metaKey || e.altKey) return;
      if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
      const el = document.activeElement as HTMLElement | null;
      if (el && (el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.tagName === "SELECT" || el.isContentEditable)) return;
      e.preventDefault();
      const cur = Math.round(frameRef?.current ?? trackSource.frame);
      const delta = (e.key === "ArrowRight" ? 1 : -1) * (e.shiftKey ? 10 : 1);
      onStepFrame(stepFrame(cur, delta, trackSource.maxFrame));
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onStepFrame, trackSource, frameRef, mode]);

  const handle3DClick = useCallback(
    (e: React.MouseEvent<HTMLCanvasElement>) => {
      if (!onSelectHighlight || mode === "managerPov" || mode === "freeDrone") return;
      const rect = e.currentTarget.getBoundingClientRect();
      const x = e.clientX - rect.left;
      const y = e.clientY - rect.top;
      let bestId: number | null = null;
      let bestDist = 24;
      for (const hit of lastHitsRef.current) {
        const d = Math.hypot(hit.x - x, hit.y - y);
        if (d < bestDist) {
          bestDist = d;
          bestId = hit.id;
        }
      }
      if (bestId != null) {
        const slot = liveMatch.slot_players.indexOf(bestId);
        if (slot >= 0) onSelectHighlight(slot === highlight ? null : slot);
      }
    },
    [onSelectHighlight, mode, liveMatch.slot_players, highlight],
  );

  const handleScreenshot = useCallback(() => {
    const out = document.createElement("canvas");
    const curFrame = Math.round(frameRef?.current ?? trackSource?.frame ?? 0);
    const filename = `match-lab-${seedLabel ?? "preview"}-f${curFrame}-${mode}-${formatKickoffTime(scene.kickoff).replace(":", "")}.png`;
    if (show3D && stadiumCanvas && hudCanvasRef.current) {
      drawRef.current();
      out.width = stadiumCanvas.width || stageWidth;
      out.height = stadiumCanvas.height || stageH;
      const ctx = out.getContext("2d");
      if (!ctx) return;
      try {
        ctx.drawImage(stadiumCanvas, 0, 0, out.width, out.height);
        ctx.drawImage(hudCanvasRef.current, 0, 0, out.width, out.height);
      } catch {
        return;
      }
    } else {
      const flatCanvas = stageWrapRef.current?.querySelector("canvas");
      if (!flatCanvas) return;
      out.width = flatCanvas.width;
      out.height = flatCanvas.height;
      const ctx = out.getContext("2d");
      if (!ctx) return;
      ctx.drawImage(flatCanvas, 0, 0);
    }
    const a = document.createElement("a");
    a.href = out.toDataURL("image/png");
    a.download = filename;
    a.click();
  }, [show3D, stadiumCanvas, stageWidth, stageH, seedLabel, frameRef, trackSource?.frame, mode, scene.kickoff]);

  return (
    <div className="lab-stage-viewer" data-view-mode={mode} data-3d-active={show3D ? "1" : "0"}>
      <div className="lab-camera-bar controls">
        <div className="lab-camera-left">
          {selector}
          {autoFallback2D && (
            <span className="muted small" role="status">
              2D preview at {speed === "fastest" ? "Fastest" : `${speed}×`} · 3D resumes at ≤ 8× or pause
            </span>
          )}
        </div>
        <div className="lab-camera-right">
          {onStepFrame && trackSource && (
            <div className="ds-segment lab-step-group" role="group" aria-label="Frame stepping">
              <button
                type="button"
                className="secondary small"
                title="Back 10 frames (Shift + Left)"
                onClick={() => onStepFrame(stepFrame(Math.round(frameRef?.current ?? trackSource.frame), -10, trackSource.maxFrame))}
              >
                −10f
              </button>
              <button
                type="button"
                className="secondary small"
                title="Back 1 frame (Left arrow)"
                onClick={() => onStepFrame(stepFrame(Math.round(frameRef?.current ?? trackSource.frame), -1, trackSource.maxFrame))}
              >
                −1f
              </button>
              <button
                type="button"
                className="secondary small"
                title="Forward 1 frame (Right arrow)"
                onClick={() => onStepFrame(stepFrame(Math.round(frameRef?.current ?? trackSource.frame), 1, trackSource.maxFrame))}
              >
                +1f
              </button>
              <button
                type="button"
                className="secondary small"
                title="Forward 10 frames (Shift + Right)"
                onClick={() => onStepFrame(stepFrame(Math.round(frameRef?.current ?? trackSource.frame), 10, trackSource.maxFrame))}
              >
                +10f
              </button>
            </div>
          )}
          {mode !== "flat" && (
            <button
              type="button"
              className={`secondary small${showStats ? " active" : ""}`}
              onClick={() => setShowStats((v) => !v)}
              aria-pressed={showStats}
              title="Show 3D renderer draw calls, triangles, and spectator budget"
            >
              Stats
            </button>
          )}
          <button
            type="button"
            className="secondary small"
            onClick={handleScreenshot}
            title="Save a PNG screenshot of the current frame"
          >
            Snapshot
          </button>
          <button
            type="button"
            className={`secondary small${expanded ? " active" : ""}`}
            onClick={onToggleExpanded}
            aria-pressed={expanded}
            title="Toggle wider theatre viewport"
          >
            {expanded ? "Compact view" : "Expand view"}
          </button>
        </div>
      </div>

      {lockedPlayerName && onSelectHighlight && (
        <div className="lab-player-lock small">
          <span>Locked player: <strong>{lockedPlayerName}</strong></span>
          <button type="button" className="link small" onClick={() => onSelectHighlight(null)}>
            Clear
          </button>
        </div>
      )}

      {showStats && statsSnap && (
        <div className="lab-render-stats small" role="status">
          <span>{statsSnap.fps ? `${statsSnap.fps} fps` : "Paused"}</span>
          <span>·</span>
          <span>{statsSnap.draws} draws</span>
          <span>·</span>
          <span>{(statsSnap.triangles / 1000).toFixed(1)}k tris</span>
          <span>·</span>
          <span>{statsSnap.nearFans} 3D fans</span>
          <span>·</span>
          <span>{Math.round(statsSnap.resolution * 100)}% scale</span>
          <span>·</span>
          <span>{statsSnap.angle}</span>
          <span>·</span>
          <span>{statsSnap.stadium}</span>
        </div>
      )}

      <div ref={stageWrapRef} className="lab-viewport-host">
        {/* Keep 3D WebGL mounted whenever a 3D camera is selected so pausing/slowing from 16x+ is instantaneous. */}
        {mode !== "flat" && (
          <div
            ref={viewport3DRef}
            className="canvas-wrap lab-3d-wrap"
            hidden={!show3D}
            style={{ width: "100%", height: stageH }}
            data-testid="lab-3d-viewport"
          >
            {layer}
            <canvas
              ref={hudCanvasRef}
              className="lab-3d-hud"
              aria-label="Match Lab 3D viewport"
              onClick={handle3DClick}
            />
          </div>
        )}

        {!show3D && (
          <LabPitch
            frame={frame2D}
            trail={trail2D}
            pitch={pitch}
            kits={effectiveKits}
            numbers={numbers}
            names={names}
            overlays={overlays}
            width={stageWidth}
            highlight={highlight}
          />
        )}
      </div>
    </div>
  );
}
