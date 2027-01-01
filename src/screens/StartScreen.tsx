import { lazy, Suspense, useEffect, useState } from "react";
import { api, money, niceDate, ordinal } from "../api";
import type { CareerBootstrap, CareerHeader, Loaded, SaveInfo, WorldSummary } from "../types";
import Crest from "../components/Crest";
import NewGameWizard from "../intro/NewGameWizard";
import "../intro/intro.css";
import { ago, savesApi } from "../saves/api";
import type { SavePreview } from "../saves/types";
import LoadGameScreen from "../saves/LoadGameScreen";
import { preloadCareerScreen } from "./career/preload";
import Icon from "../ui/icons";
import OptionsDialog from "../ui/OptionsDialog";
import { usePrefs } from "../ui/prefs";

const DevStudio = lazy(() => import("../devstudio/DevStudio"));
const SceneLab = lazy(() => import("../scenelab/SceneLab"));
const ThemeLab = lazy(() => import("../themelab/ThemeLab"));

const STAGE_SCENES = [
  { id: "stadium", label: "Stadium", src: "/v2/stadium.jpg", caption: "Matchday under the lights" },
  { id: "office", label: "Office", src: "/v2/office.jpg", caption: "Tactics, recruitment and daily briefings" },
  { id: "training", label: "Training", src: "/v2/training.jpg", caption: "Shape the squad on the grass" },
  { id: "press", label: "Press Room", src: "/v2/press.jpg", caption: "Control the narrative with the media" },
] as const;

/**
 * The entry stage: cinematic full-bleed title screen, 3-step Contract Signing
 * wizard, Save Browser, and Explore a World.
 */
export default function StartScreen({
  onReady,
  onStarted,
}: {
  onReady: (l: Loaded, bootstrap?: CareerBootstrap | null) => void;
  onStarted: (h: CareerHeader, summary: WorldSummary, tour: boolean, bootstrap?: CareerBootstrap | null) => void;
}) {
  const [seed, setSeed] = useState("");
  const [saves, setSaves] = useState<SaveInfo[]>([]);
  const [latestPreview, setLatestPreview] = useState<SavePreview | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [mode, setMode] = useState<"menu" | "new" | "load" | "explore" | "studio" | "scenelab" | "themelab">("menu");
  const [optionsOpen, setOptionsOpen] = useState(false);
  const [sceneIdx, setSceneIdx] = useState(0);
  const [manualScene, setManualScene] = useState(false);
  const [prefs] = usePrefs();

  useEffect(() => {
    api.listSaves().then(setSaves).catch((e) => setError(String(e)));
  }, []);

  // The most recent save of any career, for Continue & Spotlight.
  const latest = saves
    .flatMap((s) => s.slots)
    .reduce<SaveInfo["slots"][number] | null>((best, s) => (!best || s.saved_at > best.saved_at ? s : best), null);

  useEffect(() => {
    if (!latest?.path) {
      setLatestPreview(null);
      return;
    }
    let active = true;
    savesApi
      .preview(latest.path)
      .then((data) => {
        if (active) setLatestPreview(data);
      })
      .catch(() => {
        if (active) setLatestPreview(null);
      });
    return () => {
      active = false;
    };
  }, [latest?.path]);

  // Subtle scene rotation on the title screen unless the user picked a scene or prefers reduced motion.
  useEffect(() => {
    if (mode !== "menu" || manualScene) return;
    const reduced = typeof window !== "undefined" && window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
    if (reduced) return;
    const timer = window.setInterval(() => {
      setSceneIdx((n) => (n + 1) % STAGE_SCENES.length);
    }, 9000);
    return () => window.clearInterval(timer);
  }, [mode, manualScene]);

  async function run(task: () => Promise<Loaded>) {
    setBusy(true);
    setError(null);
    try {
      const [loaded] = await Promise.all([task(), preloadCareerScreen()]);
      const bootstrap = loaded.career ? await api.careerBootstrap().catch(() => null) : null;
      onReady(loaded, bootstrap);
    } catch (e) {
      setError(String(e));
      setBusy(false);
    }
  }

  async function handleStarted(h: CareerHeader, summary: WorldSummary, showTour: boolean) {
    const [, bootstrap] = await Promise.all([
      preloadCareerScreen(),
      api.careerBootstrap().catch(() => null),
    ]);
    onStarted(h, summary, showTour, bootstrap);
  }

  const seedValue = seed.trim() === "" ? null : Number(seed);
  const seedValid = seedValue === null || (Number.isInteger(seedValue) && seedValue >= 0);

  if (mode === "studio")
    return (
      <Suspense fallback={<p className="muted" style={{ padding: 24 }}>Loading Dev Studio…</p>}>
        <DevStudio inCareer={false} onBack={() => setMode("menu")} />
      </Suspense>
    );

  if (mode === "scenelab")
    return (
      <Suspense fallback={<p className="muted" style={{ padding: 24 }}>Loading Location SVG Lab…</p>}>
        <SceneLab onBack={() => setMode("menu")} />
      </Suspense>
    );

  if (mode === "themelab")
    return (
      <Suspense fallback={<p className="muted" style={{ padding: 24 }}>Loading Theme Lab…</p>}>
        <ThemeLab onBack={() => setMode("menu")} onOpenSceneLab={() => setMode("scenelab")} />
      </Suspense>
    );

  if (mode === "new") return <NewGameWizard onCancel={() => setMode("menu")} onStarted={handleStarted} />;

  if (mode === "load")
    return (
      <LoadGameScreen
        saves={saves}
        busy={busy}
        error={error}
        onBack={() => setMode("menu")}
        onLoad={(path) => run(() => api.loadSave(path))}
        onSavesChanged={setSaves}
      />
    );

  if (mode === "menu") {
    const scene = STAGE_SCENES[sceneIdx];
    const career = latestPreview?.snapshot.career ?? null;

    return (
      <main className="stage-screen" data-screen="title-stage">
        <div className="stage-bg" aria-hidden="true">
          {STAGE_SCENES.map((s, idx) => (
            <img
              key={s.id}
              src={s.src}
              alt=""
              className={`stage-photo ${idx === sceneIdx ? "is-active" : ""}`}
            />
          ))}
          <div className="stage-scrim" />
        </div>

        <div className="stage-shell">
          <section className="stage-command" aria-label="Main menu">
            <header className="stage-brand">
              <div className="stage-kicker">
                <span>Early Access</span>
                <span aria-hidden="true">·</span>
                <span>2026/27 Season</span>
              </div>
              <h1>Football Simworld</h1>
              <p className="stage-lead">
                Step onto the touchline. Build your squad, manage the dressing room, and shape a living football world.
              </p>
            </header>

            <div className="stage-actions">
              {latest && (
                <button
                  type="button"
                  className="stage-cta stage-cta-primary"
                  disabled={busy}
                  onClick={() => run(() => api.loadSave(latest.path))}
                >
                  <span className="stage-cta-head">
                    {career ? (
                      <Crest
                        seed={career.kit.crest}
                        primary={career.kit.primary}
                        secondary={career.kit.secondary}
                        code={career.kit.code}
                        size={38}
                      />
                    ) : (
                      <span className="stage-cta-icon">
                        <Icon name="history" size={20} />
                      </span>
                    )}
                    <span className="stage-cta-copy">
                      <strong>{busy ? "Loading career…" : `Continue with ${career?.club || latest.club || "last save"}`}</strong>
                      <span className="stage-cta-meta">
                        {career?.date ? niceDate(career.date) : latest.label}
                        {latest.saved_at ? ` · Saved ${ago(latest.saved_at)}` : ""}
                      </span>
                    </span>
                    <span className="stage-cta-arrow" aria-hidden="true">→</span>
                  </span>
                </button>
              )}

              <button
                type="button"
                className={`stage-cta ${latest ? "stage-cta-secondary" : "stage-cta-primary"}`}
                disabled={busy}
                onClick={() => setMode("new")}
              >
                <span className="stage-cta-head">
                  <span className="stage-cta-icon">
                    <Icon name="club" size={20} />
                  </span>
                  <span className="stage-cta-copy">
                    <strong>New career</strong>
                    <span className="stage-cta-meta">Choose your club, build your manager profile and sign your contract</span>
                  </span>
                  <span className="stage-cta-arrow" aria-hidden="true">→</span>
                </span>
              </button>

              <button
                type="button"
                className="stage-cta stage-cta-secondary"
                disabled={busy || saves.length === 0}
                onClick={() => setMode("load")}
              >
                <span className="stage-cta-head">
                  <span className="stage-cta-icon">
                    <Icon name="saved" size={20} />
                  </span>
                  <span className="stage-cta-copy">
                    <strong>Load game</strong>
                    <span className="stage-cta-meta">
                      {saves.length === 0
                        ? "No saved careers yet"
                        : `${saves.length} saved ${saves.length === 1 ? "career" : "careers"} available`}
                    </span>
                  </span>
                  <span className="stage-cta-arrow" aria-hidden="true">→</span>
                </span>
              </button>
            </div>

            {error && <p className="stage-error" role="alert">{error}</p>}

            <nav className="stage-utilities" aria-label="Utilities">
              <button type="button" className="stage-util-btn" onClick={() => setMode("explore")}>
                <Icon name="group:world" size={16} />
                <span>Explore world</span>
              </button>
              <button type="button" className="stage-util-btn" onClick={() => setMode("themelab")}>
                <Icon name="tool:options" size={16} />
                <span>Theme Lab</span>
              </button>
              <button type="button" className="stage-util-btn" onClick={() => setMode("scenelab")}>
                <Icon name="stadium" size={16} />
                <span>Location SVG Lab</span>
              </button>
              <button type="button" className="stage-util-btn" onClick={() => setOptionsOpen(true)}>
                <Icon name="tool:options" size={16} />
                <span>Options</span>
              </button>
              {prefs.devStudio && (
                <button type="button" className="stage-util-btn" onClick={() => setMode("studio")}>
                  <Icon name="devstudio" size={16} />
                  <span>Dev Studio</span>
                </button>
              )}
            </nav>
          </section>

          <aside className="stage-spotlight" aria-label="Career highlight">
            {career ? (
              <div className="stage-brief">
                <div className="stage-brief-top">
                  <Crest
                    seed={career.kit.crest}
                    primary={career.kit.primary}
                    secondary={career.kit.secondary}
                    code={career.kit.code}
                    size={48}
                  />
                  <div>
                    <div className="stage-brief-kicker">
                      <span>{career.competition}</span>
                      <span aria-hidden="true">·</span>
                      <span>Season {career.season}/{String(career.season + 1).slice(-2)}</span>
                    </div>
                    <h2>{career.club}</h2>
                    <p className="stage-brief-sub">
                      {career.person_name ? `${career.person_name} · ` : ""}
                      {career.seat_title}
                    </p>
                  </div>
                </div>
                <dl className="stage-brief-stats">
                  <div>
                    <dt>Position</dt>
                    <dd>
                      {career.position ? ordinal(career.position) : "Pre-season"}
                      {career.played > 0 && <small>{career.points} pts · {career.played} played</small>}
                    </dd>
                  </div>
                  <div>
                    <dt>Club balance</dt>
                    <dd className={career.balance < 0 ? "negative" : ""}>{money(career.balance)}</dd>
                  </div>
                  <div className="stage-brief-wide">
                    <dt>Next fixture</dt>
                    <dd>
                      {career.next_fixture ? (
                        <>
                          {career.next_fixture.home} vs {career.next_fixture.away}
                          <small>{niceDate(career.next_fixture.date)} · {career.next_fixture.competition}</small>
                        </>
                      ) : (
                        "Fixture list awaiting draw"
                      )}
                    </dd>
                  </div>
                </dl>
              </div>
            ) : (
              <div className="stage-brief">
                <div className="stage-brief-kicker">
                  <span>Early Access Edition</span>
                  <span aria-hidden="true">·</span>
                  <span>Manager Career</span>
                </div>
                <h2>Ready for the dugout</h2>
                <p className="stage-brief-sub">
                  Take full charge of tactics, training, transfers, press conferences and dressing-room promises across the 2026/27 football world.
                </p>
                <dl className="stage-brief-stats">
                  <div>
                    <dt>Playable role</dt>
                    <dd>First-Team Manager</dd>
                  </div>
                  <div>
                    <dt>Coming next</dt>
                    <dd>Owner, Director &amp; Staff</dd>
                  </div>
                  <div className="stage-brief-wide">
                    <dt>World sources</dt>
                    <dd>Main 2026/27 database, custom seeds, or shared world packs</dd>
                  </div>
                </dl>
              </div>
            )}

            <div className="stage-scene-bar">
              <span className="stage-scene-caption">{scene.caption}</span>
              <div className="stage-scene-tabs" role="group" aria-label="Backdrop scene">
                {STAGE_SCENES.map((s, idx) => (
                  <button
                    key={s.id}
                    type="button"
                    className={`stage-scene-btn ${idx === sceneIdx ? "is-active" : ""}`}
                    aria-pressed={idx === sceneIdx}
                    onClick={() => {
                      setSceneIdx(idx);
                      setManualScene(true);
                    }}
                  >
                    {s.label}
                  </button>
                ))}
              </div>
            </div>
          </aside>
        </div>

        {optionsOpen && <OptionsDialog onClose={() => setOptionsOpen(false)} />}
      </main>
    );
  }

  return (
    <main className="stage-screen stage-explore" data-screen="explore-stage">
      <div className="stage-bg" aria-hidden="true">
        <img src="/v2/boardroom.jpg" alt="" className="stage-photo is-active" />
        <div className="stage-scrim stage-scrim-dense" />
      </div>

      <div className="explore-shell">
        <header className="explore-head">
          <button type="button" className="stage-back-btn" disabled={busy} onClick={() => setMode("menu")}>
            ← Back to title
          </button>
          <div className="stage-kicker">
            <span>World Sandbox</span>
            <span aria-hidden="true">·</span>
            <span>Browse &amp; Edit</span>
          </div>
          <h1>Explore a world</h1>
          <p className="stage-lead">
            Inspect leagues, clubs, squads and finances—or open the database editor—before starting a career.
          </p>
        </header>

        <div className="explore-grid">
          <section className="explore-card explore-card-featured">
            <span className="explore-card-kicker">Recommended</span>
            <h2>Main 2026/27 database</h2>
            <p>
              Open the full 2026/27 world database to browse competitions, check club finances and squads, or tweak players before taking a job.
            </p>
            <div className="explore-card-foot">
              <button
                type="button"
                disabled={busy}
                onClick={() => run(async () => ({ summary: await api.loadMainDatabase(), career: null }))}
              >
                {busy ? "Loading main database…" : "Open 2026/27 database →"}
              </button>
            </div>
          </section>

          <section className="explore-card">
            <span className="explore-card-kicker">Procedural</span>
            <h2>Generate a fictional world</h2>
            <p>
              Enter any number to create a repeatable fictional football universe, or leave it blank for a fresh random seed.
            </p>
            <div className="explore-seed-row">
              <input
                aria-label="World seed"
                placeholder="Seed, e.g. 2026"
                value={seed}
                inputMode="numeric"
                onChange={(e) => setSeed(e.target.value.replace(/[^0-9]/g, ""))}
              />
              <button
                type="button"
                className="secondary"
                disabled={busy || !seedValid}
                onClick={() => run(async () => ({ summary: await api.generateWorld(seedValue), career: null }))}
              >
                {busy ? "Building…" : "Generate"}
              </button>
            </div>
          </section>

          <section className="explore-card">
            <span className="explore-card-kicker">Community &amp; Mods</span>
            <h2>Import world pack</h2>
            <p>
              Bring in a custom <code>.json</code> or <code>.rar</code> world pack exported from the database editor.
            </p>
            <div className="explore-card-foot">
              <button
                type="button"
                className="secondary"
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
            </div>
          </section>
        </div>

        {error && <p className="stage-error" role="alert">{error}</p>}
      </div>
    </main>
  );
}
