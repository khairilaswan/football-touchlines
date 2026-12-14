import { useState } from "react";
import Modal from "../ui/Modal";
import { usePrefs } from "../ui/prefs";
import { endChat } from "../talk/openChats";
import type { MatchdayRisk } from "./matchdayGuard";

/** Something that moves the player, may walk out of talks in person, or risks missing kick-off. */
export interface Move {
  /** "Go to the training ground?" */
  question: string;
  /** "Getting there takes 20 min." */
  detail?: string;
  /** True when the player changes place (asks if "confirm moves" is on). */
  move: boolean;
  /** Talks face to face and meetings under way: [conversation id, who]. */
  inPerson: [number, string][];
  /** Proactive matchday guardrail: when set, always prompts before proceeding. */
  matchRisk?: MatchdayRisk | null;
  /** Optional primary shortcut to jump straight to today's match instead. */
  onGoToMatch?: () => void;
  run: () => void | Promise<void>;
}

/**
 * Asks before the player goes somewhere (if set in Options), warns before
 * walking out of a talk face to face or a meeting, and always guards actions
 * that would make the manager late for kick-off or miss today's match.
 */
export function useMoveGuard() {
  const [prefs, save] = usePrefs();
  const [pending, setPending] = useState<Move | null>(null);
  const [dontAsk, setDontAsk] = useState(false);

  const go = async (m: Move) => {
    await m.run();
    // Those talks are over now; nothing left to resume.
    if (m.move) m.inPerson.forEach(([id]) => endChat(id));
  };

  const walk = (m: Move) => m.move && m.inPerson.length > 0 && prefs.confirmWalkOut;
  const hasMatchRisk = (m: Move) => Boolean(m.matchRisk);
  const ask = (m: Move) => hasMatchRisk(m) || walk(m) || (m.move && prefs.confirmMove);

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
    // "Don't ask again" only applies to move / walk-out preferences, never to matchday guardrails.
    if (dontAsk && !hasMatchRisk(pending)) {
      save(walk(pending) ? { ...prefs, confirmWalkOut: false } : { ...prefs, confirmMove: false });
    }
    const m = pending;
    setPending(null);
    void go(m);
  };

  const goToMatch = () => {
    const fn = pending?.onGoToMatch;
    setPending(null);
    fn?.();
  };

  const risk = pending?.matchRisk ?? null;
  const isWalkOut = pending ? walk(pending) : false;

  const dialog = pending && (
    <Modal
      title={risk ? risk.title : isWalkOut ? "Walk out of the conversation?" : pending.question}
      onClose={() => setPending(null)}
      footer={
        <>
          <button className="secondary" onClick={() => setPending(null)}>
            {risk ? "Cancel" : "Stay"}
          </button>
          {risk ? (
            <>
              <button className="secondary" onClick={confirm}>
                {risk.confirmLabel}
              </button>
              {pending.onGoToMatch && (
                <button onClick={goToMatch}>Go to match now</button>
              )}
            </>
          ) : (
            <button onClick={confirm}>{isWalkOut ? "Leave anyway" : "Go"}</button>
          )}
        </>
      }
    >
      {risk && (
        <div className={`matchday-risk-box is-${risk.severity}`} role="alert">
          <p>{risk.body}</p>
        </div>
      )}
      {isWalkOut && (
        <>
          <p>
            You are still talking with <strong>{pending.inPerson.map(([, n]) => n).join(" and ")}</strong>. Leaving now ends it without the time it would have taken,
            but they will not be pleased.
          </p>
          <p className="small muted">{pending.question}</p>
        </>
      )}
      {pending.detail && <p className="small muted">{pending.detail}</p>}
      {!risk && (
        <label className="check small">
          <input type="checkbox" checked={dontAsk} onChange={(e) => setDontAsk(e.target.checked)} /> Don't ask again (change it in Options)
        </label>
      )}
    </Modal>
  );

  return { guard, dialog };
}
