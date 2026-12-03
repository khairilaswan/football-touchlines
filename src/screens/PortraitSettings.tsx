import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "../api";
import type { AiProgress, ImageConfig, ImageMode, ImageQuality, ImageSettings, PortraitScope, QueueStatus } from "../types";
import AdvancedSettings from "../studio/AdvancedSettings";
import Modal from "../ui/Modal";

const CHOICES: { mode: ImageMode; title: string; text: string }[] = [
  { mode: "off", title: "Classic art", text: "Drawn crests, kits and faces. You can still upload your own pictures in the studio." },
  {
    mode: "local",
    title: "AI on my PC (built in)",
    text: "Download a free model once and draw offline. Qwen-Image-Edit-2511 also edits: club kits, stadiums, trophies. Needs a graphics card with 8 GB or more for edits.",
  },
  { mode: "comfy", title: "ComfyUI (advanced)", text: "Use ComfyUI that you installed and run yourself. The studio talks to it on this PC; nothing is bundled." },
  { mode: "external", title: "Automatic1111 or Forge", text: "Use an image server already running on this PC (start it with --api)." },
  { mode: "online", title: "AI online", text: "Use your own key for an online image service. You pay that service per picture." },
];

const STYLES: [string, string][] = [
  ["photo", "Photo"],
  ["editorial", "Editorial"],
  ["card", "Trading card"],
  ["painted", "Oil painting"],
  ["comic", "Comic"],
  ["retro", "Retro"],
];

const SCOPES: { scope: PortraitScope; title: string }[] = [
  { scope: "own_club", title: "My club only" },
  { scope: "league", title: "My league" },
  { scope: "world", title: "The whole world" },
];

const QUALITIES: [ImageQuality, string, string][] = [
  ["draft", "Draft", "Smaller and fewer steps: about 4 times faster"],
  ["standard", "Standard", "The usual size and detail"],
  ["high", "High", "Bigger and more steps: about twice as long"],
];

function dollars(v: number) {
  return v < 1 ? `$${v.toFixed(2)}` : `$${v.toFixed(0)}`;
}

/** Portrait settings: how faces are drawn, for whom, and the render queue. */
export default function PortraitSettings({ onClose }: { onClose: () => void }) {
  const [s, setS] = useState<ImageSettings | null>(null);
  const [key, setKey] = useState("");
  const [busy, setBusy] = useState<string | null>(null);
  const [progress, setProgress] = useState<AiProgress | null>(null);
  const [queue, setQueue] = useState<QueueStatus | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [testMsg, setTestMsg] = useState<{ ok: boolean; text: string } | null>(null);
  const [deleting, setDeleting] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    api
      .imageSettings()
      .then((v) => {
        if (!alive) return;
        setS(v);
        setQueue(v.queue);
      })
      .catch((e) => alive && setError(String(e)));
    const a = listen<AiProgress>("ai-progress", (e) => alive && setProgress(e.payload));
    const b = listen<QueueStatus>("portrait-progress", (e) => {
      if (!alive) return;
      setQueue(e.payload);
      if (!e.payload.running) api.imageSettings().then((v) => alive && setS(v)).catch(() => undefined);
    });
    return () => {
      alive = false;
      a.then((f) => f());
      b.then((f) => f());
    };
  }, []);

  if (!s) {
    return (
      <Modal title="Image studio settings" onClose={onClose}>
        {error ? <p className="error">{error}</p> : <p className="muted">Checking your PC…</p>}
      </Modal>
    );
  }

  const run = async (label: string, task: () => Promise<unknown>) => {
    setBusy(label);
    setError(null);
    setTestMsg(null);
    try {
      await task();
      setS(await api.imageSettings());
      window.dispatchEvent(new CustomEvent("fsw-studio-settings-changed"));
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
      setProgress(null);
    }
  };
  const testEngine = async () => {
    setBusy("Testing connection");
    setError(null);
    setTestMsg(null);
    try {
      const msg = await api.imageTest();
      setTestMsg({ ok: true, text: msg });
    } catch (e) {
      setTestMsg({ ok: false, text: String(e) });
    } finally {
      setBusy(null);
    }
  };
  const cfg = s.config;
  const save = (c: ImageConfig) => run("Saving", () => api.imageSave(c));
  const model = s.catalogue.models.find((m) => m.id === (cfg.local_model ?? s.recommended_edit ?? s.recommended));
  const downloaded = (id: string) => s.models.some(([m, ok]) => m === id && ok);
  const online = s.catalogue.online.find((o) => o.id === cfg.online_provider);
  const savedKey = s.keys.find(([p]) => p === cfg.online_provider)?.[1];
  const ready =
    cfg.mode === "local" ? !!model && s.engine_installed && downloaded(model.id) : cfg.mode === "online" ? !!savedKey : cfg.mode === "external" || cfg.mode === "comfy";

  return (
    <Modal title="Image studio settings" size="wide" onClose={onClose}>
        <p className="muted small">
          How the image studio draws pictures. Each picture is saved on your PC with its seed, model and prompt.
        </p>
        <p className="studio-one-tip small">
          <strong>One picture at a time:</strong> hover any profile picture (a player, staff member, contact or yourself) and press Create, Edit or
          Upload. For the crest, kits, stadium and facilities, open Club info and use Club identity, or the Studio button.{" "}
          <strong>Many at once:</strong> press the search button at the top of the studio to find players, staff or clubs by club, league or
          nationality, tick them, and draw their pictures in one go. Nothing is drawn unless you ask.
        </p>
        <div className="seat-list">
          {CHOICES.map((c) => (
            <label key={c.mode} className={`seat ${cfg.mode === c.mode ? "active" : ""}`}>
              <input type="radio" name="image-mode" checked={cfg.mode === c.mode} onChange={() => save({ ...cfg, mode: c.mode })} />
              <div>
                <strong>{c.title}</strong>
                <p className="muted small">{c.text}</p>
              </div>
            </label>
          ))}
        </div>

        {cfg.mode === "local" && (
          <section className="card">
            <p className="small">
              Your PC: {s.hardware.gpu ?? "no graphics card found"}
              {s.hardware.vram_gb ? `, ${s.hardware.vram_gb.toFixed(0)} GB graphics memory` : ""}.
              {!s.recommended && " Drawing on this PC will be very slow; an image server or an online service is a better fit."}
            </p>
            <div className="studio-models">
              {[...s.catalogue.models]
                .sort((x, y) => Number(!!y.edit) - Number(!!x.edit) || x.min_vram_gb - y.min_vram_gb)
                .map((m) => {
                  const rec = m.id === s.recommended_edit || (!s.recommended_edit && m.id === s.recommended);
                  // Cards report a little under their size (16 GB shows as about 15.9).
                  const fits = !s.hardware.vram_gb || m.min_vram_gb <= s.hardware.vram_gb + 0.75;
                  return (
                    <label key={m.id} className={`studio-model ${(cfg.local_model ?? s.recommended_edit ?? s.recommended) === m.id ? "active" : ""} ${fits ? "" : "too-big"}`}>
                      <input type="radio" name="local-model" checked={(cfg.local_model ?? s.recommended_edit ?? s.recommended) === m.id} onChange={() => save({ ...cfg, local_model: m.id })} />
                      <div>
                        <strong>
                          {m.edit && m.family && m.quant ? `${m.family} ${m.quant}` : m.name}
                          {rec && <span className="tag good">Best for your PC</span>}
                          {m.edit && <span className="tag">Edits + kits</span>}
                          {downloaded(m.id) && <span className="tag">Downloaded</span>}
                        </strong>
                        <p className="muted small">
                          {m.edit ? `${m.note} ` : ""}
                          {m.min_vram_gb} GB card · {m.size_gb} GB download · {m.licence}
                          {!fits && " · probably too big for this card"}
                        </p>
                      </div>
                      {downloaded(m.id) &&
                        (deleting === m.id ? (
                          <span className="studio-model-del" onClick={(e) => e.preventDefault()}>
                            <span className="small">Delete it? You would need to download {m.size_gb} GB again.</span>
                            <button
                              className="danger small"
                              disabled={!!busy}
                              onClick={() => {
                                setDeleting(null);
                                run("Deleting", () => api.imageDelete(m.id));
                              }}
                            >
                              Delete
                            </button>
                            <button className="secondary small" onClick={() => setDeleting(null)}>
                              Keep
                            </button>
                          </span>
                        ) : (
                          <button
                            className="secondary small studio-model-del-btn"
                            disabled={!!busy}
                            data-tip="Delete this model from your PC to free disk space. Files another downloaded model still needs are kept."
                            onClick={(e) => {
                              e.preventDefault();
                              setDeleting(m.id);
                            }}
                          >
                            Delete
                          </button>
                        ))}
                    </label>
                  );
                })}
            </div>
            {model && !(s.engine_installed && downloaded(model.id)) && (
              <button disabled={!!busy} onClick={() => run("Downloading", () => api.imageInstall(model.id))}>
                Download ({model.size_gb} GB)
              </button>
            )}
            {model && s.engine_installed && downloaded(model.id) && <p className="small">Ready.</p>}
            {s.server_available && (
              <div className="studio-fast">
                <div>
                  <strong>Keep model warm in memory (sd-server)</strong>
                  <p className="muted small">
                    Skips reloading weights between pictures for much faster batches and variations.
                    {s.warm_model ? ` Currently loaded: ${s.warm_model}.` : " Loads on first render and unloads when you exit."}
                  </p>
                </div>
                <div className="row tight">
                  <label className="studio-fast-toggle">
                    <input
                      type="checkbox"
                      checked={cfg.keep_warm ?? true}
                      disabled={!!busy}
                      onChange={(e) => save({ ...cfg, keep_warm: e.target.checked })}
                    />{" "}
                    On
                  </label>
                  {s.warm_model && (
                    <button className="secondary small" disabled={!!busy} onClick={() => run("Unloading model", () => api.imageUnload())}>
                      Unload now
                    </button>
                  )}
                </div>
              </div>
            )}
            {model?.lightning && downloaded(model.id) && (
              <div className="studio-fast">
                <div>
                  <strong>Fast mode (Lightning)</strong>
                  <p className="muted small">
                    Draws in {model.lightning.steps} steps instead of about 20, so pictures come several times faster, with a little less fine
                    detail. High quality uses {model.lightning.steps * 2} steps. {model.lightning.size_gb} GB download · {model.lightning.licence}.
                    {cfg.advanced.on && cfg.advanced.lora.trim() && " Your own LoRA in Advanced settings is used instead while it is set."}
                  </p>
                </div>
                {s.fast_ready.includes(model.id) ? (
                  <label className="studio-fast-toggle">
                    <input type="checkbox" checked={cfg.lightning} disabled={!!busy} onChange={(e) => save({ ...cfg, lightning: e.target.checked })} /> On
                  </label>
                ) : (
                  <button className="secondary small" disabled={!!busy} onClick={() => run("Downloading", () => api.imageFastInstall(model.id))}>
                    Download and turn on
                  </button>
                )}
              </div>
            )}
            {progress && (
              <p className="small muted">
                {progress.label}: {(progress.done / 1024 ** 3).toFixed(2)} GB
                {progress.total ? ` of ${(progress.total / 1024 ** 3).toFixed(2)} GB` : ""}
              </p>
            )}
          </section>
        )}

        {cfg.mode === "comfy" && (
          <section className="card studio-comfy">
            <p className="small">
              Start ComfyUI yourself, with the ComfyUI-GGUF nodes for .gguf models, and put the files in its models folders. ComfyUI is a separate program
              under its own licence (GPL-3.0); the game only talks to it.
            </p>
            {(
              [
                ["url", "Address"],
                ["unet", "Diffusion model (models/diffusion_models or unet)"],
                ["clip", "Text encoder (models/text_encoders)"],
                ["vae", "VAE (models/vae)"],
                ["workflow", "Own workflow file (API format, optional)"],
              ] as const
            ).map(([k, label]) => (
              <label key={k} className="row tight">
                <span>{label}</span>
                <input
                  value={cfg.comfy[k]}
                  placeholder={k === "workflow" ? "Leave empty for the built-in Qwen-Image-Edit graph" : undefined}
                  onChange={(e) => setS({ ...s, config: { ...cfg, comfy: { ...cfg.comfy, [k]: e.target.value } } })}
                  onBlur={() => save(cfg)}
                />
              </label>
            ))}
            <p className="muted small">
              Suggested for a {s.hardware.vram_gb ? `${s.hardware.vram_gb.toFixed(0)} GB` : "16 GB"} card:{" "}
              {s.catalogue.models.find((m) => m.id === s.recommended_edit)?.quant ?? "Q4_K_M"} build of Qwen-Image-Edit-2511 (qwen-image-edit-2511-
              {s.catalogue.models.find((m) => m.id === s.recommended_edit)?.quant ?? "Q4_K_M"}.gguf), qwen_2.5_vl_7b_fp8_scaled.safetensors and
              qwen_image_vae.safetensors.
            </p>
          </section>
        )}

        {cfg.mode !== "off" && (
          <section className="card">
            <h3>Default style</h3>
            <div className="row tight wrap">
              {STYLES.map(([k, label]) => (
                <button key={k} className={cfg.style === k ? "" : "secondary"} onClick={() => save({ ...cfg, style: k })}>
                  {label}
                </button>
              ))}
            </div>
            <h3>Default quality</h3>
            <div className="row tight wrap">
              {QUALITIES.map(([k, label, tip]) => (
                <button key={k} className={(cfg.quality ?? "standard") === k ? "" : "secondary"} data-tip={tip} onClick={() => save({ ...cfg, quality: k })}>
                  {label}
                </button>
              ))}
            </div>
            <p className="muted small">Draft is about 4 times faster than Standard. You can change it for each picture in the studio too.</p>
          </section>
        )}

        <AdvancedSettings cfg={cfg} save={save} />

        {cfg.mode === "external" && (
          <section className="card">
            <label className="row tight">
              Server address
              <input value={cfg.external_url} onChange={(e) => setS({ ...s, config: { ...cfg, external_url: e.target.value } })} onBlur={() => save(cfg)} />
            </label>
          </section>
        )}

        {cfg.mode === "online" && online && (
          <section className="card">
            <p className="small">
              {online.name}, model {online.model}, about {dollars(online.price_per_image)} a picture.{" "}
              <a href={online.signup_url} target="_blank" rel="noreferrer">
                Get a key
              </a>
            </p>
            {savedKey ? (
              <p className="small">
                Key saved in your system keychain: {savedKey}{" "}
                <button className="secondary" onClick={() => run("Removing", () => api.imageClearKey(online.id))}>
                  Remove
                </button>
              </p>
            ) : (
              <div className="row tight">
                <input type="password" placeholder="Paste your key" value={key} onChange={(e) => setKey(e.target.value)} />
                <button disabled={!key.trim() || !!busy} onClick={() => run("Saving key", () => api.imageSetKey(online.id, key)).then(() => setKey(""))}>
                  Save key
                </button>
              </div>
            )}
          </section>
        )}

        {cfg.mode !== "off" && (
          <details className="card studio-batch" open={!!queue?.running}>
            <summary>
              <strong>Optional: draw many portraits in the background</strong>
              <span className="muted small"> You never need this to make one picture.</span>
            </summary>
            <div className="row tight wrap">
              {SCOPES.map((x) => (
                <button key={x.scope} className={cfg.scope === x.scope ? "" : "secondary"} onClick={() => save({ ...cfg, scope: x.scope })}>
                  {x.title}
                </button>
              ))}
            </div>
            <p className="small">
              {s.to_draw} people still to draw.
              {cfg.mode === "online" && s.cost !== null && ` About ${dollars(s.cost)} for them.`}
              {cfg.mode === "online" && s.world_cost !== null && ` Drawing the whole world would cost about ${dollars(s.world_cost)}.`}
            </p>
            <div className="row tight">
              {queue?.running ? (
                <button className="secondary" onClick={() => api.portraitsStop()}>
                  Pause
                </button>
              ) : (
                <button disabled={!ready || s.to_draw === 0} onClick={() => run("Starting", async () => setQueue(await api.portraitsStart()))}>
                  Draw portraits
                </button>
              )}
              {queue && queue.total > 0 && (
                <span className="small muted">
                  {queue.done} of {queue.total} done{queue.failed ? `, ${queue.failed} failed` : ""}
                  {queue.running ? " · drawing in the background, you can keep playing" : ""}
                </span>
              )}
            </div>
            {queue?.last_error && <p className="error small">{queue.last_error}</p>}
          </details>
        )}
        {busy && <p className="muted small">{busy}…</p>}
        {testMsg && <p className={testMsg.ok ? "small" : "error small"}>{testMsg.ok ? "✓ " : "✕ "}{testMsg.text}</p>}
        {error && <p className="error">{error}</p>}
        <div className="row end tight">
          {cfg.mode !== "off" && (
            <button className="secondary" disabled={!!busy} onClick={testEngine}>
              Test connection
            </button>
          )}
          <button onClick={onClose}>Done</button>
        </div>
    </Modal>
  );
}
