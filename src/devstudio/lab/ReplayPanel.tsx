// A match from a run played again from its seed, in full: 2D or 3D match engine cameras,
// venue/time/crowd controls, overlays, frame stepping, every moment and event, and player stats.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { DEFAULT_OVERLAYS, type Overlays } from "./LabPitch";
import LabStage from "./LabStage";
import { labApi } from "./labApi";
import { buildLabLiveMatchFromReplay, clubVenueFromVisuals, defaultLabScene, type LabSceneSettings, sceneRebuildKey } from "./labScene";
import type { LabView, Mark, ReplayView } from "./labTypes";
import SceneBar from "./SceneBar";
import { eventText, PlayerTable } from "./WatchPanel";

const SPEEDS = [0.1, 0.25, 0.5, 1, 2, 4, 8, 16, 32];
const UI_THROTTLE_MS = 100;

export default function ReplayPanel({
  seed,
  group,
  startFrame,
  onClose,
  width,
  onError,
  lab,
  scene: externalScene,
  onScene: externalOnScene,
  today,
}: {
  seed: number;
  group: number | null;
  startFrame?: number;
  onClose: () => void;
  width: number;
  onError: (e: string | null) => void;
  lab?: LabView;
  scene?: LabSceneSettings;
  onScene?: (s: LabSceneSettings) => void;
  today?: string;
}) {
  const [fallbackScene, setFallbackScene] = useState<LabSceneSettings>(() => defaultLabScene(today));
  const scene = externalScene ?? fallbackScene;
  const onScene = externalOnScene ?? setFallbackScene;
  const [view, setView] = useState<ReplayView | null>(null);
  const [loading, setLoading] = useState(true);
  const [frame, setFrame] = useState(0);
  const [playing, setPlaying] = useState(false);
  const [expanded, setExpanded] = useState(false);
  const [speed, setSpeed] = useState(4);
  const [overlays, setOverlays] = useState<Overlays>(DEFAULT_OVERLAYS);
  const [highlight, setHighlight] = useState<number | null>(null);
  const pos = useRef(0);
  const stageDrawRef = useRef<(() => void) | null>(null);

  useEffect(() => {
    let alive = true;
    setLoading(true);
    setView(null);
    labApi
      .replay(seed, group)
      .then((v) => {
        if (!alive) return;
        setView(v);
        const f = Math.max(0, (startFrame ?? 0) - 30);
        pos.current = f;
        setFrame(f);
        setPlaying(startFrame !== undefined);
      })
      .catch((e) => onError(String(e)))
      .finally(() => alive && setLoading(false));
    return () => {
      alive = false;
    };
  }, [seed, group, startFrame, onError]);

  const replay = view?.replay ?? null;
  const total = replay ? Math.floor(replay.frames.length / replay.frame_len) : 0;

  useEffect(() => {
    if (!playing || !replay) return;
    let raf = 0;
    let last = performance.now();
    let lastUi = 0;
    const tick = (t: number) => {
      const dt = Math.min(0.1, (t - last) / 1000);
      last = t;
      pos.current = Math.min(total - 1, pos.current + dt * replay.fps * speed);
      stageDrawRef.current?.();
      const atEnd = pos.current >= total - 1;
      if (atEnd || t - lastUi >= UI_THROTTLE_MS) {
        lastUi = t;
        setFrame(Math.floor(pos.current));
      }
      if (atEnd) {
        setPlaying(false);
        return;
      }
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [playing, replay, total, speed]);

  const at = (f: number) => (replay ? Array.from(replay.frames.subarray(f * replay.frame_len, (f + 1) * replay.frame_len)) : null);
  const current = useMemo(() => (replay ? at(Math.max(0, Math.min(total - 1, frame))) : null), [replay, frame, total]); // eslint-disable-line react-hooks/exhaustive-deps
  const trail = useMemo(() => {
    if (!overlays.trails || !replay) return undefined;
    const out: number[][] = [];
    for (let k = Math.max(0, frame - 40); k <= frame; k += 2) out.push(at(k)!);
    return out;
  }, [overlays.trails, replay, frame]); // eslint-disable-line react-hooks/exhaustive-deps

  // Who is in each slot at this frame (substitutions move players in).
  const slots = useMemo(() => {
    if (!view || !replay) return [] as number[];
    const s = [...(replay.slot_players.length ? replay.slot_players : view.slots)];
    for (const e of view.events) {
      if (e.frame > frame) break;
      if (e.kind.type === "substitution") {
        const i = s.indexOf(e.kind.off);
        if (i >= 0) s[i] = e.kind.on;
      }
    }
    return s;
  }, [view, replay, frame]);
  const player = (id: number) => view?.roster.find((p) => p.id === id);
  const name = (id: number) => player(id)?.short ?? `#${id}`;
  const numbers = slots.map((id) => player(id)?.number ?? null);
  const names = slots.map((id) => player(id)?.short ?? null);

  const fps = replay?.fps ?? 10;
  const minuteOf = (f: number) => {
    const periods = replay?.periods ?? [];
    let p = periods[0];
    for (const q of periods) if (q.frame <= f) p = q;
    if (!p) return Math.floor(f / fps / 60);
    return p.start_minute + Math.floor((f - p.frame) / fps / 60);
  };
  const jump = (m: Mark) => {
    const f = Math.max(0, m.frame - 30);
    pos.current = f;
    setFrame(f);
    stageDrawRef.current?.();
    setPlaying(true);
    const k = m.player != null ? slots.indexOf(m.player) : -1;
    setHighlight(k >= 0 ? k : null);
  };

  const handleStepFrame = useCallback((nextFrame: number) => {
    setPlaying(false);
    pos.current = nextFrame;
    setFrame(nextFrame);
    stageDrawRef.current?.();
  }, []);

  const clubVenue = useMemo(
    () => clubVenueFromVisuals(view?.stadium ?? lab?.stadium, view?.visuals ?? lab?.visuals),
    [view?.stadium, view?.visuals, lab?.stadium, lab?.visuals],
  );
  const effectiveWeather = scene.weatherOverride === "match" ? (lab?.setup.conditions.weather ?? "clear") : scene.weatherOverride;
  const sceneKey = replay ? sceneRebuildKey(scene, effectiveWeather, replay.pitch_length, replay.pitch_width, clubVenue) : "";

  const liveMatch = useMemo(() => {
    if (!view || !replay) return null;
    return buildLabLiveMatchFromReplay(view, scene, lab);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [view, replay, sceneKey]);

  const trackSource = useMemo(() => {
    if (!view || !replay) return null;
    return {
      data: replay.frames,
      offset: 0,
      frame: Math.floor(pos.current),
      maxFrame: Math.max(0, total - 1),
      periods: replay.periods.length ? replay.periods : [{ frame: 0, start_minute: 0, length_minutes: 45 }],
      events: view.events,
      track: replay,
    };
  }, [view, replay, total]);

  const stageWidth = expanded ? Math.max(360, width - 24) : Math.min(Math.max(360, width - 280), 900);

  return (
    <div className="lab-replay ds-card">
      <div className="lab-runbar">
        <h3>
          Replay: seed {seed}
          {view && (
            <>
              {" "}
              · {view.names[0]} {view.score[0]}–{view.score[1]} {view.names[1]}
              {view.penalties && ` (${view.penalties[0]}–${view.penalties[1]} pens)`}
            </>
          )}
        </h3>
        <span className="ds-status-fill" />
        <button className="link" onClick={onClose}>
          Close
        </button>
      </div>
      {loading && <p className="muted">Playing the match again from its seed…</p>}
      {view && !replay && <p className="muted">This match has no positions to show (it was a quick result).</p>}
      {view && replay && liveMatch && (
        <>
          <SceneBar scene={scene} onChange={onScene} compact today={today} clubVenue={clubVenue} />
          <div className={`lab-stage${expanded ? " expanded" : ""}`}>
            <div>
              <div className="lab-runbar wrap">
                <button className="secondary" onClick={() => setPlaying(!playing)}>
                  {playing ? "Pause" : "Play"}
                </button>
                <div className="ds-segment lab-speeds">
                  {SPEEDS.map((s) => (
                    <button key={s} className={speed === s ? "active" : ""} onClick={() => setSpeed(s)}>
                      {s}×
                    </button>
                  ))}
                </div>
                <span className="muted">{minuteOf(frame)}'</span>
                <span className="muted small lab-num">frame {frame}</span>
              </div>
              <LabStage
                liveMatch={liveMatch}
                trackSource={trackSource}
                frameRef={pos}
                externalDrawRef={stageDrawRef}
                frame2D={current}
                trail2D={trail}
                pitch={[replay.pitch_length, replay.pitch_width]}
                kits={view.kits}
                numbers={numbers}
                names={names}
                overlays={overlays}
                width={stageWidth}
                highlight={highlight}
                onSelectHighlight={setHighlight}
                scene={scene}
                speed={speed}
                playing={playing}
                onStepFrame={handleStepFrame}
                expanded={expanded}
                onToggleExpanded={() => setExpanded((v) => !v)}
                seedLabel={seed}
              />
              <input
                className="lab-scrub"
                type="range"
                min={0}
                max={Math.max(1, total - 1)}
                value={frame}
                onChange={(e) => handleStepFrame(Number(e.target.value))}
              />
              <div className="lab-row wrap">
                {(Object.keys(overlays) as (keyof Overlays)[]).map((k) => (
                  <label key={k} className="lab-check">
                    <input type="checkbox" checked={overlays[k]} onChange={(e) => setOverlays({ ...overlays, [k]: e.target.checked })} />{" "}
                    {k === "lines" ? "Defensive lines" : k === "block" ? "Team block" : k === "trails" ? "Trails" : k === "names" ? "Names" : "Numbers"}
                  </label>
                ))}
              </div>
            </div>
            <aside className="lab-feed">
              <h4>Moments ({view.marks.length})</h4>
              {view.marks.slice(0, 200).map((m, i) => (
                <button key={i} className={`lab-mark ${m.severity}`} onClick={() => jump(m)} title={m.text}>
                  <span className="muted">{m.minute}'</span> {m.label}
                </button>
              ))}
              <h4>Events</h4>
              {view.events
                .map((e) => [e, eventText(e, name)] as const)
                .filter(([, t]) => t)
                .map(([e, t], i) => (
                  <button
                    key={i}
                    className={`lab-event ${e.team === 0 ? "home" : "away"}`}
                    onClick={() => {
                      const f = Math.max(0, e.frame - 50);
                      pos.current = f;
                      setFrame(f);
                      stageDrawRef.current?.();
                      setPlaying(true);
                    }}
                  >
                    <span className="muted">{e.minute}'</span> {t}
                  </button>
                ))}
            </aside>
          </div>
        </>
      )}
      {view && view.players.length > 0 && <PlayerTable rows={view.players} name={name} names={view.names} />}
    </div>
  );
}
