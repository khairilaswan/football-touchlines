import { useEffect, useMemo, useState } from "react";
import { money, niceDate } from "../api";
import Tabs from "../ui/Tabs";
import { RichText } from "../comms/names";
import { dutiesApi } from "./api";
import type {
  Area,
  CandidateView,
  DutiesView,
  DutyChange,
  DutyView,
  Guardrails,
  Holder,
  Limits,
  Mode,
  Opt,
  PlanView,
  PromisesView,
  Risk,
  ScoutTarget,
} from "./types";
import { styleOf } from "./dutyLabels";
import "./duties.css";

type Section = "jobs" | "waiting" | "promises" | "plan" | "people" | "log";

const key = (h: Holder) => JSON.stringify(h);

const HOW: [Mode, string, string][] = [
  ["tell", "Do it", "They decide and act within your limits."],
  ["ask", "Ask me first", "They prepare it and wait for your yes."],
  ["suggest", "Just suggest", "They point it out; you decide. One click uses it."],
];

const RISK: [Risk, string][] = [
  ["cautious", "Cautious"],
  ["balanced", "Balanced"],
  ["bold", "Bold"],
];

const TARGETS: [ScoutTarget, string][] = [
  ["first_team", "Better than our first eleven"],
  ["squad", "Good enough for the squad"],
  ["prospect", "Young prospects"],
  ["any", "Anyone who fits the brief"],
];

/** Club-wide rules that belong to one duty's drawer. */
type RuleField = {
  k: keyof Guardrails;
  label: string;
  unit?: string;
  min?: number;
  max?: number;
  tip?: string;
  supportsAuto?: boolean;
  customDefault?: number;
  autoHelp?: string;
};
const RULES: Record<string, RuleField[]> = {
  renewals: [
    { k: "renew_max_rise", label: "Largest wage rise", unit: "%", min: 0, max: 200 },
    { k: "renew_max_years", label: "Longest contract", unit: "years", min: 1, max: 5 },
    { k: "renew_age_limit", label: "Leave players aged", unit: "and over to me", min: 18, max: 45 },
  ],
  incoming_bids: [
    { k: "bid_accept", label: "Accept bids of at least", unit: "% of our valuation", min: 50, max: 250 },
    { k: "bid_reject", label: "Reject bids below", unit: "% (in between, they haggle)", min: 0, max: 250 },
    { k: "protect_key_players", label: "Always ask me about our best eleven" },
    { k: "sell_on_pct", label: "Sell-on clause", unit: "% of the next fee", min: 0, max: 50, tip: "Written into every sale they agree" },
    { k: "buy_back_age", label: "Buy-back clause for players aged", unit: "or under (0 for none)", min: 0, max: 25 },
    { k: "buy_back_pct", label: "Buy-back price", unit: "% of the fee", min: 100, max: 400 },
  ],
  loan_listing: [
    {
      k: "loan_wage_pct",
      label: "Loan clubs pay at least",
      unit: "% of the wage",
      min: 0,
      max: 100,
      supportsAuto: true,
      customDefault: 50,
      autoHelp: "Auto balances youth development against club finances (lower for top prospects, higher for senior or unsolicited loans).",
    },
    { k: "loan_option", label: "Allow an option to buy" },
  ],
  scouting: [{ k: "scout_target", label: "Scouts report on" }],
};

function Skill({ value }: { value: number | null }) {
  if (value === null) return null;
  const cls = value >= 65 ? "high" : value >= 40 ? "mid" : "low";
  return (
    <span className="duty-skill" data-tip="How well they do this job, after any workload penalty">
      <span className="track">
        <span className={`fill ${cls}`} style={{ width: `${value}%` }} />
      </span>
      <span className="num small">{value}</span>
    </span>
  );
}

function TrustMeter({ value, word }: { value: number | null; word?: string | null }) {
  if (value === null) return <span className="muted small">No track record yet</span>;
  const cls = value >= 60 ? "high" : value >= 35 ? "mid" : "low";
  return (
    <span className="trust" data-tip="Trust grows with every job done well and drops after a mistake. Trusted staff slip less often.">
      <span className="track">
        <span className={`fill ${cls}`} style={{ width: `${value}%` }} />
      </span>
      <span className="small">{word ?? value}</span>
    </span>
  );
}

function initials(name: string) {
  return name
    .split(" ")
    .filter(Boolean)
    .slice(0, 2)
    .map((w) => w[0])
    .join("");
}

/** Club > Responsibilities: who does each job, how far they may go alone, and how it is going. */
export default function ResponsibilitiesScreen({ refresh, onChange }: { refresh: number; onChange: () => void }) {
  const [v, setV] = useState<DutiesView | null>(null);
  const [section, setSection] = useState<Section>("jobs");
  const [note, setNote] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [area, setArea] = useState<Area | "all">("all");
  const [onlyHanded, setOnlyHanded] = useState(false);
  const [open, setOpen] = useState<string | null>(null);

  useEffect(() => {
    dutiesApi
      .view()
      .then(setV)
      .catch((e) => setError(String(e)));
  }, [refresh]);

  async function change(c: DutyChange) {
    setError(null);
    setNote(null);
    try {
      const r = await dutiesApi.change(c);
      setV(r.view);
      setNote(r.message);
      onChange();
    } catch (e) {
      setError(String(e));
    }
  }

  if (!v) return error ? <p className="error">{error}</p> : <p className="muted">Loading…</p>;
  const decisions = v.proposals.filter((p) => !p.advice);
  const suggestions = v.proposals.filter((p) => p.advice);
  const stretched = v.people.filter((p) => p.stretched).length;
  const all = v.areas.flatMap((a) => a.duties);
  const areas = v.areas.filter((a) => a.duties.length > 0);

  return (
    <div className="resp">
      <Tabs<Section>
        header
        value={section}
        onChange={setSection}
        tabs={[
          ["jobs", "Jobs", undefined, "Every job at the club: who does it and how far they may go alone"],
          ["waiting", "Waiting for you", decisions.length || undefined, "Decisions and suggestions from your staff"],
          ["promises", "Promises", undefined, "Every promise you have made and how each is going"],
          ["plan", "Squad plan", undefined, "Three seasons ahead: who you will have in each position"],
          ["people", "Staff and trust", stretched ? "!" : undefined, "Each person's jobs, workload, trust and mistakes"],
          ["log", "Activity", undefined, "Everything staff did on your behalf"],
        ]}
      />

      <div className="resp-summary">
        <button className="resp-stat" onClick={() => setSection("jobs")}>
          <span className="num">
            {v.delegated}
            <small> / {all.filter((d) => d.editable).length}</small>
          </span>
          <span className="muted small">jobs handed over</span>
        </button>
        <button className={`resp-stat ${decisions.length ? "hot" : ""}`} onClick={() => setSection("waiting")}>
          <span className="num">{decisions.length}</span>
          <span className="muted small">waiting for you{suggestions.length > 0 ? ` · ${suggestions.length} suggested` : ""}</span>
        </button>
        <button className={`resp-stat ${v.recent_mistakes ? "warn" : ""}`} onClick={() => setSection("people")}>
          <span className="num">{v.recent_mistakes}</span>
          <span className="muted small">mistakes this month</span>
        </button>
        {v.settable > 0 && (
          <div className="resp-presets">
            <span className="muted small">Quick setup</span>
            <div className="seg">
              <button onClick={() => change({ kind: "preset", name: "hands_on" })} data-tip="Keep every job you can">
                Hands-on
              </button>
              <button
                onClick={() => change({ kind: "preset", name: "balanced" })}
                data-tip="Staff run the routine jobs and ask first about money, contracts and players' futures; you keep selection, training and team talks"
              >
                Balanced
              </button>
              <button onClick={() => change({ kind: "preset", name: "hands_off" })} data-tip="Hand every job to the best person for it; they act and tell you">
                Hands-off
              </button>
            </div>
          </div>
        )}
      </div>
      {(note || error) && <p className={error ? "error" : "office-note"}>{error ?? note}</p>}

      {section === "jobs" && (
        <>
          <div className="resp-filter">
            <div className="resp-chips" role="tablist">
              <button className={area === "all" ? "on" : ""} onClick={() => setArea("all")}>
                All
              </button>
              {areas.map((a) => (
                <button key={a.area} className={area === a.area ? "on" : ""} onClick={() => setArea(a.area)}>
                  {a.title}
                  <span className="muted small"> {a.duties.filter((d) => d.holder.kind !== "me").length}/{a.duties.length}</span>
                </button>
              ))}
            </div>
            <label className="check small">
              <input type="checkbox" checked={onlyHanded} onChange={(e) => setOnlyHanded(e.target.checked)} />
              Only jobs handed over
            </label>
          </div>
          {areas
            .filter((a) => area === "all" || a.area === area)
            .map((a) => {
              const rows = a.duties.filter((d) => !onlyHanded || d.holder.kind !== "me");
              if (rows.length === 0) return null;
              return (
                <section className="card resp-area" key={a.area}>
                  <h3>{a.title}</h3>
                  {rows.map((d) => (
                    <JobRow
                      key={d.duty}
                      d={d}
                      open={open === d.duty}
                      onToggle={() => setOpen(open === d.duty ? null : d.duty)}
                      rules={v.rules}
                      rulesEditable={v.rules_editable}
                      onChange={change}
                      onWaiting={() => setSection("waiting")}
                    />
                  ))}
                </section>
              );
            })}
        </>
      )}

      {section === "waiting" && (
        <div className="resp-waiting">
          {v.proposals.length === 0 && (
            <section className="card">
              <p className="muted">Nothing is waiting. Jobs set to "Ask me first" or "Just suggest" bring their ideas here.</p>
            </section>
          )}
          {decisions.length > 0 && <h3>Decisions</h3>}
          {decisions.map((p) => (
            <section className="card resp-proposal" key={p.id}>
              <div className="resp-proposal-meta">
                <span className="muted small">
                  {p.duty_title} · <RichText text={p.from} /> · {niceDate(p.date)}
                  {p.over_limit && (
                    <span className="tag warn" data-tip="It costs more than they may spend alone, so they ask">
                      Over their limit
                    </span>
                  )}
                </span>
                <span className={`small ${p.days_left <= 2 ? "negative" : "muted"}`} data-tip="It lapses if you do not answer">
                  {p.days_left === 0 ? "Lapses today" : `${p.days_left} days left`}
                </span>
              </div>
              <h4>
                <RichText text={p.title} />
              </h4>
              <p>
                <RichText text={p.detail} />
              </p>
              <div className="row end">
                <button className="secondary" onClick={() => change({ kind: "decline", id: p.id })}>No</button>
                <button className="primary" onClick={() => change({ kind: "approve", id: p.id })}>
                  Yes, do it
                </button>
              </div>
            </section>
          ))}
          {suggestions.length > 0 && <h3>Suggestions</h3>}
          {suggestions.map((p) => (
            <section className="card resp-proposal suggestion" key={p.id}>
              <div className="resp-proposal-meta">
                <span className="muted small">
                  {p.duty_title} · <RichText text={p.from} />
                </span>
                <span className="muted small">{p.days_left === 0 ? "Goes today" : `${p.days_left} days`}</span>
              </div>
              <h4>
                <RichText text={p.title} />
              </h4>
              <p className="small">
                <RichText text={p.detail} />
              </p>
              <div className="row end">
                <button className="secondary" onClick={() => change({ kind: "decline", id: p.id })}>Dismiss</button>
                <button className="primary" onClick={() => change({ kind: "approve", id: p.id })}>
                  Use it
                </button>
              </div>
            </section>
          ))}
        </div>
      )}

      {section === "promises" && <PromisesTab refresh={refresh} onAssign={() => setSection("jobs")} />}
      {section === "plan" && <PlanTab refresh={refresh} onChange={change} />}

      {section === "people" && (
        <>
          <div className="resp-people">
            {v.people.map((p) => (
              <section className={`card resp-person ${p.stretched ? "stretched" : ""}`} key={key(p.holder)}>
                <div className="resp-person-head">
                  <span className="avatar">{p.holder.kind === "me" ? "You" : initials(p.name)}</span>
                  <div>
                    <h4>{p.holder.kind === "me" ? "You" : p.name}</h4>
                    <span className="muted small">{p.role}</span>
                  </div>
                </div>
                {p.holder.kind !== "me" && (
                  <div className="resp-person-trust">
                    <TrustMeter value={p.trust} word={p.trust_word} />
                    <span className="muted small">
                      {p.good} done well · {p.mistakes} {p.mistakes === 1 ? "mistake" : "mistakes"}
                    </span>
                  </div>
                )}
                <ul>
                  {p.duties.map((d) => (
                    <li key={d}>{d}</li>
                  ))}
                </ul>
                {p.stretched && <p className="negative small">Stretched: more than {v.comfortable_load} jobs, so each is done a little worse.</p>}
              </section>
            ))}
          </div>
          <section className="card">
            <h3>Mistakes</h3>
            {v.mistakes.length === 0 ? (
              <p className="muted small">None so far. Staff who act alone sometimes get it wrong; the less able and the less trusted slip more, and bold limits raise the stakes.</p>
            ) : (
              <ul className="resp-mistakes">
                {v.mistakes.map((m, i) => (
                  <li key={i}>
                    <span className="muted small nowrap">{niceDate(m.date)}</span>
                    <span>
                      <b>{m.who}</b> {m.text}
                      {m.cost > 0 && <span className="negative small"> ({money(m.cost)})</span>}
                    </span>
                    <span className="muted small">{m.duty_title}</span>
                  </li>
                ))}
              </ul>
            )}
          </section>
        </>
      )}

      {section === "log" && <ActivityTab v={v} />}
    </div>
  );
}

function optionLabel(c: CandidateView) {
  if (c.holder.kind === "me") return "Me";
  return c.name;
}

function JobRow({
  d,
  open,
  onToggle,
  rules,
  rulesEditable,
  onChange,
  onWaiting,
}: {
  d: DutyView;
  open: boolean;
  onToggle: () => void;
  rules: Guardrails;
  rulesEditable: boolean;
  onChange: (c: DutyChange) => void;
  onWaiting: () => void;
}) {
  const [label, cls] = styleOf(d);
  const mine = d.holder.kind === "me";
  return (
    <div className={`resp-job ${open ? "open" : ""} ${d.editable ? "" : "locked"}`}>
      <button className="resp-job-row" onClick={onToggle} aria-expanded={open}>
        <span className="resp-job-what">
          <span className="resp-job-title">{d.title}</span>
          <span className="muted small resp-job-detail">{d.detail}</span>
        </span>
        <span className="resp-job-who">
          {mine ? (
            <span className="muted">You</span>
          ) : (
            <>
              <span className="avatar small">{initials(d.holder_name)}</span>
              <span className="resp-job-name">
                {d.holder_name}
                <span className="muted small">{d.holder_role}</span>
              </span>
            </>
          )}
        </span>
        <span className="resp-job-how">
          <span className={`pill ${cls}`}>{label}</span>
          {d.pending > 0 && (
            <span
              className="tag hot"
              onClick={(e) => {
                e.stopPropagation();
                onWaiting();
              }}
            >
              {d.pending} waiting
            </span>
          )}
          {!d.editable && (
            <span className="lock" aria-hidden data-tip={d.locked ?? undefined}>
              🔒
            </span>
          )}
        </span>
        <span className="chev" aria-hidden>
          {open ? "▾" : "▸"}
        </span>
      </button>
      {open && <JobDrawer d={d} rules={rules} rulesEditable={rulesEditable} onChange={onChange} />}
    </div>
  );
}

function JobDrawer({ d, rules, rulesEditable, onChange }: { d: DutyView; rules: Guardrails; rulesEditable: boolean; onChange: (c: DutyChange) => void }) {
  const [limits, setLimits] = useState<Limits>(d.limits);
  const [r, setR] = useState<Guardrails>(rules);
  useEffect(() => setLimits(d.limits), [d.limits]);
  useEffect(() => setR(rules), [rules]);
  const mine = d.holder.kind === "me";
  const ruleFields = RULES[d.duty] ?? [];
  const dirty = JSON.stringify(limits) !== JSON.stringify(d.limits);
  const rulesDirty = JSON.stringify(r) !== JSON.stringify(rules);
  const value = (o: Opt) => limits.opts[o.key] ?? o.default;
  const setOpt = (o: Opt, n: number) => {
    const next = o.supports_auto && n < 0 ? -1 : Math.max(o.min, Math.min(o.max, n));
    setLimits({ ...limits, opts: { ...limits.opts, [o.key]: next } });
  };
  const tellMe = d.mode !== "quiet";
  const doIt = d.mode === "tell" || d.mode === "quiet";

  if (!d.editable) {
    return (
      <div className="resp-drawer">
        <p className="muted small">{d.locked}</p>
      </div>
    );
  }
  return (
    <div className="resp-drawer">
      <div className="resp-col">
        <h5>Who does it</h5>
        <div className="resp-who-list" role="radiogroup">
          {d.candidates.map((c) => {
            const on = key(c.holder) === key(d.holder);
            return (
              <button key={key(c.holder)} role="radio" aria-checked={on} className={`resp-who ${on ? "on" : ""}`} onClick={() => !on && onChange({ kind: "assign", duty: d.duty, holder: c.holder })}>
                <span className="resp-who-name">
                  {optionLabel(c)}
                  {c.holder.kind !== "me" && <span className="muted small"> {c.role}</span>}
                </span>
                <Skill value={c.competence} />
                {c.load > 0 && c.holder.kind !== "me" && <span className="muted small nowrap">{c.load} {c.load === 1 ? "job" : "jobs"}</span>}
              </button>
            );
          })}
        </div>
        {d.specialist && !d.has_specialist && (
          <p className="muted small">A {d.specialist.toLowerCase()} does this best, and the club has none. Hire one on the Staff screen.</p>
        )}
      </div>

      {!mine && (
        <div className="resp-col">
          <h5>How</h5>
          {d.has_modes ? (
            <>
              <div className="resp-how">
                {HOW.map(([m, t, help]) => {
                  const on = m === "tell" ? doIt : d.mode === m;
                  return (
                    <button key={m} className={`resp-how-card ${on ? "on" : ""}`} onClick={() => !on && onChange({ kind: "mode", duty: d.duty, mode: m })}>
                      <b>{t}</b>
                      <span className="small muted">{help}</span>
                    </button>
                  );
                })}
              </div>
              {doIt && (
                <label className="check small">
                  <input type="checkbox" checked={tellMe} onChange={(e) => onChange({ kind: "mode", duty: d.duty, mode: e.target.checked ? "tell" : "quiet" })} />
                  Send me a message each time
                </label>
              )}
            </>
          ) : (
            <p className="small muted">
              {d.kind === "live"
                ? "Done live during your matches, within the limits here. You can still step in at any time."
                : d.kind === "report"
                  ? "They send you a report; nothing to approve."
                  : "They handle it and note each change in the activity log."}
            </p>
          )}

          {(d.spends || d.risky) && <h5>Limits</h5>}
          {d.spends && (
            <label className="resp-field" data-tip="Anything above this comes to you first, whatever the setting above">
              {d.spend_label}
              <span className="row">
                <input
                  type="number"
                  min={0}
                  step={1000}
                  value={limits.spend ?? d.spend_default ?? 0}
                  onChange={(e) => setLimits({ ...limits, spend: Math.max(0, Number(e.target.value)) })}
                />
                <span className="muted small">{money(limits.spend ?? d.spend_default ?? 0)}</span>
              </span>
            </label>
          )}
          {d.risky && (
            <div className="resp-field">
              <span data-tip={d.risk_help}>Risk</span>
              <div className="seg">
                {RISK.map(([k, t]) => (
                  <button key={k} className={limits.risk === k ? "on" : ""} onClick={() => setLimits({ ...limits, risk: k })}>
                    {t}
                  </button>
                ))}
              </div>
              <span className="muted small">{d.risk_help}</span>
            </div>
          )}
        </div>
      )}

      {!mine && (d.options.length > 0 || ruleFields.length > 0) && (
        <div className="resp-col">
          <h5>Rules</h5>
          {d.options.map((o) => (
            <div className="resp-field" key={o.key} data-tip={o.help}>
              {o.toggle ? (
                <label className="check">
                  <input type="checkbox" checked={value(o) !== 0} onChange={(e) => setOpt(o, e.target.checked ? 1 : 0)} />
                  {o.label}
                </label>
              ) : o.choices.length > 0 ? (
                <>
                  <span>{o.label}</span>
                  <div className="seg">
                    {o.choices.map((c, i) => (
                      <button key={c} className={value(o) === o.min + i ? "on" : ""} onClick={() => setOpt(o, o.min + i)}>
                        {c}
                      </button>
                    ))}
                  </div>
                </>
              ) : o.supports_auto ? (
                <>
                  <span>{o.label}</span>
                  <div className="resp-auto-row">
                    <div className="seg" role="group" aria-label={o.label}>
                      <button type="button" className={value(o) < 0 ? "on" : ""} onClick={() => setOpt(o, -1)}>
                        Auto
                      </button>
                      <button
                        type="button"
                        className={value(o) >= 0 ? "on" : ""}
                        onClick={() => value(o) < 0 && setOpt(o, o.custom_default ?? Math.max(o.min, 25))}
                      >
                        Custom
                      </button>
                    </div>
                    {value(o) >= 0 && (
                      <span className="row">
                        <input
                          type="number"
                          min={o.min}
                          max={o.max}
                          aria-label={`${o.label} custom value`}
                          value={value(o)}
                          onChange={(e) => setOpt(o, Number(e.target.value))}
                        />
                        <span className="muted small">{o.unit}</span>
                      </span>
                    )}
                  </div>
                  {value(o) < 0 && o.auto_help && <span className="muted small resp-auto-note">{o.auto_help}</span>}
                </>
              ) : (
                <label>
                  <span>{o.label}</span>
                  <span className="row">
                    <input type="number" min={o.min} max={o.max} value={value(o)} onChange={(e) => setOpt(o, Number(e.target.value))} />
                    <span className="muted small">{o.unit}</span>
                  </span>
                </label>
              )}
            </div>
          ))}
          {ruleFields.length > 0 && (
            <fieldset className="resp-rules" disabled={!rulesEditable}>
              {ruleFields.map((f) =>
                f.k === "scout_target" ? (
                  <label className="resp-field" key={f.k}>
                    <span>{f.label}</span>
                    <select value={r.scout_target} onChange={(e) => setR({ ...r, scout_target: e.target.value as ScoutTarget })}>
                      {TARGETS.map(([k, t]) => (
                        <option key={k} value={k}>
                          {t}
                        </option>
                      ))}
                    </select>
                  </label>
                ) : typeof r[f.k] === "boolean" ? (
                  <label className="check" key={f.k}>
                    <input type="checkbox" checked={r[f.k] as boolean} onChange={(e) => setR({ ...r, [f.k]: e.target.checked })} />
                    {f.label}
                  </label>
                ) : f.supportsAuto ? (
                  <div className="resp-field" key={f.k} data-tip={f.tip}>
                    <span>{f.label}</span>
                    <div className="resp-auto-row">
                      <div className="seg" role="group" aria-label={f.label}>
                        <button type="button" className={r[f.k] === null ? "on" : ""} onClick={() => setR({ ...r, [f.k]: null })}>
                          Auto
                        </button>
                        <button
                          type="button"
                          className={r[f.k] !== null ? "on" : ""}
                          onClick={() => r[f.k] === null && setR({ ...r, [f.k]: f.customDefault ?? 50 })}
                        >
                          Custom
                        </button>
                      </div>
                      {r[f.k] !== null && (
                        <span className="row">
                          <input
                            type="number"
                            min={f.min}
                            max={f.max}
                            aria-label={`${f.label} custom value`}
                            value={r[f.k] as number}
                            onChange={(e) => {
                              const raw = Number(e.target.value);
                              const clamped = Math.max(f.min ?? 0, Math.min(f.max ?? 100, Number.isFinite(raw) ? raw : 0));
                              setR({ ...r, [f.k]: clamped });
                            }}
                          />
                          <span className="muted small">{f.unit}</span>
                        </span>
                      )}
                    </div>
                    {r[f.k] === null && f.autoHelp && <span className="muted small resp-auto-note">{f.autoHelp}</span>}
                  </div>
                ) : (
                  <label className="resp-field" key={f.k} data-tip={f.tip}>
                    <span>{f.label}</span>
                    <span className="row">
                      <input type="number" min={f.min} max={f.max} value={r[f.k] as number} onChange={(e) => setR({ ...r, [f.k]: Number(e.target.value) })} />
                      <span className="muted small">{f.unit}</span>
                    </span>
                  </label>
                ),
              )}
              {rulesDirty && (
                <div className="row end">
                  <button className="secondary" onClick={() => setR(rules)}>Undo</button>
                  <button className="primary" onClick={() => onChange({ kind: "rules", rules: r })}>
                    Save club rules
                  </button>
                </div>
              )}
            </fieldset>
          )}
        </div>
      )}

      {!mine && (
        <div className="resp-foot">
          <span className="small">
            <span className="muted">Trust </span>
            <TrustMeter value={d.trust} />
          </span>
          {d.mistake_chance !== null && (
            <span className="small muted" data-tip="Each time they act alone. Ability, trust and the risk you allow change it.">
              Slips about {Math.max(1, Math.round(d.mistake_chance))} times in 100
            </span>
          )}
          {d.recent.length > 0 && (
            <span className="small muted resp-recent" data-tip={d.recent.join("\n")}>
              Last: {d.recent[0]}
            </span>
          )}
          {dirty && (
            <span className="row end grow">
              <button className="secondary" onClick={() => setLimits(d.limits)}>Undo</button>
              <button className="primary" onClick={() => onChange({ kind: "limits", duty: d.duty, limits })}>
                Save
              </button>
            </span>
          )}
        </div>
      )}
    </div>
  );
}

function PromisesTab({ refresh, onAssign }: { refresh: number; onAssign: () => void }) {
  const [p, setP] = useState<PromisesView | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    dutiesApi
      .promises()
      .then(setP)
      .catch((e) => setError(String(e)));
  }, [refresh]);
  if (!p) return error ? <p className="error">{error}</p> : <p className="muted">Loading…</p>;
  const HEALTH: Record<string, [string, string]> = {
    on_track: ["On track", "is-ok"],
    due_soon: ["Due soon", "is-warn"],
    at_risk: ["At risk", "is-bad"],
  };
  return (
    <>
      <div className="resp-summary">
        <div className="resp-stat">
          <span className="num">{p.open.length}</span>
          <span className="muted small">open</span>
        </div>
        <div className="resp-stat">
          <span className="num positive">{p.kept}</span>
          <span className="muted small">kept</span>
        </div>
        <div className="resp-stat">
          <span className="num negative">{p.broken}</span>
          <span className="muted small">broken</span>
        </div>
        <p className="muted small grow">
          {p.delegated ? (
            <>
              <b>{p.who}</b> keeps track: reminders a week before each falls due, and players promised football are picked when they fall behind.
            </>
          ) : (
            <>
              You keep track yourself.{" "}
              <button className="link small" onClick={onAssign}>
                Hand it to someone
              </button>{" "}
              (the "Keep track of promises" job) for reminders and picks.
            </>
          )}
        </p>
      </div>
      <section className="card">
        {p.open.length === 0 ? (
          <p className="muted">No open promises. Promises you make in talks, meetings and contract talks show here.</p>
        ) : (
          <table className="resp-table">
            <thead>
              <tr>
                <th>To</th>
                <th>Promise</th>
                <th>Due</th>
                <th>How it is going</th>
                <th data-tip="Team-mates close to him who will notice if it is broken">Watching</th>
              </tr>
            </thead>
            <tbody>
              {p.open.map((r) => {
                const [h, c] = HEALTH[r.health] ?? ["", ""];
                return (
                  <tr key={r.id}>
                    <td>
                      <b>{r.to}</b>
                      <div className="muted small">{r.to_kind}</div>
                    </td>
                    <td>{r.text}</td>
                    <td className="nowrap">
                      {r.due ? niceDate(r.due) : "No date"}
                      {r.days_left !== null && <div className="muted small">{r.days_left} days</div>}
                    </td>
                    <td>
                      {h && <span className={`pill ${c}`}>{h}</span>}
                      {r.progress && <div className="small muted">{r.progress}</div>}
                    </td>
                    <td className="small">{r.watchers.length ? r.watchers.join(", ") : <span className="muted">-</span>}</td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        )}
      </section>
      {p.settled.length > 0 && (
        <section className="card">
          <h3>Settled this year</h3>
          <ul className="resp-settled">
            {p.settled.map((r) => (
              <li key={r.id}>
                <span className={`pill ${r.status === "broken" ? "is-bad" : "is-ok"}`}>{r.status === "broken" ? "Broken" : "Kept"}</span>
                <span>
                  <b>{r.to}</b>: {r.text}
                </span>
                <span className="muted small nowrap">{niceDate(r.made)}</span>
              </li>
            ))}
          </ul>
        </section>
      )}
    </>
  );
}

function PlanTab({ refresh, onChange }: { refresh: number; onChange: (c: DutyChange) => void }) {
  const [p, setP] = useState<PlanView | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    dutiesApi
      .plan()
      .then(setP)
      .catch((e) => setError(String(e)));
  }, [refresh]);
  if (!p) return error ? <p className="error">{error}</p> : <p className="muted">Loading…</p>;
  return (
    <>
      <div className="resp-summary">
        <p className="muted small grow">
          Who you will have in each part of the side for the next three seasons, as contracts run out, players age and prospects grow. A player counts when he is
          near the level of your first eleven ({p.level}).{" "}
          {p.delegated ? (
            <>
              <b>{p.who}</b> keeps the plan and warns you about gaps.
            </>
          ) : (
            "Hand \"Keep a three-year squad plan\" to your director of football and he keeps it up to date and warns you about gaps."
          )}
        </p>
      </div>
      {p.gaps.length > 0 && (
        <section className="card resp-gaps">
          <h3>Gaps</h3>
          <ul>
            {p.gaps.map((g, i) => (
              <li key={i}>
                <span className="pill is-bad">{g.season}</span> <b>{g.group}</b>: {g.short} short. <span className="muted">{g.why}</span>
              </li>
            ))}
          </ul>
        </section>
      )}
      <section className="card resp-plan">
        <div className="resp-plan-grid" style={{ gridTemplateColumns: `140px repeat(${p.seasons.length}, 1fr)` }}>
          <span />
          {p.seasons.map((s) => (
            <b key={s} className="resp-plan-season">
              {s}
            </b>
          ))}
          {p.rows.map((r) => (
            <PlanRowView key={r.key} r={r} />
          ))}
        </div>
      </section>
      {p.buy_backs.length > 0 && (
        <section className="card">
          <h3>Buy-back clauses</h3>
          <ul className="resp-settled">
            {p.buy_backs.map((b) => (
              <li key={b.player_id}>
                <span>
                  <b>{b.name}</b> for {money(b.price)}
                </span>
                <span className="muted small">until {niceDate(b.until)}</span>
                <button onClick={() => onChange({ kind: "buy_back", player_id: b.player_id })}>Bring him back</button>
              </li>
            ))}
          </ul>
        </section>
      )}
    </>
  );
}

function PlanRowView({ r }: { r: PlanView["rows"][number] }) {
  return (
    <>
      <span className="resp-plan-label">
        <b>{r.label}</b>
        <span className="muted small">need {r.need}</span>
      </span>
      {r.seasons.map((c, i) => (
        <div key={i} className={`resp-plan-cell ${c.status}`}>
          <span className="small resp-plan-count">
            {c.good}/{c.need}
          </span>
          {c.players.map((pl) => (
            <span key={pl.id} className={`resp-plan-player ${pl.counts ? "" : "faint"}`} data-tip={`${pl.position}, ${pl.age}, about ${pl.ability}${pl.flag ? ` · ${pl.flag}` : ""}`}>
              {pl.name}
              {pl.flag && <span className="flag">{pl.flag}</span>}
            </span>
          ))}
        </div>
      ))}
    </>
  );
}

function ActivityTab({ v }: { v: DutiesView }) {
  const [duty, setDuty] = useState("all");
  const titles = useMemo(() => Array.from(new Set(v.log.map((l) => l.duty_title))).sort(), [v.log]);
  const rows = v.log.filter((l) => duty === "all" || l.duty_title === duty);
  return (
    <section className="card">
      {v.log.length === 0 ? (
        <p className="muted">Nothing yet. Every action staff take for you, and every proposal you answer, is written here.</p>
      ) : (
        <>
          <div className="row">
            <select value={duty} onChange={(e) => setDuty(e.target.value)} aria-label="Filter by job">
              <option value="all">All jobs</option>
              {titles.map((t) => (
                <option key={t} value={t}>
                  {t}
                </option>
              ))}
            </select>
            <span className="muted small">{rows.length} entries</span>
          </div>
          <table className="resp-table">
            <thead>
              <tr>
                <th>Date</th>
                <th>Job</th>
                <th>Who</th>
                <th>What happened</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((l, i) => (
                <tr key={i}>
                  <td className="nowrap">{niceDate(l.date)}</td>
                  <td>{l.duty_title}</td>
                  <td>{l.who}</td>
                  <td>{l.text}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </>
      )}
    </section>
  );
}
