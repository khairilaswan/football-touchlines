import { useEffect, useRef, useState } from "react";
import { api } from "../../../api";
import type { BenchAsk, BenchPerson, LiveSnapshot, Shout, Who } from "../../../types";
import { Spoken, VoiceBadge } from "./TeamTalk";
import { BRIEF_PHRASES, staffAsks, SUB_ASKS } from "./phrases";
import { sayLines } from "../../../voice/say";
import ChatFace from "../../../ui/ChatFace";
import { EntityLink } from "../../../ui/EntityCard";

const keyOf = (w: Who) => `${w.kind}:${"id" in w ? w.id : 0}`;

interface Line {
  you: boolean;
  text: string;
  /** What happened, for your lines (warming up, a word that landed). */
  landed?: string;
  /** Reply source (local, online, classic). */
  voice?: string;
}

/**
 * The bench, beside the manager while the match goes on: lean over to the
 * assistant or a coach for their read of the game, or talk to the
 * substitutes (warm up, are you ready, a word before you go on). Play does
 * not stop.
 */
export default function BenchChat({
  snapshot,
  atFrame,
  disabled,
  onSnapshot,
}: {
  snapshot: LiveSnapshot;
  atFrame?: number;
  disabled: boolean;
  onSnapshot: (s: LiveSnapshot) => void;
}) {
  const [people, setPeople] = useState<BenchPerson[]>([]);
  const [who, setWho] = useState<string | null>(null);
  const [logs, setLogs] = useState<Record<string, Line[]>>({});
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState<string | null>(null);
  const [showBrief, setShowBrief] = useState(false);
  const end = useRef<HTMLDivElement>(null);

  // Refresh the bench as the minutes tick (warm-ups, who is still free).
  useEffect(() => {
    let stale = false;
    api
      .benchView()
      .then((b) => {
        if (!stale) setPeople(b);
      })
      .catch(() => {});
    return () => {
      stale = true;
    };
  }, [snapshot.minute, snapshot.subs_used[0], snapshot.subs_used[1]]);

  const current = people.find((p) => keyOf(p.who) === who) ?? null;
  useEffect(() => {
    if (who !== null && !current && people.length > 0) setWho(null);
  }, [people, who, current]);
  const log = who ? (logs[who] ?? []) : [];
  useEffect(() => {
    end.current?.scrollIntoView({ block: "nearest" });
  }, [log.length, who]);
  const staff = people.filter((p) => p.who.kind === "staff");
  const subs = people.filter((p) => p.who.kind === "player");

  async function say(words: string, ask: BenchAsk | null = null, tone: Shout | null = null) {
    if (!current || busy || disabled || !words.trim()) return;
    const k = keyOf(current.who);
    const before = logs[k] ?? [];
    setBusy(true);
    setNote(null);
    setText("");
    setShowBrief(false);
    setLogs((l) => ({ ...l, [k]: [...before, { you: true, text: words }] }));
    try {
      const history: [boolean, string][] = before.map((x) => [!x.you, x.text]);
      const r = await api.benchTalk(current.who, words, tone, ask, history, atFrame);
      setPeople(r.bench);
      onSnapshot(r.snapshot);
      setLogs((l) => ({
        ...l,
        [k]: [...before, { you: true, text: words, landed: r.line || undefined }, { you: false, text: r.said.text, voice: r.voice }],
      }));
      // A quiet word in the dugout: their answer, in their voice.
      sayLines("bench", [{ who: current.who, text: r.said.text }], "stadium");
      if (r.ai_note) setNote(r.ai_note);
    } catch (e) {
      setLogs((l) => ({ ...l, [k]: before }));
      setNote(String(e));
    } finally {
      setBusy(false);
    }
  }

  const status = (p: BenchPerson) => {
    if (p.who.kind === "staff") return null;
    if (p.ready) return <span className="tag good">Ready</span>;
    if (p.warming !== null) return <span className="tag">Warming {p.warming}'</span>;
    return <span className="tag muted">Cold</span>;
  };

  return (
    <div className="bench-chat">
      <div className="bench-people">
        {staff.length > 0 && <div className="muted small bench-group">Staff</div>}
        {staff.map((p) => (
          <button key={keyOf(p.who)} className={who === keyOf(p.who) ? "on" : ""} onClick={() => setWho(keyOf(p.who))} data-tip={p.role}>
            <span className="bench-name">{p.name.split(" ").slice(-1)[0]}</span>
            <span className="muted small">{p.role}</span>
          </button>
        ))}
        <div className="muted small bench-group">Substitutes</div>
        {subs.length === 0 && <p className="muted small">Nobody left on the bench.</p>}
        {subs.map((p) => (
          <button
            key={keyOf(p.who)}
            className={who === keyOf(p.who) ? "on" : ""}
            onClick={() => setWho(keyOf(p.who))}
            data-tip={`${p.name}, ${p.role}. Condition ${Math.round((p.condition ?? 1) * 100)}%, ${p.mood ?? "settled"}.${p.briefed ? " Has had his word before going on." : ""}`}
          >
            <span className="bench-name">
              {p.position && <span className={`pos pos-${p.position}`}>{p.position}</span>} {p.name.split(" ").slice(-1)[0]}
              {p.briefed && <span className="tt-done"> ✓</span>}
            </span>
            {status(p)}
          </button>
        ))}
      </div>
      <div className="bench-talk">
        {!current ? (
          <p className="muted small">
            Pick someone on the bench. Ask the assistant or a coach what they make of it, tell a substitute to warm up, ask if he is ready, or have a word before he goes on. The match carries on while you talk.
          </p>
        ) : (
          <>
            <div className="bench-log" aria-live="polite">
              {log.length === 0 && <p className="muted small">{current.who.kind === "staff" ? `Lean over to ${current.name}.` : `${current.name} is on the bench${current.warming !== null ? ", warming up" : ""}.`}</p>}
              {log.map((l, i) => (
                <div key={i} className={`${l.you ? "dock-you" : "dock-them"} dock-line`}>
                  {l.you ? (
                    <>
                      <ChatFace who={{ kind: "user" }} name="You" size={24} reaction={null} />
                      <span className="face-body">
                        <strong>You:</strong> “{l.text}”{l.landed && <span className="muted small"> · {l.landed}</span>}
                      </span>
                    </>
                  ) : (
                    <>
                      <ChatFace who={current.who} name={current.name} size={24} />
                      <span className="face-body">
                        <strong>
                          {current.who.kind !== "user" ? (
                            <EntityLink kind={current.who.kind} id={current.who.id}>
                              {current.name.split(" ").slice(-1)[0]}
                            </EntityLink>
                          ) : (
                            current.name.split(" ").slice(-1)[0]
                          )}
                          :{" "}
                        </strong>
                        <VoiceBadge voice={l.voice} />
                        <Spoken text={l.text} />
                      </span>
                    </>
                  )}
                </div>
              ))}
              {busy && <div className="dock-them muted small">…</div>}
              <div ref={end} />
            </div>
            <div className="bench-asks">
              {current.who.kind === "staff"
                ? staffAsks(current.role).map((q) => (
                    <button key={q} className="secondary small" disabled={busy || disabled} onClick={() => say(q, "advice")}>
                      {q}
                    </button>
                  ))
                : SUB_ASKS.map(([q, ask]) => (
                    <button key={q} className="secondary small" disabled={busy || disabled || (ask === "warm_up" && current.warming !== null) || (ask === "sit_down" && current.warming === null)} onClick={() => say(q, ask)}>
                      {q}
                    </button>
                  ))}
              {current.who.kind === "player" && (
                <button className="secondary small" disabled={busy || disabled || current.briefed} aria-expanded={showBrief} onClick={() => setShowBrief((s) => !s)} data-tip={current.briefed ? "You have already had a word with him." : "A word before he goes on; it lifts (or rattles) him when he comes on."}>
                  Word before he goes on ▾
                </button>
              )}
            </div>
            {showBrief && current.who.kind === "player" && (
              <div className="bench-asks brief">
                {BRIEF_PHRASES.map((p) => (
                  <button key={p.text} className="chip small" disabled={busy || disabled} onClick={() => say(p.text, "brief", p.tone)}>
                    {p.text}
                  </button>
                ))}
              </div>
            )}
            <form
              className="dock-say bench-say"
              onSubmit={(e) => {
                e.preventDefault();
                say(text);
              }}
            >
              <input value={text} onChange={(e) => setText(e.target.value)} placeholder={current.who.kind === "staff" ? "Ask anything… e.g. “Should we change it?”" : "Say anything… e.g. “Get warm, you're going on.”"} disabled={disabled} maxLength={300} aria-label="What you say" />
              <button disabled={disabled || busy || !text.trim()}>{busy ? "…" : "Say"}</button>
            </form>
          </>
        )}
        {note && <p className="muted small">{note}</p>}
      </div>
    </div>
  );
}
