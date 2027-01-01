import { useCallback, useEffect, useRef, useState } from "react";
import type { TalkKind, Who } from "../types";
import type { Opening } from "../comms/types";
import { useOpenChats, type OpenChat } from "../talk/openChats";
import { phoneApi, subscribePhoneOpen } from "./api";
import type { PhoneApp, PhoneBadge, PhoneView } from "./types";
import KickChatApp from "./KickChatApp";
import { CallsApp, ContactsApp } from "./ContactsAndCallsApps";
import { KickFeedMiniApp, NewsMiniApp } from "./MiniApps";
import { useDraggablePhone } from "./useDraggablePhone";
import "./phone.css";

function badgeFromView(v: PhoneView): PhoneBadge {
  return {
    clock: v.clock,
    silent: v.silent,
    unread_kickchat: v.unread_kickchat,
    unread_calls: v.unread_calls,
    pending_invites: v.pending_invites,
    unread_news: v.unread_news,
    incoming_call: v.incoming_call,
  };
}

export default function PhoneDock({
  refresh,
  initialBadge,
  disabled,
  onStartPhoneCall,
  onResumeOpenChat,
  onExpandKickfeed,
  onExpandNews,
  onChanged,
  onOpenChange,
}: {
  refresh: number;
  initialBadge?: PhoneBadge | null;
  disabled?: boolean;
  onStartPhoneCall: (kind: TalkKind, opening: Opening) => void;
  onResumeOpenChat: (chat: OpenChat) => void;
  onExpandKickfeed: () => void;
  onExpandNews: () => void;
  onChanged: () => void;
  onOpenChange?: (open: boolean) => void;
}) {
  const [open, setOpen] = useState(false);
  const [app, setApp] = useState<PhoneApp>("kickchat");
  const [badge, setBadge] = useState<PhoneBadge | null>(() => initialBadge ?? null);
  const [view, setView] = useState<PhoneView | null>(null);
  const [activeThreadId, setActiveThreadId] = useState<string | null>(null);
  const [dialWho, setDialWho] = useState<Who | null>(null);
  const [findMode, setFindMode] = useState(false);
  const [findQuery, setFindQuery] = useState("");
  const [preselectedVia, setPreselectedVia] = useState<Who | null>(null);
  const phoneDrag = useDraggablePhone();
  const skipInitialBadgeFetchRef = useRef(initialBadge != null);

  const activeCalls = useOpenChats().filter((c) => c.method === "phone");

  useEffect(() => {
    onOpenChange?.(open);
  }, [open, onOpenChange]);

  const load = useCallback(async () => {
    try {
      const v = await phoneApi.view();
      setView(v);
      setBadge(badgeFromView(v));
    } catch {
      // No active career yet
    }
  }, []);

  const loadBadge = useCallback(async () => {
    try {
      setBadge(await phoneApi.badge());
    } catch {
      // No active career yet
    }
  }, []);

  useEffect(() => {
    if (open) {
      void load();
      return;
    }
    if (refresh === 0 && skipInitialBadgeFetchRef.current) {
      skipInitialBadgeFetchRef.current = false;
      return;
    }
    void loadBadge();
  }, [open, load, loadBadge, refresh]);

  // Listen for global openPhone(...) intents from PlayerProfile, Comms, etc.
  useEffect(() => {
    return subscribePhoneOpen(async (intent) => {
      setOpen(true);
      if (intent.dmWho) {
        try {
          const dm = await phoneApi.openDm(intent.dmWho);
          await load();
          setApp("kickchat");
          setActiveThreadId(dm.id);
          setFindMode(false);
          return;
        } catch {
          // Don't have their contact -> jump straight to Find Contact!
          setApp("contacts");
          setFindMode(true);
          if (intent.findQuery) setFindQuery(intent.findQuery);
          return;
        }
      }
      if (intent.callWho) {
        setApp("calls");
        setDialWho(intent.callWho);
        setFindMode(false);
        return;
      }
      if (intent.findTarget || intent.findQuery) {
        setApp("contacts");
        setFindMode(true);
        setFindQuery(intent.findTarget?.name ?? intent.findQuery ?? "");
        return;
      }
      if (intent.app) {
        setApp(intent.app);
        setFindMode(false);
      }
    });
  }, [load]);

  // Keyboard shortcut: press 'P' anywhere outside inputs to toggle the Phone.
  useEffect(() => {
    if (disabled) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.ctrlKey || e.metaKey || e.altKey) return;
      const el = document.activeElement;
      if (el && (el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.tagName === "SELECT" || (el as HTMLElement).isContentEditable)) {
        return;
      }
      if (e.key === "p" || e.key === "P") {
        e.preventDefault();
        setOpen((prev) => !prev);
      } else if (e.key === "Escape" && open) {
        setOpen(false);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [disabled, open]);

  if (disabled) return null;

  const summary = open && view ? badgeFromView(view) : badge ?? (view ? badgeFromView(view) : null);
  const incoming = summary?.incoming_call ?? null;
  const totalUnread =
    (summary ? summary.unread_kickchat + summary.unread_calls + summary.pending_invites : 0) + activeCalls.length;

  const openDm = async (who: Who) => {
    try {
      const dm = await phoneApi.openDm(who);
      await load();
      setApp("kickchat");
      setActiveThreadId(dm.id);
      setFindMode(false);
    } catch {
      setApp("contacts");
      setFindMode(true);
    }
  };

  const callWho = (who: Who) => {
    setApp("calls");
    setDialWho(who);
    setFindMode(false);
  };

  const openFindContact = (via?: Who) => {
    setPreselectedVia(via ?? null);
    setApp("contacts");
    setFindMode(true);
  };

  const toggleSilent = async () => {
    if (!view) return;
    await phoneApi.setSilent(!view.silent).catch(() => {});
    await load();
  };

  const answerIncoming = async () => {
    if (!incoming) return;
    try {
      const res = await phoneApi.answerIncoming();
      await (open ? load() : loadBadge());
      onChanged();
      if (res.talk_kind) {
        onStartPhoneCall(res.talk_kind, {
          method: "phone",
          subject: incoming.subject,
          urgent: incoming.urgent,
          initiated_by_them: true,
          incoming_reason: incoming.reason,
        });
      }
    } catch {
      await (open ? load() : loadBadge());
    }
  };

  const declineIncoming = async (quickText: string | null) => {
    try {
      await phoneApi.declineIncoming(quickText);
      await (open ? load() : loadBadge());
      onChanged();
    } catch {
      await (open ? load() : loadBadge());
    }
  };

  return (
    <>
      {/* Floating pocket Phone button + active call pill + Incoming Call ringing banner */}
      {!open && (
        <div className="phone-fab-wrap">
          {incoming && (
            <div className="phone-incoming-toast" role="alert">
              <div className="phone-incoming-top">
                <span className="phone-incoming-label">
                  📞 Incoming Call{incoming.urgent ? " · URGENT" : ""}
                </span>
                <span className="small" style={{ opacity: 0.75 }}>{summary?.clock}</span>
              </div>
              <div>
                <strong style={{ fontSize: 14 }}>{incoming.name}</strong>
                <div className="small" style={{ opacity: 0.8 }}>{incoming.role}</div>
                <div className="small" style={{ opacity: 0.9, marginTop: 2 }}>{incoming.reason}</div>
              </div>
              <div className="phone-incoming-actions">
                <button type="button" className="small phone-btn-answer" onClick={answerIncoming}>
                  Answer
                </button>
                <button
                  type="button"
                  className="small secondary"
                  onClick={() => declineIncoming("Can't take a call right now — drop me a KickChat and I'll reply soon.")}
                >
                  Quick KickChat
                </button>
                <button type="button" className="small phone-btn-decline" onClick={() => declineIncoming(null)}>
                  Decline
                </button>
              </div>
            </div>
          )}

          <div className="phone-fab-row">
            {activeCalls.map((c) => (
              <button
                key={c.id}
                type="button"
                className="phone-active-call-pill"
                onClick={() => onResumeOpenChat(c)}
                title={`Return to active phone call with ${c.name}`}
              >
                <span aria-hidden>📞</span>
                <span>Return to call: {c.name}</span>
              </button>
            ))}

            <button
              ref={phoneDrag.ref}
              type="button"
              data-testid="phone-fab-button"
              className={`phone-fab ${incoming || activeCalls.length > 0 ? "ringing" : ""}${phoneDrag.isFloating ? " is-floating" : ""}${phoneDrag.isDragging ? " is-dragging" : ""}`}
              style={phoneDrag.style}
              onPointerDown={phoneDrag.onPointerDown}
              onPointerMove={phoneDrag.onPointerMove}
              onPointerUp={phoneDrag.onPointerUp}
              onPointerCancel={phoneDrag.onPointerCancel}
              onClick={() => {
                if (phoneDrag.consumeSuppressedClick()) return;
                setOpen(true);
              }}
              title="Open Phone (Press P) · Drag to move anywhere on screen"
            >
              <span aria-hidden>📱</span>
              <span>Phone</span>
              {summary?.silent && <span title="Silent / Do Not Disturb">🔕</span>}
              {totalUnread > 0 && <span className={`phone-badge ${incoming || activeCalls.length > 0 ? "green" : ""}`}>{totalUnread}</span>}
            </button>
          </div>
        </div>
      )}

      {/* Slide-up Smartphone Overlay */}
      {open && (
        <aside className="phone-drawer" role="dialog" aria-label="Manager Phone">
          <div className="phone-statusbar">
            <div className="phone-status-left">
              <span className="phone-clock">{view?.clock ?? "09:00"}</span>
              <span className="phone-place-chip" title={view?.place}>
                📍 {view?.place ?? "Club"}
              </span>
            </div>
            <div className="phone-status-right">
              <button
                type="button"
                className={`phone-icon-btn ${view?.silent ? "active" : ""}`}
                onClick={toggleSilent}
                title={view?.silent ? "Silent mode ON (incoming calls silenced)" : "Silent mode OFF"}
              >
                {view?.silent ? "🔕" : "🔔"}
              </button>
              <button
                type="button"
                className="phone-icon-btn"
                onClick={() => setOpen(false)}
                title="Pocket Phone (Esc / P)"
              >
                ✕
              </button>
            </div>
          </div>

          {/* Incoming call banner inside open phone */}
          {incoming && (
            <div style={{ padding: "8px 10px", background: "#111827", color: "#fff", borderBottom: "1px solid #22c55e66" }}>
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 6 }}>
                <strong className="small" style={{ color: "#4ade80" }}>📞 {incoming.name} is calling…</strong>
                <span className="small" style={{ opacity: 0.75 }}>{incoming.role}</span>
              </div>
              <div className="small" style={{ opacity: 0.9, margin: "2px 0 6px" }}>{incoming.reason}</div>
              <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
                <button type="button" className="small phone-btn-answer" onClick={answerIncoming}>
                  Answer
                </button>
                <button
                  type="button"
                  className="small secondary"
                  onClick={() => declineIncoming("In a meeting right now — send me a KickChat.")}
                >
                  Quick KickChat
                </button>
                <button type="button" className="small phone-btn-decline" onClick={() => declineIncoming(null)}>
                  Decline
                </button>
              </div>
            </div>
          )}

          {/* Active phone call bar (ONLY phone calls — in-person talks stay on the main screen top-right) */}
          {activeCalls.length > 0 && (
            <div className="phone-ongoing-strip">
              <span style={{ fontWeight: 700, flexShrink: 0, color: "#16a34a" }}>📞 On call:</span>
              {activeCalls.map((c) => (
                <button
                  key={c.id}
                  type="button"
                  className="phone-chip active"
                  onClick={() => {
                    onResumeOpenChat(c);
                  }}
                >
                  {c.name} · Return
                </button>
              ))}
            </div>
          )}

          <div className="phone-body">
            {!view ? (
              <div className="small muted" style={{ padding: 20, textAlign: "center" }}>
                Loading phone…
              </div>
            ) : app === "kickchat" ? (
              <KickChatApp
                view={view}
                activeThreadId={activeThreadId}
                onSelectThread={setActiveThreadId}
                onRefresh={async () => {
                  await load();
                  onChanged();
                }}
                onCallWho={callWho}
                onOpenFindContact={openFindContact}
              />
            ) : app === "calls" ? (
              <CallsApp
                view={view}
                dialWho={dialWho}
                onClearDial={() => setDialWho(null)}
                onRefresh={async () => {
                  await load();
                  onChanged();
                }}
                onStartPhoneCall={(kind, opening) => {
                  onStartPhoneCall(kind, opening);
                }}
                onOpenThread={(tid) => {
                  setApp("kickchat");
                  setActiveThreadId(tid);
                }}
              />
            ) : app === "contacts" ? (
              <ContactsApp
                view={view}
                findMode={findMode}
                initialFindQuery={findQuery}
                preselectedVia={preselectedVia}
                onToggleFindMode={(on) => {
                  setFindMode(on);
                  if (!on) {
                    setFindQuery("");
                    setPreselectedVia(null);
                  }
                }}
                onRefresh={async () => {
                  await load();
                  onChanged();
                }}
                onOpenDm={openDm}
                onCallWho={callWho}
                onOpenThread={(tid) => {
                  setApp("kickchat");
                  setActiveThreadId(tid);
                }}
              />
            ) : app === "kickfeed" ? (
              <KickFeedMiniApp
                refresh={refresh}
                onExpandFullScreen={() => {
                  setOpen(false);
                  onExpandKickfeed();
                }}
              />
            ) : (
              <NewsMiniApp
                refresh={refresh}
                onExpandFullScreen={() => {
                  setOpen(false);
                  onExpandNews();
                }}
                onChanged={onChanged}
              />
            )}
          </div>

          <nav className="phone-dock" aria-label="Phone apps">
            <button
              type="button"
              className={`phone-dock-btn ${app === "kickchat" ? "active" : ""}`}
              onClick={() => { setApp("kickchat"); setFindMode(false); }}
            >
              <span className="phone-dock-icon">💬</span>
              <span>KickChat</span>
              {(view?.unread_kickchat ?? 0) + (view?.pending_invites ?? 0) > 0 && (
                <span className="phone-dock-pip">
                  {(view?.unread_kickchat ?? 0) + (view?.pending_invites ?? 0)}
                </span>
              )}
            </button>
            <button
              type="button"
              className={`phone-dock-btn ${app === "calls" ? "active" : ""}`}
              onClick={() => { setApp("calls"); setFindMode(false); }}
            >
              <span className="phone-dock-icon">📞</span>
              <span>Calls</span>
              {(view?.unread_calls ?? 0) > 0 && (
                <span className="phone-dock-pip">{view?.unread_calls}</span>
              )}
            </button>
            <button
              type="button"
              className={`phone-dock-btn ${app === "contacts" ? "active" : ""}`}
              onClick={() => { setApp("contacts"); }}
            >
              <span className="phone-dock-icon">📒</span>
              <span>Contacts</span>
            </button>
            <button
              type="button"
              className={`phone-dock-btn ${app === "kickfeed" ? "active" : ""}`}
              onClick={() => { setApp("kickfeed"); setFindMode(false); }}
            >
              <span className="phone-dock-icon">⚡</span>
              <span>KickFeed</span>
            </button>
            <button
              type="button"
              className={`phone-dock-btn ${app === "news" ? "active" : ""}`}
              onClick={() => { setApp("news"); setFindMode(false); }}
            >
              <span className="phone-dock-icon">📰</span>
              <span>News</span>
              {(view?.unread_news ?? 0) > 0 && (
                <span className="phone-dock-pip">{view?.unread_news}</span>
              )}
            </button>
          </nav>
        </aside>
      )}
    </>
  );
}
