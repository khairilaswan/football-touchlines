// DevStudio > Match lab: any two sides (clubs, hand-picked squads or
// made-up ones) with their tactics, line-ups and attributes to 200%, the
// conditions and the engine's numbers, then one match watched at any speed
// or hundreds run for the numbers, with replays, a dashboard of your own,
// saved settings and a careful way to take what you find into the game.
import { useCallback, useEffect, useRef, useState } from "react";
import { api } from "../../api";
import type { Catalogue as TacticsCatalogue, SaveInfo } from "../../types";
import type { Studio } from "../types";
import { DashConfig, defaultDash, saveDash } from "./Dashboard";
import { labApi } from "./labApi";
import { loadLabScene, saveLabScene, type LabSceneSettings } from "./labScene";
import type { LabCatalogue, LabView, LoadResult, RunSpec, Setup } from "./labTypes";
import LibraryPanel from "./LibraryPanel";
import RunPanel, { Remembered } from "./RunPanel";
import SetupDrawer from "./SetupDrawer";
import SidePanel from "./SidePanel";
import WatchPanel from "./WatchPanel";
import "./lab.css";

type Tab = "watch" | "runs" | "setup" | "library";

const REMEMBER_KEY = "fsw.lab.remembered";

function loadRemembered(): Remembered[] {
  try {
    const raw = localStorage.getItem(REMEMBER_KEY);
    const r = raw ? (JSON.parse(raw) as Remembered[]) : [];
    return Array.isArray(r) ? r : [];
  } catch {
    return [];
  }
}

function isView(v: unknown): v is LabView {
  return !!v && typeof v === "object" && "setup" in v && "sides" in v && "source" in v;
}

function useWidth<T extends HTMLElement>() {
  const ref = useRef<T>(null);
  const [w, setW] = useState(900);
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const ro = new ResizeObserver(([e]) => setW(Math.max(320, Math.floor(e.contentRect.width))));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  return [ref, w] as const;
}

export default function MatchLab({ studio, onStudioChanged, today }: { studio: Studio; onStudioChanged: () => void; today?: string }) {
  const [cat, setCat] = useState<LabCatalogue | null>(null);
  const [tcat, setTcat] = useState<TacticsCatalogue | null>(null);
  const [lab, setLab] = useState<LabView | null>(null);
  const [checked, setChecked] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [tab, setTab] = useState<Tab>("watch");
  const [dash, setDash] = useState<DashConfig | null>(null);
  const [scene, setScene] = useState<LabSceneSettings>(() => loadLabScene(today));
  const [remembered, setRemembered] = useState<Remembered[]>(loadRemembered);
  const [runSpec, setRunSpec] = useState<Partial<RunSpec> | null>(null);
  const [busy, setBusy] = useState(false);
  const [ref, width] = useWidth<HTMLDivElement>();

  useEffect(() => {
    labApi
      .catalogue()
      .then((c) => {
        setCat(c);
        setDash(defaultDash(c.metrics));
      })
      .catch((e) => setError(String(e)));
    api
      .tacticsCatalogue()
      .then(setTcat)
      .catch(() => setTcat(null));
    labApi
      .view()
      .then(setLab)
      .catch(() => setLab(null))
      .finally(() => setChecked(true));
  }, []);

  const run = useCallback(async <T,>(p: Promise<T>): Promise<T | undefined> => {
    setBusy(true);
    try {
      const v = await p;
      if (isView(v)) setLab(v);
      setError(null);
      return v;
    } catch (e) {
      setError(String(e));
      return undefined;
    } finally {
      setBusy(false);
    }
  }, []);

  const onDash = useCallback((c: DashConfig) => {
    setDash(c);
    saveDash(c);
  }, []);
  const onScene = useCallback((s: LabSceneSettings) => {
    setScene(s);
    saveLabScene(s);
  }, []);
  const onError = useCallback((e: string | null) => setError(e), []);

  const remember = () => {
    if (!lab) return;
    const name = `${lab.sides[0]?.name ?? "Home"} v ${lab.sides[1]?.name ?? "Away"} (${new Date().toLocaleTimeString()})`;
    const next = [{ name, setup: lab.setup as Setup }, ...remembered].slice(0, 12);
    setRemembered(next);
    try {
      localStorage.setItem(REMEMBER_KEY, JSON.stringify(next));
    } catch {
      /* too big to keep: it stays for this session */
    }
  };

  const onLoaded = (r: LoadResult) => {
    if (r.run && typeof r.run === "object") setRunSpec(r.run as Partial<RunSpec>);
    const d = r.dashboard as DashConfig | null;
    if (d && Array.isArray(d.layouts) && d.layouts.length) onDash(d);
  };

  if (!cat || !dash || !checked) return <div className="lab-page">{error ? <p className="error">{error}</p> : <p className="muted">Opening the Match lab…</p>}</div>;

  if (!lab) return <Opener run={run} error={error} />;

  return (
    <div className="lab-page" ref={ref}>
      <div className="ds-status lab-head" role="status">
        <span>
          <strong>Match lab</strong> · {lab.source.label}
        </span>
        {lab.differs_from_game > 0 && <span className="ds-changed-text small">{lab.differs_from_game} engine number(s) differ from the game</span>}
        {lab.setup.switches.length > 0 && <span className="ds-changed-text small">{lab.setup.switches.length} system(s) switched off</span>}
        <span className="ds-status-fill" />
        {busy && <span className="muted small">Working…</span>}
        {error && <span className="error small">{error}</span>}
        <button className="secondary small" onClick={() => run(labApi.swap())} title="Home becomes away">
          Swap sides
        </button>
        <button className="secondary small" onClick={remember} title="Keep this whole set-up to test against later (A/B)">
          Remember set-up
        </button>
        <button className="link small" onClick={() => run(labApi.close()).then(() => setLab(null))}>
          Open another world…
        </button>
      </div>
      {lab.problems.length > 0 && (
        <ul className="lab-notes small">
          {lab.problems.map((p, i) => (
            <li key={i}>{p}</li>
          ))}
        </ul>
      )}

      <div className="lab-sides">
        {([0, 1] as const).map((t) => (
          <SidePanel key={t} team={t} side={t === 0 ? lab.setup.home : lab.setup.away} view={lab.sides[t]} cat={cat} tcat={tcat} run={run} />
        ))}
      </div>

      <div className="ds-segment lab-tabs">
        {(
          [
            ["watch", "Watch a match"],
            ["runs", lab.running ? "Runs (running)" : "Runs"],
            ["setup", "Conditions and engine"],
            ["library", "Library and game"],
          ] as [Tab, string][]
        ).map(([k, l]) => (
          <button key={k} className={tab === k ? "active" : ""} onClick={() => setTab(k)}>
            {l}
          </button>
        ))}
      </div>

      <div hidden={tab !== "watch"}>
        <WatchPanel
          lab={lab}
          cat={cat}
          dash={dash}
          onDash={onDash}
          onError={onError}
          width={width}
          tcat={tcat}
          scene={scene}
          onScene={onScene}
          today={today}
        />
      </div>
      <div hidden={tab !== "runs"}>
        <RunPanel
          lab={lab}
          cat={cat}
          knobs={studio.knobs}
          remembered={remembered}
          dash={dash}
          onDash={onDash}
          onError={onError}
          width={width}
          runSpec={runSpec}
          scene={scene}
          onScene={onScene}
          today={today}
        />
      </div>
      {tab === "setup" && <SetupDrawer lab={lab} cat={cat} knobs={studio.knobs} onView={setLab} onError={onError} scene={scene} onScene={onScene} today={today} />}
      {tab === "library" && (
        <LibraryPanel
          lab={lab}
          onView={setLab}
          onLoaded={onLoaded}
          onError={onError}
          today={today}
          run={runSpec}
          dashboard={dash}
          onGameChanged={onStudioChanged}
        />
      )}
      <RunSpecSync onSpec={setRunSpec} active={tab === "library"} />
    </div>
  );
}

/** Picks up the latest run's settings when the library opens, so a save keeps them. */
function RunSpecSync({ onSpec, active }: { onSpec: (s: Partial<RunSpec>) => void; active: boolean }) {
  useEffect(() => {
    if (!active) return;
    labApi
      .runSpec()
      .then((s) => s && onSpec(s))
      .catch(() => undefined);
  }, [active, onSpec]);
  return null;
}

function Opener({ run, error }: { run: <T>(p: Promise<T>) => Promise<T | undefined>; error: string | null }) {
  const [saves, setSaves] = useState<SaveInfo[]>([]);
  const [seed, setSeed] = useState(7);
  useEffect(() => {
    api
      .listSaves()
      .then(setSaves)
      .catch(() => setSaves([]));
  }, []);
  return (
    <div className="lab-page">
      <div className="lab-opener ds-card">
        <h2>Match lab</h2>
        <p className="muted">
          Pick any two teams or build your own, change their tactics, line-ups and attributes (up to 200%), set the pitch, weather and referee, and change the engine's numbers. Then watch one match at any
          speed, or run hundreds for the numbers. Nothing changes in your game unless you take it across from the Library.
        </p>
        {error && <p className="error small">{error}</p>}
        <div className="lab-opener-choices">
          <div>
            <h4>The game you have open</h4>
            <p className="muted small">Its clubs and players. Lets you take tactics, numbers and player edits back into it.</p>
            <button onClick={() => run(labApi.open("game"))}>Use the open game</button>
          </div>
          <div>
            <h4>A fresh lab world</h4>
            <p className="muted small">A generated world, the same for the same seed.</p>
            <div className="lab-row">
              <input type="number" value={seed} onChange={(e) => setSeed(Number(e.target.value))} style={{ width: 100 }} />
              <button className="secondary" onClick={() => run(labApi.open("new", seed))}>
                Make it
              </button>
            </div>
          </div>
          <div>
            <h4>A save file</h4>
            <p className="muted small">Read only: the save itself is never changed from here.</p>
            {saves.length === 0 && <p className="muted small">No saves found.</p>}
            <div className="lab-scroll">
              {saves.map((s) => (
                <button key={s.path} className="link lab-save" onClick={() => run(labApi.open("file", undefined, s.path))}>
                  {s.name} <span className="muted small">({s.kind})</span>
                </button>
              ))}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
