import { useEffect, useMemo, useState } from "react";
import { api } from "../api";
import type { PressAsk, PressGuest, PressInvitation, PressInvitations, Presser, Who } from "../types";
import ChatFace from "../ui/ChatFace";
import { matchingPeople, sameWho } from "./chatHelpers";
import "./pressFloor.css";

function Person({ person, chosen, busy, onChoose }: { person: PressInvitation; chosen: boolean; busy: boolean; onChoose: () => void }) {
  const { who, name, role, hint, why, no, interpreter } = person;
  return (
    <label className={`seat-option${chosen ? " is-chosen" : ""}${no ? " is-out" : ""}`}>
      <input type="radio" name="press-seat" checked={chosen} disabled={busy || !!no} onChange={onChoose} />
      <ChatFace who={who} name={name} size={32} reaction={null} link={false} />
      <span>
        <b>{name}</b>
        <small>
          {role} · {no ?? hint}
          {interpreter && !no && " · Needs an interpreter"}
        </small>
        {why && <small className="why">{why}</small>}
      </span>
    </label>
  );
}

/** Before a press conference starts: who comes along? Alone unless the player picks somebody. */
export function PressSeat({ talk, busy, onSit }: { talk: number; busy: boolean; onSit: (who: Who | null) => Promise<boolean> }) {
  const [list, setList] = useState<PressInvitations | null>(null);
  const [failed, setFailed] = useState(false);
  const [chosen, setChosen] = useState<PressInvitation | null>(null);
  const [typed, setTyped] = useState("");
  const [asked, setAsked] = useState(0);
  useEffect(() => {
    let live = true;
    api.pressGuests(talk).then(
      (next) => live && setList(next),
      () => live && setFailed(true),
    );
    return () => {
      live = false;
    };
  }, [talk, asked]);

  const { fits, others } = useMemo(() => {
    const people = list?.people ?? [];
    return { fits: people.filter((p) => p.why), others: people.filter((p) => !p.why) };
  }, [list]);
  const found = matchingPeople(others, typed);
  const option = (p: PressInvitation) => <Person key={`${p.who.kind}${"id" in p.who ? p.who.id : ""}`} person={p} busy={busy} chosen={!!chosen && sameWho(chosen.who, p.who)} onChoose={() => setChosen(p)} />;
  async function sit() {
    if (await onSit(chosen?.who ?? null)) return;
    // Whoever said no is out of the question now.
    setChosen(null);
    setAsked((n) => n + 1);
  }
  return (
    <section className="press-seat" aria-label="Who sits with you">
      <header>
        <strong>Who sits with you?</strong>
        <span className="small muted">The reporters will have a few questions for them, and you can hand them one of yours.</span>
      </header>
      {list?.asked_for && <p className="small seat-wish">The {list.asked_for} wants to hear from a player as well as from you today.</p>}
      <div className="seat-options" role="radiogroup" aria-label="Beside you">
        <label className={`seat-option${chosen ? "" : " is-chosen"}`}>
          <input type="radio" name="press-seat" checked={!chosen} disabled={busy} onChange={() => setChosen(null)} />
          <span className="nobody" aria-hidden="true" />
          <span>
            <b>Nobody</b>
            <small>You face the reporters alone</small>
          </span>
        </label>
        {fits.map(option)}
        {others.length > 0 && (
          <>
            <input type="search" value={typed} placeholder="Somebody else: search by name or position" aria-label="Search your players and staff" disabled={busy} onChange={(e) => setTyped(e.target.value)} />
            <div className="seat-others">
              {found.map(option)}
              {!found.length && <p className="small muted">Nobody at the club has that name.</p>}
            </div>
          </>
        )}
        {!list && !failed && <p className="small muted">Looking who is around…</p>}
        {failed && <p className="small muted">The list of your people can't be shown right now.</p>}
      </div>
      <button type="button" disabled={busy} onClick={() => void sit()}>
        {chosen ? `Start with ${chosen.name}` : "Start alone"}
      </button>
    </section>
  );
}

/** While a question is on the table: what whoever sits beside the manager can do about it. */
export function PressGuestBar({ presser, guest, busy, onAsk }: { presser: Presser; guest: PressGuest; busy: boolean; onAsk: (ask: PressAsk) => void }) {
  const q = presser.current;
  if (!q) return null;
  const rattled = guest.shaken && (
    <span className="tag bad" data-tip="The questions have got to them. Answer the next one yourself and they will be grateful.">
      Rattled
    </span>
  );
  return (
    <section className={`press-guest${q.to_guest ? " is-theirs" : ""}`} aria-label="Beside you">
      <span className="them">
        <ChatFace who={guest.who} name={guest.name} size={30} reaction={null} />
        <span className="who">
          <strong>{q.to_guest ? `This one is for ${guest.first}` : guest.name}</strong> {rattled}
          <small>{q.to_guest ? "Or answer in their place below" : `${guest.role}, beside you`}</small>
        </span>
      </span>
      <span className="acts">
        {q.to_guest ? (
          <button type="button" disabled={busy} onClick={() => onAsk("answer")}>
            Let {guest.first} answer
          </button>
        ) : (
          <>
            <button type="button" className="secondary small" disabled={busy} onClick={() => onAsk("answer")} data-tip="They answer in your place. With a question about your job, your tactics or your results that looks like dodging it.">
              You take this one
            </button>
            <button type="button" className="secondary small" disabled={busy || !!q.viewed} onClick={() => onAsk("view")} data-tip={q.viewed ? "They have said what they think." : "They say something first, and the answer is still yours to give."}>
              What do you think?
            </button>
          </>
        )}
      </span>
    </section>
  );
}
