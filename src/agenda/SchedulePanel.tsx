import { useEffect, useState } from "react";
import { niceDate } from "../api";
import Tabs from "../ui/Tabs";
import ChatDialog from "../screens/career/ChatDialog";
import { NpcCardDialog } from "../npc/NpcCard";
import { talkKindFor } from "../npc/talkKind";
import HoverCard from "../ui/HoverCard";
import { EntityCardView } from "../ui/EntityCard";
import { agendaApi } from "./api";
import BookDialog from "./BookDialog";
import type { TalkKind } from "../types";
import type { AgendaView, EntryView, Kind, Place, Report, Slot, Who } from "./types";
import { COMING_SOON_PLACES, PLACE_TITLE, SLOTS, SLOT_TITLE, clockOf, duration, whoKey } from "./types";
import { useMoveGuard } from "./MoveGuard";
import VisitDialog from "./VisitDialog";
import RoutineSetup from "./RoutineSetup";
import { ReportDialog } from "./MeetingReport";
import "./agenda.css";

type View = "today" | "planner" | "meetings" | "routines";

/** Where you are, your day planner, meetings and routines. */
export default function SchedulePanel({ refresh, onChange, onPlayer, embedded }: { refresh: number; onChange: () => void; onPlayer: (id: number) => void; embedded?: boolean }) {
  const [view, setView] = useState<AgendaView | null>(null);
  const [tab, setTab] = useState<View>("today");
  const [note, setNote] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [booking, setBooking] = useState<{ kind?: Kind; date?: string; slot?: Slot; urgent?: boolean; club?: number } | null>(null);
  /** A meeting under way, as a conversation. */
  const [meeting, setMeeting] = useState<number | null>(null);
  const [meetingPress, setMeetingPress] = useState(false);
  const [visiting, setVisiting] = useState(false);
  const moveGuard = useMoveGuard();
  /** A conversation started from "Here with you". */
  const [chat, setChat] = useState<TalkKind | null>(null);
  /** The full profile of someone in "Here with you" who is not a player. */
  const [npcCard, setNpcCard] = useState<Who | null>(null);
  /** A meeting report being read. */
  const [report, setReport] = useState<{ title: string; report: Report } | null>(null);

  useEffect(() => {
    agendaApi.view().then(setView).catch((e) => setError(String(e)));
  }, [refresh]);

  if (error && !view) return <p className="error">{error}</p>;
  if (!view) return <p className="muted">Loading…</p>;
  if (!view.active) return <p className="muted">Only the owner, director and manager keep a club diary.</p>;

  async function run(task: () => Promise<{ message: string; view: AgendaView } | AgendaView>) {
    setError(null);
    try {
      const r = await task();
      if ("active" in r) {
        setView(r);
      } else {
        setView(r.view);
        setNote(r.message);
      }
      onChange();
    } catch (e) {
      setError(String(e));
    }
  }

  /** Goes somewhere, asking first if set in Options (and before walking out of a talk). */
  const goTo = (p: Place, minutes: number) =>
    moveGuard.guard({
      question: `Go to the ${PLACE_TITLE[p].toLowerCase()}?`,
      detail: `Getting there takes ${duration(minutes)}.`,
      move: true,
      inPerson: view.in_person,
      run: () => run(() => agendaApi.go(p)),
    });

  /** Opens a meeting that is due as a conversation with everyone there. */
  const hold = (e: EntryView) =>
    moveGuard.guard({
      question: `Go to the ${e.title.toLowerCase()}?`,
      move: false,
      inPerson: view.in_person,
      run: async () => {
        setError(null);
        try {
          const r = await agendaApi.openMeeting(e.id);
          setView(r.view);
          setMeetingPress(r.press);
          setMeeting(r.conv);
          onChange();
        } catch (x) {
          setError(String(x));
        }
      },
    });

  /** Someone else holds a meeting due today; show their report. */
  const handOver = async (e: EntryView) => {
    setError(null);
    try {
      const r = await agendaApi.handOver(e.id);
      setView(r.view);
      setReport({ title: `Report: ${e.title.toLowerCase()}`, report: r.report });
      onChange();
    } catch (x) {
      setError(String(x));
    }
  };
  const readReport = (e: EntryView) => e.report && setReport({ title: `${e.status === "missed" ? "Missed" : "Report"}: ${e.title.toLowerCase()}`, report: e.report });

  const n = view.now;
  const planned = view.upcoming.filter((e) => e.status === "planned");
  const meetingsAhead = planned.filter((e) => view.kinds.find((k) => k.kind === e.kind)?.meeting);
  const todayOpen = view.today.filter((e) => e.status === "planned");
  const canWatch = n.place === "training_ground" || n.place === "academy";

  return (
    <>
      <header className={embedded ? "row spread section-head" : "page-head spread"}>
        {embedded ? <h2>Your day</h2> : <h1>Schedule and meetings</h1>}
        <div className="row tight">
          <button className="secondary" onClick={() => setBooking({ urgent: true })} data-tip="Call a meeting today or tomorrow, outside the normal rules">
            Urgent meeting
          </button>
          <button onClick={() => setBooking({})}>Schedule…</button>
        </div>
      </header>
      <Tabs<View>
        tabs={[
          ["today", "Today", todayOpen.length || undefined, "Where you are, who is here and what is on today"],
          ["planner", "Planner", undefined, "Your next two weeks in morning, afternoon and evening slots"],
          ["meetings", "Meetings", meetingsAhead.length || undefined, "Booked meetings and what came of past ones"],
          ["routines", "Routine", undefined, "Regular meetings and visits: set them up in a few clicks"],
        ]}
        value={tab}
        onChange={setTab}
      />
      {note && (
        <div className="notice spread">
          <span>{note}</span>
          <button className="link small" onClick={() => setNote(null)}>
            Dismiss
          </button>
        </div>
      )}
      {error && <p className="error small">{error}</p>}

      {tab === "today" && (
        <div className="agenda-today">
          <section className="card where-card">
            <h3>
              {niceDate(n.date)}, <span className="where-clock">{view.clock}</span> {n.day_over && <span className="muted small">day over</span>}
            </h3>
            <p>
              You are at the <strong>{PLACE_TITLE[n.place].toLowerCase()}</strong> in <strong>{view.town}</strong>.{" "}
              <span className="muted">{view.places.find((p) => p.place === n.place)?.blurb}</span>
            </p>
            {view.coming_up && (
              <p className="small">
                Next today: <strong>{view.coming_up[1]}</strong> at {view.coming_up[0]}. Continue takes you there.
              </p>
            )}
            {view.tonight && <p className="small muted">Tonight you stay in {view.tonight}.</p>}
            {view.start_places && (
              <label className="small muted start-place" data-tip="Where you are at eight each morning, unless you stayed overnight in another town. Takes effect from tomorrow.">
                Start my day at{" "}
                <select
                  value={view.start_place ?? ""}
                  onChange={(e) => {
                    const v = e.target.value as Place | "";
                    run(() => agendaApi.setStartPlace(v === "" ? null : v));
                  }}
                >
                  <option value="">Usual for my job ({PLACE_TITLE[view.start_default].toLowerCase()})</option>
                  {view.start_places.map((p) => (
                    <option key={p} value={p}>
                      {PLACE_TITLE[p]}
                    </option>
                  ))}
                </select>
              </label>
            )}
            {view.trip_home && (
              <div className="notice spread small">
                <span>
                  Heading home from {view.trip_home.from} at <strong>{view.trip_home.leave}</strong> ({duration(view.trip_home.minutes)}).
                </span>
                <span className="row tight">
                  <button className="link small" onClick={() => run(() => agendaApi.tripHome("later"))} data-tip="Set off an hour later">
                    Later
                  </button>
                  <button className="link small" onClick={() => run(() => agendaApi.tripHome("stay"))} data-tip="Spend the night here">
                    Stay the night
                  </button>
                  <button
                    className="link small"
                    onClick={() => moveGuard.guard({ question: "Travel home now?", move: true, inPerson: view.in_person, run: () => run(() => agendaApi.tripHome("now")) })}
                  >
                    Go now
                  </button>
                </span>
              </div>
            )}
            <div className="place-grid">
              {view.places.map((info) => {
                const p = info.place;
                const soon = COMING_SOON_PLACES.includes(p);
                return (
                  <button
                    key={`${p}-${info.here_town}`}
                    className={`place ${p === n.place ? "here" : ""} ${soon ? "soon" : ""}`}
                    onClick={() => goTo(p, info.minutes)}
                    data-tip={soon ? "Coming soon." : `${info.blurb} Getting there takes ${duration(info.minutes)}.`}
                    disabled={p === n.place || soon}
                  >
                    <strong>
                      {info.title}
                      {!info.here_town && <span className="small muted"> · {view.home_town}</span>}
                    </strong>
                    <span className="small muted">{soon ? "Coming soon" : p === n.place ? "You are here" : `${duration(info.minutes)} · ${info.people > 0 ? `${info.people} people` : "nobody about"}`}</span>
                  </button>
                );
              })}
            </div>
            <button className="link small" onClick={() => setVisiting(true)} data-tip="Travel to another club's ground, now or on a booked day">
              Visit another club…
            </button>
            {canWatch && (
              <div className="watch">
                <button onClick={() => run(() => agendaApi.attend())} disabled={n.day_over}>
                  {n.place === "academy" ? "Watch the youth teams" : "Watch training"}
                </button>{" "}
                {view.visit_factor < 0.999 && <span className="small muted">Impact of a visit now: {Math.round(view.visit_factor * 100)}%</span>}
                {view.visit_warning && <p className="small warn-text">{view.visit_warning}</p>}
                <p className="small muted">Takes the rest of this part of the day. You can talk to anyone here face to face, which counts for more than a phone call.</p>
              </div>
            )}
          </section>

          <section className="card">
            <h3>Today</h3>
            {view.today.length === 0 && <p className="muted small">Nothing booked.</p>}
            <ul className="plain entries">
              {view.today.map((e) => (
                <EntryRow key={e.id} e={e} onHold={() => hold(e)} onCancel={() => run(() => agendaApi.cancel(e.id))} onHandOver={() => handOver(e)} onReport={() => readReport(e)} />
              ))}
            </ul>
            {view.crisis && <p className="small warn-text">Pressing: {view.crisis}.</p>}
          </section>

          <section className="card here-card">
            <h3>
              Here with you <span className="muted small">({view.here.length})</span>
            </h3>
            {view.here.length === 0 && <p className="muted small">Nobody to talk to in person here. Go somewhere else, or use the phone.</p>}
            <ul className="plain here-list">
              {view.here.map((p) => (
                <HereRow
                  key={whoKey(p.who)}
                  name={p.name}
                  role={p.role}
                  who={p.who}
                  onPlayer={onPlayer}
                  onProfile={() => setNpcCard(p.who)}
                  onContact={(k) => setChat(k)}
                />
              ))}
            </ul>
          </section>
        </div>
      )}

      {tab === "planner" && (
        <section className="card">
          <p className="small muted">Click a free slot to book it. Matches take the afternoon and evening; routine meetings are marked with a dot.</p>
          <div className="planner">
            <div />
            {SLOTS.map((s) => (
              <div key={s} className="planner-head">
                {SLOT_TITLE[s]}
              </div>
            ))}
            {view.week.map((d) => (
              <PlannerRow
                key={d.date}
                day={d}
                today={d.date === n.date}
                gone={d.date === n.date ? (n.day_over ? 3 : SLOTS.indexOf(n.slot)) : 0}
                entries={[...view.today, ...view.upcoming]}
                onBook={(slot) => setBooking({ date: d.date, slot, kind: "training" })}
                onOpen={(e) => (e.date === n.date && e.topics.length > 0 ? hold(e) : setTab("meetings"))}
              />
            ))}
          </div>
        </section>
      )}

      {tab === "meetings" && (
        <div className="agenda-two">
          <section className="card">
            <h3>Coming up</h3>
            {planned.length === 0 && <p className="muted small">Nothing booked.</p>}
            <ul className="plain entries">
              {planned.map((e) => (
                <EntryRow key={e.id} e={e} withDate onCancel={() => run(() => agendaApi.cancel(e.id))} onAuto={(a) => run(() => agendaApi.setAuto(e.id, a))} />
              ))}
            </ul>
          </section>
          <section className="card">
            <h3>Recently</h3>
            {view.recent.length === 0 && <p className="muted small">Nothing yet.</p>}
            <ul className="plain entries">
              {view.recent.map((e) => (
                <EntryRow key={e.id} e={e} withDate onReport={() => readReport(e)} />
              ))}
            </ul>
          </section>
        </div>
      )}

      {tab === "routines" && <RoutineSetup view={view} onSet={(r) => run(() => agendaApi.setRoutine(r))} onPreset={(p) => run(() => agendaApi.preset(p))} />}

      {visiting && (
        <VisitDialog
          onClose={() => setVisiting(false)}
          onGo={(club) => {
            setVisiting(false);
            run(() => agendaApi.visit(club));
          }}
          onBook={(club) => {
            setVisiting(false);
            setBooking({ kind: "trip", club });
          }}
        />
      )}
      {booking && (
        <BookDialog
          view={view}
          initial={booking}
          onClose={() => setBooking(null)}
          onBooked={(v, m, start) => {
            setView(v);
            setNote(m);
            setBooking(null);
            onChange();
            // A meeting called now starts straight away.
            const e = start !== undefined ? v.today.find((x) => x.id === start) : undefined;
            if (e) hold(e);
          }}
        />
      )}
      {meeting !== null && (
        <ChatDialog
          kind={meetingPress ? { kind: "press", fixture: null } : { kind: "team" }}
          resumeId={meeting}
          onClose={() => {
            setMeeting(null);
            agendaApi.view().then(setView).catch(() => {});
            onChange();
          }}
        />
      )}
      {moveGuard.dialog}
      {chat && (
        <ChatDialog
          kind={chat}
          onClose={() => {
            setChat(null);
            onChange();
          }}
        />
      )}
      {report && <ReportDialog title={report.title} report={report.report} onClose={() => setReport(null)} />}
      {npcCard && <NpcCardDialog who={npcCard} onClose={() => setNpcCard(null)} onContact={(k) => setChat(k)} />}
    </>
  );
}

function EntryRow({
  e,
  withDate,
  onHold,
  onCancel,
  onAuto,
  onHandOver,
  onReport,
}: {
  e: EntryView;
  withDate?: boolean;
  onHold?: () => void;
  onCancel?: () => void;
  onAuto?: (a: boolean) => void;
  onHandOver?: () => void;
  onReport?: () => void;
}) {
  const meeting = e.topics.length > 0 || e.invitees.length > 0;
  return (
    <li className={`entry st-${e.status}`}>
      <div className="spread">
        <span>
          {withDate && <span className="small muted">{niceDate(e.date, false)} · </span>}
          <span className="small muted">{e.minute !== null ? clockOf(e.minute) : SLOT_TITLE[e.slot]}</span> <strong>{e.title}</strong>
          {e.urgent && <span className="tag warn">urgent</span>}
          {e.routine && <span className="tag">routine</span>}
          {e.status !== "planned" && <span className="tag">{e.status}</span>}
        </span>
        <span className="row tight">
          {e.status === "planned" && onHold && e.topics.length > 0 && (
            <button className="small" onClick={onHold} data-tip={e.kind === "press_conference" ? "Face the reporters: about 45 minutes" : "Start the meeting: an hour, half now and half when you end it"}>
              {e.kind === "press_conference" ? "Hold the press conference" : e.conv !== null ? "Back to the meeting" : "Start the meeting"}
            </button>
          )}
          {e.status === "planned" && onHandOver && e.topics.length > 0 && e.conv === null && (
            <button className="link small" onClick={onHandOver} data-tip="Someone else runs it now and sends you a report">
              Hand over
            </button>
          )}
          {e.status === "planned" && onCancel && (
            <button className="link small" onClick={onCancel}>
              Call off
            </button>
          )}
          {e.report && onReport && (
            <button className="link small report-link" onClick={onReport} data-tip="What happened at the meeting">
              Read the report
            </button>
          )}
        </span>
      </div>
      <div className="small muted">
        {PLACE_TITLE[e.place]}
        {meeting && e.invitee_names.length > 0 && (
          <span data-tip={e.invitee_names.join(", ")}>
            {" "}
            · {e.invitee_names.length <= 3 ? e.invitee_names.join(", ") : `${e.invitee_names.slice(0, 2).join(", ")} and ${e.invitees.length - 2} more`}
          </span>
        )}
      </div>
      {e.status === "planned" && meeting && onAuto && (
        <label className="check small">
          <input type="checkbox" checked={e.auto} onChange={(x) => onAuto(x.target.checked)} /> Held for me if I don't take it
        </label>
      )}
      {e.outcome && <div className="small outcome">{e.outcome}</div>}
    </li>
  );
}

function HereRow({
  name,
  role,
  who,
  onPlayer,
  onProfile,
  onContact,
}: {
  name: string;
  role: string;
  who: Who;
  onPlayer: (id: number) => void;
  onProfile: () => void;
  onContact: (kind: TalkKind) => void;
}) {
  const talk = talkKindFor(who);
  const label = (
    <button
      className="link npc-name"
      onClick={() => (who.kind === "player" ? onPlayer(who.id) : onProfile())}
      data-tip={who.kind === "player" ? "Open the player profile" : "Open the profile"}
    >
      {name}
    </button>
  );
  return (
    <li className="here-row">
      <span className="here-who">
        <span className="here-name">
          <HoverCard card={() => <EntityCardView kind={who.kind === "user" ? "player" : who.kind} id={who.kind === "user" ? 0 : who.id} fallback={{ title: name, detail: role }} />}>{label}</HoverCard>
          {/* Talk opens the conversation straight away. */}
          <button
            className="secondary small"
            disabled={!talk}
            onClick={() => talk && onContact(talk)}
            data-tip={talk ? `Talk to ${name.split(" ")[0]} face to face: 30 minutes, half when it starts and half when you end it` : "Not reachable in person"}
          >
            Talk
          </button>
        </span>
        <div className="small muted">{role}</div>
      </span>
    </li>
  );
}

function PlannerRow({
  day,
  today,
  gone,
  entries,
  onBook,
  onOpen,
}: {
  day: AgendaView["week"][number];
  today: boolean;
  gone: number;
  entries: EntryView[];
  onBook: (s: Slot) => void;
  onOpen: (e: EntryView) => void;
}) {
  return (
    <>
      <div className={`planner-day ${today ? "today" : ""}`}>{niceDate(day.date, false)}</div>
      {SLOTS.map((s, i) => {
        const label = day.slots[i];
        const id = day.entry_ids[i];
        const e = id !== null ? entries.find((x) => x.id === id) : undefined;
        if (i < gone && !e) return <div key={s} className="planner-cell match" />;
        if (label === "Match") return <div key={s} className="planner-cell match">Match</div>;
        if (e)
          return (
            <button key={s} className={`planner-cell booked k-${e.kind}`} onClick={() => onOpen(e)} data-tip={e.outcome ?? e.invitee_names.slice(0, 8).join(", ")}>
              {e.routine && <i className="routine-dot" />}
              {e.title}
            </button>
          );
        return (
          <button key={s} className="planner-cell free" onClick={() => onBook(s)} aria-label={`Book ${SLOT_TITLE[s].toLowerCase()}`}>
            +
          </button>
        );
      })}
    </>
  );
}
