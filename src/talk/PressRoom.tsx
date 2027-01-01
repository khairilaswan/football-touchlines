import type { Headline, Presser, PressStyle } from "../types";
import ChatFace, { fromWarmth } from "../ui/ChatFace";
import { EntityLink } from "../ui/EntityCard";

export const STYLE: Record<PressStyle, [string, string]> = {
  hostile: ["Hostile", "Sceptical of you. Expect pointed questions."],
  probing: ["Probing", "Dogged. Dodge a question and they will come back to it."],
  fair: ["Fair", "Measured and professional."],
  friendly: ["Friendly", "On good terms with you and the club."],
  tabloid: ["Tabloid", "Chasing a headline. Bold lines end up on the back page."],
};

export const ANGLE: Record<string, string> = {
  result: "Results",
  fixture: "Next match",
  rivalry: "Rivalry",
  table: "The table",
  tactics: "Tactics",
  transfers: "Transfers",
  player: "Players",
  injuries: "Injuries",
  dressing_room: "Dressing room",
  discipline: "Discipline",
  board: "The board",
  future: "Your future",
  fans: "The fans",
  callback: "Your old quotes",
  human: "Personal",
};

/** The reporters in the room, who is asking, and how each feels about you. */
export function PressRoom({
  presser,
  open,
  hands,
  onPickReporter,
  busy,
}: {
  presser: Presser;
  open: boolean;
  /** Whose hands are up now. */
  hands: number[];
  onPickReporter?: (idx: number) => void;
  busy?: boolean;
}) {
  const asking = open && !presser.seating ? presser.current?.by : undefined;
  return (
    <section className="press-room">
      <h4>In the press room</h4>
      <p className="small muted">{presser.occasion}. Reporters follow up when you dodge and remember old quotes. After each answer you choose who asks next.</p>
      {presser.guest && (
        <p className="small">
          Beside you: <b>{presser.guest.name}</b> <span className="muted">· {presser.guest.role}</span>
        </p>
      )}
      <ul className="plain reporters">
        {presser.reporters.map((r, i) => (
          <li key={r.id} className={`reporter style-${r.style} ${i === asking ? "asking" : hands.includes(i) ? "hand-up" : ""}`}>
            <ChatFace who={{ kind: "journalist", id: r.id }} name={r.name} size={34} reaction={fromWarmth(r.warmth)} />
            <span className="who">
              <strong>
                <EntityLink kind="journalist" id={r.id}>
                  {r.name}
                </EntityLink>
              </strong>
              <span className="small muted">
                {r.outlet} · {r.medium}
              </span>
              <span className="tags">
                <span className={`tag style-${r.style}`} data-tip={STYLE[r.style][1]}>
                  {STYLE[r.style][0]}
                </span>
                <span className="tag" data-tip="What they want to talk about">
                  {ANGLE[r.angle] ?? r.angle}
                </span>
              </span>
            </span>
            <span className="reporter-act">
              <span className="warmth" data-tip={`How they feel about you today: ${r.warmth >= 3 ? "warm" : r.warmth <= -3 ? "cold" : "neutral"}`}>
                {i === asking ? (
                  <span role="img" aria-label="Asking now">
                    🎤
                  </span>
                ) : hands.includes(i) ? (
                  <span className="hand" role="img" aria-label="Hand up">
                    ✋
                  </span>
                ) : r.warmth >= 3 ? (
                  "🙂"
                ) : r.warmth <= -3 ? (
                  "😠"
                ) : (
                  "😐"
                )}
              </span>
              {open && onPickReporter && presser.hands?.includes(i) && (
                <button
                  type="button"
                  className="secondary small call-on-btn"
                  disabled={busy}
                  onClick={() => onPickReporter(i)}
                  data-tip="The next question is theirs. There is not time for everybody, and whoever is passed over again and again takes it badly."
                >
                  Call on
                </button>
              )}
            </span>
          </li>
        ))}
      </ul>
      <OnRecord presser={presser} />
    </section>
  );
}

/** What the manager has said today that the papers will hold him to. */
export function OnRecord({ presser }: { presser: Presser }) {
  return (
    <>
      {presser.caught_out > 0 && <p className="small warn-text">You contradicted yourself {presser.caught_out === 1 ? "once" : `${presser.caught_out} times`}. The papers will enjoy that.</p>}
      {presser.stances.length > 0 && (
        <>
          <h4>On the record today</h4>
          <ul className="plain small on-record">
            {presser.stances.map(([k, s, q], i) => (
              <li key={i}>
                <span className={`tag ${s > 0 ? "good" : "bad"}`}>{stanceLabel(k, s)}</span> <span className="muted">“{q.length > 80 ? `${q.slice(0, 80)}…` : q}”</span>
              </li>
            ))}
          </ul>
        </>
      )}
    </>
  );
}

function stanceLabel(key: string, s: number): string {
  const k = key.split(":")[0];
  const up = s > 0;
  switch (k) {
    case "ambition":
      return up ? "Aiming high" : "Playing it down";
    case "player":
      return up ? "Backed a player" : "Criticised a player";
    case "squad":
      return up ? "Backed the squad" : "Criticised the squad";
    case "sell":
      return up ? "Open to a sale" : "Not for sale";
    case "transfers":
      return up ? "More signings" : "Business done";
    case "future":
      return up ? "Committed" : "Options open";
    default:
      return key;
  }
}

/** Tomorrow's papers, after the conference. */
export function PressHeadlines({ presser }: { presser: Presser }) {
  if (presser.headlines.length === 0) return null;
  return (
    <div className="headlines">
      <div className="headlines-head">
        <h4>Tomorrow's papers</h4>
        <span className="small muted">Published to your News feed · Reporters remember these quotes</span>
      </div>
      <div className="papers">
        {presser.headlines.map((h: Headline, i) => (
          <article key={i} className={`paper tone-${h.tone}`}>
            <header>
              <span className="masthead">{h.outlet}</span>
              <span className="small muted">{h.medium}</span>
            </header>
            <h3>{h.text}</h3>
            {h.quote && <p className="paper-quote">“{h.quote.length > 120 ? `${h.quote.slice(0, 120)}…` : h.quote}”{h.by && ` ${h.by}`}</p>}
            {h.by_ai && (
              <span className="ai-mark" title="Worded by the AI">
                AI
              </span>
            )}
          </article>
        ))}
      </div>
    </div>
  );
}
