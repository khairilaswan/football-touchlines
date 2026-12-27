import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, money, niceDate } from "../api";
import Tabs from "../ui/Tabs";
import Modal from "../ui/Modal";
import ChatDialog from "../screens/career/ChatDialog";
import { commsApi, METHOD_LABEL, PLACE_LABEL, SUBJECT_LABEL, whoKey } from "./api";
import NegotiationDialog from "./NegotiationDialog";
import StartTalkDialog from "./StartTalkDialog";
import { LIVE, type CommsView, type Contact, type Opening } from "./types";
import type { Id, MicroEncounter, QuickWordPreset, QuickWordReply, TalkKind, TalkSummary, TalkView } from "../types";
import { openPhone } from "../phone/api";
import { agendaApi } from "../agenda/api";
import { useMoveGuard } from "../agenda/MoveGuard";
import { MEDIATION_TOTAL_MINUTES, evaluateActivityRisk, evaluatePostActionAlert } from "../agenda/matchdayGuard";
import { useGameNav } from "../ui/GameNav";
import { humanizeSnakeTokens } from "../talk/chatHelpers";
import Face, { lookFromSeed } from "../components/Face";
import {
  countPeopleCategories,
  filterAndGroupContacts,
  shirtColorForGroup,
  trustMeta,
  type PeopleCategory,
} from "./peopleHelpers";
import "./comms.css";

type View = "people" | "requests" | "promises" | "contracts" | "public" | "history";

const MEDIATE_PRESETS = [
  "Clear the air between you two",
  "Set up a mentoring partnership",
  "Talk through your positional competition",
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
 * People, requests, promises, contract talks, public posts and past talks in one place.
 * Pick someone and choose how to reach them: in person, by phone, through
 * someone else, on social media or through the press.
 */
export default function CommsPanel({ refresh, onChange }: { refresh: number; onChange: () => void }) {
  const nav = useGameNav();
  const moveGuard = useMoveGuard();
  const [view, setView] = useState<CommsView | null>(null);
  const [tab, setTab] = useState<View>("people");
  const [filter, setFilter] = useState("");
  const [peopleCat, setPeopleCat] = useState<PeopleCategory>("all");
  const [contact, setContact] = useState<{ c: Contact; initial?: Partial<Opening> } | null>(null);
  const [chat, setChat] = useState<{ kind: TalkKind; opening?: Opening; resumeId?: number; initialView?: TalkView } | null>(null);
  const [neg, setNeg] = useState<number | null>(null);
  const [talks, setTalks] = useState<TalkSummary[]>([]);
  const [encounters, setEncounters] = useState<MicroEncounter[]>([]);
  const [quickTarget, setQuickTarget] = useState<Contact | null>(null);
  const [quickPresets, setQuickPresets] = useState<QuickWordPreset[]>([]);
  const [quickText, setQuickText] = useState("");
  const [quickBusy, setQuickBusy] = useState(false);
  const [quickReply, setQuickReply] = useState<QuickWordReply | null>(null);
  const [mediateOpen, setMediateOpen] = useState(false);
  const [medA, setMedA] = useState<Id | "">("");
  const [medB, setMedB] = useState<Id | "">("");
  const [medReason, setMedReason] = useState(MEDIATE_PRESETS[0]);
  const [medBusy, setMedBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [stamp, setStamp] = useState(0);

  useEffect(() => {
    commsApi
      .view()
      .then(setView)
      .catch((e) => setError(String(e)));
    api
      .talkList()
      .then(setTalks)
      .catch(() => {});
    api
      .talkMicroEncounters(null)
      .then(setEncounters)
      .catch(() => setEncounters([]));
  }, [refresh, stamp]);

  useEffect(() => {
    let alive = true;
    const unlisten = listen<number>("talk-changed", () => {
      if (!alive) return;
      api
        .talkList()
        .then((list) => {
          if (alive) setTalks(list);
        })
        .catch(() => {});
    });
    return () => {
      alive = false;
      unlisten.then((fn) => fn()).catch(() => {});
    };
  }, []);

  const reload = () => {
    setStamp((s) => s + 1);
    onChange();
  };

  if (!view) return <p className="muted">{error ?? "Loading…"}</p>;

  const byWho = (w: Contact["who"]) => view.contacts.find((c) => whoKey(c.who) === whoKey(w));
  const live = view.negotiations.filter((n) => LIVE.includes(n.status));
  const openPromises = view.commitments.filter((c) => c.status === "open");
  const openTalks = talks.filter((t) => t.open && t.kind.kind !== "press");
  const squadPlayers = view.contacts
    .filter((c) => c.group === "squad" && c.who.kind === "player")
    .map((c) => ({ id: (c.who as { kind: "player"; id: Id }).id, name: c.name, role: c.role, mood: c.mood }));
  const q = filter.trim().toLowerCase();

  const openQuickWord = (c: Contact) => {
    setError(null);
    setQuickTarget(c);
    setQuickReply(null);
    setQuickText("");
    setQuickPresets([]);
    api
      .talkQuickWordPresets(c.who)
      .then(setQuickPresets)
      .catch(() => setQuickPresets([]));
  };

  const sendQuickWord = async (overrideText?: string) => {
    const body = (overrideText ?? quickText).trim();
    if (!quickTarget || !body || quickBusy) return;
    setQuickBusy(true);
    setError(null);
    try {
      const res = await api.talkQuickWord(quickTarget.who, body);
      setQuickReply(res);
      setQuickText("");
      reload();
    } catch (e) {
      setError(String(e));
    } finally {
      setQuickBusy(false);
    }
  };

  const launchEncounter = async (enc: MicroEncounter) => {
    setError(null);
    try {
      const started = await api.talkStartMicro(enc);
      setChat({ kind: started.kind, resumeId: started.id, initialView: started });
    } catch (e) {
      setError(String(e));
    }
  };

  const openMediationModal = () => {
    setError(null);
    if (squadPlayers.length >= 2) {
      setMedA(squadPlayers[0].id);
      setMedB(squadPlayers[1].id);
    }
    setMedReason(MEDIATE_PRESETS[0]);
    setMediateOpen(true);
  };

  const runMediation = async () => {
    if (medA === "" || medB === "" || medA === medB || medBusy) return;
    setMedBusy(true);
    setError(null);
    try {
      const started = await api.talkStartMediation(medA, medB, medReason.trim() || null);
      setMediateOpen(false);
      setChat({ kind: started.kind, resumeId: started.id });
      agendaApi
        .view()
        .then((av) => {
          const alert = evaluatePostActionAlert(av);
          if (alert) nav?.notify?.(alert);
        })
        .catch(() => {});
    } catch (e) {
      setError(String(e));
    } finally {
      setMedBusy(false);
    }
  };

  const launchMediation = async () => {
    if (medA === "" || medB === "" || medA === medB || medBusy) return;
    try {
      const av = await agendaApi.view();
      const risk = evaluateActivityRisk(
        av,
        "Holding a mediation session (15–45 min)",
        MEDIATION_TOTAL_MINUTES,
        "Start mediation anyway",
      );
      if (risk) {
        moveGuard.guard({
          question: risk.title,
          move: false,
          inPerson: av.in_person,
          matchRisk: risk,
          onGoToMatch: nav?.proceedSchedule
            ? () => {
                setMediateOpen(false);
                nav.proceedSchedule?.();
              }
            : undefined,
          run: () => runMediation(),
        });
        return;
      }
    } catch {
      /* proceed if agenda inactive */
    }
    await runMediation();
  };

  return (
    <>
      {moveGuard.dialog}
      <header className="page-head">
        <h1>Contacts &amp; Meetings</h1>
        <div className="row tight" style={{ alignItems: "center" }}>
          <span className="place-pick muted small" data-tip="Where you are comes from your schedule. Change it on the Schedule screen. Football talk lands best at the training ground, and you can only talk face to face with people who are where you are.">
            You are at the {PLACE_LABEL[view.place].toLowerCase()}
          </span>
          <button
            type="button"
            className="small"
            onClick={() => openPhone({ app: "kickchat" })}
            data-tip="Open your Phone (press P) for KickChat DMs & groups, Calls, external contact discovery, KickFeed and News"
          >
            📱 Open Phone
          </button>
        </div>
      </header>
      {error && <p className="error">{error}</p>}
      <Tabs<View> header
        tabs={[
          ["people", "People"],
          ["requests", "Requests", view.requests.length + view.occasions.length || undefined, "People who asked for a word, and occasions to reach out"],
          ["promises", "Promises and actions", openPromises.length || undefined],
          ["contracts", "Contract talks", live.length || undefined],
          ["public", "Public posts"],
          ["history", "Past talks", openTalks.length || undefined, "Resume open talks or review transcripts of past conversations"],
        ]}
        value={tab}
        onChange={setTab}
      />

      {tab === "people" && (() => {
        const catCounts = countPeopleCategories(view.contacts);
        const sections = filterAndGroupContacts(view.contacts, peopleCat, filter);
        const catButtons: [PeopleCategory, string, number][] = [
          ["all", "All", catCounts.all],
          ...(catCounts.attention > 0 ? ([["attention", "Needs attention", catCounts.attention]] as [PeopleCategory, string, number][]) : []),
          ["squad", "Squad", catCounts.squad],
          ["staff", "Staff", catCounts.staff],
          ["board", "Board", catCounts.board],
          ...(catCounts.agents > 0 ? ([["agents", "Agents", catCounts.agents]] as [PeopleCategory, string, number][]) : []),
        ];
        return (
          <div className="ppl-page">
            <div className="ppl-toolbar">
              <div className="ppl-search-row">
                <input
                  className="grow ppl-search-input"
                  placeholder="Search by name or role…"
                  value={filter}
                  onChange={(e) => setFilter(e.target.value)}
                  aria-label="Search contacts by name or role"
                />
                {squadPlayers.length >= 2 && (
                  <button
                    type="button"
                    className="secondary"
                    onClick={openMediationModal}
                    data-tip="Bring two squad players into your office together to clear the air or pair them up for mentoring."
                  >
                    Mediate / Pair up
                  </button>
                )}
                {view.can_meet_team && (
                  <button
                    type="button"
                    onClick={() => setChat({ kind: { kind: "team" }, opening: { method: "team_meeting", subject: "performance", urgent: false } })}
                    data-tip="Talk to the whole senior squad. Best at the training ground."
                  >
                    Call a team meeting
                  </button>
                )}
              </div>
              <div className="ppl-cat-bar" role="tablist" aria-label="Filter contacts by group">
                {catButtons.map(([catKey, label, count]) => (
                  <button
                    key={catKey}
                    type="button"
                    role="tab"
                    aria-selected={peopleCat === catKey}
                    className={`ppl-cat-btn ${peopleCat === catKey ? "is-active" : ""} ${catKey === "attention" ? "is-attn" : ""}`}
                    onClick={() => setPeopleCat(catKey)}
                  >
                    <span>{label}</span>
                    <span className="ppl-cat-count">{count}</span>
                  </button>
                ))}
              </div>
            </div>

            {encounters.length > 0 && !q && (
              <section className="ppl-encounters">
                <div className="ppl-enc-head">
                  <h3>Around the {PLACE_LABEL[view.place].toLowerCase()}</h3>
                  <span className="small muted">Passing 1–2 line exchanges · no diary time</span>
                </div>
                <div className="ppl-enc-grid">
                  {encounters.map((enc) => (
                    <button key={enc.id} type="button" className="ppl-enc-card" onClick={() => launchEncounter(enc)}>
                      <span className="ppl-enc-setting">{enc.setting}</span>
                      <strong className="ppl-enc-title">{enc.title}</strong>
                      <span className="ppl-enc-teaser">{enc.teaser}</span>
                    </button>
                  ))}
                </div>
              </section>
            )}

            {sections.length === 0 ? (
              <section className="card ppl-empty">
                <p className="muted">No contacts match your current filter.</p>
                {(filter || peopleCat !== "all") && (
                  <button
                    type="button"
                    className="secondary small"
                    onClick={() => {
                      setFilter("");
                      setPeopleCat("all");
                    }}
                  >
                    Reset filters
                  </button>
                )}
              </section>
            ) : (
              sections.map((sec) => (
                <section key={sec.group} className="card ppl-group">
                  <div className="ppl-group-head">
                    <h3>{sec.label}</h3>
                    <span className="ppl-group-count">{sec.contacts.length}</span>
                  </div>
                  <div className="ppl-list">
                    {sec.contacts.map((c) => {
                      const tm = trustMeta(c.trust);
                      const moodLabel = moodWord(c.mood);
                      const seed = whoKey(c.who);
                      const openProfile = () => {
                        if (c.who.kind === "player" && nav?.openPlayer) {
                          nav.openPlayer(c.who.id);
                        } else if (nav?.openNpc) {
                          nav.openNpc(c.who);
                        }
                      };
                      const canOpenProfile = (c.who.kind === "player" && Boolean(nav?.openPlayer)) || Boolean(nav?.openNpc);
                      return (
                        <div key={seed} className={`ppl-row ${c.wants_talk ? "is-attn" : ""}`}>
                          <div className="ppl-person">
                            <span className="ppl-avatar" aria-hidden>
                              <Face look={lookFromSeed(seed)} size={34} shirt={shirtColorForGroup(c.group)} />
                            </span>
                            <div className="ppl-identity">
                              <div className="ppl-name-line">
                                {canOpenProfile ? (
                                  <button type="button" className="link ppl-name-btn" onClick={openProfile}>
                                    {c.name}
                                  </button>
                                ) : (
                                  <strong className="ppl-name-text">{c.name}</strong>
                                )}
                                {c.wants_talk && <span className="ppl-flag is-warn">Wants a word</span>}
                                {c.injured && <span className="ppl-flag is-bad">Injured</span>}
                                {c.on_leave && <span className="ppl-flag is-muted">On leave</span>}
                              </div>
                              <div className="ppl-role">{c.role}</div>
                            </div>
                          </div>

                          <div className="ppl-meta">
                            {moodLabel && (
                              <span
                                className={`ppl-mood ${(c.mood ?? 0) >= 15 ? "is-good" : (c.mood ?? 0) <= -15 ? "is-bad" : ""}`}
                                title="Current morale / mood"
                              >
                                {moodLabel}
                              </span>
                            )}
                            {c.talks_this_week > 0 && (
                              <span className="ppl-talks">{c.talks_this_week}× this wk</span>
                            )}
                          </div>

                          <div className="ppl-trust" data-tip="How much they trust you (-100 to +100)">
                            <div className="ppl-trust-top">
                              <span className="ppl-trust-label">Trust · {tm.label}</span>
                              <span className={`ppl-trust-val is-${tm.band}`}>{tm.signed}</span>
                            </div>
                            <div className="ppl-trust-track" aria-hidden>
                              <div className="ppl-trust-mid" />
                              <div className={`ppl-trust-fill is-${tm.band}`} style={{ width: `${tm.pct}%` }} />
                            </div>
                          </div>

                          <div className="ppl-actions">
                            <button
                              type="button"
                              className="secondary small"
                              onClick={() => openQuickWord(c)}
                              data-tip="Send a brief 1-line message — instant reply, zero diary time."
                            >
                              Quick word
                            </button>
                            <button type="button" className="secondary small" onClick={() => setContact({ c })}>
                              Contact
                            </button>
                          </div>
                        </div>
                      );
                    })}
                  </div>
                </section>
              ))
            )}
          </div>
        );
      })()}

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
                    <div className="small">{humanizeSnakeTokens(c.text)}</div>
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

      {tab === "history" && (
        <section className="card">
          <h3>Past talks</h3>
          <p className="small muted">Open conversations can be picked up where you left off; closed conversations can be reviewed any time.</p>
          {talks.length === 0 && <p className="small muted">No conversations recorded yet.</p>}
          <table className="contacts">
            <tbody>
              {talks.map((t) => (
                <tr key={t.id}>
                  <td>
                    <strong>{t.with_name}</strong>{" "}
                    <span className={`tag ${t.open ? "warn" : ""}`}>{t.open ? "Open" : "Closed"}</span>
                    {t.summary && <div className="small muted">{t.summary}</div>}
                  </td>
                  <td className="small muted">{niceDate(t.date, false)}</td>
                  <td className="end">
                    <button
                      type="button"
                      className={t.open ? "small" : "secondary small"}
                      onClick={() => setChat({ kind: t.kind, resumeId: t.id })}
                    >
                      {t.open ? "Resume" : "View"}
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </section>
      )}

      {mediateOpen && (
        <Modal
          title="Mediate / Pair up two players"
          onClose={() => setMediateOpen(false)}
          footer={
            <>
              <button type="button" className="secondary" onClick={() => setMediateOpen(false)}>
                Cancel
              </button>
              <button type="button" disabled={medBusy || medA === "" || medB === "" || medA === medB} onClick={launchMediation}>
                {medBusy ? "Starting…" : "Call them in"}
              </button>
            </>
          }
        >
          <p className="small muted">Bring two squad players into your office together to settle a disagreement, set up mentoring, or talk through competition for a place.</p>
          <div className="row wrap tight">
            <label className="neg-field grow">
              <span>First player</span>
              <select value={medA} onChange={(e) => setMedA(Number(e.target.value))}>
                {squadPlayers.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.name} ({p.role})
                  </option>
                ))}
              </select>
            </label>
            <label className="neg-field grow">
              <span>Second player</span>
              <select value={medB} onChange={(e) => setMedB(Number(e.target.value))}>
                {squadPlayers.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.name} ({p.role})
                  </option>
                ))}
              </select>
            </label>
          </div>
          {medA !== "" && medA === medB && <p className="small warn-text">Pick two different players.</p>}
          <div className="mediate-presets">
            {MEDIATE_PRESETS.map((preset) => (
              <button
                key={preset}
                type="button"
                className={`chip small ${medReason === preset ? "active" : ""}`}
                onClick={() => setMedReason(preset)}
              >
                {preset}
              </button>
            ))}
          </div>
          <label className="neg-field">
            <span>Reason / focus</span>
            <input value={medReason} maxLength={160} onChange={(e) => setMedReason(e.target.value)} placeholder="What do you want them to work through?" />
          </label>
        </Modal>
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
      {quickTarget && (
        <Modal
          title={`Quick word · ${quickTarget.name}`}
          onClose={() => setQuickTarget(null)}
          footer={
            <>
              <button
                type="button"
                className="secondary"
                onClick={() => {
                  const c = quickTarget;
                  setQuickTarget(null);
                  setContact({ c });
                }}
              >
                Open full talk →
              </button>
              <button type="button" onClick={() => setQuickTarget(null)}>
                Done
              </button>
            </>
          }
        >
          <p className="small muted">Send a brief 1-line check-in — takes no diary time and gets an instant reply.</p>
          {quickPresets.length > 0 && !quickReply && (
            <div className="quick-word-presets">
              {quickPresets.map((p) => (
                <button
                  key={p.id}
                  type="button"
                  className="secondary small"
                  disabled={quickBusy}
                  onClick={() => sendQuickWord(p.text)}
                  title={p.text}
                >
                  {p.label}
                </button>
              ))}
            </div>
          )}
          {!quickReply ? (
            <form
              className="row tight quick-word-form"
              onSubmit={(e) => {
                e.preventDefault();
                sendQuickWord();
              }}
            >
              <input
                className="grow"
                value={quickText}
                maxLength={180}
                disabled={quickBusy}
                onChange={(e) => setQuickText(e.target.value)}
                placeholder={`Write a quick line to ${quickTarget.name}…`}
                autoFocus
              />
              <button type="submit" disabled={quickBusy || !quickText.trim()}>
                {quickBusy ? "Sending…" : "Send"}
              </button>
            </form>
          ) : (
            <div className="quick-word-thread">
              <div className="qw-msg me">
                <span className="small muted">You</span>
                <p>{quickReply.sent}</p>
              </div>
              <div className="qw-msg them">
                <span className="small muted">
                  {quickReply.who_name} · {quickReply.who_role}
                  {quickReply.by_ai ? " · AI" : ""}
                </span>
                <p>{quickReply.reply}</p>
                {quickReply.deltas.length > 0 && (
                  <div className="turn-deltas">
                    {quickReply.deltas.map(([label, val], di) => (
                      <span
                        key={di}
                        className={`turn-delta-pill ${val > 0 ? "pos" : "neg"}`}
                        data-tip={quickReply.delta_reasons[di] || undefined}
                      >
                        {label} {val > 0 ? `+${val}` : val}
                        {quickReply.delta_reasons[di] && <span className="delta-why"> · {quickReply.delta_reasons[di]}</span>}
                      </span>
                    ))}
                  </div>
                )}
                {quickReply.note && <p className="small muted">{quickReply.note}</p>}
              </div>
            </div>
          )}
        </Modal>
      )}
      {chat && (
        <ChatDialog
          kind={chat.kind}
          opening={chat.opening}
          resumeId={chat.resumeId}
          initialView={chat.initialView}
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
