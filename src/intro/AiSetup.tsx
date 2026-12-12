import "./ai-match.css";
import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "../api";
import type { AiConfig, AiIntensity, AiProgress, AiSettings, AiTest } from "../types";
import AiAdvanced from "./AiAdvanced";
import { introApi } from "./api";
import type { FoundServer } from "./types";

type Choice = "off" | "pc" | "key";

const gb = (b: number) => (b / 1024 ** 3).toFixed(1);

/**
 * The beginner-friendly AI step: no AI, a model on this PC (found
 * automatically), or an API key. Advanced opens every setting.
 */
const INTENSITY: [AiIntensity, string, string][] = [
  ["low", "Low", "Fewest tokens. The AI words the main reply only; asides, reporters' reactions and headlines come from the game's own lines."],
  ["normal", "Normal", "The AI words replies, people chipping in, reporters' reactions and questions, and the next day's headlines."],
  ["rich", "Rich", "Everything in Normal with bigger prompts: more facts and memories, so people refer back more. Uses the most tokens."],
];

export default function AiSetup({
  name,
  onDone,
  doneLabel = "Continue",
  onBack,
  advancedOpen = false,
  embedded = false,
  onSaveReady,
}: {
  name?: string;
  onDone: () => void;
  doneLabel?: string;
  onBack?: () => void;
  advancedOpen?: boolean;
  embedded?: boolean;
  onSaveReady?: (saveFn: () => Promise<boolean>, summary: string) => void;
}) {
  const [s, setS] = useState<AiSettings | null>(null);
  const [cfg, setCfg] = useState<AiConfig | null>(null);
  const [choice, setChoice] = useState<Choice>("off");
  const [found, setFound] = useState<FoundServer[] | null>(null);
  const [key, setKey] = useState("");
  const [advanced, setAdvanced] = useState(advancedOpen);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [test, setTest] = useState<AiTest | null>(null);
  const [progress, setProgress] = useState<AiProgress | null>(null);

  const take = (v: AiSettings) => {
    setS(v);
    setCfg(v.config);
  };

  useEffect(() => {
    api
      .aiSettings()
      .then((v) => {
        take(v);
        const c = v.config;
        const p = v.catalogue.providers.find((x) => x.id === c.provider);
        setChoice(c.mode === "off" ? "off" : c.mode === "local" || (p && !p.needs_key) ? "pc" : "key");
      })
      .catch((e) => setError(String(e)));
    const off = listen<AiProgress>("ai-progress", (e) => setProgress(e.payload));
    return () => {
      off.then((f) => f());
    };
  }, []);

  // Look for Ollama or LM Studio when "on this PC" is picked.
  useEffect(() => {
    if (choice !== "pc" || found !== null) return;
    introApi
      .detect()
      .then((f) => {
        setFound(f);
        // Beginners: pick the first server found unless one is already chosen.
        setCfg((c) => {
          if (!c || f.length === 0 || c.mode === "local" || (c.mode === "api" && f.some((x) => x.provider === c.provider))) return c;
          const m = f[0].models[0] ?? c.quick_model;
          return { ...c, mode: "api", provider: f[0].provider, base_url: null, quick_model: m, big_model: m };
        });
      })
      .catch(() => setFound([]));
  }, [choice, found]);

  useEffect(() => {
    if (!onSaveReady || !s || !cfg) return;
    const prov = s.catalogue.providers.find((p) => p.id === cfg.provider);
    const mod = s.catalogue.models.find((m) => m.id === (cfg.local_model ?? s.recommended));
    const summaryLabel =
      cfg.mode === "off"
        ? "Classic written lines (no AI)"
        : cfg.mode === "local"
          ? `Local built-in (${mod?.name ?? cfg.local_model ?? "model"})`
          : `${prov?.name ?? cfg.provider} · ${cfg.quick_model}`;
    const saveCurrent = async () => {
      if (cfg.mode === "local" && (!mod || !s.local.server_installed || !s.local.models.some(([id, ready]) => id === mod.id && ready))) {
        setError("Download and start the selected career model before saving.");
        return false;
      }
      setBusy("Saving");
      setError(null);
      try {
        const v = await api.aiSave({ ...cfg, local_model: cfg.mode === "local" ? mod!.id : cfg.local_model, wizard_done: true });
        if (v) take(v);
        return !!v;
      } catch (e) {
        setError(String(e));
        return false;
      } finally {
        setBusy(null);
        setProgress(null);
      }
    };
    onSaveReady(saveCurrent, summaryLabel);
  }, [cfg, s]); // eslint-disable-line react-hooks/exhaustive-deps

  if (!s || !cfg) return <p className="muted">{error ?? "Checking your PC…"}</p>;

  const keyed = s.catalogue.providers.filter((p) => p.needs_key);
  const provider = s.catalogue.providers.find((p) => p.id === cfg.provider);
  const savedKey = s.keys.find(([p]) => p === cfg.provider)?.[1];
  const model = s.catalogue.models.find((m) => m.id === (cfg.local_model ?? s.recommended));
  const downloaded = (id: string) => s.local.models.some(([m, ok]) => m === id && ok);
  const hw = s.hardware;
  const matchModel = s.catalogue.models.find((m) => m.id === cfg.match_model);
  const options = [...s.catalogue.models].sort((a, b) => a.params_b - b.params_b);
  const managed =
    cfg.mode === "local" &&
    (cfg.profile == null || cfg.profile === "auto" ? hw.ram_gb < 24 || (hw.vram_gb ?? 0) < 11 : cfg.profile !== "custom");

  const pick = (c: Choice) => {
    setChoice(c);
    setTest(null);
    setError(null);
    if (c === "off") setCfg({ ...cfg, mode: "off" });
    if (c === "pc") setFound(null);
    if (c === "key") {
      const p = provider?.needs_key ? provider : keyed[0];
      if (p) setCfg({ ...cfg, mode: "api", provider: p.id, quick_model: p.quick_model, big_model: p.big_model, base_url: null });
    }
  };

  const useServer = (f: FoundServer, m?: string) => {
    const p = s.catalogue.providers.find((x) => x.id === f.provider);
    const model = m ?? f.models[0] ?? p?.quick_model ?? "";
    setCfg({ ...cfg, mode: "api", provider: f.provider, base_url: null, quick_model: model, big_model: model });
  };

  async function run<T>(label: string, task: () => Promise<T>): Promise<T | null> {
    setBusy(label);
    setError(null);
    try {
      return await task();
    } catch (e) {
      setError(String(e));
      return null;
    } finally {
      setBusy(null);
      setProgress(null);
    }
  }

  const save = async () => {
    if (cfg.mode === "local" && (!model || !s.local.server_installed || !downloaded(model.id))) {
      setError("Download and start the selected career model before saving.");
      return false;
    }
    const v = await run("Saving", () =>
      api.aiSave({ ...cfg, local_model: cfg.mode === "local" ? model!.id : cfg.local_model, wizard_done: true }),
    );
    if (v) take(v);
    return !!v;
  };

  const testIt = async () => {
    setTest(null);
    if (!(await save())) return;
    const t = await run("Testing", () => introApi.test(name));
    if (t) setTest(t);
  };

  const usingServer = cfg.mode === "api" && provider && !provider.needs_key;

  return (
    <div className="ai-setup">
      <div className="choice-grid three">
        <button className={`choice ${choice === "off" ? "active" : ""}`} onClick={() => pick("off")} aria-pressed={choice === "off"}>
          <strong>Play without AI</strong>
          <span className="small muted">People answer with written lines. Nothing to set up; nothing leaves your PC.</span>
        </button>
        <button className={`choice ${choice === "pc" ? "active" : ""}`} onClick={() => pick("pc")} aria-pressed={choice === "pc"}>
          <strong>Use a model on this PC</strong>
          <span className="small muted">Free and offline. We look for one you already run, or download one for you.</span>
        </button>
        <button className={`choice ${choice === "key" ? "active" : ""}`} onClick={() => pick("key")} aria-pressed={choice === "key"}>
          <strong>Use an API key</strong>
          <span className="small muted">Best quality from an online service. You pay that service for what you use.</span>
        </button>
      </div>

      {choice === "pc" && (
        <section className="card">
          {found === null ? (
            <p className="muted small">Looking for a model server on this PC…</p>
          ) : found.length > 0 ? (
            <>
              <p className="small">Found on this PC:</p>
              <ul className="plain found-list">
                {found.map((f) => {
                  const p = s.catalogue.providers.find((x) => x.id === f.provider);
                  const on = cfg.mode === "api" && cfg.provider === f.provider;
                  return (
                    <li key={f.provider} className="row tight wrap">
                      <label className="check">
                        <input type="radio" checked={on} onChange={() => useServer(f)} />
                        <strong>{p?.name ?? f.provider}</strong>
                      </label>
                      {f.models.length > 0 ? (
                        <select value={on ? cfg.quick_model : f.models[0]} onChange={(e) => useServer(f, e.target.value)} aria-label="Model">
                          {f.models.map((m) => (
                            <option key={m}>{m}</option>
                          ))}
                        </select>
                      ) : (
                        <span className="small muted">running, but no models are loaded yet</span>
                      )}
                    </li>
                  );
                })}
                <li>
                  <label className="check">
                    <input type="radio" checked={cfg.mode === "local"} onChange={() => setCfg({ ...cfg, mode: "local" })} />
                    Use the game's own built-in engine instead
                  </label>
                </li>
              </ul>
            </>
          ) : (
            <p className="small muted">
              No Ollama or LM Studio found. The game can download a free model and run it itself.{" "}
              <button className="link small" onClick={() => setFound(null)}>
                Look again
              </button>
            </p>
          )}
          {(found?.length === 0 || cfg.mode === "local") && (
            <div className="builtin">
              <p className="small">
                Your PC: {hw.ram_gb} GB memory · {hw.gpu ? `${hw.gpu}${hw.vram_gb ? `, ${hw.vram_gb} GB` : ""}` : "no graphics card found"}.{" "}
                {model ? (
                  <>
                    {cfg.local_model ? "Selected" : "Recommended"} <strong>{model.name}</strong> ({model.size_gb} GB download).
                  </>
                ) : (
                  "This PC is below the minimum for a local model; an API key will work better."
                )}
              </p>
              <label className="row tight wrap">
                Career model
                <select
                  aria-label="Career model"
                  value={model?.id ?? ""}
                  disabled={!!busy}
                  onChange={(e) => setCfg({ ...cfg, mode: "local", local_model: e.target.value })}
                >
                  {!model && (
                    <option disabled value="">
                      Choose a model
                    </option>
                  )}
                  {options.map((m) => (
                    <option key={m.id} value={m.id}>
                      {m.name} · {m.size_gb} GB{downloaded(m.id) ? " · installed" : ""}
                    </option>
                  ))}
                </select>
              </label>
              {model && (
                <button
                  disabled={!!busy}
                  onClick={async () => {
                    const v = await run("Downloading", () => api.aiInstall(model.id));
                    if (v) {
                      setS(v);
                      setCfg({ ...cfg, mode: "local", local_model: model.id, wizard_done: true });
                    }
                  }}
                >
                  {downloaded(model.id) && s.local.server_installed ? "Use this model" : "Download and start"}
                </button>
              )}
              {cfg.mode === "local" && (
                <fieldset className="ai-match-options" disabled={!!busy}>
                  <legend>Match day</legend>
                  <label>
                    Resource profile
                    <select value={cfg.profile ?? "auto"} onChange={(e) => setCfg({ ...cfg, profile: e.target.value as AiConfig["profile"] })}>
                      <option value="auto">Automatic · based on this PC</option>
                      <option value="compact">Compact · 4,096 tokens or less</option>
                      <option value="balanced">Balanced · up to 8,192 in career</option>
                      <option value="custom">Custom · use advanced limits</option>
                    </select>
                  </label>
                  <label>
                    Live conversation model
                    <select value={cfg.match_model ?? ""} onChange={(e) => setCfg({ ...cfg, match_model: e.target.value || null })}>
                      <option value="">Automatic · installed models</option>
                      <option value="same">Keep the career model</option>
                      {options
                        .filter((m) => m.id !== model?.id || m.id === cfg.match_model)
                        .map((m) => (
                          <option key={m.id} value={m.id}>
                            {m.name} · {m.size_gb} GB{downloaded(m.id) ? " · installed" : ""}
                          </option>
                        ))}
                    </select>
                  </label>
                  {matchModel && !downloaded(matchModel.id) && (
                    <>
                      <button
                        onClick={async () => {
                          const v = await run("Downloading", () => api.aiInstall(matchModel.id, true));
                          if (v) setS(v);
                        }}
                      >
                        Download match model · {matchModel.size_gb} GB
                      </button>
                      <p className="small muted">The game uses your career model until this download is installed.</p>
                    </>
                  )}
                  <label>
                    Run live conversations on
                    <select
                      value={cfg.match_device ?? "auto"}
                      onChange={(e) => setCfg({ ...cfg, match_device: e.target.value as AiConfig["match_device"] })}
                    >
                      <option value="auto">Automatic</option>
                      <option value="gpu">Graphics card</option>
                      <option value="cpu">CPU · limited threads</option>
                    </select>
                  </label>
                  <p className="small muted">
                    One live conversation runs at a time. Background posts use written lines and local portraits wait until after the match.
                    Compact and Balanced can lower 3D detail temporarily.
                  </p>
                  {hw.ram_gb < 12 && cfg.match_device === "cpu" && (
                    <p className="small">CPU inference uses system memory. Try Automatic first on this PC.</p>
                  )}
                </fieldset>
              )}
              {progress && (
                <div>
                  <p className="small">
                    {progress.label}: {gb(progress.done)}
                    {progress.total ? ` of ${gb(progress.total)} GB` : " GB"}
                  </p>
                  {progress.total && (
                    <div className="progress">
                      <span style={{ width: `${(100 * progress.done) / progress.total}%` }} />
                    </div>
                  )}
                </div>
              )}
            </div>
          )}
          {usingServer && <p className="small muted">Talks go to {provider?.name}. Nothing leaves your computer.</p>}
        </section>
      )}

      {choice === "key" && (
        <section className="card">
          <div className="row wrap tight">
            <label className="field">
              <span>Service</span>
              <select
                value={cfg.provider}
                onChange={(e) => {
                  const p = keyed.find((x) => x.id === e.target.value);
                  if (p) setCfg({ ...cfg, mode: "api", provider: p.id, quick_model: p.quick_model, big_model: p.big_model, base_url: null });
                }}
              >
                {keyed.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.name}
                  </option>
                ))}
              </select>
            </label>
            <label className="field grow">
              <span>API key</span>
              <input
                type="password"
                placeholder={savedKey ? `Saved: ${savedKey}` : "Paste your key here"}
                value={key}
                onChange={(e) => setKey(e.target.value)}
              />
            </label>
            <button
              className="secondary"
              disabled={!key.trim() || !!busy}
              onClick={async () => {
                const v = await run("Saving key", () => api.aiSetKey(cfg.provider, key.trim()));
                if (v) {
                  setKey("");
                  setS(v);
                }
              }}
            >
              Save key
            </button>
          </div>
          <p className="small muted">
            Your key stays in your system's password store, never in a save file.
            {provider?.signup_url && (
              <>
                {" "}
                Get one at <code>{provider.signup_url}</code>.
              </>
            )}
            {s.season_cost !== null && cfg.provider === s.config.provider
              ? ` About $${s.season_cost.toFixed(2)} a season at these models' prices.`
              : ""}
          </p>
        </section>
      )}

      {choice !== "off" && (
        <div className="row tight wrap">
          <button className="secondary" disabled={!!busy} onClick={testIt}>
            Test connection
          </button>
          {test && (
            <span className="small test-reply">
              “{test.text}”{" "}
              <span className="muted">
                ({test.model}, {(test.millis / 1000).toFixed(1)} s)
              </span>
            </span>
          )}
        </div>
      )}

      {choice !== "off" && (
        <section className="ai-intensity">
          <h4>How much AI</h4>
          <div className="seg" role="radiogroup" aria-label="AI intensity">
            {INTENSITY.map(([k, label, tip]) => (
              <button
                key={k}
                type="button"
                role="radio"
                aria-checked={(cfg.intensity ?? "normal") === k}
                className={(cfg.intensity ?? "normal") === k ? "on" : ""}
                data-tip={tip}
                onClick={() => setCfg({ ...cfg, intensity: k })}
              >
                {label}
              </button>
            ))}
          </div>
          <p className="small muted">{INTENSITY.find(([k]) => k === (cfg.intensity ?? "normal"))?.[2]}</p>
        </section>
      )}

      {choice !== "off" && (
        <section className="ai-rest">
          <label
            className="row tight"
            data-tip="Pictures and the AI both need the graphics card. Resting the AI stops them running out of memory together."
          >
            <input
              type="checkbox"
              checked={cfg.rest_while_drawing ?? true}
              onChange={(e) => setCfg({ ...cfg, rest_while_drawing: e.target.checked })}
            />
            <strong>Rest the AI while a picture is drawing</strong>
          </label>
          <p className="small muted">
            While the image studio draws a picture on this PC, people talk with the game's classic replies and the AI model is unloaded from the
            graphics card. It comes back for the next reply after the picture is done. Online AI services are not affected.
          </p>
        </section>
      )}

      {choice !== "off" && (
        <section className="ai-speed">
          <h4>Speed</h4>
          <label
            className="row tight"
            data-tip="How many requests the AI answers at once. The built-in engine answers them together as one batch, so ten Kickfeed posts take little longer than one. More uses more graphics memory."
          >
            <span>Answers at once</span>
            <select
              disabled={managed}
              value={managed ? 1 : (cfg.parallel ?? 4)}
              onChange={(e) => setCfg({ ...cfg, parallel: Number(e.target.value) })}
            >
              {[1, 2, 4, 6, 8].map((n) => (
                <option key={n} value={n}>
                  {n}
                </option>
              ))}
            </select>
          </label>
          {cfg.mode === "local" && !managed && (
            <label
              className="row tight"
              data-tip="A tiny, fast model writes short posts and reactions; your main model keeps the real conversations. It runs beside the main model, so it needs some extra graphics memory."
            >
              <span>Small model for short jobs</span>
              <select value={cfg.small_model ?? ""} onChange={(e) => setCfg({ ...cfg, small_model: e.target.value || null })}>
                <option value="">None (the main model does everything)</option>
                {s.catalogue.models
                  .filter((m) => m.id !== cfg.local_model)
                  .slice()
                  .sort((a, b) => a.params_b - b.params_b)
                  .map((m) => (
                    <option key={m.id} value={m.id}>
                      {m.name} ({m.size_gb.toFixed(1)} GB)
                    </option>
                  ))}
              </select>
            </label>
          )}
          <label
            className="row tight"
            data-tip="Posts and reactions nobody is waiting on use the game's written lines when the AI is busy, or when this PC has no graphics card with room for a model. Conversations always wait for the AI."
          >
            <input
              type="checkbox"
              checked={cfg.templates_when_busy ?? true}
              onChange={(e) => setCfg({ ...cfg, templates_when_busy: e.target.checked })}
            />
            <strong>Never wait: written lines when the AI is busy</strong>
          </label>
          <p className="small muted">
            The AI also writes ahead while you read a screen (Kickfeed posts and the next day's headlines), so most words are ready before you
            get there.
          </p>
        </section>
      )}

      <button className="link small" onClick={() => setAdvanced((a) => !a)} aria-expanded={advanced}>
        {advanced ? "Hide advanced settings" : "Advanced settings"}
      </button>
      {advanced && cfg.mode !== "off" && <AiAdvanced s={s} cfg={cfg} onChange={setCfg} />}
      {advanced && cfg.mode === "off" && <p className="small muted">Pick a model first; the advanced settings tune it.</p>}
      {!advancedOpen && <p className="small muted">You can change all of this later in Options.</p>}

      {error && <p className="error">{error}</p>}
      {!embedded && (
        <div className="row spread wizard-foot">
          {onBack ? (
            <button className="secondary" onClick={onBack} disabled={!!busy}>
              Back
            </button>
          ) : (
            <span />
          )}
          <span className="row tight">
            {busy && <span className="small muted">{busy}…</span>}
            <button disabled={!!busy} onClick={async () => (await save()) && onDone()}>
              {doneLabel}
            </button>
          </span>
        </div>
      )}
    </div>
  );
}
