import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api, niceDate } from "../api";
import Tabs from "../ui/Tabs";
import { inboxApi } from "./api";
import EmailCardView from "./EmailCardView";
import { executeInlineEmailAction } from "./inboxActions";
import {
  applyInboxChangeLocally,
  isLightweightInboxChange,
  matchesInboxItem,
  type InboxFilter as Filter,
} from "./inboxOptimistic";
import type { EmailInlineAction, InboxCategory, InboxChange, InboxItem, InboxView } from "./types";
import "./inbox.css";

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

const CAT_SHORT: Record<InboxCategory, string> = {
  board: "Board",
  staff: "Staff",
  squad: "Squad",
  transfers: "Transfers",
  scouting: "Scouting",
  money: "Finance",
  media: "Media",
  matches: "Matches",
  diary: "Diary",
  other: "Club",
};

/** Every message, decision and deadline in one place, with composable broadcast email templates. */
export default function InboxPanel({
  refresh,
  onChange,
  onHeaderSync,
  onOpen,
  screens,
  previewView,
  onPreviewChange,
  onPreviewInlineAction,
  initialSelectedKey,
  onConsumeInitialKey,
}: {
  refresh: number;
  onChange: () => void;
  /** Lightweight header-badge refresh for read/flag/archive changes without re-indexing the whole world. */
  onHeaderSync?: () => void;
  /** Opens a career screen (a Tab key). */
  onOpen: (screen: string) => void;
  /** Screens this seat can open. */
  screens: string[];
  /** Optional controlled preview data for browser V4 preview mode. */
  previewView?: InboxView;
  onPreviewChange?: (c: InboxChange) => void;
  onPreviewInlineAction?: (action: EmailInlineAction, item: InboxItem) => string | Promise<string>;
  initialSelectedKey?: string | null;
  onConsumeInitialKey?: () => void;
}) {
  const [liveView, setLiveView] = useState<InboxView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [filter, setFilter] = useState<Filter>(() => (sessionStorage.getItem("fsw.inbox.filter") as Filter) || "all");
  const [sort, setSort] = useState<Sort>(() => {
    const saved = sessionStorage.getItem("fsw.inbox.sort");
    return SORT_OPTIONS.find(([value]) => value === saved)?.[0] ?? "priority";
  });
  const [category, setCategory] = useState<InboxCategory | "">("");
  const [query, setQuery] = useState("");
  const [open, setOpen] = useState<string | null>(initialSelectedKey ?? null);
  /** Only the single message currently being read in the Unread tab stays pinned until you move on. */
  const [pinnedUnreadKey, setPinnedUnreadKey] = useState<string | null>(null);
  const [busyActionId, setBusyActionId] = useState<string | null>(null);
  const [actionFeedback, setActionFeedback] = useState<{ tone: "ok" | "error"; text: string } | null>(null);
  const search = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLUListElement>(null);
  const changeSeqRef = useRef(0);
  const headerSyncTimerRef = useRef<number | null>(null);

  const view = previewView ?? liveView;

  useEffect(() => {
    if (previewView) return;
    inboxApi
      .view()
      .then(setLiveView)
      .catch((e) => setError(String(e)));
  }, [refresh, previewView]);

  useEffect(() => sessionStorage.setItem("fsw.inbox.filter", filter), [filter]);
  useEffect(() => sessionStorage.setItem("fsw.inbox.sort", sort), [sort]);

  useEffect(() => {
    return () => {
      if (headerSyncTimerRef.current !== null) {
        window.clearTimeout(headerSyncTimerRef.current);
      }
    };
  }, []);

  const scheduleHeaderSync = useCallback(() => {
    const sync = onHeaderSync ?? onChange;
    if (headerSyncTimerRef.current !== null) {
      window.clearTimeout(headerSyncTimerRef.current);
    }
    headerSyncTimerRef.current = window.setTimeout(() => {
      headerSyncTimerRef.current = null;
      sync();
    }, 220);
  }, [onHeaderSync, onChange]);

  const changeFilter = useCallback((next: Filter) => {
    setFilter(next);
    // Switching tabs clears any read-pin so previously read messages never linger in Unread.
    setPinnedUnreadKey(null);
  }, []);

  const q = query.trim().toLowerCase();
  const shown = useMemo(() => {
    const activePin = filter === "unread" ? pinnedUnreadKey : null;
    const items = view?.items.filter((i) => matchesInboxItem(i, filter, category, q, activePin)) ?? [];
    if (sort === "priority") return items;

    const byDeadline = sort === "due_asc" || sort === "due_desc";
    const direction = sort.endsWith("_asc") ? 1 : -1;
    return [...items].sort((a, b) => {
      const first = byDeadline ? a.due : a.date;
      const second = byDeadline ? b.due : b.date;
      if (first === second) return 0;
      if (first === null) return 1;
      if (second === null) return -1;
      return (first < second ? -1 : 1) * direction;
    });
  }, [view, filter, category, q, sort, pinnedUnreadKey]);

  const current = shown.find((i) => i.key === open) ?? null;

  const appliedInitialKey = useRef<string | null>(null);

  // When navigated here with a specific message key (e.g. PortalV4 "Open in Inbox"),
  // make sure the active filter/search doesn't hide it, select it, and clear the one-shot key.
  useEffect(() => {
    if (!initialSelectedKey) {
      appliedInitialKey.current = null;
      return;
    }
    if (!view || appliedInitialKey.current === initialSelectedKey) return;
    const target = view.items.find((i) => i.key === initialSelectedKey);
    if (!target) return;
    appliedInitialKey.current = initialSelectedKey;
    if (!matchesInboxItem(target, filter, category, q, null)) {
      setFilter(target.archived ? "archived" : "all");
      setCategory("");
      setQuery("");
    }
    setOpen(target.key);
    setPinnedUnreadKey(filter === "unread" && !target.read ? target.key : null);
    onConsumeInitialKey?.();
  }, [initialSelectedKey, view, filter, category, q, onConsumeInitialKey]);

  // Auto-open the first visible item on initial load when nothing is selected yet,
  // or clear if the open message disappears from the current filter.
  useEffect(() => {
    if (!view) return;
    const waitingForTarget =
      Boolean(initialSelectedKey) &&
      open === initialSelectedKey &&
      view.items.some((i) => i.key === initialSelectedKey);
    if (waitingForTarget) return;
    if (open !== null && !shown.some((i) => i.key === open)) {
      setOpen(shown[0]?.key ?? null);
    } else if (open === null && shown.length > 0 && initialSelectedKey) {
      setOpen(shown.find((i) => i.key === initialSelectedKey)?.key ?? shown[0].key);
    }
  }, [shown, open, initialSelectedKey, view]);

  useEffect(() => {
    setActionFeedback(null);
  }, [open]);

  async function change(c: InboxChange) {
    if (previewView && onPreviewChange) {
      onPreviewChange(c);
      if (isLightweightInboxChange(c)) {
        scheduleHeaderSync();
      } else {
        onChange();
      }
      return;
    }

    const seq = ++changeSeqRef.current;
    if (isLightweightInboxChange(c)) {
      setLiveView((prev) => (prev ? applyInboxChangeLocally(prev, c) : prev));
    }

    try {
      if (c.kind === "read" && c.read) {
        // Fast O(n) backend mutation that does not rebuild decisions/deadlines/schedule.
        await api.markRead(c.id);
        scheduleHeaderSync();
        return;
      }
      if (c.kind === "read_all") {
        await api.markRead(null);
        setPinnedUnreadKey(null);
        scheduleHeaderSync();
        return;
      }
      const updated = await inboxApi.change(c);
      if (changeSeqRef.current === seq) {
        setLiveView(updated);
      }
      if (isLightweightInboxChange(c)) {
        scheduleHeaderSync();
      } else {
        onChange();
      }
    } catch (e) {
      setError(String(e));
      // Re-sync truth from backend if an optimistic update failed.
      inboxApi.view().then(setLiveView).catch(() => {});
    }
  }

  async function handleInlineAction(action: EmailInlineAction, item: InboxItem) {
    setBusyActionId(action.id);
    setActionFeedback(null);
    setError(null);
    try {
      if (previewView && onPreviewInlineAction) {
        const msg = await onPreviewInlineAction(action, item);
        setActionFeedback({ tone: "ok", text: msg });
        onChange();
      } else {
        const outcome = await executeInlineEmailAction(action.command);
        setLiveView(await inboxApi.view());
        setActionFeedback({ tone: "ok", text: outcome.message });
        onChange();
      }
    } catch (e) {
      setActionFeedback({ tone: "error", text: String(e) });
    } finally {
      setBusyActionId(null);
    }
  }

  function select(i: InboxItem) {
    setOpen(i.key);
    // Only keep this exact message visible in Unread while the user is reading it;
    // selecting any other message immediately lets the previous read message leave Unread.
    setPinnedUnreadKey(filter === "unread" && !i.read ? i.key : null);
  }

  const readKey = useRef<string | null>(null);
  useEffect(() => {
    if (!current || current.message_id === null || readKey.current === current.key) return;
    readKey.current = current.key;
    if (!current.read) void change({ kind: "read", id: current.message_id, read: true });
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
    const at = shown.findIndex((x) => x.key === i.key);
    const next = shown[at + 1] ?? shown[at - 1];
    if (next) select(next);
    void change({ kind: "archive", id: i.message_id, archived: !i.archived });
  };

  // Inbox keyboard shortcuts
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
      void flag(current);
    } else if (current && k === "e") {
      used();
      archive(current);
    } else if (current && k === "u" && current.message_id !== null) {
      used();
      void change({ kind: "read", id: current.message_id, read: !current.read });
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
    deadline: "Dates in the next two weeks: matches, meetings, reminders, the window, promises",
    message: "Messages from staff, the board, the media and others",
    flagged: "Messages you flagged to come back to (S)",
    archived: "Messages you filed away (E)",
  };

  return (
    <div className="inbox-shell">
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
          <button
            type="button"
            className="secondary"
            onClick={() => void change({ kind: "read_all" })}
            disabled={view.unread === 0}
            data-tip="Mark every message as read"
          >
            Mark all read
          </button>
          <button
            type="button"
            className="secondary"
            onClick={() => void change({ kind: "archive_read" })}
            data-tip="File away every read message that is not flagged"
          >
            Archive read
          </button>
        </div>
      </header>

      <Tabs small tabs={FILTERS.map((f) => [f, label[f], count(f), tips[f]])} value={filter} onChange={changeFilter} />

      <div className="inbox-tools">
        <select aria-label="Category" value={category} onChange={(e) => setCategory(e.target.value as InboxCategory | "")}>
          <option value="">All categories</option>
          {view.categories.map((c) => (
            <option key={c.category} value={c.category}>
              {c.title} ({c.count})
            </option>
          ))}
        </select>
        <input
          ref={search}
          type="search"
          placeholder="Search the inbox  ( / )"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          aria-label="Search the inbox"
          onKeyDown={(e) => e.key === "Escape" && (e.currentTarget.blur(), setQuery(""))}
        />
        <select aria-label="Sort inbox" value={sort} onChange={(e) => setSort(e.target.value as Sort)}>
          {SORT_OPTIONS.map(([value, text]) => (
            <option key={value} value={value}>
              {text}
            </option>
          ))}
        </select>
        <span className="muted small inbox-keys-hint" data-tip="J and K move, S flags, E archives, U marks unread, Enter opens the screen, / searches">
          Keys: J K S E U Enter
        </span>
      </div>

      {error && <p className="error small">{error}</p>}

      <div className="inbox inbox-broadcast">
        <ul className="messages list inbox-list" ref={list} aria-label="Inbox messages">
          {shown.map((i) => {
            const Subject = i.read ? "span" : "strong";
            return (
              <li
                key={i.key}
                data-key={i.key}
                className={`inbox-item kind-${i.kind} ${i.read ? "" : "unread"} ${i.key === open ? "active" : ""} ${i.urgent ? "urgent" : ""}`}
              >
                <button
                  type="button"
                  className="inbox-row-btn"
                  aria-current={i.key === open ? "true" : undefined}
                  onClick={() => select(i)}
                >
                  <span className="inbox-meta muted small">
                    <span className="inbox-from">{i.from}</span>
                    <span className="inbox-when">{i.due ? dueText(i) : niceDate(i.date, false)}</span>
                  </span>
                  <Subject className="inbox-subj">
                    {i.flagged && (
                      <span className="inbox-flag" aria-label="Flagged">
                        ★
                      </span>
                    )}
                    {i.subject}
                  </Subject>
                  <span className="inbox-submeta">
                    <span>{CAT_SHORT[i.category]}</span>
                    {i.kind !== "message" && (
                      <>
                        <span aria-hidden="true">·</span>
                        <span className={`inbox-kind-text is-${i.kind}`}>{KIND_LABEL[i.kind]}</span>
                      </>
                    )}
                  </span>
                </button>
              </li>
            );
          })}
          {shown.length === 0 && (
            <li className="muted inbox-empty">
              {filter === "decision"
                ? "Nothing is waiting for your answer."
                : filter === "deadline"
                  ? "No dates in the next two weeks."
                  : "Nothing here."}
            </li>
          )}
        </ul>

        <article className="card message-body inbox-reader-pane" aria-label="Message reader">
          {current ? (
            <EmailCardView
              item={current}
              canOpenScreen={canOpen(current)}
              onOpenScreen={onOpen}
              onInlineAction={handleInlineAction}
              busyActionId={busyActionId}
              actionFeedback={actionFeedback}
              utilityActions={
                current.message_id !== null ? (
                  <>
                    <button type="button" className="secondary small" onClick={() => void flag(current)} data-tip="Flag (S)">
                      {current.flagged ? "Unflag" : "Flag"}
                    </button>
                    <button type="button" className="secondary small" onClick={() => archive(current)} data-tip="Archive (E)">
                      {current.archived ? "Restore" : "Archive"}
                    </button>
                    {!current.archived && (
                      <button
                        type="button"
                        className="secondary small"
                        onClick={() => void change({ kind: "read", id: current.message_id!, read: !current.read })}
                        data-tip="Toggle read (U)"
                      >
                        {current.read ? "Unread" : "Read"}
                      </button>
                    )}
                  </>
                ) : null
              }
            />
          ) : (
            <div className="inbox-reader-empty">
              <p className="inbox-reader-empty-title">Select a message</p>
              <p className="muted small">
                Choose an item from the list on the left or press J / K to step through your inbox.
              </p>
            </div>
          )}
        </article>
      </div>
    </div>
  );
}
