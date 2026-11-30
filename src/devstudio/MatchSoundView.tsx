import { useCallback, useEffect, useRef, useState } from "react";
import { clearCustomAudioCache, previewMatchSound } from "../voice/crowd";
import {
  DEFAULT_MIX,
  deleteCustomClip,
  exportSoundPack,
  getSlotConfig,
  importSoundPack,
  loadMatchSoundConfig,
  resetAllMatchSounds,
  saveCustomClip,
  saveMatchSoundConfig,
  SOUND_SLOTS,
  type MatchSoundConfig,
  type MatchSoundMix,
  type SoundOccasion,
  type SlotConfig,
} from "../voice/matchSoundConfig";

const GROUPS = ["Atmosphere", "Goals & Chances", "Referee & Discipline", "Set Pieces & VAR", "On-Pitch Micro-SFX"] as const;

export default function MatchSoundView() {
  const [cfg, setCfg] = useState<MatchSoundConfig>(loadMatchSoundConfig);
  const [status, setStatus] = useState<string | null>(null);
  const [filter, setFilter] = useState("");
  const [playingId, setPlayingId] = useState<SoundOccasion | null>(null);
  const importRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    const sync = () => setCfg(loadMatchSoundConfig());
    window.addEventListener("fsw-match-sound-changed", sync);
    return () => window.removeEventListener("fsw-match-sound-changed", sync);
  }, []);

  const updateMix = useCallback((key: keyof MatchSoundMix, value: number) => {
    setCfg((prev) => {
      const next: MatchSoundConfig = { ...prev, mix: { ...prev.mix, [key]: value } };
      saveMatchSoundConfig(next);
      return next;
    });
  }, []);

  const updateSlot = useCallback((id: SoundOccasion, patch: Partial<SlotConfig>) => {
    setCfg((prev) => {
      const cur = getSlotConfig(prev, id);
      const next: MatchSoundConfig = {
        ...prev,
        slots: { ...prev.slots, [id]: { ...cur, ...patch } },
      };
      saveMatchSoundConfig(next);
      return next;
    });
  }, []);

  const onUpload = useCallback(async (id: SoundOccasion, file: File | null) => {
    if (!file) return;
    try {
      const data = await file.arrayBuffer();
      await saveCustomClip(id, { name: file.name, mime: file.type || "audio/ogg", data });
      clearCustomAudioCache(id);
      setCfg(loadMatchSoundConfig());
      setStatus(`Uploaded "${file.name}" for ${SOUND_SLOTS.find((s) => s.id === id)?.label ?? id}.`);
    } catch (e) {
      setStatus(`Upload failed: ${String(e)}`);
    }
  }, []);

  const onClearCustom = useCallback(async (id: SoundOccasion) => {
    await deleteCustomClip(id);
    clearCustomAudioCache(id);
    setCfg(loadMatchSoundConfig());
    setStatus(`Restored built-in sound for ${SOUND_SLOTS.find((s) => s.id === id)?.label ?? id}.`);
  }, []);

  const onTest = useCallback(async (id: SoundOccasion) => {
    setPlayingId(id);
    try {
      await previewMatchSound(id);
    } catch (e) {
      setStatus(`Preview error: ${String(e)}`);
    } finally {
      window.setTimeout(() => setPlayingId((cur) => (cur === id ? null : cur)), 900);
    }
  }, []);

  const onExport = useCallback(async () => {
    try {
      const json = await exportSoundPack();
      const blob = new Blob([json], { type: "application/json" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = "fsw-match-sound-pack.json";
      a.click();
      URL.revokeObjectURL(url);
      setStatus("Exported match sound pack.");
    } catch (e) {
      setStatus(`Export failed: ${String(e)}`);
    }
  }, []);

  const onImport = useCallback(async (file: File | null) => {
    if (!file) return;
    try {
      const text = await file.text();
      await importSoundPack(text);
      clearCustomAudioCache();
      setCfg(loadMatchSoundConfig());
      setStatus(`Imported sound pack "${file.name}".`);
    } catch (e) {
      setStatus(`Import failed: ${String(e)}`);
    }
  }, []);

  const onResetAll = useCallback(async () => {
    await resetAllMatchSounds();
    clearCustomAudioCache();
    setCfg(loadMatchSoundConfig());
    setStatus("Reset all match sounds and mix settings to defaults.");
  }, []);

  const q = filter.trim().toLowerCase();

  return (
    <div style={{ display: "grid", gap: 16 }}>
      <section className="card" style={{ padding: 14 }}>
        <div className="spread" style={{ flexWrap: "wrap", gap: 10 }}>
          <div>
            <h2 style={{ margin: 0 }}>Match Engine Sound Studio</h2>
            <p className="muted small" style={{ margin: "4px 0 0" }}>
              Upload custom audio (.ogg, .mp3, .wav) for any match occasion, tune volume, pitch, cooldowns, and crowd mix. Changes apply live in matches.
            </p>
          </div>
          <div className="row tight">
            <button type="button" className="secondary small" onClick={() => void onExport()}>
              Export sound pack
            </button>
            <button type="button" className="secondary small" onClick={() => importRef.current?.click()}>
              Import sound pack
            </button>
            <input
              ref={importRef}
              type="file"
              accept=".json,application/json"
              style={{ display: "none" }}
              onChange={(e) => {
                void onImport(e.target.files?.[0] ?? null);
                e.target.value = "";
              }}
            />
            <button type="button" className="secondary small" onClick={() => void onResetAll()}>
              Reset all
            </button>
          </div>
        </div>
        {status && (
          <p className="small" style={{ margin: "10px 0 0", color: "var(--accent)" }}>
            {status}
          </p>
        )}
      </section>

      <section className="card" style={{ padding: 14 }}>
        <div className="spread" style={{ marginBottom: 10 }}>
          <h3 style={{ margin: 0 }}>Global Mix &amp; Atmosphere</h3>
          <button
            type="button"
            className="link small"
            onClick={() => {
              const next = { ...cfg, mix: { ...DEFAULT_MIX } };
              saveMatchSoundConfig(next);
              setCfg(next);
            }}
          >
            Reset mix
          </button>
        </div>
        <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(220px, 1fr))", gap: 12 }}>
          {(
            [
              ["masterGain", "Master match gain", 0, 2, 0.05, (v: number) => `${Math.round(v * 100)}%`],
              ["ambientGain", "Ambient crowd bed", 0, 2, 0.05, (v: number) => `${Math.round(v * 100)}%`],
              ["sfxGain", "On-pitch SFX (kick/post/net/whistle)", 0, 2, 0.05, (v: number) => `${Math.round(v * 100)}%`],
              ["ducking", "Crowd ducking on big moments", 0, 1, 0.05, (v: number) => `${Math.round(v * 100)}%`],
              ["reactivity", "Crowd reactivity / swell intensity", 0, 2, 0.05, (v: number) => `${Math.round(v * 100)}%`],
              ["fastCutoff", "Fast-forward SFX cutoff speed", 2, 32, 2, (v: number) => `${v}×`],
            ] as const
          ).map(([key, label, min, max, step, fmt]) => (
            <label key={key} style={{ display: "grid", gap: 4 }}>
              <span className="small spread">
                <span>{label}</span>
                <strong>{fmt(cfg.mix[key])}</strong>
              </span>
              <input
                type="range"
                min={min}
                max={max}
                step={step}
                value={cfg.mix[key]}
                onChange={(e) => updateMix(key, Number(e.target.value))}
              />
            </label>
          ))}
        </div>
      </section>

      <section className="card" style={{ padding: 14 }}>
        <div className="spread" style={{ marginBottom: 12, gap: 10, flexWrap: "wrap" }}>
          <h3 style={{ margin: 0 }}>Occasion Sounds</h3>
          <input
            type="search"
            placeholder="Filter occasions…"
            value={filter}
            onChange={(e) => setFilter(e.target.value)}
            style={{ minWidth: 220 }}
          />
        </div>

        <div style={{ display: "grid", gap: 16 }}>
          {GROUPS.map((group) => {
            const items = SOUND_SLOTS.filter(
              (s) => s.group === group && (!q || s.label.toLowerCase().includes(q) || s.description.toLowerCase().includes(q) || s.id.includes(q)),
            );
            if (items.length === 0) return null;
            return (
              <div key={group}>
                <h4 className="muted small" style={{ textTransform: "uppercase", letterSpacing: 0.6, margin: "0 0 8px" }}>
                  {group}
                </h4>
                <div style={{ display: "grid", gap: 8 }}>
                  {items.map((slotInfo) => {
                    const sc = getSlotConfig(cfg, slotInfo.id);
                    return (
                      <div
                        key={slotInfo.id}
                        style={{
                          display: "grid",
                          gridTemplateColumns: "minmax(180px, 1.3fr) auto minmax(110px, 0.7fr) minmax(110px, 0.7fr) auto",
                          alignItems: "center",
                          gap: 10,
                          padding: "8px 10px",
                          border: "1px solid var(--border)",
                          borderRadius: 8,
                          opacity: sc.muted ? 0.55 : 1,
                        }}
                      >
                        <div>
                          <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
                            <strong>{slotInfo.label}</strong>
                            <span className={`tag ${sc.customName ? "good" : ""}`}>
                              {sc.customName ? sc.customName : "Built-in"}
                            </span>
                          </div>
                          <div className="muted small">{slotInfo.description}</div>
                        </div>

                        <div className="row tight">
                          <button
                            type="button"
                            className="secondary small"
                            disabled={sc.muted}
                            onClick={() => void onTest(slotInfo.id)}
                            data-tip="Preview this sound"
                          >
                            {playingId === slotInfo.id ? "♪ Playing" : "▶ Test"}
                          </button>
                          <label className="secondary small" style={{ cursor: "pointer", padding: "4px 8px", border: "1px solid var(--border)", borderRadius: 6 }}>
                            Upload
                            <input
                              type="file"
                              accept="audio/*,.ogg,.mp3,.wav"
                              style={{ display: "none" }}
                              onChange={(e) => {
                                void onUpload(slotInfo.id, e.target.files?.[0] ?? null);
                                e.target.value = "";
                              }}
                            />
                          </label>
                          {sc.customName && (
                            <button
                              type="button"
                              className="link small"
                              onClick={() => void onClearCustom(slotInfo.id)}
                              data-tip="Revert to built-in sound"
                            >
                              Revert
                            </button>
                          )}
                        </div>

                        <label className="small" style={{ display: "grid", gap: 2 }}>
                          <span className="muted">Vol {Math.round(sc.volume * 100)}%</span>
                          <input
                            type="range"
                            min={0}
                            max={2}
                            step={0.05}
                            value={sc.volume}
                            onChange={(e) => updateSlot(slotInfo.id, { volume: Number(e.target.value) })}
                          />
                        </label>

                        <label className="small" style={{ display: "grid", gap: 2 }}>
                          <span className="muted">Pitch {sc.pitch.toFixed(2)}×</span>
                          <input
                            type="range"
                            min={0.5}
                            max={1.5}
                            step={0.05}
                            value={sc.pitch}
                            onChange={(e) => updateSlot(slotInfo.id, { pitch: Number(e.target.value) })}
                          />
                        </label>

                        <label className="check small">
                          <input
                            type="checkbox"
                            checked={sc.muted}
                            onChange={(e) => updateSlot(slotInfo.id, { muted: e.target.checked })}
                          />
                          Mute
                        </label>
                      </div>
                    );
                  })}
                </div>
              </div>
            );
          })}
        </div>
      </section>
    </div>
  );
}
