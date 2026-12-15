import { niceDate } from "../api";
import type { EntryView } from "./types";
import { PLACE_TITLE, SLOT_TITLE, clockOf } from "./types";

/**
 * Shared diary/meeting entry row used by both LocationPanel (Today) and
 * SchedulePanel (Meetings: Coming up & Recently).
 */
export function AgendaEntryRow({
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
  const timeLabel = e.minute !== null ? clockOf(e.minute) : SLOT_TITLE[e.slot];
  const statusLabel =
    e.status === "done"
      ? "Done"
      : e.status === "missed"
        ? "Missed"
        : e.status === "cancelled"
          ? "Called off"
          : null;

  return (
    <li className={`entry st-${e.status}`}>
      <div className="entry-head">
        <div className="entry-meta-line">
          {withDate && (
            <>
              <span>{niceDate(e.date, false)}</span>
              <span aria-hidden="true">·</span>
            </>
          )}
          <span className="entry-time">{timeLabel}</span>
          {e.routine && (
            <>
              <span aria-hidden="true">·</span>
              <span>Routine</span>
            </>
          )}
          {e.urgent && (
            <>
              <span aria-hidden="true">·</span>
              <span className="warn-text">Urgent</span>
            </>
          )}
          {statusLabel && (
            <>
              <span aria-hidden="true">·</span>
              <span className={`entry-status is-${e.status}`}>{statusLabel}</span>
            </>
          )}
        </div>
        <strong className="entry-title">{e.title}</strong>
      </div>

      <div className="small muted entry-loc">
        {PLACE_TITLE[e.place]}
        {meeting && e.invitee_names.length > 0 && (
          <span data-tip={e.invitee_names.join(", ")}>
            {" "}
            · {e.invitee_names.length <= 3 ? e.invitee_names.join(", ") : `${e.invitee_names.slice(0, 2).join(", ")} and ${Math.max(e.invitees.length, e.invitee_names.length) - 2} more`}
          </span>
        )}
      </div>

      {e.outcome && <div className="small outcome">{e.outcome}</div>}

      <div className="row tight entry-actions">
        {e.status === "planned" && onHold && e.topics.length > 0 && (
          <button
            type="button"
            className="small"
            onClick={onHold}
            data-tip={e.kind === "press_conference" ? "Face the reporters: about 45 minutes" : "Start the meeting: an hour, half now and half when you end it"}
          >
            {e.kind === "press_conference" ? "Hold the press conference" : e.conv !== null ? "Back to the meeting" : "Start the meeting"}
          </button>
        )}
        {e.status === "planned" && onHandOver && e.topics.length > 0 && e.conv === null && (
          <button type="button" className="link small" onClick={onHandOver} data-tip="Someone else runs it now and sends you a report">
            Hand over
          </button>
        )}
        {e.status === "planned" && onCancel && (
          <button type="button" className="link small" onClick={onCancel}>
            Call off
          </button>
        )}
        {e.report && onReport && (
          <button type="button" className="link small report-link" onClick={onReport} data-tip="What happened at the meeting">
            Read the report
          </button>
        )}
      </div>

      {e.status === "planned" && meeting && onAuto && (
        <label className="check small">
          <input type="checkbox" checked={e.auto} onChange={(x) => onAuto(x.target.checked)} /> Held for me if I don&apos;t take it
        </label>
      )}
    </li>
  );
}
