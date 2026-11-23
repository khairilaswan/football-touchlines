import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import { voiceApi, type VoiceConfig, type VoiceEngine, type VoiceProgress, type VoiceSettings as Settings } from "./api";
import { speak, stop } from "./player";
import { voiceConfigChanged } from "./say";
import "./voice.css";

const SAMPLE = "Morning, boss. I've had a look at the lads this week, and to be honest, I think we're ready for Saturday.";

/**
 * Options > Voice and sound: which voice engine reads people's words aloud
 * (none, the built-in one, Chatterbox for emotion, or the player's own
 * speech server), installs, what is read, the match crowd and voice input.
 */
export default function VoiceSettings() {
  const [s, setS] = useState<Settings | null>(null);
  const [cfg, setCfg] = useState<VoiceConfig | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [progress, setProgress] = useState<VoiceProgress | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);
  const [note, setNote] = useState<string | null>(null);

  const take = (v: Settings) => {
    setS(v);
    setCfg(v.config);
  };

  useEffect(() => {
    voiceApi.settings().then(take, (e) => setError(String(e)));
    const off = listen<VoiceProgress>("voice-progress", (e) => setProgress(e.payload));
    return () => {
      off.then((f) => f());
    };
  }, []);

  // The server loads its model in the background: check on it until it is ready.
  useEffect(() => {
    if (!s?.status.server_running || s.status.server_stage === "ready" || s.status.server_stage === "failed") return;
    const t = setTimeout(() => voiceApi.settings().then(setS, () => {}), 3000);
    return () => clearTimeout(t);
  }, [s]);

  if (error && !s) return <p className="error">{error}</p>;
  if (!s || !cfg) return <p className="muted">Checking this PC…</p>;
  const st = s.status;

  const save = async (next: VoiceConfig) => {
    setCfg(next);
    setError(null);
    try {
      const v = await voiceApi.save(next);
      take(v);
      voiceConfigChanged(v.config);
      setSaved(true);
      setTimeout(() => setSaved(false), 1500);
    } catch (e) {
      setError(String(e));
    }
  };

  const run = async (label: string, job: () => Promise<Settings>) => {
    setBusy(label);
    setError(null);
    setProgress(null);
    try {
      take(await job());
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
      setProgress(null);
    }
  };

  const installed = (e: VoiceEngine) => (e === "builtin" ? st.builtin_installed : e === "chatterbox" ? st.chatterbox_installed : true);

  const test = async () => {
    setNote(null);
    try {
      const people = await voiceApi.people();
      const pick = people.find((p) => p.role !== "Player") ?? people[0];
      if (!pick) return setNote("Nobody at the club to test with.");
      const u = await voiceApi.line(pick.who, SAMPLE, "warm", null, "office");
      if (!u) return setNote("Turn a voice on first.");
      stop();
      speak(u);
      setNote(`${pick.name} (${pick.role.toLowerCase()}), ${u.profile.summary}.`);
    } catch {
      setNote("Start or load a career to hear the people in it.");
    }
  };

  return (
    <div className="voice-settings">
      <p className="small muted">
        People can read their lines aloud. The words always stay on screen, and the voice only reads what the game has already checked: it never changes
        what happens. Everyone gets their own made-up voice, with an accent from where they come from.
      </p>
      <p className="small">
        Your PC: {s.hardware.ram_gb} GB memory · {s.hardware.gpu ? `${s.hardware.gpu}${s.hardware.vram_gb ? `, ${s.hardware.vram_gb} GB` : ""}` : "no graphics card found"}.{" "}
        <strong>Suggested: {s.catalogue.engines.find((e) => e.id === s.advice.engine)?.name}.</strong> <span className="muted">{s.advice.reason}</span>
      </p>

      <div className="voice-engines">
        <button className={`choice ${cfg.engine === "off" ? "active" : ""}`} onClick={() => save({ ...cfg, engine: "off" })} aria-pressed={cfg.engine === "off"}>
          <strong>No voice</strong>
          <span className="small muted">Words only, as before.</span>
        </button>
        {s.catalogue.engines.map((e) => (
          <button
            key={e.id}
            className={`choice ${cfg.engine === e.id ? "active" : ""}`}
            onClick={() => installed(e.id) && save({ ...cfg, engine: e.id })}
            aria-pressed={cfg.engine === e.id}
            data-tip={`Licence: ${e.licence}`}
          >
            <strong>
              {e.name} {s.advice.engine === e.id && <span className="tag">Suggested</span>}
            </strong>
            <span className="small muted">{e.about}</span>
            <span className="small">{e.id === "server" ? "" : installed(e.id) ? "Installed" : "Not installed yet"}</span>
          </button>
        ))}
      </div>

      <div className="row tight wrap">
        {!st.builtin_installed && (
          <button disabled={!!busy} onClick={() => run("builtin", () => voiceApi.install("builtin"))}>
            Download the built-in voice ({s.catalogue.kokoro.size_mb + 25} MB)
          </button>
        )}
        {!st.chatterbox_installed && (
          <button className={st.builtin_installed ? "" : "secondary"} disabled={!!busy} onClick={() => run("chatterbox", () => voiceApi.install("chatterbox"))}>
            Install Chatterbox (about {s.catalogue.chatterbox.size_gb} GB)
          </button>
        )}
        <button className="secondary" disabled={!!busy || cfg.engine === "off"} onClick={test}>
          Hear a sample
        </button>
        {saved && <span className="small muted">Saved.</span>}
      </div>
      {busy && (
        <div className="voice-progress">
          <p className="small">
            {progress ? progress.label : "Starting…"}
            {progress?.total ? ` · ${mb(progress.done)} of ${mb(progress.total)} MB` : progress && progress.done > 1000 ? ` · ${mb(progress.done)} MB` : ""}
          </p>
          {progress?.total ? (
            <div className="progress">
              <span style={{ width: `${(100 * progress.done) / progress.total}%` }} />
            </div>
          ) : null}
          {busy === "chatterbox" && <p className="small muted">This takes a while: the game makes its own Python and downloads PyTorch, then the voice model loads on first start.</p>}
        </div>
      )}
      {note && <p className="small">{note}</p>}
      {error && <p className="error small">{error}</p>}

      {(st.server_running || cfg.engine === "chatterbox" || cfg.voice_input) && (st.chatterbox_installed || st.whisper_installed) && (
        <section className="card">
          <h4>Voice server on this PC</h4>
          <p className="small">
            {st.server_running ? (
              <>
                {st.server_stage === "ready" ? "Ready" : st.server_stage === "failed" ? "Failed" : capital(st.server_stage ?? "starting")}
                {st.server_device && <> · on {st.server_device === "cuda" ? "the NVIDIA card" : st.server_device === "mps" ? "the Apple GPU" : "the processor"}</>}
              </>
            ) : (
              "Not running."
            )}
          </p>
          {st.server_error && <p className="error small">{st.server_error}</p>}
          <div className="row tight wrap">
            <label className="field">
              <span>Runs on</span>
              <select value={cfg.device} onChange={(e) => save({ ...cfg, device: e.target.value })}>
                <option value="auto">Pick for me</option>
                <option value="cuda">NVIDIA card</option>
                <option value="mps">Apple GPU</option>
                <option value="cpu">Processor (slow)</option>
              </select>
            </label>
            <button className="secondary" disabled={!!busy} onClick={() => run("restart", voiceApi.restart)}>
              Restart it
            </button>
          </div>
          <p className="small muted">The voice goes first on the graphics card: pictures being drawn wait for a line to finish.</p>
        </section>
      )}

      {cfg.engine === "server" && (
        <section className="card">
          <h4>Your speech server</h4>
          <p className="small muted">Any server with an OpenAI-style speech address (Orpheus-FastAPI, Kokoro-FastAPI and others). People get voices from the list, shared out by who they are.</p>
          <div className="row tight wrap">
            <label className="field grow">
              <span>Address</span>
              <input value={cfg.server_url} onChange={(e) => setCfg({ ...cfg, server_url: e.target.value })} onBlur={() => save(cfg)} />
            </label>
            <label className="field">
              <span>Model</span>
              <input value={cfg.server_model} onChange={(e) => setCfg({ ...cfg, server_model: e.target.value })} onBlur={() => save(cfg)} />
            </label>
          </div>
          <label className="field">
            <span>Voices (comma separated)</span>
            <input value={cfg.server_voices} onChange={(e) => setCfg({ ...cfg, server_voices: e.target.value })} onBlur={() => save(cfg)} />
          </label>
          <label className="check">
            <input type="checkbox" checked={cfg.server_tags} onChange={(e) => save({ ...cfg, server_tags: e.target.checked })} />
            Add sound tags such as &lt;sigh&gt; and &lt;chuckle&gt; (Orpheus reads them)
          </label>
        </section>
      )}

      <section>
        <h4>What is read aloud</h4>
        <p className="small muted">Each part of the game has its own switch. The words always stay on screen.</p>
        <label className="check">
          <input type="checkbox" checked={cfg.chats} onChange={(e) => save({ ...cfg, chats: e.target.checked })} />
          Chats: one-to-one talks, in person and on the phone
        </label>
        <label className="check">
          <input type="checkbox" checked={cfg.meetings} onChange={(e) => save({ ...cfg, meetings: e.target.checked })} />
          Meetings: a voice for everyone in the room
        </label>
        <label className="check">
          <input type="checkbox" checked={cfg.press} onChange={(e) => save({ ...cfg, press: e.target.checked })} />
          Press conferences: the reporters ask their questions aloud
        </label>
        <label className="check">
          <input type="checkbox" checked={cfg.assistant} onChange={(e) => save({ ...cfg, assistant: e.target.checked })} />
          Assistant: answers in its own voice (the secretary, assistant manager and analyst each sound different)
        </label>
        <label className="check">
          <input type="checkbox" checked={cfg.kickfeed} onChange={(e) => save({ ...cfg, kickfeed: e.target.checked })} />
          Kickfeed: a ♪ button on posts and comments reads them in the author's voice
        </label>
        <label className="check">
          <input type="checkbox" checked={cfg.own_voice} onChange={(e) => save({ ...cfg, own_voice: e.target.checked })} />
          My own lines in team talks and on the touchline, in my own voice (from my profile)
        </label>
        <label className="check">
          <input type="checkbox" checked={cfg.short_lines} onChange={(e) => save({ ...cfg, short_lines: e.target.checked })} />
          Short lines only: read just the first sentence of each line (lighter for slower PCs)
        </label>
        <label className="check">
          <input type="checkbox" checked={cfg.barge_in} onChange={(e) => save({ ...cfg, barge_in: e.target.checked })} />
          Stop them talking as soon as I start typing
        </label>
        <label className="check">
          <input type="checkbox" checked={cfg.effects} onChange={(e) => save({ ...cfg, effects: e.target.checked })} />
          Room sound: office echo, the dressing room, the press room and the phone line
        </label>
        <label className="field slider">
          <span>Voice volume {Math.round(cfg.volume * 100)}%</span>
          <input type="range" min={0} max={1} step={0.05} value={cfg.volume} onChange={(e) => setCfg({ ...cfg, volume: Number(e.target.value) })} onMouseUp={() => save(cfg)} onKeyUp={() => save(cfg)} />
        </label>
      </section>

      <section>
        <h4>Match day</h4>
        <label className="check">
          <input type="checkbox" checked={cfg.team_talks} onChange={(e) => save({ ...cfg, team_talks: e.target.checked })} />
          Team talks: what you say, each player's answer, and short reactions from the rest
        </label>
        <label className="check">
          <input type="checkbox" checked={cfg.touchline} onChange={(e) => save({ ...cfg, touchline: e.target.checked })} />
          Touchline: your shouts, players shouting back, the referee, the fourth official and the other bench
        </label>
        <label className="check">
          <input type="checkbox" checked={cfg.bench} onChange={(e) => save({ ...cfg, bench: e.target.checked })} />
          Bench: staff advice and a word with substitutes
        </label>
        {cfg.engine === "chatterbox" && (
          <label className="check">
            <input type="checkbox" checked={cfg.match_light} onChange={(e) => save({ ...cfg, match_light: e.target.checked })} />
            Keep matches light: use the built-in voice on the processor during matches, so the graphics card stays free
          </label>
        )}
        <label className="check">
          <input type="checkbox" checked={cfg.crowd} onChange={(e) => save({ ...cfg, crowd: e.target.checked })} />
          Crowd sound: murmurs, chances, goals, saves, cards and the referee's whistle, following the match
        </label>
        <label className="field slider">
          <span>Crowd volume {Math.round(cfg.crowd_volume * 100)}%</span>
          <input type="range" min={0} max={1} step={0.05} value={cfg.crowd_volume} onChange={(e) => setCfg({ ...cfg, crowd_volume: Number(e.target.value) })} onMouseUp={() => save(cfg)} onKeyUp={() => save(cfg)} />
        </label>
      </section>

      <section>
        <h4>Voice input</h4>
        <p className="small muted">Speak instead of typing in chats ({s.catalogue.whisper.name}, {s.catalogue.whisper.licence}, runs on this PC). What you said goes in the box for you to check first.</p>
        {st.whisper_installed ? (
          <div className="row tight wrap">
            <label className="check">
              <input type="checkbox" checked={cfg.voice_input} onChange={(e) => save({ ...cfg, voice_input: e.target.checked })} />
              Show the Speak button in chats
            </label>
            <label className="field">
              <span>Language</span>
              <select value={cfg.input_language} onChange={(e) => save({ ...cfg, input_language: e.target.value })}>
                <option value="">Work it out</option>
                <option value="en">English</option>
                <option value="ms">Malay</option>
                <option value="es">Spanish</option>
                <option value="pt">Portuguese</option>
                <option value="fr">French</option>
                <option value="de">German</option>
                <option value="it">Italian</option>
              </select>
            </label>
          </div>
        ) : (
          <button className="secondary" disabled={!!busy} onClick={() => run("whisper", () => voiceApi.install("whisper"))}>
            Install voice input (about {s.catalogue.whisper.size_gb} GB)
          </button>
        )}
      </section>

      <section>
        <h4>Space</h4>
        <p className="small">
          Voice downloads: {st.disk_mb} MB. Spoken lines kept for replays: {s.cache_mb} MB (up to {cfg.cache_mb} MB).
        </p>
        <div className="row tight wrap">
          <button className="secondary" disabled={!!busy} onClick={() => run("cache", voiceApi.clearCache)}>
            Clear spoken lines
          </button>
          {st.builtin_installed && (
            <button className="secondary" disabled={!!busy} onClick={() => run("remove", () => voiceApi.remove("builtin"))}>
              Remove the built-in voice
            </button>
          )}
          {st.python_installed && (
            <button className="secondary" disabled={!!busy} onClick={() => run("remove", () => voiceApi.remove("python"))}>
              Remove Chatterbox and voice input
            </button>
          )}
        </div>
      </section>
    </div>
  );
}

function mb(bytes: number) {
  return Math.round(bytes / (1024 * 1024));
}

function capital(s: string) {
  return s.charAt(0).toUpperCase() + s.slice(1);
}
