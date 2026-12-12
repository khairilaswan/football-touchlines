import MatchAiOptions from "../intro/MatchAiOptions";
import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "../api";
import type { AiConfig, AiMode, AiProgress, AiSettings as Settings, AiTest } from "../types";

const CHOICES: { mode: AiMode; title: string; text: string }[] = [
  { mode: "off", title: "No AI chat", text: "People answer with classic written lines. Nothing to download, nothing leaves your PC." },
  { mode: "local", title: "Free, on my PC", text: "Download a free model once (a few GB) and chat offline. Needs a decent PC." },
  { mode: "api", title: "Best quality, online", text: "Use your own key for an online AI service. You pay that service for what you use." },
];

function gb(bytes: number) {
  return (bytes / 1024 ** 3).toFixed(1);
}

function tokens(n: number) {
  return n >= 1e6 ? `${(n / 1e6).toFixed(1)}M` : n >= 1e3 ? `${Math.round(n / 1e3)}k` : String(n);
}

/** AI chat settings; with `wizard` it reads as the first-run question. */
export default function AiSettings({ wizard, onClose }: { wizard?: boolean; onClose: () => void }) {
  const [s, setS] = useState<Settings | null>(null);
  const [cfg, setCfg] = useState<AiConfig | null>(null);
  const [key, setKey] = useState("");
  const [busy, setBusy] = useState<string | null>(null);
  const [progress, setProgress] = useState<AiProgress | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [test, setTest] = useState<AiTest | null>(null);

  const take = (v: Settings) => {
    setS(v);
    setCfg(v.config);
  };
  useEffect(() => {
    api
      .aiSettings()
      .then(take)
      .catch((e) => setError(String(e)));
    const off = listen<AiProgress>("ai-progress", (e) => setProgress(e.payload));
    return () => {
      off.then((f) => f());
    };
  }, []);

  if (!s || !cfg) {
    return (
      <div className="modal-backdrop">
        <div className="modal">{error ? <p className="error">{error}</p> : <p className="muted">Checking your PC…</p>}</div>
      </div>
    );
  }

  const run = async (label: string, task: () => Promise<Settings>, draft?: AiConfig) => {
    setBusy(label);
    setError(null);
    try {
      const updated = await task();
      // Engine controls refresh installation status without discarding unsaved choices.
      setS(updated);
      setCfg(draft ?? updated.config);
      return true;
    } catch (e) {
      setError(String(e));
      return false;
    } finally {
      setBusy(null);
      setProgress(null);
    }
  };
  const provider = s.catalogue.providers.find((p) => p.id === cfg.provider);
  const savedKey = s.keys.find(([p]) => p === cfg.provider)?.[1];
  const model = s.catalogue.models.find((m) => m.id === (cfg.local_model ?? s.recommended));
  const downloaded = (id: string) => s.local.models.some(([m, ok]) => m === id && ok);
  const save = async (c: AiConfig) => {
    if (c.mode === "local" && (!model || !s.local.server_installed || !downloaded(model.id))) {
      setError("Download and start the selected career model before saving.");
      return false;
    }
    return run("Saving", () => api.aiSave(c.mode === "local" ? { ...c, local_model: model!.id } : c));
  };
  const hw = s.hardware;
  const m = s.meter;

  return (
    <div className="modal-backdrop">
      <div className="modal wide">
        {!wizard && (
          <button className="close" onClick={onClose} aria-label="Close">
            ×
          </button>
        )}
        <h2>{wizard ? "How should people talk to you?" : "AI chat"}</h2>
        <p className="muted small">
          Players, agents and reporters can answer in their own words using an AI model. The game's rules still decide what happens; the AI only words the
          reply. You can change this at any time.
        </p>
        <div className="seat-list">
          {CHOICES.map((c) => (
            <label key={c.mode} className={`seat ${cfg.mode === c.mode ? "active" : ""}`}>
              <input type="radio" checked={cfg.mode === c.mode} onChange={() => setCfg({ ...cfg, mode: c.mode })} />
              <div>
                <strong>{c.title}</strong>
                <p className="small muted">{c.text}</p>
              </div>
            </label>
          ))}
        </div>

        {cfg.mode === "local" && (
          <section>
            <h3>Your PC</h3>
            <p className="small">
              {hw.ram_gb} GB memory · {hw.gpu ? `${hw.gpu}${hw.vram_gb ? `, ${hw.vram_gb} GB` : ""}` : "no graphics card found"}
            </p>
            <label className="field">
              <span>Model</span>
              <select value={cfg.local_model ?? s.recommended ?? ""} onChange={(e) => setCfg({ ...cfg, local_model: e.target.value })}>
                {s.catalogue.models.map((x) => (
                  <option key={x.id} value={x.id}>
                    {x.name} · {x.size_gb} GB{x.id === s.recommended ? " · recommended" : ""}
                    {downloaded(x.id) ? " · downloaded" : ""}
                  </option>
                ))}
              </select>
            </label>
            {model && (
              <p className="small muted">
                {model.licence} licence. {model.min_vram_gb} GB of graphics memory runs it fast
                {model.cpu_ram_gb ? `; without one it needs ${model.cpu_ram_gb} GB of memory and is slower` : ""}.
                {!s.recommended && " This PC is below the minimum for local AI; classic text or an online service will work better."}
              </p>
            )}
            <div className="row wrap tight">
              <button disabled={!!busy || !model} onClick={() => model && run("Installing", () => api.aiInstall(model.id), { ...cfg, local_model: model.id })}>
                {model && downloaded(model.id) && s.local.server_installed ? "Use this model" : "Download and start"}
              </button>
              {s.local.running ? (
                <button className="secondary" disabled={!!busy} onClick={() => run("Stopping", api.aiStop, cfg)}>
                  Stop the engine
                </button>
              ) : (
                s.local.server_installed &&
                model &&
                downloaded(model.id) && (
                  <button className="secondary" disabled={!!busy} onClick={() => run("Starting", api.aiStart, cfg)}>
                    Start the engine
                  </button>
                )
              )}
              <span className="small muted">{s.local.running ? `Running ${s.local.model}` : "Not running"}</span>
            </div>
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
          </section>
        )}

        {cfg.mode === "api" && (
          <section>
            <h3>Service</h3>
            <div className="row wrap tight">
              <label className="field">
                <span>Provider</span>
                <select
                  value={cfg.provider}
                  onChange={(e) => {
                    const p = s.catalogue.providers.find((x) => x.id === e.target.value);
                    setCfg({ ...cfg, provider: e.target.value, quick_model: p?.quick_model ?? "", big_model: p?.big_model ?? "", base_url: null });
                  }}
                >
                  {s.catalogue.providers.map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.name}
                    </option>
                  ))}
                </select>
              </label>
              <label className="field">
                <span>Quick model</span>
                <input value={cfg.quick_model} onChange={(e) => setCfg({ ...cfg, quick_model: e.target.value })} />
              </label>
              <label className="field">
                <span>Big model</span>
                <input value={cfg.big_model} onChange={(e) => setCfg({ ...cfg, big_model: e.target.value })} />
              </label>
            </div>
            {provider?.needs_key ? (
              <>
                <div className="row wrap tight">
                  <input type="password" placeholder={savedKey ? `Saved: ${savedKey}` : "Paste your API key"} value={key} onChange={(e) => setKey(e.target.value)} />
                  <button
                    disabled={!key.trim() || !!busy}
                    onClick={() =>
                      run("Saving key", async () => {
                        const v = await api.aiSetKey(cfg.provider, key.trim());
                        setKey("");
                        return v;
                      })
                    }
                  >
                    Save key
                  </button>
                  {savedKey && (
                    <button className="secondary" disabled={!!busy} onClick={() => run("Removing key", () => api.aiClearKey(cfg.provider))}>
                      Remove key
                    </button>
                  )}
                </div>
                <p className="small muted">
                  The key is kept in your system's password store, never in a save file.{" "}
                  {provider.signup_url && (
                    <>
                      Get one at <code>{provider.signup_url}</code>.
                    </>
                  )}
                </p>
              </>
            ) : (
              <label className="field">
                <span>Server address</span>
                <input value={cfg.base_url ?? provider?.base_url ?? ""} onChange={(e) => setCfg({ ...cfg, base_url: e.target.value })} />
              </label>
            )}
            <p className="small">
              {s.season_cost !== null && cfg.provider === s.config.provider && cfg.quick_model === s.config.quick_model
                ? `About $${s.season_cost.toFixed(2)} a season of chat at these models' prices.`
                : provider?.needs_key
                  ? "Cost estimate: unknown for this model. Check the provider's prices."
                  : "Runs on your PC: no cost."}
            </p>
            <label className="field">
              <span>Season limit (tokens, empty for none)</span>
              <input
                value={cfg.season_cap ?? ""}
                inputMode="numeric"
                onChange={(e) => setCfg({ ...cfg, season_cap: e.target.value.trim() ? Number(e.target.value.replace(/\D/g, "")) : null })}
              />
            </label>
          </section>
        )}

        <MatchAiOptions
          settings={s}
          cfg={cfg}
          setCfg={setCfg}
          busy={!!busy}
          download={(id) => run("Downloading", () => api.aiInstall(id, true), cfg)}
        />

        {cfg.mode !== "off" && !wizard && (
          <section>
            <h3>Usage</h3>
            <p className="small">
              This session: {tokens(m.session_in + m.session_out)} tokens in {m.calls} replies ({m.cache_hits} from the cache)
              {m.session_cost > 0 ? `, $${m.session_cost.toFixed(3)}` : ""}. This season: {tokens(m.season_in + m.season_out)}
              {cfg.season_cap ? ` of ${tokens(cfg.season_cap)}` : ""}.
            </p>
            {m.last_error && <p className="small muted">Last problem: {m.last_error}</p>}
            <div className="row tight">
              <button
                className="secondary"
                disabled={!!busy}
                onClick={async () => {
                  setBusy("Testing");
                  setError(null);
                  setTest(null);
                  try {
                    setTest(await api.aiTest());
                  } catch (e) {
                    setError(String(e));
                  } finally {
                    setBusy(null);
                  }
                }}
              >
                Test the AI
              </button>
              {test && (
                <span className="small">
                  “{test.text}”{" "}
                  <span className="muted">
                    ({test.model}, {(test.millis / 1000).toFixed(1)} s{test.tokens_per_sec ? ` · ${test.tokens_per_sec.toFixed(1)} tok/s` : ""})
                  </span>
                </span>
              )}
            </div>
          </section>
        )}

        {cfg.mode !== "off" && !wizard && (
          <details className="ai-advanced">
            <summary className="small strong">Advanced AI options (context, GPU layers, threads, sampling)</summary>
            <div className="ai-adv-grid">
              {cfg.mode === "local" && (
                <>
                  <label className="field">
                    <span>Context size (tokens)</span>
                    <input
                      type="number"
                      min={2048}
                      max={65536}
                      step={1024}
                      value={cfg.context}
                      onChange={(e) => setCfg({ ...cfg, context: Math.max(2048, Number(e.target.value) || 8192) })}
                    />
                  </label>
                  <label className="field">
                    <span>GPU layers (99 = all, 0 = CPU)</span>
                    <input
                      type="number"
                      min={0}
                      max={99}
                      value={cfg.gpu_layers}
                      onChange={(e) => setCfg({ ...cfg, gpu_layers: Math.max(0, Math.min(99, Number(e.target.value) || 0)) })}
                    />
                  </label>
                  <label className="field">
                    <span>CPU threads (blank = auto)</span>
                    <input
                      type="number"
                      min={1}
                      max={64}
                      value={cfg.threads ?? ""}
                      onChange={(e) => setCfg({ ...cfg, threads: e.target.value.trim() ? Math.max(1, Number(e.target.value)) : null })}
                    />
                  </label>
                </>
              )}
              <label className="field">
                <span>Temperature (0.0–2.0)</span>
                <input
                  type="number"
                  min={0}
                  max={2}
                  step={0.05}
                  value={cfg.advanced.temperature ?? ""}
                  placeholder="default"
                  onChange={(e) =>
                    setCfg({
                      ...cfg,
                      advanced: { ...cfg.advanced, temperature: e.target.value.trim() ? Number(e.target.value) : null },
                    })
                  }
                />
              </label>
              <label className="field">
                <span>Top-P (0.0–1.0)</span>
                <input
                  type="number"
                  min={0}
                  max={1}
                  step={0.05}
                  value={cfg.advanced.top_p ?? ""}
                  placeholder="default"
                  onChange={(e) =>
                    setCfg({
                      ...cfg,
                      advanced: { ...cfg.advanced, top_p: e.target.value.trim() ? Number(e.target.value) : null },
                    })
                  }
                />
              </label>
              <label className="field">
                <span>Max reply tokens</span>
                <input
                  type="number"
                  min={64}
                  max={2048}
                  step={32}
                  value={cfg.advanced.max_reply_tokens ?? ""}
                  placeholder="default"
                  onChange={(e) =>
                    setCfg({
                      ...cfg,
                      advanced: { ...cfg.advanced, max_reply_tokens: e.target.value.trim() ? Number(e.target.value) : null },
                    })
                  }
                />
              </label>
              <label className="field">
                <span>History turns sent (blank = all)</span>
                <input
                  type="number"
                  min={2}
                  max={50}
                  value={cfg.advanced.history_turns ?? ""}
                  placeholder="all"
                  onChange={(e) =>
                    setCfg({
                      ...cfg,
                      advanced: { ...cfg.advanced, history_turns: e.target.value.trim() ? Number(e.target.value) : null },
                    })
                  }
                />
              </label>
              <label className="row tight small">
                <input
                  type="checkbox"
                  checked={cfg.advanced.cache}
                  onChange={(e) => setCfg({ ...cfg, advanced: { ...cfg.advanced, cache: e.target.checked } })}
                />
                <span>Reuse cached replies for identical prompts</span>
              </label>
              <label className="field" style={{ gridColumn: "1 / -1" }}>
                <span>Extra system instructions</span>
                <input
                  value={cfg.advanced.system_prompt ?? ""}
                  placeholder="Optional tone, language or style guidance…"
                  onChange={(e) => setCfg({ ...cfg, advanced: { ...cfg.advanced, system_prompt: e.target.value } })}
                />
              </label>
            </div>
          </details>
        )}

        {error && <p className="error">{error}</p>}
        <div className="row tight">
          <button disabled={!!busy} onClick={() => save({ ...cfg, wizard_done: true }).then((ok) => ok && onClose())}>
            {wizard ? "Continue" : "Save"}
          </button>
          {busy && <span className="small muted">{busy}…</span>}
        </div>
      </div>
    </div>
  );
}
