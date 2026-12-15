import { useEffect, useMemo, useState } from "react";
import { api, niceDate } from "../api";
import Tabs from "../ui/Tabs";
import Modal from "../ui/Modal";
import ChatDialog from "../screens/career/ChatDialog";
import { NpcCardDialog } from "../npc/NpcCard";
import { talkKindFor } from "../npc/talkKind";
import HoverCard from "../ui/HoverCard";
import { EntityCardView } from "../ui/EntityCard";
import { agendaApi } from "./api";
import BookDialog from "./BookDialog";
import type { DailyBlocks, TalkKind } from "../types";
import type { AgendaView, Candidate, EntryView, Kind, PersonHere, Place, PlaceInfo, Report, Slot, Who } from "./types";
import { COMING_SOON_PLACES, PLACE_TITLE, SLOT_TITLE, clockOf, duration, whoKey } from "./types";
import { useMoveGuard } from "./MoveGuard";
import { DAY_END_MINUTE, KIND_DURATION_MINUTES, evaluateActivityRisk, evaluateMoveRisk, evaluateVisitClubRisk, getEventPillState } from "./matchdayGuard";
import VisitDialog from "./VisitDialog";
import RoutineSetup from "./RoutineSetup";
import { ReportDialog } from "./MeetingReport";
import HybridPlanner from "./HybridPlanner";
import "./agenda.css";

type View = "planner" | "meetings" | "routines";

const SUMMON_PLACES: Place[] = ["office", "training_ground", "academy", "boardroom", "town"];

/** Where you are, your day planner, meetings and routines. */
export default function SchedulePanel({
  refresh,
  onChange,
  onPlayer,
  onGoToMatch,
  embedded,
}: {
  refresh: number;
  onChange: () => void;
  onPlayer: (id: number) => void;
  onGoToMatch?: () => void;
  embedded?: boolean;
}) {
  const [view, setView] = useState<AgendaView | null>(null);
  const [tab, setTab] = useState<View>("planner");
  const [whereOpen, setWhereOpen] = useState(false);
  const [note, setNote] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [booking, setBooking] = useState<{ kind?: Kind; date?: string; slot?: Slot; minute?: number; urgent?: boolean; club?: number } | null>(null);
  /** A meeting under way, as a conversation. */
  const [meeting, setMeeting] = useState<number | null>(null);
  const [meetingPress, setMeetingPress] = useState(false);
  const [visiting, setVisiting] = useState(false);
  const [inviting, setInviting] = useState(false);
  const [hereGroup, setHereGroup] = useState<string>("all");
  const [hereQuery, setHereQuery] = useState("");
  const moveGuard = useMoveGuard();
  /** A conversation started from "Here with you". */
  const [chat, setChat] = useState<TalkKind | null>(null);
  /** The full profile of someone in "Here with you" who is not a player. */
  const [npcCard, setNpcCard] = useState<Who | null>(null);
  /** A meeting report being read. */
  const [report, setReport] = useState<{ title: string; report: Report } | null>(null);
  const [dailyBlocks, setDailyBlocks] = useState<DailyBlocks | undefined>(undefined);

  useEffect(() => {
    agendaApi.view().then(setView).catch((e) => setError(String(e)));
  }, [refresh]);

  useEffect(() => {
    if (tab !== "routines") return;
    api
      .trainingView()
      .then((tv) => setDailyBlocks(tv.daily_blocks))
      .catch(() => {});
  }, [tab, refresh]);

  // Reset sub-zone filter when moving to another place.
  const currentPlace = view?.now.place;
  useEffect(() => {
    setHereGroup("all");
    setHereQuery("");
  }, [currentPlace]);

  const hereGroups = useMemo(() => {
    if (!view) return [] as { group: string; order: number; people: PersonHere[] }[];
    const map = new Map<string, { group: string; order: number; people: PersonHere[] }>();
    for (const p of view.here) {
      const g = p.group || "Here";
      const existing = map.get(g);
      if (existing) {
        existing.people.push(p);
      } else {
        map.set(g, { group: g, order: p.group_order ?? 10, people: [p] });
      }
    }
    return [...map.values()].sort((a, b) => a.order - b.order || a.group.localeCompare(b.group));
  }, [view]);

  const visibleGroups = useMemo(() => {
    const q = hereQuery.trim().toLowerCase();
    return hereGroups
      .filter((g) => hereGroup === "all" || g.group === hereGroup)
      .map((g) => ({
        ...g,
        people: q
          ? g.people.filter(
              (p) =>
                p.name.toLowerCase().includes(q) ||
                p.short_role.toLowerCase().includes(q) ||
                p.doing.toLowerCase().includes(q),
            )
          : g.people,
      }))
      .filter((g) => g.people.length > 0);
  }, [hereGroups, hereGroup, hereQuery]);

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

  const handleGoToMatch = onGoToMatch
    ? () => {
        setWhereOpen(false);
        onGoToMatch();
      }
    : undefined;

  /** Goes somewhere, asking first if set in Options, before walking out of a talk, or if moving risks kick-off. */
  const goTo = (info: PlaceInfo) => {
    const p = info.place;
    const matchRisk = evaluateMoveRisk(view, info);
    moveGuard.guard({
      question: `Go to ${p === "town" || p === "home" ? PLACE_TITLE[p].toLowerCase() : `the ${PLACE_TITLE[p].toLowerCase()}`}?`,
      detail: `Getting there takes ${duration(info.minutes)}.`,
      move: true,
      inPerson: view.in_person,
      matchRisk,
      onGoToMatch: handleGoToMatch,
      run: () => run(() => agendaApi.go(p)),
    });
  };

  /** Guarded wrapper for timed matchday activities (training, scouting, unwinding, talks, summoning). */
  const guardActivity = (actionLabel: string, durationMinutes: number, confirmLabel: string, task: () => void | Promise<void>) => {
    const matchRisk = evaluateActivityRisk(view, actionLabel, durationMinutes, confirmLabel);
    if (matchRisk) {
      moveGuard.guard({
        question: matchRisk.title,
        move: false,
        inPerson: [],
        matchRisk,
        onGoToMatch: handleGoToMatch,
        run: task,
      });
      return;
    }
    void task();
  };

  /** Opens a meeting that is due as a conversation with everyone there. */
  const hold = (e: EntryView) => {
    const dur = KIND_DURATION_MINUTES[e.kind] ?? 60;
    const matchRisk = evaluateActivityRisk(view, `Holding ${e.title} (${dur} min)`, dur, "Hold anyway", { excludeEntryId: e.id });
    moveGuard.guard({
      question: `Go to the ${e.title.toLowerCase()}?`,
      move: false,
      inPerson: view.in_person,
      matchRisk,
      onGoToMatch: handleGoToMatch,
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
  };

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
  const canWatch = n.place === "training_ground" || n.place === "academy";
  const canScoutHere = !!view.scout_match_here;
  const canUnwindHome = n.place === "home" && !n.away;
  const canSummonHere = !n.away && !n.day_over && SUMMON_PLACES.includes(n.place);

  const corePlaces = view.places.filter((info) => !info.situational || info.place === n.place || info.people > 0 || !!info.active_event);
  const quietVenues = view.places.filter((info) => info.situational && info.place !== n.place && info.people === 0 && !info.active_event);

  const renderPlaceButton = (info: PlaceInfo, compact?: boolean) => {
    const p = info.place;
    const soon = COMING_SOON_PLACES.includes(p);
    const isHere = p === n.place;
    const subline = soon
      ? "Coming soon"
      : isHere
        ? "You are here"
        : info.people > 0
          ? `${duration(info.minutes)} · ${info.people} ${info.people === 1 ? "person" : "people"}`
          : info.status_hint
            ? `${duration(info.minutes)} · ${info.status_hint}`
            : `${duration(info.minutes)} · quiet`;
    return (
      <button
        key={`${p}-${info.here_town}`}
        className={`place ${isHere ? "here" : ""} ${soon ? "soon" : ""} ${compact ? "situational-quiet" : ""} ${info.active_event ? "has-event" : ""}`}
        onClick={() => goTo(info)}
        data-tip={soon ? "Coming soon." : `${info.blurb} Getting there takes ${duration(info.minutes)}.`}
        disabled={isHere || soon}
      >
        <span className="place-head-row">
          <strong>
            {info.title}
            {!info.here_town && <span className="small muted"> · {view.home_town}</span>}
          </strong>
          {info.active_event && <span className="tag event-tag">{info.active_event}</span>}
        </span>
        <span className="small muted">{subline}</span>
      </button>
    );
  };

  return (
    <>
      <header className={embedded ? "row spread section-head" : "page-head spread"}>
        {embedded ? <h2>Personal Diary</h2> : <h1>Diary &amp; Schedule</h1>}
        <div className="row tight">
          <button
            className="secondary"
            onClick={() => setWhereOpen(true)}
            data-tip="Move between club venues, watch training, visit another club, or talk to people here face to face"
          >
            📍 {PLACE_TITLE[n.place]} · {view.here.length} here
          </button>
          <button className="secondary" onClick={() => setBooking({ urgent: true })} data-tip="Call a meeting today or tomorrow, outside the normal rules">
            Urgent meeting
          </button>
          <button onClick={() => setBooking({})}>Schedule…</button>
        </div>
      </header>
      <Tabs<View>
        tabs={[
          ["planner", "Planner", undefined, "Full-season hourly diary mirroring the First Team Squad Schedule"],
          ["meetings", "Meetings", meetingsAhead.length || undefined, "Booked meetings and what came of past ones"],
          ["routines", "Routine", undefined, "Regular meetings, daily blocks, and where your day starts"],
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

      {whereOpen && (
        <Modal title={`${PLACE_TITLE[n.place]} · ${view.clock}`} onClose={() => setWhereOpen(false)} size="wide">
          <div className="agenda-today">
            <section className="card where-card">
              <h3>
                {niceDate(n.date)}, <span className="where-clock">{view.clock}</span> {n.day_over && <span className="muted small">day over</span>}
              </h3>
            <p>
              You are {n.place === "home" || n.place === "town" ? "" : "at the "}
              <strong>{PLACE_TITLE[n.place].toLowerCase()}</strong> in <strong>{view.town}</strong>.{" "}
              <span className="muted">{view.places.find((p) => p.place === n.place)?.blurb}</span>
            </p>
            {(() => {
              const eventPill = getEventPillState(view);
              if (eventPill) {
                return (
                  <div className={eventPill.severity === "normal" ? "small" : `where-match-alert is-${eventPill.severity}`} role="status">
                    <span>{eventPill.summary}</span>
                    {eventPill.actionDirectToMatch && handleGoToMatch && (
                      <button type="button" className="small" onClick={handleGoToMatch}>
                        {eventPill.actionLabel ?? "Go now"}
                      </button>
                    )}
                  </div>
                );
              }
              return (
                view.coming_up && (
                  <p className="small">
                    Next today: <strong>{view.coming_up[1]}</strong> at {view.coming_up[0]}. Continue takes you there.
                  </p>
                )
              );
            })()}
            {view.tonight && <p className="small muted">Tonight you stay in {view.tonight}.</p>}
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
                    onClick={() => {
                      const matchRisk = evaluateActivityRisk(view, "Travelling home now", view.trip_home!.minutes, "Leave anyway");
                      moveGuard.guard({
                        question: "Travel home now?",
                        move: true,
                        inPerson: view.in_person,
                        matchRisk,
                        onGoToMatch: handleGoToMatch,
                        run: () => run(() => agendaApi.tripHome("now")),
                      });
                    }}
                  >
                    Go now
                  </button>
                </span>
              </div>
            )}
            <div className="place-grid">{corePlaces.map((info) => renderPlaceButton(info, false))}</div>
            {quietVenues.length > 0 && (
              <div className="situational-strip">
                <span className="small muted situational-label">Event venues (quiet right now):</span>
                <div className="situational-row">{quietVenues.map((info) => renderPlaceButton(info, true))}</div>
              </div>
            )}
            <div className="where-links">
              <button className="link small" onClick={() => setVisiting(true)} data-tip="Travel to another club's ground, or scout a live match in the stands">
                Visit another club / scout a match…
              </button>
            </div>
            {canWatch && (
              <div className="watch">
                <button
                  onClick={() =>
                    guardActivity(
                      n.place === "academy" ? "Watching the youth teams (90 min)" : "Watching training (60 min)",
                      n.place === "academy" ? 90 : 60,
                      "Watch anyway",
                      () => run(() => agendaApi.attend()),
                    )
                  }
                  disabled={n.day_over}
                >
                  {n.place === "academy" ? "Watch the youth teams" : "Watch training"}
                </button>{" "}
                {view.visit_factor < 0.999 && <span className="small muted">Impact of a visit now: {Math.round(view.visit_factor * 100)}%</span>}
                {view.visit_warning && <p className="small warn-text">{view.visit_warning}</p>}
                <p className="small muted">Takes the rest of this part of the day. You can talk to anyone here face to face, which counts for more than a phone call.</p>
              </div>
            )}
            {canScoutHere && view.scout_match_here && (
              <div className="watch">
                <div className="scout-banner">
                  <strong>
                    Live match: {view.scout_match_here.home_name} vs {view.scout_match_here.away_name}
                  </strong>
                  <span className="small muted">
                    {view.scout_match_here.competition} · KO {view.scout_match_here.kickoff}
                  </span>
                  {view.scout_match_here.tags.length > 0 && (
                    <span className="scout-tags">
                      {view.scout_match_here.tags.map((t) => (
                        <span key={t} className={`tag ${t === "Today" ? "good" : "event-tag"}`}>
                          {t}
                        </span>
                      ))}
                    </span>
                  )}
                </div>
                <button
                  onClick={() => guardActivity("Watching this match from the stands (2 hours)", 120, "Watch anyway", () => run(() => agendaApi.attend()))}
                  disabled={n.day_over || view.scouted_today}
                >
                  {view.scouted_today ? "Already watched this match" : "Watch match from the stands"}
                </button>
                <p className="small muted">Takes 2 hours. Boosts scouting knowledge on players playing today and adds tactical notes if your next opponent is involved.</p>
              </div>
            )}
            {canUnwindHome && (
              <div className="watch">
                <button
                  className="secondary"
                  onClick={() =>
                    guardActivity("Unwinding and ending the day", Math.max(60, DAY_END_MINUTE - n.minute), "Unwind anyway", () =>
                      run(() => agendaApi.attend()),
                    )
                  }
                  disabled={n.day_over}
                >
                  Unwind &amp; end day
                </button>
                <p className="small muted">Step away from football for the evening and wrap up the day at home.</p>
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
            <div className="here-header spread">
              <h3>
                Here with you <span className="muted small">({view.here.length})</span>
              </h3>
              <div className="row tight">
                {view.here.length >= 10 && (
                  <input
                    className="here-search"
                    placeholder="Filter by name, role or activity…"
                    value={hereQuery}
                    onChange={(e) => setHereQuery(e.target.value)}
                  />
                )}
                {canSummonHere && (
                  <button
                    className="secondary small"
                    onClick={() => setInviting(true)}
                    data-tip={n.place === "town" ? "Invite someone to meet you for coffee or dinner in town" : `Ask a player, staff member, agent or reporter to come to the ${PLACE_TITLE[n.place].toLowerCase()}`}
                  >
                    {n.place === "town" ? "Meet someone in town…" : "Invite here…"}
                  </button>
                )}
              </div>
            </div>

            {hereGroups.length > 1 && (
              <div className="here-zones chips">
                <button className={`chip ${hereGroup === "all" ? "on" : ""}`} onClick={() => setHereGroup("all")}>
                  All ({view.here.length})
                </button>
                {hereGroups.map((g) => (
                  <button key={g.group} className={`chip ${hereGroup === g.group ? "on" : ""}`} onClick={() => setHereGroup(g.group)}>
                    {g.group} ({g.people.length})
                  </button>
                ))}
              </div>
            )}

            {view.here.length === 0 && (
              <p className="muted small">
                {n.place === "town"
                  ? "Nobody you know is spotted in town right now. Try around lunch or in the evening, or invite someone to meet you here."
                  : n.place === "boardroom"
                    ? "The boardroom is empty outside board meetings and home matchdays. Executives work from the club office."
                    : n.place === "press_room"
                      ? "The press room is empty outside press conferences, interviews and matchdays."
                      : "Nobody to talk to in person here. Go somewhere else, invite someone here, or use the phone."}
              </p>
            )}

            {view.here.length > 0 && visibleGroups.length === 0 && <p className="muted small">No one here matches &ldquo;{hereQuery}&rdquo;.</p>}

            <div className="here-groups">
              {visibleGroups.map((g) => (
                <div key={g.group} className="here-group">
                  {(hereGroup === "all" || hereGroups.length > 1) && (
                    <div className="here-group-head">
                      <span>{g.group}</span>
                      <span className="muted small">{g.people.length}</span>
                    </div>
                  )}
                  <ul className="plain here-list">
                    {g.people.map((p) => (
                      <HereRow
                        key={whoKey(p.who)}
                        person={p}
                        onPlayer={onPlayer}
                        onProfile={() => setNpcCard(p.who)}
                        onContact={(k) => setChat(k)}
                      />
                    ))}
                  </ul>
                </div>
              ))}
              </div>
            </section>
          </div>
        </Modal>
      )}

      {tab === "planner" && (
        <HybridPlanner
          view={view}
          onBook={(opts) => setBooking(opts)}
          onOpen={(e) => (e.date === n.date && e.topics.length > 0 ? hold(e) : setTab("meetings"))}
        />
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

      {tab === "routines" && (
        <RoutineSetup
          view={view}
          onSet={(r) => run(() => agendaApi.setRoutine(r))}
          onPreset={(p) => run(() => agendaApi.preset(p))}
          onStartPlace={(p) => run(() => agendaApi.setStartPlace(p))}
          dailyBlocks={dailyBlocks}
          onDailyBlocks={(blocks) => {
            setDailyBlocks(blocks);
            api
              .trainingChange({ kind: "daily_blocks", blocks })
              .then((tv) => {
                setDailyBlocks(tv.daily_blocks);
                onChange();
              })
              .catch((e) => setError(String(e)));
          }}
        />
      )}

      {visiting && (
        <VisitDialog
          onClose={() => setVisiting(false)}
          onGo={(club, meta) => {
            setVisiting(false);
            const matchRisk = meta ? evaluateVisitClubRisk(view, meta.name, meta.minutes, meta.town) : null;
            if (matchRisk) {
              moveGuard.guard({
                question: matchRisk.title,
                move: true,
                inPerson: view.in_person,
                matchRisk,
                onGoToMatch: handleGoToMatch,
                run: () => run(() => agendaApi.visit(club)),
              });
              return;
            }
            void run(() => agendaApi.visit(club));
          }}
          onBook={(club, date) => {
            setVisiting(false);
            setBooking({ kind: "trip", club, date });
          }}
        />
      )}
      {inviting && (
        <InviteHereDialog
          place={n.place}
          onClose={() => setInviting(false)}
          onInvite={(who) => {
            setInviting(false);
            guardActivity("Inviting someone over (10 min)", 10, "Invite anyway", () => run(() => agendaApi.summon(who, n.place)));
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

function InviteHereDialog({ place, onClose, onInvite }: { place: Place; onClose: () => void; onInvite: (who: Who) => void }) {
  const [list, setList] = useState<Candidate[]>([]);
  const [filter, setFilter] = useState("");
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    agendaApi
      .summonCandidates()
      .then((c) => {
        setList(c);
        setLoading(false);
      })
      .catch(() => {
        setList([]);
        setLoading(false);
      });
  }, []);

  const shown = useMemo(() => {
    const f = filter.trim().toLowerCase();
    return f ? list.filter((c) => c.name.toLowerCase().includes(f) || c.role.toLowerCase().includes(f)) : list;
  }, [list, filter]);

  return (
    <Modal
      title={place === "town" ? "Meet someone in town" : `Invite to the ${PLACE_TITLE[place].toLowerCase()}`}
      onClose={onClose}
      footer={
        <button className="secondary" onClick={onClose}>
          Close
        </button>
      }
    >
      <p className="small muted">
        {place === "town"
          ? "Invite a player, staff member, agent or reporter to join you for coffee or dinner in town (takes 10 min; they stay for ~2.5 hours)."
          : `Call a club staff member, player, agent or reporter over to the ${PLACE_TITLE[place].toLowerCase()} for a face-to-face chat (takes 10 min).`}
      </p>
      <input placeholder="Search by name or role…" value={filter} onChange={(e) => setFilter(e.target.value)} />
      <div className="travel-list">
        {loading && <p className="small muted">Loading…</p>}
        {!loading &&
          shown.map((c) => (
            <button key={whoKey(c.who)} className="travel-row" onClick={() => onInvite(c.who)}>
              <span>
                <strong>{c.name}</strong> <span className="small muted">{c.role}</span>
              </span>
              <span className="small">Invite</span>
            </button>
          ))}
        {!loading && shown.length === 0 && <p className="small muted">Nobody available to invite right now.</p>}
      </div>
    </Modal>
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
  person,
  onPlayer,
  onProfile,
  onContact,
}: {
  person: PersonHere;
  onPlayer: (id: number) => void;
  onProfile: () => void;
  onContact: (kind: TalkKind) => void;
}) {
  const { name, role, short_role, doing, injured, walk_in, spoken, who } = person;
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
    <li className={`here-row ${walk_in ? "walk-in" : ""} ${spoken ? "spoken" : ""}`}>
      <span className="here-who">
        <span className="here-name">
          <HoverCard card={() => <EntityCardView kind={who.kind === "user" ? "player" : who.kind} id={who.kind === "user" ? 0 : who.id} fallback={{ title: name, detail: role }} />}>{label}</HoverCard>
          <button
            className="secondary small"
            disabled={!talk}
            onClick={() => talk && onContact(talk)}
            data-tip={talk ? `Talk to ${name.split(" ")[0]} face to face: 30 minutes, half when it starts and half when you end it` : "Not reachable in person"}
          >
            Talk
          </button>
          {walk_in && <span className="tag event-tag">Waiting</span>}
          {injured && <span className="tag warn">Injured</span>}
          {spoken && <span className="tag muted-tag">Spoken</span>}
        </span>
        <div className="small muted here-sub">
          <span>{short_role || role}</span>
          {doing && <span className="here-doing"> · {doing}</span>}
        </div>
      </span>
    </li>
  );
}
