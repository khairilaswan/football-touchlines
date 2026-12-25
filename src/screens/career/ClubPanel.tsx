import { useEffect, useState } from "react";
import { CountUp } from "../../ui/motion";
import { api, money, ordinal } from "../../api";
import type { CareerHeader, FinanceView, Id, Ledger } from "../../types";
import { recruitApi } from "../../recruitment/api";
import type { ClubPage } from "../../recruitment/types";
import Tabs from "../../ui/Tabs";
import CommercialPanel from "./CommercialPanel";
import Visuals from "../../analytics/Visuals";
import { usePrefs } from "../../ui/prefs";
import { V4ClubBroadcastHeader } from "../../ui/V4EntityHeaders";

const LINES: [keyof Ledger, string, boolean][] = [
  ["gate", "Ticket sales", true],
  ["tv", "TV money", true],
  ["sponsorship", "Sponsorship", true],
  ["commercial", "Shop and hospitality", true],
  ["prize", "Prize money", true],
  ["owner_funding", "Owner investment", true],
  ["transfers_in", "Players sold", true],
  ["fines", "Player fines", true],
  ["player_wages", "Player wages", false],
  ["staff_wages", "Staff wages", false],
  ["transfers_out", "Players bought", false],
  ["fees_and_bonuses", "Bonuses, agents and settlements", false],
  ["academy", "Youth academy", false],
  ["scouting", "Scouting", false],
  ["facilities", "Facilities", false],
  ["loans", "Loan interest and fees", false],
  ["ffp_fines", "Financial rules fines", false],
  ["tax", "Corporation tax", false],
];

function LedgerTable({ season, last }: { season: Ledger; last: Ledger | null }) {
  const val = (l: Ledger, k: keyof Ledger) => l[k] ?? 0;
  const total = (l: Ledger) => LINES.reduce((s, [k, , inc]) => s + (inc ? val(l, k) : -val(l, k)), 0);
  const seasonPrincipal = season.loan_principal ?? 0;
  const lastPrincipal = last?.loan_principal ?? 0;
  const showPrincipal = seasonPrincipal > 0 || lastPrincipal > 0;
  return (
    <table>
      <thead>
        <tr>
          <th></th>
          <th className="num">This season</th>
          {last && <th className="num">Last season</th>}
        </tr>
      </thead>
      <tbody>
        {LINES.map(([k, label, inc]) => (
          <tr key={k}>
            <td>{label}</td>
            <td className={`num ${inc ? "" : "negative"}`}>{inc ? money(val(season, k)) : money(-val(season, k))}</td>
            {last && <td className={`num muted`}>{inc ? money(val(last, k)) : money(-val(last, k))}</td>}
          </tr>
        ))}
        <tr className="total">
          <td>Net</td>
          <td className={`num ${total(season) < 0 ? "negative" : ""}`}>{money(total(season))}</td>
          {last && <td className="num muted">{money(total(last))}</td>}
        </tr>
        {showPrincipal && (
          <tr>
            <td className="muted">Loan principal repaid (cash flow)</td>
            <td className="num muted">{money(-seasonPrincipal)}</td>
            {last && <td className="num muted">{money(-lastPrincipal)}</td>}
          </tr>
        )}
      </tbody>
    </table>
  );
}

export default function ClubPanel({ refresh, header, onChange }: { refresh: number; header: CareerHeader; onChange: () => void }) {
  const [prefs] = usePrefs();
  const isV4 = prefs.uiVersion === "v4";
  const [f, setF] = useState<FinanceView | null>(null);
  const [clubPage, setClubPage] = useState<ClubPage | null>(null);
  const [captainId, setCaptainId] = useState<Id | null>(null);
  const [price, setPrice] = useState("");
  const [wage, setWage] = useState("");
  const [amount, setAmount] = useState("");
  const [transfer, setTransfer] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const [section, setSection] = useState<"overview" | "sponsors" | "staff">("overview");

  useEffect(() => {
    setError(null);
    setNote(null);
    setAmount("");
  }, [header.club_id]);

  useEffect(() => {
    let live = true;
    api.finances().then((v) => {
      if (!live) return;
      setF(v);
      setPrice(String(v.ticket_price));
      setWage(String(v.wage_budget_weekly));
      setTransfer(String(v.transfer_budget));
    });
    return () => {
      live = false;
    };
  }, [refresh, header.club_id]);

  useEffect(() => {
    if (!isV4) return;
    let live = true;
    recruitApi
      .clubPage(header.club_id)
      .then((res) => live && setClubPage(res))
      .catch(() => live && setClubPage(null));
    api
      .tacticView()
      .then((t) => live && setCaptainId(t.tactic?.takers?.captain ?? null))
      .catch(() => live && setCaptainId(null));
    return () => {
      live = false;
    };
  }, [isV4, header.club_id, refresh]);

  async function act(task: () => Promise<FinanceView>, done: string): Promise<boolean> {
    setError(null);
    setNote(null);
    try {
      const v = await task();
      setF(v);
      setNote(done);
      onChange();
      return true;
    } catch (e) {
      setError(String(e));
      return false;
    }
  }

  if (!f) return <p className="muted">Loading…</p>;
  const owner = header.seat.owner;
  const hiring = (owner || !!header.seat.director) && !header.seat.manager;
  const digits = (s: string) => s.replace(/[^0-9]/g, "");

  return (
    <>
      {isV4 && clubPage ? (
        <div className="beh-page-wrap">
          <V4ClubBroadcastHeader
            page={clubPage}
            preferredCaptainId={captainId}
            actions={
              (note || error) ? (
                <>
                  {note && <span className="tag good">{note}</span>}
                  {error && <span className="error">{error}</span>}
                </>
              ) : undefined
            }
          />
        </div>
      ) : (
        <header className="page-head spread">
          <h1>{owner ? "Club and money" : "Club"}</h1>
          {note && <span className="muted">{note}</span>}
          {error && <span className="error">{error}</span>}
        </header>
      )}
      <Tabs header
        tabs={[
          ["overview", "Overview", undefined, "Money, stadium, the board and the accounts"],
          ["sponsors", "Sponsors", header.sponsor_offers || undefined, "Sponsorship deals and offers"],
          ["staff", "Commercial staff", undefined, "The people who find sponsors and run the shop"],
        ]}
        value={section}
        onChange={setSection}
      />
      {section !== "overview" && (
        <CommercialPanel key={`${section}-${header.club_id}`} clubId={header.club_id} refresh={refresh} section={section} onChange={onChange} />
      )}
      {section === "overview" && (
      <>
      <div className="cards">
        <section className="card">
          <h3>Money</h3>
          <p className={`big ${f.balance < 0 ? "negative" : ""}`}><CountUp value={f.balance} format={money} /></p>
          <dl>
            <dt>Wage bill</dt>
            <dd>
              {money(f.player_wages_weekly + f.staff_wages_weekly)} / wk
            </dd>
            <dt>Wage budget</dt>
            <dd>{money(f.wage_budget_weekly)} / wk</dd>
            {(f.commercial_wages_weekly ?? 0) > 0 && (
              <>
                <dt>Commercial staff</dt>
                <dd>{money(f.commercial_wages_weekly ?? 0)} / wk</dd>
              </>
            )}
            <dt>Transfer budget</dt>
            <dd>{money(f.transfer_budget)}</dd>
          </dl>
        </section>
        <section className="card">
          <h3>Stadium</h3>
          <p className="big">{f.stadium}</p>
          <dl>
            <dt>Capacity</dt>
            <dd>{f.capacity.toLocaleString()}</dd>
            <dt>Ticket price</dt>
            <dd>
              £{f.ticket_price} <small className="muted">(usual for the division £{f.normal_ticket_price})</small>
            </dd>
          </dl>
        </section>
        <section className="card">
          <h3>Board</h3>
          <p className="big">{Math.round(f.board_confidence)} / 100</p>
          <p className="muted small">Expected finish: {ordinal(f.expected_position)}</p>
          {f.manager && (
            <dl>
              <dt>Manager</dt>
              <dd>{f.manager.name}</dd>
              <dt>Style</dt>
              <dd>
                {f.manager.formation}, {f.manager.style}
              </dd>
            </dl>
          )}
          {!f.manager && header.seat.manager && <p className="muted small">You are the manager.</p>}
        </section>
      </div>

      {owner && (
        <section className="card owner-actions">
          <h3>Owner's decisions</h3>
          <div className="action">
            <label>
              Ticket price (£)
              <input value={price} inputMode="numeric" onChange={(e) => setPrice(digits(e.target.value))} />
            </label>
            <button className="secondary" onClick={() => act(() => api.setTicketPrice(Number(price)), "Ticket price updated.")}>
              Set price
            </button>
            <small className="muted">Higher prices earn more per fan but fewer people come.</small>
          </div>
          <div className="action">
            <label>
              Weekly wage budget (£)
              <input value={wage} inputMode="numeric" onChange={(e) => setWage(digits(e.target.value))} />
            </label>
            <button className="secondary" onClick={() => act(() => api.setWageBudget(Number(wage)), "Wage budget updated.")}>
              Set budget
            </button>
            <small className="muted">New signings and new contracts must fit inside it.</small>
          </div>
          <div className="action">
            <label>
              Transfer budget (£)
              <input value={transfer} inputMode="numeric" onChange={(e) => setTransfer(digits(e.target.value))} />
            </label>
            <button className="secondary" onClick={() => act(() => api.setTransferBudget(Number(transfer)), "Transfer budget updated.")}>
              Set budget
            </button>
            <small className="muted">Fees, signing bonuses and agents' fees come out of it.</small>
          </div>
          <div className="action">
            <label>
              Invest from your own wealth (£)
              <input value={amount} inputMode="numeric" placeholder="1000000" onChange={(e) => setAmount(digits(e.target.value))} />
            </label>
            <button
              className="secondary"
              disabled={!amount}
              onClick={() => act(() => api.invest(Number(amount)), `Invested ${money(Number(amount))}.`).then((ok) => ok && setAmount(""))}
            >
              Invest
            </button>
            <small className="muted">
              {f.owner_name}, personal wealth {money(f.owner_wealth)}
            </small>
          </div>
        </section>
      )}

      {hiring && f.available_managers.length > 0 && (
        <section>
          <h3>Managers available</h3>
          <table>
            <thead>
              <tr>
                <th>Name</th>
                <th className="num">Age</th>
                <th className="num">Reputation</th>
                <th>Formation</th>
                <th>Style</th>
                <th></th>
              </tr>
            </thead>
            <tbody>
              {f.available_managers.map((m) => (
                <tr key={m.id}>
                  <td>{m.name}</td>
                  <td className="num">{m.age}</td>
                  <td className="num">{m.reputation}</td>
                  <td>{m.formation}</td>
                  <td>{m.style}</td>
                  <td>
                    <button className="secondary small" onClick={() => act(() => api.hireManager(m.id), `${m.name} is the new manager.`)}>
                      Appoint
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </section>
      )}

      <Visuals page="finances" refresh={`${refresh}-${f.balance}-${f.wage_budget_weekly}`} />
      <h3>Income and spending</h3>
      <LedgerTable season={f.season} last={f.last_season} />
      </>
      )}
    </>
  );
}
