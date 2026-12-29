import type { AiAdvanced as Adv, AiConfig, AiSettings } from "../types";

const num = (v: string): number | null => (v.trim() === "" ? null : Number(v.replace(/[^0-9.]/g, "")));

/**
 * The advanced AI settings: model, thinking, effort, extra instructions,
 * token budgets, sampling, endpoint, context, timeout and cache. Controlled:
 * the caller loads and saves the config.
 */
export default function AiAdvanced({ s, cfg, onChange }: { s: AiSettings; cfg: AiConfig; onChange: (c: AiConfig) => void }) {
  const a = cfg.advanced;
  const set = (patch: Partial<Adv>) => onChange({ ...cfg, advanced: { ...a, ...patch } });
  const provider = s.catalogue.providers.find((p) => p.id === cfg.provider);
  const claude = cfg.mode === "api" && provider?.kind === "anthropic";
  const localServer = cfg.mode === "api" && (cfg.provider === "ollama" || cfg.provider === "lmstudio");

  return (
    <div className="ai-adv">
      <section>
        <h4>Model</h4>
        <div className="ai-adv-grid">
          {cfg.mode === "local" ? (
            <label className="field">
              <span>Built-in model</span>
              <select value={cfg.local_model ?? s.recommended ?? ""} onChange={(e) => onChange({ ...cfg, local_model: e.target.value })}>
                {s.catalogue.models.map((m) => (
                  <option key={m.id} value={m.id}>
                    {m.name} · {m.size_gb} GB
                  </option>
                ))}
              </select>
            </label>
          ) : (
            <>
              <label className="field">
                <span>Provider</span>
                <select
                  value={cfg.provider}
                  onChange={(e) => {
                    const p = s.catalogue.providers.find((x) => x.id === e.target.value);
                    onChange({ ...cfg, provider: e.target.value, quick_model: p?.quick_model ?? "", big_model: p?.big_model ?? "", base_url: null });
                  }}
                >
                  {s.catalogue.providers.map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.name}
                    </option>
                  ))}
                </select>
              </label>
              <label className="field" data-tip="Used for everyday chat: quick replies, short messages">
                <span>Everyday model</span>
                <input value={cfg.quick_model} onChange={(e) => onChange({ ...cfg, quick_model: e.target.value })} />
              </label>
              <label className="field" data-tip="Used for the conversations that matter most: contract talks, board meetings, press conferences">
                <span>Important-talks model</span>
                <input value={cfg.big_model} onChange={(e) => onChange({ ...cfg, big_model: e.target.value })} />
              </label>
              <label className="field" data-tip="Leave empty to use the provider's usual address">
                <span>Endpoint (server address)</span>
                <input placeholder={provider?.base_url ?? ""} value={cfg.base_url ?? ""} onChange={(e) => onChange({ ...cfg, base_url: e.target.value || null })} />
              </label>
            </>
          )}
        </div>
      </section>

      <section>
        <h4>Thinking</h4>
        <label className="check">
          <input type="checkbox" checked={a.thinking} onChange={(e) => set({ thinking: e.target.checked })} />
          Thinking mode: let the model reason before it answers (better replies in hard talks, slower, uses more tokens)
        </label>
        <div className="ai-adv-grid">
          <label className="field" data-tip="How much work the model puts into each reply. Low is fast and cheap.">
            <span>Effort</span>
            <select value={a.effort} onChange={(e) => set({ effort: e.target.value })}>
              <option value="">Game decides</option>
              <option value="low">Low</option>
              <option value="medium">Medium</option>
              <option value="high">High</option>
            </select>
          </label>
        </div>
      </section>

      <section>
        <h4>Personality and style</h4>
        <label className="field wide-field">
          <span>Your own instructions, added to every prompt</span>
          <textarea
            rows={3}
            maxLength={1500}
            placeholder="For example: Keep replies short. Use British spelling. Reporters are a bit cheeky."
            value={a.system_prompt}
            onChange={(e) => set({ system_prompt: e.target.value })}
          />
        </label>
        <p className="small muted">These change how people sound, not what they know or decide. The game's rules always come first.</p>
      </section>

      <section>
        <h4>Token budget</h4>
        <div className="ai-adv-grid">
          <label className="field" data-tip="The longest one reply can be. Empty uses the game's default.">
            <span>Longest reply (tokens)</span>
            <input inputMode="numeric" placeholder="Default" value={a.max_reply_tokens ?? ""} onChange={(e) => set({ max_reply_tokens: num(e.target.value) })} />
          </label>
          <label className="field" data-tip="AI stops for this play session after this many tokens. Empty for no limit.">
            <span>Session limit (tokens)</span>
            <input inputMode="numeric" placeholder="No limit" value={cfg.session_cap ?? ""} onChange={(e) => onChange({ ...cfg, session_cap: num(e.target.value) })} />
          </label>
          <label className="field" data-tip="AI stops for the rest of the season after this many tokens. Empty for no limit.">
            <span>Season limit (tokens)</span>
            <input inputMode="numeric" placeholder="No limit" value={cfg.season_cap ?? ""} onChange={(e) => onChange({ ...cfg, season_cap: num(e.target.value) })} />
          </label>
          <label className="field" data-tip="How many earlier lines of a conversation are sent with each message. Fewer is cheaper; empty sends them all.">
            <span>Conversation memory (lines)</span>
            <input inputMode="numeric" placeholder="All" value={a.history_turns ?? ""} onChange={(e) => set({ history_turns: num(e.target.value) })} />
          </label>
        </div>
      </section>

      <section>
        <h4>Sampling</h4>
        {claude && <p className="small muted">Claude models choose their own sampling, so these two are not sent to them.</p>}
        <div className="ai-adv-grid">
          <label className="field" data-tip="Higher is more varied and surprising; lower is steadier. Empty uses the default.">
            <span>Temperature (0 to 2)</span>
            <input inputMode="decimal" placeholder="Default" disabled={claude} value={a.temperature ?? ""} onChange={(e) => set({ temperature: num(e.target.value) })} />
          </label>
          <label className="field" data-tip="Another way to narrow the word choice. Most people leave it empty.">
            <span>Top P (0 to 1)</span>
            <input inputMode="decimal" placeholder="Default" disabled={claude} value={a.top_p ?? ""} onChange={(e) => set({ top_p: num(e.target.value) })} />
          </label>
        </div>
      </section>

      <section>
        <h4>Engine</h4>
        <div className="ai-adv-grid">
          <label className="field" data-tip="How long to wait for a reply before the classic line is used instead">
            <span>Timeout (seconds)</span>
            <input inputMode="numeric" value={cfg.timeout_secs} onChange={(e) => onChange({ ...cfg, timeout_secs: num(e.target.value) ?? 30 })} />
          </label>
          {(cfg.mode === "local" || localServer) && (
            <label
              className="field"
              data-tip={
                localServer
                  ? "Match your local server's context window so prompts fit cleanly without being silently cut off."
                  : "How much text the built-in model can hold for each reply. More needs more memory; above 10,240 fewer replies are worked on at once."
              }
            >
              <span>Context size (tokens)</span>
              <select value={cfg.context} onChange={(e) => onChange({ ...cfg, context: Number(e.target.value) })}>
                {[4096, 8192, 16384, 20480, 32768].map((n) => (
                  <option key={n} value={n}>
                    {n.toLocaleString()}
                  </option>
                ))}
              </select>
            </label>
          )}
          {cfg.mode === "local" && (
            <label className="field" data-tip="Layers run on the graphics card; 99 means all of them. Lower it if the card runs out of memory.">
              <span>GPU layers</span>
              <input inputMode="numeric" value={cfg.gpu_layers} onChange={(e) => onChange({ ...cfg, gpu_layers: num(e.target.value) ?? 99 })} />
            </label>
          )}
        </div>
        {cfg.mode === "api" && cfg.provider === "ollama" && (
          <p className="small muted">Ollama defaults to a 4,096-token context unless you raise num_ctx in Ollama; set this to match your server.</p>
        )}
        {cfg.mode === "local" && (
          <label className="check">
            <input type="checkbox" checked={a.kv_quant ?? true} onChange={(e) => set({ kv_quant: e.target.checked })} />
            Quantise KV cache (Q8 + flash attention — halves context VRAM with minimal quality impact)
          </label>
        )}
        <label className="check">
          <input type="checkbox" checked={a.cache} onChange={(e) => set({ cache: e.target.checked })} />
          Reuse answers to identical questions (saves tokens)
        </label>
      </section>
    </div>
  );
}
