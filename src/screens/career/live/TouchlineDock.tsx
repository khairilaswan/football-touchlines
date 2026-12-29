import { useEffect, useRef, useState } from "react";
import { api } from "../../../api";
import type { ConfrontView, Id, LiveSnapshot, Shout } from "../../../types";
import MatchTalk from "./MatchTalk";
import ShoutMeter from "./ShoutMeter";
import { SHOUTS, type TouchTab } from "./TouchlineDialog";
import { Spoken, VoiceBadge } from "./TeamTalk";
import { answers, sayLines, shoutTone } from "../../../voice/say";
import ChatFace from "../../../ui/ChatFace";
import { EntityLink } from "../../../ui/EntityCard";
import BenchChat from "./BenchChat";
import Confront, { AroundMeter, TouchStatus } from "./Confront";

/** What the manager bellows for each quick shout, so the players have words to answer. */
const SHOUT_WORDS: Record<Shout, string[]> = {
  encourage: ["Come on, lads! Heads up, keep going!", "We're still in this, believe it!", "Keep at it, it's coming!"],
  praise: ["That's it! Brilliant, keep doing that!", "Superb, lads, more of the same!", "Love it! Keep it going!"],
  demand_more: ["More! That's not good enough!", "Wake up out there! I want more!", "Come on! Step it up, now!"],
  fire_up: ["Get into them! Win every battle!", "Let's have them! Every fifty-fifty!", "Fight for it! Every ball!"],
  calm_down: ["Calm down! Keep your heads!", "Easy, settle down, keep the ball!", "Composure! No silly challenges!"],
  focus: ["Focus! Keep the shape!", "Concentrate! Switch on, all of you!", "Stay sharp, do your jobs!"],
  rage: ["What the hell is that?! Sort it out!", "Absolute disgrace! Wake up, now!", "I've had enough of this! Get it sorted!"],
};

/** One exchange on the touchline: what you shouted and who answered. */
interface Exchange {
  key: number;
  minute: string;
  you: string;
  to: string;
  landed: string;
  voice?: string;
  said: { speaker: string | null; text: string }[];
}

/**
 * The touchline, docked under the pitch: quick shouts, or say anything in
 * your own words to the team or one player, and hear them answer (in their
 * own words when the AI is connected). Changes and tactics open the full
 * touchline.
 */
export default function TouchlineDock({
  snapshot,
  side,
  atFrame,
  minute,
  disabled,
  benchDisabled = disabled,
  name,
  onOpen,
  onSnapshot,
  onSpeech,
  onLine,
  touch = null,
  onTouch,
}: {
  snapshot: LiveSnapshot;
  side: number;
  atFrame?: number;
  minute: string;
  disabled: boolean;
  /** The bench can be talked to at breaks too; only full time closes it. */
  benchDisabled?: boolean;
  name: (id: Id) => string;
  onOpen: (tab: TouchTab) => void;
  onSnapshot: (s: LiveSnapshot) => void;
  /** A player answered; show it by him on the pitch. */
  onSpeech: (speaker: string, text: string) => void;
  /** How the shout landed, for the reaction line. */
  onLine: (line: string) => void;
  /** The manager's touchline record today (warnings, cards, the stands). */
  touch?: ConfrontView | null;
  onTouch?: (v: ConfrontView) => void;
}) {
  const [to, setTo] = useState<Id | null>(null);
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [log, setLog] = useState<Exchange[]>([]);
  const [note, setNote] = useState<string | null>(null);
  const [view, setView] = useState<"touchline" | "bench" | "around" | "talk">("touchline");
  // Sent off or banned: no voice on the touchline (subs and tactics are phoned down).
  const stands = !!touch && (touch.banned || touch.sent_off !== null);
  const voiceOff = disabled || stands;
  const onPitch = snapshot.players.filter((p) => p.team === side && p.on_pitch);
  const end = useRef<HTMLDivElement>(null);
  useEffect(() => {
    end.current?.scrollIntoView({ block: "nearest" });
  }, [log.length]);
  useEffect(() => {
    if (to !== null && !onPitch.some((p) => p.id === to)) setTo(null);
  }, [onPitch, to]);

  async function shout(words: string, tone: Shout | null) {
    if (busy || voiceOff || !words.trim()) return;
    setBusy(true);
    setNote(null);
    const key = Date.now();
    const target = to;
    const pending: Exchange = { key, minute, you: words, to: target === null ? "Everyone" : name(target), landed: "", said: [] };
    setLog((l) => [...l.slice(-19), pending]);
    try {
      const r = await api.matchTalk("in_play", target, words, tone, true, [], atFrame);
      onSnapshot(r.snapshot);
      onLine(r.line);
      setLog((l) => l.map((x) => (x.key === key ? { ...x, landed: r.line, voice: r.voice, said: r.said } : x)));
      for (const s of r.said) if (s.speaker) onSpeech(s.speaker, s.text);
      // Your shout in your voice across the pitch, then whoever shouts back (briefly).
      sayLines("touchline", [{ who: { kind: "user" }, text: words, tone: shoutTone(r.tone) ?? "excited", short: true }, ...answers(r.said, 0)], "stadium");
      if (r.ai_note) setNote(r.ai_note);
    } catch (e) {
      setLog((l) => l.filter((x) => x.key !== key));
      setNote(String(e));
    } finally {
      setBusy(false);
    }
  }

  const pick = (s: Shout) => {
    const opts = SHOUT_WORDS[s];
    return opts[Math.floor(Math.random() * opts.length)];
  };

  const teamEffort = snapshot.instructions[side]?.advanced?.energy_effort ?? "standard";
  async function setTeamEffort(effort: "less" | "standard" | "more") {
    if (busy || disabled || effort === teamEffort) return;
    setBusy(true);
    setNote(null);
    try {
      const ins = snapshot.instructions[side];
      const next = { ...ins, advanced: { ...ins.advanced, energy_effort: effort } };
      const r = await api.matchCommand({ type: "instructions", instructions: next });
      onSnapshot(r.snapshot);
      const msg =
        effort === "more"
          ? "Energy effort: Push hard — players will burn bursts aggressively and overdraft on empty."
          : effort === "less"
            ? "Energy effort: Conserve — players will pace sprints and avoid overdrafting."
            : "Energy effort: Auto — players will budget bursts automatically.";
      setNote(msg);
      onLine(msg);
    } catch (e) {
      setNote(String(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="live-panel touchline-dock">
      <div className="dock-head">
        <div className="chip-group dock-tabs" role="tablist">
          <button role="tab" aria-selected={view === "touchline"} className={`chip small ${view === "touchline" ? "active" : ""}`} onClick={() => setView("touchline")}>
            Touchline
          </button>
          <button role="tab" aria-selected={view === "talk"} className={`chip small ${view === "talk" ? "active" : ""}`} onClick={() => setView("talk")} data-tip="Speak to players, staff, officials or supporters during play">
            Talk
          </button>
          <button role="tab" aria-selected={view === "bench"} className={`chip small ${view === "bench" ? "active" : ""}`} onClick={() => setView("bench")} data-tip="Talk to your staff and the substitutes on the bench">
            Bench
          </button>
          {touch && (
            <button
              role="tab"
              aria-selected={view === "around"}
              className={`chip small ${view === "around" ? "active" : ""}`}
              onClick={() => setView("around")}
              data-tip="The officials, the other bench, the fans and the ball boys. Heated words have consequences."
            >
              Around you
            </button>
          )}
          <TouchStatus view={touch} />
        </div>
        {view === "around" ? (
          <AroundMeter view={touch} nowMinute={snapshot.minute + snapshot.stoppage} />
        ) : (
          <ShoutMeter snapshot={snapshot} side={side} />
        )}
        <div className="row tight">
          <button className="secondary small" onClick={() => onOpen("subs")} disabled={disabled} data-tip="Make a substitution">
            Subs {snapshot.subs_used[side]}/{snapshot.max_subs}
          </button>
          <button className="secondary small" onClick={() => onOpen("shape")} disabled={disabled} data-tip="Drag players around, change the shape, roles and team instructions">
            Tactics
          </button>
          <button className="secondary small" onClick={() => onOpen("plan")} disabled={disabled} data-tip="Your assistant's suggestions and the match plan">
            Assistant{snapshot.suggestions?.[side]?.length ? ` (${snapshot.suggestions[side].length})` : ""}
          </button>
        </div>
      </div>
      <MatchTalk active={view === "talk"} snapshot={snapshot} atFrame={atFrame} disabled={disabled} onSnapshot={onSnapshot} onTouch={onTouch} onSpeech={onSpeech} />
      {view === "bench" && <BenchChat snapshot={snapshot} atFrame={atFrame} disabled={!!benchDisabled} onSnapshot={onSnapshot} />}
      {view === "around" && touch && onTouch && (
        <Confront
          view={touch}
          minute={minute}
          nowMinute={snapshot.minute + snapshot.stoppage}
          disabled={disabled}
          onView={onTouch}
          onSnapshot={onSnapshot}
          onLine={onLine}
        />
      )}
      {view === "touchline" && stands && (
        <p className="stands-note small">
          {touch?.banned ? "🎟️ You are serving a touchline ban and watching from the stands." : "🟥 You have been sent to the stands."} No shouts from here: your assistant runs the
          touchline. Subs and tactics are phoned down to the bench, and you can still ring your staff on the Bench tab.
        </p>
      )}
      {view === "touchline" && (
      <div className="dock-body">
        <div className="dock-shouts">
          {SHOUTS.map(([s, label, tip]) => (
            <button key={s} className="secondary small" disabled={voiceOff || busy} data-tip={`${tip}${to !== null ? ` Shouted at ${name(to)}.` : ""}`} onClick={() => shout(pick(s), s)}>
              {label}
            </button>
          ))}
          <span className="dock-effort" role="group" aria-label="Team energy effort">
            <span className="muted small">Effort:</span>
            {(
              [
                ["less", "Conserve", "Pace sprints, refill energy faster, and avoid overdrafting"],
                ["standard", "Auto", "Automatic burst budgeting: sprint on decisive plays, refill in lulls"],
                ["more", "Push hard", "Burn burst energy aggressively and overdraft on empty (heavy fitness & injury cost)"],
              ] as const
            ).map(([val, label, tip]) => (
              <button
                key={val}
                type="button"
                className={`chip small ${teamEffort === val ? "active" : ""}`}
                disabled={disabled || busy}
                data-tip={tip}
                onClick={() => setTeamEffort(val)}
              >
                {label}
              </button>
            ))}
          </span>
        </div>
        <form
          className="dock-say"
          onSubmit={(e) => {
            e.preventDefault();
            const w = text.trim();
            if (!w) return;
            setText("");
            shout(w, null);
          }}
        >
          <select value={to ?? ""} onChange={(e) => setTo(e.target.value ? Number(e.target.value) : null)} aria-label="Who to shout at" disabled={voiceOff}>
            <option value="">The team</option>
            {onPitch.map((p) => (
              <option key={p.id} value={p.id}>
                {p.number} {name(p.id)}
              </option>
            ))}
          </select>
          <input value={text} onChange={(e) => setText(e.target.value)} placeholder={to === null ? "Shout anything… e.g. “Push up, lads, press them!”" : `Shout at ${name(to).split(" ").slice(-1)[0]}…`} disabled={voiceOff} maxLength={200} aria-label="What you shout" />
          <button disabled={voiceOff || busy || !text.trim()}>{busy ? "…" : "Shout"}</button>
        </form>
      </div>
      )}
      {view === "touchline" && (log.length > 0 || note) && (
        <div className="dock-log" aria-live="polite">
          {log.slice(-4).map((x) => (
            <div key={x.key} className="dock-x">
              <div className="dock-you">
                <span className="muted minute">{x.minute}</span> <strong>You</strong>
                <span className="muted"> to {x.to}:</span> “{x.you}”{x.landed && <span className="muted small"> · {x.landed}</span>}
                {x.voice && <VoiceBadge voice={x.voice} />}
              </div>
              {x.said.length === 0 && <div className="dock-them muted small">…</div>}
              {x.said.map((s, i) => (
                <SaidLine key={i} speaker={s.speaker} text={s.text} id={onPitch.find((p) => name(p.id) === s.speaker)?.id ?? null} />
              ))}
            </div>
          ))}
          {note && <p className="muted small">{note}</p>}
          <div ref={end} />
        </div>
      )}
    </div>
  );
}

/** A player's answer from the pitch, with his face. */
function SaidLine({ speaker, text, id }: { speaker: string | null; text: string; id: Id | null }) {
  if (!speaker) {
    return (
      <div className="dock-them">
        <Spoken text={text} />
      </div>
    );
  }
  const short = speaker.split(" ").slice(-1)[0];
  return (
    <div className="dock-them dock-line">
      <ChatFace who={id === null ? null : { kind: "player", id }} name={speaker} size={22} reaction={id === null ? null : undefined} />
      <span className="face-body">
        <strong>{id === null ? short : <EntityLink kind="player" id={id}>{short}</EntityLink>}: </strong>
        <Spoken text={text} />
      </span>
    </div>
  );
}
