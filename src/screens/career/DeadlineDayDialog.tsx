import { useEffect, useState } from "react";
import { api, money, niceDate } from "../../api";
import type { DeadlineDayView, Id } from "../../types";
import Modal from "../../ui/Modal";
import { ClubLink, PlayerLink } from "../../ui/GameNav";

/**
 * Transfer Deadline Day live event screen: hour-by-hour countdown from 09:00
 * to 23:00 with live breaking ticker, incoming late bids, and agent tips.
 */
export default function DeadlineDayDialog({
  onClose,
  onApproach,
  onChange,
}: {
  onClose: () => void;
  onApproach: (playerId: Id) => void;
  onChange: () => void;
}) {
  const [view, setView] = useState<DeadlineDayView | null>(null);
  const [hour, setHour] = useState(9);
  const [ticker, setTicker] = useState<string[]>(["09:00 — Transfer Deadline Day is underway! Clubs have until 23:00 to complete signings."]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const load = (h: number) => {
    api
      .deadlineDayView(h)
      .then((v) => {
        setView(v);
        setHour(v.hour);
      })
      .catch((e) => setError(String(e)));
  };

  useEffect(() => {
    load(9);
  }, []);

  const stepHour = async () => {
    if (busy || hour >= 23) return;
    setBusy(true);
    setError(null);
    try {
      const next = await api.deadlineDayStep(hour);
      setView(next);
      setHour(next.hour);
      if (next.ticker.length > 0) {
        setTicker((prev) => [...next.ticker, ...prev].slice(0, 40));
      }
      onChange();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const skipToClose = async () => {
    if (busy || hour >= 23) return;
    setBusy(true);
    setError(null);
    try {
      let cur = hour;
      let last = view;
      const lines: string[] = [];
      while (cur < 23) {
        const next = await api.deadlineDayStep(cur);
        last = next;
        cur = next.hour;
        lines.unshift(...next.ticker);
        if (next.open_deals.some((d) => d.stage === "awaiting_user")) break;
      }
      if (last) setView(last);
      setHour(cur);
      if (lines.length > 0) setTicker((prev) => [...lines, ...prev].slice(0, 50));
      onChange();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const respondBid = async (dealId: number, accept: boolean) => {
    setBusy(true);
    try {
      await api.answerBid(dealId, accept ? "accept" : "reject", null);
      setTicker((prev) => [`${String(hour).padStart(2, "0")}:00 — You ${accept ? "accepted" : "rejected"} an incoming bid.`, ...prev]);
      load(hour);
      onChange();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const hoursLeft = Math.max(0, 23 - hour);

  return (
    <Modal title="Transfer Deadline Day" size="huge" onClose={onClose}>
      {error && <p className="error">{error}</p>}
      {!view ? (
        <p className="muted">Opening the deadline day desk…</p>
      ) : (
        <div className="deadline-wrap">
          <div className="deadline-banner">
            <div>
              <span className="deadline-clock">{String(view.hour).padStart(2, "0")}:00</span>
              <strong style={{ marginLeft: 10 }}>{view.window_name}</strong>
              <span className="muted small" style={{ marginLeft: 8 }}>
                {niceDate(view.date)} · {view.closed ? "WINDOW CLOSED" : `${hoursLeft}h remaining`}
              </span>
            </div>
            <div className="row tight">
              <span className="small muted">
                Budget <strong>{money(view.transfer_budget)}</strong> · Wage room <strong>{money(view.wage_room)}/wk</strong>
              </span>
              {!view.closed ? (
                <>
                  <button className="primary" disabled={busy} onClick={stepHour}>
                    {busy ? "Simulating…" : "Advance 1 hour"}
                  </button>
                  <button className="secondary" disabled={busy} onClick={skipToClose}>
                    Skip to close
                  </button>
                </>
              ) : (
                <button className="primary" onClick={onClose}>
                  Leave Deadline Day
                </button>
              )}
            </div>
          </div>

          <div className="deadline-grid">
            <section className="card">
              <h3>Live breaking ticker</h3>
              <ul className="plain small deadline-ticker">
                {ticker.map((line, i) => (
                  <li key={i} className={line.includes("BREAKING") ? "negative" : line.includes("DONE DEAL") ? "positive" : ""}>
                    {line}
                  </li>
                ))}
              </ul>
            </section>

            <section className="card">
              <h3>Your active deals ({view.open_deals.length})</h3>
              {view.open_deals.length === 0 ? (
                <p className="muted small">No active negotiations right now.</p>
              ) : (
                <ul className="plain small">
                  {view.open_deals.map((d) => (
                    <li key={d.id} className="spread" style={{ padding: "5px 0", borderBottom: "1px solid var(--border)" }}>
                      <span>
                        <PlayerLink id={d.player_id} name={d.player_name} /> · {d.kind} ({money(d.offer.fee)}) —{" "}
                        <span className="muted">{d.stage}</span>
                      </span>
                      {d.stage === "awaiting_user" && (
                        <span className="row tight">
                          {d.binding && <span className="muted small">Clause met</span>}
                          <button className="primary small" disabled={busy} onClick={() => respondBid(d.id, true)}>
                            Accept
                          </button>
                          {!d.binding && (
                            <button className="secondary small" disabled={busy} onClick={() => respondBid(d.id, false)}>
                              Reject
                            </button>
                          )}
                        </span>
                      )}
                    </li>
                  ))}
                </ul>
              )}

              <h3 style={{ marginTop: 14 }}>Agent last-minute tips</h3>
              {view.agent_tips.length === 0 ? (
                <p className="muted small">No affordable listed or free-agent targets found right now.</p>
              ) : (
                <div className="table-scroll">
                  <table className="league compact">
                    <thead>
                      <tr>
                        <th>Player</th>
                        <th>Pos</th>
                        <th>Club</th>
                        <th className="num">Value</th>
                        <th></th>
                      </tr>
                    </thead>
                    <tbody>
                      {view.agent_tips.map((p) => (
                        <tr key={p.id}>
                          <td>
                            <PlayerLink id={p.id} name={p.name} />
                          </td>
                          <td>
                            <span className={`pos pos-${p.position}`}>{p.position}</span>
                          </td>
                          <td>{p.club_id && p.club ? <ClubLink id={p.club_id} name={p.club} /> : "Free"}</td>
                          <td className="num">{money(p.value)}</td>
                          <td>
                            <button className="secondary small" disabled={view.closed} onClick={() => onApproach(p.id)}>
                              Approach
                            </button>
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
            </section>
          </div>
        </div>
      )}
    </Modal>
  );
}
