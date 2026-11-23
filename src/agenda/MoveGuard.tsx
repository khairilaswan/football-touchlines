import { useState } from "react";
import Modal from "../ui/Modal";
import { usePrefs } from "../ui/prefs";
import { endChat } from "../talk/openChats";

/** Something that moves the player, or may walk out of talks in person. */
export interface Move {
  /** "Go to the training ground?" */
  question: string;
  /** "Getting there takes 20 min." */
  detail?: string;
  /** True when the player changes place (asks if "confirm moves" is on). */
  move: boolean;
  /** Talks face to face and meetings under way: [conversation id, who]. */
  inPerson: [number, string][];
  run: () => void | Promise<void>;
}

/**
 * Asks before the player goes somewhere (if set in Options), and warns
 * before walking out of a talk face to face or a meeting, which ends it and
 * puts the people there out. Each question has "Don't ask again".
 */
export function useMoveGuard() {
  const [prefs, save] = usePrefs();
  const [pending, setPending] = useState<Move | null>(null);
  const [dontAsk, setDontAsk] = useState(false);

  const go = async (m: Move) => {
    await m.run();
    // Those talks are over now; nothing left to resume.
    m.inPerson.forEach(([id]) => endChat(id));
  };

  const walk = (m: Move) => m.inPerson.length > 0 && prefs.confirmWalkOut;
  const ask = (m: Move) => walk(m) || (m.move && prefs.confirmMove);

  const guard = (m: Move) => {
    if (!ask(m)) {
      void go(m);
      return;
    }
    setDontAsk(false);
    setPending(m);
  };

  const confirm = () => {
    if (!pending) return;
    // "Don't ask again" turns off the question that was asked.
    if (dontAsk) save(walk(pending) ? { ...prefs, confirmWalkOut: false } : { ...prefs, confirmMove: false });
    const m = pending;
    setPending(null);
    void go(m);
  };

  const dialog = pending && (
    <Modal
      title={walk(pending) ? "Walk out of the conversation?" : pending.question}
      onClose={() => setPending(null)}
      footer={
        <>
          <button className="secondary" onClick={() => setPending(null)}>
            Stay
          </button>
          <button onClick={confirm}>{walk(pending) ? "Leave anyway" : "Go"}</button>
        </>
      }
    >
      {walk(pending) && (
        <>
          <p>
            You are still talking with <strong>{pending.inPerson.map(([, n]) => n).join(" and ")}</strong>. Leaving now ends it without the time it would have taken,
            but they will not be pleased.
          </p>
          <p className="small muted">{pending.question}</p>
        </>
      )}
      {pending.detail && <p className="small muted">{pending.detail}</p>}
      <label className="check small">
        <input type="checkbox" checked={dontAsk} onChange={(e) => setDontAsk(e.target.checked)} /> Don't ask again (change it in Options)
      </label>
    </Modal>
  );

  return { guard, dialog };
}
