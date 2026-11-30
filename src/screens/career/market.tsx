// Shared pieces for the transfer screens: money inputs, deal cards and the
// player dialog where talks start.
import { useEffect, useState } from "react";
import { api, label, money, niceDate } from "../../api";
import type { Deal, Id, MarketPlayer, MarketView, Offer, Prospect, Role, TalkKind, Terms } from "../../types";
import ChatDialog from "./ChatDialog";
import { ClubLink } from "../../ui/GameNav";

/** "1.5m", "250k", "£40,000" or "40000" as pounds; null when unreadable. */
export function parseMoney(text: string): number | null {
  const t = text.trim().toLowerCase().replace(/[£,\s]/g, "");
  const m = t.match(/^(\d+(?:\.\d+)?)([km]?)$/);
  if (!m) return null;
  const n = parseFloat(m[1]) * (m[2] === "m" ? 1e6 : m[2] === "k" ? 1e3 : 1);
  return Math.round(n);
}

export function MoneyInput({ value, onChange, label: text }: { value: string; onChange: (v: string) => void; label: string }) {
  const parsed = parseMoney(value);
  return (
    <label className="field">
      <span>{text}</span>
      <input value={value} onChange={(e) => onChange(e.target.value)} className={parsed === null && value !== "" ? "invalid" : ""} />
      <small className="muted">{parsed !== null ? money(parsed) : "e.g. 250k or 1.5m"}</small>
    </label>
  );
}

export function abilityText(p: MarketPlayer) {
  return p.ability_lo === p.ability_hi ? String(p.ability_lo) : `${p.ability_lo}–${p.ability_hi}`;
}

const ROLES: Role[] = ["star", "regular", "rotation", "backup", "prospect"];

export const stageText: Record<Deal["stage"], string> = {
  club_talks: "Talking fee",
  awaiting_user: "Bid for your player",
  personal_terms: "Contract talks",
  agreed: "Agreed",
  done: "Done",
  collapsed: "Off",
};

function seasonEnd(today: string) {
  const [y, m] = today.split("-").map(Number);
  return `${m >= 7 ? y + 1 : y}-06-30`;
}

/** The fee or loan offer form. */
function OfferForm({
  kind,
  start,
  today,
  onSubmit,
  submitText,
}: {
  kind: "fee" | "loan";
  start: Offer;
  today: string;
  onSubmit: (o: Offer) => void;
  submitText: string;
}) {
  const [fee, setFee] = useState(String(start.fee));
  const [parts, setParts] = useState(start.installments);
  const [sellOn, setSellOn] = useState(start.sell_on_pct);
  const [buyBack, setBuyBack] = useState(start.buy_back_fee ? String(start.buy_back_fee) : "");
  const [until, setUntil] = useState(start.loan_until ?? seasonEnd(today));
  const [wagePct, setWagePct] = useState(start.loan_wage_pct || 50);
  const [option, setOption] = useState(start.option_to_buy !== null ? String(start.option_to_buy) : "");
  const [mandatory, setMandatory] = useState(start.mandatory_buy ? String(start.mandatory_buy) : "");
  const f = parseMoney(fee);
  const o = option === "" ? null : parseMoney(option);
  const bb = buyBack === "" ? null : parseMoney(buyBack);
  const mb = mandatory === "" ? null : parseMoney(mandatory);
  const ok = f !== null && (option === "" || o !== null) && (buyBack === "" || bb !== null) && (mandatory === "" || mb !== null);
  return (
    <div className="offer-form">
      <div className="row wrap">
        <MoneyInput label={kind === "loan" ? "Loan fee" : "Transfer fee"} value={fee} onChange={setFee} />
        {kind === "fee" ? (
          <>
            <label className="field">
              <span>Paid in</span>
              <select value={parts} onChange={(e) => setParts(Number(e.target.value))}>
                <option value={1}>One payment</option>
                <option value={2}>Two yearly instalments</option>
                <option value={3}>Three yearly instalments</option>
              </select>
            </label>
            <label className="field">
              <span>Sell-on to them</span>
              <select value={sellOn} onChange={(e) => setSellOn(Number(e.target.value))}>
                {[0, 10, 15, 20, 25, 30].map((v) => (
                  <option key={v} value={v}>
                    {v === 0 ? "None" : `${v}%`}
                  </option>
                ))}
              </select>
            </label>
            <MoneyInput label="Buy-back clause (optional)" value={buyBack} onChange={setBuyBack} />
          </>
        ) : (
          <>
            <label className="field">
              <span>Until</span>
              <input type="date" value={until} onChange={(e) => setUntil(e.target.value)} />
            </label>
            <label className="field">
              <span>You pay {wagePct}% of wage</span>
              <input type="range" min={0} max={100} step={5} value={wagePct} onChange={(e) => setWagePct(Number(e.target.value))} />
            </label>
            <MoneyInput label="Option to buy (optional)" value={option} onChange={setOption} />
            <MoneyInput label="Obligation to buy (optional)" value={mandatory} onChange={setMandatory} />
          </>
        )}
      </div>
      <button
        disabled={!ok}
        onClick={() =>
          onSubmit({
            fee: f ?? 0,
            installments: kind === "fee" ? parts : 1,
            sell_on_pct: kind === "fee" ? sellOn : 0,
            buy_back_fee: kind === "fee" ? bb : null,
            loan_until: kind === "loan" ? until : null,
            loan_wage_pct: kind === "loan" ? wagePct : 0,
            option_to_buy: kind === "loan" ? o : null,
            mandatory_buy: kind === "loan" ? mb : null,
          })
        }
      >
        {submitText}
      </button>
    </div>
  );
}

/** The contract form, filled with what the agent asks for. */
export function TermsForm({ demand, onSubmit, submitText }: { demand: Terms; onSubmit: (t: Terms) => void; submitText: string }) {
  const [wage, setWage] = useState(String(demand.wage_weekly));
  const [years, setYears] = useState(demand.years);
  const [bonus, setBonus] = useState(String(demand.signing_bonus));
  const [clause, setClause] = useState(demand.release_clause !== null ? String(demand.release_clause) : "");
  const [relClause, setRelClause] = useState(demand.relegation_release ? String(demand.relegation_release) : "");
  const [appBonus, setAppBonus] = useState(String(demand.appearance_bonus ?? 0));
  const [goalBonus, setGoalBonus] = useState(String(demand.goal_bonus ?? 0));
  const [role, setRole] = useState<Role>(demand.role);
  useEffect(() => {
    setWage(String(demand.wage_weekly));
    setBonus(String(demand.signing_bonus));
    setYears(demand.years);
    setRole(demand.role);
    setRelClause(demand.relegation_release ? String(demand.relegation_release) : "");
    setAppBonus(String(demand.appearance_bonus ?? 0));
    setGoalBonus(String(demand.goal_bonus ?? 0));
  }, [demand]);
  const w = parseMoney(wage);
  const b = parseMoney(bonus);
  const c = clause === "" ? null : parseMoney(clause);
  const rc = relClause === "" ? null : parseMoney(relClause);
  const ab = parseMoney(appBonus) ?? 0;
  const gb = parseMoney(goalBonus) ?? 0;
  const ok = w !== null && b !== null && (clause === "" || c !== null) && (relClause === "" || rc !== null);
  return (
    <div className="offer-form">
      <p className="small muted">
        The agent asks for {money(demand.wage_weekly)}/wk for {demand.years} years, a {money(demand.signing_bonus)} signing bonus
        {demand.release_clause !== null ? `, and a release clause of ${money(demand.release_clause)}` : ""}. They expect a{" "}
        {label(demand.role).toLowerCase()} role.
      </p>
      <div className="row wrap">
        <MoneyInput label="Wage per week" value={wage} onChange={setWage} />
        <label className="field">
          <span>Years</span>
          <select value={years} onChange={(e) => setYears(Number(e.target.value))}>
            {[1, 2, 3, 4, 5].map((y) => (
              <option key={y} value={y}>
                {y}
              </option>
            ))}
          </select>
        </label>
        <MoneyInput label="Signing bonus" value={bonus} onChange={setBonus} />
        <MoneyInput label="Release clause (optional)" value={clause} onChange={setClause} />
        <MoneyInput label="Relegation release (optional)" value={relClause} onChange={setRelClause} />
        <MoneyInput label="Appearance bonus" value={appBonus} onChange={setAppBonus} />
        <MoneyInput label="Goal bonus" value={goalBonus} onChange={setGoalBonus} />
        <label className="field">
          <span>Promised role</span>
          <select value={role} onChange={(e) => setRole(e.target.value as Role)}>
            {ROLES.map((r) => (
              <option key={r} value={r}>
                {label(r)}
              </option>
            ))}
          </select>
        </label>
      </div>
      <button
        disabled={!ok}
        onClick={() =>
          onSubmit({
            wage_weekly: w ?? 0,
            years,
            signing_bonus: b ?? 0,
            release_clause: c,
            relegation_release: rc,
            appearance_bonus: ab,
            goal_bonus: gb,
            role,
          })
        }
      >
        {submitText}
      </button>
    </div>
  );
}

/** One deal with the actions its stage allows. */
export function DealCard({
  deal,
  today,
  onView,
  onPlayer,
}: {
  deal: Deal;
  today: string;
  onView: (v: MarketView) => void;
  onPlayer?: (id: Id) => void;
}) {
  const [error, setError] = useState<string | null>(null);
  const [counterFee, setCounterFee] = useState("");
  const [revising, setRevising] = useState(false);
  const [calling, setCalling] = useState(false);
  const run = async (task: () => Promise<MarketView>) => {
    setError(null);
    try {
      onView(await task());
      setRevising(false);
    } catch (e) {
      setError(String(e));
    }
  };
  const open = deal.stage !== "done" && deal.stage !== "collapsed";
  const kindText = deal.kind === "loan" ? "Loan" : deal.kind === "free" ? "Free transfer" : deal.kind === "pre_contract" ? "Pre-contract" : "Transfer";
  const price = deal.kind === "loan" ? `${deal.offer.loan_wage_pct}% of wage${deal.offer.fee ? `, ${money(deal.offer.fee)} fee` : ""}` : money(deal.offer.fee);
  return (
    <div className={`deal-card ${deal.stage} ${deal.incoming ? "incoming" : ""}`}>
      <div className="spread">
        <div>
          <button className="link" data-ctx-player={deal.player_id} data-ctx-label={deal.player_name} onClick={() => onPlayer?.(deal.player_id)}>
            <strong>{deal.player_name}</strong>
          </button>{" "}
          <span className="muted small">
            {deal.player ? `${deal.player.position}, ${deal.player.age}` : ""} · <ClubLink id={deal.from} name={deal.from_name} /> → <ClubLink id={deal.to} name={deal.to_name} />
          </span>
        </div>
        <span className={`tag ${deal.stage === "collapsed" ? "bad" : deal.stage === "done" || deal.stage === "agreed" ? "good" : "warn"}`}>
          {stageText[deal.stage]}
        </span>
      </div>
      <div className="small">
        {kindText}
        {deal.kind !== "free" && deal.kind !== "pre_contract" && <> · {price}</>}
        {deal.offer.installments > 1 && <> in {deal.offer.installments} instalments</>}
        {deal.offer.sell_on_pct > 0 && <> · {deal.offer.sell_on_pct}% sell-on</>}
        {deal.offer.buy_back_fee ? <> · {money(deal.offer.buy_back_fee)} buy-back</> : null}
        {deal.offer.option_to_buy ? <> · {money(deal.offer.option_to_buy)} buy option</> : null}
        {deal.offer.mandatory_buy ? <> · {money(deal.offer.mandatory_buy)} obligation to buy</> : null}
        {deal.stage === "agreed" && deal.completes && <> · completes {niceDate(deal.completes, false)}</>}
      </div>
      {deal.note && <p className="small note">{deal.note}</p>}
      {error && <p className="error small">{error}</p>}

      {open && deal.stage === "club_talks" && !deal.incoming && (
        <div className="row wrap tight">
          {deal.counter && (
            <button onClick={() => run(() => api.acceptCounter(deal.id))}>
              Accept {deal.kind === "loan" ? "their terms" : money(deal.counter.fee)}
            </button>
          )}
          <button className="secondary" onClick={() => setRevising((r) => !r)}>
            New offer
          </button>
          <button className="secondary" onClick={() => run(() => api.withdrawDeal(deal.id))}>
            Walk away
          </button>
        </div>
      )}
      {revising && (
        <OfferForm
          kind={deal.kind === "loan" ? "loan" : "fee"}
          start={deal.counter ?? deal.offer}
          today={today}
          submitText="Send offer"
          onSubmit={(o) => run(() => api.reviseOffer(deal.id, o))}
        />
      )}
      {open && deal.stage === "personal_terms" && !deal.incoming && deal.demand && (
        <>
          {deal.kind === "loan" ? (
            <button onClick={() => run(() => api.offerTerms(deal.id, deal.demand!))}>Confirm the loan</button>
          ) : (
            <>
              {deal.agent_fee > 0 && <p className="small muted">Agent's fee on signing: {money(deal.agent_fee)}.</p>}
              <TermsForm
                key={JSON.stringify(deal.demand)}
                demand={deal.demand}
                submitText="Offer contract"
                onSubmit={(t) => run(() => api.offerTerms(deal.id, t))}
              />
            </>
          )}
          <div className="row wrap tight">
            {deal.kind !== "loan" && (
              <button className="secondary" onClick={() => setCalling(true)}>
                Call his agent
              </button>
            )}
            <button className="secondary" onClick={() => run(() => api.withdrawDeal(deal.id))}>
              Walk away
            </button>
          </div>
        </>
      )}
      {calling && (
        <ChatDialog
          kind={{ kind: "agent", player: deal.player_id }}
          onClose={(changed) => {
            setCalling(false);
            if (changed) run(() => api.marketView());
          }}
        />
      )}
      {open && deal.stage === "awaiting_user" && (
        <div className="row wrap tight">
          <button onClick={() => run(() => api.answerBid(deal.id, "accept", null))}>Accept</button>
          <button className="secondary" onClick={() => run(() => api.answerBid(deal.id, "reject", null))}>
            Reject
          </button>
          {deal.kind !== "loan" && (
            <>
              <input placeholder="Your price" value={counterFee} onChange={(e) => setCounterFee(e.target.value)} className="short" />
              <button
                className="secondary"
                disabled={parseMoney(counterFee) === null}
                onClick={() => run(() => api.answerBid(deal.id, "counter", parseMoney(counterFee)))}
              >
                Ask for {parseMoney(counterFee) !== null ? money(parseMoney(counterFee)!) : "more"}
              </button>
            </>
          )}
        </div>
      )}
    </div>
  );
}

/** A player from the market: what is known, and how to start talks. */
export function ProspectDialog({
  playerId,
  today,
  deals,
  onClose,
  onView,
  onDetails,
}: {
  playerId: Id;
  today: string;
  deals?: Deal[];
  onClose: () => void;
  onView: (v: MarketView) => void;
  onDetails: (id: Id) => void;
}) {
  const [p, setP] = useState<Prospect | null>(null);
  const [own, setOwn] = useState<Deal[]>([]);
  useEffect(() => {
    if (!deals) api.marketView().then((v) => setOwn(v.deals));
  }, [deals]);
  const allDeals = deals ?? own;
  const [mode, setMode] = useState<"fee" | "loan" | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const load = () => api.prospect(playerId).then(setP).catch((e) => setError(String(e)));
  useEffect(() => {
    load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [playerId]);

  const live = allDeals.filter((d) => d.player_id === playerId && d.stage !== "done" && d.stage !== "collapsed");
  const act = async (task: () => Promise<unknown>, done?: string) => {
    setError(null);
    try {
      await task();
      if (done) setNote(done);
      await load();
    } catch (e) {
      setError(String(e));
    }
  };
  const offer = async (o: Offer, loan: boolean) => {
    setError(null);
    try {
      const v = await api.makeOffer(playerId, loan, o);
      setOwn(v.deals);
      onView(v);
      setMode(null);
      await load();
    } catch (e) {
      setError(String(e));
    }
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal wide" onClick={(e) => e.stopPropagation()}>
        <button className="close" onClick={onClose} aria-label="Close">
          ×
        </button>
        {!p ? (
          <p className="muted">{error ?? "Loading…"}</p>
        ) : (
          <>
            <h2>{p.player.name}</h2>
            <p className="muted">
              {p.player.position} · age {p.player.age} · <ClubLink id={p.player.club_id} name={p.player.club} />
              {p.player.tier ? ` (tier ${p.player.tier})` : ""} ·{" "}
              <button className="link" onClick={() => onDetails(playerId)}>
                full profile
              </button>
            </p>
            <dl className="facts">
              <dt>Ability</dt>
              <dd>
                {abilityText(p.player)}
                {p.player.ability_lo !== p.player.ability_hi && <span className="muted small"> (scouting estimate)</span>}
              </dd>
              <dt>Potential</dt>
              <dd>{p.player.potential ? `${p.player.potential[0]}–${p.player.potential[1]}` : "Unknown until scouted"}</dd>
              <dt>Value</dt>
              <dd>{money(p.player.value)}</dd>
              <dt>Contract</dt>
              <dd>{p.player.contract_expires ? `${money(p.player.wage)}/wk until ${niceDate(p.player.contract_expires)}` : "None"}</dd>
              {p.loan && (
                <>
                  <dt>Loan</dt>
                  <dd>
                    Until {niceDate(p.loan.until)}, {p.loan.wage_pct}% of wage
                    {p.loan.option_to_buy !== null && `, option to buy ${money(p.loan.option_to_buy)}`}
                  </dd>
                </>
              )}
            </dl>

            {!p.own && (
              <div className="row wrap tight">
                <button className="secondary" onClick={() => act(() => api.toggleShortlist(playerId))}>
                  {p.player.shortlisted ? "Remove from shortlist" : "Add to shortlist"}
                </button>
                {!p.player.potential && (
                  <button
                    className="secondary"
                    disabled={p.scout_ready !== null}
                    onClick={() => act(() => api.scoutPlayer(playerId), "A scout is on it.")}
                  >
                    {p.scout_ready ? `Report due ${niceDate(p.scout_ready, false)}` : "Scout him"}
                  </button>
                )}
              </div>
            )}

            {p.enquiry && (
              <section>
                <h3>The market</h3>
                <p className="small">
                  {p.enquiry.reason}{" "}
                  {p.enquiry.kind === "permanent" && <>Asking price about {money(p.enquiry.asking_price)}. </>}
                  {p.enquiry.release_clause !== null && <>Release clause {money(p.enquiry.release_clause)}. </>}
                  {p.enquiry.interest_note} Expected wage about {money(p.enquiry.expected_wage)}/wk.
                </p>
                <p className="small muted">{p.enquiry.window_note}</p>
                {live.length === 0 && p.enquiry.available && p.enquiry.interested && (
                  <div className="row wrap tight">
                    {p.enquiry.kind === "free" || p.enquiry.kind === "pre_contract" ? (
                      <button onClick={() => offer({ fee: 0, installments: 1, sell_on_pct: 0, loan_until: null, loan_wage_pct: 0, option_to_buy: null }, false)}>
                        Open contract talks
                      </button>
                    ) : (
                      <button onClick={() => setMode(mode === "fee" ? null : "fee")}>Make an offer</button>
                    )}
                    {p.enquiry.loan_available && (
                      <button className="secondary" onClick={() => setMode(mode === "loan" ? null : "loan")}>
                        Ask for a loan
                      </button>
                    )}
                  </div>
                )}
                {mode && (
                  <OfferForm
                    kind={mode}
                    today={today}
                    start={{
                      fee: mode === "fee" ? Math.round((p.enquiry.asking_price * 0.85) / 1000) * 1000 : 0,
                      installments: 1,
                      sell_on_pct: 0,
                      loan_until: null,
                      loan_wage_pct: 50,
                      option_to_buy: null,
                    }}
                    submitText="Send offer"
                    onSubmit={(o) => offer(o, mode === "loan")}
                  />
                )}
              </section>
            )}
            {p.enquiry_error && <p className="small muted">{p.enquiry_error}</p>}

            {live.map((d) => (
              <DealCard
                key={d.id}
                deal={d}
                today={today}
                onView={(v) => {
                  setOwn(v.deals);
                  onView(v);
                  load();
                }}
              />
            ))}

            {p.own ? (
              <OwnPlayer p={p} today={today} onDone={load} onError={setError} onNote={setNote} />
            ) : (
              <ExternalTalk p={p} onDone={load} />
            )}
            {note && <p className="small good">{note}</p>}
            {error && <p className="error small">{error}</p>}
          </>
        )}
      </div>
    </div>
  );
}

/** Talk / approach options for players at other clubs or free agents (U1.4). */
function ExternalTalk({ p, onDone }: { p: Prospect; onDone: () => void }) {
  const [chat, setChat] = useState<TalkKind | null>(null);
  return (
    <section>
      <h3>Approach &amp; Talk</h3>
      <div className="row wrap tight">
        <button className="secondary" onClick={() => setChat({ kind: "player", player: p.player.id })}>
          Talk to him
        </button>
        <button className="secondary" onClick={() => setChat({ kind: "agent", player: p.player.id })}>
          Call his agent
        </button>
        {p.player.age <= 19 && (
          <button className="secondary" onClick={() => setChat({ kind: "guardian", player: p.player.id })}>
            Talk to his parents
          </button>
        )}
      </div>
      {chat && (
        <ChatDialog
          kind={chat}
          onClose={(changed) => {
            setChat(null);
            if (changed) onDone();
          }}
        />
      )}
    </section>
  );
}

/** Contract and listing actions for one of the player's own squad. */
function OwnPlayer({
  p,
  onDone,
  onError,
  onNote,
}: {
  p: Prospect;
  today: string;
  onDone: () => void;
  onError: (e: string) => void;
  onNote: (n: string) => void;
}) {
  const [renewing, setRenewing] = useState(false);
  const [demand, setDemand] = useState<Terms | null>(p.renewal);
  useEffect(() => setDemand(p.renewal), [p.renewal]);
  const [confirmRelease, setConfirmRelease] = useState(false);
  const [chat, setChat] = useState<TalkKind | null>(null);
  const act = async (task: () => Promise<unknown>, done: string) => {
    try {
      await task();
      onNote(done);
      onDone();
    } catch (e) {
      onError(String(e));
    }
  };
  if (p.loan) {
    return (
      <section>
        <h3>On loan here</h3>
        {p.loan.option_to_buy !== null ? (
          <button onClick={() => act(() => api.exerciseOption(p.player.id), "He has joined permanently.")}>
            Take up the option ({money(p.loan.option_to_buy)})
          </button>
        ) : (
          <p className="small muted">The loan has no option to buy.</p>
        )}
      </section>
    );
  }
  return (
    <section>
      <h3>Talk</h3>
      <div className="row wrap tight">
        <button className="secondary" onClick={() => setChat({ kind: "player", player: p.player.id })}>
          Talk to him
        </button>
        <button className="secondary" onClick={() => setChat({ kind: "agent", player: p.player.id })}>
          Call his agent
        </button>
        {p.player.age <= 19 && (
          <button className="secondary" onClick={() => setChat({ kind: "guardian", player: p.player.id })}>
            Talk to his parents
          </button>
        )}
      </div>
      {chat && (
        <ChatDialog
          kind={chat}
          onClose={(changed) => {
            setChat(null);
            if (changed) onDone();
          }}
        />
      )}
      <h3>Contract</h3>
      <div className="row wrap tight">
        <button onClick={() => setRenewing((r) => !r)} disabled={!demand}>
          Offer a new contract
        </button>
        <button
          className="secondary"
          onClick={() => act(() => api.setListing(p.player.id, !p.player.listed, p.player.loan_listed), p.player.listed ? "Taken off the transfer list." : "Transfer listed.")}
        >
          {p.player.listed ? "Remove from transfer list" : "Transfer list"}
        </button>
        <button
          className="secondary"
          onClick={() => act(() => api.setListing(p.player.id, p.player.listed, !p.player.loan_listed), p.player.loan_listed ? "Taken off the loan list." : "Loan listed.")}
        >
          {p.player.loan_listed ? "Remove from loan list" : "Loan list"}
        </button>
        <button className="secondary danger" onClick={() => setConfirmRelease(true)}>
          Release
        </button>
      </div>
      {confirmRelease && (
        <p className="small">
          Releasing him pays half of what is left on his contract.{" "}
          <button className="danger" onClick={() => act(() => api.releasePlayer(p.player.id), "He has been released.")}>
            Release him
          </button>{" "}
          <button className="secondary" onClick={() => setConfirmRelease(false)}>
            Keep him
          </button>
        </p>
      )}
      {renewing && demand && (
        <TermsForm
          demand={demand}
          submitText="Offer contract"
          onSubmit={async (t) => {
            try {
              const r = await api.offerRenewal(p.player.id, t);
              onNote(r.message);
              if (r.demand) setDemand(r.demand);
              if (r.accepted || !r.demand) setRenewing(false);
              onDone();
            } catch (e) {
              onError(String(e));
            }
          }}
        />
      )}
    </section>
  );
}
