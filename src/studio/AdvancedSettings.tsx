import { useEffect, useState } from "react";
import type { ImageAdvanced, ImageConfig } from "../types";

const SAMPLERS = ["euler", "euler_a", "heun", "dpm2", "dpm++2s_a", "dpm++2m", "dpm++2mv2", "ipndm", "ipndm_v", "lcm", "ddim_trailing", "tcd", "res_multistep"];
const SCHEDULERS = ["discrete", "karras", "exponential", "ays", "gits", "sgm_uniform", "simple", "smoothstep", "lcm"];

export const ADVANCED_DEFAULTS: ImageAdvanced = {
  on: false,
  size_pct: null,
  steps: null,
  cfg: null,
  sampler: null,
  scheduler: null,
  flow_shift: null,
  seed: null,
  offload: null,
  flash_attention: null,
  vae_tiling: false,
  threads: null,
  lora: "",
  lora_strength: 1,
  negative: "",
};

/** What each engine listens to (online providers take none of it). */
const knobs: Record<string, (keyof ImageAdvanced)[]> = {
  local: ["size_pct", "steps", "cfg", "sampler", "scheduler", "flow_shift", "seed", "offload", "flash_attention", "vae_tiling", "threads", "lora", "negative"],
  comfy: ["size_pct", "steps", "cfg", "sampler", "scheduler", "seed", "negative"],
  external: ["size_pct", "steps", "cfg", "seed", "negative"],
};

const num = (v: string): number | null => (v.trim() === "" || Number.isNaN(Number(v)) ? null : Number(v));
const tri = (v: boolean | null) => (v === null ? "auto" : v ? "on" : "off");
const fromTri = (v: string): boolean | null => (v === "auto" ? null : v === "on");

/**
 * Engine settings for players who know what they are doing. Off by default;
 * every empty box keeps what the quality level picks.
 */
export default function AdvancedSettings({ cfg, save }: { cfg: ImageConfig; save: (c: ImageConfig) => void }) {
  const [a, setA] = useState<ImageAdvanced>({ ...ADVANCED_DEFAULTS, ...cfg.advanced });
  const [open, setOpen] = useState(cfg.advanced?.on ?? false);
  useEffect(() => setA({ ...ADVANCED_DEFAULTS, ...cfg.advanced }), [cfg.advanced]);

  const commit = (next: ImageAdvanced) => {
    setA(next);
    save({ ...cfg, advanced: next });
  };
  const edit = (patch: Partial<ImageAdvanced>) => setA({ ...a, ...patch });
  const blur = () => commit(a);
  const has = (k: keyof ImageAdvanced) => (knobs[cfg.mode] ?? knobs.local).includes(k);
  const off = !a.on;
  if (!knobs[cfg.mode]) return null;

  return (
    <section className="card studio-advanced">
      <div className="row between">
        <h3>
          <button className="studio-adv-toggle" onClick={() => setOpen(!open)} aria-expanded={open}>
            {open ? "▾" : "▸"} Advanced settings
          </button>
        </h3>
        <label className="row tight" data-tip="Use these settings for every picture, on top of the quality level">
          <input type="checkbox" checked={a.on} onChange={(e) => commit({ ...a, on: e.target.checked })} /> Use them
        </label>
      </div>
      {!open ? (
        <p className="muted small">For players who know image engines: size, steps, CFG, sampler, a fixed seed, a speed-up add-on (LoRA) and more.</p>
      ) : (
        <div className={`studio-adv-grid ${off ? "dim" : ""}`}>
          <p className="muted small full">
            Leave a box empty to keep what the quality level chooses. Bigger pictures and more steps look better but take longer: time grows with both.
          </p>
          {has("size_pct") && (
            <Field label="Size (%)" tip="Picture size compared with Standard. 60 is about 2.5 times faster, 120 is about 1.5 times slower.">
              <input type="number" min={40} max={150} step={5} placeholder="quality" value={a.size_pct ?? ""} disabled={off} onChange={(e) => edit({ size_pct: num(e.target.value) })} onBlur={blur} />
            </Field>
          )}
          {has("steps") && (
            <Field label="Steps" tip="How many times the engine refines the picture. Most of the time goes here. 8 with a Lightning add-on, 20 to 40 without.">
              <input type="number" min={1} max={100} placeholder="quality" value={a.steps ?? ""} disabled={off} onChange={(e) => edit({ steps: num(e.target.value) })} onBlur={blur} />
            </Field>
          )}
          {has("cfg") && (
            <Field label="CFG scale" tip="How closely the picture follows the words. 1 for Lightning add-ons, about 2.5 to 4 otherwise.">
              <input type="number" min={0} max={20} step={0.1} placeholder="model" value={a.cfg ?? ""} disabled={off} onChange={(e) => edit({ cfg: num(e.target.value) })} onBlur={blur} />
            </Field>
          )}
          {has("sampler") && (
            <Field label="Sampler" tip="The method the engine uses for each step.">
              <select value={a.sampler ?? ""} disabled={off} onChange={(e) => commit({ ...a, sampler: e.target.value || null })}>
                <option value="">Model default</option>
                {SAMPLERS.map((x) => (
                  <option key={x}>{x}</option>
                ))}
              </select>
            </Field>
          )}
          {has("scheduler") && (
            <Field label="Scheduler" tip="How the steps are spread out.">
              <select value={a.scheduler ?? ""} disabled={off} onChange={(e) => commit({ ...a, scheduler: e.target.value || null })}>
                <option value="">Model default</option>
                {SCHEDULERS.map((x) => (
                  <option key={x}>{x}</option>
                ))}
              </select>
            </Field>
          )}
          {has("flow_shift") && (
            <Field label="Flow shift" tip="For Qwen models (default 3). Higher keeps more of the overall layout.">
              <input type="number" min={0} max={20} step={0.1} placeholder="model" value={a.flow_shift ?? ""} disabled={off} onChange={(e) => edit({ flow_shift: num(e.target.value) })} onBlur={blur} />
            </Field>
          )}
          {has("seed") && (
            <Field label="Fixed seed" tip="The same seed and words give the same picture. Empty means a new one each time.">
              <input type="number" min={0} placeholder="random" value={a.seed ?? ""} disabled={off} onChange={(e) => edit({ seed: num(e.target.value) })} onBlur={blur} />
            </Field>
          )}
          {has("threads") && (
            <Field label="CPU threads" tip="Threads for the parts that run on the processor. Empty lets the engine choose.">
              <input type="number" min={1} max={128} placeholder="auto" value={a.threads ?? ""} disabled={off} onChange={(e) => edit({ threads: num(e.target.value) })} onBlur={blur} />
            </Field>
          )}
          {has("offload") && (
            <Field label="Offload to RAM" tip="Keeps parts of the model in normal memory. Needed on smaller graphics cards, a little slower.">
              <Tri value={a.offload} disabled={off} onChange={(v) => commit({ ...a, offload: v })} />
            </Field>
          )}
          {has("flash_attention") && (
            <Field label="Flash attention" tip="Uses less graphics memory. Usually a bit faster too.">
              <Tri value={a.flash_attention} disabled={off} onChange={(v) => commit({ ...a, flash_attention: v })} />
            </Field>
          )}
          {has("vae_tiling") && (
            <Field label="VAE tiling" tip="Finishes big pictures in tiles to save memory. Turn on if large pictures fail at the end.">
              <input type="checkbox" checked={a.vae_tiling} disabled={off} onChange={(e) => commit({ ...a, vae_tiling: e.target.checked })} />
            </Field>
          )}
          {has("lora") && (
            <>
              <Field label="Add-on (LoRA) file" full tip="A .safetensors LoRA file on this PC, for example a Lightning add-on that draws in 8 steps instead of 40.">
                <input placeholder="C:\path\to\Qwen-Image-Edit-Lightning-8steps.safetensors" value={a.lora} disabled={off} onChange={(e) => edit({ lora: e.target.value })} onBlur={blur} />
              </Field>
              <Field label="Add-on strength" tip="How strongly the add-on applies. 1 is normal.">
                <input type="number" min={0} max={2} step={0.05} value={a.lora_strength} disabled={off} onChange={(e) => edit({ lora_strength: num(e.target.value) ?? 1 })} onBlur={blur} />
              </Field>
              <p className="muted small full">
                Speed tip: a Lightning add-on made for your model (for Qwen-Image-Edit-2511, an "Edit Lightning 8 steps" LoRA) with Steps 8 and CFG 1 draws about 4 to 5 times faster. Check its
                licence before you use it.
              </p>
            </>
          )}
          {has("negative") && (
            <Field label="Always avoid" full tip="Words added to every picture's 'avoid' list, such as: blurry, extra fingers, text.">
              <input placeholder="blurry, extra fingers" value={a.negative} disabled={off} onChange={(e) => edit({ negative: e.target.value })} onBlur={blur} />
            </Field>
          )}
          <div className="full row tight">
            <button className="secondary" onClick={() => commit({ ...ADVANCED_DEFAULTS, on: a.on })}>
              Reset to defaults
            </button>
            <button
              className="secondary"
              disabled={!has("lora")}
              onClick={() => commit({ ...a, on: true, steps: 8, cfg: 1 })}
              data-tip="Steps 8 and CFG 1, the usual settings for a Lightning add-on"
            >
              Lightning preset
            </button>
          </div>
        </div>
      )}
    </section>
  );
}

function Field({ label, tip, full, children }: { label: string; tip: string; full?: boolean; children: React.ReactNode }) {
  return (
    <label className={`studio-adv-field ${full ? "full" : ""}`} data-tip={tip}>
      <span>{label}</span>
      {children}
    </label>
  );
}

function Tri({ value, disabled, onChange }: { value: boolean | null; disabled: boolean; onChange: (v: boolean | null) => void }) {
  return (
    <select value={tri(value)} disabled={disabled} onChange={(e) => onChange(fromTri(e.target.value))}>
      <option value="auto">Auto</option>
      <option value="on">On</option>
      <option value="off">Off</option>
    </select>
  );
}
