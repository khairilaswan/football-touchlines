import { useEffect, useState } from "react";
import { money, niceDate } from "../api";
import Modal from "../ui/Modal";
import Tabs from "../ui/Tabs";
import { boardApi } from "./api";
import type { Answer, BoardAction, BoardView, BudgetKind, ObjectiveView, RequestView, Status, Tone } from "./types";
import "./board.css";

type Section = "overview" | "objectives" | "money" | "log";

const STATUS_TONE: Record<Status, Tone> = {
  pending: "",
  on_course: "good",
  behind: "ok",
  at_risk: "bad",
  met: "good",
  failed: "bad",
};

const OUTCOME: Record<string, string> = {
  pending: "Waiting",
  approved: "Approved",
  partial: "Part approved",
  declined: "Declined",
  lapsed: "No answer",
};

/** Confidence 0–100 with the warning, ultimatum and dismissal lines marked. */
function Meter({ v }: { v: BoardView }) {
  const tone = v.confidence >= v.warn_at + 10 ? "good" : v.confidence >= v.warn_at ? "ok" : "bad";
  const marks: [number, string][] =
    v.judged === "none"
      ? []
      : [
          [v.sack_at, v.judged === "you" ? "Dismissal" : "Board wants a change"],
          [v.ultimatum_at, "Ultimatum"],
          [v.warn_at, "Warning"],
        ];
  return (
    <div className="board-meter" data-tip="Board confidence, 0 to 100. Results move it after every match; objectives and the league table each month.">
      <div className="board-meter-track">
        <div className={`board-meter-fill ${tone}`} style={{ width: `${Math.max(2, v.confidence)}%` }} />
        {marks.map(([at, label]) => (
          <span key={label} className="board-meter-mark" style={{ left: `${at}%` }} data-tip={`${label} below ${Math.round(at)}%`} />
        ))}
      </div>
      <div className="board-meter-scale muted small">
        <span>0</span>
        <span>50</span>
        <span>100</span>
      </div>
    </div>
  );
}

/** Weekly confidence as a small line chart. */
function Trend({ points }: { points: [string, number][] }) {
  if (points.length < 2) return <p className="muted small">The trend fills in week by week.</p>;
  const w = 320;
  const h = 70;
  const x = (i: number) => (i / (points.length - 1)) * w;
  const y = (c: number) => h - (c / 100) * h;
  const d = points.map(([, c], i) => `${i === 0 ? "M" : "L"}${x(i).toFixed(1)},${y(c).toFixed(1)}`).join(" ");
  const first = points[0][0];
  const last = points[points.length - 1][0];
  return (
    <figure className="board-trend">
      <svg viewBox={`0 0 ${w} ${h}`} preserveAspectRatio="none" role="img" aria-label="Board confidence by week">
        <line x1={0} x2={w} y1={y(50)} y2={y(50)} className="mid" />
        <path d={d} />
      </svg>
      <figcaption className="muted small">
        <span>{niceDate(first, false)}</span>
        <span>{niceDate(last, false)}</span>
      </figcaption>
    </figure>
  );
}

function Objective({ o, editable, onTarget }: { o: ObjectiveView; editable: boolean; onTarget: (t: number) => void }) {
  return (
    <li className={`board-objective tone-${STATUS_TONE[o.status] || "none"}`}>
      <div className="board-objective-main">
        <strong>{o.title}</strong>
        <span className="muted small">{o.progress}</span>
      </div>
      <span className={`tag imp-${o.importance}`} data-tip="How much this weighs with the board">
        {o.importance_label}
      </span>
      <span className={`tag ${STATUS_TONE[o.status]}`}>{o.status_label}</span>
      {editable && o.options.length > 0 && (
        <select value={o.target} onChange={(e) => onTarget(Number(e.target.value))} aria-label="Target" data-tip="Change the target (until six league games are played)">
          {o.options.map(([value, label]) => (
            <option key={value} value={value}>
              {label}
            </option>
          ))}
        </select>
      )}
    </li>
  );
}

function RequestRow({ r, onAnswer }: { r: RequestView; onAnswer: (a: Answer) => void }) {
  const what = r.kind === "transfer" ? `${money(r.amount)} transfer budget` : `${money(r.amount)}/wk wage budget`;
  return (
    <tr className={r.waiting ? "waiting" : ""}>
      <td className="nowrap">{niceDate(r.date, false)}</td>
      <td>{r.from}</td>
      <td>
        <div>{what}</div>
        {r.reason && <div className="muted small">{r.reason}</div>}
      </td>
      <td>
        {r.waiting ? (
          <div className="board-answer">
            <button className="small" onClick={() => onAnswer("approve")}>
              Approve
            </button>
            <button className="secondary small" onClick={() => onAnswer("half")}>
              Half
            </button>
            <button className="secondary small" onClick={() => onAnswer("decline")}>
              Decline
            </button>
          </div>
        ) : (
          <>
            <div>
              {OUTCOME[r.outcome]}
              {r.granted > 0 && r.outcome !== "approved" ? ` (${money(r.granted)}${r.kind === "wage" ? "/wk" : ""})` : ""}
            </div>
            {r.reply && <div className="muted small">{r.reply}</div>}
          </>
        )}
      </td>
    </tr>
  );
}

/** Club > Board: confidence, job security, season objectives and budget requests. */
export default function BoardPanel({ refresh, onChange }: { refresh: number; onChange: () => void }) {
  const [v, setV] = useState<BoardView | null>(null);
  const [section, setSection] = useState<Section>("overview");
  const [note, setNote] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [kind, setKind] = useState<BudgetKind>("transfer");
  const [amount, setAmount] = useState("");
  const [reason, setReason] = useState("");
  const [confirmSack, setConfirmSack] = useState(false);

  useEffect(() => {
    boardApi.view().then(setV).catch((e) => setError(String(e)));
  }, [refresh]);

  async function act(action: BoardAction) {
    setError(null);
    setNote(null);
    try {
      const r = await boardApi.act(action);
      setV(r.view);
      setNote(r.message);
      onChange();
    } catch (e) {
      setError(String(e));
    }
  }

  if (!v) return <p className="muted">{error ?? "Loading…"}</p>;
  const cooldown = kind === "transfer" ? v.cooldown_transfer : v.cooldown_wage;
  const trend = Math.round(v.trend);
  const youJudged = v.judged === "you";

  return (
    <>
      <header className="page-head spread">
        <h1>Board</h1>
        {note && <span className="muted">{note}</span>}
        {error && <span className="error">{error}</span>}
      </header>
      <Tabs header
        tabs={[
          ["overview", "Overview", v.ultimatum ? "!" : undefined, "Confidence, job security and what the board looks at"],
          ["objectives", "Objectives", undefined, "This season's targets"],
          ["money", "Budget requests", v.waiting || undefined, "Ask the board for money, or answer the manager"],
          ["log", "Board log", undefined, "What the board said and did"],
        ]}
        value={section}
        onChange={setSection}
      />

      {section === "overview" && (
        <>
          <div className="board-top">
            <section className="card board-confidence">
              <h3>Board confidence</h3>
              <p className="big">
                {Math.round(v.confidence)}%{" "}
                {trend !== 0 && (
                  <small className={trend > 0 ? "good" : "negative"} data-tip="Change over the last four weeks">
                    {trend > 0 ? "▲" : "▼"} {Math.abs(trend)}
                  </small>
                )}
              </p>
              <Meter v={v} />
              <Trend points={v.history} />
            </section>
            <section className={`card board-security tone-${v.security_tone || "none"}`}>
              <h3>{youJudged ? "Your job security" : v.manager ? "The manager's job security" : "Your position"}</h3>
              <p className={`big ${v.security_tone === "bad" ? "negative" : ""}`}>{v.judged === "none" ? "Owner" : v.security}</p>
              <p>{v.security_text}</p>
              {v.ultimatum && (
                <div className="board-ultimatum" data-tip="League games since the ultimatum began">
                  <strong>Ultimatum:</strong> {v.ultimatum.points_needed} points from {v.ultimatum.matches} league games.
                  <div className="board-ultimatum-games">
                    {Array.from({ length: v.ultimatum.matches }, (_, i) => (
                      <span key={i} className={i < v.ultimatum!.played ? "played" : ""} />
                    ))}
                    <span className="muted small">
                      {v.ultimatum.points} points from {v.ultimatum.played} played
                    </span>
                  </div>
                </div>
              )}
              {v.manager && (
                <dl>
                  <dt>Manager</dt>
                  <dd>{v.manager.name}</dd>
                  {v.manager.since && (
                    <>
                      <dt>In charge since</dt>
                      <dd>{niceDate(v.manager.since)}</dd>
                    </>
                  )}
                </dl>
              )}
              {v.can_sack && v.manager && (
                <button className="secondary danger" onClick={() => setConfirmSack(true)}>
                  Sack {v.manager.name}
                </button>
              )}
            </section>
            <section className="card">
              <h3>The chairman</h3>
              <p className="big">{v.chair}</p>
              <dl>
                <dt>Patience</dt>
                <dd data-tip="Patient chairmen warn later and sack later">{v.patience}</dd>
                <dt>Ambition</dt>
                <dd data-tip="Ambitious chairmen set higher targets and back requests with their own money">{v.ambition}</dd>
              </dl>
            </section>
          </div>
          <h3>What the board looks at</h3>
          <div className="board-factors">
            {v.factors.map((f) => (
              <div key={f.label} className={`card board-factor tone-${f.tone || "none"}`}>
                <span className="muted small">{f.label}</span>
                <strong>{f.value}</strong>
              </div>
            ))}
          </div>
          {v.ledger && v.ledger.length > 0 && (
            <section className="card">
              <h3>Why confidence moved</h3>
              <ul className="board-last">
                {v.ledger.slice(0, 12).map((entry, i) => (
                  <li key={`${entry.date}-${i}`} className={entry.delta >= 0 ? "good" : "negative"}>
                    <span className="muted small">{entry.date}</span>{" "}
                    <strong>
                      {entry.delta >= 0 ? "+" : ""}
                      {entry.delta.toFixed(1)}%
                    </strong>{" "}
                    — {entry.source}
                  </li>
                ))}
              </ul>
            </section>
          )}
        </>
      )}

      {section === "objectives" && (
        <>
          <p className="muted">
            {v.objectives_editable
              ? "As owner you set the targets. You can change them until six league games are played."
              : "Set by the board at the start of the season. Each one is graded when the season ends, and the result moves the board's confidence."}
          </p>
          <ul className="board-objectives">
            {v.objectives.map((o) => (
              <Objective key={o.id} o={o} editable={v.objectives_editable} onTarget={(t) => act({ action: "set_target", id: o.id, target: t })} />
            ))}
          </ul>
          {v.last_season.length > 0 && (
            <>
              <h3>Last season</h3>
              <ul className="board-last">
                {v.last_season.map(([year, title, met], i) => (
                  <li key={`${year}-${i}`} className={met ? "good" : "negative"}>
                    {met ? "✓" : "✗"} {title}
                  </li>
                ))}
              </ul>
            </>
          )}
        </>
      )}

      {section === "money" && (
        <>
          <div className="cards">
            <section className="card">
              <h3>Transfer budget</h3>
              <p className="big">{money(v.transfer_budget)}</p>
            </section>
            <section className="card">
              <h3>Wages</h3>
              <p className={`big ${v.wage_bill > v.wage_budget ? "negative" : ""}`}>{money(v.wage_bill)}/wk</p>
              <p className="muted small">Budget {money(v.wage_budget)}/wk</p>
            </section>
            <section className="card">
              <h3>In the bank</h3>
              <p className={`big ${v.balance < 0 ? "negative" : ""}`}>{money(v.balance)}</p>
            </section>
          </div>
          {v.can_request ? (
            <section className="card board-request">
              <h3>Ask the board</h3>
              <p className="muted small">
                The board weighs its confidence in you, the money in the bank and the owner's wealth. One request of each kind a month.
                {v.request_note ? ` ${v.request_note}` : ""}
              </p>
              <div className="board-request-row">
                <select value={kind} onChange={(e) => setKind(e.target.value as BudgetKind)} aria-label="Kind">
                  <option value="transfer">More transfer budget</option>
                  <option value="wage">More weekly wage budget</option>
                </select>
                <input
                  value={amount}
                  inputMode="numeric"
                  placeholder={kind === "transfer" ? "500000" : "5000"}
                  onChange={(e) => setAmount(e.target.value.replace(/[^0-9]/g, ""))}
                  aria-label="Amount (£)"
                />
                <input value={reason} placeholder="What it's for (optional)" onChange={(e) => setReason(e.target.value)} aria-label="Reason" />
                <button
                  disabled={!amount || cooldown > 0}
                  data-tip={cooldown > 0 ? `You can ask again in ${cooldown} days` : undefined}
                  onClick={() => act({ action: "request", kind, amount: Number(amount), reason }).then(() => {
                    setAmount("");
                    setReason("");
                  })}
                >
                  Send request
                </button>
              </div>
            </section>
          ) : (
            <p className="muted">{v.request_note}</p>
          )}
          {v.requests.length > 0 ? (
            <table className="board-requests">
              <thead>
                <tr>
                  <th>Date</th>
                  <th>From</th>
                  <th>Request</th>
                  <th>Answer</th>
                </tr>
              </thead>
              <tbody>
                {v.requests.map((r) => (
                  <RequestRow key={r.id} r={r} onAnswer={(answer) => act({ action: "answer", id: r.id, answer })} />
                ))}
              </tbody>
            </table>
          ) : (
            <p className="muted small">No requests yet this career.</p>
          )}
        </>
      )}

      {section === "log" &&
        (v.notes.length > 0 ? (
          <table className="board-log">
            <tbody>
              {v.notes.map((n, i) => (
                <tr key={i}>
                  <td className="nowrap muted">{niceDate(n.date)}</td>
                  <td className={n.tone === "bad" ? "negative" : n.tone === "good" ? "good" : ""}>{n.text}</td>
                </tr>
              ))}
            </tbody>
          </table>
        ) : (
          <p className="muted">Nothing yet.</p>
        ))}

      {confirmSack && v.manager && (
        <Modal
          title={`Sack ${v.manager.name}?`}
          onClose={() => setConfirmSack(false)}
          footer={
            <>
              <button className="secondary" onClick={() => setConfirmSack(false)}>
                Keep faith
              </button>
              <button
                className="danger"
                onClick={() => {
                  setConfirmSack(false);
                  act({ action: "sack_manager" });
                }}
              >
                Sack the manager
              </button>
            </>
          }
        >
          <p>
            The best manager without a club takes over straight away.
            {v.manager.compensation > 0 && ` ${v.manager.name} is owed ${money(v.manager.compensation)} in compensation.`} You can still appoint someone
            else from the Club screen.
          </p>
        </Modal>
      )}
    </>
  );
}
