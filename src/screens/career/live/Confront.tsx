import { useEffect, useRef, useState } from "react";
import { api } from "../../../api";
import type { ConfrontTarget, ConfrontView, LiveSnapshot, Sanction } from "../../../types";
import { Spoken } from "./TeamTalk";
import { answers, sayLines } from "../../../voice/say";

export const TARGET_ICON: Record<ConfrontTarget, string> = {
  fourth_official: "🧍",
  referee: "🧑‍⚖️",
  linesman: "🚩",
  their_manager: "👔",
  their_bench: "🪑",
  our_fans: "📣",
  their_fans: "🏟️",
  ball_boys: "⚽",
};

export const SANCTION_TAG: Record<Sanction, [string, string] | null> = {
  none: null,
  warning: ["Warned", "warn"],
  yellow: ["Booked", "yellow"],
  red: ["Sent off", "red"],
};

/** One line on how the manager stands with the officials today. */
export function TouchStatus({ view }: { view: ConfrontView | null }) {
  if (!view) return null;
  if (view.banned) return <span className="touch-status red" data-tip="You are serving a touchline ban and watch from the stands">🎟️ In the stands (ban)</span>;
  if (view.sent_off !== null) return <span className="touch-status red" data-tip="You were sent to the stands: no shouts or touchline talk">🟥 Sent off {view.sent_off}'</span>;
  if (view.yellow) return <span className="touch-status yellow" data-tip="One more and you are sent to the stands">🟨 Booked</span>;
  if (view.warnings > 0)
    return (
      <span className="touch-status warn" data-tip={`Warnings before a yellow card: ${view.warnings_to_yellow}`}>
        ⚠ Warned {view.warnings}/{view.warnings_to_yellow}
      </span>
    );
  return null;
}

const RISK_TIP: Record<string, string> = {
  calm: "Calm: nobody will mind.",
  edgy: "Edgy: the officials may have a word.",
  heated: "Heated: a warning or a card is likely.",
  reckless: "Reckless: you could well be sent to the stands, and charged.",
};

/** Live refill meter for "Around you", matching the Touchline ShoutMeter. */
export function AroundMeter({ view, nowMinute }: { view: ConfrontView | null; nowMinute: number }) {
  if (!view) return null;
  if (view.banned || view.sent_off !== null) {
    return <span className="muted small">Watching from the stands</span>;
  }
  const cd = view.cooldown_mins ?? 3;
  let remaining = view.ready_in;
  if (view.last_minute != null && cd > 0) {
    remaining = Math.max(0, view.last_minute + cd - nowMinute);
  }
  const pct = cd <= 0 || remaining <= 0 ? 100 : Math.max(0, Math.min(100, Math.round(((cd - remaining) / cd) * 100)));
  const full = pct >= 100;
  const minsLeft = Math.ceil(remaining);
  const label = full ? "Ready" : `${pct}% · Ready in ${minsLeft}m`;
  return (
    <div className="shout-meter" data-tip={`Around you refills over ${cd} match minute${cd === 1 ? "" : "s"} between interactions.`}>
      <div className="shout-bar" role="meter" aria-label="Around you readiness" aria-valuemin={0} aria-valuemax={100} aria-valuenow={pct}>
        <span className={full ? "full" : "part"} style={{ width: `${pct}%` }} />
      </div>
      <span className="muted small">{label}</span>
    </div>
  );
}

/**
 * Around the dugout during play: turn to the fourth official, the referee,
 * an assistant referee, the other manager or bench, your own fans, theirs
 * or the ball boys. With AI on the AI writes what happens and judges how it
 * lands; the game decides any warning or card, and a sending-off puts you in
 * the stands for the rest of the match.
 */
export default function Confront({
  view,
  minute,
  nowMinute,
  disabled,
  onView,
  onSnapshot,
  onLine,
}: {
  view: ConfrontView | null;
  minute: string;
  nowMinute: number;
  disabled: boolean;
  onView: (v: ConfrontView) => void;
  onSnapshot: (s: LiveSnapshot) => void;
  onLine: (line: string) => void;
}) {
  const [target, setTarget] = useState<ConfrontTarget | null>(null);
  const [approach, setApproach] = useState<string | null>(null);
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState<string | null>(null);
  const [landed, setLanded] = useState<Record<number, string[]>>({});
  const end = useRef<HTMLDivElement>(null);
  useEffect(() => {
    end.current?.scrollIntoView({ block: "nearest" });
  }, [view?.log.length]);

  if (!view) return <p className="muted small">…</p>;
  if (view.targets.length === 0) return <p className="muted small">Touchline confrontations are switched off in the Developer Studio (AI words, Touchline confrontations).</p>;
  const t = view.targets.find((x) => x.target === target) ?? null;
  const ap = t?.approaches.find((x) => x.id === approach) ?? null;
  const cd = view.cooldown_mins ?? 3;
  const liveRemaining = view.last_minute != null && cd > 0 ? Math.max(0, view.last_minute + cd - nowMinute) : view.ready_in;
  const inStands = view.banned || view.sent_off !== null;
  const cooling = !inStands && liveRemaining > 0;
  const activeBlocked = inStands ? view.blocked : cooling ? `Refilling — ready in ${Math.ceil(liveRemaining)} min.` : null;
  const locked = disabled || !!activeBlocked || busy;

  const go = async () => {
    if (!t || !ap) return;
    if (ap.id === "say" && !text.trim()) return;
    setBusy(true);
    setNote(null);
    try {
      const r = await api.matchConfront(t.target, ap.id, text);
      onView(r.view);
      onSnapshot(r.snapshot);
      setLanded((l) => ({ ...l, [r.view.log.length - 1]: r.landed }));
      onLine(r.landed[0] ?? "");
      // What you said (in your voice), then the official, manager or bench answering.
      const clash = r.view.log[r.view.log.length - 1];
      if (clash) sayLines("touchline", [{ who: { kind: "user" }, text: clash.said, tone: "annoyed", short: true }, ...answers(clash.scene, 3)], "stadium");
      if (r.ai_note) setNote(r.ai_note);
      setApproach(null);
      setText("");
    } catch (e) {
      setNote(String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="confront">
      <div className="cf-targets" role="tablist" aria-label="Who to turn to">
        {view.targets.map((x) => (
          <button
            key={x.target}
            role="tab"
            aria-selected={target === x.target}
            className={`chip small ${target === x.target ? "active" : ""}`}
            disabled={locked}
            data-tip={x.who}
            onClick={() => {
              setTarget(x.target);
              setApproach(null);
            }}
          >
            {TARGET_ICON[x.target]} {x.label}
          </button>
        ))}
      </div>
      {activeBlocked && !disabled && <p className="muted small cf-blocked">{activeBlocked}</p>}
      {t && !activeBlocked && (
        <div className="cf-approaches">
          {t.approaches.map((x) => (
            <button
              key={x.id}
              className={`secondary small ${approach === x.id ? "active" : ""} ${x.risk ? `risk-${x.risk}` : ""}`}
              disabled={locked}
              data-tip={`${x.blurb}${x.risk ? ` ${RISK_TIP[x.risk] ?? ""}` : " How heated you sound decides the risk."}`}
              onClick={() => setApproach(x.id)}
            >
              {x.label}
            </button>
          ))}
        </div>
      )}
      {t && ap && !activeBlocked && (
        <form
          className="dock-say cf-say"
          onSubmit={(e) => {
            e.preventDefault();
            go();
          }}
        >
          <span className="muted small cf-to">
            {TARGET_ICON[t.target]} {t.who}
          </span>
          <input
            value={text}
            onChange={(e) => setText(e.target.value)}
            placeholder={ap.id === "say" ? "What do you say?" : "Add a few words (optional)"}
            maxLength={300}
            disabled={locked}
            aria-label="What you say"
          />
          <button disabled={locked || (ap.id === "say" && !text.trim())}>{busy ? "…" : "Go"}</button>
        </form>
      )}
      {(view.log.length > 0 || note) && (
        <div className="dock-log cf-log" aria-live="polite">
          {view.log.slice(-4).map((c, i0) => {
            const i = view.log.length - Math.min(4, view.log.length) + i0;
            const tag = SANCTION_TAG[c.sanction];
            return (
              <div key={i} className="dock-x">
                <div className="dock-you">
                  <span className="muted minute">{c.minute}'</span> {TARGET_ICON[c.target]} <strong>{c.label}</strong>
                  {c.said && <span className="muted"> “{c.said}”</span>}
                  {tag && <span className={`tag cf-${tag[1]}`}> {tag[0]}</span>}
                </div>
                {c.scene.map((s, k) => (
                  <div key={k} className="dock-them">
                    {s.speaker && <strong>{s.speaker.split(" ").slice(-1)[0]}: </strong>}
                    <Spoken text={s.text} />
                  </div>
                ))}
                {landed[i] && <div className="muted small cf-landed">{landed[i].join(" ")}</div>}
              </div>
            );
          })}
          {note && <p className="muted small">{note}</p>}
          <div ref={end} />
        </div>
      )}
      {view.log.length === 0 && !note && !t && (
        <p className="muted small">
          {minute !== "FT" ? "Turn to the officials, the other bench, the fans or the ball boys. Calm words are safe; heated ones can bring a warning, a card or the stands." : ""}
        </p>
      )}
    </div>
  );
}

/** The match screen window: your warnings and cards today, and what happened around the dugout. */
export function TouchRecord({ view }: { view: ConfrontView | null }) {
  if (!view) return <p className="muted small">…</p>;
  return (
    <div className="touch-record">
      <p className="small">
        <TouchStatus view={view} />
        {!view.banned && view.sent_off === null && !view.yellow && view.warnings === 0 && <span className="muted">Clean so far: no warnings, no cards.</span>}
      </p>
      {view.bans_left > 0 && (
        <p className="muted small">
          Still to serve after today: {view.bans_left} match{view.bans_left === 1 ? "" : "es"} in the stands.
        </p>
      )}
      {view.log.length === 0 && <p className="muted small">Nothing has happened around the dugout yet. Use Around you under the pitch.</p>}
      <ul className="feed">
        {[...view.log].reverse().map((c, i) => {
          const tag = SANCTION_TAG[c.sanction];
          return (
            <li key={i}>
              <span className="muted minute">{c.minute}'</span>
              <span>
                {TARGET_ICON[c.target]} {c.label}
                {tag && <span className={`tag cf-${tag[1]}`}> {tag[0]}</span>}
                {c.charge && <span className="tag cf-warn"> Charge likely</span>}
                <span className="muted small"> {c.scene.map((s) => (s.speaker ? `${s.speaker}: ${s.text}` : s.text)).join(" ")}</span>
              </span>
            </li>
          );
        })}
      </ul>
    </div>
  );
}
