import { useEffect, useState } from "react";
import { api } from "../api";
import Tabs from "../ui/Tabs";
import ChatDialog from "../screens/career/ChatDialog";
import { agendaApi } from "./api";
import { AgendaEntryRow } from "./AgendaEntryRow";
import BookDialog from "./BookDialog";
import type { DailyBlocks } from "../types";
import type { AgendaView, EntryView, Kind, Report, Slot } from "./types";
import { useMoveGuard } from "./MoveGuard";
import { KIND_DURATION_MINUTES, evaluateActivityRisk } from "./matchdayGuard";
import RoutineSetup from "./RoutineSetup";
import { ReportDialog } from "./MeetingReport";
import HybridPlanner from "./HybridPlanner";
import "./agenda.css";

type View = "planner" | "meetings" | "routines";

/** Two-week planner, booked meetings and daily routines. (Live whereabouts live on Portal -> Location.) */
export default function SchedulePanel({
  refresh,
  onChange,
  onGoToMatch,
  embedded,
}: {
  refresh: number;
  onChange: () => void;
  onPlayer?: (id: number) => void;
  onGoToMatch?: () => void;
  embedded?: boolean;
}) {
  const [view, setView] = useState<AgendaView | null>(null);
  const [tab, setTab] = useState<View>("planner");
  const [note, setNote] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [booking, setBooking] = useState<{ kind?: Kind; date?: string; slot?: Slot; minute?: number; urgent?: boolean; club?: number } | null>(null);
  /** A meeting under way, as a conversation. */
  const [meeting, setMeeting] = useState<number | null>(null);
  const [meetingPress, setMeetingPress] = useState(false);
  const moveGuard = useMoveGuard();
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

  /** Opens a meeting that is due as a conversation with everyone there. */
  const hold = (e: EntryView) => {
    const dur = KIND_DURATION_MINUTES[e.kind] ?? 60;
    const matchRisk = evaluateActivityRisk(view, `Holding ${e.title} (${dur} min)`, dur, "Hold anyway", { excludeEntryId: e.id });
    moveGuard.guard({
      question: `Go to the ${e.title.toLowerCase()}?`,
      move: false,
      inPerson: view.in_person,
      matchRisk,
      onGoToMatch,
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

  const readReport = (e: EntryView) =>
    e.report && setReport({ title: `${e.status === "missed" ? "Missed" : "Report"}: ${e.title.toLowerCase()}`, report: e.report });

  const n = view.now;
  const planned = view.upcoming.filter((e) => e.status === "planned");
  const meetingsAhead = planned.filter((e) => view.kinds.find((k) => k.kind === e.kind)?.meeting);

  return (
    <>
      <header className={embedded ? "row spread section-head" : "page-head spread"}>
        {embedded ? <h2>Personal Diary</h2> : <h1>Diary &amp; Schedule</h1>}
        <div className="row tight">
          <button
            type="button"
            className="secondary"
            onClick={() => setBooking({ urgent: true })}
            data-tip="Call a meeting today or tomorrow, outside the normal rules"
          >
            Urgent meeting
          </button>
          <button type="button" onClick={() => setBooking({})}>
            Schedule…
          </button>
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
          <button type="button" className="link small" onClick={() => setNote(null)}>
            Dismiss
          </button>
        </div>
      )}
      {error && <p className="error small">{error}</p>}

      {tab === "planner" && (
        <HybridPlanner
          view={view}
          onBook={(opts) => setBooking(opts)}
          onOpen={(e) => (e.date === n.date && e.topics.length > 0 ? hold(e) : setTab("meetings"))}
          onFastForward={async (target, delegateIntervening) => {
            setError(null);
            try {
              const res = await agendaApi.fastForwardTo(target.date, target.minute, delegateIntervening);
              const nextView = await agendaApi.view();
              setView(nextView);
              if (res.step.kind === "event") {
                setNote(res.step.text);
              } else if (res.step.kind === "upcoming") {
                setNote(`Paused for ${res.step.title} at ${res.step.starts}.`);
              } else if (res.step.kind === "match") {
                setNote("Stopped for matchday.");
                onGoToMatch?.();
              } else if (res.step.kind === "in_progress") {
                setNote(`${res.step.title} is already underway.`);
              } else if (res.step.kind === "day") {
                setNote("Paused for a club event.");
              }
              onChange();
            } catch (e) {
              setError(String(e));
            }
          }}
        />
      )}

      {tab === "meetings" && (
        <div className="agenda-two">
          <section className="card">
            <h3>Coming up</h3>
            {planned.length === 0 && <p className="muted small">Nothing booked.</p>}
            <ul className="plain entries">
              {planned.map((e) => (
                <AgendaEntryRow
                  key={e.id}
                  e={e}
                  withDate
                  onCancel={() => run(() => agendaApi.cancel(e.id))}
                  onAuto={(a) => run(() => agendaApi.setAuto(e.id, a))}
                />
              ))}
            </ul>
          </section>
          <section className="card">
            <h3>Recently</h3>
            {view.recent.length === 0 && <p className="muted small">Nothing yet.</p>}
            <ul className="plain entries">
              {view.recent.map((e) => (
                <AgendaEntryRow key={e.id} e={e} withDate onReport={() => readReport(e)} />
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
      {report && <ReportDialog title={report.title} report={report.report} onClose={() => setReport(null)} />}
    </>
  );
}
