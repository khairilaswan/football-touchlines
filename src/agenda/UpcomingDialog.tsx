import Modal from "../ui/Modal";
import type { Upcoming } from "./types";
import { PLACE_TITLE, duration } from "./types";

/**
 * Continue stopped because something is about to happen: what it is, who,
 * where and when. Go now (Continue again), not yet, or call it off. For the
 * trip home from another town: go now, an hour later, or stay the night.
 */
export default function UpcomingDialog({
  up,
  onGo,
  onClose,
  onCancel,
  onLater,
  onStay,
  onHandOver,
}: {
  up: Upcoming;
  onGo: () => void;
  onClose: () => void;
  onCancel?: () => void;
  onLater?: () => void;
  onStay?: () => void;
  /** Someone else holds the meeting now. */
  onHandOver?: () => void;
}) {
  const where = up.home ? `home to ${up.town}` : `${PLACE_TITLE[up.place].toLowerCase()}${up.town ? `, ${up.town}` : ""}`;
  return (
    <Modal
      title={up.home ? `Heading home at ${up.starts}` : `Coming up: ${up.title}`}
      onClose={onClose}
      footer={
        up.home ? (
          <>
            <button className="secondary" onClick={onStay} data-tip="Spend the night here and travel tomorrow">
              Stay the night
            </button>
            <button className="secondary" onClick={onLater} data-tip="Set off an hour later">
              Later
            </button>
            <button onClick={onGo}>Go home now</button>
          </>
        ) : (
          <>
            {onCancel && (
              <button className="secondary" onClick={onCancel}>
                Call it off
              </button>
            )}
            {up.meeting && onHandOver && up.chair && (
              <button className="secondary" onClick={onHandOver} data-tip="They run it in your place and send you a report">
                Let {up.chair} hold it
              </button>
            )}
            <button className="secondary" onClick={onClose} data-tip="Stay where you are for now. Continue goes there when you are ready.">
              Not yet
            </button>
            <button onClick={onGo}>Go now</button>
          </>
        )
      }
    >
      <dl className="upcoming">
        <dt>{up.home ? "Leaving" : "Starts"}</dt>
        <dd>{up.starts}</dd>
        <dt>{up.home ? "To" : "Where"}</dt>
        <dd>{where}</dd>
        <dt>Getting there</dt>
        <dd>{up.travel > 0 ? duration(up.travel) : "You are there"}</dd>
        {up.people.length > 0 && (
          <>
            <dt>{up.meeting ? "Invited" : "With"}</dt>
            <dd>{up.people.length <= 6 ? up.people.join(", ") : `${up.people.slice(0, 5).join(", ")} and ${up.people.length - 5} more`}</dd>
          </>
        )}
      </dl>
      {up.meeting && (
        <p className="small">
          {up.auto
            ? `If you don't go, ${up.chair ?? "someone"} holds it for you and sends you a report.`
            : "Nobody holds this one for you: if you don't go, it is missed."}
        </p>
      )}
      {up.meeting && <p className="small muted">A meeting takes an hour: half when it starts and half when you end it. Leave early and the rest is not used, but people are put out.</p>}
      {up.home && <p className="small muted">You head home an hour after your last event here. Talking to people here moves it back, and anything booked in this town in the next day keeps you here overnight.</p>}
    </Modal>
  );
}
