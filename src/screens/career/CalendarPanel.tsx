import { useEffect, useState } from "react";
import { api, niceDate } from "../../api";
import type { CalendarEvent, CalendarView, EventKind } from "../../officeTypes";

const MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const DAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

const KINDS: [EventKind, string][] = [
  ["match", "Matches"],
  ["press", "Press"],
  ["board", "Board"],
  ["window", "Transfer window"],
  ["season", "Season dates"],
  ["cup", "Cups"],
  ["award", "Awards"],
  ["contract", "Contracts"],
  ["transfer", "Deals"],
  ["payment", "Payments"],
  ["scouting", "Scouting"],
  ["sponsor", "Sponsors"],
  ["birthday", "Birthdays"],
  ["reminder", "Your reminders"],
  ["meeting", "Your meetings"],
  ["plan", "Your plans"],
];

function parts(iso: string): [number, number, number] {
  const [y, m, d] = iso.split("-").map(Number);
  return [y, m, d];
}

export default function CalendarPanel({ refresh, onContinue, busy }: { refresh: number; onContinue: () => void; busy: boolean }) {
  const [view, setView] = useState<CalendarView | null>(null);
  const [ym, setYm] = useState<[number, number] | null>(null);
  const [mine, setMine] = useState(false);
  const [hidden, setHidden] = useState<EventKind[]>(["birthday"]);
  const [day, setDay] = useState<string | null>(null);
  const [text, setText] = useState("");
  const [stop, setStop] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (ym) {
      api.calendar(ym[0], ym[1]).then(setView);
      return;
    }
    // Open on the current month.
    api.careerHeader().then((h) => {
      const [y, m] = parts(h.date);
      setYm([y, m]);
    });
  }, [refresh, ym]);

  if (!view || !ym) return <p className="muted">Loading…</p>;
  const [y, m] = ym;
  const move = (step: number) => {
    const idx = y * 12 + (m - 1) + step;
    setYm([Math.floor(idx / 12), (idx % 12) + 1]);
    setDay(null);
  };
  const show = (e: CalendarEvent) => (!mine || e.mine) && !hidden.includes(e.kind);
  const selected = view.days.find((d) => d.date === (day ?? view.today)) ?? null;
  const future = selected ? selected.date >= view.today : false;

  async function addReminder(alsoGo: boolean) {
    if (!selected) return;
    setError(null);
    try {
      const v = await api.addReminder(selected.date, alsoGo ? text || "You asked to stop on this day" : text, alsoGo || stop);
      setView(v);
      setText("");
      if (alsoGo) onContinue();
    } catch (e) {
      setError(String(e));
    }
  }

  async function remove(id: number) {
    setView(await api.removeReminder(id, y, m));
  }

  return (
    <>
      <header className="page-head spread">
        <h1>Calendar</h1>
        <div className="row tight">
          <button className="secondary" onClick={() => move(-1)} aria-label="Previous month">
            ‹
          </button>
          <strong className="month-title">
            {MONTHS[m - 1]} {y}
          </strong>
          <button className="secondary" onClick={() => move(1)} aria-label="Next month">
            ›
          </button>
          <button
            className="secondary"
            onClick={() => {
              const [ty, tm] = parts(view.today);
              setYm([ty, tm]);
              setDay(null);
            }}
          >
            Today
          </button>
          <label className="check" data-tip="Only what needs you: matches, press, board meetings, deals, deadlines and your reminders">
            <input type="checkbox" checked={mine} onChange={(e) => setMine(e.target.checked)} /> My schedule only
          </label>
        </div>
      </header>

      <div className="chips">
        {KINDS.map(([k, label]) => (
          <button
            key={k}
            className={`chip ev-toggle ${hidden.includes(k) ? "" : "active"}`}
            onClick={() => setHidden((h) => (h.includes(k) ? h.filter((x) => x !== k) : [...h, k]))}
            data-tip={hidden.includes(k) ? "Show these" : "Hide these"}
          >
            <span>
              <i className={`dot ev-${k}`} /> {label}
            </span>
          </button>
        ))}
      </div>

      <div className="calendar-layout">
        <div className="calendar">
          {DAYS.map((d) => (
            <div key={d} className="cal-head">
              {d}
            </div>
          ))}
          {view.days.map((d) => {
            const [, dm, dd] = parts(d.date);
            const events = d.events.filter(show);
            const match = d.events.find((e) => e.kind === "match");
            return (
              <button
                key={d.date}
                className={`cal-day ${dm !== m ? "other" : ""} ${d.date === view.today ? "today" : ""} ${selected?.date === d.date ? "selected" : ""} ${match && show(match) ? "has-match" : ""} ${d.date < view.today ? "past" : ""}`}
                onClick={() => setDay(d.date)}
              >
                <span className="cal-num">{dd}</span>
                {events.slice(0, 4).map((e, i) => (
                  <span key={i} className={`cal-ev ev-${e.kind}`} data-tip={e.detail ? `${e.title}: ${e.detail}` : e.title}>
                    {e.title}
                  </span>
                ))}
                {events.length > 4 && <span className="small muted">+{events.length - 4} more</span>}
              </button>
            );
          })}
        </div>

        <div className="calendar-side">
          {selected && (
            <section className="card">
              <h3>{niceDate(selected.date)}</h3>
              {selected.events.filter(show).length === 0 && <p className="muted small">Nothing on.</p>}
              <ul className="plain agenda">
                {selected.events.filter(show).map((e, i) => (
                  <li key={i}>
                    <i className={`dot ev-${e.kind}`} /> <strong>{e.title}</strong>
                    {e.detail && <div className="small muted">{e.detail}</div>}
                    {e.fixture?.venue && <div className="small muted">{e.fixture.venue}</div>}
                    {e.reminder_id !== null && (
                      <button className="link small" onClick={() => remove(e.reminder_id!)}>
                        Remove
                      </button>
                    )}
                  </li>
                ))}
              </ul>
              {future && (
                <div className="reminder-form">
                  <input placeholder="Remind me to…" value={text} maxLength={200} onChange={(e) => setText(e.target.value)} />
                  <label className="check small">
                    <input type="checkbox" checked={stop} onChange={(e) => setStop(e.target.checked)} /> Stop the game on this day
                  </label>
                  <div className="row tight">
                    <button className="secondary small" disabled={!text.trim()} onClick={() => addReminder(false)}>
                      Add reminder
                    </button>
                    {selected.date > view.today && (
                      <button
                        className="small"
                        disabled={busy}
                        onClick={() => addReminder(true)}
                        data-tip="Plays on until this day. You still stop for your matches and for anything that needs a decision."
                      >
                        Continue to this day
                      </button>
                    )}
                  </div>
                  {error && <p className="error small">{error}</p>}
                </div>
              )}
            </section>
          )}
          <section className="card">
            <h3>Next four weeks</h3>
            <ul className="plain agenda">
              {view.agenda.filter(show).slice(0, 25).map((e, i) => (
                <li key={i}>
                  <span className="small muted">{niceDate(e.date, false)}</span> <i className={`dot ev-${e.kind}`} /> {e.title}
                </li>
              ))}
              {view.agenda.filter(show).length === 0 && <li className="muted small">A quiet month.</li>}
            </ul>
          </section>
          {view.reminders.length > 0 && (
            <section className="card">
              <h3>Your reminders</h3>
              <ul className="plain agenda">
                {view.reminders.map((r) => (
                  <li key={r.id}>
                    <span className="small muted">{niceDate(r.date, false)}</span> {r.text} {r.stop && <span className="tag">stops</span>}{" "}
                    <button className="link small" onClick={() => remove(r.id)}>
                      Remove
                    </button>
                  </li>
                ))}
              </ul>
            </section>
          )}
        </div>
      </div>
    </>
  );
}
