import { useEffect, useMemo, useState } from "react";
import { niceDate } from "../api";
import { facilitiesApi } from "../facilities/api";
import { academyTeams, type AcademyTeam, type VisitHour } from "../facilities/types";
import Modal from "../ui/Modal";
import { agendaApi } from "./api";
import { DestinationList, useDestinations } from "./VisitDialog";
import type { AgendaView, Candidate, Kind, Slot, TimeOption, Who } from "./types";
import { MODE_WORD, PLACE_TITLE, SLOT_START, SLOT_TITLE, clockOf, duration, whoKey } from "./types";

/** The best hour of each day to watch a team: with the ball if there is one, else the first one. */
export function bestHours(hours: VisitHour[]): VisitHour[] {
  const days = [...new Set(hours.map((h) => h.date))];
  return days.map((d) => {
    const day = hours.filter((h) => h.date === d);
    return day.find((h) => h.scene === "match") ?? day.find((h) => h.scene === "ball") ?? day[0];
  });
}

/** Not open yet. */
const COMING_SOON: Kind[] = [];

/** Book an activity or a meeting: when, where, who, and whether it is urgent. */
export default function BookDialog({
  view,
  initial,
  onClose,
  onBooked,
}: {
  view: AgendaView;
  /** `team`: a visit to the training of this academy team. */
  initial: { kind?: Kind; date?: string; slot?: Slot; minute?: number; urgent?: boolean; club?: number; team?: AcademyTeam };
  onClose: () => void;
  /** `start`: a meeting called now, to open straight away. */
  onBooked: (v: AgendaView, message: string, start?: number) => void;
}) {
  const [kind, setKind] = useState<Kind>(initial.kind && !COMING_SOON.includes(initial.kind) ? initial.kind : "team_meeting");
  const [urgent, setUrgent] = useState(!!initial.urgent);
  const [date, setDate] = useState(initial.date ?? "");
  const [minute, setMinute] = useState<number>(initial.minute ?? SLOT_START[initial.slot ?? "morning"]);
  const [times, setTimes] = useState<TimeOption[]>([]);
  /** A meeting called right now, with the people here. */
  const [now, setNow] = useState(false);
  const [suggested, setSuggested] = useState<[string, Slot][]>([]);
  const [problem, setProblem] = useState<string | null>(null);
  const [people, setPeople] = useState<Candidate[]>([]);
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [filter, setFilter] = useState("");
  const [auto, setAuto] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [club, setClub] = useState<number | null>(initial.club ?? null);
  const { team } = initial;
  /** When the team is on the pitch. */
  const [hours, setHours] = useState<VisitHour[]>();
  const destinations = useDestinations();
  const trip = kind === "trip";
  const dest = destinations.find((d) => d.club_id === club);
  const info = view.kinds.find((k) => k.kind === kind)!;

  // Suggested slots, and the invite list, for this kind.
  useEffect(() => {
    if (team) {
      facilitiesApi
        .visitHours(team)
        .then((all) => {
          setHours(all);
          const first = bestHours(all)[0];
          if (!first) return;
          setDate(first.date);
          setMinute(first.minute);
        })
        .catch((e) => setError(String(e)));
      return;
    }
    agendaApi.suggest(kind, urgent).then((s) => {
      setSuggested(s);
      if (!initial.date && s.length > 0) {
        setDate(s[0][0]);
        setMinute(SLOT_START[s[0][1]]);
      }
    });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [kind, urgent]);

  useEffect(() => {
    if (!info.meeting) {
      setPeople([]);
      return;
    }
    (now ? agendaApi.candidatesHere(kind) : agendaApi.candidates(kind)).then((c) => {
      setPeople(c);
      setPicked(new Set(c.filter((x) => x.default).map((x) => whoKey(x.who))));
    });
  }, [kind, info.meeting, now]);

  // The start times on the chosen day, each free or with the reason it is not.
  useEffect(() => {
    if (!date || now) return;
    agendaApi.times(kind, date, urgent).then(setTimes).catch(() => setTimes([]));
  }, [kind, date, urgent, now]);

  useEffect(() => {
    if (now) {
      setProblem(null);
      return;
    }
    const t = times.find((x) => x.minute === minute);
    setProblem(t ? t.why : times.length > 0 ? "Pick a time." : null);
  }, [times, minute, now]);

  const shown = useMemo(() => {
    const f = filter.trim().toLowerCase();
    return f ? people.filter((p) => p.name.toLowerCase().includes(f) || p.role.toLowerCase().includes(f)) : people;
  }, [people, filter]);

  const toggle = (w: Who) =>
    setPicked((s) => {
      const n = new Set(s);
      const k = whoKey(w);
      if (n.has(k)) n.delete(k);
      else n.add(k);
      return n;
    });

  async function book() {
    setError(null);
    try {
      const invitees = info.meeting ? people.filter((p) => picked.has(whoKey(p.who))).map((p) => p.who) : null;
      const slot: Slot = minute < 750 ? "morning" : minute < 1050 ? "afternoon" : "evening";
      const r = await agendaApi.book({ kind, date: now ? view.now.date : date, slot, invitees, urgent: urgent || now, auto, club: trip ? club : null, minute: now ? null : minute, now }, team);
      onBooked(r.view, r.message, now ? r.id : undefined);
    } catch (e) {
      setError(String(e));
    }
  }

  const lastDay = hours?.[hours.length - 1]?.date ?? "";
  const session = hours?.find((h) => h.date === date && h.minute <= minute && minute < h.minute + 60);
  const groups: [string, (c: Candidate) => boolean][] = [
    ["Players", (c) => c.who.kind === "player"],
    ["Staff", (c) => c.who.kind === "staff"],
    ["Board", (c) => c.who.kind === "owner"],
    ["Press", (c) => c.who.kind === "journalist"],
  ];

  return (
    <Modal
      title={team ? `Watch ${academyTeams[team]} training` : urgent ? "Call an urgent meeting" : info.meeting ? "Schedule a meeting" : "Plan an activity"}
      onClose={onClose}
      size={team ? undefined : "wide"}
      footer={
        <>
          <button className="secondary" onClick={onClose}>
            Cancel
          </button>
          <button onClick={book} disabled={(!now && (!date || !!problem)) || (trip && club === null) || (info.meeting && kind !== "board_meeting" && picked.size === 0)}>
            {now ? "Start it now" : urgent ? "Call it" : "Book"}
          </button>
        </>
      }
    >
      <div className="book-grid">
        <div>
          {!team && (
            <label className="field">
              <span>What</span>
              <select value={kind} onChange={(e) => setKind(e.target.value as Kind)}>
                <optgroup label="Meetings">
                  {view.kinds
                    .filter((k) => k.meeting)
                    .map((k) => (
                      <option key={k.kind} value={k.kind} disabled={COMING_SOON.includes(k.kind)}>
                        {k.title}
                        {COMING_SOON.includes(k.kind) ? " (coming soon)" : ""}
                      </option>
                    ))}
                </optgroup>
                <optgroup label="Activities">
                  {view.kinds
                    .filter((k) => !k.meeting)
                    .map((k) => (
                      <option key={k.kind} value={k.kind}>
                        {k.title}
                      </option>
                    ))}
                </optgroup>
              </select>
            </label>
          )}
          <p className="small muted">
            {team && "The visit takes 90 minutes and lifts the mood of the young players. "}
            {trip
              ? dest
                ? `At ${dest.name}, ${dest.town}: ${duration(dest.minutes)} ${MODE_WORD[dest.mode]}. If it is far, you travel the night before.`
                : "Pick the club to visit."
              : info.place === "town"
                ? "In town."
                : info.place === "home"
                  ? "At home."
                  : `At the ${PLACE_TITLE[info.place].toLowerCase()}.`}
            {info.meeting && info.notice > 0 && ` Normally needs ${info.notice} day${info.notice === 1 ? "" : "s"}' notice.`}
          </p>

          {info.meeting && (
            <label className="check" data-tip="A meeting here and now with the people who are here. To bring in people from elsewhere, pick a later time instead.">
              <input type="checkbox" checked={now} onChange={(e) => setNow(e.target.checked)} /> Now, with the people here
            </label>
          )}
          {info.meeting && !now && (
            <div className={`urgent-box ${urgent ? "on" : ""}`}>
              <label className="check">
                <input type="checkbox" checked={urgent} onChange={(e) => setUrgent(e.target.checked)} /> Urgent
              </label>
              <p className="small">
                Skips notice, weekdays and the two-a-day limit, and can move an activity out of the way.{" "}
                {view.crisis ? (
                  <span className="ok-text">It is genuinely urgent: {view.crisis}.</span>
                ) : (
                  <span className="warn-text">Nothing pressing right now, so the people you call may resent it.</span>
                )}
              </p>
            </div>
          )}

          {!now && (
          <div className="field">
            <span>When</span>
            <div className="chips">
              {suggested.map(([d, s]) => (
                <button key={`${d}-${s}`} className={`chip ${d === date && SLOT_START[s] === minute ? "active" : ""}`} onClick={() => (setDate(d), setMinute(SLOT_START[s]))}>
                  {niceDate(d, false)}, {SLOT_TITLE[s].toLowerCase()} ({clockOf(SLOT_START[s])})
                </button>
              ))}
              {hours &&
                bestHours(hours)
                  .slice(0, 5)
                  .map((h) => (
                    <button key={h.date} className={`chip ${h.date === date && h.minute === minute ? "active" : ""}`} onClick={() => (setDate(h.date), setMinute(h.minute))}>
                      {niceDate(h.date, false)}, {clockOf(h.minute)} · {h.name}
                    </button>
                  ))}
              {team
                ? hours?.length === 0 && <span className="small muted">The {academyTeams[team]}s are not on the pitch in the next two weeks at a time when you are free.</span>
                : suggested.length === 0 && <span className="small muted">No free slot in the next two months.</span>}
            </div>
            <div className="row tight">
              <input type="date" value={date} min={view.now.date} onChange={(e) => setDate(e.target.value)} />
              <select value={minute} onChange={(e) => setMinute(Number(e.target.value))} aria-label="Start time">
                {times.map((t) => (
                  <option key={t.minute} value={t.minute} disabled={!!t.why} title={t.why ?? undefined}>
                    {t.clock}
                    {t.why ? " (not free)" : ""}
                  </option>
                ))}
              </select>
            </div>
            {date && <p className={`small ${problem ? "error" : "ok-text"}`}>{problem ?? `${niceDate(date)} at ${clockOf(minute)} is free.`}</p>}
            {team && !problem && !session && date <= lastDay && <p className="small warn-text">The {academyTeams[team]}s are not on the pitch then.</p>}
          </div>
          )}
          {now && (
            <p className="small muted">
              Starts now {view.now.place === "town" ? "in town" : view.now.place === "home" ? "at home" : `at the ${PLACE_TITLE[view.now.place].toLowerCase()}`}, with whoever is here. It takes an hour.
            </p>
          )}

          {info.meeting && (
            <label className="check" data-tip="If you do not hold it yourself, your assistant or a delegate runs it, with less effect. Otherwise the game stops that morning.">
              <input type="checkbox" checked={auto} onChange={(e) => setAuto(e.target.checked)} /> Let someone hold it for me if I don't
            </label>
          )}
          {error && <p className="error small">{error}</p>}
        </div>

        {trip && (
          <div className="invite">
            <strong>Which club</strong>
            <DestinationList list={destinations} picked={club} onPick={(d) => setClub(d.club_id)} />
          </div>
        )}
        {info.meeting && (
          <div className="invite">
            <div className="spread">
              <strong>
                Invite ({picked.size} of {people.length})
              </strong>
              <span className="row tight">
                <button className="link small" onClick={() => setPicked(new Set(people.map((p) => whoKey(p.who))))}>
                  All
                </button>
                <button className="link small" onClick={() => setPicked(new Set())}>
                  None
                </button>
              </span>
            </div>
            <input placeholder="Filter by name or role" value={filter} onChange={(e) => setFilter(e.target.value)} />
            <div className="invite-list">
              {groups.map(([label, test]) => {
                const list = shown.filter(test);
                if (list.length === 0) return null;
                return (
                  <div key={label}>
                    <div className="small muted invite-group">
                      {label}{" "}
                      <button
                        className="link small"
                        onClick={() =>
                          setPicked((s) => {
                            const n = new Set(s);
                            const all = list.every((c) => n.has(whoKey(c.who)));
                            list.forEach((c) => (all ? n.delete(whoKey(c.who)) : n.add(whoKey(c.who))));
                            return n;
                          })
                        }
                      >
                        toggle
                      </button>
                    </div>
                    {list.map((c) => (
                      <label key={whoKey(c.who)} className="check invitee">
                        <input type="checkbox" checked={picked.has(whoKey(c.who))} onChange={() => toggle(c.who)} />
                        <span>
                          {c.name} <span className="small muted">{c.role}</span>
                        </span>
                      </label>
                    ))}
                  </div>
                );
              })}
              {people.length === 0 && <p className="small muted">Nobody to invite.</p>}
            </div>
          </div>
        )}
      </div>
    </Modal>
  );
}
