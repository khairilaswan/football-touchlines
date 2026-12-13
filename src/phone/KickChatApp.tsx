import { useEffect, useMemo, useRef, useState } from "react";
import type { Who } from "../types";
import { niceDate } from "../api";
import { whoKey } from "../comms/api";
import { formatClock, phoneApi } from "./api";
import type { CreateGroupResult, KickMessage, PhoneView, ThreadView } from "./types";

function initials(name: string): string {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  if (parts.length === 0) return "?";
  if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase();
  return (parts[0][0] + parts[parts.length - 1][0]).toUpperCase();
}

function ticksFor(m: KickMessage): { symbol: string; cls: string; tip: string } {
  switch (m.status) {
    case "replied":
      return { symbol: "✓✓", cls: "replied", tip: "Read & replied" };
    case "seen":
      return { symbol: "✓✓ Seen", cls: "seen", tip: "Read — no reply" };
    case "ignored":
      return { symbol: "✓✓ Ignored", cls: "ignored", tip: "Read & ignored" };
    case "delivered":
      return { symbol: "✓✓", cls: "", tip: "Delivered" };
    default:
      return { symbol: "✓", cls: "", tip: "Sent" };
  }
}

export default function KickChatApp({
  view,
  activeThreadId,
  onSelectThread,
  onRefresh,
  onCallWho,
  onOpenFindContact,
}: {
  view: PhoneView;
  activeThreadId: string | null;
  onSelectThread: (id: string | null) => void;
  onRefresh: () => Promise<void>;
  onCallWho: (who: Who) => void;
  onOpenFindContact: (via?: Who) => void;
}) {
  const [text, setText] = useState("");
  const [pendingText, setPendingText] = useState<string | null>(null);
  const [sending, setSending] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [creatingGroup, setCreatingGroup] = useState(false);
  const [groupTitle, setGroupTitle] = useState("");
  const [groupTopic, setGroupTopic] = useState("");
  const [selectedInvitees, setSelectedInvitees] = useState<string[]>([]);
  const [groupResult, setGroupResult] = useState<CreateGroupResult | null>(null);
  const [search, setSearch] = useState("");
  const scrollRef = useRef<HTMLDivElement>(null);

  const activeThread: ThreadView | null = useMemo(
    () => (activeThreadId ? view.threads.find((t) => t.id === activeThreadId) ?? null : null),
    [view.threads, activeThreadId],
  );

  useEffect(() => {
    if (activeThread && activeThread.unread > 0) {
      phoneApi.markRead(activeThread.id).then(() => onRefresh()).catch(() => {});
    }
  }, [activeThread?.id, activeThread?.unread]);

  useEffect(() => {
    if (scrollRef.current) {
      scrollRef.current.scrollTop = scrollRef.current.scrollHeight;
    }
  }, [activeThread?.messages.length, activeThread?.id, pendingText]);

  const send = async () => {
    if (!activeThread || !text.trim() || sending) return;
    setSending(true);
    setNotice(null);
    const body = text.trim();
    setText("");
    setPendingText(body);
    try {
      const res = await phoneApi.sendKickchat(activeThread.id, body, null);
      if (res.note) setNotice(res.note);
      await onRefresh();
    } catch (e) {
      setNotice(String(e));
      setText(body);
    } finally {
      setPendingText(null);
      setSending(false);
    }
  };

  const saveCard = async (threadId: string, msgId: number) => {
    setNotice(null);
    try {
      await phoneApi.saveContactCard(threadId, msgId);
      setNotice("Saved to Phone Contacts! You can now call, KickChat, or ask them for further contacts.");
      await onRefresh();
    } catch (e) {
      setNotice(String(e));
    }
  };

  const bookMeeting = async (who: Who, subject: KickMessage["subject"], threadId: string, msgId: number) => {
    setNotice(null);
    try {
      const msg = await phoneApi.bookMeeting(who, subject ?? "general", threadId, msgId);
      setNotice(msg);
      await onRefresh();
    } catch (e) {
      setNotice(String(e));
    }
  };

  const submitGroup = async () => {
    if (!groupTitle.trim() || selectedInvitees.length === 0) return;
    setSending(true);
    setGroupResult(null);
    try {
      const invitees = view.contacts
        .filter((c) => selectedInvitees.includes(c.key))
        .map((c) => c.who);
      const res = await phoneApi.createGroup(groupTitle.trim(), groupTopic.trim(), invitees);
      setGroupResult(res);
      await onRefresh();
      if (res.thread) {
        setGroupTitle("");
        setGroupTopic("");
        setSelectedInvitees([]);
      }
    } catch (e) {
      setNotice(String(e));
    } finally {
      setSending(false);
    }
  };

  const answerInvite = async (inviteId: number, accept: boolean) => {
    setNotice(null);
    try {
      const created = await phoneApi.respondGroupInvite(inviteId, accept);
      await onRefresh();
      if (created) {
        onSelectThread(created.id);
      } else {
        setNotice("Declined the group invite.");
      }
    } catch (e) {
      setNotice(String(e));
    }
  };

  // --- Create custom group sub-screen ---
  if (creatingGroup) {
    const q = search.trim().toLowerCase();
    const filteredContacts = view.contacts.filter(
      (c) => !q || c.name.toLowerCase().includes(q) || c.role.toLowerCase().includes(q),
    );
    return (
      <>
        <div className="phone-app-header">
          <button type="button" className="phone-icon-btn" onClick={() => { setCreatingGroup(false); setGroupResult(null); }}>
            ← Back
          </button>
          <span className="phone-app-title">New KickChat Group</span>
          <span />
        </div>
        <div className="phone-scroll">
          <div className="phone-card">
            <label className="small">
              Group name
              <input
                type="text"
                value={groupTitle}
                onChange={(e) => setGroupTitle(e.target.value)}
                placeholder="e.g. Matchday Defence, Deadline Day Ops..."
              />
            </label>
            <label className="small">
              Topic (optional)
              <input
                type="text"
                value={groupTopic}
                onChange={(e) => setGroupTopic(e.target.value)}
                placeholder="What is this group for?"
              />
            </label>
            <p className="small muted" style={{ margin: 0 }}>
              Note: Invited NPCs can accept or reject based on trust, mood, and who else is in the group.
            </p>
          </div>

          {groupResult && (
            <div className="phone-card">
              <strong className="small">{groupResult.summary}</strong>
              {groupResult.decisions.map((d) => (
                <div key={whoKey(d.who)} className="small" style={{ display: "flex", justifyContent: "space-between", gap: 6 }}>
                  <span>{d.accepted ? "✅" : "❌"} {d.name}</span>
                  <span className="muted" style={{ textAlign: "right" }}>{d.reason}</span>
                </div>
              ))}
              {groupResult.thread && (
                <button
                  type="button"
                  className="small"
                  onClick={() => {
                    const tid = groupResult.thread!.id;
                    setCreatingGroup(false);
                    setGroupResult(null);
                    onSelectThread(tid);
                  }}
                >
                  Open Group Chat
                </button>
              )}
            </div>
          )}

          <input
            type="search"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder="Filter contacts to invite…"
          />

          <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
            {filteredContacts.slice(0, 40).map((c) => {
              const checked = selectedInvitees.includes(c.key);
              return (
                <label
                  key={c.key}
                  className="phone-card"
                  style={{ flexDirection: "row", alignItems: "center", justifyContent: "space-between", cursor: "pointer", padding: "6px 9px" }}
                >
                  <div style={{ display: "flex", alignItems: "center", gap: 8, minWidth: 0 }}>
                    <input
                      type="checkbox"
                      checked={checked}
                      onChange={() =>
                        setSelectedInvitees((prev) =>
                          checked ? prev.filter((k) => k !== c.key) : [...prev, c.key],
                        )
                      }
                    />
                    <div style={{ minWidth: 0 }}>
                      <div className="small" style={{ fontWeight: 600 }}>{c.name}</div>
                      <div className="small muted" style={{ fontSize: 10.5 }}>{c.role}</div>
                    </div>
                  </div>
                  <span className="small muted">Trust {c.trust}</span>
                </label>
              );
            })}
          </div>
        </div>
        <div className="kc-composer">
          <button
            type="button"
            disabled={sending || !groupTitle.trim() || selectedInvitees.length === 0}
            onClick={submitGroup}
          >
            Create Group ({selectedInvitees.length} invited)
          </button>
        </div>
      </>
    );
  }

  // --- Active chat thread view ---
  if (activeThread) {
    const isDm = activeThread.kind.kind === "direct";
    const dmWho = activeThread.kind.kind === "direct" ? activeThread.kind.who : null;

    return (
      <>
        <div className="phone-app-header">
          <div style={{ display: "flex", alignItems: "center", gap: 6, minWidth: 0 }}>
            <button type="button" className="phone-icon-btn" onClick={() => { setNotice(null); onSelectThread(null); }}>
              ←
            </button>
            <div style={{ minWidth: 0 }}>
              <div className="kc-thread-title">{activeThread.title}</div>
              <div className="small muted" style={{ fontSize: 10.5, display: "flex", alignItems: "center", gap: 5 }}>
                {activeThread.availability ? (
                  <>
                    <span className={`avail-dot ${activeThread.availability.state}`} />
                    <span>{activeThread.availability.label}</span>
                  </>
                ) : (
                  <span>{activeThread.members.length + 1} members · {activeThread.topic || "Group"}</span>
                )}
              </div>
            </div>
          </div>
          {dmWho && (
            <div style={{ display: "flex", gap: 4 }}>
              <button
                type="button"
                className="phone-icon-btn"
                title="Ask this contact for someone else's number"
                onClick={() => onOpenFindContact(dmWho)}
              >
                🔍
              </button>
              <button
                type="button"
                className="phone-icon-btn"
                title="Call this contact"
                onClick={() => onCallWho(dmWho)}
              >
                📞
              </button>
            </div>
          )}
        </div>

        {notice && (
          <div style={{ padding: "6px 10px 0" }}>
            <div className="phone-warn-banner">{notice}</div>
          </div>
        )}

        <div className="kc-messages" ref={scrollRef}>
          {activeThread.messages.length === 0 && (
            <div className="small muted" style={{ textAlign: "center", marginTop: 24 }}>
              Start a KickChat with {activeThread.title}.
              <br />
              <span style={{ fontSize: 10.5 }}>
                KickChat is great for quick check-ins &amp; asking for contacts. Serious talks carry far more weight face to face.
              </span>
            </div>
          )}
          {activeThread.messages.map((m) => {
            const mine = m.from.kind === "user";
            const rowCls = m.system ? "system" : mine ? "mine" : "theirs";
            const tick = mine && !m.system ? ticksFor(m) : null;
            return (
              <div key={m.id} className={`kc-msg-row ${rowCls}`}>
                <div className="kc-bubble">
                  {!mine && !m.system && !isDm && <div className="kc-sender">{m.from_name}</div>}
                  <div>{m.text}</div>

                  {m.contact_card && (
                    <div className="kc-contact-card">
                      <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 6 }}>
                        <strong style={{ fontSize: 12 }}>📇 {m.contact_card.name}</strong>
                        <span className="small muted" style={{ fontSize: 10 }}>{m.contact_card.club || "External"}</span>
                      </div>
                      <div className="small muted" style={{ fontSize: 10.5 }}>{m.contact_card.role}</div>
                      <div className="small" style={{ fontSize: 11 }}>{m.contact_card.note}</div>
                      {m.contact_card.stepping_stone_for && (
                        <div className="small muted" style={{ fontSize: 10.5 }}>
                          Lead toward: <strong>{m.contact_card.stepping_stone_for}</strong>
                        </div>
                      )}
                      {m.contact_card.saved ? (
                        <span className="small" style={{ color: "#16a34a", fontWeight: 600 }}>✓ Saved to Contacts</span>
                      ) : (
                        <button
                          type="button"
                          className="small"
                          onClick={() => saveCard(activeThread.id, m.id)}
                        >
                          Save to Contacts
                        </button>
                      )}
                    </div>
                  )}

                  {m.suggest_meeting && (
                    <div className="kc-meeting-card">
                      <div className="small">
                        <strong>Face-to-Face requested</strong>
                        <div className="muted" style={{ fontSize: 10.5 }}>{m.suggest_meeting.label}</div>
                      </div>
                      {m.suggest_meeting.booked ? (
                        <span className="small" style={{ color: "#16a34a", fontWeight: 600 }}>✓ Booked</span>
                      ) : (
                        <button
                          type="button"
                          className="small"
                          onClick={() => bookMeeting(m.suggest_meeting!.who, m.suggest_meeting!.subject, activeThread.id, m.id)}
                        >
                          Book
                        </button>
                      )}
                    </div>
                  )}
                </div>
                {!m.system && (
                  <div className="kc-msg-foot">
                    <span>{niceDate(m.date, false)} {formatClock(m.minute)}</span>
                    {tick && (
                      <span className={`kc-ticks ${tick.cls}`} title={tick.tip}>
                        {tick.symbol}
                      </span>
                    )}
                  </div>
                )}
              </div>
            );
          })}
          {pendingText && (
            <>
              <div className="kc-msg-row mine">
                <div className="kc-bubble">{pendingText}</div>
                <div className="kc-msg-foot">
                  <span>Sending…</span>
                  <span className="kc-ticks">✓</span>
                </div>
              </div>
              <div className="kc-msg-row theirs">
                <div className="kc-bubble muted" style={{ fontStyle: "italic" }}>
                  {isDm ? `${activeThread.title} is typing…` : "typing…"}
                </div>
              </div>
            </>
          )}
        </div>

        <div className="kc-composer">
          <div className="kc-composer-row">
            <input
              type="text"
              value={text}
              disabled={sending}
              onChange={(e) => setText(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && !e.shiftKey) {
                  e.preventDefault();
                  send();
                }
              }}
              placeholder={isDm ? `Message ${activeThread.title}…` : `Message ${activeThread.title}…`}
            />
            <button type="button" className="small" disabled={sending || !text.trim()} onClick={send}>
              {sending ? "…" : "Send"}
            </button>
          </div>
        </div>
      </>
    );
  }

  // --- KickChat Threads List ---
  const pendingInvites = view.group_invites.filter((g) => g.status === "pending");
  const q = search.trim().toLowerCase();
  const visibleThreads = view.threads.filter(
    (t) => !q || t.title.toLowerCase().includes(q) || t.topic.toLowerCase().includes(q),
  );

  return (
    <>
      <div className="phone-app-header">
        <span className="phone-app-title">
          <span className="phone-kickchat-brand">💬 KickChat</span>
        </span>
        <div style={{ display: "flex", gap: 4 }}>
          <button type="button" className="small secondary" onClick={() => onOpenFindContact()}>
            🔍 Find Contact
          </button>
          <button type="button" className="small" onClick={() => setCreatingGroup(true)}>
            + Group
          </button>
        </div>
      </div>

      <div className="phone-scroll">
        <input
          type="search"
          value={search}
          onChange={(e) => setSearch(e.target.value)}
          placeholder="Search KickChat chats & groups…"
        />

        {view.pending_lookups > 0 && (
          <div className="phone-info-banner">
            ⏳ {view.pending_lookups} contact request{view.pending_lookups === 1 ? "" : "s"} in progress — your network will message you back once they get the number.
          </div>
        )}

        {pendingInvites.map((inv) => (
          <div key={inv.id} className="phone-invite-banner">
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 6 }}>
              <strong className="small">📩 Group Invite: {inv.title}</strong>
              <span className="small muted">{niceDate(inv.date, false)}</span>
            </div>
            <div className="small muted">
              From <strong>{inv.from_name}</strong> ({inv.members.length} members): {inv.reason}
            </div>
            <div style={{ display: "flex", gap: 6 }}>
              <button type="button" className="small" onClick={() => answerInvite(inv.id, true)}>
                Join Group
              </button>
              <button type="button" className="small secondary" onClick={() => answerInvite(inv.id, false)}>
                Decline
              </button>
            </div>
          </div>
        ))}

        {visibleThreads.map((t) => {
          const last = t.messages[t.messages.length - 1];
          const isGroup = t.kind.kind !== "direct";
          return (
            <button key={t.id} type="button" className="kc-thread-item" onClick={() => onSelectThread(t.id)}>
              <div className={`kc-avatar ${isGroup ? "group" : ""}`}>
                {isGroup ? "👥" : initials(t.title)}
              </div>
              <div className="kc-thread-meta">
                <div className="kc-thread-top">
                  <span className="kc-thread-title">{t.title}</span>
                  <span className="small muted" style={{ fontSize: 10 }}>
                    {formatClock(t.last_minute)}
                  </span>
                </div>
                <div className="kc-thread-preview">
                  {last
                    ? `${last.from.kind === "user" ? "You: " : isGroup ? `${last.from_name}: ` : ""}${last.text}`
                    : t.topic || "No messages yet"}
                </div>
              </div>
              {t.unread > 0 && <span className="phone-badge green">{t.unread}</span>}
            </button>
          );
        })}

        {visibleThreads.length === 0 && (
          <div className="small muted" style={{ textAlign: "center", padding: 18 }}>
            No KickChat threads match. Open Contacts to message someone.
          </div>
        )}
      </div>
    </>
  );
}
