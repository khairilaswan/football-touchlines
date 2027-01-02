import { useEffect, useState } from "react";
import { money, niceDate } from "../api";
import Modal from "../ui/Modal";
import Tabs from "../ui/Tabs";
import { commsApi } from "./api";
import "./comms.css";
import { LIVE, type Negotiation, type NegStatus, type Package, type Role } from "./types";

const STATUS: Record<NegStatus, [string, string]> = {
  draft: ["Draft", ""],
  countered: ["Counteroffer on the table", "warn"],
  agreed: ["Agreed, waiting for your signature", "good"],
  signed: ["Signed", "good"],
  collapsed: ["Talks collapsed", "bad"],
  expired: ["Deadline passed", "bad"],
  withdrawn: ["Withdrawn", "bad"],
};

function Money({ label, value, onChange, step, tip, disabled }: { label: string; value: number; onChange: (v: number) => void; step: number; tip?: string; disabled?: boolean }) {
  return (
    <label className="neg-field" data-tip={tip}>
      <span>{label}</span>
      <div className="row tight">
        <button type="button" className="secondary small" disabled={disabled} onClick={() => onChange(Math.max(0, value - step))} aria-label={`Less ${label}`}>
          −
        </button>
        <input type="number" min={0} step={step} value={value} disabled={disabled} onChange={(e) => onChange(Math.max(0, Math.round(Number(e.target.value) || 0)))} />
        <button type="button" className="secondary small" disabled={disabled} onClick={() => onChange(value + step)} aria-label={`More ${label}`}>
          +
        </button>
      </div>
      <small className="muted">{money(value)}</small>
    </label>
  );
}

type Line = [string, string];

/** The terms of a package grouped the way the offer form is. */
function termGroups(p: Package, roles: [Role, string][]): [string, Line[]][] {
  const role = roles.find(([r]) => r === p.role)?.[1] ?? p.role;
  const pay: Line[] = [
    ["Wage", `${money(p.wage_weekly)}/wk`],
    ["Length", `${p.years} year${p.years === 1 ? "" : "s"}`],
    ["Squad role", role],
  ];
  if (p.signing_bonus) pay.push(["Signing-on fee", money(p.signing_bonus)]);
  if (p.yearly_rise_pct) pay.push(["Yearly rise", `${p.yearly_rise_pct}%`]);
  const bonus: Line[] = [];
  if (p.appearance_fee) bonus.push(["Appearance", money(p.appearance_fee)]);
  if (p.goal_bonus) bonus.push(["Goal", money(p.goal_bonus)]);
  if (p.assist_bonus) bonus.push(["Assist", money(p.assist_bonus)]);
  if (p.clean_sheet_bonus) bonus.push(["Clean sheet", money(p.clean_sheet_bonus)]);
  if (p.loyalty_bonus) bonus.push(["Loyalty", money(p.loyalty_bonus)]);
  const clause: Line[] = [];
  if (p.release_clause) clause.push(["Release clause", money(p.release_clause)]);
  if (p.release_foreign) clause.push(["Release, clubs abroad", money(p.release_foreign)]);
  if (p.release_higher) clause.push(["Release, higher division", money(p.release_higher)]);
  if (p.relegation_release) clause.push(["Release if relegated", money(p.relegation_release)]);
  if (p.promotion_rise_pct) clause.push(["Rise if promoted", `${p.promotion_rise_pct}%`]);
  if (p.relegation_cut_pct) clause.push(["Cut if relegated", `${p.relegation_cut_pct}%`]);
  if (p.club_option_years) clause.push(["Club option", `+${p.club_option_years} year${p.club_option_years === 1 ? "" : "s"}`]);
  if (p.player_option_years) clause.push(["Player option", `+${p.player_option_years} year${p.player_option_years === 1 ? "" : "s"}`]);
  const agent: Line[] = [];
  if (p.agent_fee) agent.push(["Agent's fee", money(p.agent_fee)]);
  if (p.image_rights_pct) agent.push(["Image rights kept", `${p.image_rights_pct}%`]);
  const out: [string, Line[]][] = [["Pay", pay]];
  if (bonus.length) out.push(["Bonuses", bonus]);
  if (clause.length) out.push(["Clauses", clause]);
  if (agent.length) out.push(["Agent and image", agent]);
  return out;
}

function Terms({ p, roles }: { p: Package; roles: [Role, string][] }) {
  return (
    <div className="neg-terms-groups">
      {termGroups(p, roles).map(([title, rows]) => (
        <div key={title}>
          <h5>{title}</h5>
          <dl className="neg-terms">
            {rows.map(([k, v]) => (
              <div key={k}>
                <dt>{k}</dt>
                <dd>{v}</dd>
              </div>
            ))}
          </dl>
        </div>
      ))}
    </div>
  );
}

function Percent({ label, value, onChange, max, tip, disabled, suffix }: { label: string; value: number; onChange: (v: number) => void; max: number; tip?: string; disabled?: boolean; suffix: string }) {
  return (
    <label className="neg-field" data-tip={tip}>
      <span>{label}</span>
      <input type="number" min={0} max={max} value={value} disabled={disabled} onChange={(e) => onChange(Math.min(max, Math.max(0, Math.round(Number(e.target.value) || 0))))} />
      <small className="muted">{suffix}</small>
    </label>
  );
}

function OptionalFee({ label, value, onChange, fallback, tip, disabled }: { label: string; value: number | null; onChange: (v: number | null) => void; fallback: number; tip?: string; disabled?: boolean }) {
  return (
    <label className="neg-field" data-tip={tip}>
      <span>{label}</span>
      <div className="row tight">
        <input type="checkbox" checked={value !== null} disabled={disabled} onChange={(e) => onChange(e.target.checked ? fallback : null)} aria-label={`Include ${label}`} />
        {value !== null ? (
          <input type="number" min={0} step={500000} value={value} disabled={disabled} onChange={(e) => onChange(Math.max(1, Math.round(Number(e.target.value) || 1)))} />
        ) : (
          <small className="muted">None</small>
        )}
      </div>
      {value !== null && <small className="muted">{money(value)}</small>}
    </label>
  );
}

/** What the club is certain to pay over the whole contract (no bonuses). */
function guaranteed(p: Package): number {
  const years = Math.max(1, p.years);
  const rise = 1 + (p.yearly_rise_pct / 100) * ((years - 1) / 2);
  return Math.round(p.wage_weekly * rise * 52 * years) + p.signing_bonus + p.agent_fee + p.loyalty_bonus;
}

type OfferTab = "pay" | "bonuses" | "clauses" | "agent";

/**
 * Contract negotiation: build a draft, send offers, read counteroffers and
 * their deadlines, and sign now or later. Closing the window keeps the talks
 * open until the deadline.
 */
export default function NegotiationDialog({ id, onClose }: { id: number; onClose: (changed: boolean) => void }) {
  const [neg, setNeg] = useState<Negotiation | null>(null);
  const [draft, setDraft] = useState<Package | null>(null);
  const [msg, setMsg] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [changed, setChanged] = useState(false);
  const [tab, setTab] = useState<OfferTab>("pay");

  useEffect(() => {
    commsApi
      .negGet(id)
      .then((r) => {
        setNeg(r.view);
        setDraft(r.view.draft);
      })
      .catch((e) => setError(String(e)));
  }, [id]);

  const run = async (task: () => Promise<{ view: Negotiation; message: string | null }>, keepDraft = false) => {
    setBusy(true);
    setError(null);
    try {
      const r = await task();
      setNeg(r.view);
      if (!keepDraft) setDraft(r.view.status === "countered" ? { ...r.view.draft } : r.view.draft);
      setMsg(r.message);
      setChanged(true);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  if (!neg || !draft) {
    return (
      <Modal title="Contract talks" onClose={() => onClose(changed)}>
        {error ? <p className="error">{error}</p> : <p className="muted">Loading…</p>}
      </Modal>
    );
  }

  const live = LIVE.includes(neg.status);
  const editable = live && neg.status !== "agreed";
  const set = (patch: Partial<Package>) => setDraft({ ...draft, ...patch });
  const [statusText, statusClass] = STATUS[neg.status];
  const isRenewal = neg.about.kind === "renewal";
  const rise = Math.max(0, draft.wage_weekly - (neg.current?.wage_weekly ?? 0));
  const wageLimit = isRenewal ? neg.wage_room : (neg.transfer_wage_limit ?? neg.wage_room);
  const wageNeed = isRenewal ? rise : draft.wage_weekly;
  const overWage = wageNeed > 0 && wageNeed > wageLimit;
  const upfrontCost = draft.signing_bonus + draft.agent_fee;
  const upfrontLimit = isRenewal
    ? (neg.renewal_upfront_limit ?? neg.transfer_budget)
    : (neg.transfer_upfront_limit ?? neg.transfer_budget);
  const overUpfront = upfrontCost > 0 && upfrontCost > upfrontLimit;
  const overBudget = overWage || overUpfront;
  const unsaved = JSON.stringify(draft) !== JSON.stringify(neg.draft);
  const ask = neg.ask;
  const imageMonthly = Math.round((neg.image_weekly * 52) / 12);
  const offerTabs: [OfferTab, string][] = [
    ["pay", "Pay"],
    ["bonuses", "Bonuses"],
    ["clauses", "Clauses"],
    ["agent", "Agent and image"],
  ];
  const wants = (have: number | null, want: number | null) => (want && (have ?? 0) < want ? <small className="neg-want">They want {money(want)}</small> : null);
  const wantsClause = (have: number | null, want: number | null) =>
    want && (have === null || have > want) ? <small className="neg-want">They want {money(want)} or less</small> : null;
  const wantsPct = (have: number, want: number) => (want && have < want ? <small className="neg-want">They want {want}%</small> : null);

  return (
    <Modal
      size="huge"
      title={
        <>
          Contract talks: {neg.player_name} <span className={`tag ${statusClass}`}>{statusText}</span>
        </>
      }
      onClose={() => onClose(changed)}
      footer={
        <>
          {live && (
            <button className="secondary" disabled={busy} onClick={() => run(() => commsApi.negWithdraw(neg.id))} data-tip="End the talks. The agent will not be pleased if offers were already made.">
              Withdraw
            </button>
          )}
          {live && (
            <button className="secondary" onClick={() => onClose(changed)} data-tip="Keep the talks open and come back before the deadline.">
              Decide later
            </button>
          )}
          {editable && (
            <button className="secondary" disabled={busy} onClick={() => run(() => commsApi.negDraft(neg.id, draft), true)} data-tip="Save this offer without sending it. Saving also updates the cost and how close you are.">
              Save draft
            </button>
          )}
          {neg.status === "countered" && (
            <button className="secondary" disabled={busy} onClick={() => run(() => commsApi.negSign(neg.id))} data-tip="Accept their counteroffer and sign now.">
              Accept their terms
            </button>
          )}
          {neg.status === "agreed" && (
            <button disabled={busy} onClick={() => run(() => commsApi.negSign(neg.id))}>
              Sign the contract
            </button>
          )}
          {editable && (
            <button disabled={busy || overBudget} onClick={() => run(() => commsApi.negSend(neg.id, draft))}>
              Send offer
            </button>
          )}
          {!live && <button onClick={() => onClose(changed)}>Close</button>}
        </>
      }
    >
      <p className="small muted">
        Talking to {neg.rep_name}.{" "}
        {live && (
          <>
            {neg.status === "draft" ? "Their demand" : "Their position"} stands until <strong>{niceDate(neg.deadline)}</strong> (
            {neg.days_left <= 0 ? "today" : `${neg.days_left} day${neg.days_left === 1 ? "" : "s"} left`}).
          </>
        )}
      </p>
      {msg && <p className="neg-msg">{msg}</p>}
      {!msg && neg.note && <p className="neg-msg muted">{neg.note}</p>}
      {error && <p className="error">{error}</p>}
      <div className="neg-grid">
        <section className="card">
          <h3>{neg.status === "agreed" || neg.status === "signed" ? "Agreed terms" : "What they want"}</h3>
          <Terms p={ask} roles={neg.roles} />
          {neg.priorities.length > 0 && (
            <div className="neg-priorities">
              <h5>What matters to them</h5>
              <ul>
                {neg.priorities.map((x) => (
                  <li key={x}>{x}</li>
                ))}
              </ul>
            </div>
          )}
          {neg.current && (
            <details>
              <summary>Current contract</summary>
              <Terms p={neg.current} roles={neg.roles} />
            </details>
          )}
        </section>
        <section className="card neg-offer">
          <h3>Your offer</h3>
          <Tabs small tabs={offerTabs} value={tab} onChange={setTab} />
          {tab === "pay" && (
            <div className="neg-fields">
              <Money label="Wage a week" value={draft.wage_weekly} step={250} onChange={(v) => set({ wage_weekly: v })} disabled={!editable} />
              <label className="neg-field">
                <span>Length</span>
                <select value={draft.years} disabled={!editable} onChange={(e) => set({ years: Number(e.target.value) })}>
                  {[1, 2, 3, 4, 5].map((y) => (
                    <option key={y} value={y}>
                      {y} year{y === 1 ? "" : "s"}
                    </option>
                  ))}
                </select>
              </label>
              <label className="neg-field" data-tip="A bigger role promised is worth something to the player, and he will expect it.">
                <span>Squad role</span>
                <select value={draft.role} disabled={!editable} onChange={(e) => set({ role: e.target.value as Role })}>
                  {neg.roles.map(([r, l]) => (
                    <option key={r} value={r}>
                      {l}
                    </option>
                  ))}
                </select>
              </label>
              <Money label="Signing-on fee" value={draft.signing_bonus} step={5000} onChange={(v) => set({ signing_bonus: v })} disabled={!editable} tip="Paid once, when he signs." />
              <Percent label="Yearly wage rise" value={draft.yearly_rise_pct} max={25} suffix="% each year" onChange={(v) => set({ yearly_rise_pct: v })} disabled={!editable} />
            </div>
          )}
          {tab === "bonuses" && (
            <div className="neg-fields">
              <Money label="Appearance bonus" value={draft.appearance_fee} step={250} onChange={(v) => set({ appearance_fee: v })} disabled={!editable} tip="Paid for each game he plays. Worth more to a player who expects to play often." />
              <Money label="Goal bonus" value={draft.goal_bonus} step={250} onChange={(v) => set({ goal_bonus: v })} disabled={!editable} tip="Paid for each goal. Worth most to forwards." />
              <Money label="Assist bonus" value={draft.assist_bonus} step={250} onChange={(v) => set({ assist_bonus: v })} disabled={!editable} tip="Paid for each assist. Worth most to creators and wide players." />
              <Money label="Clean sheet bonus" value={draft.clean_sheet_bonus} step={250} onChange={(v) => set({ clean_sheet_bonus: v })} disabled={!editable} tip="Paid for each clean sheet he plays most of. Worth most to keepers and defenders." />
              <Money label="Loyalty bonus" value={draft.loyalty_bonus} step={10000} onChange={(v) => set({ loyalty_bonus: v })} disabled={!editable} tip="Paid if he sees the contract out. Loyal players value it." />
            </div>
          )}
          {tab === "clauses" && (
            <div className="neg-fields">
              <div>
                <OptionalFee label="Release clause (any club)" value={draft.release_clause} fallback={Math.max(1_000_000, ask.release_clause ?? 5_000_000)} onChange={(v) => set({ release_clause: v })} disabled={!editable} tip="Any club that bids this much can talk to him. Players and agents ask for more when you refuse one they want." />
                {wantsClause(draft.release_clause, ask.release_clause)}
              </div>
              <div>
                <OptionalFee label="Release clause, clubs abroad" value={draft.release_foreign} fallback={Math.max(1_000_000, ask.release_foreign ?? 4_000_000)} onChange={(v) => set({ release_foreign: v })} disabled={!editable} tip="Only clubs in another country can pay it." />
                {wantsClause(draft.release_foreign, ask.release_foreign)}
              </div>
              <div>
                <OptionalFee label="Release clause, higher division" value={draft.release_higher} fallback={Math.max(1_000_000, ask.release_higher ?? 3_000_000)} onChange={(v) => set({ release_higher: v })} disabled={!editable} tip="Only clubs in a higher division than yours can pay it. Ambitious players ask for this." />
                {wantsClause(draft.release_higher, ask.release_higher)}
              </div>
              <div>
                <OptionalFee label="Release clause if relegated" value={draft.relegation_release} fallback={Math.max(1_000_000, ask.relegation_release ?? 3_000_000)} onChange={(v) => set({ relegation_release: v })} disabled={!editable} tip="Any club can pay it after the club goes down, for a few weeks. Ambitious players at clubs that can go down ask for this." />
                {wantsClause(draft.relegation_release, ask.relegation_release)}
              </div>
              <Percent label="Wage rise if promoted" value={draft.promotion_rise_pct} max={100} suffix="%" onChange={(v) => set({ promotion_rise_pct: v })} disabled={!editable} tip="His wage goes up by this much if the club goes up." />
              <Percent label="Wage cut if relegated" value={draft.relegation_cut_pct} max={75} suffix="%" onChange={(v) => set({ relegation_cut_pct: v })} disabled={!editable} tip="Protects the club if it goes down. Players dislike big cuts." />
              <Percent label="Club option" value={draft.club_option_years} max={2} suffix="extra years the club may add" onChange={(v) => set({ club_option_years: v })} disabled={!editable} />
              <Percent label="Player option" value={draft.player_option_years} max={2} suffix="extra years he may add" onChange={(v) => set({ player_option_years: v })} disabled={!editable} />
            </div>
          )}
          {tab === "agent" && (
            <div className="neg-fields">
              {neg.has_agent ? (
                <div>
                  <Money label="Agent's fee" value={draft.agent_fee} step={10000} onChange={(v) => set({ agent_fee: v })} disabled={!editable} tip="Paid once to the agent when the contract is signed. Cutting it too far makes the whole deal harder." />
                  {wants(draft.agent_fee, ask.agent_fee)}
                </div>
              ) : (
                <p className="small muted">He speaks for himself, so there is no agent's fee to pay.</p>
              )}
              <div>
                <Percent label="Image rights he keeps" value={draft.image_rights_pct} max={60} suffix="% of his image value" onChange={(v) => set({ image_rights_pct: v })} disabled={!editable} tip="The club pays him this share of his image value every month." />
                {wantsPct(draft.image_rights_pct, ask.image_rights_pct)}
              </div>
              <p className="small muted">
                {neg.image_weekly > 0
                  ? `His image is worth about ${money(neg.image_weekly)} a week to the club. At ${draft.image_rights_pct}% the club pays him ${money(Math.round((imageMonthly * draft.image_rights_pct) / 100))} a month.`
                  : "He is not famous enough for image rights to be worth much yet."}
              </p>
            </div>
          )}
          <div className="neg-costs">
            <div data-tip="Wages with the yearly rise, signing-on fee, agent's fee and loyalty bonus. Certain to be paid.">
              <span>Guaranteed cost</span>
              <strong>{money(guaranteed(draft))}</strong>
            </div>
            <div data-tip="Everything, with bonuses and image rights expected from how much he should play and score. Updates when you save or send.">
              <span>Expected total{unsaved ? " (saved offer)" : ""}</span>
              <strong>{money(neg.draft_cost)}</strong>
            </div>
            <div data-tip="What their terms would cost, worked out the same way.">
              <span>Their terms would cost</span>
              <strong>{money(neg.ask_cost)}</strong>
            </div>
          </div>
          <div className="neg-gap" data-tip="How close your offer is to what they would accept.">
            <span>How close you are{unsaved ? " (saved offer)" : ""}</span>
            <div className="meter">
              <div style={{ width: `${neg.gap}%` }} className={neg.gap >= 100 ? "full" : neg.gap >= 85 ? "near" : "far"} />
            </div>
            <small className="muted">{neg.gap}%</small>
          </div>
          <>
            <p className={`small ${overWage ? "error" : "muted"}`}>
              Wage budget {isRenewal ? "left" : "available"}: {money(Math.max(0, wageLimit))} a week
              {overWage ? (isRenewal ? ". This rise is over budget." : ". This wage exceeds the club's wage budget.") : "."}
            </p>
            {overUpfront && (
              <p className="small error">
                Signing-on and agent fees ({money(upfrontCost)}) exceed available {isRenewal ? "funds" : "transfer budget left after fee"} (
                {money(Math.max(0, upfrontLimit))}).
              </p>
            )}
          </>
        </section>
        <section className="card neg-history">
          <h3>History</h3>
          {neg.rounds.length === 0 && <p className="small muted">No offers yet. Save a draft or send your first offer.</p>}
          <ol>
            {neg.rounds.map((r, i) => (
              <li key={i} className={r.club ? "ours" : "theirs"}>
                <small className="muted">
                  {niceDate(r.date)} · {r.club ? "You" : neg.rep_name}
                </small>
                <div>{r.note || `${money(r.package.wage_weekly)}/wk for ${r.package.years} years`}</div>
              </li>
            ))}
          </ol>
        </section>
      </div>
    </Modal>
  );
}
