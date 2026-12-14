import { useEffect, useRef, useState } from "react";
import { agendaApi } from "./api";
import type { AgendaView, Ongoing, Place, PlaceInfo } from "./types";
import { COMING_SOON_PLACES, PLACE_TITLE, duration } from "./types";
import { useMoveGuard } from "./MoveGuard";
import { evaluateMoveRisk, evaluateWaitRisk, getMatchPillState, getWaitUntilButton } from "./matchdayGuard";
import "./agenda.css";

const PLACE_GUIDE: Record<Place, { icon: string; who: string; why: string }> = {
  office: {
    icon: "🏢",
    who: "Executives, Scouts & Analysts",
    why: "Front office, recruitment & club operations",
  },
  training_ground: {
    icon: "⚽",
    who: "Squad, Coaches, Medical & Manager's Office",
    why: "Pitches, gym, rehab & tactical talks",
  },
  academy: {
    icon: "🌱",
    who: "Youth Squad & Academy Staff",
    why: "Check youth prospects & academy sessions",
  },
  town: {
    icon: "☕",
    who: "Cafés, Restaurants & Pubs",
    why: "Informal chats, discreet agent talks & evening run-ins",
  },
  boardroom: {
    icon: "🪑",
    who: "Board Meetings & Matchday Hospitality",
    why: "Only occupied when a board meeting or home match is on",
  },
  press_room: {
    icon: "🎙️",
    who: "Press Conferences & Media Spots",
    why: "Only occupied for pressers, interviews & matchdays",
  },
  stadium: {
    icon: "🏟️",
    who: "Matchday Venue & Away Scouting",
    why: "Home matchdays or live scouting trips",
  },
  home: {
    icon: "🏠",
    who: "Private",
    why: "Rest, unwind & make private calls",
  },
  hotel: {
    icon: "🏨",
    who: "Travelling Squad",
    why: "Away match team base",
  },
};

/**
 * The player's whereabouts in the top bar, opening a clear "Club Campus / Quick Visit"
 * popover showing WHO is at each location and WHY you would visit.
 */
export default function LocationBar({
  refresh,
  onChange,
  onOpen,
  onOngoing,
  onGoToMatch,
  onNotify,
}: {
  refresh: number;
  onChange: () => void;
  onOpen: () => void;
  /** The meeting under way was clicked. */
  onOngoing?: (o: Ongoing) => void;
  /** Jump straight to today's match (same flow as Continue on matchday). */
  onGoToMatch?: () => void;
  /** Surface travel/wait messages and matchday warnings to the career toast. */
  onNotify?: (message: string) => void;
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
  const visiblePlaces = view.places.filter((p) => !COMING_SOON_PLACES.includes(p.place));
  const corePlaces = visiblePlaces.filter((p) => !p.situational || p.place === n.place || p.people > 0 || !!p.active_event);
  const quietSituational = visiblePlaces.filter((p) => p.situational && p.place !== n.place && p.people === 0 && !p.active_event);

  const matchPill = getMatchPillState(n.minute, view.match_today, view.coming_up?.[1] === "Match");
  const waitUntil = getWaitUntilButton(n.minute, view.coming_up, view.match_today);

  const handleGoToMatch = onGoToMatch
    ? () => {
        setOpen(false);
        onGoToMatch();
      }
    : undefined;

  async function move(place: Place) {
    setError(null);
    try {
      const r = await agendaApi.go(place);
      setView(r.view);
      setOpen(false);
      if (r.message) onNotify?.(r.message);
      onChange();
    } catch (e) {
      setError(String(e));
    }
  }

  /** Asks first if set in Options, before walking out of a talk, or if moving risks kick-off. */
  const go = (p: PlaceInfo) => {
    if (!view || p.place === n.place) return;
    setOpen(false);
    const matchRisk = evaluateMoveRisk(view, p);
    moveGuard.guard({
      question: `Visit ${PLACE_TITLE[p.place]}?`,
      detail: `Travelling there takes ${duration(p.minutes)}.`,
      move: true,
      inPerson: view.in_person,
      matchRisk,
      onGoToMatch: handleGoToMatch,
      run: () => move(p.place),
    });
  };

  async function execWait(minutes: number | null, closePopover: boolean) {
    setError(null);
    try {
      const r = await agendaApi.wait(minutes);
      setView(r.view);
      if (closePopover) setOpen(false);
      if (r.message) onNotify?.(r.message);
      onChange();
    } catch (e) {
      setError(String(e));
    }
  }

  const requestWait = (minutes: number | null, closePopover: boolean) => {
    const matchRisk = evaluateWaitRisk(view, minutes);
    if (matchRisk) {
      setOpen(false);
      moveGuard.guard({
        question: matchRisk.title,
        move: false,
        inPerson: [],
        matchRisk,
        onGoToMatch: handleGoToMatch,
        run: () => execWait(minutes, true),
      });
      return;
    }
    void execWait(minutes, closePopover);
  };

  const hasEvent = !!(view.ongoing || matchPill || view.coming_up);

  const renderPlaceCard = (p: AgendaView["places"][number], muted?: boolean) => {
    const g = PLACE_GUIDE[p.place];
    const isHere = p.place === n.place;
    return (
      <button
        key={`${p.place}-${p.here_town}`}
        role="menuitem"
        className={`campus-card ${isHere ? "here" : ""} ${muted ? "situational-quiet" : ""}`}
        onClick={() => go(p)}
      >
        <span className="campus-icon" aria-hidden>
          {g?.icon ?? "📍"}
        </span>
        <span className="campus-body">
          <span className="campus-title-row">
            <strong>{p.title}</strong>
            {!p.here_town && <span className="muted small">· {view.home_town}</span>}
            {isHere && <span className="tag good">Here</span>}
            {p.active_event && <span className="tag event-tag">{p.active_event}</span>}
          </span>
          <span className="campus-who">{g?.who ?? p.blurb}</span>
          <span className="campus-why muted">{p.status_hint ?? g?.why ?? p.blurb}</span>
        </span>
        <span className="campus-meta">
          {p.people > 0 && (
            <span className="campus-people">
              {p.people} {p.people === 1 ? "person" : "people"}
            </span>
          )}
          {!isHere && <span className="muted small">{duration(p.minutes)}</span>}
        </span>
      </button>
    );
  };

  return (
    <div className="where" ref={box}>
      {moveGuard.dialog}
      <div className={`where-strip ${hasEvent ? "has-event" : ""}`}>
        <button
          className="where-button"
          onClick={() => setOpen((o) => !o)}
          data-tip="Your current location. Click to visit another place on campus, or click Continue to move automatically for scheduled events."
          aria-label={`You are at ${PLACE_TITLE[n.place]} in ${view.town}, ${view.clock}`}
          aria-expanded={open}
        >
          <svg className="where-pin" width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.1" strokeLinecap="round" strokeLinejoin="round" aria-hidden>
            <path d="M12 21s7-6.2 7-12a7 7 0 0 0-14 0c0 5.8 7 12 7 12z" />
            <circle cx="12" cy="9" r="2.5" />
          </svg>
          <span className="where-place">{PLACE_TITLE[n.place]}</span>
          <span className={`where-town ${away ? "away-town" : ""}`}>{view.town}</span>
          <span className="where-clock">{view.clock}</span>
          {n.day_over && <span className="where-over">end of day</span>}
          <svg className={`where-chev ${open ? "open" : ""}`} width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round" aria-hidden>
            <path d="M6 9l6 6 6-6" />
          </svg>
        </button>

        {view.ongoing ? (
          <button
            className="event-pill ongoing"
            onClick={() => onOngoing?.(view.ongoing!)}
            data-tip="A meeting is under way. Click to rejoin, hand over or skip."
          >
            <i className="event-dot" aria-hidden />
            <span className="event-kicker">NOW</span>
            <strong>{view.ongoing.title}</strong>
            <span className="event-time">until {view.ongoing.ends}</span>
          </button>
        ) : matchPill ? (
          <button
            className={`event-pill match-pill is-${matchPill.severity}`}
            onClick={() => (matchPill.actionDirectToMatch && handleGoToMatch ? handleGoToMatch() : onOpen())}
            data-tip={matchPill.tooltip}
          >
            {matchPill.severity !== "normal" && <i className={`event-dot is-${matchPill.severity}`} aria-hidden />}
            <span className="event-kicker">{matchPill.kicker}</span>
            <strong>{matchPill.label}</strong>
            <span className="event-time">{matchPill.timeLabel}</span>
          </button>
        ) : (
          view.coming_up && (
            <button
              className="event-pill"
              onClick={onOpen}
              data-tip="The next scheduled event today. Click to open Diary & Schedule, or click Continue to go there automatically."
            >
              <span className="event-kicker">NEXT</span>
              <strong>{view.coming_up[1]}</strong>
              <span className="event-time">{view.coming_up[0]}</span>
            </button>
          )
        )}
      </div>

      {open && (
        <div className="where-menu campus-menu" role="menu">
          <div className="campus-intro">
            <strong>Club Campus & Town{away ? ` (${view.town})` : ""}</strong>
            <p className="muted small">
              Visit a place to talk face-to-face, watch training, or meet informally in town. <strong>Continue</strong> moves you automatically for scheduled events.
            </p>
          </div>

          {matchPill && matchPill.severity !== "normal" && (
            <div className={`where-match-alert is-${matchPill.severity}`} role="status">
              <span className="small">{matchPill.summary}</span>
              {handleGoToMatch && (
                <button type="button" className="small" onClick={handleGoToMatch}>
                  Go to match
                </button>
              )}
            </div>
          )}

          <div className="campus-list">
            {corePlaces.map((p) => renderPlaceCard(p, false))}
            {quietSituational.length > 0 && (
              <>
                <div className="campus-divider small muted">Event venues (currently quiet)</div>
                {quietSituational.map((p) => renderPlaceCard(p, true))}
              </>
            )}
          </div>

          {!n.day_over && (
            <div className="campus-wait">
              <span className="small muted">Wait here:</span>
              <div className="row tight">
                {[15, 30, 60].map((m) => (
                  <button
                    key={m}
                    type="button"
                    className="secondary small"
                    onClick={() => requestWait(m, false)}
                  >
                    {m < 60 ? `${m}m` : "1h"}
                  </button>
                ))}
                {waitUntil && (
                  <button
                    type="button"
                    className={waitUntil.isGoToMatch ? "small" : "secondary small"}
                    onClick={() => {
                      if (waitUntil.isGoToMatch && handleGoToMatch) {
                        handleGoToMatch();
                      } else {
                        requestWait(null, true);
                      }
                    }}
                    title={waitUntil.title}
                  >
                    {waitUntil.label}
                  </button>
                )}
              </div>
            </div>
          )}

          {matchPill ? (
            <div className="small where-next">{matchPill.summary}</div>
          ) : (
            view.coming_up && (
              <div className="small where-next">
                Next scheduled: <strong>{view.coming_up[1]}</strong> at {view.coming_up[0]}
              </div>
            )
          )}
          {view.tonight && <div className="small muted where-next">Tonight: {view.tonight}</div>}
          {view.trip_home && (
            <div className="small where-next">
              Heading home at <strong>{view.trip_home.leave}</strong> ({duration(view.trip_home.minutes)}).
            </div>
          )}
          {view.in_person.length > 0 && (
            <div className="small warn-text where-next">
              Talking in person with {view.in_person.map(([, name]) => name).join(", ")} — leaving ends the chat.
            </div>
          )}
          {error && <div className="error small">{error}</div>}

          <div className="campus-foot">
            <button
              className="link small"
              onClick={() => {
                setOpen(false);
                onOpen();
              }}
            >
              Open full Diary & Schedule →
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
