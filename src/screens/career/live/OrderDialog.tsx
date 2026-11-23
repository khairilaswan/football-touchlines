import { useState } from "react";
import type { Id, LivePlayer, OrderMark, PlayerOrder } from "../../../types";
import Modal from "../../../ui/Modal";
import "../tactics/tactics-plus.css";

type Simple = Exclude<PlayerOrder, { target: Id }>["kind"];

const SIMPLE: [Simple, string, string][] = [
  ["shoot_on_sight", "Shoot on sight", "Shoots whenever he sees the goal."],
  ["take_them_on", "Take them on", "Runs at defenders whenever he can."],
  ["keep_it_simple", "Keep it simple", "Plays the safe pass and does not dribble."],
  ["get_forward", "Get forward", "Makes more runs forward and joins the attack."],
  ["hold_position", "Hold your position", "Stays in his spot in the shape: no roaming, fewer runs."],
  ["stay_back", "Stay back", "Never leaves his defensive post to join attacks."],
  ["press_more", "Press more", "Closes the ball down harder and sooner."],
  ["tackle_harder", "Get stuck in", "Goes into tackles harder (more fouls and cards too)."],
  ["ease_off", "Ease off the tackles", "Stays on his feet: fewer fouls, useful for a player on a booking."],
];

export const ORDER_LABEL: Record<string, string> = {
  man_mark: "Man-mark",
  close_down: "Close down",
  clear: "Back to his instructions",
  ...Object.fromEntries(SIMPLE.map(([k, t]) => [k, t])),
};

/** An order to one player from the touchline. */
export default function OrderDialog({
  player,
  name,
  opponents,
  given,
  onOrder,
  onClose,
}: {
  player: LivePlayer;
  name: (id: Id) => string;
  /** The opponents on the pitch, for man-marking and closing down. */
  opponents: LivePlayer[];
  /** Orders already given to him in this match. */
  given: OrderMark[];
  onOrder: (o: PlayerOrder) => Promise<string | null>;
  onClose: () => void;
}) {
  const [target, setTarget] = useState<Id | "">("");
  const [reply, setReply] = useState<string | null>(null);
  const send = async (o: PlayerOrder) => setReply(await onOrder(o));
  return (
    <Modal title={`Order for ${name(player.id)}`} onClose={onClose} footer={<button onClick={onClose}>Done</button>}>
      <div className="order-pop">
        <p className="muted small">An order lasts until you change it. It is added to his instructions for the rest of the match, and he may not follow it if he does not trust you.</p>
        {given.length > 0 && (
          <div className="order-marks">
            <span className="muted small">Given so far:</span>
            {given.map((g, i) => (
              <span key={i} className="order-mark">
                {g.minute}' {ORDER_LABEL[g.order.kind] ?? g.order.kind}
                {"target" in g.order ? ` ${name(g.order.target)}` : ""}
              </span>
            ))}
          </div>
        )}
        <div className="order-grid">
          {SIMPLE.map(([k, label, tip]) => (
            <button key={k} className="secondary" onClick={() => send({ kind: k } as PlayerOrder)} data-tip={tip}>
              {label}
            </button>
          ))}
        </div>
        <div className="row tight" style={{ flexWrap: "wrap" }}>
          <select value={target} onChange={(e) => setTarget(e.target.value ? Number(e.target.value) : "")} aria-label="Opponent">
            <option value="">Pick an opponent…</option>
            {opponents.map((p) => (
              <option key={p.id} value={p.id}>
                {p.position} {name(p.id)}
              </option>
            ))}
          </select>
          <button className="secondary" disabled={target === ""} onClick={() => target !== "" && send({ kind: "man_mark", target })} data-tip="Follows him wherever he goes when we do not have the ball">
            Man-mark him
          </button>
          <button className="secondary" disabled={target === ""} onClick={() => target !== "" && send({ kind: "close_down", target })} data-tip="Closes him down whenever he gets the ball">
            Close him down
          </button>
        </div>
        {given.length > 0 && (
          <button className="secondary small" onClick={() => send({ kind: "clear" })} data-tip="Forgets the orders given in this match and plays to his instructions again">
            Back to his instructions
          </button>
        )}
        {reply && <p className="note-line">{reply}</p>}
      </div>
    </Modal>
  );
}
