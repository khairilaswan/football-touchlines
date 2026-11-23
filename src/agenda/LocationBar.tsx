import { useEffect, useRef, useState } from "react";
import { agendaApi } from "./api";
import type { AgendaView, Ongoing, Place } from "./types";
import { COMING_SOON_PLACES, PLACE_TITLE, duration } from "./types";
import { useMoveGuard } from "./MoveGuard";
import "./agenda.css";

/** The player's whereabouts in the top bar, with a quick "go to" menu. */
export default function LocationBar({
  refresh,
  onChange,
  onOpen,
  onOngoing,
}: {
  refresh: number;
  onChange: () => void;
  onOpen: () => void;
  /** The meeting under way was clicked. */
  onOngoing?: (o: Ongoing) => void;
}) {
  const [view, setView] = useState<AgendaView | null>(null);
  const [open, setOpen] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const box = useRef<HTMLDivElement>(null);
  const moveGuard = useMoveGuard();

  useEffect(() => {
    agendaApi.view().then(setView).catch(() => setView(null));
  }, [refresh]);

  useEffect(() => {
    if (!open) return;
    const close = (e: MouseEvent) => box.current && !box.current.contains(e.target as Node) && setOpen(false);
    window.addEventListener("mousedown", close);
    return () => window.removeEventListener("mousedown", close);
  }, [open]);

  if (!view || !view.active) return null;
  const n = view.now;
  const away = view.town !== view.home_town;

  async function move(place: Place) {
    setError(null);
    try {
      const r = await agendaApi.go(place);
      setView(r.view);
      setOpen(false);
      onChange();
    } catch (e) {
      setError(String(e));
    }
  }

  /** Asks first if set in Options, and before walking out of a talk in person. */
  const go = (place: Place, minutes: number) => {
    if (!view) return;
    setOpen(false);
    moveGuard.guard({ question: `Go to the ${PLACE_TITLE[place].toLowerCase()}?`, detail: `Getting there takes ${duration(minutes)}.`, move: true, inPerson: view.in_person, run: () => move(place) });
  };

  return (
    <div className="where" ref={box}>
      {moveGuard.dialog}
      <button
        className="where-button"
        onClick={() => setOpen((o) => !o)}
        data-tip="Where you are and the time. Who you can talk to face to face depends on it, and getting anywhere takes time."
        aria-label={`You are at the ${PLACE_TITLE[n.place]} in ${view.town}, ${view.clock}`}
      >
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden>
          <path d="M12 21s7-6.2 7-12a7 7 0 0 0-14 0c0 5.8 7 12 7 12z" />
          <circle cx="12" cy="9" r="2.5" />
        </svg>
        <strong>{PLACE_TITLE[n.place]}</strong>
        <span className={`small ${away ? "away-town" : "muted"}`}>· {view.town}</span>
        <span className="where-clock">{view.clock}</span>
        {n.day_over && <span className="muted small">day over</span>}
      </button>
      {view.ongoing ? (
        <button
          className="event-pill ongoing"
          onClick={() => onOngoing?.(view.ongoing!)}
          data-tip="A meeting is under way. Continue waits until you go back in, hand it over or leave it."
        >
          <i className="event-dot" aria-hidden />
          Now: <strong>{view.ongoing.title}</strong>
          <span className="muted small">
            {" "}
            · {PLACE_TITLE[view.ongoing.place].toLowerCase()}, until {view.ongoing.ends}
          </span>
        </button>
      ) : (
        view.coming_up && (
          <span className="event-pill" data-tip="The next thing in today's diary. Continue stops before it to remind you.">
            Next: <strong>{view.coming_up[1]}</strong> <span className="muted small">at {view.coming_up[0]}</span>
          </span>
        )
      )}
      {open && (
        <div className="where-menu" role="menu">
          <div className="small muted where-head">Go to{away ? ` (you are in ${view.town})` : ""}</div>
          {view.places.map((p) => {
            const soon = COMING_SOON_PLACES.includes(p.place);
            return (
              <button
                key={`${p.place}-${p.here_town}`}
                role="menuitem"
                className={`where-item ${p.place === n.place ? "here" : ""} ${soon ? "soon" : ""}`}
                disabled={soon}
                onClick={() => go(p.place, p.minutes)}
                data-tip={soon ? "Coming soon." : p.blurb}
              >
                <span>
                  {p.title}
                  {!p.here_town && <span className="small muted"> · {view.home_town}</span>}
                </span>
                <span className="small muted">{soon ? "coming soon" : p.place === n.place ? "you are here" : `${duration(p.minutes)}${p.people > 0 ? ` · ${p.people} people` : ""}`}</span>
              </button>
            );
          })}
          {view.coming_up && (
            <div className="small where-next">
              Next today: <strong>{view.coming_up[1]}</strong> at {view.coming_up[0]}
            </div>
          )}
          {view.tonight && <div className="small muted where-next">Tonight: {view.tonight}</div>}
          {view.trip_home && (
            <div className="small where-next">
              Heading home at <strong>{view.trip_home.leave}</strong> ({duration(view.trip_home.minutes)}). Change it under Schedule.
            </div>
          )}
          {view.in_person.length > 0 && <div className="small warn-text where-next">Talking with {view.in_person.map(([, n]) => n).join(", ")}: leaving ends it.</div>}
          {error && <div className="error small">{error}</div>}
          <button
            className="link small"
            onClick={() => {
              setOpen(false);
              onOpen();
            }}
          >
            Open schedule and meetings
          </button>
        </div>
      )}
    </div>
  );
}
