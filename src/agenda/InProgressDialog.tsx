import Modal from "../ui/Modal";
import type { Ongoing } from "./types";
import { PLACE_TITLE } from "./types";

/**
 * Continue was pressed while a meeting is under way. The game does not move
 * on until the player goes back in, hands it over, or leaves it.
 */
export default function InProgressDialog({
  on,
  onRejoin,
  onHandOver,
  onSkip,
  onClose,
}: {
  on: Ongoing;
  onRejoin: () => void;
  onHandOver: () => void;
  onSkip: () => void;
  onClose: () => void;
}) {
  const inside = on.conv !== null;
  return (
    <Modal
      title={`${on.title} in progress`}
      onClose={onClose}
      footer={
        <>
          <button className="secondary danger" onClick={onSkip} data-tip={inside ? "Leave before the end: the people there are put out" : "Nobody runs it: the people there are put out"}>
            {inside ? "Walk out" : "Skip it"}
          </button>
          {!inside && (
            <button className="secondary" onClick={onHandOver} data-tip="They run it now and you get a report">
              Let {on.chair} hold it
            </button>
          )}
          <button onClick={onRejoin}>{inside ? "Back to the meeting" : "Go in"}</button>
        </>
      }
    >
      <p>
        The <strong>{on.title.toLowerCase()}</strong> is going on now at the {PLACE_TITLE[on.place].toLowerCase()} ({on.started} to {on.ends}). The day does not move on until
        you deal with it.
      </p>
      {on.people.length > 0 && (
        <p className="small muted">
          Waiting: {on.people.length <= 6 ? on.people.join(", ") : `${on.people.slice(0, 5).join(", ")} and ${on.people.length - 5} more`}
        </p>
      )}
      {inside && <p className="small muted">To finish it properly, go back in and press End when you are done.</p>}
    </Modal>
  );
}
