import { useEffect, useMemo, useState } from "react";
import type { Id, TalkKind, Who } from "../types";
import type { Opening, Subject } from "../comms/types";
import { niceDate } from "../api";
import { whoKey } from "../comms/api";
import { formatClock, phoneApi } from "./api";
import type { CallAttemptResult, ContactView, PhoneView, WorldTarget } from "./types";

const CALL_SUBJECTS: [Subject, string][] = [
  ["general", "General chat"],
  ["welfare", "Welfare / check-in"],
  ["celebration", "Congratulations"],
  ["transfer", "Transfer talk"],
  ["contract", "Contract talk"],
  ["scouting", "Scouting / lead"],
  ["leave", "Time off"],
  ["performance", "Performance"],
  ["training", "Training"],
  ["tactics", "Tactics"],
  ["discipline", "Discipline"],
];

export function CallsApp({
  view,
  dialWho,
  onClearDial,
  onRefresh,
  onStartPhoneCall,
  onOpenThread,
}: {
  view: PhoneView;
  dialWho: Who | null;
  onClearDial: () => void;
  onRefresh: () => Promise<void>;
  onStartPhoneCall: (kind: TalkKind, opening: Opening) => void;
  onOpenThread: (threadId: string) => void;
}) {
  const [selectedKey, setSelectedKey] = useState<string>(dialWho ? whoKey(dialWho) : "");
  const [subject, setSubject] = useState<Subject>("general");
  const [urgent, setUrgent] = useState(false);
  const [calling, setCalling] = useState(false);
  const [result, setResult] = useState<CallAttemptResult | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (dialWho) {
      setSelectedKey(whoKey(dialWho));
      setResult(null);
      setError(null);
    }
  }, [dialWho]);

  useEffect(() => {
    if (view.unread_calls > 0 && !view.incoming_call) {
      phoneApi.markCallsRead().then(() => onRefresh()).catch(() => {});
    }
  }, [view.unread_calls, view.incoming_call]);

  const selectedContact: ContactView | null = useMemo(
    () => view.contacts.find((c) => c.key === selectedKey) ?? null,
    [view.contacts, selectedKey],
  );

  const dial = async () => {
    if (!selectedContact || calling) return;
    setCalling(true);
    setError(null);
    setResult(null);
    try {
      const res = await phoneApi.placeCall(selectedContact.who, subject, urgent);
      setResult(res);
      await onRefresh();
      if (res.outcome === "answered" && res.talk_kind) {
        onStartPhoneCall(res.talk_kind, { method: "phone", subject, urgent });
      }
    } catch (e) {
      setError(String(e));
    } finally {
      setCalling(false);
    }
  };

  const bookF2f = async () => {
    if (!result?.suggest_meeting) return;
    try {
      const msg = await phoneApi.bookMeeting(result.suggest_meeting.who, result.suggest_meeting.subject, result.thread_id, null);
      setResult({ ...result, note: msg, suggest_meeting: { ...result.suggest_meeting, booked: true } });
      await onRefresh();
    } catch (e) {
      setError(String(e));
    }
  };

  return (
    <>
      <div className="phone-app-header">
        <span className="phone-app-title">📞 Calls</span>
        {selectedContact && (
          <button type="button" className="phone-icon-btn" onClick={() => { setSelectedKey(""); onClearDial(); setResult(null); }}>
            Clear
          </button>
        )}
      </div>

      <div className="phone-scroll">
        <div className="phone-card">
          <strong className="small">Place a Call</strong>
          <select value={selectedKey} onChange={(e) => { setSelectedKey(e.target.value); setResult(null); setError(null); }}>
            <option value="">Choose a saved contact…</option>
            {view.contacts.map((c) => (
              <option key={c.key} value={c.key}>
                {c.name} — {c.role} ({c.availability.label})
              </option>
            ))}
          </select>

          {selectedContact && (
            <>
              <div className="small" style={{ display: "flex", alignItems: "center", gap: 6 }}>
                <span className={`avail-dot ${selectedContact.availability.state}`} />
                <strong>{selectedContact.availability.label}</strong>
                <span className="muted">· Trust {selectedContact.trust}</span>
              </div>

              {selectedContact.availability.warning && (
                <div className="phone-warn-banner">⚠️ {selectedContact.availability.warning}</div>
              )}

              <label className="small">
                Topic
                <select value={subject} onChange={(e) => setSubject(e.target.value as Subject)}>
                  {CALL_SUBJECTS.map(([s, lbl]) => (
                    <option key={s} value={s}>{lbl}</option>
                  ))}
                </select>
              </label>

              <label className="small" style={{ display: "flex", alignItems: "center", gap: 6 }}>
                <input type="checkbox" checked={urgent} onChange={(e) => setUrgent(e.target.checked)} />
                Mark as Urgent (interrupts even if busy; hurts trust if not truly urgent)
              </label>

              <p className="small muted" style={{ margin: 0, fontSize: 10.5 }}>
                Serious actions (contracts, transfer-listing, discipline) are locked on phone calls — face-to-face meetings carry far more impact.
              </p>

              <button type="button" className="phone-btn-answer" disabled={calling} onClick={dial}>
                {calling ? "Ringing…" : `Call ${selectedContact.name}`}
              </button>
            </>
          )}

          {error && <div className="phone-warn-banner">{error}</div>}

          {result && (
            <div className="phone-info-banner" style={{ display: "flex", flexDirection: "column", gap: 6 }}>
              <div>{result.note}</div>
              <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
                {result.suggest_meeting && !result.suggest_meeting.booked && (
                  <button type="button" className="small" onClick={bookF2f}>
                    Book Face-to-Face
                  </button>
                )}
                {result.thread_id && (
                  <button type="button" className="small secondary" onClick={() => onOpenThread(result.thread_id!)}>
                    Open KickChat
                  </button>
                )}
              </div>
            </div>
          )}
        </div>

        <strong className="small muted" style={{ paddingLeft: 2 }}>Recent Calls</strong>
        {view.calls.length === 0 && (
          <div className="small muted" style={{ textAlign: "center", padding: 14 }}>
            No call history yet.
          </div>
        )}
        {view.calls.map((c) => (
          <div key={c.id} className="phone-card" style={{ gap: 3 }}>
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 6 }}>
              <strong className="small">
                {c.direction === "incoming" ? "↙️" : "↗️"} {c.name}
              </strong>
              <span className="small muted" style={{ fontSize: 10.5 }}>
                {niceDate(c.date, false)} {formatClock(c.minute)}
              </span>
            </div>
            <div className="small muted" style={{ fontSize: 11 }}>{c.note}</div>
            <div style={{ display: "flex", gap: 6 }}>
              <button type="button" className="link small" onClick={() => { setSelectedKey(whoKey(c.who)); setResult(null); }}>
                Call back
              </button>
            </div>
          </div>
        ))}
      </div>
    </>
  );
}

type ContactFilter = "all" | "club" | "staff" | "board" | "agents" | "personal" | "external";

export function ContactsApp({
  view,
  findMode,
  initialFindQuery,
  preselectedVia,
  onToggleFindMode,
  onRefresh,
  onOpenDm,
  onCallWho,
  onOpenThread,
}: {
  view: PhoneView;
  findMode: boolean;
  initialFindQuery: string;
  preselectedVia: Who | null;
  onToggleFindMode: (on: boolean) => void;
  onRefresh: () => Promise<void>;
  onOpenDm: (who: Who) => void;
  onCallWho: (who: Who) => void;
  onOpenThread: (threadId: string) => void;
}) {
  const [filter, setFilter] = useState<ContactFilter>("all");
  const [q, setQ] = useState("");
  const [worldQ, setWorldQ] = useState(initialFindQuery);
  const [targets, setTargets] = useState<WorldTarget[]>([]);
  const [searching, setSearching] = useState(false);
  const [askTarget, setAskTarget] = useState<{ who: Who; name: string; playerId: Id | null } | null>(null);
  const [viaKey, setViaKey] = useState<string>(preselectedVia ? whoKey(preselectedVia) : "");
  const [askNote, setAskNote] = useState<string | null>(null);
  const [asking, setAsking] = useState(false);

  useEffect(() => {
    if (initialFindQuery) setWorldQ(initialFindQuery);
  }, [initialFindQuery]);

  useEffect(() => {
    if (preselectedVia) setViaKey(whoKey(preselectedVia));
  }, [preselectedVia]);

  useEffect(() => {
    if (!findMode || worldQ.trim().length < 2) {
      setTargets([]);
      return;
    }
    const timer = setTimeout(() => {
      setSearching(true);
      phoneApi
        .searchTargets(worldQ.trim())
        .then(setTargets)
        .catch(() => {})
        .finally(() => setSearching(false));
    }, 180);
    return () => clearTimeout(timer);
  }, [findMode, worldQ]);

  const submitAsk = async (via: Who, target: Who, targetPlayer: Id | null) => {
    setAsking(true);
    setAskNote(null);
    try {
      const res = await phoneApi.askContact(via, target, targetPlayer);
      setAskNote(res.summary);
      await onRefresh();
      onToggleFindMode(false);
      onOpenThread(res.thread_id);
    } catch (e) {
      setAskNote(String(e));
    } finally {
      setAsking(false);
    }
  };

  // --- Find Contact / Multi-Hop Network Discovery Screen ---
  if (findMode) {
    return (
      <>
        <div className="phone-app-header">
          <button type="button" className="phone-icon-btn" onClick={() => { onToggleFindMode(false); setAskTarget(null); setAskNote(null); }}>
            ← Contacts
          </button>
          <span className="phone-app-title">🔍 Find Contact</span>
          <span />
        </div>

        <div className="phone-scroll">
          <div className="phone-info-banner">
            To contact someone outside your club (e.g. a wonderkid in Brazil), ask someone in your phone book for their — or their agent/parent&apos;s — number. They may share it directly, ask around, or introduce you to a stepping-stone contact closer to that circle.
          </div>

          <input
            type="search"
            value={worldQ}
            onChange={(e) => { setWorldQ(e.target.value); setAskTarget(null); }}
            placeholder="Search player, country (e.g. Brazil), agent, staff…"
            autoFocus
          />

          {askNote && <div className="phone-warn-banner">{askNote}</div>}

          {askTarget && (
            <div className="phone-card">
              <strong className="small">Ask someone for {askTarget.name}&apos;s contact</strong>
              <select value={viaKey} onChange={(e) => setViaKey(e.target.value)}>
                <option value="">Choose who in your contacts to ask…</option>
                {view.contacts.map((c) => (
                  <option key={c.key} value={c.key}>
                    {c.name} ({c.role} · {c.nation})
                  </option>
                ))}
              </select>
              <div style={{ display: "flex", gap: 6 }}>
                <button
                  type="button"
                  className="small"
                  disabled={!viaKey || asking}
                  onClick={() => {
                    const via = view.contacts.find((c) => c.key === viaKey);
                    if (via) submitAsk(via.who, askTarget.who, askTarget.playerId);
                  }}
                >
                  {asking ? "Asking…" : "Ask on KickChat"}
                </button>
                <button type="button" className="small secondary" onClick={() => setAskTarget(null)}>
                  Cancel
                </button>
              </div>
            </div>
          )}

          {searching && <div className="small muted">Searching world…</div>}

          {targets.map((t) => {
            const playerId = t.who.kind === "player" ? t.who.id : null;
            return (
              <div key={whoKey(t.who)} className="phone-card">
                <div style={{ display: "flex", justifyContent: "space-between", alignItems: "flex-start", gap: 6 }}>
                  <div>
                    <strong className="small">{t.name}</strong>
                    <div className="small muted" style={{ fontSize: 10.5 }}>
                      {t.role} · {t.club || "Free"} · {t.nation}
                    </div>
                  </div>
                  {t.has_contact ? (
                    <button type="button" className="small" onClick={() => { onToggleFindMode(false); onOpenDm(t.who); }}>
                      KickChat
                    </button>
                  ) : (
                    <button
                      type="button"
                      className="small secondary"
                      onClick={() => setAskTarget({ who: t.who, name: t.name, playerId })}
                    >
                      Ask Anyone
                    </button>
                  )}
                </div>

                {/* For youth/players, show their Guardian or Agent gatekeeper! */}
                {(t.guardian || t.agent) && (
                  <div style={{ display: "flex", gap: 5, flexWrap: "wrap" }}>
                    {t.guardian && (
                      t.guardian[2] ? (
                        <button type="button" className="phone-chip active" onClick={() => { onToggleFindMode(false); onOpenDm(t.guardian![0]); }}>
                          Parent/Guardian saved ✓
                        </button>
                      ) : (
                        <button
                          type="button"
                          className="phone-chip"
                          onClick={() => setAskTarget({ who: t.guardian![0], name: `${t.name}'s parent/guardian`, playerId })}
                        >
                          Ask for Parent/Guardian
                        </button>
                      )
                    )}
                    {t.agent && (
                      t.agent[2] ? (
                        <button type="button" className="phone-chip active" onClick={() => { onToggleFindMode(false); onOpenDm(t.agent![0]); }}>
                          Agent ({t.agent[1]}) ✓
                        </button>
                      ) : (
                        <button
                          type="button"
                          className="phone-chip"
                          onClick={() => setAskTarget({ who: t.agent![0], name: `${t.name}'s agent (${t.agent![1]})`, playerId })}
                        >
                          Ask for Agent ({t.agent[1]})
                        </button>
                      )
                    )}
                  </div>
                )}

                {!t.has_contact && t.suggested_bridges.length > 0 && (
                  <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
                    <div className="small muted" style={{ fontSize: 10.5 }}>Best people in your phone to ask:</div>
                    {t.suggested_bridges.slice(0, 3).map((b) => (
                      <div
                        key={whoKey(b.who)}
                        style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 6, fontSize: 11 }}
                      >
                        <div style={{ minWidth: 0 }}>
                          <strong>{b.name}</strong> <span className="muted">({b.strength})</span>
                          <div className="muted" style={{ fontSize: 10 }}>{b.reason}</div>
                        </div>
                        <button
                          type="button"
                          className="small"
                          disabled={asking}
                          onClick={() => submitAsk(b.who, t.who, playerId)}
                        >
                          Ask
                        </button>
                      </div>
                    ))}
                  </div>
                )}
              </div>
            );
          })}
        </div>
      </>
    );
  }

  // --- Saved Contacts Book ---
  const ql = q.trim().toLowerCase();
  const visible = view.contacts.filter((c) => {
    if (filter !== "all" && c.category !== filter) return false;
    if (!ql) return true;
    return (
      c.name.toLowerCase().includes(ql) ||
      c.role.toLowerCase().includes(ql) ||
      c.club.toLowerCase().includes(ql) ||
      c.nation.toLowerCase().includes(ql) ||
      c.note.toLowerCase().includes(ql)
    );
  });

  const FILTERS: [ContactFilter, string][] = [
    ["all", `All (${view.contacts.length})`],
    ["club", "Squad"],
    ["staff", "Staff"],
    ["board", "Board"],
    ["agents", "Agents"],
    ["personal", "My Roots"],
    ["external", "Network"],
  ];

  return (
    <>
      <div className="phone-app-header">
        <span className="phone-app-title">📒 Contacts</span>
        <button type="button" className="small" onClick={() => onToggleFindMode(true)}>
          🔍 Find Contact
        </button>
      </div>

      <div className="phone-scroll">
        <input
          type="search"
          value={q}
          onChange={(e) => setQ(e.target.value)}
          placeholder="Search saved contacts…"
        />

        <div className="phone-filter-row">
          {FILTERS.map(([k, lbl]) => (
            <button key={k} type="button" className={`phone-chip ${filter === k ? "active" : ""}`} onClick={() => setFilter(k)}>
              {lbl}
            </button>
          ))}
        </div>

        {visible.map((c) => (
          <div key={c.key} className="phone-card" style={{ gap: 4 }}>
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "flex-start", gap: 6 }}>
              <div style={{ minWidth: 0 }}>
                <div style={{ display: "flex", alignItems: "center", gap: 5 }}>
                  <span className={`avail-dot ${c.availability.state}`} title={c.availability.label} />
                  <strong className="small">{c.name}</strong>
                  {c.wants_talk && <span className="phone-badge green" style={{ fontSize: 9.5, height: 15 }}>Wants talk</span>}
                </div>
                <div className="small muted" style={{ fontSize: 10.5 }}>
                  {c.role}{c.club ? ` · ${c.club}` : ""}{c.nation ? ` · ${c.nation}` : ""}
                </div>
              </div>
              <div style={{ display: "flex", gap: 4, flexShrink: 0 }}>
                <button type="button" className="small secondary" title="KickChat" onClick={() => onOpenDm(c.who)}>
                  💬
                </button>
                <button type="button" className="small secondary" title="Call" onClick={() => onCallWho(c.who)}>
                  📞
                </button>
              </div>
            </div>

            <div className="small muted" style={{ fontSize: 10.5, display: "flex", justifyContent: "space-between", gap: 6 }}>
              <span>{c.note}</span>
              <span>{c.availability.label}</span>
            </div>

            {c.chain_names.length > 0 && (
              <div className="small muted" style={{ fontSize: 10 }}>
                Intro chain: {c.chain_names.join(" → ")}
              </div>
            )}
          </div>
        ))}

        {visible.length === 0 && (
          <div className="small muted" style={{ textAlign: "center", padding: 16 }}>
            No contacts in this group. Tap <strong>Find Contact</strong> to reach people outside your club through your network!
          </div>
        )}
      </div>
    </>
  );
}
