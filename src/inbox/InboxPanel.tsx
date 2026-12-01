import { useEffect, useMemo, useRef, useState } from "react";
import { niceDate } from "../api";
import Tabs from "../ui/Tabs";
import { RichText } from "../comms/names";
import { inboxApi } from "./api";
import type { InboxCategory, InboxChange, InboxItem, InboxView } from "./types";
import "./inbox.css";

type Filter = "all" | "unread" | "decision" | "deadline" | "message" | "flagged" | "archived";

const FILTERS: Filter[] = ["all", "unread", "decision", "deadline", "message", "flagged", "archived"];

const SORT_OPTIONS = [
  ["priority", "Priority order"],
  ["date_desc", "Date (newest first)"],
  ["date_asc", "Date (oldest first)"],
  ["due_asc", "Deadline (earliest first)"],
  ["due_desc", "Deadline (latest first)"],
] as const;
type Sort = (typeof SORT_OPTIONS)[number][0];

function typing(e: KeyboardEvent) {
  const t = e.target as HTMLElement | null;
  return !!t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.tagName === "SELECT" || t.isContentEditable);
}

function dueText(i: InboxItem) {
  if (i.days_left === null) return null;
  if (i.days_left <= 0) return "Today";
  if (i.days_left === 1) return "Tomorrow";
  return `In ${i.days_left} days`;
}

const KIND_LABEL = { message: "Message", decision: "Decision", deadline: "Deadline" } as const;

function matches(i: InboxItem, filter: Filter, category: InboxCategory | "", q: string, seen: ReadonlySet<string>) {
  if (filter === "archived" ? !i.archived : i.archived) return false;
  // Read on this visit: stays in Unread until you leave, so it does not vanish under the pointer.
  if (filter === "unread" && i.read && !seen.has(i.key)) return false;
  if (filter === "flagged" && !i.flagged) return false;
  if ((filter === "decision" || filter === "deadline" || filter === "message") && i.kind !== filter) return false;
  if (category && i.category !== category) return false;
  if (q) {
    const text = `${i.from} ${i.subject} ${i.body}`.toLowerCase();
    if (!q.split(/\s+/).every((w) => text.includes(w))) return false;
  }
  return true;
}

/** Every message, decision and deadline in one place, with filters. */
export default function InboxPanel({
  refresh,
  onChange,
  onOpen,
  screens,
}: {
  refresh: number;
  onChange: () => void;
  /** Opens a career screen (a Tab key). */
  onOpen: (screen: string) => void;
  /** Screens this seat can open. */
  screens: string[];
}) {
  const [view, setView] = useState<InboxView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [filter, setFilter] = useState<Filter>(() => (sessionStorage.getItem("fsw.inbox.filter") as Filter) || "all");
  const [sort, setSort] = useState<Sort>(() => {
    const saved = sessionStorage.getItem("fsw.inbox.sort");
    return SORT_OPTIONS.find(([value]) => value === saved)?.[0] ?? "priority";
  });
  const [category, setCategory] = useState<InboxCategory | "">("");
  const [query, setQuery] = useState("");
  const [open, setOpen] = useState<string | null>(null);
  /** Opened during this visit to the inbox. */
  const [seen, setSeen] = useState<ReadonlySet<string>>(() => new Set());
  const search = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLUListElement>(null);

  useEffect(() => {
    inboxApi
      .view()
      .then(setView)
      .catch((e) => setError(String(e)));
  }, [refresh]);

  useEffect(() => sessionStorage.setItem("fsw.inbox.filter", filter), [filter]);
  useEffect(() => sessionStorage.setItem("fsw.inbox.sort", sort), [sort]);

  const q = query.trim().toLowerCase();
  const shown = useMemo(() => {
    const items = view?.items.filter((i) => matches(i, filter, category, q, seen)) ?? [];
    if (sort === "priority") return items;

    const byDeadline = sort === "due_asc" || sort === "due_desc";
    const direction = sort.endsWith("_asc") ? 1 : -1;
    return items.sort((a, b) => {
      const first = byDeadline ? a.due : a.date;
      const second = byDeadline ? b.due : b.date;
      if (first === second) return 0;
      // Items without deadlines stay at the bottom in both directions.
      if (first === null) return 1;
      if (second === null) return -1;
      return (first < second ? -1 : 1) * direction;
    });
  }, [view, filter, category, q, sort, seen]);
  const current = shown.find((i) => i.key === open) ?? null;

  // Nothing is opened for you: a message is only read when you pick it
  // (click, J/K or Enter). When the open one leaves the list, the reading
  // pane goes back to empty rather than opening the next one.
  useEffect(() => {
    if (open !== null && !shown.some((i) => i.key === open)) setOpen(null);
  }, [shown, open]);

  async function change(c: InboxChange) {
    try {
      setView(await inboxApi.change(c));
      onChange();
    } catch (e) {
      setError(String(e));
    }
  }

  function select(i: InboxItem) {
    setOpen(i.key);
    setSeen((s) => (s.has(i.key) ? s : new Set(s).add(i.key)));
  }

  // Whatever is open is being read: the one clicked, moved to with J/K, or
  // picked when the inbox opens. Once read it is no longer shown in bold.
  // "Mark unread" sets it back; that sticks until another message is opened.
  const readKey = useRef<string | null>(null);
  useEffect(() => {
    if (!current || current.message_id === null || readKey.current === current.key) return;
    readKey.current = current.key;
    if (!current.read) change({ kind: "read", id: current.message_id, read: true });
  }, [current?.key]); // eslint-disable-line react-hooks/exhaustive-deps

  function move(by: number) {
    if (shown.length === 0) return;
    const found = shown.findIndex((i) => i.key === open);
    const next = found < 0 ? shown[0] : shown[Math.min(shown.length - 1, Math.max(0, found + by))];
    select(next);
    list.current?.querySelector(`[data-key="${CSS.escape(next.key)}"]`)?.scrollIntoView({ block: "nearest" });
  }

  const canOpen = (i: InboxItem | null) => !!i?.screen && screens.includes(i.screen);
  const flag = (i: InboxItem) => i.message_id !== null && change({ kind: "flag", id: i.message_id, flagged: !i.flagged });
  const archive = (i: InboxItem) => {
    if (i.message_id === null) return;
    // Move on to the next item, as a mail program does.
    const at = shown.findIndex((x) => x.key === i.key);
    const next = shown[at + 1] ?? shown[at - 1];
    if (next) select(next);
    change({ kind: "archive", id: i.message_id, archived: !i.archived });
  };

  // Inbox keys, in the capture phase so they win over the game-wide ones.
  const keys = useRef<(e: KeyboardEvent) => void>(() => undefined);
  keys.current = (e: KeyboardEvent) => {
    if (e.ctrlKey || e.metaKey || e.altKey || typing(e) || document.querySelector(".modal-backdrop")) return;
    const k = e.key;
    const used = () => {
      e.preventDefault();
      e.stopPropagation();
    };
    if (k === "j" || k === "ArrowDown") {
      used();
      move(1);
    } else if (k === "k" || k === "ArrowUp") {
      used();
      move(-1);
    } else if (k === "/") {
      used();
      search.current?.focus();
    } else if (current && (k === "s" || k === "*")) {
      used();
      flag(current);
    } else if (current && k === "e") {
      used();
      archive(current);
    } else if (current && k === "u" && current.message_id !== null) {
      used();
      change({ kind: "read", id: current.message_id, read: !current.read });
    } else if (current && k === "Enter" && canOpen(current)) {
      used();
      onOpen(current.screen!);
    }
  };
  useEffect(() => {
    const f = (e: KeyboardEvent) => keys.current(e);
    window.addEventListener("keydown", f, true);
    return () => window.removeEventListener("keydown", f, true);
  }, []);

  if (!view) return <p className="muted">{error ?? "Loading…"}</p>;

  const count = (f: Filter) =>
    ({
      all: undefined,
      unread: view.unread || undefined,
      decision: view.decisions || undefined,
      deadline: view.deadlines || undefined,
      message: undefined,
      flagged: view.flagged || undefined,
      archived: view.archived || undefined,
    })[f];
  const label: Record<Filter, string> = {
    all: "Everything",
    unread: "Unread",
    decision: "Decisions",
    deadline: "Deadlines",
    message: "Messages",
    flagged: "Flagged",
    archived: "Archive",
  };
  const tips: Record<Filter, string> = {
    all: "Everything that is not archived",
    unread: "Messages you have not opened yet",
    decision: "Things waiting for your answer: bids, offers, approvals, the press",
    deadline: `Dates in the next two weeks: matches, meetings, reminders, the window, promises`,
    message: "Messages from staff, the board, the media and others",
    flagged: "Messages you flagged to come back to (S)",
    archived: "Messages you filed away (E)",
  };

  return (
    <>
      <header className="page-head spread">
        <div>
          <h1>Inbox</h1>
          <p className="muted small inbox-summary">
            {view.decisions > 0 ? `${view.decisions} waiting for your answer` : "Nothing waiting for your answer"}
            {view.deadlines > 0 && ` · ${view.deadlines} dates in the next two weeks`}
            {view.unread > 0 && ` · ${view.unread} unread`}
          </p>
        </div>
        <div className="row tight">
          <button className="secondary" onClick={() => change({ kind: "read_all" })} disabled={view.unread === 0} data-tip="Mark every message as read">
            Mark all read
          </button>
          <button className="secondary" onClick={() => change({ kind: "archive_read" })} data-tip="File away every read message that is not flagged">
            Archive read
          </button>
        </div>
      </header>
      <Tabs small tabs={FILTERS.map((f) => [f, label[f], count(f), tips[f]])} value={filter} onChange={setFilter} />
      <div className="inbox-tools">
        <select aria-label="Category" value={category} onChange={(e) => setCategory(e.target.value as InboxCategory | "")}>
          <option value="">All categories</option>
          {view.categories.map((c) => (
            <option key={c.category} value={c.category}>
              {c.title} ({c.count})
            </option>
          ))}
        </select>
        <input ref={search} type="search" placeholder="Search the inbox  ( / )" value={query} onChange={(e) => setQuery(e.target.value)} aria-label="Search the inbox" onKeyDown={(e) => e.key === "Escape" && (e.currentTarget.blur(), setQuery(""))} />
        <select aria-label="Sort inbox" value={sort} onChange={(e) => setSort(e.target.value as Sort)}>
          {SORT_OPTIONS.map(([value, text]) => (
            <option key={value} value={value}>{text}</option>
          ))}
        </select>
        <span className="muted small" data-tip="J and K move, S flags, E archives, U marks unread, Enter opens the screen, / searches">
          Keys: J K S E U Enter
        </span>
      </div>
      {error && <p className="error small">{error}</p>}
      <div className="inbox">
        <ul className="messages list inbox-list" ref={list}>
          {shown.map((i) => {
            const Subject = i.read ? "span" : "strong";
            return (
              <li
                key={i.key}
                data-key={i.key}
                className={`inbox-item kind-${i.kind} ${i.read ? "" : "unread"} ${i.key === open ? "active" : ""} ${i.urgent ? "urgent" : ""}`}
                onClick={() => select(i)}
              >
                <span className="inbox-meta muted small">
                  {i.kind !== "message" && <span className={`inbox-kind ${i.kind}`}>{KIND_LABEL[i.kind]}</span>}
                  <span className="inbox-from">{i.from}</span>
                  <span className="inbox-when">{i.due ? dueText(i) : niceDate(i.date, false)}</span>
                </span>
                <Subject>
                  {i.flagged && (
                    <span className="inbox-flag" aria-label="Flagged">
                      ★
                    </span>
                  )}
                  {i.subject}
                </Subject>
              </li>
            );
          })}
          {shown.length === 0 && (
            <li className="muted inbox-empty">
              {filter === "decision" ? "Nothing is waiting for your answer." : filter === "deadline" ? "No dates in the next two weeks." : "Nothing here."}
            </li>
          )}
        </ul>
        <article className="card message-body">
          {current ? (
            <>
              <p className="muted small">
                {KIND_LABEL[current.kind]} · from <RichText text={current.from} /> · {niceDate(current.date)}
                {current.due && (
                  <>
                    {" "}
                    · <span className={current.urgent ? "inbox-due urgent" : "inbox-due"}>due {niceDate(current.due, false)} ({dueText(current)?.toLowerCase()})</span>
                  </>
                )}
              </p>
              <h2>
                <RichText text={current.subject} />
              </h2>
              {current.body.split("\n").map((line, n) => (
                <p key={n}>
                  <RichText text={line} />
                </p>
              ))}
              <div className="row tight inbox-actions">
                {canOpen(current) && (
                  <button onClick={() => onOpen(current.screen!)} data-tip="Enter">
                    {current.action ?? "Go there"}
                  </button>
                )}
                {current.key === "press" && (
                  <button
                    type="button"
                    className="secondary"
                    onClick={() => change({ kind: "send_assistant_press" })}
                    data-tip="Let your assistant manager handle this press conference"
                  >
                    Send Assistant
                  </button>
                )}
                {current.message_id !== null && (
                  <>
                    <button className="secondary" onClick={() => flag(current)} data-tip="S">
                      {current.flagged ? "Unflag" : "Flag"}
                    </button>
                    <button className="secondary" onClick={() => archive(current)} data-tip="E">
                      {current.archived ? "Move back to inbox" : "Archive"}
                    </button>
                    {!current.archived && (
                      <button className="secondary" onClick={() => change({ kind: "read", id: current.message_id!, read: !current.read })} data-tip="U">
                        {current.read ? "Mark unread" : "Mark read"}
                      </button>
                    )}
                  </>
                )}
              </div>
              {current.kind !== "message" && (
                <p className="muted small">
                  {current.kind === "decision" ? "This leaves the inbox once you have answered it." : "This leaves the inbox once the date has passed."}
                </p>
              )}
            </>
          ) : (
            <p className="muted">Pick something from the list.</p>
          )}
        </article>
      </div>
    </>
  );
}
