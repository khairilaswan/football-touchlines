import { useEffect, useState } from "react";
import { api } from "../../../api";
import type { WhistleAct, WhistleOffer, WhistleReply } from "../../../types";
import { Spoken } from "./TeamTalk";
import { answers, sayLines } from "../../../voice/say";

const ICON: Record<WhistleAct, string> = {
  shake_hands: "🤝",
  refuse_handshake: "✋",
  confront_manager: "🗣️",
  thank_crowd: "👏",
  celebrate_fans: "🙌",
  thank_officials: "🧑‍⚖️",
  complain_officials: "😤",
  straight_to_tunnel: "🚪",
};

/** What happened at the whistle so far, kept while the full-time window is open. */
export type WhistleLog = WhistleReply[];

/**
 * At the final whistle: the manager's actions on the pitch before going in
 * (shake hands or refuse, thank the crowd, thank or complain to the
 * officials...). Each can carry a few words; with AI on, the AI writes what
 * happens and decides how it lands, inside the Developer Studio caps.
 */
export default function Whistle({
  log,
  onLog,
}: {
  log: WhistleLog;
  onLog: (l: WhistleLog) => void;
}) {
  const [offers, setOffers] = useState<WhistleOffer[] | null>(null);
  const [chosen, setChosen] = useState<WhistleAct | null>(null);
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api
      .matchWhistleOffers()
      .then(setOffers)
      .catch((e) => setError(String(e)));
  }, []);

  const pick = offers?.find((o) => o.act === chosen) ?? null;

  const go = async () => {
    if (!pick) return;
    setBusy(true);
    setError(null);
    try {
      const r = await api.matchWhistle(pick.act, text);
      onLog([...log, r]);
      sayLines("touchline", [...(text.trim() ? [{ who: { kind: "user" } as const, text: text.trim(), short: true }] : []), ...answers(r.scene, 3)], "stadium");
      setOffers(r.offers);
      setChosen(null);
      setText("");
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const visibleOffers = (offers ?? []).filter((o) => o.act !== "shake_hands");
  if (offers && visibleOffers.length === 0) {
    return (
      <p className="muted">
        Full-time actions are all switched off in the Developer Studio (AI
        words, Full-time actions).
      </p>
    );
  }

  return (
    <div className="wh">
      <section className="wh-acts">
        <p className="muted small">
          Before you go in. What you do here is seen by the players, the fans,
          the other bench and the press.
        </p>
        {visibleOffers.map((o) => (
          <button
            key={o.act}
            className={chosen === o.act ? "on" : ""}
            disabled={o.done || !!o.blocked || busy}
            data-tip={o.blocked && !o.done ? o.blocked : o.blurb}
            onClick={() => setChosen(o.act)}
          >
            <span className="wh-icon">{ICON[o.act]}</span>
            <span>
              <strong>{o.label}</strong>
              <span className="muted small">{o.blurb}</span>
            </span>
            {o.done && <span className="tt-done">✓</span>}
          </button>
        ))}
      </section>
      <section className="wh-side">
        <div className="wh-log">
          {log.length === 0 && (
            <p className="muted small">
              Pick an action. You can add a few words, or just do it.
            </p>
          )}
          {log.map((r, i) => (
            <div key={i} className="wh-entry">
              <h4>
                {ICON[r.act]}{" "}
                {offers?.find((o) => o.act === r.act)?.label ?? r.act}
              </h4>
              {r.scene.map((s, k) => (
                <p key={k} className={s.speaker ? "wh-said" : "wh-narr"}>
                  {s.speaker && <strong>{s.speaker}: </strong>}
                  <Spoken text={s.text} />
                </p>
              ))}
              <ul className="wh-landed">
                {r.landed.map((l, k) => (
                  <li key={k}>{l}</li>
                ))}
              </ul>
              {r.ai_note && <p className="muted small">{r.ai_note}</p>}
            </div>
          ))}
        </div>
        {pick && (
          <div className="wh-do">
            <strong>
              {ICON[pick.act]} {pick.label}
            </strong>
            <textarea
              rows={2}
              value={text}
              maxLength={400}
              placeholder="Anything you say as you do it (optional)"
              onChange={(e) => setText(e.target.value)}
            />
            <div className="row">
              <button
                className="secondary"
                onClick={() => setChosen(null)}
                disabled={busy}
              >
                Cancel
              </button>
              <button onClick={go} disabled={busy}>
                {busy ? "…" : "Do it"}
              </button>
            </div>
          </div>
        )}
        {error && <p className="negative small">{error}</p>}
      </section>
    </div>
  );
}
