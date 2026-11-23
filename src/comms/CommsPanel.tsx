import { useEffect, useState } from "react";
import { money, niceDate } from "../api";
import Tabs from "../ui/Tabs";
import ChatDialog from "../screens/career/ChatDialog";
import { commsApi, METHOD_LABEL, PLACE_LABEL, SUBJECT_LABEL, whoKey } from "./api";
import NegotiationDialog from "./NegotiationDialog";
import StartTalkDialog from "./StartTalkDialog";
import { LIVE, type CommsView, type Contact, type Opening } from "./types";
import type { TalkKind } from "../types";
import "./comms.css";

type View = "people" | "requests" | "promises" | "contracts" | "public";

const GROUPS: [Contact["group"], string][] = [
  ["board", "Board"],
  ["staff", "Staff"],
  ["squad", "Squad"],
  ["agents", "Agents"],
];

function moodWord(m: number | null) {
  if (m === null) return "";
  if (m >= 40) return "Delighted";
  if (m >= 15) return "Content";
  if (m > -15) return "Settled";
  if (m > -40) return "Unhappy";
  return "Very unhappy";
}

/**
 * People, requests, promises, contract talks and public posts in one place.
 * Pick someone and choose how to reach them: in person, by phone, through
 * someone else, on social media or through the press.
 */
export default function CommsPanel({ refresh, onChange }: { refresh: number; onChange: () => void }) {
  const [view, setView] = useState<CommsView | null>(null);
  const [tab, setTab] = useState<View>("people");
  const [filter, setFilter] = useState("");
  const [contact, setContact] = useState<{ c: Contact; initial?: Partial<Opening> } | null>(null);
  const [chat, setChat] = useState<{ kind: TalkKind; opening?: Opening } | null>(null);
  const [neg, setNeg] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [stamp, setStamp] = useState(0);

  useEffect(() => {
    commsApi
      .view()
      .then(setView)
      .catch((e) => setError(String(e)));
  }, [refresh, stamp]);

  const reload = () => {
    setStamp((s) => s + 1);
    onChange();
  };

  if (!view) return <p className="muted">{error ?? "Loading…"}</p>;

  const byWho = (w: Contact["who"]) => view.contacts.find((c) => whoKey(c.who) === whoKey(w));
  const live = view.negotiations.filter((n) => LIVE.includes(n.status));
  const openPromises = view.commitments.filter((c) => c.status === "open");
  const q = filter.trim().toLowerCase();

  return (
    <>
      <header className="page-head">
        <h1>Contacts</h1>
        <span className="place-pick muted small" data-tip="Where you are comes from your schedule. Change it on the Schedule screen. Football talk lands best at the training ground, and you can only talk face to face with people who are where you are.">
          You are at the {PLACE_LABEL[view.place].toLowerCase()}
        </span>
      </header>
      {error && <p className="error">{error}</p>}
      <Tabs<View> header
        tabs={[
          ["people", "People"],
          ["requests", "Requests", view.requests.length + view.occasions.length || undefined, "People who asked for a word, and occasions to reach out"],
          ["promises", "Promises and actions", openPromises.length || undefined],
          ["contracts", "Contract talks", live.length || undefined],
          ["public", "Public posts"],
        ]}
        value={tab}
        onChange={setTab}
      />

      {tab === "people" && (
        <>
          <div className="row tight wrap">
            <input className="grow" placeholder="Find someone…" value={filter} onChange={(e) => setFilter(e.target.value)} />
            {view.can_meet_team && (
              <button onClick={() => setChat({ kind: { kind: "team" }, opening: { method: "team_meeting", subject: "performance", urgent: false } })} data-tip="Talk to the whole senior squad. Best at the training ground.">
                Call a team meeting
              </button>
            )}
          </div>
          {GROUPS.map(([g, label]) => {
            const rows = view.contacts.filter((c) => c.group === g && (!q || c.name.toLowerCase().includes(q) || c.role.toLowerCase().includes(q)));
            if (rows.length === 0) return null;
            return (
              <section key={g} className="card">
                <h3>{label}</h3>
                <table className="contacts">
                  <tbody>
                    {rows.map((c) => (
                      <tr key={whoKey(c.who)}>
                        <td>
                          <strong>{c.name}</strong>
                          {c.wants_talk && <span className="tag warn">Wants a word</span>}
                          {c.injured && <span className="tag bad">Injured</span>}
                          {c.on_leave && <span className="tag">On leave</span>}
                          <div className="small muted">{c.role}</div>
                        </td>
                        <td className="small">{moodWord(c.mood)}</td>
                        <td className="small" data-tip="How much they trust you, -100 to 100">
                          Trust {c.trust}
                        </td>
                        <td className="small muted">{c.talks_this_week > 0 ? `${c.talks_this_week}× this week` : ""}</td>
                        <td className="end">
                          <button className="secondary small" onClick={() => setContact({ c })}>
                            Contact
                          </button>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </section>
            );
          })}
        </>
      )}

      {tab === "requests" && (
        <>
          <section className="card">
            <h3>Asking for a word</h3>
            {view.requests.length === 0 && <p className="small muted">Nobody is waiting to talk to you.</p>}
            {view.requests.map((r) => {
              const c = byWho(r.from);
              return (
                <div key={r.id} className="request">
                  <div>
                    <strong>{r.from_name}</strong> {r.urgent && <span className="tag bad">Urgent</span>}{" "}
                    {r.walk_in && (
                      <span className="tag bad" data-tip="They came to your office. Be in the office to talk face to face.">
                        At your door
                      </span>
                    )}
                    {!r.walk_in && (r.pressed ?? 0) > 0 && (
                      <span className="tag" data-tip="You ignored them before. Ignore them again and it will cost you.">
                        Asking again
                      </span>
                    )}
                    <p className="small">{r.reason.replace(/^Came to your office: /, "")}</p>
                    <p className="small muted">
                      Prefers: {METHOD_LABEL[r.method]} · about {SUBJECT_LABEL[r.subject].toLowerCase()} · until {niceDate(r.expires, false)}
                    </p>
                  </div>
                  <div className="row tight">
                    <button
                      className="secondary small"
                      onClick={async () => {
                        await commsApi.declineRequest(r.id).catch((e) => setError(String(e)));
                        reload();
                      }}
                      data-tip="Turning someone down costs a little trust."
                    >
                      Not now
                    </button>
                    {c && (
                      <button className="small" onClick={() => setContact({ c, initial: { method: r.method, subject: r.subject } })}>
                        Talk
                      </button>
                    )}
                  </div>
                </div>
              );
            })}
          </section>
          <section className="card">
            <h3>Occasions</h3>
            {view.occasions.length === 0 && <p className="small muted">No birthdays or injuries to mark today.</p>}
            {view.occasions.map((o, i) => {
              const c = byWho(o.who);
              return (
                <div key={i} className="request">
                  <p className="small">{o.text}</p>
                  {c && (
                    <button className="secondary small" onClick={() => setContact({ c, initial: { method: o.method, subject: o.subject } })}>
                      Reach out
                    </button>
                  )}
                </div>
              );
            })}
          </section>
        </>
      )}

      {tab === "promises" && (
        <section className="card">
          <h3>Promises and actions</h3>
          {view.commitments.length === 0 && <p className="small muted">Nothing yet. Promises you make in conversations appear here until they come due.</p>}
          <table className="contacts">
            <tbody>
              {view.commitments.map((c) => (
                <tr key={c.id}>
                  <td>
                    <span className={`tag ${c.kind === "promise" ? "warn" : ""}`}>{c.kind === "promise" ? "Promise" : "Action"}</span>
                  </td>
                  <td>
                    <strong>{c.who_name}</strong>
                    <div className="small">{c.text}</div>
                  </td>
                  <td className="small muted">{niceDate(c.made, false)}</td>
                  <td className="small">{c.due ? `Due ${niceDate(c.due, false)}` : ""}</td>
                  <td>
                    <span className={`tag ${c.status === "kept" ? "good" : c.status === "broken" ? "bad" : ""}`}>{c.status === "open" ? "Open" : c.status === "kept" ? "Kept" : c.status === "broken" ? "Broken" : "Done"}</span>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </section>
      )}

      {tab === "contracts" && (
        <section className="card">
          <h3>Contract talks</h3>
          {view.negotiations.length === 0 && <p className="small muted">No talks yet. Open them from a conversation with a player or his agent.</p>}
          <table className="contacts">
            <tbody>
              {view.negotiations.map((n) => (
                <tr key={n.id}>
                  <td>
                    <strong>{n.player_name}</strong>
                    <div className="small muted">
                      {n.about.kind === "renewal" ? "New contract" : "Personal terms"} · {n.rep_name}
                    </div>
                  </td>
                  <td className="small">{n.note}</td>
                  <td className="small">
                    {money(n.ask.wage_weekly)}/wk · {n.ask.years}y
                  </td>
                  <td className="small">{LIVE.includes(n.status) ? (n.days_left <= 0 ? "Deadline today" : `${n.days_left} days left`) : ""}</td>
                  <td className="end">
                    <button className="secondary small" onClick={() => setNeg(n.id)}>
                      {LIVE.includes(n.status) ? "Open" : "View"}
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </section>
      )}

      {tab === "public" && (
        <section className="card">
          <h3>Public posts and quotes</h3>
          <p className="small muted">Everything here is public: fans, players, agents and journalists can all see it.</p>
          {view.posts.length === 0 && <p className="small muted">Nothing posted yet.</p>}
          {view.posts.map((p) => (
            <div key={p.id} className="post">
              <small className="muted">
                {niceDate(p.date, false)} · {METHOD_LABEL[p.method]}
                {p.about_name && <> · about {p.about_name}</>}
              </small>
              <p>{p.text}</p>
              <small className="muted">
                ♥ {p.likes.toLocaleString()} · {p.replies.join(" · ")}
              </small>
            </div>
          ))}
        </section>
      )}

      {contact && (
        <StartTalkDialog
          contact={contact.c}
          view={view}
          initial={contact.initial}
          onTalk={(opening) => {
            const kind = contact.c.kind;
            setContact(null);
            if (kind) setChat({ kind, opening });
          }}
          onClose={(changed) => {
            setContact(null);
            if (changed) reload();
          }}
        />
      )}
      {chat && (
        <ChatDialog
          kind={chat.kind}
          opening={chat.opening}
          onClose={(changed) => {
            setChat(null);
            if (changed) reload();
          }}
        />
      )}
      {neg !== null && (
        <NegotiationDialog
          id={neg}
          onClose={(changed) => {
            setNeg(null);
            if (changed) reload();
          }}
        />
      )}
    </>
  );
}
