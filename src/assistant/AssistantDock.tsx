import { useEffect, useMemo, useRef, useState } from "react";
import { api, niceDate } from "../api";
import type { Person } from "../types";
import { assistantApi, toSavedChatLines } from "./api";
import MentionText from "../comms/MentionText";
import type { AssistantAction, AssistantLine, AssistantPrefs, AssistantReply, MenuScreen } from "./types";
import { cleanAssistantReply } from "./cleanReply";
import "./assistant.css";
import { sayLines } from "../voice/say";
import { bargeInNow } from "../voice/player";
import Face, { lookFromSeed } from "../components/Face";
import "../ui/chatface.css";

const PERSONA_SHIRT: Record<AssistantPrefs["persona"], string> = { secretary: "#3b5b8c", assistant_manager: "#1f7a4a", analyst: "#5b4a8c" };
const PERSONA_NAME: Record<AssistantPrefs["persona"], string> = { secretary: "Your secretary", assistant_manager: "Your assistant manager", analyst: "Your analyst" };

/** The assistant's face: one look per personality, so it reads as the same person every day. */
function PersonaFace({ persona, size = 30 }: { persona: AssistantPrefs["persona"]; size?: number }) {
  const look = useMemo(() => lookFromSeed(`assistant-${persona}`), [persona]);
  return (
    <span className="chat-face cf-persona" data-mood="none" style={{ width: size, height: size }} role="img" aria-label={PERSONA_NAME[persona]} title={PERSONA_NAME[persona]}>
      <span className="cf-pic">
        <Face look={look} size={size * 1.15} shirt={PERSONA_SHIRT[persona]} />
      </span>
    </span>
  );
}

const PREFS = "fsw.assistant";

/** Reads an answer aloud in the voice of the assistant's personality (when
 * Options > Voice and sound has the assistant on). */
function speakReply(text: string) {
  assistantApi
    .prefs()
    .then((p) => sayLines("assistant", [{ persona: p.persona, text }]))
    .catch(() => sayLines("assistant", [{ persona: "secretary", text }]));
}
const KEEP = 80;

function loadOpen(): boolean {
  try {
    return JSON.parse(localStorage.getItem(PREFS) ?? "{}").open ?? true;
  } catch {
    return true;
  }
}

function loadLog(key: string): AssistantLine[] {
  try {
    const v = JSON.parse(localStorage.getItem(key) ?? "[]");
    return Array.isArray(v) ? v : [];
  } catch {
    return [];
  }
}

const QUICK = ["Sum up the news", "What's on this week?", "Save the game", "Next match"];

const PERSONAS: [AssistantPrefs["persona"], string, string][] = [
  ["secretary", "Secretary", "Warm and organised; leads with your diary, messages and people to call."],
  ["assistant_manager", "Assistant manager", "Football-minded and frank; leads with the squad. Decisions stay yours."],
  ["analyst", "Analyst", "Precise and brief; leads with form and the game's own numbers."],
];

/** The assistant's settings: who it is, its language, what it remembers, light mode. */
function AssistantSettings({ onClose }: { onClose: () => void }) {
  const [p, setP] = useState<AssistantPrefs | null>(null);
  const [err, setErr] = useState<string | null>(null);
  useEffect(() => {
    assistantApi.prefs().then(setP).catch((e) => setErr(String(e)));
  }, []);
  const save = (next: AssistantPrefs) => {
    setP(next);
    assistantApi.setPrefs(next).then(setP).catch((e) => setErr(String(e)));
  };
  if (!p) return <div className="assistant-settings muted small">{err ?? "Loading…"}</div>;
  return (
    <div className="assistant-settings">
      <div className="assistant-settings-row">
        <strong className="small">Personality</strong>
        <div className="assistant-personas">
          {PERSONAS.map(([k, label, tip]) => (
            <button key={k} className={`secondary small ${p.persona === k ? "active" : ""}`} data-tip={tip} aria-pressed={p.persona === k} onClick={() => save({ ...p, persona: k })}>
              {label}
            </button>
          ))}
        </div>
      </div>
      <label className="assistant-settings-row">
        <strong className="small">Reply language</strong>
        <input
          defaultValue={p.language}
          placeholder="English"
          maxLength={30}
          data-tip="With the AI on, replies come in this language (names and screens stay as they are). Leave empty for English."
          onBlur={(e) => e.target.value.trim() !== p.language && save({ ...p, language: e.target.value })}
        />
      </label>
      <label className="assistant-settings-row">
        <strong className="small">Light mode</strong>
        <select value={p.light} onChange={(e) => save({ ...p, light: e.target.value as AssistantPrefs["light"] })} data-tip="Simple asks (open a screen, save, continue, the news, the diary) are answered at once from the menu without the AI. Auto turns it on for PCs without room for a model on the graphics card.">
          <option value="auto">Auto{p.light === "auto" ? (p.light_now ? " (on for this PC)" : " (off for this PC)") : ""}</option>
          <option value="on">On</option>
          <option value="off">Off</option>
        </select>
      </label>
      <div className="assistant-settings-row column">
        <strong className="small">Remembered preferences</strong>
        {p.notes.length === 0 ? (
          <span className="muted small">Nothing yet. Say “remember that…” or just tell me how you like things done.</span>
        ) : (
          <ul className="assistant-notes">
            {p.notes.map((n, i) => (
              <li key={i}>
                <span className="small">{n}</span>
                <button className="link small" onClick={() => save({ ...p, notes: p.notes.filter((_, j) => j !== i) })} aria-label={`Forget: ${n}`}>
                  Forget
                </button>
              </li>
            ))}
          </ul>
        )}
      </div>
      {err && <div className="muted small">{err}</div>}
      <div className="assistant-settings-row">
        <span className="spacer" />
        <button className="secondary small" onClick={onClose}>
          Done
        </button>
      </div>
    </div>
  );
}

/**
 * The assistant, pinned to the bottom of the career screen. It can be
 * collapsed to a slim bar. `onAction` carries out what the assistant asks
 * for (open a screen, save, a call) and may return a note to show.
 */
export type AssistantDockSide = "bottom" | "right";

export function loadAssistantDockSide(): AssistantDockSide {
  try {
    return localStorage.getItem("fsw.assistant.dock") === "right" ? "right" : "bottom";
  } catch {
    return "bottom";
  }
}

export default function AssistantDock({
  logKey,
  date,
  screens,
  onAction,
  onChanged,
  disabled,
  dock = "bottom",
  onDockChange,
  onLayoutChange,
}: {
  /** Where this career's conversation is kept. */
  logKey: string;
  date: string;
  /** The menu this seat can open: key, label and what each screen is for. */
  screens: MenuScreen[];
  onAction: (a: AssistantAction) => Promise<string | void> | string | void;
  onChanged: () => void;
  disabled?: boolean;
  /** Dock position: bottom bar (default) or right-side docked panel. */
  dock?: AssistantDockSide;
  onDockChange?: (side: AssistantDockSide) => void;
  /** Notifies host layout when dock side, open, or expanded size changes (so floating controls never overlap). */
  onLayoutChange?: (state: { dock: AssistantDockSide; open: boolean; expanded: boolean }) => void;
}) {
  const storeKey = `${PREFS}.log.${logKey}`;
  const [open, setOpen] = useState(loadOpen);
  const [expanded, setExpanded] = useState(() => {
    try {
      return localStorage.getItem("fsw.assistant.expanded") === "1";
    } catch {
      return false;
    }
  });
  const toggleExpand = () => {
    setExpanded((v) => {
      const next = !v;
      try {
        localStorage.setItem("fsw.assistant.expanded", next ? "1" : "0");
      } catch {
        /* ignore */
      }
      return next;
    });
  };
  const toggleDock = () => {
    const next: AssistantDockSide = dock === "right" ? "bottom" : "right";
    try {
      localStorage.setItem("fsw.assistant.dock", next);
    } catch {
      /* ignore */
    }
    onDockChange?.(next);
  };
  useEffect(() => {
    onLayoutChange?.({ dock, open, expanded });
  }, [dock, open, expanded, onLayoutChange]);
  const [log, setLog] = useState<AssistantLine[]>([]);
  const [loaded, setLoaded] = useState(false);
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [people, setPeople] = useState<Person[]>([]);
  const [pick, setPick] = useState(0);
  const [settings, setSettings] = useState(false);
  // The personality picks the face beside its replies; re-read when the settings close.
  const [persona, setPersona] = useState<AssistantPrefs["persona"]>("secretary");
  useEffect(() => {
    if (settings) return;
    assistantApi
      .prefs()
      .then((p) => setPersona(p.persona))
      .catch(() => {});
  }, [settings]);
  const input = useRef<HTMLInputElement>(null);
  const end = useRef<HTMLDivElement>(null);
  const nextId = useRef(1);
  const hydratedLogRef = useRef<AssistantLine[] | null>(null);

  // Load this save's chat log from the career save file (falls back to save-scoped localStorage only in web preview).
  useEffect(() => {
    let live = true;
    setLoaded(false);
    setLog([]);
    hydratedLogRef.current = null;
    nextId.current = 1;
    assistantApi
      .log()
      .then((saved) => {
        if (!live) return;
        const hydrated: AssistantLine[] = (Array.isArray(saved) ? saved : []).map((l, idx) => ({
          id: idx + 1,
          mine: !!l.mine,
          text: l.text,
          date: l.date,
          briefing: !!l.briefing,
          ai_note: l.ai_note ?? undefined,
        }));
        nextId.current = hydrated.length + 1;
        hydratedLogRef.current = hydrated;
        setLog(hydrated);
        setLoaded(true);
      })
      .catch(() => {
        if (!live) return;
        const fallback = loadLog(storeKey);
        nextId.current = fallback.reduce((m, l) => Math.max(m, l.id), 0) + 1;
        hydratedLogRef.current = fallback;
        setLog(fallback);
        setLoaded(true);
      });
    return () => {
      live = false;
    };
  }, [storeKey]);

  useEffect(() => {
    localStorage.setItem(PREFS, JSON.stringify({ open }));
  }, [open]);

  useEffect(() => {
    if (!loaded || log === hydratedLogRef.current) return;
    const trimmed = log.slice(-KEEP);
    try {
      localStorage.setItem(storeKey, JSON.stringify(trimmed));
    } catch {
      /* ignore */
    }
    assistantApi.setLog(toSavedChatLines(trimmed)).catch(() => undefined);
  }, [log, storeKey, loaded]);

  useEffect(() => {
    if (open) end.current?.scrollIntoView({ block: "end" });
  }, [log.length, open, busy]);

  // A short briefing each new day. It replaces yesterday's if nothing was said since.
  // Only fetch when the dock is open (after first paint) so a collapsed dock never
  // competes with initial career load or wakes a local LLM in the background.
  useEffect(() => {
    if (!loaded || !open) return;
    if (log.some((l) => l.briefing && l.date === date)) return;
    let live = true;
    const timer = window.setTimeout(() => {
      assistantApi
        .briefing()
        .then((r) => {
          if (!live) return;
          setLog((prev) => {
            if (prev.some((l) => l.briefing && l.date === date)) return prev;
            const last = prev[prev.length - 1];
            const base = last?.briefing ? prev.slice(0, -1) : prev;
            return [...base, { id: nextId.current++, mine: false, text: r.text, date, briefing: true }];
          });
        })
        .catch(() => undefined);
    }, 300);
    return () => {
      live = false;
      window.clearTimeout(timer);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [date, loaded, open]);

  // Ctrl+J opens the assistant and puts the cursor in it. (Ctrl+K is Go to,
  // which hands anything it cannot find to the assistant: fsw-assistant-ask.)
  const sendRef = useRef<(words: string) => void>(() => undefined);
  useEffect(() => {
    const focus = () => {
      setOpen(true);
      setTimeout(() => input.current?.focus(), 0);
    };
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "j") {
        e.preventDefault();
        focus();
      }
    };
    const onAsk = (e: Event) => {
      const words = String((e as CustomEvent).detail ?? "").trim();
      focus();
      if (words) sendRef.current(words);
    };
    window.addEventListener("keydown", onKey);
    window.addEventListener("fsw-assistant-ask", onAsk);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("fsw-assistant-ask", onAsk);
    };
  }, []);

  // "@na" while typing: suggest people.
  const mention = useMemo(() => {
    const m = /@([^@]{1,30})$/.exec(text);
    return m && !m[1].includes("  ") ? m[1].trimStart() : null;
  }, [text]);

  useEffect(() => {
    if (mention === null || mention.length < 2) {
      setPeople([]);
      return;
    }
    let live = true;
    const t = setTimeout(() => {
      api
        .knowledgePeople(mention)
        .then((p) => live && (setPeople(p.filter((x) => x.who.kind !== "user").slice(0, 8)), setPick(0)))
        .catch(() => undefined);
    }, 120);
    return () => {
      live = false;
      clearTimeout(t);
    };
  }, [mention]);

  const choose = (p: Person) => {
    setText((t) => t.replace(/@([^@]{1,30})$/, `@${p.name} `));
    setPeople([]);
    input.current?.focus();
  };

  const add = (line: Omit<AssistantLine, "id" | "date">) => setLog((prev) => [...prev, { ...line, id: nextId.current++, date }]);

  /** Takes a job's yes/no buttons off once answered. */
  const settle = (job: AssistantAction) =>
    setLog((prev) => prev.map((l) => (l.buttons?.some((b) => b.action === job) ? { ...l, buttons: [] } : l)));

  async function act(a: AssistantAction) {
    if (a.kind === "ask") {
      await send(a.text, true);
      return;
    }
    if (a.kind === "dismiss") {
      settle(a);
      add({ mine: false, text: "Okay, I'll leave it." });
      return;
    }
    if (a.kind === "do") {
      settle(a);
      setBusy(true);
      try {
        const r = await assistantApi.doJob(a.job, screens);
        add({ mine: false, text: r.text, buttons: r.buttons });
        speakReply(r.text);
        if (r.changed) onChanged();
      } catch (e) {
        add({ mine: false, text: String(e) });
      } finally {
        setBusy(false);
      }
      return;
    }
    try {
      const note = await onAction(a);
      if (note) add({ mine: false, text: note });
    } catch (e) {
      add({ mine: false, text: String(e) });
    }
  }

  async function send(words: string, quiet = false) {
    const say = words.trim();
    if (!say || busy) return;
    if (!quiet) setText("");
    setPeople([]);
    add({ mine: true, text: say });
    setBusy(true);
    let reply: AssistantReply | null = null;
    try {
      // The conversation so far, for the AI (briefings are left out).
      const history: [boolean, string][] = log.filter((l) => !l.briefing).slice(-8).map((l) => [l.mine, l.text]);
      reply = await assistantApi.say(say, screens, history);
      const cleanText = cleanAssistantReply(reply.text);
      add({ mine: false, text: cleanText, buttons: reply.buttons, redirect: reply.redirect, ai_note: reply.ai_note });
      speakReply(cleanText);
    } catch (e) {
      add({ mine: false, text: `Something went wrong: ${String(e)}` });
    } finally {
      setBusy(false);
    }
    if (reply) {
      if (reply.changed) onChanged();
      for (const a of reply.run) await act(a);
    }
  }

  const onKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (people.length > 0) {
      if (e.key === "ArrowDown") {
        e.preventDefault();
        setPick((i) => (i + 1) % people.length);
        return;
      }
      if (e.key === "ArrowUp") {
        e.preventDefault();
        setPick((i) => (i - 1 + people.length) % people.length);
        return;
      }
      if (e.key === "Enter" || e.key === "Tab") {
        e.preventDefault();
        choose(people[pick]);
        return;
      }
      if (e.key === "Escape") {
        setPeople([]);
        return;
      }
    }
    if (e.key === "Enter") send(text);
    if (e.key === "Escape") setOpen(false);
  };

  sendRef.current = (w) => {
    if (!disabled) void send(w);
  };
  const last = [...log].reverse().find((l) => !l.mine);

  const isRight = dock === "right";

  if (!open) {
    if (isRight) {
      return (
        <section className="assistant-dock dock-right closed" aria-label="Assistant">
          <button
            type="button"
            className="assistant-rail"
            onClick={() => setOpen(true)}
            data-tip="Open docked assistant (Ctrl+J)"
            aria-label="Open docked assistant"
          >
            <span className="assistant-dot" aria-hidden />
            <span className="assistant-rail-label">Assistant</span>
            <span className="assistant-chevron" aria-hidden>
              ◂
            </span>
          </button>
        </section>
      );
    }
    return (
      <section className="assistant-dock closed" aria-label="Assistant">
        <button type="button" className="assistant-bar" onClick={() => setOpen(true)} data-tip="Open the assistant (Ctrl+J)">
          <span className="assistant-dot" aria-hidden />
          <strong>Assistant</strong>
          <span className="muted small assistant-preview">{last ? last.text.split("\n")[0] : "Ask me to open screens, save, sum up the news or contact people"}</span>
          <span className="assistant-chevron" aria-hidden>
            ▴
          </span>
        </button>
      </section>
    );
  }

  return (
    <section
      className={`assistant-dock ${isRight ? "dock-right" : "dock-bottom"} ${expanded ? "expanded" : ""}`}
      aria-label="Assistant"
      data-dock={dock}
    >
      <header className="assistant-head">
        <span className="assistant-dot" aria-hidden />
        <strong>Assistant</strong>
        {!isRight && <span className="muted small">Errands, diary and contacts. Football decisions stay with the people in charge.</span>}
        <span className="spacer" />
        <button type="button" className="link small" onClick={() => setSettings((v) => !v)} data-tip="Personality, reply language, remembered preferences and light mode" aria-expanded={settings}>
          Settings
        </button>
        <button
          type="button"
          className="link small"
          onClick={() => {
            setLog([]);
            try {
              localStorage.removeItem(storeKey);
            } catch {
              /* ignore */
            }
            assistantApi.setLog([]).catch(() => undefined);
          }}
          data-tip="Clear this conversation"
        >
          Clear
        </button>
        {onDockChange && (
          <button
            type="button"
            className="secondary assistant-toggle assistant-dock-btn"
            onClick={toggleDock}
            data-tip={isRight ? "Dock assistant to bottom" : "Dock assistant to right side"}
            aria-label={isRight ? "Dock assistant to bottom" : "Dock assistant to right side"}
          >
            {isRight ? (
              <svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" aria-hidden>
                <rect x="1.5" y="2" width="13" height="12" rx="1.8" />
                <line x1="1.5" y1="10" x2="14.5" y2="10" />
                <rect x="2.5" y="10.5" width="11" height="2.8" fill="currentColor" stroke="none" opacity="0.55" />
              </svg>
            ) : (
              <svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" aria-hidden>
                <rect x="1.5" y="2" width="13" height="12" rx="1.8" />
                <line x1="10" y1="2" x2="10" y2="14" />
                <rect x="10.5" y="2.8" width="3.2" height="10.4" fill="currentColor" stroke="none" opacity="0.55" />
              </svg>
            )}
          </button>
        )}
        <button
          type="button"
          className="secondary assistant-toggle"
          onClick={toggleExpand}
          data-tip={
            isRight
              ? expanded
                ? "Restore sidebar width"
                : "Widen assistant sidebar"
              : expanded
                ? "Restore assistant height"
                : "Expand assistant chat"
          }
          aria-label={
            isRight
              ? expanded
                ? "Restore sidebar width"
                : "Widen assistant sidebar"
              : expanded
                ? "Restore assistant height"
                : "Expand assistant chat"
          }
        >
          {expanded ? "⤡" : "⤢"}
        </button>
        <button
          type="button"
          className="secondary assistant-toggle"
          onClick={() => setOpen(false)}
          data-tip="Hide the assistant (Esc)"
          aria-label="Hide the assistant"
        >
          {isRight ? "▸" : "▾"}
        </button>
      </header>
      {settings && <AssistantSettings onClose={() => setSettings(false)} />}
      <div className="assistant-log" role="log" aria-live="polite">
        {log.map((l, i) => {
          const newDay = i === 0 || log[i - 1].date !== l.date;
          return (
            <div key={l.id}>
              {newDay && <div className="assistant-day muted small">{niceDate(l.date)}</div>}
              <div className={`assistant-line ${l.mine ? "mine" : "theirs"} ${l.redirect ? "declined" : ""}`}>
                {!l.mine && <PersonaFace persona={persona} />}
                <div className="assistant-bubble">
                  {l.redirect && (
                    <div className="assistant-redirect small">
                      {l.redirect.who ? `Ask ${l.redirect.name}` : "Your call"} · {l.redirect.topic}
                    </div>
                  )}
                  <div className="assistant-text"><MentionText text={l.mine ? l.text : cleanAssistantReply(l.text)} /></div>
                  {l.ai_note && <div className="muted small assistant-readas">{l.ai_note}</div>}
                  {l.buttons && l.buttons.length > 0 && (
                    <div className="assistant-buttons">
                      {l.buttons.map((b, j) => (
                        <button key={j} className="secondary small" disabled={busy || disabled} onClick={() => act(b.action)}>
                          {b.label}
                        </button>
                      ))}
                    </div>
                  )}
                </div>
              </div>
            </div>
          );
        })}
        {busy && (
          <div className="assistant-line theirs">
            <PersonaFace persona={persona} />
            <div className="assistant-bubble muted">…</div>
          </div>
        )}
        <div ref={end} />
      </div>
      <div className="assistant-input">
        {people.length > 0 && (
          <ul className="assistant-mentions" role="listbox">
            {people.map((p, i) => (
              <li key={`${p.who.kind}-${"id" in p.who ? p.who.id : 0}`}>
                <button className={`assistant-mention ${i === pick ? "active" : ""}`} onMouseDown={(e) => (e.preventDefault(), choose(p))} role="option" aria-selected={i === pick}>
                  <strong>{p.name}</strong> <span className="muted small">{p.role}</span>
                </button>
              </li>
            ))}
          </ul>
        )}
        <div className="assistant-quick">
          {QUICK.map((q) => (
            <button key={q} className="secondary small" onClick={() => send(q)} disabled={busy || disabled}>
              {q}
            </button>
          ))}
        </div>
        <div className="assistant-row">
          <input
            ref={input}
            value={text}
            onChange={(e) => {
              setText(e.target.value);
              bargeInNow();
            }}
            onKeyDown={onKeyDown}
            placeholder="Ask your assistant… type @ to mention someone"
            disabled={disabled}
            aria-label="Message your assistant"
          />
          <button onClick={() => send(text)} disabled={busy || disabled || !text.trim()}>
            Send
          </button>
        </div>
      </div>
    </section>
  );
}
