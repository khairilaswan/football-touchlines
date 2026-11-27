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
  ["push_hard", "Push hard (burst)", "Spends burst energy aggressively and will overdraft on empty energy (heavy fitness & injury cost)."],
  ["conserve_energy", "Conserve energy", "Paces sprints, avoids overdrafting, and refills energy faster between phases."],
  ["switch_wings", "Switch wings", "Swaps flanks with the opposite wide player."],
];

const DARK_ARTS_SIMPLE: [Simple, string, string][] = [
  ["draw_fouls", "Look for fouls", "Seeks contact and goes down easily near the box (risks a yellow for diving)."],
  ["time_waste", "Waste time", "Shields the ball by the corner flag and runs down the clock (risks a booking)."],
];

export const ORDER_LABEL: Record<string, string> = {
  man_mark: "Man-mark",
  close_down: "Close down",
  provoke: "Provoke",
  rough_up: "Rough up",
  reckless: "Reckless hunt",
  isolate: "Target weak link",
  clear: "Back to his instructions",
  ...Object.fromEntries([...SIMPLE, ...DARK_ARTS_SIMPLE].map(([k, t]) => [k, t])),
};

/** An order to one player from the touchline (tactical + dark arts). */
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
  /** The opponents on the pitch, for man-marking, closing down, and dark-arts targeting. */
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
        <p className="muted small">
          Orders take effect immediately on the pitch. You can also shout tactical or dark-arts orders naturally from the touchline bar.
        </p>
        {given.length > 0 && (
          <div className="order-marks">
            <span className="muted small">Active / given:</span>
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
        <div className="row tight" style={{ flexWrap: "wrap", marginTop: 6 }}>
          <select value={target} onChange={(e) => setTarget(e.target.value ? Number(e.target.value) : "")} aria-label="Opponent">
            <option value="">Pick an opponent…</option>
            {opponents.map((p) => (
              <option key={p.id} value={p.id}>
                #{p.number} {p.position} {name(p.id)}
                {p.yellow > 0 ? " [YELLOW CARD]" : ""}
              </option>
            ))}
          </select>
          <button
            className="secondary"
            disabled={target === ""}
            onClick={() => target !== "" && send({ kind: "man_mark", target })}
            data-tip="Follows him all over the pitch when we do not have the ball"
          >
            Man-mark
          </button>
          <button
            className="secondary"
            disabled={target === ""}
            onClick={() => target !== "" && send({ kind: "close_down", target })}
            data-tip="Closes him down aggressively whenever he gets the ball"
          >
            Close down
          </button>
          <button
            className="secondary"
            disabled={target === ""}
            onClick={() => target !== "" && send({ kind: "isolate", target })}
            data-tip="Attacks and isolates this weak, tired, or booked opponent directly"
          >
            Target weak link
          </button>
        </div>

        <details style={{ marginTop: 8 }}>
          <summary className="small muted" style={{ cursor: "pointer", fontWeight: 600 }}>
            Dark Arts &amp; Psychological Warfare (high card / FA scandal risk)
          </summary>
          <div className="row tight" style={{ flexWrap: "wrap", marginTop: 8 }}>
            {DARK_ARTS_SIMPLE.map(([k, label, tip]) => (
              <button key={k} className="secondary small" onClick={() => send({ kind: k } as PlayerOrder)} data-tip={tip}>
                {label}
              </button>
            ))}
            <button
              className="secondary small"
              disabled={target === ""}
              onClick={() => target !== "" && send({ kind: "provoke", target })}
              data-tip="Winds up the selected opponent in 1v1 duels to rattle him and draw a foul or 2nd yellow"
            >
              Provoke (draw foul)
            </button>
            <button
              className="secondary small"
              disabled={target === ""}
              onClick={() => target !== "" && send({ kind: "rough_up", target })}
              data-tip="Heavy physical treatment to rattle him and drain his stamina (high yellow-card risk)"
            >
              Rough up
            </button>
            <button
              className="danger small"
              disabled={target === ""}
              onClick={() => target !== "" && send({ kind: "reckless", target })}
              data-tip="Extreme order to hunt the opponent recklessly. Professional players will refuse & may leak it; obeying risks straight red & FA touchline ban!"
            >
              Reckless hunt ⚠
            </button>
          </div>
        </details>

        {given.length > 0 && (
          <button className="secondary small" style={{ marginTop: 6 }} onClick={() => send({ kind: "clear" })} data-tip="Forgets the orders given in this match and plays to his instructions again">
            Back to his instructions
          </button>
        )}
        {reply && <p className="note-line">{reply}</p>}
      </div>
    </Modal>
  );
}
