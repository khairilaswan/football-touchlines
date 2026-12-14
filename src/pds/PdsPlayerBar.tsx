import { useState } from "react";
import type { Id } from "../types";
import { usePrefs } from "../ui/prefs";
import { pdsApi } from "./api";
import StateChips, { ImpactArrows } from "./StateChips";
import type { CounterplayAction, PlayerPds } from "./types";
import "./pds.css";

/** Player profile PDS strip: active mood chips, subtle passive context,
 * Matchday readiness arrows, staff observations (soft clues), and active
 * managerial counterplay buttons. */
export default function PdsPlayerBar({
  playerId,
  pds,
  onReload,
}: {
  playerId: Id;
  pds: PlayerPds;
  onReload?: () => void;
}) {
  const [prefs] = usePrefs();
  const [busy, setBusy] = useState<CounterplayAction | null>(null);
  const [outcome, setOutcome] = useState<{ ok: boolean; text: string } | null>(null);

  const hasContent =
    pds.states.length > 0 ||
    pds.clues.length > 0 ||
    pds.actions.length > 0 ||
    (pds.is_matchday && pds.matchday_impact !== null);

  if (!hasContent && !outcome) return null;

  const runAction = async (action: CounterplayAction) => {
    setBusy(action);
    try {
      const res = await pdsApi.action(playerId, action);
      setOutcome({ ok: res.ok, text: res.summary });
      onReload?.();
    } catch (e) {
      setOutcome({ ok: false, text: String(e) });
    } finally {
      setBusy(null);
    }
  };

  return (
    <div className="pds-player-bar">
      {(pds.states.length > 0 || (pds.is_matchday && pds.matchday_impact)) && (
        <div className="pds-prematch-row">
          <StateChips states={pds.states} named includePassive max={4} showNumbers={prefs.pdsNumbers} />
          {pds.is_matchday && pds.matchday_impact && <ImpactArrows impact={pds.matchday_impact} />}
        </div>
      )}
      {pds.clues.length > 0 && (
        <div className="pds-clue-box">
          {pds.clues.map((c, i) => (
            <div key={i}>
              <strong>{c.role} ({c.by}):</strong> &ldquo;{c.text}&rdquo;
            </div>
          ))}
        </div>
      )}
      {pds.actions.length > 0 && (
        <div className="pds-actions-bar">
          {pds.actions.map((opt) => (
            <button
              key={opt.action}
              type="button"
              className="secondary pds-action-btn"
              disabled={opt.on_cooldown || busy !== null}
              data-tip={`${opt.detail}${opt.on_cooldown ? "\n(Recently taken — give it a few days)" : ""}`}
              onClick={() => runAction(opt.action)}
            >
              {busy === opt.action ? "Handling…" : opt.label}
            </button>
          ))}
        </div>
      )}
      {outcome && (
        <p className={`small ${outcome.ok ? "pds-up" : "error"}`} style={{ margin: "6px 0 0" }}>
          {outcome.text}
        </p>
      )}
    </div>
  );
}
