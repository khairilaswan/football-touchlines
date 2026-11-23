import { useEffect, useMemo, useState } from "react";
import { voiceApi, type Utterance, type VoicePerson } from "./api";
import { speak, stop, useVoice } from "./player";
import VoiceSettings from "./VoiceSettings";
import "./voice.css";

const TONES = ["calm", "warm", "firm", "evasive", "sad", "nervous", "annoyed", "excited", "angry"];
const ROOMS: [string, string][] = [
  ["office", "Office"],
  ["phone", "Phone"],
  ["dressing_room", "Dressing room"],
  ["press_room", "Press room"],
  ["training_ground", "Training ground"],
  ["stadium", "Stadium"],
  ["home", "At home"],
  ["none", "No room sound"],
];
const LINES = [
  "Listen, I'm not happy. I came here to play, not to sit on the bench every week.",
  "Brilliant performance today, really. The lads were magnificent from the first whistle.",
  "I'd rather not get into that, to be honest. Ask me again after the window.",
  "We need a left back, and we need one before the deadline. Simple as that.",
];

/**
 * Developer Studio > Voice: hear anyone at the club say anything, in any
 * tone and room, and see how the game clamps the tone to the person. The
 * voice numbers themselves are under Numbers > AI words > Voice.
 */
export default function VoiceLab() {
  const [people, setPeople] = useState<VoicePerson[]>([]);
  const [query, setQuery] = useState("");
  const [pick, setPick] = useState<VoicePerson | null>(null);
  const [text, setText] = useState(LINES[0]);
  const [tone, setTone] = useState("annoyed");
  const [pace, setPace] = useState("normal");
  const [room, setRoom] = useState("office");
  const [last, setLast] = useState<Utterance | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [showSettings, setShowSettings] = useState(false);
  const playing = useVoice();

  useEffect(() => {
    const t = setTimeout(
      () =>
        voiceApi.people(query).then(
          (p) => {
            setPeople(p);
            setError(null);
          },
          (e) => setError(String(e).includes("No career") ? "Start or load a career to test the voices of its people." : String(e)),
        ),
      150,
    );
    return () => clearTimeout(t);
  }, [query]);

  const accents = useMemo(() => {
    const m = new Map<string, number>();
    people.forEach((p) => m.set(p.profile.accent, (m.get(p.profile.accent) ?? 0) + 1));
    return [...m.entries()].sort((a, b) => b[1] - a[1]);
  }, [people]);

  const say = async () => {
    if (!pick) return;
    setError(null);
    try {
      const u = await voiceApi.line(pick.who, text, tone, pace, room);
      if (!u) {
        setError("The voice is off. Pick an engine under Settings below.");
        return;
      }
      setLast(u);
      stop();
      speak(u);
    } catch (e) {
      setError(String(e));
    }
  };

  return (
    <div className="voice-lab">
      <div className="voice-lab-grid">
        <section className="card">
          <h3>People</h3>
          <input placeholder="Search by name, role or accent…" value={query} onChange={(e) => setQuery(e.target.value)} />
          {accents.length > 0 && (
            <p className="small muted">
              Accents here: {accents.map(([a, n]) => `${a} ${n}`).join(" · ")}
            </p>
          )}
          <ul className="plain voice-people">
            {people.map((p) => (
              <li key={p.profile.key}>
                <button className={`member-pick ${pick?.profile.key === p.profile.key ? "active" : ""}`} onClick={() => setPick(p)}>
                  <span className="spread">
                    <span>
                      {playing.who === p.profile.key && <span className="speaking-dot" aria-label="Speaking" />}
                      {p.name} <span className="small muted">{p.role}</span>
                    </span>
                    <span className="small muted">{p.profile.summary}</span>
                  </span>
                </button>
              </li>
            ))}
          </ul>
        </section>
        <section className="card">
          <h3>Say something</h3>
          {pick ? (
            <p className="small">
              <strong>{pick.name}</strong>: {pick.profile.accent} accent ({pick.profile.stock}), speed {pick.profile.speed.toFixed(2)}, pitch{" "}
              {pick.profile.pitch > 0 ? "+" : ""}
              {pick.profile.pitch} cents, temperament {pick.profile.temperament}, fire {Math.round(pick.profile.fire * 100)}%.
            </p>
          ) : (
            <p className="small muted">Pick someone on the left.</p>
          )}
          <textarea rows={3} value={text} onChange={(e) => setText(e.target.value)} />
          <div className="row tight wrap">
            {LINES.map((l, i) => (
              <button key={i} className="link small" onClick={() => setText(l)}>
                Line {i + 1}
              </button>
            ))}
          </div>
          <div className="row tight wrap">
            <label className="field">
              <span>Tone the AI asked for</span>
              <select value={tone} onChange={(e) => setTone(e.target.value)}>
                {TONES.map((t) => (
                  <option key={t}>{t}</option>
                ))}
              </select>
            </label>
            <label className="field">
              <span>Pace</span>
              <select value={pace} onChange={(e) => setPace(e.target.value)}>
                <option>slow</option>
                <option>normal</option>
                <option>fast</option>
              </select>
            </label>
            <label className="field">
              <span>Where</span>
              <select value={room} onChange={(e) => setRoom(e.target.value)}>
                {ROOMS.map(([k, l]) => (
                  <option key={k} value={k}>
                    {l}
                  </option>
                ))}
              </select>
            </label>
          </div>
          <div className="row tight">
            <button disabled={!pick || !text.trim()} onClick={say}>
              Speak
            </button>
            <button className="secondary" onClick={stop} disabled={!playing.speaking}>
              Stop
            </button>
          </div>
          {playing.text && (
            <p className="voice-caption">
              <strong>{playing.speaker}:</strong> {playing.text}
            </p>
          )}
          {last && (
            <table className="small voice-delivery">
              <tbody>
                <tr>
                  <th>Tone used</th>
                  <td>
                    {last.delivery.tone}
                    {last.delivery.tone !== tone && <span className="muted"> (asked {tone}; clamped to the person)</span>}
                  </td>
                </tr>
                <tr>
                  <th>Speed</th>
                  <td>{last.delivery.speed.toFixed(2)}</td>
                </tr>
                <tr>
                  <th>Emotion</th>
                  <td>
                    {last.delivery.emotion.toFixed(2)} <span className="muted">(Chatterbox only; 0.5 is neutral)</span>
                  </td>
                </tr>
                <tr>
                  <th>Sentences</th>
                  <td>{last.clips.length}</td>
                </tr>
                <tr>
                  <th>Engine</th>
                  <td>{last.engine}</td>
                </tr>
              </tbody>
            </table>
          )}
          {playing.error && <p className="error small">{playing.error}</p>}
          {error && <p className="error small">{error}</p>}
          <p className="small muted">The numbers behind this (speed range, emotion caps, when people may shout, pauses) are under Numbers › AI words › Voice.</p>
        </section>
      </div>
      <section className="card">
        <button className="link" onClick={() => setShowSettings((v) => !v)}>
          {showSettings ? "Hide" : "Show"} voice settings and engines
        </button>
        {showSettings && <VoiceSettings />}
      </section>
    </div>
  );
}
