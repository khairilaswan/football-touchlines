// Shared pieces for the transfer screens: money inputs, deal cards, and the
// docked-aware Transfer Room dialog where talks & collaborative bidding happen.
import { useEffect, useState } from "react";
import { api, money, niceDate } from "../../api";
import type {
  Deal,
  Id,
  MarketPlayer,
  MarketView,
  Offer,
  OfferDraft,
  ParentClause,
  Prospect,
  SuggestedOffer,
  TalkKind,
} from "../../types";
import ChatDialog from "./ChatDialog";
import NegotiationDialog from "../../comms/NegotiationDialog";
import { commsApi } from "../../comms/api";
import { ClubLink, useGameNav } from "../../ui/GameNav";

/** "1.5m", "250k", "£40,000" or "40000" as pounds; null when unreadable. */
export function parseMoney(text: string): number | null {
  const t = text.trim().toLowerCase().replace(/[£,\s]/g, "");
  const m = t.match(/^(\d+(?:\.\d+)?)([km]?)$/);
  if (!m) return null;
  const n = parseFloat(m[1]) * (m[2] === "m" ? 1e6 : m[2] === "k" ? 1e3 : 1);
  return Math.round(n);
}

/** Formats pounds as clean editable shorthand ("123m", "25.5m", "500k", "0"). */
function formatMoneyShort(n: number): string {
  if (!Number.isFinite(n) || n <= 0) return "0";
  if (n >= 1e6) {
    const m = n / 1e6;
    return Number.isInteger(m) ? `${m}m` : `${parseFloat(m.toFixed(2))}m`;
  }
  if (n >= 1e3) {
    const k = n / 1e3;
    return Number.isInteger(k) ? `${k}k` : `${parseFloat(k.toFixed(1))}k`;
  }
  return String(Math.round(n));
}

function roundNiceFee(n: number): number {
  if (n >= 10e6) return Math.round(n / 500_000) * 500_000;
  if (n >= 1e6) return Math.round(n / 100_000) * 100_000;
  if (n >= 100_000) return Math.round(n / 10_000) * 10_000;
  return Math.round(n / 1_000) * 1_000;
}

function stepForFee(reference: number): number {
  if (reference >= 50e6) return 2_500_000;
  if (reference >= 10e6) return 1_000_000;
  if (reference >= 1e6) return 250_000;
  return 50_000;
}

function formatWindowLine(raw: string): string {
  // Replace raw ISO date (YYYY-MM-DD) with friendly date when present.
  return raw.replace(/\b(\d{4}-\d{2}-\d{2})\b/g, (iso) => niceDate(iso, false));
}

export function MoneyInput({
  value,
  onChange,
  label: text,
  tip,
}: {
  value: string;
  onChange: (v: string) => void;
  label: string;
  tip?: string;
}) {
  const parsed = parseMoney(value);
  return (
    <label className="field" data-tip={tip}>
      <span>{text}</span>
      <input value={value} onChange={(e) => onChange(e.target.value)} className={parsed === null && value !== "" ? "invalid" : ""} />
      <small className="muted">{parsed !== null ? money(parsed) : "e.g. 250k or 1.5m"}</small>
    </label>
  );
}

export function abilityText(p: MarketPlayer) {
  return p.ability_lo === p.ability_hi ? String(p.ability_lo) : `${p.ability_lo}–${p.ability_hi}`;
}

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

/** The fee or loan offer form, with shorthand inputs, steppers, presets, and live draft sync. */
function OfferForm({
  kind,
  start,
  today,
  askingPrice,
  releaseClause,
  transferBudget,
  playerWage,
  externalOffer,
  onDraftChange,
  onSubmit,
  onCancel,
  submitText,
}: {
  kind: "fee" | "loan";
  start: Offer;
  today: string;
  askingPrice?: number;
  releaseClause?: number | null;
  transferBudget?: number;
  playerWage?: number;
  externalOffer?: { nonce: number; offer: Offer } | null;
  onDraftChange?: (d: OfferDraft) => void;
  onSubmit: (o: Offer) => void;
  onCancel?: () => void;
  submitText: string;
}) {
  const [fee, setFee] = useState(formatMoneyShort(start.fee));
  const [parts, setParts] = useState(start.installments || 1);
  const [sellOn, setSellOn] = useState(start.sell_on_pct || 0);
  const [buyBack, setBuyBack] = useState(start.buy_back_fee ? formatMoneyShort(start.buy_back_fee) : "");
  const [until, setUntil] = useState(start.loan_until ?? seasonEnd(today));
  const [wagePct, setWagePct] = useState(start.loan_wage_pct || 50);
  const [option, setOption] = useState(start.option_to_buy !== null ? formatMoneyShort(start.option_to_buy) : "");
  const [mandatory, setMandatory] = useState(start.mandatory_buy ? formatMoneyShort(start.mandatory_buy) : "");
  const [vsParent, setVsParent] = useState<ParentClause>(start.vs_parent ?? "barred_all");
  const [vsFee, setVsFee] = useState(start.vs_parent_fee ? formatMoneyShort(start.vs_parent_fee) : "");

  // Sync form when a chat-suggested offer is loaded via "Load into Offer Form".
  useEffect(() => {
    if (!externalOffer) return;
    const o = externalOffer.offer;
    setFee(formatMoneyShort(o.fee));
    setParts(o.installments || 1);
    setSellOn(o.sell_on_pct || 0);
    setBuyBack(o.buy_back_fee ? formatMoneyShort(o.buy_back_fee) : "");
    if (o.loan_until) setUntil(o.loan_until);
    if (o.loan_wage_pct) setWagePct(o.loan_wage_pct);
    setOption(o.option_to_buy !== null ? formatMoneyShort(o.option_to_buy) : "");
    setMandatory(o.mandatory_buy ? formatMoneyShort(o.mandatory_buy) : "");
  }, [externalOffer]);

  const vf = vsFee === "" ? null : parseMoney(vsFee);
  const f = parseMoney(fee);
  const o = option === "" ? null : parseMoney(option);
  const bb = buyBack === "" ? null : parseMoney(buyBack);
  const mb = mandatory === "" ? null : parseMoney(mandatory);
  const ok =
    f !== null &&
    (option === "" || o !== null) &&
    (buyBack === "" || bb !== null) &&
    (mandatory === "" || mb !== null) &&
    (vsFee === "" || vf !== null);

  useEffect(() => {
    if (!onDraftChange) return;
    onDraftChange({
      loan: kind === "loan",
      fee: f ?? 0,
      installments: kind === "fee" ? parts : 1,
      sell_on_pct: kind === "fee" ? sellOn : 0,
      buy_back_fee: kind === "fee" ? bb : null,
      loan_wage_pct: kind === "loan" ? wagePct : 0,
      option_to_buy: kind === "loan" ? o : null,
      mandatory_buy: kind === "loan" ? mb : null,
    });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [kind, f, parts, sellOn, bb, wagePct, o, mb]);

  const step = stepForFee(askingPrice ?? Math.max(f ?? 0, start.fee));
  const upfront = f !== null ? Math.round(f / (kind === "fee" ? parts : 1)) : 0;
  const futureYearly = f !== null && kind === "fee" && parts > 1 ? Math.round((f - upfront) / (parts - 1)) : 0;
  const budgetCommit = f !== null ? f + (kind === "loan" ? (mb ?? 0) : 0) : 0;
  const overBudget = transferBudget !== undefined && f !== null && budgetCommit > transferBudget;
  const lowball = askingPrice && askingPrice > 0 ? roundNiceFee(askingPrice * 0.8) : null;
  const opening = askingPrice && askingPrice > 0 ? roundNiceFee(askingPrice * 0.9) : null;
  const asking = askingPrice && askingPrice > 0 ? roundNiceFee(askingPrice) : null;

  const nudgeFee = (delta: number) => {
    const cur = f ?? askingPrice ?? 0;
    setFee(formatMoneyShort(Math.max(0, cur + delta)));
  };

  return (
    <div className="offer-form">
      {kind === "fee" ? (
        <>
          <div className="offer-fee-block">
            <div className="spread">
              <span className="small"><strong>Transfer fee</strong></span>
              <span className={`small ${f === null ? "error" : "muted"}`}>
                {f !== null ? money(f) : "e.g. 250k or 125m"}
              </span>
            </div>
            <div className="offer-stepper">
              <button type="button" className="secondary small" onClick={() => nudgeFee(-step)} aria-label="Decrease fee">
                −{formatMoneyShort(step)}
              </button>
              <input
                value={fee}
                onChange={(e) => setFee(e.target.value)}
                placeholder="e.g. 25m or 500k"
                className={f === null && fee !== "" ? "invalid" : ""}
              />
              <button type="button" className="secondary small" onClick={() => nudgeFee(step)} aria-label="Increase fee">
                +{formatMoneyShort(step)}
              </button>
            </div>
            {(lowball || releaseClause) && (
              <div className="offer-presets">
                {lowball && (
                  <button type="button" className="secondary small" onClick={() => setFee(formatMoneyShort(lowball))}>
                    80% ({money(lowball)})
                  </button>
                )}
                {opening && (
                  <button type="button" className="secondary small" onClick={() => setFee(formatMoneyShort(opening))}>
                    90% ({money(opening)})
                  </button>
                )}
                {asking && (
                  <button type="button" className="secondary small" onClick={() => setFee(formatMoneyShort(asking))}>
                    Asking ({money(asking)})
                  </button>
                )}
                {releaseClause ? (
                  <button
                    type="button"
                    className="secondary small preset-clause"
                    onClick={() => {
                      setFee(formatMoneyShort(releaseClause));
                      setParts(1);
                    }}
                    data-tip="Triggers the release clause in a single upfront payment"
                  >
                    Clause ({money(releaseClause)})
                  </button>
                ) : null}
              </div>
            )}
          </div>

          <div className="offer-grid">
            <label className="field">
              <span>Paid in</span>
              <select value={parts} onChange={(e) => setParts(Number(e.target.value))}>
                <option value={1}>One upfront payment</option>
                <option value={2}>Two yearly instalments</option>
                <option value={3}>Three yearly instalments</option>
              </select>
              <small className="muted">
                {f !== null
                  ? parts === 1
                    ? `${money(upfront)} due now`
                    : `${money(upfront)} now + ${money(futureYearly)}/yr × ${parts - 1}`
                  : ""}
              </small>
            </label>
            <label className="field">
              <span>Sell-on to them</span>
              <select value={sellOn} onChange={(e) => setSellOn(Number(e.target.value))}>
                {[0, 10, 15, 20, 25, 30].map((v) => (
                  <option key={v} value={v}>
                    {v === 0 ? "None" : `${v}% of next sale`}
                  </option>
                ))}
              </select>
              <small className="muted">Share of future resale fee</small>
            </label>
            <MoneyInput
              label="Seller buy-back (optional)"
              value={buyBack}
              onChange={setBuyBack}
              tip="Lets the selling club re-sign the player from you later for this fixed price."
            />
          </div>
        </>
      ) : (
        <div className="offer-grid">
          <MoneyInput label="Loan fee" value={fee} onChange={setFee} />
          <label className="field">
            <span>Until</span>
            <input type="date" value={until} onChange={(e) => setUntil(e.target.value)} />
          </label>
          <label className="field">
            <span>
              You pay {wagePct}% of wage
              {playerWage ? ` (${money(Math.round((playerWage * wagePct) / 100))}/wk)` : ""}
            </span>
            <input type="range" min={0} max={100} step={5} value={wagePct} onChange={(e) => setWagePct(Number(e.target.value))} />
          </label>
          <MoneyInput label="Option to buy (optional)" value={option} onChange={setOption} />
          <MoneyInput label="Obligation to buy (optional)" value={mandatory} onChange={setMandatory} />
          <label className="field" data-tip="Parent clubs prefer a ban. Letting him play against them, with no fee to lift the ban, costs a bigger wage share.">
            <span>Against his parent club</span>
            <select value={vsParent} onChange={(e) => setVsParent(e.target.value as ParentClause)}>
              <option value="barred_all">Barred in every competition</option>
              <option value="barred_league">Barred in the league</option>
              <option value="barred_cups">Barred in cups</option>
              <option value="may_play">May play</option>
            </select>
          </label>
          {vsParent !== "may_play" && <MoneyInput label="Fee per match to lift the ban (optional)" value={vsFee} onChange={setVsFee} />}
        </div>
      )}

      {overBudget && (
        <p className="small error" style={{ margin: 0 }}>
          Committed fee ({money(budgetCommit)}) exceeds transfer budget ({money(transferBudget ?? 0)}) by {money(budgetCommit - (transferBudget ?? 0))}.
        </p>
      )}

      <div className="row wrap tight">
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
              vs_parent: kind === "loan" ? vsParent : null,
              vs_parent_fee: kind === "loan" && vsParent !== "may_play" ? vf : null,
            })
          }
        >
          {f !== null && f > 0 ? `${submitText} (${money(f)})` : submitText}
        </button>
        {onCancel && (
          <button type="button" className="secondary" onClick={onCancel}>
            Cancel
          </button>
        )}
      </div>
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
  const nav = useGameNav();
  const [error, setError] = useState<string | null>(null);
  const [counterFee, setCounterFee] = useState("");
  const [revising, setRevising] = useState(false);
  const [calling, setCalling] = useState<TalkKind | null>(null);
  const [talks, setTalks] = useState<number | null>(null);

  const openTalk = (kind: TalkKind) => {
    if (nav?.openDockedChat) {
      nav.openDockedChat(kind);
    } else {
      setCalling(kind);
    }
  };

  const openTalks = async () => {
    setError(null);
    try {
      setTalks((await commsApi.negOpen(deal.player_id, null)).view.id);
    } catch (e) {
      setError(String(e));
    }
  };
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
            {deal.player ? `${deal.player.position}, ${deal.player.age}` : ""} · <ClubLink id={deal.from} name={deal.from_name} /> →{" "}
            <ClubLink id={deal.to} name={deal.to_name} />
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
      {deal.counter && open && deal.stage === "club_talks" && (
        <div className="deal-counter-diff small">
          {deal.kind === "loan" ? (
            <>
              <span>
                Your bid: <strong>{deal.offer.loan_wage_pct}% wage</strong>
                {deal.offer.fee > 0 ? ` + ${money(deal.offer.fee)}` : ""}
                {deal.offer.option_to_buy ? ` · ${money(deal.offer.option_to_buy)} option` : ""}
              </span>
              <span className="muted">→</span>
              <span>
                Counter: <strong>{deal.counter.loan_wage_pct}% wage</strong>
                {deal.counter.fee > 0 ? ` + ${money(deal.counter.fee)}` : ""}
                {deal.counter.option_to_buy ? ` · ${money(deal.counter.option_to_buy)} option` : ""}
              </span>
            </>
          ) : (
            <>
              <span>
                Your bid: <strong>{money(deal.offer.fee)}</strong>
                {deal.offer.installments > 1 ? ` (${deal.offer.installments} inst)` : ""}
              </span>
              <span className="muted">→</span>
              <span>
                Counter: <strong>{money(deal.counter.fee)}</strong>
                {deal.counter.installments > 1 ? ` (${deal.counter.installments} inst)` : ""}
                {deal.counter.sell_on_pct > 0 ? ` · ${deal.counter.sell_on_pct}% sell-on` : ""}
              </span>
            </>
          )}
        </div>
      )}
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
            {revising ? "Hide offer" : "New offer"}
          </button>
          {deal.from !== null && (
            <button
              className="secondary"
              onClick={() => openTalk({ kind: "club_rep", player: deal.player_id, club: deal.from! })}
              data-tip={`Call ${deal.from_name}'s negotiator to discuss fee structure`}
            >
              Call {deal.from_name} rep
            </button>
          )}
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
          askingPrice={deal.counter?.fee ?? deal.offer.fee}
          submitText="Send offer"
          onCancel={() => setRevising(false)}
          onSubmit={(o) => run(() => api.reviseOffer(deal.id, o))}
        />
      )}
      {open && deal.stage === "personal_terms" && !deal.incoming && deal.demand && (
        <>
          {deal.kind === "loan" ? (
            <button onClick={() => run(() => api.confirmLoan(deal.id))}>Confirm the loan</button>
          ) : (
            <>
              <p className="small muted">
                He asks for {money(deal.demand.wage_weekly)}/wk for {deal.demand.years} years
                {deal.agent_fee > 0 ? `, and his agent wants ${money(deal.agent_fee)}` : ""}.
              </p>
              <button onClick={openTalks}>Contract talks</button>
            </>
          )}
          <div className="row wrap tight">
            {deal.kind !== "loan" && (
              <button className="secondary" onClick={() => openTalk({ kind: "agent", player: deal.player_id })}>
                Call his agent
              </button>
            )}
            <button className="secondary" onClick={() => run(() => api.withdrawDeal(deal.id))}>
              Walk away
            </button>
          </div>
        </>
      )}
      {talks !== null && (
        <NegotiationDialog
          id={talks}
          onClose={() => {
            setTalks(null);
            run(() => api.marketView());
          }}
        />
      )}
      {calling && (
        <ChatDialog
          kind={calling}
          onClose={(changed) => {
            setCalling(null);
            if (changed) run(() => api.marketView());
          }}
        />
      )}
      {open && deal.stage === "awaiting_user" && (
        <div className="row wrap tight">
          <button onClick={() => run(() => api.answerBid(deal.id, "accept", null))}>Accept</button>
          {deal.binding ? (
            <span className="small muted">Release / buy-back clause met — cannot reject or counter.</span>
          ) : (
            <>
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
            </>
          )}
          <button
            className="secondary"
            onClick={() => openTalk({ kind: "club_rep", player: deal.player_id, club: deal.to })}
            data-tip={`Call ${deal.to_name}'s negotiator about their bid`}
          >
            Call {deal.to_name} rep
          </button>
        </div>
      )}
    </div>
  );
}

/** The docked-aware Transfer Room dialog: dossier, live financial impact, offer builder, and transfer calls. */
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
  const nav = useGameNav();
  const [p, setP] = useState<Prospect | null>(null);
  const [own, setOwn] = useState<Deal[]>([]);
  useEffect(() => {
    if (!deals) api.marketView().then((v) => setOwn(v.deals));
  }, [deals]);
  const allDeals = deals ?? own;
  const [mode, setMode] = useState<"fee" | "loan" | null>(null);
  const [draft, setDraft] = useState<OfferDraft | null>(null);
  const [externalOffer, setExternalOffer] = useState<{ nonce: number; offer: Offer } | null>(null);
  const [fallbackChat, setFallbackChat] = useState<TalkKind | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [note, setNote] = useState<string | null>(null);

  const load = () =>
    api
      .prospect(playerId)
      .then((next) => {
        setP(next);
        // Auto-open the permanent offer builder for standard transfer targets when no live deal exists.
        if (next.enquiry && next.enquiry.available && next.enquiry.interested && next.enquiry.kind === "permanent") {
          setMode((cur) => cur ?? "fee");
        }
      })
      .catch((e) => setError(String(e)));

  useEffect(() => {
    load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [playerId]);

  // Reload live prospect state when a docked conversation softens asking price or boosts interest.
  useEffect(() => {
    const onRefresh = () => {
      load();
      api.marketView().then((v) => {
        setOwn(v.deals);
        onView(v);
      }).catch(() => {});
    };
    window.addEventListener("fsw-transfer-refresh", onRefresh);
    return () => window.removeEventListener("fsw-transfer-refresh", onRefresh);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [playerId]);

  // Apply chat-suggested offers directly into OfferForm ("Load into Offer Form →").
  useEffect(() => {
    const apply = (sug: SuggestedOffer | undefined) => {
      if (!sug || sug.player_id !== playerId) return;
      (window as unknown as { __fswPendingOffer?: SuggestedOffer }).__fswPendingOffer = undefined;
      setMode(sug.loan ? "loan" : "fee");
      setExternalOffer({
        nonce: Date.now() + Math.random(),
        offer: {
          fee: sug.fee,
          installments: sug.installments || 1,
          sell_on_pct: sug.sell_on_pct || 0,
          buy_back_fee: sug.buy_back_fee ?? null,
          loan_until: sug.loan ? seasonEnd(today) : null,
          loan_wage_pct: sug.loan ? sug.loan_wage_pct || 80 : 0,
          option_to_buy: sug.loan ? (sug.option_to_buy ?? null) : null,
          mandatory_buy: null,
        },
      });
      setNote(`Loaded suggested terms into the Offer Form (${sug.loan ? `${sug.loan_wage_pct}% loan` : money(sug.fee)}).`);
    };
    const pending = (window as unknown as { __fswPendingOffer?: SuggestedOffer }).__fswPendingOffer;
    if (pending && pending.player_id === playerId) apply(pending);
    const onApply = (ev: Event) => apply((ev as CustomEvent<SuggestedOffer>).detail);
    window.addEventListener("fsw-apply-offer", onApply);
    return () => window.removeEventListener("fsw-apply-offer", onApply);
  }, [playerId, today]);

  // Keep CareerScreen's activeScreenCtx in sync so docked NPCs see live offer draft edits!
  useEffect(() => {
    nav?.setTransferContext?.({
      prospect_id: playerId,
      prospect_name: p?.player.name ?? null,
      offer_draft: mode ? draft : null,
    });
  }, [nav?.setTransferContext, playerId, p?.player.name, mode, draft]);

  useEffect(() => {
    return () => {
      nav?.setTransferContext?.({ prospect_id: null, prospect_name: null, offer_draft: null });
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const openTalk = (kind: TalkKind) => {
    if (nav?.openDockedChat) {
      nav.openDockedChat(kind);
    } else {
      setFallbackChat(kind);
    }
  };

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
      setDraft(null);
      await load();
    } catch (e) {
      setError(String(e));
    }
  };

  const docked = !!nav?.chatDocked;
  const budgetNow = p?.transfer_budget;
  const wageRoomNow = p?.wage_room;
  const budgetImpact = mode && draft ? draft.fee + (draft.loan ? (draft.mandatory_buy ?? 0) : 0) : 0;
  const wageImpact =
    mode === "loan" && draft && p
      ? Math.round((p.player.wage * draft.loan_wage_pct) / 100)
      : (p?.enquiry?.expected_wage ?? 0);
  const budgetAfter = budgetNow !== undefined ? budgetNow - budgetImpact : null;
  const wageAfter = wageRoomNow !== undefined ? wageRoomNow - wageImpact : null;

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className={`modal transfer-room-modal ${docked ? "is-docked" : "wide"}`} onClick={(e) => e.stopPropagation()}>
        <button className="close" onClick={onClose} aria-label="Close">
          ×
        </button>
        {!p ? (
          <p className="muted">{error ?? "Loading…"}</p>
        ) : (
          <>
            {/* Header */}
            <header className="tr-head">
              <div className="tr-identity">
                <div className="tr-title-row">
                  <h2>{p.player.name}</h2>
                  <span className="tag">{p.player.position}</span>
                  {p.fee_adj_pct ? (
                    <span className={`tag ${p.fee_adj_pct < 0 ? "good" : "bad"}`} data-tip="Asking price adjusted during transfer talks">
                      {p.fee_adj_pct < 0 ? `Club softened ${p.fee_adj_pct}%` : `Club hardened +${p.fee_adj_pct}%`}
                    </span>
                  ) : null}
                  {p.interest_boost ? (
                    <span className={`tag ${p.interest_boost > 0 ? "good" : "warn"}`} data-tip="Player eagerness shifted during recruitment talks">
                      {p.interest_boost > 0 ? `Interest +${p.interest_boost}` : `Interest ${p.interest_boost}`}
                    </span>
                  ) : null}
                </div>
                <p className="muted small" style={{ margin: "2px 0 0" }}>
                  Age {p.player.age} · <ClubLink id={p.player.club_id} name={p.player.club} />
                  {p.player.tier ? ` (tier ${p.player.tier})` : ""} ·{" "}
                  <button className="link" onClick={() => onDetails(playerId)}>
                    Full profile ↗
                  </button>
                </p>
              </div>
              {!p.own && (
                <div className="row tight" style={{ marginTop: 0 }}>
                  <button className="secondary small" onClick={() => act(() => api.toggleShortlist(playerId))}>
                    {p.player.shortlisted ? "★ Shortlisted" : "☆ Shortlist"}
                  </button>
                  {!p.player.potential && (
                    <button
                      className="secondary small"
                      disabled={p.scout_ready !== null}
                      onClick={() => act(() => api.scoutPlayer(playerId), "A scout is on it.")}
                    >
                      {p.scout_ready ? `Report due ${niceDate(p.scout_ready, false)}` : "Scout him"}
                    </button>
                  )}
                </div>
              )}
            </header>

            <div className={`tr-grid ${docked ? "single" : ""}`}>
              {/* LEFT COLUMN: Dossier, Squad/TAC1 Fit & Transfer Comms */}
              <div className="tr-col">
                <dl className="facts tr-facts">
                  <dt>Ability</dt>
                  <dd>
                    <strong>{abilityText(p.player)}</strong>
                    {p.player.ability_lo !== p.player.ability_hi && <span className="muted small"> (estimate)</span>}
                  </dd>
                  <dt>Potential</dt>
                  <dd>{p.player.potential ? `${p.player.potential[0]}–${p.player.potential[1]}` : "Unknown until scouted"}</dd>
                  <dt>Value</dt>
                  <dd>{money(p.player.value)}</dd>
                  <dt>Contract</dt>
                  <dd>{p.player.contract_expires ? `${money(p.player.wage)}/wk until ${niceDate(p.player.contract_expires)}` : "Free agent"}</dd>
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

                {/* Squad Fit & TAC1 Role Fit Card */}
                {!p.own && (p.tactical_fit || p.squad_fit) && (
                  <div className="tr-card">
                    <div className="spread">
                      <span className="tr-kicker">Squad &amp; Tactical Fit</span>
                      {p.tactical_fit && (
                        <span
                          className={`tag ${p.tactical_fit.dislikes_role ? "warn" : p.tactical_fit.fit_score >= 80 ? "good" : ""}`}
                          data-tip={p.tactical_fit.dislikes_role ? "Player prefers a different style than this role" : "TAC1 tactical role suitability"}
                        >
                          {p.tactical_fit.best_role} · {p.tactical_fit.fit_score}%
                        </span>
                      )}
                    </div>
                    <p className="small muted" style={{ margin: "4px 0 0" }}>
                      {p.squad_fit && (
                        <>
                          Your {p.player.position}s: <strong>{p.squad_fit.same_pos_count}</strong>
                          {p.squad_fit.best_ability !== null ? ` (best: ${p.squad_fit.best_ability})` : ""}.{" "}
                        </>
                      )}
                      {p.tactical_fit && (
                        <>
                          {p.tactical_fit.in_formation
                            ? `Fits your ${p.tactical_fit.formation} shape.`
                            : `Not a natural slot in ${p.tactical_fit.formation}.`}
                          {p.tactical_fit.dislikes_role ? " Dislikes this role." : ""}
                        </>
                      )}
                      {p.enquiry && p.squad_fit && p.enquiry.expected_wage > p.squad_fit.highest_wage && p.squad_fit.highest_wage > 0 && (
                        <> Would become your highest earner.</>
                      )}
                    </p>
                  </div>
                )}

                {/* Approach & Transfer War Room (all chats open docked beside the Transfer Room!) */}
                {!p.own && (
                  <ExternalTalk p={p} onOpenTalk={openTalk} />
                )}
              </div>

              {/* RIGHT COLUMN: Market Stance, Financial Impact & Deal Desk */}
              <div className="tr-col">
                {p.enquiry && (
                  <section className="tr-market">
                    <div className="tr-stance-grid">
                      <div className="tr-card">
                        <span className="tr-kicker">Selling club</span>
                        <div className="tr-big">
                          {p.enquiry.kind === "free"
                            ? "Free transfer"
                            : p.enquiry.kind === "pre_contract"
                              ? p.enquiry.asking_price > 0
                                ? `Comp ${money(p.enquiry.asking_price)}`
                                : "Bosman free"
                              : `~${money(p.enquiry.asking_price)}`}
                        </div>
                        <p className="small muted" style={{ margin: "2px 0 0" }}>
                          {p.enquiry.reason}
                          {p.enquiry.release_clause !== null && <> · Release clause {money(p.enquiry.release_clause)}.</>}
                          {p.enquiry.fee_now !== null && <> Buy now: ~{money(p.enquiry.fee_now)}.</>}
                        </p>
                      </div>
                      <div className="tr-card">
                        <span className="tr-kicker">Player interest</span>
                        <div className="tr-big">~{money(p.enquiry.expected_wage)}/wk</div>
                        <p className="small muted" style={{ margin: "2px 0 0" }}>
                          {p.enquiry.interest_note}
                        </p>
                      </div>
                    </div>

                    {/* Live Financial Impact Strip */}
                    {budgetNow !== undefined && wageRoomNow !== undefined && (
                      <div className="tr-finance-strip">
                        <div>
                          <small className="muted">Transfer budget</small>
                          <div className="small">
                            {money(budgetNow)}
                            {mode && budgetImpact > 0 && budgetAfter !== null && (
                              <strong className={budgetAfter < 0 ? " negative" : " good"}> → {money(budgetAfter)}</strong>
                            )}
                          </div>
                        </div>
                        <div>
                          <small className="muted">Wage room</small>
                          <div className="small">
                            {money(wageRoomNow)}/wk
                            {wageAfter !== null && wageImpact > 0 && (
                              <strong className={wageAfter < 0 ? " negative" : " good"}> → {money(wageAfter)}/wk</strong>
                            )}
                          </div>
                        </div>
                        <div className="tr-window-note small muted">{formatWindowLine(p.enquiry.window_note)}</div>
                      </div>
                    )}

                    {/* Action Tabs / Offer Controls (no competing primary buttons!) */}
                    {live.length === 0 && p.enquiry.available && p.enquiry.interested && (
                      <div className="row wrap tight">
                        {p.enquiry.kind === "free" || p.enquiry.kind === "pre_contract" ? (
                          <>
                            <button
                              onClick={() =>
                                offer(
                                  { fee: 0, installments: 1, sell_on_pct: 0, loan_until: null, loan_wage_pct: 0, option_to_buy: null },
                                  false,
                                )
                              }
                            >
                              {p.enquiry.kind === "pre_contract" ? "Sign a pre-contract" : "Open contract talks"}
                            </button>
                            {p.enquiry.fee_now !== null && (
                              <button className={mode === "fee" ? "subtab active" : "secondary"} onClick={() => setMode(mode === "fee" ? null : "fee")}>
                                Bid a fee to sign now
                              </button>
                            )}
                          </>
                        ) : (
                          <>
                            {p.enquiry.loan_available ? (
                              <div className="tr-seg" role="tablist">
                                <button
                                  type="button"
                                  role="tab"
                                  aria-selected={mode === "fee"}
                                  className={`subtab ${mode === "fee" ? "active" : ""}`}
                                  onClick={() => setMode("fee")}
                                >
                                  Permanent offer
                                </button>
                                <button
                                  type="button"
                                  role="tab"
                                  aria-selected={mode === "loan"}
                                  className={`subtab ${mode === "loan" ? "active" : ""}`}
                                  onClick={() => setMode("loan")}
                                >
                                  Loan offer
                                </button>
                              </div>
                            ) : mode !== "fee" ? (
                              <button onClick={() => setMode("fee")}>Make an offer</button>
                            ) : null}
                          </>
                        )}
                      </div>
                    )}

                    {mode && live.length === 0 && (
                      <OfferForm
                        key={`${playerId}-${mode}`}
                        kind={mode}
                        today={today}
                        askingPrice={p.enquiry.fee_now ?? p.enquiry.asking_price}
                        releaseClause={p.enquiry.release_clause}
                        transferBudget={budgetNow}
                        playerWage={p.player.wage}
                        externalOffer={externalOffer}
                        onDraftChange={setDraft}
                        start={{
                          fee: mode === "fee" ? roundNiceFee((p.enquiry.fee_now ?? p.enquiry.asking_price) * 0.85) : 0,
                          installments: 1,
                          sell_on_pct: 0,
                          loan_until: null,
                          loan_wage_pct: 50,
                          option_to_buy: null,
                        }}
                        submitText={mode === "loan" ? "Send loan offer" : "Send offer"}
                        onCancel={p.enquiry.loan_available ? undefined : () => setMode(null)}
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

                {p.own && <OwnPlayer p={p} today={today} onOpenTalk={openTalk} onDone={load} onError={setError} onNote={setNote} />}
              </div>
            </div>

            {note && <p className="small good">{note}</p>}
            {error && <p className="error small">{error}</p>}
            {fallbackChat && (
              <ChatDialog
                kind={fallbackChat}
                onClose={(changed) => {
                  setFallbackChat(null);
                  if (changed) load();
                }}
              />
            )}
          </>
        )}
      </div>
    </div>
  );
}

/** Talk / approach & War Room consultation options for external targets (opens docked beside the Transfer Room). */
function ExternalTalk({ p, onOpenTalk }: { p: Prospect; onOpenTalk: (k: TalkKind) => void }) {
  const permitted = !!p.has_permission;
  const staff = p.consult_staff ?? [];
  return (
    <section className="tr-comms">
      <h3>Calls &amp; Approach</h3>
      <div className="row wrap tight">
        {p.club_rep && (
          <button
            className="secondary"
            onClick={() => onOpenTalk({ kind: "club_rep", player: p.player.id, club: p.club_rep!.club_id })}
            data-tip={`Call ${p.club_rep.name} (${p.club_rep.role}) to negotiate fee structure or sound out their price`}
          >
            Call {p.player.club} rep
          </button>
        )}
        <button
          className="secondary"
          onClick={() => onOpenTalk({ kind: "agent", player: p.player.id })}
          data-tip="Sound out wage expectations, competing interest, or promise a formal bid"
        >
          Call his agent
        </button>
        <button
          className="secondary"
          onClick={() => onOpenTalk({ kind: "player", player: p.player.id })}
          data-tip={
            permitted
              ? "Official permitted talks — pitch your TAC1 tactical role and project (docked beside Tactics or Transfer Room)"
              : "Off-the-record tapping-up approach: carries a leak risk that can harden the selling club's asking price!"
          }
        >
          Talk to him{" "}
          <span className={`tr-pill ${permitted ? "good" : "warn"}`}>{permitted ? "Permitted" : "Off-record"}</span>
        </button>
        {p.player.age <= 19 && (
          <button className="secondary" onClick={() => onOpenTalk({ kind: "guardian", player: p.player.id })}>
            Talk to his parents
          </button>
        )}
      </div>

      {staff.length > 0 && (
        <div className="tr-warroom">
          <span className="tr-kicker">Transfer War Room (docked consult)</span>
          <div className="row wrap tight">
            {staff.map((s) => (
              <button
                key={s.id}
                className="secondary small"
                onClick={() => onOpenTalk({ kind: "staff", staff: s.id })}
                data-tip={`${s.name} — ${s.role}${s.whereabouts ? ` (${s.whereabouts})` : ""}. Opens docked so they see your live bid and can be summoned to your office.`}
              >
                Ask {s.role}
                {s.whereabouts && <span className="muted"> · {s.whereabouts}</span>}
              </button>
            ))}
          </div>
        </div>
      )}
    </section>
  );
}

/** Contract and listing actions for one of the player's own squad. */
function OwnPlayer({
  p,
  onOpenTalk,
  onDone,
  onError,
  onNote,
}: {
  p: Prospect;
  today: string;
  onOpenTalk: (k: TalkKind) => void;
  onDone: () => void;
  onError: (e: string) => void;
  onNote: (n: string) => void;
}) {
  const [talks, setTalks] = useState<number | null>(null);
  const [confirmRelease, setConfirmRelease] = useState(false);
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
        <button className="secondary" onClick={() => onOpenTalk({ kind: "player", player: p.player.id })}>
          Talk to him
        </button>
        <button className="secondary" onClick={() => onOpenTalk({ kind: "agent", player: p.player.id })}>
          Call his agent
        </button>
        {p.player.age <= 19 && (
          <button className="secondary" onClick={() => onOpenTalk({ kind: "guardian", player: p.player.id })}>
            Talk to his parents
          </button>
        )}
      </div>
      <h3>Contract</h3>
      <div className="row wrap tight">
        <button
          onClick={async () => {
            try {
              setTalks((await commsApi.negOpen(p.player.id, null)).view.id);
            } catch (e) {
              onError(String(e));
            }
          }}
          disabled={!p.can_renew || !!p.renew_blocker}
          data-tip={p.renew_blocker ?? undefined}
        >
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
      {p.renew_blocker && <p className="small muted">{p.renew_blocker}</p>}
      {talks !== null && (
        <NegotiationDialog
          id={talks}
          onClose={(changed) => {
            setTalks(null);
            if (changed) onDone();
          }}
        />
      )}
    </section>
  );
}
