import { KeyboardEvent, ReactNode, useEffect, useRef, useState } from "react";
import { commsApi } from "./api";
import MicButton from "../voice/MicButton";
import type { Mention, MentionKind } from "./types";

const FILTERS: [MentionKind[] | null, string][] = [
  [null, "All"],
  [["player"], "Footballers"],
  [["club"], "Clubs"],
  [["nation"], "Nations"],
  [["agent"], "Agents"],
  [["staff"], "Staff"],
  [["owner", "journalist", "referee", "competition"], "Others"],
];

const KIND_LABEL: Record<MentionKind, string> = {
  player: "Footballer",
  club: "Club",
  nation: "Nation",
  agent: "Agent",
  staff: "Staff",
  owner: "Owner",
  journalist: "Journalist",
  referee: "Referee",
  competition: "Competition",
};

/** Turns the visible "@Adam Smith" into the markup the game reads. */
export function toMarkup(text: string, mentions: Mention[]): string {
  let out = text;
  for (const m of mentions) {
    const visible = `@${m.label}`;
    const target = m.code ? `${m.kind}:${m.code}` : `${m.kind}:${m.id}`;
    const i = out.indexOf(visible);
    if (i >= 0) out = out.slice(0, i) + `@[${m.label}](${target})` + out.slice(i + visible.length);
  }
  return out;
}

/** The "@query" being typed just before the caret, if any. */
function token(text: string, caret: number): { start: number; query: string } | null {
  const before = text.slice(0, caret);
  const at = before.lastIndexOf("@");
  if (at < 0) return null;
  if (at > 0 && !/\s|\(/.test(before[at - 1])) return null;
  const query = before.slice(at + 1);
  if (query.length > 30 || /[\n@?!,;:]/.test(query) || /\s{2}/.test(query)) return null;
  return { start: at, query };
}

export interface DraftFill {
  text: string;
  nonce: number;
  triggerMention?: boolean;
}

/**
 * A chat box where typing @ opens a searchable list of footballers, clubs,
 * nations, agents, staff and others. Picked names show as "@Name" and are
 * sent as mentions the game understands.
 */
export default function MentionInput({
  onSubmit,
  disabled,
  placeholder,
  busyLabel,
  submitLabel = "Say",
  autoFocus,
  onTyping,
  voiceInput,
  draft,
  prefix,
}: {
  onSubmit: (markup: string) => void;
  /** The player is typing (the person talking stops, if the voice settings say so). */
  onTyping?: () => void;
  /** Show the microphone (voice input is installed and on). */
  voiceInput?: boolean;
  disabled?: boolean;
  placeholder?: string;
  busyLabel?: string;
  submitLabel?: string;
  autoFocus?: boolean;
  /** Pre-fills the input text (and optionally opens the @mention picker) when nonce changes. */
  draft?: DraftFill | null;
  /** Optional compact control rendered inline before the text input (e.g. tone selector). */
  prefix?: ReactNode;
}) {
  const [text, setText] = useState("");
  const [picked, setPicked] = useState<Mention[]>([]);
  const [tok, setTok] = useState<{ start: number; query: string } | null>(null);
  const [filter, setFilter] = useState(0);
  const [hits, setHits] = useState<Mention[]>([]);
  const [sel, setSel] = useState(0);
  const input = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (!draft) return;
    setText(draft.text);
    setPicked([]);
    const caret = draft.text.length;
    setTok(draft.triggerMention ? token(draft.text, caret) : null);
    requestAnimationFrame(() => {
      input.current?.focus();
      input.current?.setSelectionRange(caret, caret);
    });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [draft?.nonce]);

  useEffect(() => {
    if (!tok) return;
    let stale = false;
    const kinds = FILTERS[filter][0] ?? undefined;
    const t = setTimeout(() => {
      commsApi
        .mentions(tok.query, kinds)
        .then((h) => {
          if (!stale) {
            setHits(h);
            setSel(0);
          }
        })
        .catch(() => setHits([]));
    }, 90);
    return () => {
      stale = true;
      clearTimeout(t);
    };
  }, [tok?.query, tok?.start, filter]);

  const update = (value: string, caret: number) => {
    if (value.length > text.length) onTyping?.();
    setText(value);
    setPicked((p) => p.filter((m) => value.includes(`@${m.label}`)));
    setTok(token(value, caret));
  };

  const choose = (m: Mention) => {
    if (!tok) return;
    const caret = input.current?.selectionStart ?? text.length;
    const next = `${text.slice(0, tok.start)}@${m.label} ${text.slice(caret)}`;
    setText(next);
    setPicked((p) => [...p.filter((x) => x.label !== m.label), m]);
    setTok(null);
    const pos = tok.start + m.label.length + 2;
    requestAnimationFrame(() => {
      input.current?.focus();
      input.current?.setSelectionRange(pos, pos);
    });
  };

  const submit = () => {
    if (!text.trim() || disabled) return;
    onSubmit(toMarkup(text.trim(), picked));
    setText("");
    setPicked([]);
    setTok(null);
  };

  const key = (e: KeyboardEvent<HTMLInputElement>) => {
    if (tok && hits.length > 0) {
      if (e.key === "ArrowDown") {
        e.preventDefault();
        setSel((s) => (s + 1) % hits.length);
        return;
      }
      if (e.key === "ArrowUp") {
        e.preventDefault();
        setSel((s) => (s - 1 + hits.length) % hits.length);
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
    if (e.key === "Enter") {
      e.preventDefault();
      submit();
    }
  };

  return (
    <div className="mention-box">
      {tok && (
        <div className="mention-pop" role="listbox" aria-label="Mention someone">
          <div className="mention-filters">
            {FILTERS.map(([, label], i) => (
              <button key={label} type="button" className={i === filter ? "active" : ""} onMouseDown={(e) => e.preventDefault()} onClick={() => setFilter(i)}>
                {label}
              </button>
            ))}
          </div>
          {hits.length === 0 ? (
            <p className="small muted pad">{tok.query ? "Nobody by that name." : "Start typing a name…"}</p>
          ) : (
            <ul>
              {hits.map((m, i) => (
                <li
                  key={`${m.kind}-${m.id}-${m.code ?? ""}`}
                  role="option"
                  aria-selected={i === sel}
                  className={i === sel ? "sel" : ""}
                  onMouseDown={(e) => e.preventDefault()}
                  onMouseEnter={() => setSel(i)}
                  onClick={() => choose(m)}
                >
                  <span className={`mk mk-${m.kind}`}>{KIND_LABEL[m.kind]}</span>
                  <strong>{m.label}</strong>
                  <small>{m.detail}</small>
                </li>
              ))}
            </ul>
          )}
          <p className="mention-help">↑ ↓ to choose · Enter to insert · Esc to close</p>
        </div>
      )}
      <form
        className="row tight chat-input"
        onSubmit={(e) => {
          e.preventDefault();
          submit();
        }}
      >
        {prefix}
        <input
          ref={input}
          value={text}
          maxLength={400}
          autoFocus={autoFocus}
          placeholder={placeholder ?? "Type a message. Use @ to mention someone…"}
          onChange={(e) => update(e.target.value, e.target.selectionStart ?? e.target.value.length)}
          onKeyDown={key}
          onClick={(e) => setTok(token(text, e.currentTarget.selectionStart ?? text.length))}
          onBlur={() => setTimeout(() => setTok(null), 150)}
          disabled={disabled}
        />
        {voiceInput && (
          <MicButton
            disabled={disabled}
            onStart={onTyping}
            onText={(heard) => {
              const next = text.trim() ? `${text.trim()} ${heard}` : heard;
              setText(next);
              requestAnimationFrame(() => input.current?.focus());
            }}
          />
        )}
        <button type="submit" disabled={disabled || !text.trim()}>
          {disabled && busyLabel ? busyLabel : submitLabel}
        </button>
      </form>
    </div>
  );
}
