import { useEffect, useState } from "react";
import Modal from "../ui/Modal";
import { commsApi, whoKey } from "./api";
import MentionInput from "./MentionInput";
import type { Contact, CommsView, Method, Opening, Preview, Sent, Subject, Tone } from "./types";
import type { Who } from "../types";

import { openPhone } from "../phone/api";
import { agendaApi } from "../agenda/api";
import type { AgendaView } from "../agenda/types";
import { CHAT_HALF_MINUTES, evaluateActivityRisk } from "../agenda/matchdayGuard";

/** All supported direct and one-way methods (KickFeed-synced for public posts). */
const READY: Method[] = ["face_to_face", "phone", "kick_chat", "intermediary", "social_media", "media"];

/**
 * Choose how to reach someone: method, subject and whether it is urgent.
 * Shows how well the choice fits before you commit. Conversations open the
 * chat; KickChat opens the Phone app; one-way methods send straight away.
 */
export default function StartTalkDialog({
  contact,
  view,
  initial,
  onTalk,
  onClose,
}: {
  contact: Contact;
  view: CommsView;
  initial?: Partial<Opening>;
  onTalk: (opening: Opening) => void;
  onClose: (changed: boolean) => void;
}) {
  const [method, setMethod] = useState<Method>(initial?.method && READY.includes(initial.method) ? initial.method : contact.group === "agents" ? "phone" : "face_to_face");
  const [subject, setSubject] = useState<Subject>(initial?.subject ?? (contact.group === "agents" ? "contract" : "general"));
  const [urgent, setUrgent] = useState(initial?.urgent ?? false);
  const [tone, setTone] = useState<Tone>("praise");
  const [via, setVia] = useState<Who | null>(null);
  const [preview, setPreview] = useState<Preview | null>(null);
  const [sent, setSent] = useState<Sent | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [agendaView, setAgendaView] = useState<AgendaView | null>(null);

  useEffect(() => {
    agendaApi.view().then(setAgendaView).catch(() => setAgendaView(null));
  }, []);

  const methods = view.methods.filter((m) => m.method !== "team_meeting" && (!m.public || contact.group === "squad" || contact.group === "staff"));
  const info = view.methods.find((m) => m.method === method);
  const scheduleRisk =
    agendaView && (method === "face_to_face" || method === "team_meeting")
      ? evaluateActivityRisk(agendaView, "Talking face to face (15–30 min)", CHAT_HALF_MINUTES * 2, "Talk face to face anyway")
      : null;

  useEffect(() => {
    commsApi
      .preview(contact.who, method, subject, urgent)
      .then((p) => {
        setPreview(p);
        if (method === "intermediary" && (!via || !p.go_betweens.some(([w]) => whoKey(w) === whoKey(via)))) setVia(p.go_betweens[0]?.[0] ?? null);
      })
      .catch((e) => setError(String(e)));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [method, subject, urgent]);

  const send = async (text: string) => {
    setError(null);
    try {
      setSent(await commsApi.send({ to: contact.who, method, subject, tone, text, via }));
    } catch (e) {
      setError(String(e));
    }
  };

  const oneWay = info?.one_way ?? false;
  const fitClass = preview ? (preview.fit.grade === "good" ? "good" : preview.fit.grade === "poor" ? "bad" : "") : "";

  const methodSubtitle = (m: CommsView["methods"][number]) => {
    if (!READY.includes(m.method)) return "Coming soon";
    switch (m.method) {
      case "face_to_face":
        return "In person · Highest impact";
      case "phone":
        return "Phone call · Actions limited";
      case "kick_chat":
        return "Phone · Casual / may be seen";
      case "intermediary":
        return "One-way · Go-between";
      case "social_media":
        return "Public · KickFeed";
      case "media":
        return "Public · Press quote";
      default:
        return m.one_way ? "One-way" : "Conversation";
    }
  };

  return (
    <Modal title={`Contact ${contact.name}`} size="wide" onClose={() => onClose(!!sent)}>
      <p className="small muted">{contact.role}</p>
      {sent ? (
        <div className="sent">
          {sent.reply && <div className="bubble">{sent.reply}</div>}
          {sent.post && (
            <div className="post">
              <p>{sent.post.text}</p>
              <small className="muted">
                ♥ {sent.post.likes.toLocaleString()} · {sent.post.replies.join(" · ")}
              </small>
            </div>
          )}
          {sent.notes.map((n, i) => (
            <p key={i} className="small">
              {n}
            </p>
          ))}
          <div className="row end">
            <button onClick={() => onClose(true)}>Done</button>
          </div>
        </div>
      ) : (
        <>
          <h4>How</h4>
          <div className="chips">
            {methods.map((m) => {
              const soon = !READY.includes(m.method);
              return (
                <button
                  key={m.method}
                  className={`chip ${m.method === method ? "active" : ""} ${soon ? "soon" : ""}`}
                  disabled={soon}
                  onClick={() => setMethod(m.method)}
                  data-tip={soon ? "Coming soon." : `${m.pros} ${m.cons}`}
                >
                  {m.label}
                  <small>{methodSubtitle(m)}</small>
                </button>
              );
            })}
          </div>
          {info && (
            <div className="pros-cons small">
              <p>
                <strong>Good:</strong> {info.pros}
              </p>
              <p>
                <strong>But:</strong> {info.cons}
              </p>
            </div>
          )}
          <div className="row wrap tight">
            <label className="neg-field">
              <span>About</span>
              <select value={subject} onChange={(e) => setSubject(e.target.value as Subject)}>
                {view.subjects.map(([s, l]) => (
                  <option key={s} value={s}>
                    {l}
                  </option>
                ))}
              </select>
            </label>
            {!oneWay && (
              <label className="neg-field" data-tip="They cannot refuse. If it turns out not to be urgent, they trust you less.">
                <span>Urgent</span>
                <input type="checkbox" checked={urgent} onChange={(e) => setUrgent(e.target.checked)} />
              </label>
            )}
            {oneWay && (
              <label className="neg-field">
                <span>Tone</span>
                <select value={tone} onChange={(e) => setTone(e.target.value as Tone)}>
                  {view.tones.map(([t, l]) => (
                    <option key={t} value={t}>
                      {l}
                    </option>
                  ))}
                </select>
              </label>
            )}
            {method === "intermediary" && preview && (
              <label className="neg-field">
                <span>Passed on by</span>
                <select value={via ? whoKey(via) : ""} onChange={(e) => setVia(preview.go_betweens.find(([w]) => whoKey(w) === e.target.value)?.[0] ?? null)}>
                  {preview.go_betweens.length === 0 && <option value="">Nobody can pass it on</option>}
                  {preview.go_betweens.map(([w, l]) => (
                    <option key={whoKey(w)} value={whoKey(w)}>
                      {l}
                    </option>
                  ))}
                </select>
              </label>
            )}
          </div>
          {preview && (
            <div className="preview card">
              <p>
                <span className={`tag ${fitClass}`}>{preview.fit.grade === "good" ? "Good fit" : preview.fit.grade === "poor" ? "Poor fit" : "Fair fit"}</span>{" "}
                <span className="small muted">
                  effect ×{preview.fit.factor.toFixed(2)}
                  {!oneWay &&
                    (contact.group === "staff" ? (
                      <> · open working session</>
                    ) : (
                      <> · natural window ~{preview.patience} exchanges</>
                    ))}
                  {preview.talks_this_week > 0 && <> · spoken {preview.talks_this_week}× this week</>}
                </span>
              </p>
              {preview.fit.reasons.map((r, i) => (
                <p key={i} className="small muted">
                  {r}
                </p>
              ))}
              {preview.in_person && <p className="small warn-text">{preview.in_person}</p>}
              {scheduleRisk && (
                <div className={`matchday-risk-box is-${scheduleRisk.severity}`} role="alert" style={{ marginTop: 8 }}>
                  <p className="small">
                    <strong>{scheduleRisk.title}:</strong> {scheduleRisk.body}
                  </p>
                  {scheduleRisk.secondaryConflicts.length > 0 && (
                    <ul className="schedule-risk-more small">
                      {scheduleRisk.secondaryConflicts.map((item, idx) => (
                        <li key={idx}>Also affected: {item}</li>
                      ))}
                    </ul>
                  )}
                  <div className="row tight" style={{ marginTop: 6 }}>
                    <button type="button" className="secondary small" onClick={() => setMethod("phone")}>
                      Switch to Phone (0 min)
                    </button>
                  </div>
                </div>
              )}
              {contact.mood !== null && contact.mood <= -30 && <p className="small muted">They are unhappy. A softer route may land better.</p>}
            </div>
          )}
          {error && <p className="error">{error}</p>}
          {oneWay ? (
            <MentionInput onSubmit={send} submitLabel={method === "social_media" ? "Post" : method === "media" ? "Tell the press" : "Send"} placeholder="Your message (optional: leave it short). Type @ to mention someone…" />
          ) : (
            <div className="row end">
              <button className="secondary" onClick={() => onClose(false)}>
                Cancel
              </button>
              <button
                disabled={!!preview?.in_person}
                onClick={() => {
                  if (method === "kick_chat") {
                    openPhone({ dmWho: contact.who, findQuery: contact.name });
                    onClose(false);
                  } else {
                    onTalk({ method, subject, urgent });
                  }
                }}
              >
                {method === "kick_chat" ? "Open in KickChat" : method === "phone" ? "Call" : "Start talking"}
              </button>
            </div>
          )}
          {oneWay && (
            <div className="row end">
              <button className="secondary" onClick={() => send("")} data-tip="Send a standard message for this tone.">
                Send without text
              </button>
            </div>
          )}
        </>
      )}
    </Modal>
  );
}
