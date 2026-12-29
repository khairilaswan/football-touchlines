import { useEffect, useRef, useState } from "react";
import { api } from "../../../api";
import type { ConfrontView, LiveSnapshot, MatchListener, MatchPeople } from "../../../types";
import { answers, sayLines } from "../../../voice/say";
import { listenerKey, suggestions } from "./listeners";
import { VoiceBadge } from "./TeamTalk";

const groups: [string, MatchListener["kind"][]][] = [
  ["On the pitch", ["player"]],
  ["Substitutes", ["sub"]],
  ["Staff", ["staff"]],
  ["Officials", ["referee", "fourth_official"]],
  ["Stands", ["supporters"]],
];

interface Props {
  active: boolean;
  disabled: boolean;
  snapshot: LiveSnapshot;
  atFrame?: number;
  onSnapshot: (s: LiveSnapshot) => void;
  onTouch?: (v: ConfrontView) => void;
  onSpeech: (speaker: string, words: string) => void;
}

export default function MatchTalk({ active, disabled, snapshot, atFrame, onSnapshot, onTouch, onSpeech }: Props) {
  const [people, setPeople] = useState<MatchPeople | null>(null);
  const [selected, setSelected] = useState("");
  const [text, setText] = useState("");
  const [pending, setPending] = useState(false);
  const [error, setError] = useState("");
  const [reload, setReload] = useState(0);
  const [voiceByKey, setVoiceByKey] = useState<Record<string, string>>({});
  const log = useRef<HTMLDivElement>(null);
  const mounted = useRef(true);
  const input = useRef<HTMLInputElement>(null);
  const roster = snapshot.players.filter(p => p.on_pitch).map(p => p.id).join(",");
  const current = people?.contacts.find(p => listenerKey(p.listener) === selected);
  const thread = people?.exchanges.filter(e => listenerKey(e.listener) === selected) ?? [];

  useEffect(() => {
    mounted.current = true;
    return () => { mounted.current = false; };
  }, []);
  useEffect(() => {
    if (!active || disabled || pending) return;
    let alive = true;
    api.matchPeople().then(panel => {
      if (!alive) return;
      setPeople(panel);
      const first = panel.contacts.find(p => !p.blocked) ?? panel.contacts[0];
      // Never redirect a draft if the selected player went off.
      if (first) setSelected(k => k || listenerKey(first.listener));
    }, e => {
      if (alive) setError(String(e));
    });
    return () => { alive = false; };
  }, [active, disabled, pending, roster, snapshot.minute, reload]);

  useEffect(() => {
    if (log.current) log.current.scrollTop = log.current.scrollHeight;
  }, [active, selected, thread.length, pending, error]);

  async function send() {
    const words = text.trim();
    if (disabled || !current || current.blocked || !words || pending) return;
    setPending(true);
    setError("");
    try {
      const r = await api.matchWord(current.listener, words, atFrame);
      if (!mounted.current) return;
      onSnapshot(r.snapshot);
      onTouch?.(r.view);
      if (r.voice) {
        const key = `${r.exchange.minute}:${r.exchange.words}:${r.exchange.answer}`;
        setVoiceByKey((prev) => ({ ...prev, [key]: r.voice! }));
      }
      setPeople(panel => panel && { ...panel, exchanges: [...panel.exchanges.slice(-47), r.exchange] });
      setText("");
      if (current.listener.kind === "player") onSpeech(current.name, r.exchange.answer);
      sayLines("touchline", answers([{ speaker: current.name, text: r.exchange.answer }], 0), "stadium");
    } catch (e) {
      if (mounted.current) setError(String(e));
    } finally {
      if (mounted.current) setPending(false);
    }
  }

  if (!active) return null;
  if (disabled) return <p className="small muted">Talk opens during play. Use the bench or dressing room during breaks.</p>;
  const isPublic = current && ["referee", "fourth_official", "supporters"].includes(current.listener.kind);
  const unavailable = !current || !!current.blocked || pending;
  return (
    <div className={thread.length ? "match-talk has-replies" : "match-talk"}>
      <form onSubmit={e => { e.preventDefault(); void send(); }}>
        <select aria-label="Talk to" value={selected} disabled={pending} onChange={e => {
          setSelected(e.target.value);
          setText("");
          setError("");
        }}>
          {!current && <option value={selected} disabled>{people ? "Choose someone" : "Loading…"}</option>}
          {groups.map(([title, kinds]) => {
            const contacts = people?.contacts.filter(p => kinds.includes(p.listener.kind));
            return contacts?.length ? <optgroup key={title} label={title}>
              {contacts.map(p => <option key={listenerKey(p.listener)} value={listenerKey(p.listener)}>
                {p.name}{p.role !== p.name ? " · " + p.role : ""}
              </option>)}
            </optgroup> : null;
          })}
        </select>
        {!!thread.length && <select aria-label="Suggested messages" value="" disabled={unavailable} onChange={e => {
          setText(e.target.value);
          input.current?.focus();
        }}>
          <option value="" disabled>Ideas</option>
          {current && suggestions[current.listener.kind].map(words => <option key={words}>{words}</option>)}
        </select>}
        <input ref={input} aria-label="Your message" value={text} maxLength={320} disabled={unavailable}
          placeholder={isPublic ? "This exchange is public…" : "Ask a question or give an instruction…"} onChange={e => setText(e.target.value)} />
        <button className="primary small" disabled={unavailable || !text.trim()}>{pending ? "Waiting…" : "Send"}</button>
      </form>
      {!thread.length && <div className="match-prompts">
        {current && !current.blocked && suggestions[current.listener.kind].map(words =>
          <button key={words} className="secondary small" disabled={pending} onClick={() => {
            setText(words);
            input.current?.focus();
          }}>{words}</button>)}
        {isPublic &&
          <span className="small">Public exchange</span>}
      </div>}
      <div className="match-thread small" ref={log} role="log" aria-label="Conversation">
        {!thread.length && current && !current.blocked && <span className="muted">Play continues while you talk. Clear orders take effect when answered.</span>}
        {thread.map((e, i) => {
          const badgeVoice = voiceByKey[`${e.minute}:${e.words}:${e.answer}`] ?? e.source;
          return (
            <div key={i}>
              <span className="muted">{e.minute}′ You · {e.words}</span>
              <div><strong>{current?.name}</strong> <VoiceBadge voice={badgeVoice} /> {e.answer} <span className="muted">· {e.reaction}</span>
                {e.effect && <> · <span className="match-effect">{e.effect}</span></>}
              </div>
            </div>
          );
        })}
        {current?.blocked && <div>{current.blocked}</div>}
        {error && <div role="alert">{error} <button className="secondary small" onClick={() => { setError(""); setReload(x => x + 1); }}>Refresh</button></div>}
      </div>
    </div>
  );
}
