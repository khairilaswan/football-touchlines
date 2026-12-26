// Watching one lab match: from a quarter speed to 256x (thinned frames) and
// Fastest (numbers only), with rewind over what has been played, live
// statistics, bookmarks that can pause the match, and both touchlines.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { Catalogue as TacticsCatalogue, LivePlayer, Shout, SlotPlan } from "../../types";
import Dashboard, { DashConfig } from "./Dashboard";
import { DEFAULT_OVERLAYS, type Overlays } from "./LabPitch";
import LabStage from "./LabStage";
import { labApi } from "./labApi";
import {
  buildLabLiveMatch,
  buildLabLiveMatchFromWatch,
  buildTrackWindow,
  defaultLabScene,
  type LabSceneSettings,
  sceneRebuildKey,
} from "./labScene";
import PlanDialog, { instructionCount, roleWords } from "./PlanDialog";
import SceneBar from "./SceneBar";
import type { Final, LabCatalogue, LabView, Mark, MatchEvent, PeriodMark, Step, Values, WatchStart } from "./labTypes";

export const SPEEDS: (number | "fastest")[] = [0.1, 0.25, 0.5, 1, 2, 4, 8, 16, 32, 64, 128, 256, "fastest"];

const SHOUTS: [Shout, string][] = [
  ["encourage", "Encourage"],
  ["praise", "Praise"],
  ["demand_more", "Demand more"],
  ["fire_up", "Fire up"],
  ["calm_down", "Calm down"],
  ["focus", "Focus"],
  ["rage", "Rage"],
];

export function eventText(e: MatchEvent, name: (id: number) => string): string | null {
  const k = e.kind;
  switch (k.type) {
    case "goal":
      return `Goal: ${name(k.scorer)}${k.penalty ? " (pen)" : ""}${k.own_goal ? " (og)" : ""}${k.assist ? `, assist ${name(k.assist)}` : ""}`;
    case "yellow":
      return `Yellow: ${name(k.player)}`;
    case "red":
      return `Red: ${name(k.player)}`;
    case "injury":
      return `Injury: ${name(k.player)}`;
    case "substitution":
      return `Sub: ${name(k.on)} for ${name(k.off)}`;
    case "half_time":
      return "Half-time";
    case "full_time":
      return "Full-time";
    case "extra_time":
      return "Extra time";
    case "penalties":
      return `Penalties ${k.home}-${k.away}`;
    default:
      return null;
  }
}

export default function WatchPanel({
  lab,
  cat,
  dash,
  onDash,
  onError,
  width,
  tcat,
  scene: externalScene,
  onScene: externalOnScene,
  today,
}: {
  lab: LabView;
  cat: LabCatalogue;
  /** The game's roles, for changing a player's roles and instructions live. */
  tcat: TacticsCatalogue | null;
  dash: DashConfig;
  onDash: (c: DashConfig) => void;
  onError: (e: string | null) => void;
  width: number;
  scene?: LabSceneSettings;
  onScene?: (s: LabSceneSettings) => void;
  today?: string;
}) {
  const [fallbackScene, setFallbackScene] = useState<LabSceneSettings>(() => defaultLabScene(today));
  const scene = externalScene ?? fallbackScene;
  const onScene = externalOnScene ?? setFallbackScene;
  const [start, setStart] = useState<WatchStart | null>(null);
  const [seedText, setSeedText] = useState("");
  const [speed, setSpeed] = useState<number | "fastest">(4);
  const [playing, setPlaying] = useState(false);
  const [expanded, setExpanded] = useState(false);
  const [overlays, setOverlays] = useState<Overlays>(DEFAULT_OVERLAYS);
  const [shown, setShown] = useState(0);
  const [last, setLast] = useState<Step | null>(null);
  const [marks, setMarks] = useState<Mark[]>([]);
  const [events, setEvents] = useState<MatchEvent[]>([]);
  const [periods, setPeriods] = useState<PeriodMark[]>([{ frame: 0, start_minute: 0, length_minutes: 45 }]);
  const [history, setHistory] = useState<Values[]>([]);
  const [paused, setPaused] = useState<Mark | null>(null);
  const [final, setFinal] = useState<Final | null>(null);
  const [highlight, setHighlight] = useState<number | null>(null);
  // Frames received so far, by frame number (thinned at high speeds).
  const buffer = useRef<Map<number, number[]>>(new Map());
  const order = useRef<number[]>([]);
  const pos = useRef(0);
  const fetching = useRef(false);
  const finished = useRef(false);
  const playingRef = useRef(false);
  playingRef.current = playing;
  const speedRef = useRef(speed);
  speedRef.current = speed;

  const name = useCallback((id: number) => start?.players.find((p) => p.id === id)?.short ?? `#${id}`, [start]);

  const take = useCallback(
    (s: Step, fl: number) => {
      for (let i = 0; i < s.frame_numbers.length; i++) {
        const n = s.frame_numbers[i];
        if (!buffer.current.has(n)) {
          buffer.current.set(n, s.frames.slice(i * fl, (i + 1) * fl));
          order.current.push(n);
        }
      }
      if (s.events.length) setEvents((e) => [...e, ...s.events]);
      if (s.marks.length) setMarks((m) => [...m, ...s.marks]);
      if (s.periods.length) {
        setPeriods((prev) => {
          const seen = new Set(prev.map((p) => p.frame));
          const added = s.periods.filter((p) => !seen.has(p.frame));
          return added.length ? [...prev, ...added].sort((a, b) => a.frame - b.frame) : prev;
        });
      }
      if (s.metrics.length) {
        setLast(s);
        setHistory((h) => (h.length > 400 ? [...h.slice(h.length - 400), s.metrics] : [...h, s.metrics]));
      } else {
        setLast((l) => (l ? { ...l, snapshot: s.snapshot, finished: s.finished } : s));
      }
      if (s.paused) {
        setPaused(s.paused);
        setPlaying(false);
        const f = Math.max(0, s.paused.frame - 30);
        pos.current = f;
        setShown(f);
      }
      if (s.finished) finished.current = true;
    },
    [setLast],
  );

  const kickOff = async () => {
    onError(null);
    try {
      const seed = seedText.trim() ? Number(seedText) : null;
      const st = await labApi.liveStart(Number.isFinite(seed as number) ? seed : null);
      buffer.current = new Map();
      order.current = [];
      pos.current = 0;
      finished.current = false;
      setMarks([]);
      setEvents([]);
      setPeriods([{ frame: 0, start_minute: 0, length_minutes: 45 }]);
      setHistory([]);
      setPaused(null);
      setFinal(null);
      setStart(st);
      setSeedText(String(st.seed));
      take(st.first, st.frame_len);
      setShown(0);
      setPlaying(true);
    } catch (e) {
      onError(String(e));
    }
  };

  const fetchMore = useCallback(async () => {
    if (!start || fetching.current || finished.current) return;
    fetching.current = true;
    try {
      const sp = speedRef.current;
      if (sp === "fastest") {
        const s = await labApi.liveStep(300, "none", true);
        take(s, start.frame_len);
        if (s.snapshot) {
          pos.current = s.snapshot.frame;
        }
      } else {
        const seconds = Math.min(600, Math.max(1, sp * 1.5));
        const frames = sp <= 32 ? "all" : (`thin:${Math.ceil(sp / 6)}` as const);
        const s = await labApi.liveStep(seconds, frames, true);
        take(s, start.frame_len);
      }
    } catch (e) {
      onError(String(e));
      setPlaying(false);
    } finally {
      fetching.current = false;
    }
  }, [start, take, onError]);

  // The playback loop.
  useEffect(() => {
    if (!playing || !start) return;
    let raf = 0;
    let prev = performance.now();
    const tick = (now: number) => {
      const dt = Math.min(0.25, (now - prev) / 1000);
      prev = now;
      const sp = speedRef.current;
      const lastFrame = order.current.length ? order.current[order.current.length - 1] : 0;
      if (sp === "fastest") {
        fetchMore();
        setShown(lastFrame);
      } else {
        const want = pos.current + start.fps * sp * dt;
        pos.current = Math.min(want, lastFrame);
        if (lastFrame - pos.current < start.fps * sp * 1.5) fetchMore();
        setShown(Math.floor(pos.current));
        if (finished.current && pos.current >= lastFrame) setPlaying(false);
      }
      if (finished.current && sp === "fastest") setPlaying(false);
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [playing, start, fetchMore]);

  // Spacebar toggles pause/play in Match Lab watch view.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.code !== "Space" && e.key !== " ") return;
      if (e.ctrlKey || e.metaKey || e.altKey) return;
      const el = document.activeElement as HTMLElement | null;
      if (el && (el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.tagName === "SELECT" || el.isContentEditable)) return;
      if (!start) return;
      e.preventDefault();
      setPlaying((p) => !p);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [start]);

  // The frame on show: the nearest received one at or before the position.
  const frame = useMemo(() => {
    if (!order.current.length) return null;
    const o = order.current;
    let lo = 0,
      hi = o.length - 1,
      best = o[0];
    while (lo <= hi) {
      const mid = (lo + hi) >> 1;
      if (o[mid] <= shown) {
        best = o[mid];
        lo = mid + 1;
      } else hi = mid - 1;
    }
    return buffer.current.get(best) ?? null;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [shown, last]);
  const trail = useMemo(() => {
    if (!overlays.trails || !order.current.length) return undefined;
    const out: number[][] = [];
    for (let k = shown - 30; k <= shown; k += 2) {
      const f = buffer.current.get(k);
      if (f) out.push(f);
    }
    return out;
  }, [overlays.trails, shown]);

  const numbers = useMemo(() => {
    if (!start || !last) return undefined;
    const bySlot: (number | null)[] = Array(22).fill(null);
    for (const p of last.snapshot.players) if (p.slot !== null && p.on_pitch) bySlot[p.team * 11 + p.slot] = p.number;
    return bySlot;
  }, [start, last]);
  const names = useMemo(() => {
    if (!start || !last) return undefined;
    const bySlot: (string | null)[] = Array(22).fill(null);
    for (const p of last.snapshot.players) if (p.slot !== null && p.on_pitch) bySlot[p.team * 11 + p.slot] = name(p.id);
    return bySlot;
  }, [start, last, name]);

  const finishNow = async () => {
    setPlaying(false);
    try {
      setFinal(await labApi.liveFinish(true));
      finished.current = true;
    } catch (e) {
      onError(String(e));
    }
  };

  const command = async (team: number, cmd: Parameters<typeof labApi.liveCommand>[1]) => {
    try {
      const snap = await labApi.liveCommand(team, cmd);
      setLast((l) => (l ? { ...l, snapshot: snap } : l));
    } catch (e) {
      onError(String(e));
    }
  };

  const snap = last?.snapshot;
  const jump = (m: Mark) => {
    setPlaying(false);
    const f = Math.max(0, m.frame - 30);
    pos.current = f;
    setShown(f);
    const p = m.player != null ? snap?.players.find((x) => x.id === m.player) : undefined;
    setHighlight(p && p.slot !== null ? p.team * 11 + p.slot : null);
  };
  const lastFrame = order.current.length ? order.current[order.current.length - 1] : 0;
  const minuteAt = (f: number) => (start ? Math.floor(f / start.fps / 60) : 0);
  const kits = start?.kits ?? [
    [lab.sides[0]?.kit[0] ?? "#c33", lab.sides[0]?.kit[1] ?? "#fff"],
    [lab.sides[1]?.kit[0] ?? "#33c", lab.sides[1]?.kit[1] ?? "#fff"],
  ];
  const matchNames: [string, string] = start?.names ?? [lab.sides[0]?.name ?? "Home", lab.sides[1]?.name ?? "Away"];
  const activePitch: [number, number] = start?.pitch ?? [lab.setup.conditions.pitch_length, lab.setup.conditions.pitch_width];
  const effectiveWeather = scene.weatherOverride === "match" ? lab.setup.conditions.weather : scene.weatherOverride;
  const sceneKey = sceneRebuildKey(scene, effectiveWeather, activePitch[0], activePitch[1]);
  const stageWidth = expanded ? Math.max(360, width) : Math.min(Math.max(360, width - 300), 980);

  const liveMatch = useMemo(() => {
    if (start) return buildLabLiveMatchFromWatch(start, lab, scene);
    const previewRoster = [0, 1].flatMap((team) => {
      const side = lab.sides[team];
      if (!side) return [];
      const ids = [...side.lineup.filter((x): x is number => x != null), ...side.bench];
      return ids.map((id, idx) => {
        const p = side.players.find((q) => q.id === id);
        return {
          id,
          team,
          number: idx + 1,
          name: p?.name ?? `Player ${idx + 1}`,
          short: p?.name?.split(" ").pop() ?? `P${idx + 1}`,
          position: (p?.position ?? (idx === 0 ? "GK" : "CM")) as WatchStart["players"][number]["position"],
        };
      });
    });
    const previewSlots = [
      ...(lab.sides[0]?.lineup.map((id, i) => id ?? 1000 + i) ?? Array.from({ length: 11 }, (_, i) => 1000 + i)),
      ...(lab.sides[1]?.lineup.map((id, i) => id ?? 2000 + i) ?? Array.from({ length: 11 }, (_, i) => 2000 + i)),
    ];
    return buildLabLiveMatch({
      names: matchNames,
      kits: kits as [[string, string], [string, string]],
      pitch: activePitch,
      fps: 10,
      frameLen: 47,
      slots: previewSlots,
      roster: previewRoster,
      conditions: lab.setup.conditions,
      scene,
      lab,
    });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [start, sceneKey, matchNames[0], matchNames[1], kits[0][0], kits[1][0]]);

  const trackSource = useMemo(() => {
    if (!start || !order.current.length) return null;
    const win = buildTrackWindow(buffer.current, order.current, shown, start.frame_len, 40);
    if (!win) return null;
    return {
      data: win.data,
      offset: win.offset,
      frame: shown,
      maxFrame: lastFrame,
      periods,
      events,
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [start, shown, last, lastFrame, periods, events]);

  const handleStepFrame = useCallback((nextFrame: number) => {
    setPlaying(false);
    pos.current = nextFrame;
    setShown(nextFrame);
  }, []);

  return (
    <div className="lab-watch">
      <div className="lab-runbar wrap">
        <button onClick={kickOff}>{start ? "New match" : "Kick off"}</button>
        <label className="lab-inline" title="The same seed plays the same match every time">
          Seed
          <input value={seedText} placeholder="random" onChange={(e) => setSeedText(e.target.value.replace(/[^0-9]/g, ""))} style={{ width: 110 }} />
        </label>
        <button className="secondary" disabled={!start || (finished.current && shown >= lastFrame)} onClick={() => setPlaying(!playing)}>
          {playing ? "Pause" : "Play"}
        </button>
        <div className="ds-segment lab-speeds">
          {SPEEDS.map((s) => (
            <button key={String(s)} className={speed === s ? "active" : ""} onClick={() => setSpeed(s)} title={s === "fastest" ? "Numbers only: no pitch" : s >= 16 ? "Thinned frames (2D preview while playing)" : ""}>
              {s === "fastest" ? "Fastest" : `${s}×`}
            </button>
          ))}
        </div>
        <button className="secondary small" disabled={!start || finished.current} onClick={finishNow}>
          Play to the end
        </button>
      </div>
      <SceneBar scene={scene} onChange={onScene} compact today={today} />
      {paused && (
        <div className="lab-paused">
          Paused at {paused.minute}': <strong>{paused.label}</strong> {paused.text}
          <button className="link small" onClick={() => (setPaused(null), setPlaying(true))}>
            Carry on
          </button>
        </div>
      )}
      <div className={`lab-stage${expanded ? " expanded" : ""}`}>
        <div>
          <div className="lab-scoreline">
            <span className="lab-kit small" style={{ background: scene.kitOverrideHome || kits[0][0], borderColor: kits[0][1] }} />
            <strong>{matchNames[0]}</strong>
            <span className="lab-score">
              {snap ? `${snap.score[0]} – ${snap.score[1]}` : "– –"}
            </span>
            <strong>{matchNames[1]}</strong>
            <span className="lab-kit small" style={{ background: scene.kitOverrideAway || kits[1][0], borderColor: kits[1][1] }} />
            <span className="muted">{snap ? `${minuteAt(shown)}'` : ""}</span>
            {start && <span className="muted small lab-num">frame {shown}</span>}
            {speed !== "fastest" && start && shown < lastFrame - 5 && <span className="muted small">rewound: {minuteAt(lastFrame)}' played</span>}
          </div>
          {speed === "fastest" && playing ? (
            <div className="lab-fastest" style={{ width: stageWidth, height: stageWidth * 0.62 }}>
              <strong>Fastest</strong>
              <span className="muted">{snap ? `${snap.minute}'` : ""} Only the numbers move at this speed.</span>
            </div>
          ) : (
            <LabStage
              liveMatch={liveMatch}
              trackSource={trackSource}
              frame2D={frame}
              trail2D={trail}
              pitch={activePitch}
              kits={kits as [[string, string], [string, string]]}
              numbers={numbers}
              names={names}
              overlays={overlays}
              width={stageWidth}
              highlight={highlight}
              onSelectHighlight={setHighlight}
              scene={scene}
              speed={speed}
              playing={playing}
              onStepFrame={start ? handleStepFrame : undefined}
              expanded={expanded}
              onToggleExpanded={() => setExpanded((v) => !v)}
              seedLabel={start?.seed ?? "preview"}
            />
          )}
          {start && (
            <input
              className="lab-scrub"
              type="range"
              min={0}
              max={Math.max(1, lastFrame)}
              value={Math.min(shown, lastFrame)}
              onChange={(e) => {
                setPlaying(false);
                pos.current = Number(e.target.value);
                setShown(Number(e.target.value));
              }}
            />
          )}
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
          <h4>Moments</h4>
          {marks.length === 0 && <p className="muted small">Bookmarks and anything the detector finds show here.</p>}
          {marks
            .slice()
            .reverse()
            .slice(0, 80)
            .map((m, i) => (
              <button key={i} className={`lab-mark ${m.severity}`} onClick={() => jump(m)} title={m.text}>
                <span className="muted">{m.minute}'</span> {m.label}
              </button>
            ))}
          <h4>Events</h4>
          {events
            .map((e) => [e, eventText(e, name)] as const)
            .filter(([, t]) => t)
            .reverse()
            .slice(0, 60)
            .map(([e, t], i) => (
              <button key={i} className={`lab-event ${e.team === 0 ? "home" : "away"}`} onClick={() => (setPlaying(false), (pos.current = e.frame), setShown(e.frame))}>
                <span className="muted">{e.minute}'</span> {t}
              </button>
            ))}
        </aside>
      </div>

      {start && snap && (
        <div className="lab-touchlines">
          {[0, 1].map((t) => {
            const mine = snap.players.filter((p) => p.team === t);
            const on = mine.filter((p) => p.on_pitch);
            const off = start.players.filter((p) => p.team === t && !mine.some((q) => q.id === p.id && (q.on_pitch || q.minutes > 0)));
            return (
              <Touchline
                key={t}
                title={matchNames[t]}
                ai={t === 0 ? lab.setup.home.ai : lab.setup.away.ai}
                on={on.map((p) => ({ id: p.id, label: `${p.number} ${name(p.id)} (${Math.round(p.fitness * 100)}%)` }))}
                bench={off.map((p) => ({ id: p.id, label: `${p.number} ${p.short}` }))}
                mentality={snap.instructions[t].mentality}
                players={on}
                name={name}
                tcat={tcat}
                onPlan={(player, plan) => command(t, { type: "plan", player, plan })}
                onSub={(offId, onId) => command(t, { type: "substitute", off: offId, on: onId })}
                onShout={(s) => command(t, { type: "shout", shout: s, team_talk: false })}
                onMentality={(v) => command(t, { type: "instructions", instructions: { ...snap.instructions[t], mentality: v } })}
              />
            );
          })}
        </div>
      )}

      <Dashboard defs={cat.metrics} values={final?.metrics ?? last?.metrics} history={history} config={dash} onConfig={onDash} names={matchNames} />

      {last && last.players.length > 0 && <PlayerTable rows={final?.players ?? last.players} name={name} names={matchNames} />}
    </div>
  );
}

function Touchline({
  title,
  ai,
  on,
  bench,
  mentality,
  players,
  name,
  tcat,
  onPlan,
  onSub,
  onShout,
  onMentality,
}: {
  title: string;
  ai: boolean;
  on: { id: number; label: string }[];
  bench: { id: number; label: string }[];
  mentality: number;
  /** The side's players on the pitch now. */
  players: LivePlayer[];
  name: (id: number) => string;
  tcat: TacticsCatalogue | null;
  onPlan: (player: number, plan: SlotPlan) => void;
  onSub: (off: number, on: number) => void;
  onShout: (s: Shout) => void;
  onMentality: (v: number) => void;
}) {
  const [off, setOff] = useState<number | "">("");
  const [inn, setInn] = useState<number | "">("");
  const [m, setM] = useState(mentality);
  const [planFor, setPlanFor] = useState<number | null>(null);
  useEffect(() => setM(mentality), [mentality]);
  const planPlayer = planFor !== null ? players.find((p) => p.id === planFor) : undefined;
  return (
    <div className="lab-touchline">
      <h4>
        {title} <small className="muted">{ai ? "AI manager on" : "you run it"}</small>
      </h4>
      <div className="lab-row wrap">
        <select value={off} onChange={(e) => setOff(e.target.value ? Number(e.target.value) : "")}>
          <option value="">Off…</option>
          {on.map((p) => (
            <option key={p.id} value={p.id}>
              {p.label}
            </option>
          ))}
        </select>
        <select value={inn} onChange={(e) => setInn(e.target.value ? Number(e.target.value) : "")}>
          <option value="">On…</option>
          {bench.map((p) => (
            <option key={p.id} value={p.id}>
              {p.label}
            </option>
          ))}
        </select>
        <button className="secondary small" disabled={off === "" || inn === ""} onClick={() => off !== "" && inn !== "" && (onSub(off, inn), setOff(""), setInn(""))}>
          Substitute
        </button>
      </div>
      <div className="lab-row wrap">
        {SHOUTS.map(([s, l]) => (
          <button key={s} className="secondary small" onClick={() => onShout(s)}>
            {l}
          </button>
        ))}
      </div>
      {tcat && (
        <div className="lab-row wrap">
          <select value="" onChange={(e) => e.target.value && setPlanFor(Number(e.target.value))} title="Change a player's roles with and without the ball, and his player instructions">
            <option value="">Roles and instructions…</option>
            {players.map((p) => {
              const plan = planOf(p);
              const n = instructionCount(plan);
              return (
                <option key={p.id} value={p.id}>
                  {p.position} {name(p.id)}: {roleWords(plan, tcat)}
                  {n > 0 ? ` (${n} PI)` : ""}
                </option>
              );
            })}
          </select>
        </div>
      )}
      {planPlayer && tcat && (
        <PlanDialog
          title={`${title}: ${planPlayer.position} ${name(planPlayer.id)}, roles and player instructions`}
          plan={planOf(planPlayer)}
          tcat={tcat}
          slot={planPlayer.ip_slot}
          oopPosition={planPlayer.oop_slot.position}
          applyLabel={`Apply to ${name(planPlayer.id)}`}
          onApply={(plan) => onPlan(planPlayer.id, plan)}
          onClose={() => setPlanFor(null)}
        />
      )}
      <label className="lab-slider">
        <span>Mentality</span>
        <input type="range" min={0} max={100} value={m} onChange={(e) => setM(Number(e.target.value))} onMouseUp={() => m !== mentality && onMentality(m)} onKeyUp={() => m !== mentality && onMentality(m)} />
        <span className="lab-slider-value">{m}</span>
      </label>
    </div>
  );
}

/** A live player's roles and instructions, as a slot plan (as the game's touchline reads them). */
const planOf = (p: LivePlayer): SlotPlan => ({ role: p.role, oop_role: p.oop_role, instructions: p.instructions });

export function PlayerTable({ rows, name, names }: { rows: Step["players"]; name: (id: number) => string; names: [string, string] }) {
  const cols: [string, string, number][] = [
    ["minutes", "Min", 0],
    ["rating", "Rating", 1],
    ["goals", "G", 0],
    ["assists", "A", 0],
    ["shots", "Sh", 0],
    ["xg", "xG", 2],
    ["passes", "Pass", 0],
    ["pass_pct", "Pass %", 0],
    ["key_passes", "KP", 0],
    ["dribbles", "Drb", 0],
    ["tackles", "Tkl", 0],
    ["interceptions", "Int", 0],
    ["distance_km", "km", 1],
  ];
  return (
    <div className="lab-players">
      {[0, 1].map((t) => (
        <table key={t} className="lab-table">
          <thead>
            <tr>
              <th>{names[t]}</th>
              {cols.map(([, l]) => (
                <th key={l}>{l}</th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rows
              .filter((r) => r.team === t)
              .map((r) => (
                <tr key={r.id} className={r.on_pitch ? "" : "muted"}>
                  <td>
                    {r.number} {name(r.id)} <small className="muted">{r.position}</small>
                  </td>
                  {cols.map(([k, , dp]) => (
                    <td key={k}>{typeof r[k] === "number" ? (r[k] as number).toFixed(dp) : ""}</td>
                  ))}
                </tr>
              ))}
          </tbody>
        </table>
      ))}
    </div>
  );
}
