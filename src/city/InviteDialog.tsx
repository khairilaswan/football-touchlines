import { useEffect, useRef, useState } from "react";
import { whoKey, type AgendaView, type Who } from "../agenda/types";
import ChatFace from "../ui/ChatFace";
import Modal from "../ui/Modal";
import { cityApi } from "./api";
import { Sign, signs } from "./signs";
import type { Answer, Contact, InviteForm, Venue } from "./types";

interface Props {
  /** The place the player was looking at. */
  venue?: Venue;
  /** The diary after an answer. */
  onView: (view: AgendaView) => void;
  onClose: () => void;
}

/** Step one: who. People the player knows, or anybody by name or club. */
function People({ onPick }: { onPick: (c: Contact) => void }) {
  const [text, setText] = useState(""),
    [found, setFound] = useState<Contact[]>(),
    [failed, setFailed] = useState<string>();
  useEffect(() => {
    let live = true;
    const wait = setTimeout(
      () =>
        cityApi
          .contacts(text)
          .then((c) => live && (setFound(c), setFailed(undefined)))
          .catch((e) => live && setFailed(String(e))),
      text ? 250 : 0,
    );
    return () => {
      live = false;
      clearTimeout(wait);
    };
  }, [text]);
  const groups = [...new Set(found?.map((c) => c.group))];
  return (
    <>
      <input autoFocus value={text} onChange={(e) => setText(e.target.value)} placeholder="Search a name or a club" aria-label="Search a name or a club" />
      <p className="small muted">Your own people nearly always come. Somebody from another club needs to know you, or a friend who introduces you.</p>
      {failed && <p className="error">{failed}</p>}
      <div className="invite-people">
        {groups.map((g) => (
          <section key={g} aria-label={g}>
            <h4>{g}</h4>
            {found!
              .filter((c) => c.group === g)
              .map((c) => (
                <button type="button" key={whoKey(c.who)} onClick={() => onPick(c)}>
                  <span>{c.name}</span>
                  <small>{c.role}</small>
                </button>
              ))}
          </section>
        ))}
        {!found && !failed && <p className="small muted">Loading…</p>}
        {found?.length === 0 && <p className="small muted">{text.trim().length < 3 ? "Type at least three letters to search other clubs." : "Nobody by that name."}</p>}
      </div>
    </>
  );
}

/** Pick somebody, a place and a time, and get an answer at once. */
export default function InviteDialog({ venue: first, onView, onClose }: Props) {
  const [who, setWho] = useState<Who>(),
    [venue, setVenue] = useState<Venue | null>(first ?? null),
    [town, setTown] = useState<{ club: number | null }>(),
    [form, setForm] = useState<InviteForm>(),
    [date, setDate] = useState<string>(),
    [time, setTime] = useState<{ minute: number | null }>(),
    [answer, setAnswer] = useState<Answer>(),
    [failed, setFailed] = useState<string>(),
    [busy, setBusy] = useState(false);
  const stage = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!who) return;
    let live = true;
    cityApi
      .form(who, venue, town?.club ?? null, town?.club === null)
      .then((f) => live && (setForm(f), setFailed(undefined)))
      .catch((e) => live && setFailed(String(e)));
    return () => {
      live = false;
    };
  }, [who, venue, town]);
  useEffect(() => stage.current?.focus(), [answer, !form]);

  // Keep the day and time that were picked for as long as they are possible.
  const open = form?.days.filter((d) => !d.why) ?? [];
  const day = open.find((d) => d.date === date) ?? open[0];
  const free = day?.times.filter((t) => !t.why) ?? [];
  const at = free.find((t) => time && t.minute === time.minute) ?? free[free.length - 1];

  const act = async (task: () => Promise<void>) => {
    setBusy(true);
    setFailed(undefined);
    try {
      await task();
    } catch (e) {
      setFailed(String(e));
    }
    setBusy(false);
  };
  const send = () =>
    act(async () => {
      const r = await cityApi.ask({ who: who!, venue: form!.venue, club: form!.club, date: day.date, minute: at.minute });
      onView(r.view);
      setAnswer(r.answer);
    });
  const reply = (yes: boolean) =>
    act(async () => {
      const r = await cityApi.answer(answer!.invitation!, yes);
      onView(r.view);
      setAnswer({ reply: yes ? "yes" : "no", text: r.message, invitation: null });
    });
  const restart = () => {
    setWho(undefined);
    setTown(undefined);
    setForm(undefined);
    setAnswer(undefined);
    setFailed(undefined);
  };

  return (
    <Modal title={answer ? "Their answer" : who ? "Where and when?" : "Who do you want to meet?"} onClose={onClose} className="invite">
      <div ref={stage} tabIndex={-1} className="invite-stage">
        {!who && (
          <People
            onPick={(c) => {
              setFailed(undefined);
              setWho(c.who);
            }}
          />
        )}
        {who && !form && !failed && <p className="small muted">Loading…</p>}
        {form && (
          <header className="invite-who">
            <ChatFace who={form.who} name={form.name} size={40} reaction={null} link={false} />
            <span>
              <strong>{form.name}</strong>
              <small>{form.role}</small>
            </span>
            {!answer && (
              <button type="button" className="secondary small" onClick={restart}>
                Somebody else
              </button>
            )}
          </header>
        )}
        {form && !answer && (
          <>
            <fieldset className="invite-places">
              <legend>Where</legend>
              {form.venues.map((v) => (
                <button type="button" key={v.venue} aria-pressed={v.venue === form.venue} onClick={() => setVenue(v.venue)}>
                  <Sign path={signs[v.venue]} size={18} />
                  <span>
                    {v.title}
                    <small>{v.note}</small>
                  </span>
                </button>
              ))}
            </fieldset>
            {form.towns.length > 1 && (
              <fieldset className="invite-places">
                <legend>Which town</legend>
                {form.towns.map((t) => (
                  <button type="button" key={t.club ?? 0} aria-pressed={t.club === form.club} onClick={() => setTown({ club: t.club })}>
                    <span>
                      {t.name}
                      <small>{t.note}</small>
                    </span>
                  </button>
                ))}
              </fieldset>
            )}
            <fieldset className="invite-chips">
              <legend>When</legend>
              {form.days.map((d) => (
                <button type="button" key={d.date} aria-pressed={d === day} disabled={!!d.why} title={d.why ?? undefined} onClick={() => setDate(d.date)}>
                  {d.label}
                </button>
              ))}
            </fieldset>
            {day ? (
              <fieldset className="invite-chips">
                <legend>What time</legend>
                {day.times.map((t) => (
                  <button
                    type="button"
                    key={t.label}
                    aria-pressed={t === at}
                    disabled={!!t.why}
                    title={t.why ?? undefined}
                    onClick={() => {
                      setDate(day.date);
                      setTime({ minute: t.minute });
                    }}
                  >
                    {t.label}
                  </button>
                ))}
              </fieldset>
            ) : (
              <p className="small">There is no free evening in the next week. {form.days[form.days.length - 1]?.why}</p>
            )}
            <div className={"invite-chance chance-" + form.chance}>
              <span className="invite-bars" aria-hidden="true">
                {[0, 1, 2, 3].map((i) => (
                  <i key={i} className={i <= form.chance ? "on" : ""} />
                ))}
              </span>
              <p>
                <strong>{form.chance_text}</strong> to say yes. {form.reasons.join(" ")}
              </p>
            </div>
            {form.blocked && <p className="small city-blocked">{form.blocked}</p>}
            <button type="button" className="invite-send" disabled={busy || !at || !!form.blocked} onClick={send}>
              Send the invitation
            </button>
          </>
        )}
        {answer && (
          <div className={"invite-answer answer-" + answer.reply} role="status">
            <p>{answer.text}</p>
            <div>
              {answer.reply === "other" && answer.invitation !== null ? (
                <>
                  <button type="button" disabled={busy} onClick={() => reply(true)}>
                    That works
                  </button>
                  <button type="button" className="secondary" disabled={busy} onClick={() => reply(false)}>
                    No, thank you
                  </button>
                </>
              ) : (
                <>
                  <button type="button" onClick={onClose}>
                    Done
                  </button>
                  {answer.reply === "no" && (
                    <button type="button" className="secondary" onClick={restart}>
                      Invite somebody else
                    </button>
                  )}
                </>
              )}
            </div>
          </div>
        )}
        {failed && <p className="error">{failed}</p>}
      </div>
    </Modal>
  );
}
