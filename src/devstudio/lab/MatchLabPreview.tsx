// Standalone browser preview for DevStudio > Match Lab (activated via ?match-lab=1)
// using the exact SceneBar, LabStage (2D + all 22 3D cameras), overlays, and frame stepping
// over a deterministic synthetic Chelsea vs Arsenal match track.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { MatchEvent, PeriodMark } from "../../types";
import "../devstudio.css";
import { DEFAULT_OVERLAYS, type Overlays } from "./LabPitch";
import LabStage from "./LabStage";
import {
  buildLabLiveMatch,
  defaultLabScene,
  type LabSceneSettings,
  loadLabScene,
  saveLabScene,
  sceneRebuildKey,
} from "./labScene";
import type { SlotPlayer } from "./labTypes";
import SceneBar from "./SceneBar";
import { SPEEDS } from "./WatchPanel";
import "./lab.css";

const L = 105;
const W = 68;
const FL = 47;
const FPS = 10;
const TOTAL_FRAMES = 600;

function buildSyntheticTrack(): Int16Array {
  const data = new Int16Array(TOTAL_FRAMES * FL);
  const homeBase: [number, number][] = [
    [6, 34], [25, 56], [22, 42], [22, 26], [25, 12],
    [40, 34], [48, 46], [48, 22], [68, 55], [73, 34], [68, 13],
  ];
  const awayBase: [number, number][] = [
    [99, 34], [80, 12], [83, 26], [83, 42], [80, 56],
    [65, 34], [57, 22], [57, 46], [37, 13], [32, 34], [37, 55],
  ];
  for (let f = 0; f < TOTAL_FRAMES; f++) {
    const t = f / FPS;
    const bx = L * 0.5 + Math.sin(t * 0.48) * 30;
    const by = W * 0.5 + Math.cos(t * 0.72) * 17;
    const bz = Math.max(0, Math.sin(t * 1.35) * 1.9);
    const off = f * FL;
    data[off] = Math.round(bx * 10);
    data[off + 1] = Math.round(by * 10);
    data[off + 2] = Math.round(bz * 10);
    for (let i = 0; i < 22; i++) {
      const base = i < 11 ? homeBase[i] : awayBase[i - 11];
      const sx = (bx - L * 0.5) * (i % 11 === 0 ? 0.08 : 0.32);
      const sy = (by - W * 0.5) * (i % 11 === 0 ? 0.14 : 0.26);
      const px = Math.max(2, Math.min(L - 2, base[0] + sx + Math.sin(t * 0.85 + i) * 2.1));
      const py = Math.max(2, Math.min(W - 2, base[1] + sy + Math.cos(t * 0.75 + i) * 1.7));
      data[off + 3 + i * 2] = Math.round(px * 10);
      data[off + 4 + i * 2] = Math.round(py * 10);
    }
  }
  return data;
}

const HOME_NAMES = [
  ["Sanchez", "GK"], ["Gusto", "RB"], ["Fofana", "CB"], ["Colwill", "CB"], ["Cucurella", "LB"],
  ["Caicedo", "DM"], ["Enzo", "CM"], ["Palmer", "AM"], ["Neto", "RW"], ["Jackson", "ST"], ["Sancho", "LW"],
] as const;

const AWAY_NAMES = [
  ["Raya", "GK"], ["White", "RB"], ["Saliba", "CB"], ["Gabriel", "CB"], ["Timber", "LB"],
  ["Rice", "DM"], ["Odegaard", "CM"], ["Merino", "CM"], ["Saka", "RW"], ["Havertz", "ST"], ["Martinelli", "LW"],
] as const;

const ROSTER: SlotPlayer[] = [
  ...HOME_NAMES.map(([short, pos], idx) => ({
    id: 100 + idx,
    team: 0,
    number: idx + 1,
    name: short,
    short,
    position: pos as SlotPlayer["position"],
  })),
  ...AWAY_NAMES.map(([short, pos], idx) => ({
    id: 200 + idx,
    team: 1,
    number: idx + 1,
    name: short,
    short,
    position: pos as SlotPlayer["position"],
  })),
];

const SLOTS = ROSTER.map((p) => p.id);
const KITS: [[string, string], [string, string]] = [
  ["#034694", "#ffffff"],
  ["#ef0107", "#ffffff"],
];
const PERIODS: PeriodMark[] = [{ frame: 0, start_minute: 0, length_minutes: 45 }];
const EVENTS: MatchEvent[] = [{ frame: 0, team: 0, minute: 0, stoppage: 0, kind: { type: "kickoff" } }];

export default function MatchLabPreview() {
  const trackData = useMemo(() => buildSyntheticTrack(), []);
  const [scene, setScene] = useState<LabSceneSettings>(() => loadLabScene("2026-10-18"));
  const [speed, setSpeed] = useState<number | "fastest">(1);
  const [playing, setPlaying] = useState(false);
  const [expanded, setExpanded] = useState(false);
  const [shown, setShown] = useState(40);
  const [overlays, setOverlays] = useState<Overlays>(DEFAULT_OVERLAYS);
  const [highlight, setHighlight] = useState<number | null>(null);
  const [width, setWidth] = useState(1180);
  const rootRef = useRef<HTMLDivElement>(null);
  const posRef = useRef(40);

  useEffect(() => {
    const el = rootRef.current;
    if (!el) return;
    const ro = new ResizeObserver(([entry]) => setWidth(Math.max(480, Math.floor(entry.contentRect.width))));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const onScene = useCallback((next: LabSceneSettings) => {
    setScene(next);
    saveLabScene(next);
  }, []);

  useEffect(() => {
    if (!playing) return;
    let id = 0;
    let timer = 0;
    let last = performance.now();
    const tick = (now: number) => {
      const dt = Math.min(0.1, (now - last) / 1000);
      last = now;
      const mult = speed === "fastest" ? 12 : speed;
      posRef.current = (posRef.current + dt * FPS * mult) % (TOTAL_FRAMES - 1);
      setShown(Math.floor(posRef.current));
      timer = window.setTimeout(() => {
        id = requestAnimationFrame(tick);
      }, 80);
    };
    id = requestAnimationFrame(tick);
    return () => {
      cancelAnimationFrame(id);
      window.clearTimeout(timer);
    };
  }, [playing, speed]);

  const effectiveWeather = scene.weatherOverride === "match" ? "clear" : scene.weatherOverride;
  const sceneKey = sceneRebuildKey(scene, effectiveWeather, L, W);

  const liveMatch = useMemo(
    () =>
      buildLabLiveMatch({
        names: ["Chelsea", "Arsenal"],
        shortNames: ["CHE", "ARS"],
        kits: KITS,
        pitch: [L, W],
        fps: FPS,
        frameLen: FL,
        slots: SLOTS,
        roster: ROSTER,
        conditions: { weather: "clear", pitch: 85, temperature: 14, home_advantage: true },
        scene,
      }),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [sceneKey],
  );

  const frame2D = useMemo(
    () => Array.from(trackData.subarray(shown * FL, (shown + 1) * FL)),
    [trackData, shown],
  );

  const trail2D = useMemo(() => {
    if (!overlays.trails) return undefined;
    const out: number[][] = [];
    for (let k = Math.max(0, shown - 30); k <= shown; k += 2) {
      out.push(Array.from(trackData.subarray(k * FL, (k + 1) * FL)));
    }
    return out;
  }, [overlays.trails, shown, trackData]);

  const trackSource = useMemo(
    () => ({
      data: trackData,
      offset: 0,
      frame: shown,
      maxFrame: TOTAL_FRAMES - 1,
      periods: PERIODS,
      events: EVENTS,
    }),
    [trackData, shown],
  );

  const handleStepFrame = useCallback((next: number) => {
    setPlaying(false);
    posRef.current = next;
    setShown(next);
  }, []);

  const stageWidth = expanded ? Math.max(480, width) : Math.min(Math.max(480, width - 300), 980);
  const numbers = useMemo(() => ROSTER.map((p) => p.number), []);
  const names = useMemo(() => ROSTER.map((p) => p.short), []);

  return (
    <div style={{ minHeight: "100vh", padding: "16px 22px", background: "var(--bg, #09121e)", color: "var(--text, #e8eef7)" }}>
      <div className="lab-page" ref={rootRef} style={{ maxWidth: 1380, margin: "0 auto" }}>
        <div className="ds-status lab-head" role="status">
          <span>
            <strong>Match lab</strong> · Chelsea vs Arsenal
          </span>
          <span className="ds-status-fill" />
          <button
            type="button"
            className="secondary small"
            onClick={() => onScene(defaultLabScene("2026-10-18"))}
          >
            Reset scene
          </button>
        </div>

        <div className="lab-watch">
          <div className="lab-runbar wrap">
            <button type="button" onClick={() => handleStepFrame(0)}>
              New match
            </button>
            <button type="button" className="secondary" onClick={() => setPlaying((p) => !p)}>
              {playing ? "Pause" : "Play"}
            </button>
            <div className="ds-segment lab-speeds">
              {SPEEDS.map((s) => (
                <button
                  key={String(s)}
                  type="button"
                  className={speed === s ? "active" : ""}
                  onClick={() => setSpeed(s)}
                >
                  {s === "fastest" ? "Fastest" : `${s}×`}
                </button>
              ))}
            </div>
          </div>

          <SceneBar scene={scene} onChange={onScene} compact today="2026-10-18" />

          <div className={`lab-stage${expanded ? " expanded" : ""}`}>
            <div>
              <div className="lab-scoreline">
                <span className="lab-kit small" style={{ background: scene.kitOverrideHome || KITS[0][0], borderColor: KITS[0][1] }} />
                <strong>Chelsea</strong>
                <span className="lab-score">1 – 0</span>
                <strong>Arsenal</strong>
                <span className="lab-kit small" style={{ background: scene.kitOverrideAway || KITS[1][0], borderColor: KITS[1][1] }} />
                <span className="muted">{Math.floor(shown / FPS / 60)}'</span>
                <span className="muted small lab-num" data-testid="lab-frame-counter">
                  frame {shown}
                </span>
              </div>

              <LabStage
                liveMatch={liveMatch}
                trackSource={trackSource}
                frame2D={frame2D}
                trail2D={trail2D}
                pitch={[L, W]}
                kits={KITS}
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
                seedLabel={42}
              />

              <input
                className="lab-scrub"
                type="range"
                aria-label="Match timeline"
                min={0}
                max={TOTAL_FRAMES - 1}
                value={shown}
                onChange={(e) => handleStepFrame(Number(e.target.value))}
              />
              <div className="lab-row wrap">
                {(Object.keys(overlays) as (keyof Overlays)[]).map((k) => (
                  <label key={k} className="lab-check">
                    <input
                      type="checkbox"
                      checked={overlays[k]}
                      onChange={(e) => setOverlays({ ...overlays, [k]: e.target.checked })}
                    />{" "}
                    {k === "lines" ? "Defensive lines" : k === "block" ? "Team block" : k === "trails" ? "Trails" : k === "names" ? "Names" : "Numbers"}
                  </label>
                ))}
              </div>
            </div>

            <aside className="lab-feed">
              <h4>Moments</h4>
              <button type="button" className="lab-mark info" onClick={() => (handleStepFrame(120), setHighlight(7))}>
                <span className="muted">12'</span> Through ball · Palmer
              </button>
              <button type="button" className="lab-mark info" onClick={() => (handleStepFrame(260), setHighlight(19))}>
                <span className="muted">26'</span> Shot on target · Saka
              </button>
              <h4>Events</h4>
              <button type="button" className="lab-event home" onClick={() => handleStepFrame(150)}>
                <span className="muted">15'</span> Goal: Palmer, assist Enzo
              </button>
            </aside>
          </div>
        </div>
      </div>
    </div>
  );
}
