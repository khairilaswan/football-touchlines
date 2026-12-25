import { useEffect, useState, type ReactNode } from "react";
import { api, money, niceDate } from "../../api";
import type { Bonus, CommercialAction, CommercialStaffView, CommercialView, SlotView, SponsorOfferView } from "../../officeTypes";
import Face from "../../components/Face";
import Modal from "../../ui/Modal";

const SIZE: Record<string, string> = { local: "Local", regional: "Regional", national: "National", global: "Global" };
const BONUS: Record<string, string> = { title: "League title", promotion: "Promotion", cup_win: "Cup win", top_half: "Top-half finish", survival: "Staying up" };

function bonusText(b: Bonus[]) {
  return b.length === 0 ? "No bonuses" : b.map((x) => `${BONUS[x.kind]} ${money(x.amount)}`).join(" · ");
}

function SkillBar({ value, label }: { value: number; label: string }) {
  const cls = value >= 65 ? "high" : value >= 40 ? "mid" : "low";
  return (
    <div className="bar">
      <span className="muted small">{label}</span>
      <span className="track">
        <span className={`fill ${cls}`} style={{ width: `${value}%` }} />
      </span>
      <span className="num small">{value}</span>
    </div>
  );
}

/** Club > Sponsors and Club > Commercial staff. */
export default function CommercialPanel({
  clubId,
  refresh,
  section,
  onChange,
}: {
  clubId?: number;
  refresh: number;
  section: "sponsors" | "staff";
  onChange: () => void;
}) {
  const [v, setV] = useState<CommercialView | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [counter, setCounter] = useState<SponsorOfferView | null>(null);
  const [percent, setPercent] = useState(10);

  useEffect(() => {
    setNote(null);
    setError(null);
    setCounter(null);
  }, [clubId]);

  useEffect(() => {
    let live = true;
    api
      .commercialView()
      .then((next) => live && setV(next))
      .catch((e) => live && setError(String(e)));
    return () => {
      live = false;
    };
  }, [refresh, clubId]);

  async function act(action: CommercialAction) {
    setError(null);
    setNote(null);
    try {
      const r = await api.commercialAction(action);
      setV(r.view);
      setNote(r.message);
      onChange();
    } catch (e) {
      setError(String(e));
    }
  }

  if (!v) return error ? <p className="error">{error}</p> : <p className="muted">Loading…</p>;
  const can = v.can_manage;

  return (
    <>
      {(note || error) && <p className={error ? "error" : "office-note"}>{error ?? note}</p>}
      {!can && <p className="muted small">The board runs the commercial side: it signs sponsors and staffs the department. You can see everything here.</p>}

      {section === "sponsors" ? (
        <>
          <p className="muted small">
            Every company in the game, which clubs they sponsor and how big they are:{" "}
            <button className="link" onClick={() => window.dispatchEvent(new CustomEvent("fsw-go", { detail: "companies" }))}>
              World &gt; Companies
            </button>
            .
          </p>
          <div className="cards">
            <section className="card" data-tip="What all six slots would bring in a year at a typical price">
              <h3>Sponsorship value</h3>
              <p className="big">{money(v.pot)} / yr</p>
              <p className="muted small">Bigger crowds, a higher division and good form raise it.</p>
            </section>
            <section className="card">
              <h3>This week</h3>
              <dl>
                <dt>Sponsors</dt>
                <dd>{money(v.weekly_sponsorship)}</dd>
                <dt data-tip="Shirts, hospitality and the rest; the marketing manager lifts it">Shop and hospitality</dt>
                <dd>{money(v.weekly_shop)}</dd>
                <dt>Department wages</dt>
                <dd className="negative">{money(-v.weekly_wages)}</dd>
              </dl>
            </section>
          </div>
          <div className="slot-grid">
            {v.slots.map((s) => (
              <SlotCard key={s.slot} s={s} can={can} onAct={act} onCounter={setCounter} />
            ))}
          </div>
          {v.bonuses.length > 0 && (
            <>
              <h3>Bonuses paid</h3>
              <table>
                <tbody>
                  {v.bonuses.map((b, i) => (
                    <tr key={i}>
                      <td>
                        {b.year}–{String((b.year + 1) % 100).padStart(2, "0")}
                      </td>
                      <td>{b.sponsor}</td>
                      <td>{BONUS[b.kind]}</td>
                      <td className="num">{money(b.amount)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </>
          )}
          {v.past.length > 0 && (
            <>
              <h3>Past deals</h3>
              <table>
                <tbody>
                  {v.past.map((d) => (
                    <tr key={d.id}>
                      <td>{d.slot_title}</td>
                      <td>{d.sponsor}</td>
                      <td className="small muted">
                        {niceDate(d.starts)} – {niceDate(d.ends)}
                      </td>
                      <td className="num">{money(d.annual)} / yr</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </>
          )}
        </>
      ) : (
        <StaffSection v={v} can={can} onAct={act} />
      )}

      {counter && (
        <Modal
          title={`Ask ${counter.sponsor} for more`}
          onClose={() => setCounter(null)}
          footer={
            <>
              <button className="secondary" onClick={() => setCounter(null)}>
                Cancel
              </button>
              <button
                onClick={() => {
                  act({ kind: "counter", offer_id: counter.id, percent });
                  setCounter(null);
                }}
              >
                Ask for {money(Math.round((counter.annual * (100 + percent)) / 100))} a year
              </button>
            </>
          }
        >
          <p className="small">
            They offer {money(counter.annual)} a year. A good commercial director makes a yes more likely. Ask for too much and they may walk away; you can ask
            only once.
          </p>
          <label>
            Ask for {percent}% more
            <input type="range" min={5} max={50} step={5} value={percent} onChange={(e) => setPercent(Number(e.target.value))} />
          </label>
        </Modal>
      )}
    </>
  );
}

function SlotCard({ s, can, onAct, onCounter }: { s: SlotView; can: boolean; onAct: (a: CommercialAction) => void; onCounter: (o: SponsorOfferView) => void }) {
  return (
    <section className={`card sponsor-slot ${s.needs_sponsor ? "needs" : ""}`}>
      <div className="spread row tight">
        <h3>{s.title}</h3>
        <span className="muted small" data-tip="A typical deal for this slot at your club">
          typical {money(s.typical)} / yr
        </span>
      </div>
      {s.current ? (
        <div className="deal-line">
          <strong>{s.current.sponsor}</strong>{" "}
          <span className="tag">
            {SIZE[s.current.size]} · {s.current.industry}
          </span>
          <div className="small">
            {money(s.current.annual)} a year until {niceDate(s.current.ends)}
          </div>
          <div className="small muted">{s.note ?? bonusText(s.current.bonuses)}</div>
        </div>
      ) : (
        <p className="negative small">No sponsor. This slot earns nothing.</p>
      )}
      {s.next && (
        <p className="small">
          Signed next: <strong>{s.next.sponsor}</strong>, {money(s.next.annual)} a year from {niceDate(s.next.starts, false)}.
        </p>
      )}
      {s.offers.length > 0 && (
        <div className="offers">
          <h4>Offers</h4>
          {s.offers.map((o) => {
            const vs = o.typical > 0 ? Math.round((o.annual / o.typical - 1) * 100) : 0;
            return (
              <div key={o.id} className="offer">
                <div className="spread row tight">
                  <strong>{o.sponsor}</strong>
                  <span className={`small ${vs >= 0 ? "" : "negative"}`} data-tip="Against a typical deal for this slot">
                    {vs >= 0 ? "+" : ""}
                    {vs}%
                  </span>
                </div>
                <div className="small">
                  {money(o.annual)} a year for {o.years} season{o.years === 1 ? "" : "s"} · <span className="muted">{SIZE[o.size]} {o.industry.toLowerCase()}</span>
                </div>
                <div className="small muted">{bonusText(o.bonuses)}</div>
                <div className="small muted">
                  {o.note} Lapses {niceDate(o.expires, false)}.
                </div>
                {can && (
                  <div className="row tight">
                    <button className="small" onClick={() => onAct({ kind: "accept", offer_id: o.id })}>
                      Accept
                    </button>
                    <button className="secondary small" disabled={o.countered} onClick={() => onCounter(o)} data-tip={o.countered ? "You already asked once" : "Ask for more money"}>
                      Ask for more
                    </button>
                    <button className="secondary small" onClick={() => onAct({ kind: "reject", offer_id: o.id })}>
                      Decline
                    </button>
                  </div>
                )}
              </div>
            );
          })}
        </div>
      )}
      {s.needs_sponsor && s.offers.length === 0 && <p className="muted small">Your partnerships manager is looking. Offers arrive on Mondays.</p>}
    </section>
  );
}

function Person({ s, v, children }: { s: CommercialStaffView; v: CommercialView; children?: ReactNode }) {
  const role = v.roles.find(([r]) => r === s.role);
  return (
    <section className="card staff-card">
      <div className="row tight">
        <Face look={s.appearance} size={52} shirt="#3a4a5a" />
        <div>
          <strong>{s.name}</strong>
          <div className="small muted">
            {s.role_title}, {s.age}
          </div>
        </div>
      </div>
      <SkillBar value={s.negotiation} label="Negotiation" />
      <SkillBar value={s.network} label="Network" />
      <SkillBar value={s.marketing} label="Marketing" />
      <p className="small muted" data-tip={role?.[2]}>
        Key skill: {role?.[1]} · {money(s.wage_weekly)} / wk{s.contract_until ? ` · until ${niceDate(s.contract_until, true)}` : ""}
      </p>
      {children}
    </section>
  );
}

function StaffSection({ v, can, onAct }: { v: CommercialView; can: boolean; onAct: (a: CommercialAction) => void }) {
  const [confirm, setConfirm] = useState<CommercialStaffView | null>(null);
  return (
    <>
      <h3>The department</h3>
      <ul className="plain small muted">
        {v.roles.map(([r, skill, what]) => (
          <li key={r}>
            <strong>{r === "commercial_director" ? "Commercial director" : r === "partnerships_manager" ? "Partnerships manager" : "Marketing manager"}</strong> ({skill}):{" "}
            {what}
          </li>
        ))}
      </ul>
      <div className="cards">
        {v.staff.map((s) => (
          <Person key={s.id} s={s} v={v}>
            {can && (
              <div className="row tight">
                <button className="secondary small" onClick={() => onAct({ kind: "extend", staff_id: s.id })} data-tip="Two more years at a tenth more pay">
                  Extend contract
                </button>
                <button className="secondary small" onClick={() => setConfirm(s)}>
                  Dismiss
                </button>
              </div>
            )}
          </Person>
        ))}
        {v.vacancies.map((r) => (
          <section key={r} className="card staff-card vacant">
            <strong>{r}</strong>
            <p className="negative small">Vacant. Hire someone below.</p>
          </section>
        ))}
      </div>
      <h3>Looking for work</h3>
      <p className="muted small">New people come on the market on the first of each month. Hiring needs the job to be empty.</p>
      <table>
        <thead>
          <tr>
            <th>Name</th>
            <th>Job</th>
            <th className="num">Age</th>
            <th className="num">Negotiation</th>
            <th className="num">Network</th>
            <th className="num">Marketing</th>
            <th className="num">Wage</th>
            <th></th>
          </tr>
        </thead>
        <tbody>
          {v.candidates.map((c) => (
            <tr key={c.id}>
              <td>{c.name}</td>
              <td>{c.role_title}</td>
              <td className="num">{c.age}</td>
              <td className={`num ${c.role === "commercial_director" ? "strong" : ""}`}>{c.negotiation}</td>
              <td className={`num ${c.role === "partnerships_manager" ? "strong" : ""}`}>{c.network}</td>
              <td className={`num ${c.role === "marketing_manager" ? "strong" : ""}`}>{c.marketing}</td>
              <td className="num">{money(c.wage_weekly)}</td>
              <td>
                {can && (
                  <button className="secondary small" disabled={!v.vacancies.includes(c.role_title)} onClick={() => onAct({ kind: "hire", candidate_id: c.id })}>
                    Hire
                  </button>
                )}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      {confirm && (
        <Modal
          title={`Dismiss ${confirm.name}?`}
          onClose={() => setConfirm(null)}
          footer={
            <>
              <button className="secondary" onClick={() => setConfirm(null)}>
                Keep
              </button>
              <button
                onClick={() => {
                  onAct({ kind: "dismiss", staff_id: confirm.id });
                  setConfirm(null);
                }}
              >
                Dismiss
              </button>
            </>
          }
        >
          <p>They are paid up to three months' wages, or what is left of the contract if less. The job stays empty until you hire someone.</p>
        </Modal>
      )}
    </>
  );
}
