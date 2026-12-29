import { KeyboardEvent, useEffect, useRef, useState } from "react";
import { api } from "../../../api";
import type {
  GuestOption,
  Id,
  Listening,
  LivePlayer,
  LiveSnapshot,
  Shout,
  TalkPhase,
  TeamTalkLine,
  Who,
} from "../../../types";
import ChatFace from "../../../ui/ChatFace";
import { EntityLink } from "../../../ui/EntityCard";
import ShoutMeter from "./ShoutMeter";
import { teamPhrases, type Phrase } from "./phrases";
import { answers, sayLines, shoutTone } from "../../../voice/say";

/** Tones the manager can force; "auto" reads it from the words. */
const TONES: [Shout | "auto", string][] = [
  ["auto", "Read from my words"],
  ["encourage", "Encouraging"],
  ["praise", "Praising"],
  ["demand_more", "Demanding"],
  ["fire_up", "Fiery"],
  ["calm_down", "Calming"],
  ["focus", "Focused"],
  ["rage", "Raging"],
];

const TONE_NAME: Record<Shout, string> = {
  encourage: "Encouraging",
  praise: "Praising",
  demand_more: "Demanding",
  fire_up: "Fiery",
  calm_down: "Calming",
  focus: "Focused",
  rage: "Raging",
};

/** Something to start from, by when the talk is. */
const OPENERS: Record<TalkPhase, string> = {
  pre_match:
    "e.g. “Stick to the plan, win your battles and enjoy it out there.”",
  half_time:
    "e.g. “That wasn't good enough. I want more from every one of you.”",
  full_time: "e.g. “Proud of that. You worked for each other today.”",
  in_play: "e.g. “Push up, lads, press them!”",
};

/** Strips markdown `*stage directions*` while preserving `[action]` beats and unwrapping single-word emphasis. */
export function stripAsteriskActions(text: string): string {
  return text
    .replace(/\*{1,2}([^*\n]+?)\*{1,2}/g, (match, inner: string, offset: number, full: string) => {
      const trimmed = inner.trim();
      if (!trimmed) return "";
      const beforeEmpty = full.slice(0, offset).trim().length === 0;
      const afterEmpty = full.slice(offset + match.length).trim().length === 0;
      const multiWord = trimmed.split(/\s+/).length >= 2;
      return beforeEmpty || afterEmpty || multiWord ? " " : trimmed;
    })
    .replace(/\s+/g, " ")
    .trim();
}

/** A spoken line; a leading [action] is shown as body language. */
export function Spoken({ text }: { text: string }) {
  const cleaned = stripAsteriskActions(text);
  const parts = cleaned.split(/(\[[^\]]{1,80}\])/g).filter((p) => p.trim());
  return (
    <>
      {parts.map((p, i) =>
        p.startsWith("[") && p.endsWith("]") ? (
          <em key={i} className="tt-action">
            {p.slice(1, -1)}{" "}
          </em>
        ) : (
          <span key={i}>{p}</span>
        ),
      )}
    </>
  );
}

/** A line someone in the dressing room said, with their face. */
function TeamLine({ line, who }: { line: TeamTalkLine; who: Who | null }) {
  return (
    <div className="tt-line them face-line">
      {line.speaker ? <ChatFace who={who} name={line.speaker} size={30} reaction={line.mood} /> : <ChatFace who={null} name="The room" size={30} reaction={null} />}
      <div className="face-body">
        {line.speaker && (
          <span className="tt-speaker">
            {who && who.kind !== "user" ? (
              <EntityLink kind={who.kind} id={who.id}>
                {line.speaker}
              </EntityLink>
            ) : (
              line.speaker
            )}
          </span>
        )}
        <div className="tt-bubble">
          <Spoken text={line.text} />
        </div>
      </div>
    </div>
  );
}

/** Talks given during the current break: who has been spoken to, and the chat so far. */
export interface Talks {
  /** How the team talk landed, once given. */
  team: string | null;
  /** How each one-to-one landed, once given. */
  players: Record<Id, string>;
  /** The conversation with each audience ("team" or a player id). */
  log: Record<string, TeamTalkLine[]>;
  /** Patience each audience has left (0 to 100), once spoken to. */
  patience?: Record<string, number>;
  /** Who else spoke to the team at this break, if anyone. */
  guest?: string | null;
}

export const NO_TALKS: Talks = { team: null, players: {}, log: {}, patience: {}, guest: null };

/** How the room is listening, as a meter. */
export function PatienceMeter({ value }: { value: number }) {
  const state: Listening = value <= 0 ? "tuned_out" : value < 35 ? "restless" : "attentive";
  const label = state === "attentive" ? "Listening" : state === "restless" ? "Getting restless" : "Stopped listening";
  return (
    <div
      className={`patience patience-${state}`}
      data-tip="How much more they will listen to. Every line costs some, long speeches cost more, and an impatient room runs out sooner. Once it is empty, talking on only annoys them."
    >
      <span className="small">
        Patience <strong>{label}</strong>
      </span>
      <span className="patience-bar">
        <span style={{ width: `${Math.max(0, Math.min(100, value))}%` }} />
      </span>
    </div>
  );
}

/** The "@query" being typed just before the caret, if any. */
function atToken(text: string, caret: number): { start: number; query: string } | null {
  const before = text.slice(0, caret);
  const at = before.lastIndexOf("@");
  if (at < 0) return null;
  if (at > 0 && !/\s|\(/.test(before[at - 1])) return null;
  const query = before.slice(at + 1);
  if (query.length > 24 || /[\n@?!,;:.]/.test(query)) return null;
  return { start: at, query };
}

/** Turns the visible "@Name" of each picked player into the markup the game reads. */
function withMarkup(text: string, picked: { id: Id; label: string }[]): string {
  let out = text;
  for (const m of picked) {
    const visible = `@${m.label}`;
    const i = out.indexOf(visible);
    if (i >= 0) out = out.slice(0, i) + `@[${m.label}](player:${m.id})` + out.slice(i + visible.length);
  }
  return out;
}

/**
 * The dressing-room talk: pick the whole team or one player, say what you
 * like, and they answer. The first thing you say to each sets the tone and
 * takes effect; after that you can keep talking.
 */
export default function TeamTalk({
  phase,
  side,
  snapshot,
  players,
  bench = [],
  name,
  talks,
  onTalk,
  onSnapshot,
}: {
  phase: TalkPhase;
  side: number;
  snapshot: LiveSnapshot;
  players: LivePlayer[];
  /** Substitutes in the room, who can be named with @ too. */
  bench?: Id[];
  name: (id: Id) => string;
  talks: Talks;
  onTalk: (t: Talks) => void;
  onSnapshot: (s: LiveSnapshot) => void;
}) {
  const [who, setWho] = useState<Id | null>(null);
  const [text, setText] = useState("");
  const [tone, setTone] = useState<Shout | "auto">("auto");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const key = who === null ? "team" : String(who);
  const log = talks.log[key] ?? [];
  const given = who === null ? talks.team : (talks.players[who] ?? null);
  const end = useRef<HTMLDivElement>(null);
  useEffect(() => {
    end.current?.scrollIntoView({ block: "end" });
  }, [log.length, key]);
  const patience = talks.patience?.[key] ?? 100;
  const diff = snapshot.score[side] - snapshot.score[1 - side];
  const phrases = teamPhrases(phase, diff, who !== null);
  const [phrase, setPhrase] = useState<Phrase | null>(null);

  // @ names: only players picked from the list count, never words that happen to match a name.
  const box = useRef<HTMLTextAreaElement>(null);
  const [picked, setPicked] = useState<{ id: Id; label: string }[]>([]);
  const [tok, setTok] = useState<{ start: number; query: string } | null>(null);
  const [sel, setSel] = useState(0);
  const room = [...players.map((p) => p.id), ...bench.filter((b) => !players.some((p) => p.id === b))];
  const hits =
    tok === null || who !== null
      ? []
      : room
          .map((id) => ({ id, label: name(id) }))
          .filter((m) => m.label.toLowerCase().split(/\s+/).some((w) => w.startsWith(tok.query.toLowerCase())) || m.label.toLowerCase().startsWith(tok.query.toLowerCase()))
          .slice(0, 8);
  function edit(value: string, caret: number) {
    setText(value);
    setPicked((p) => p.filter((m) => value.includes(`@${m.label}`)));
    setTok(who === null ? atToken(value, caret) : null);
    setSel(0);
  }
  function choose(m: { id: Id; label: string }) {
    if (!tok) return;
    const caret = box.current?.selectionStart ?? text.length;
    const next = `${text.slice(0, tok.start)}@${m.label} ${text.slice(caret)}`;
    setText(next);
    setPicked((p) => [...p.filter((x) => x.id !== m.id), m]);
    setTok(null);
    const pos = tok.start + m.label.length + 2;
    requestAnimationFrame(() => {
      box.current?.focus();
      box.current?.setSelectionRange(pos, pos);
    });
  }
  function onKey(e: KeyboardEvent<HTMLTextAreaElement>) {
    if (tok && hits.length > 0) {
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        setSel((s) => (s + (e.key === "ArrowDown" ? 1 : hits.length - 1)) % hits.length);
        return;
      }
      if (e.key === "Enter" || e.key === "Tab") {
        e.preventDefault();
        choose(hits[sel]);
        return;
      }
    }
    if (e.key === "Escape" && tok) {
      e.preventDefault();
      e.stopPropagation();
      setTok(null);
      return;
    }
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      say();
    }
  }

  /** Who said a line, from the name the game gave. */
  const speakerWho = (l: TeamTalkLine): Who | null => {
    if (l.who) return l.who;
    if (!l.speaker) return null;
    const id = room.find((x) => name(x) === l.speaker);
    if (id !== undefined) return { kind: "player", id };
    return guests?.find((g) => g.name === l.speaker)?.who ?? null;
  };

  // Someone else speaks to the team, once per break.
  const [guests, setGuests] = useState<GuestOption[] | null>(null);
  const [guestOpen, setGuestOpen] = useState(false);
  async function openGuests() {
    setGuestOpen((o) => !o);
    if (guests === null) {
      try {
        setGuests(await api.talkGuests());
      } catch (e) {
        setError(String(e));
      }
    }
  }
  async function askGuest(g: GuestOption) {
    if (busy) return;
    setGuestOpen(false);
    setBusy(true);
    setError(null);
    try {
      const r = await api.matchTalkGuest(phase, g.who);
      onSnapshot(r.snapshot);
      const intro: TeamTalkLine = { from: "you", text: `${g.name}, say a few words to the lads.`, landed: r.line };
      const lines: TeamTalkLine[] = r.said.map((s) => ({ from: "players", speaker: s.speaker, text: s.text, who: s.speaker === g.name ? g.who : undefined }));
      const teamLog = talks.log.team ?? [];
      onTalk({ ...talks, guest: g.name, log: { ...talks.log, team: [...teamLog, intro, ...lines] } });
      // The guest's speech in full, then the room's reactions briefly.
      sayLines("team_talks", [{ who: { kind: "user" }, text: intro.text }, ...answers(r.said, 1)], "dressing_room");
      setWho(null);
      if (r.ai_note) setError(r.ai_note);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  async function say() {
    const typed = text.trim();
    if (!typed || busy) return;
    const words = withMarkup(typed, picked);
    const forced: Shout | null = tone !== "auto" ? tone : phrase && typed.includes(phrase.text) ? phrase.tone : null;
    setBusy(true);
    setError(null);
    setPicked([]);
    setPhrase(null);
    setTok(null);
    const mine: TeamTalkLine = { from: "you", text: typed };
    const before = { ...talks, log: { ...talks.log, [key]: [...log, mine] } };
    onTalk(before);
    setText("");
    try {
      const history: [boolean, string][] = log.map((l) => [
        l.from !== "you",
        l.from === "you"
          ? l.text
          : `${l.speaker ? `${l.speaker}: ` : ""}${l.text}`,
      ]);
      const r = await api.matchTalk(phase, who, words, forced, given === null, history);
      onSnapshot(r.snapshot);
      // A room that has stopped listening shows it in their faces.
      const felt = r.listening === "tuned_out" ? -2 : r.listening === "restless" ? -1 : undefined;
      const replies: TeamTalkLine[] = r.said.map((s) => ({
        from: "players",
        speaker: s.speaker,
        text: s.text,
        mood: felt,
      }));
      const youLine: TeamTalkLine = {
        ...mine,
        tone: r.tone,
        landed: r.effect ?? (r.line || null),
      };
      const next: Talks = {
        ...before,
        log: { ...before.log, [key]: [...log, youLine, ...replies] },
        patience: r.patience === null ? before.patience : { ...(before.patience ?? {}), [key]: r.patience },
      };
      if (r.line) {
        if (who === null) next.team = r.line;
        else next.players = { ...next.players, [who]: r.line };
      }
      for (const [id, line] of r.singled) next.players = { ...next.players, [id]: line };
      if (r.ai_note) setError(r.ai_note);
      onTalk(next);
      // Your words in your voice, then each player who answers: a word with
      // one player is heard in full; to the whole team, the first answer in
      // full and the rest briefly.
      sayLines(
        "team_talks",
        [{ who: { kind: "user" }, text: typed, tone: shoutTone(r.tone) }, ...answers(r.said, who === null ? 1 : 3)],
        "dressing_room",
      );
    } catch (e) {
      setError(String(e));
      onTalk({ ...talks, log: { ...talks.log, [key]: log } });
      setText(typed);
    } finally {
      setBusy(false);
    }
  }

  const title =
    phase === "pre_match"
      ? "Pre-match team talk"
      : phase === "half_time"
        ? "Half-time team talk"
        : "Post-match team talk";
  return (
    <div className="teamtalk">
      <aside className="tt-audience">
        <h3>{title}</h3>
        {phase !== "full_time" && (
          <ShoutMeter snapshot={snapshot} side={side} />
        )}
        <PatienceMeter value={patience} />
        <div className="tt-guest">
          <button
            className="secondary small"
            onClick={openGuests}
            disabled={busy || !!talks.guest}
            aria-expanded={guestOpen}
            data-tip={talks.guest ? `${talks.guest} has already spoken at this break.` : "Ask the captain, a senior player or a coach to say a few words to the team. Once per break; how much it lands depends on who he is."}
          >
            {talks.guest ? `${talks.guest.split(" ").slice(-1)[0]} has spoken` : "Ask someone to speak ▾"}
          </button>
          {guestOpen && !talks.guest && (
            <div className="tt-guest-pop" role="menu">
              {guests === null && <p className="muted small">…</p>}
              {guests?.length === 0 && <p className="muted small">Nobody suitable here.</p>}
              {guests?.map((g) => (
                <button key={`${g.who.kind}-${"id" in g.who ? g.who.id : 0}`} role="menuitem" onClick={() => askGuest(g)} data-tip={g.tip}>
                  <strong>{g.name}</strong> <span className="muted small">{g.role}</span>
                </button>
              ))}
            </div>
          )}
        </div>
        <button
          className={who === null ? "on" : ""}
          onClick={() => setWho(null)}
        >
          <span>The whole team</span>
          {talks.team !== null && (
            <span className="tt-done" data-tip={talks.team}>
              ✓
            </span>
          )}
        </button>
        <div className="tt-players">
          {players.map((p) => (
            <button
              key={p.id}
              className={who === p.id ? "on" : ""}
              onClick={() => setWho(p.id)}
            >
              <span className={`pos pos-${p.position}`}>{p.position}</span>
              <span>{name(p.id)}</span>
              {phase !== "pre_match" && (
                <strong className="num">{p.rating.toFixed(1)}</strong>
              )}
              {talks.players[p.id] !== undefined && (
                <span className="tt-done" data-tip={talks.players[p.id]}>
                  ✓
                </span>
              )}
            </button>
          ))}
        </div>
      </aside>
      <section className="tt-chat">
        <div className="tt-log" aria-live="polite">
          {log.length === 0 && (
            <p className="muted small">
              {who === null
                ? "Talk to the whole squad. Type @ to single out a player by name; he answers and takes it personally."
                : `A word with ${name(who)}.`}{" "}
              Say it in your own words or start from a ready-made line. The
              first thing you say sets the tone and takes effect; after that you
              can keep talking, but every line uses up some of their patience.
            </p>
          )}
          {log.map((l, i) =>
            l.from === "you" ? (
              <div key={i} className="tt-line you face-line mine">
                <ChatFace who={{ kind: "user" }} name="You" size={30} reaction={null} />
                <div className="face-body">
                  <div className="tt-bubble">{l.text}</div>
                  {l.tone && (
                    <div className="tt-landed muted small">
                      {TONE_NAME[l.tone]}
                      {l.landed ? ` · ${l.landed}` : ""}
                    </div>
                  )}
                </div>
              </div>
            ) : (
              <TeamLine key={i} line={l} who={speakerWho(l)} />
            ),
          )}
          {busy && <div className="tt-line them muted small">…</div>}
          <div ref={end} />
        </div>
        {error && <p className="muted small">{error}</p>}
        <div className="tt-phrases" aria-label="Ready-made lines">
          {phrases.map((p) => (
            <button
              key={p.text}
              className="chip"
              disabled={busy}
              onClick={() => {
                setPhrase(p);
                setText((t) => (t.trim() ? `${t.trim()} ${p.text}` : p.text));
                box.current?.focus();
              }}
              data-tip="Put this in the box; add to it or @name a player, then say it."
            >
              {p.text}
            </button>
          ))}
        </div>
        <div className="tt-input">
          {tok && hits.length > 0 && (
            <div className="mention-pop tt-mention" role="listbox" aria-label="Name a player">
              <ul>
                {hits.map((m, i) => (
                  <li
                    key={m.id}
                    role="option"
                    aria-selected={i === sel}
                    className={i === sel ? "sel" : ""}
                    onMouseDown={(e) => e.preventDefault()}
                    onMouseEnter={() => setSel(i)}
                    onClick={() => choose(m)}
                  >
                    <strong>{m.label}</strong>
                  </li>
                ))}
              </ul>
              <p className="mention-help">↑ ↓ to choose · Enter to insert · Esc to close</p>
            </div>
          )}
          <textarea
            ref={box}
            rows={2}
            value={text}
            placeholder={who === null ? `${OPENERS[phase]} Type @ to name a player.` : OPENERS[phase]}
            onChange={(e) => edit(e.target.value, e.target.selectionStart ?? e.target.value.length)}
            onKeyDown={onKey}
            aria-label="What you say"
          />
          <div className="row tight">
            <select
              value={tone}
              onChange={(e) => setTone(e.target.value as Shout | "auto")}
              aria-label="Tone"
              data-tip="How you mean it. By default the tone is read from your words."
            >
              {TONES.map(([t, label]) => (
                <option key={t} value={t}>
                  {label}
                </option>
              ))}
            </select>
            <button onClick={say} disabled={busy || !text.trim()}>
              Say it
            </button>
          </div>
        </div>
        {given !== null && (
          <p className="muted small">
            The tone is set for this talk. Anything else you say is just
            conversation.
          </p>
        )}
      </section>
    </div>
  );
}
