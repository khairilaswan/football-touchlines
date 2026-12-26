import { useCallback, useEffect, useRef, useState } from "react";
import MatchAudioLab from "./MatchAudioLab";
import { previewOpening, clearCustomAudioCache, matchSoundTakes, previewAttendance, previewMatchSound, previewSupporters, stopMatchPreview } from "../voice/crowd";
import { listeningPoints } from "../voice/stadiumAcoustics";
import { styles, neutralStyle } from "../voice/supporters";
import type { WhistleCall } from "../voice/pitchSounds";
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
  type CustomOccasion,
  type SoundOccasion,
  type SlotConfig,
} from "../voice/matchSoundConfig";

const STANDS = [...styles, neutralStyle];
const GROUPS = ["Atmosphere", "Goals & Chances", "Referee & Discipline", "Set Pieces & VAR", "On-Pitch Micro-SFX"] as const;

const CALLS: Record<WhistleCall, string> = {
  foul: "Foul", restart: "Restart", offside: "Offside", booking: "Booking",
  penalty: "Penalty", half_time: "Half-time", full_time: "Full-time",
};

export default function MatchSoundView() {
  const [cfg, setCfg] = useState<MatchSoundConfig>(loadMatchSoundConfig);
  const [status, setStatus] = useState<string | null>(null);
  const [stand, setStand] = useState(0);
  const [visitors, setVisitors] = useState(STANDS.findIndex((s) => s.countries.includes("it")));
  const [weather, setWeather] = useState("clear");
  const [surface, setSurface] = useState<"grass" | "hybrid" | "artificial">("grass");
  const [pitch, setPitch] = useState(75);
  const [cover, setCover] = useState(60);
  const [seat, setSeat] = useState<keyof typeof listeningPoints>("Touchline");
  const [awayGoal, setAwayGoal] = useState(false);
  const [filter, setFilter] = useState("");
  const [choices, setChoices] = useState<Partial<Record<SoundOccasion, number>>>({});
  const [call, setCall] = useState<WhistleCall>("foul");
  const [lastTest, setLastTest] = useState<{ id: SoundOccasion; name: string } | null>(null);
  const importRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    const sync = () => {
      stopMatchPreview();
      setLastTest(null);
      setCfg(loadMatchSoundConfig());
    };
    window.addEventListener("fsw-match-sound-changed", sync);
    return () => {
      stopMatchPreview();
      window.removeEventListener("fsw-match-sound-changed", sync);
    };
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

  const onUpload = useCallback(async (id: CustomOccasion, file: File | null) => {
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

  const onClearCustom = useCallback(async (id: CustomOccasion) => {
    await deleteCustomClip(id);
    clearCustomAudioCache(id);
    setCfg(loadMatchSoundConfig());
    setStatus(id === "pa" ? "Removed PA welcome." : `Restored built-in sound for ${SOUND_SLOTS.find((s) => s.id === id)?.label ?? id}.`);
  }, []);

  function onTest(id: SoundOccasion) {
    try {
      const name = previewMatchSound(id, choices[id], call);
      setLastTest({ id, name: getSlotConfig(cfg, id).customName ?? name });
    } catch (e) {
      setStatus(`Preview error: ${String(e)}`);
    }
  }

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
              Matches shuffle every built-in set before repeating. Pick a version below to preview it, or press Test repeatedly to hear the rotation.
              Upload a custom clip to replace the set.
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
              ["supporterGain", "Regional supporter layers", 0, 2, 0.05, (v: number) => `${Math.round(v * 100)}%`],
              ["sfxGain", "Pitch contacts & referee whistle", 0, 2, 0.05, (v: number) => `${Math.round(v * 100)}%`],
              ["environmentGain", "Weather & ground sounds", 0, 2, 0.05, (v: number) => `${Math.round(v * 100)}%`],
              ["voiceGain", "Players, officials, bench & PA", 0, 2, 0.05, (v: number) => `${Math.round(v * 100)}%`],
              ["compression", "Broadcast compression", 0, 1, 0.01, (v: number) => `${Math.round(v * 100)}%`],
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
        <div className="spread" style={{ flexWrap: "wrap", gap: 10 }}>
          <h3 style={{ margin: 0 }}>Supporter sections</h3>
          <div className="row tight" style={{ flexWrap: "wrap" }}>
            <select aria-label="Home supporter section" value={stand} onChange={(e) => {
              stopMatchPreview();
              setStand(Number(e.target.value));
            }}>
              {STANDS.map((style, i) => <option key={style.name} value={i}>{style.name}</option>)}
            </select>
            <button type="button" className="secondary small" onClick={() => {
              setLastTest(null);
              previewSupporters(STANDS[stand]);
            }}>Preview home end</button>
            <button type="button" className="secondary small" onClick={stopMatchPreview}>Stop</button>
          </div>
        </div>
        <p className="muted small" style={{ marginBottom: 0 }}>
          Each club has its own clapping and response timing based on its league country.
          Older matches without country data use mixed stands.
        </p>
        <h3 style={{ margin: "14px 0 6px" }}>Compare match sound</h3>
        <p className="muted small" style={{ margin: "0 0 10px" }}>
          Choose a crowd size to hear two passes and a late goal. The home end uses the selection above.
          Each occupied ground is 80% full, with 8% visiting fans. An empty ground removes supporters and keeps pitch sounds and weather.
        </p>
        <div style={{ display: "grid", gap: 10, gridTemplateColumns: "repeat(auto-fit, minmax(185px, 1fr))", marginBottom: 12 }}>
          <label className="small" style={{ display: "grid", gap: 4 }}>
            Away supporters
            <select value={visitors} onChange={(e) => { stopMatchPreview(); setVisitors(Number(e.target.value)); }}>
              {STANDS.map((style, i) => <option key={style.name} value={i}>{style.name}</option>)}
            </select>
          </label>
          <label className="small" style={{ display: "grid", gap: 4 }}>
            Roof coverage
            <select value={cover} onChange={(e) => { stopMatchPreview(); setCover(Number(e.target.value)); }}>
              <option value={0}>Open stands</option>
              <option value={60}>60% covered</option>
              <option value={100}>Fully covered stands</option>
            </select>
          </label>
          <label className="small" style={{ display: "grid", gap: 4 }}>
            Listening position
            <select value={seat} onChange={(e) => { stopMatchPreview(); setSeat(e.target.value as keyof typeof listeningPoints); }}>
              {Object.keys(listeningPoints).map((name) => <option key={name}>{name}</option>)}
            </select>
          </label>
          <label className="small" style={{ display: "grid", gap: 4 }}>
            Weather
            <select value={weather} onChange={(e) => { stopMatchPreview(); setWeather(e.target.value); }}>
              <option value="clear">Clear</option><option value="wind">Wind</option>
              <option value="rain">Rain</option><option value="snow">Snow</option>
            </select>
          </label>
          <label className="small" style={{ display: "grid", gap: 4 }}>
            Surface
            <select value={surface} onChange={(e) => { stopMatchPreview(); setSurface(e.target.value as typeof surface); }}>
              <option value="grass">Grass</option><option value="hybrid">Hybrid</option><option value="artificial">Artificial</option>
            </select>
          </label>
          <label className="small" style={{ display: "grid", gap: 4 }}>
            Pitch condition
            <select value={pitch} onChange={(e) => { stopMatchPreview(); setPitch(Number(e.target.value)); }}>
              <option value={75}>Good</option><option value={25}>Worn</option>
            </select>
          </label>
          <label className="small" style={{ display: "grid", gap: 4 }}>
            Scoring team
            <select value={awayGoal ? "away" : "home"} onChange={(e) => { stopMatchPreview(); setAwayGoal(e.target.value === "away"); }}>
              <option value="home">Home</option>
              <option value="away">Away</option>
            </select>
          </label>
        </div>
        <div className="row tight" style={{ flexWrap: "wrap" }}>
          {[0, 40, 400, 3000, 20000, 80000].map((count) => (
            <button key={count} type="button" className="secondary small" onClick={() => {
              setLastTest(null);
              previewAttendance(count, STANDS[stand], STANDS[visitors], cover, listeningPoints[seat], awayGoal ? 1 : 0, { weather, surface, pitchCondition: pitch });
            }}>{count ? count.toLocaleString() + " fans" : "Empty ground"}</button>
          ))}
          <button type="button" className="secondary small" onClick={stopMatchPreview}>Stop</button>
        </div>
      </section>

      <MatchAudioLab customKick={!!cfg.slots.sfx_kick?.customName} />

      <section className="card" style={{ padding: 14 }}>
        <h3 style={{ margin: 0 }}>Optional PA welcome</h3>
        <p className="muted small">Play up to eight seconds of your own announcement at opening kick-off in an occupied ground.</p>
        <div className="row tight" style={{ flexWrap: "wrap" }}>
          <input type="file" aria-label="PA welcome" accept=".ogg,.mp3,.wav" onChange={e => {
            void onUpload("pa", e.target.files?.[0] ?? null);
            e.target.value = "";
          }} />
          {cfg.slots.pa?.customName && <>
            <span className="small">{cfg.slots.pa.customName}</span>
            <button type="button" className="secondary small" onClick={previewOpening}>Preview welcome</button>
            <button type="button" className="secondary small" onClick={stopMatchPreview}>Stop</button>
            <button type="button" className="secondary small" onClick={() => void onClearCustom("pa")}>Remove welcome</button>
          </>}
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
                    const id = slotInfo.id;
                    const sc = getSlotConfig(cfg, id);
                    const takes = matchSoundTakes[id];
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
                              {sc.customName ?? `${takes.length} versions`}
                            </span>
                          </div>
                          <div className="muted small">{slotInfo.description}</div>
                          {!sc.customName && (
                            <div style={{ display: "flex", flexWrap: "wrap", gap: 6, marginTop: 6 }}>
                              <select
                                className="small"
                                aria-label={`${slotInfo.label} preview version`}
                                value={choices[id] ?? ""}
                                onChange={(e) => {
                                  const value = e.target.value;
                                  setChoices((prev) => ({ ...prev, [id]: value === "" ? undefined : Number(value) }));
                                }}
                              >
                                <option value="">Shuffle</option>
                                {takes.map((t, i) => <option key={t.name} value={i}>{t.name}</option>)}
                              </select>
                              {id === "sfx_whistle" && (
                                <select
                                  className="small"
                                  aria-label="Referee call"
                                  value={call}
                                  onChange={(e) => setCall(e.target.value as WhistleCall)}
                                >
                                  {Object.entries(CALLS).map(([value, label]) => <option key={value} value={value}>{label}</option>)}
                                </select>
                              )}
                            </div>
                          )}
                          {lastTest?.id === id && (
                            <div className="muted small" role="status">Last test · {lastTest.name}</div>
                          )}
                        </div>

                        <div className="row tight">
                          <button
                            type="button"
                            className="secondary small"
                            disabled={sc.muted}
                            onClick={() => onTest(id)}
                            data-tip="Preview this sound"
                          >
                            ▶ Test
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
