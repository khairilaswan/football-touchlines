import type { AgendaView, Cadence, Preset, Routine, RoutineCard, Slot, Topic } from "./types";
import { SLOTS, SLOT_TITLE } from "./types";

const DAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

type Often = Cadence["every"];
const OFTEN: [Often, string, string][] = [
  ["weekly", "Every week", "On the same day each week"],
  ["fortnightly", "Every 2 weeks", "On the same day every other week"],
  ["monthly", "Monthly", "The first weekday of the month without a match"],
  ["pre_match", "Before matches", "The day before each of your matches"],
];

/**
 * The routine screen: ready-made sets at the top, then one card per routine
 * with a switch and a few clear choices. Every change rebooks the next four
 * weeks at once and the card says in one sentence what will happen.
 */
export default function RoutineSetup({ view, onSet, onPreset }: { view: AgendaView; onSet: (r: Routine) => void; onPreset: (p: Preset) => void }) {
  return (
    <section className="card routine-setup">
      <p className="small muted">
        Routines put regular meetings and visits in your diary, four weeks ahead. Before each one the game reminds you: the evening before in your inbox, and Continue stops
        before it starts. Go yourself, or let someone hold it and you get a report of what happened.
      </p>
      <h3>Quick set-up</h3>
      <div className="routine-presets">
        {view.presets.map(([p, label, tip]) => (
          <button key={p} className="routine-preset" onClick={() => onPreset(p)}>
            <strong>{label}</strong>
            <span className="small">{tip}</span>
          </button>
        ))}
      </div>
      <h3>Your routines</h3>
      <div className="routine-cards">
        {view.routine_cards.map((c) => (
          <Card key={c.routine.kind} card={c} onSet={onSet} />
        ))}
      </div>
    </section>
  );
}

function Card({ card, onSet }: { card: RoutineCard; onSet: (r: Routine) => void }) {
  const r = card.routine;
  const set = (patch: Partial<Routine>) => onSet({ ...r, ...patch });
  const weekday = r.cadence.every === "weekly" || r.cadence.every === "fortnightly" ? r.cadence.weekday : null;
  const setOften = (o: Often) => {
    const day = weekday ?? 0;
    const cadence: Cadence = o === "weekly" || o === "fortnightly" ? { every: o, weekday: day } : { every: o };
    set({ cadence });
  };
  return (
    <article className={`routine-card ${r.on ? "" : "off"}`}>
      <header>
        <h4>{card.title}</h4>
        <label className="switch" data-tip={r.on ? "Switch off: future ones are taken out of the diary" : "Switch on: the next four weeks are booked"}>
          <input type="checkbox" checked={r.on} onChange={(e) => set({ on: e.target.checked })} aria-label={`${card.title} on`} />
          {r.on ? "On" : "Off"}
        </label>
      </header>
      <p className="small muted">{card.blurb}</p>
      <div className="routine-body">
        <div className="routine-row">
          <span>How often</span>
          <div className="chips">
            {OFTEN.map(([o, label, tip]) => (
              <button key={o} className={`chip ${r.cadence.every === o ? "on" : ""}`} onClick={() => setOften(o)} data-tip={tip}>
                {label}
              </button>
            ))}
          </div>
        </div>
        {weekday !== null && (
          <div className="routine-row">
            <span>Day</span>
            <div className="chips">
              {DAYS.map((d, i) => (
                <button key={d} className={`chip ${weekday === i ? "on" : ""}`} onClick={() => set({ cadence: { every: r.cadence.every as "weekly" | "fortnightly", weekday: i } })}>
                  {d}
                </button>
              ))}
            </div>
          </div>
        )}
        <div className="routine-row">
          <span>Time</span>
          <div className="chips">
            {SLOTS.map((s: Slot) => (
              <button key={s} className={`chip ${r.slot === s ? "on" : ""}`} onClick={() => set({ slot: s })} data-tip={s === "morning" ? "10:00" : s === "afternoon" ? "14:00" : "19:00"}>
                {SLOT_TITLE[s]}
              </button>
            ))}
          </div>
        </div>
        {card.meeting && (
          <div className="routine-row">
            <span>If you can't go</span>
            <div className="chips">
              <button className={`chip ${r.auto ? "on" : ""}`} onClick={() => set({ auto: true })} data-tip="They run it with a weaker effect than you would, and send you a report">
                {card.chair ?? "Someone"} holds it
              </button>
              <button className={`chip ${!r.auto ? "on" : ""}`} onClick={() => set({ auto: false })} data-tip="Nobody runs it for you. Skip it and the people there are put out.">
                It is missed
              </button>
            </div>
          </div>
        )}
        {card.meeting && r.auto && card.topics.length > 1 && (
          <div className="routine-row">
            <span>They raise</span>
            <select value={r.topic ?? ""} onChange={(e) => set({ topic: (e.target.value || null) as Topic | null })}>
              <option value="">Whatever fits at the time</option>
              {card.topics.map(([t, label, tip]) => (
                <option key={t} value={t} title={tip}>
                  {label}
                </option>
              ))}
            </select>
          </div>
        )}
        <p className="routine-summary">{card.summary}</p>
        <div className="routine-next">{card.next.length > 0 ? `Next: ${card.next.join(" · ")}` : "Nothing booked in the next four weeks (no free slot, or nobody to invite)."}</div>
      </div>
    </article>
  );
}
