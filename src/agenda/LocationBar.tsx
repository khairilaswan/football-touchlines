import { useEffect, useState } from "react";
import { agendaApi } from "./api";
import type { AgendaView, Ongoing } from "./types";
import { PLACE_TITLE } from "./types";
import { getEventPillState } from "./matchdayGuard";
import "./agenda.css";

/**
 * The player's current whereabouts in the top bar.
 * Clicking the location chip jumps straight to the Portal -> Location page.
 */
export default function LocationBar({
  refresh,
  onOpen,
  onOngoing,
  onGoToMatch,
}: {
  refresh: number;
  onChange?: () => void;
  onOpen: () => void;
  /** The meeting under way was clicked. */
  onOngoing?: (o: Ongoing) => void;
  /** Jump straight to today's match (same flow as Continue on matchday). */
  onGoToMatch?: () => void;
  /** Surface travel/wait messages and matchday warnings to the career toast. */
  onNotify?: (message: string) => void;
}) {
  const [view, setView] = useState<AgendaView | null>(null);

  useEffect(() => {
    agendaApi.view().then(setView).catch(() => setView(null));
  }, [refresh]);

  if (!view || !view.active) return null;
  const n = view.now;
  const away = view.town !== view.home_town;
  const matchPill = getEventPillState(view);
  const hasEvent = !!(view.ongoing || matchPill || view.coming_up);

  return (
    <div className="where">
      <div className={`where-strip ${hasEvent ? "has-event" : ""}`}>
        <button
          type="button"
          className="where-button"
          onClick={onOpen}
          data-tip="Open Location to move between club venues, watch training, or talk to people here face to face."
          aria-label={`You are at ${PLACE_TITLE[n.place]} in ${view.town}, ${view.clock}. Open Location.`}
        >
          <svg className="where-pin" width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.1" strokeLinecap="round" strokeLinejoin="round" aria-hidden>
            <path d="M12 21s7-6.2 7-12a7 7 0 0 0-14 0c0 5.8 7 12 7 12z" />
            <circle cx="12" cy="9" r="2.5" />
          </svg>
          <span className="where-place">{PLACE_TITLE[n.place]}</span>
          <span className={`where-town ${away ? "away-town" : ""}`}>{view.town}</span>
          <span className="where-clock">{view.clock}</span>
          {n.day_over && <span className="where-over">end of day</span>}
        </button>

        {view.ongoing ? (
          <button
            type="button"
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
            type="button"
            className={`event-pill match-pill is-${matchPill.severity}`}
            onClick={() => (matchPill.actionDirectToMatch && onGoToMatch ? onGoToMatch() : onOpen())}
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
              type="button"
              className="event-pill"
              onClick={onOpen}
              data-tip="The next scheduled event today. Click to open Location, or click Continue to go there automatically."
            >
              <span className="event-kicker">NEXT</span>
              <strong>{view.coming_up[1]}</strong>
              <span className="event-time">{view.coming_up[0]}</span>
            </button>
          )
        )}
      </div>
    </div>
  );
}
