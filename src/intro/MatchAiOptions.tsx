import "./ai-match.css";
import type { AiConfig, AiSettings } from "../types";

/** Shared by the full Options dialog and the in-career AI settings. */
export default function MatchAiOptions({
  settings,
  cfg,
  setCfg,
  busy,
  download,
}: {
  settings: AiSettings;
  cfg: AiConfig;
  setCfg: (cfg: AiConfig) => void;
  busy: boolean;
  download: (id: string) => void;
}) {
  const hw = settings.hardware;
  const local = cfg.mode === "local";
  const options = [...settings.catalogue.models].sort((a, b) => a.params_b - b.params_b);
  const matchModel = options.find((m) => m.id === cfg.match_model);
  const model = options.find((m) => m.id === (cfg.local_model ?? settings.recommended));
  const downloaded = (id: string) => settings.local.models.some(([m, ok]) => m === id && ok);
  return (
    <fieldset className="ai-match-options" disabled={!!busy}>
      <legend>Match day</legend>
      <label>
        Resource profile
        <select value={cfg.profile ?? "auto"} onChange={(e) => setCfg({ ...cfg, profile: e.target.value as AiConfig["profile"] })}>
          <option value="auto">Automatic · based on this PC</option>
          <option value="compact">Compact{local ? " · 4,096 tokens or less" : ""}</option>
          <option value="balanced">Balanced{local ? " · up to 8,192 in career" : ""}</option>
          <option value="custom">Custom{local ? " · use advanced limits" : ""}</option>
        </select>
      </label>
      {local ? (
        <>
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
              <button onClick={() => download(matchModel.id)}>Download match model · {matchModel.size_gb} GB</button>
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
            One live conversation runs at a time. Background posts use written lines and local portraits wait until after the match. Compact and
            Balanced can lower 3D detail temporarily.
          </p>
          {hw.ram_gb < 12 && cfg.match_device === "cpu" && (
            <p className="small">CPU inference uses system memory. Try Automatic first on this PC.</p>
          )}
        </>
      ) : (
        <p className="small muted">
          Compact and Balanced can reduce 3D detail to save memory. Choose Custom to keep your preferred graphics quality.
        </p>
      )}
    </fieldset>
  );
}
