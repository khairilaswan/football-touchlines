import { lazy, Suspense, useEffect, useState } from "react";
import { api } from "../api";
import type { CareerHeader, Loaded, SaveInfo, WorldSummary } from "../types";
import NewGameWizard from "../intro/NewGameWizard";
import "../intro/intro.css";
import { ago } from "../saves/api";
import LoadGameScreen from "../saves/LoadGameScreen";
import OptionsDialog from "../ui/OptionsDialog";
import { usePrefs } from "../ui/prefs";

const DevStudio = lazy(() => import("../devstudio/DevStudio"));

/**
 * The first screen: New game (the intro wizard) or Load game. Exploring a
 * world without a career stays available under "Explore a world".
 */
export default function StartScreen({ onReady, onStarted }: { onReady: (l: Loaded) => void; onStarted: (h: CareerHeader, summary: WorldSummary, tour: boolean) => void }) {
  const [seed, setSeed] = useState("");
  const [saves, setSaves] = useState<SaveInfo[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [mode, setMode] = useState<"menu" | "new" | "load" | "explore" | "studio">("menu");
  const [optionsOpen, setOptionsOpen] = useState(false);
  const [prefs] = usePrefs();

  useEffect(() => {
    api.listSaves().then(setSaves).catch((e) => setError(String(e)));
  }, []);

  async function run(task: () => Promise<Loaded>) {
    setBusy(true);
    setError(null);
    try {
      onReady(await task());
    } catch (e) {
      setError(String(e));
      setBusy(false);
    }
  }

  // The most recent save of any career, for the Continue button.
  const latest = saves
    .flatMap((s) => s.slots)
    .reduce<SaveInfo["slots"][number] | null>((best, s) => (!best || s.saved_at > best.saved_at ? s : best), null);

  const seedValue = seed.trim() === "" ? null : Number(seed);
  const seedValid = seedValue === null || (Number.isInteger(seedValue) && seedValue >= 0);

  if (mode === "studio")
    return (
      <Suspense fallback={<p className="muted" style={{ padding: 24 }}>Loading Dev Studio…</p>}>
        <DevStudio inCareer={false} onBack={() => setMode("menu")} />
      </Suspense>
    );

  if (mode === "new") return <NewGameWizard onCancel={() => setMode("menu")} onStarted={onStarted} />;

  if (mode === "load") return <LoadGameScreen saves={saves} busy={busy} error={error} onBack={() => setMode("menu")} onLoad={(path) => run(() => api.loadSave(path))} onSavesChanged={setSaves} />;

  if (mode === "menu")
    return (
      <main className="start title-screen">
        <header>
          <h1>Football Simworld</h1>
          <p className="muted">Run a football world: your club, your people, your story.</p>
        </header>
        <div className="title-menu">
          <button className="big-choice" onClick={() => setMode("new")}>
            <strong>New game</strong>
            <span className="small muted">Build a world, choose who you are and pick your club</span>
          </button>
          <button className="big-choice" onClick={() => setMode("load")} disabled={saves.length === 0}>
            <strong>Load game</strong>
            <span className="small muted">{saves.length === 0 ? "No saved games yet" : `${saves.length} saved ${saves.length === 1 ? "game" : "games"}`}</span>
          </button>
          {latest && (
            <button className="secondary" disabled={busy} onClick={() => run(() => api.loadSave(latest.path))}>
              Continue {latest.club ? `with ${latest.club}` : "the last save"}
              <span className="small muted"> · saved {ago(latest.saved_at)}</span>
            </button>
          )}
          <button className="link small" onClick={() => setOptionsOpen(true)}>
            Options: themes (V1 / V2 / V3), layouts, AI and voice
          </button>
          <button className="link small" onClick={() => setMode("explore")}>
            Explore a world without a career
          </button>
          {prefs.devStudio && (
            <button className="link small" onClick={() => setMode("studio")}>
              Developer Studio: numbers, UI layout studio, presets and mods
            </button>
          )}
        </div>
        {error && <p className="error">{error}</p>}
        {optionsOpen && <OptionsDialog onClose={() => setOptionsOpen(false)} />}
      </main>
    );

  return (
    <main className="start">
      <header>
        <button className="secondary small" onClick={() => setMode("menu")}>
          ← Back
        </button>
        <h1>Explore a world</h1>
      </header>

      {mode === "explore" && (
      <section className="card">
        <h2>Main 2026/27 database</h2>
        <p className="muted">
          Open the main 2026/27 game database to browse clubs, leagues and players or edit it before starting a career.
        </p>
        <div className="row">
          <button disabled={busy} onClick={() => run(async () => ({ summary: await api.loadMainDatabase(), career: null }))}>
            {busy ? "Loading main database…" : "Open main 2026/27 database"}
          </button>
        </div>
        <hr style={{ margin: "16px 0", opacity: 0.2 }} />
        <h2>Generate a fictional world</h2>
        <p className="muted">
          The same seed always builds the same world. Leave it empty for a random one. Then pick a club and start a career.
        </p>
        <div className="row">
          <input
            aria-label="World seed"
            placeholder="Seed, for example 2026"
            value={seed}
            inputMode="numeric"
            onChange={(e) => setSeed(e.target.value.replace(/[^0-9]/g, ""))}
          />
          <button className="secondary" disabled={busy || !seedValid} onClick={() => run(async () => ({ summary: await api.generateWorld(seedValue), career: null }))}>
            {busy ? "Building world…" : "Generate world"}
          </button>
        </div>
        <p className="muted small">
          Or bring in a world pack someone shared (a <code>.json</code> or <code>.rar</code> file exported from the database editor).{" "}
          <button
            className="secondary small"
            disabled={busy}
            onClick={() =>
              run(async () => {
                const r = await api.importPack();
                if (!r) throw new Error("No file chosen.");
                return { summary: r.summary, career: null };
              })
            }
          >
            Import world pack
          </button>
        </p>
      </section>
      )}

      {error && <p className="error">{error}</p>}
    </main>
  );
}
