import { useEffect, useMemo, useRef, useState } from "react";
import { api, niceDate } from "../api";
import Modal from "./Modal";

function addDays(iso: string, n: number): string {
  const [y, m, d] = iso.split("-").map(Number);
  const dt = new Date(Date.UTC(y, m - 1, d + n));
  return dt.toISOString().slice(0, 10);
}

function diffDays(a: string, b: string): number {
  const pa = Date.parse(`${a}T00:00:00Z`);
  const pb = Date.parse(`${b}T00:00:00Z`);
  return Math.round((pb - pa) / 86_400_000);
}

const MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const DOW = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/**
 * Interactive Vacation / Holiday modal:
 * - Choose return by number of days, by date input, or via an interactive calendar grid.
 * - Simulates day-by-day asynchronously so the player can click "Return immediately" at any time.
 */
export default function HolidayDialog({
  today,
  onClose,
  onDone,
}: {
  today: string;
  onClose: () => void;
  onDone: (summary: string) => void | Promise<void>;
}) {
  const [mode, setMode] = useState<"days" | "date" | "calendar">("days");
  const [days, setDays] = useState(7);
  const [returnDate, setReturnDate] = useState(() => addDays(today, 7));
  const [calYear, setCalYear] = useState(() => Number(today.slice(0, 4)));
  const [calMonth, setCalMonth] = useState(() => Number(today.slice(5, 7)) - 1);
  const [stopOnBid, setStopOnBid] = useState(true);
  const [stopOnInjury, setStopOnInjury] = useState(true);
  const [stopOnUrgent, setStopOnUrgent] = useState(true);
  const [useCurrentTactic, setUseCurrentTactic] = useState(true);
  const [offerPolicy, setOfferPolicy] = useState<"leave" | "reject_all" | "accept_listed">("leave");

  const [running, setRunning] = useState(false);
  const [curDate, setCurDate] = useState(today);
  const [matches, setMatches] = useState<string[]>([]);
  const [status, setStatus] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const stopRef = useRef(false);

  const targetDate = mode === "days" ? addDays(today, Math.max(1, Math.min(180, days))) : returnDate;
  const totalDays = Math.max(0, diffDays(today, targetDate));

  useEffect(() => {
    if (mode === "days") setReturnDate(addDays(today, Math.max(1, Math.min(180, days))));
  }, [days, mode, today]);

  const calendarCells = useMemo(() => {
    const first = new Date(Date.UTC(calYear, calMonth, 1));
    const firstDow = (first.getUTCDay() + 6) % 7; // Monday = 0
    const daysInMonth = new Date(Date.UTC(calYear, calMonth + 1, 0)).getUTCDate();
    const cells: (string | null)[] = [];
    for (let i = 0; i < firstDow; i++) cells.push(null);
    for (let d = 1; d <= daysInMonth; d++) {
      cells.push(`${calYear}-${String(calMonth + 1).padStart(2, "0")}-${String(d).padStart(2, "0")}`);
    }
    return cells;
  }, [calYear, calMonth]);

  const shiftMonth = (delta: number) => {
    const dt = new Date(Date.UTC(calYear, calMonth + delta, 1));
    setCalYear(dt.getUTCFullYear());
    setCalMonth(dt.getUTCMonth());
  };

  const startVacation = async () => {
    if (totalDays <= 0) {
      setError("Pick a return date after today.");
      return;
    }
    setError(null);
    setRunning(true);
    setMatches([]);
    setStatus("On holiday — your assistant is running the club…");
    stopRef.current = false;
    let played = 0;
    let lastReason = "You are back.";
    let latestDate = today;
    const holidayOpts = {
      stop_on_bid: stopOnBid,
      stop_on_injury: stopOnInjury,
      stop_on_urgent: stopOnUrgent,
      use_current_tactic: useCurrentTactic,
      offer_policy: offerPolicy,
    };
    try {
      for (let i = 0; i < 200; i++) {
        if (stopRef.current) {
          lastReason = "You returned immediately from vacation.";
          break;
        }
        const step = await api.holidayStep(targetDate, i === 0 ? holidayOpts : undefined);
        latestDate = step.date;
        setCurDate(step.date);
        if (step.played_today) {
          played += 1;
          if (step.match_summary) {
            setMatches((m) => [...m, `${niceDate(step.date)}: ${step.match_summary}`]);
          }
        }
        if (step.done) {
          lastReason = step.reason ?? "You are back.";
          break;
        }
        // Yield briefly so React paints progress and accepts "Return immediately" clicks.
        await new Promise((r) => window.setTimeout(r, 25));
      }
      const summary = `${lastReason} It is now ${niceDate(latestDate)}. Matches played: ${played}.`;
      setStatus(summary);
      setRunning(false);
      await onDone(summary);
    } catch (e) {
      setError(String(e));
      setRunning(false);
    }
  };

  const returnNow = () => {
    stopRef.current = true;
    setStatus("Returning immediately after today finishes…");
  };

  const pct = totalDays > 0 ? Math.min(100, Math.max(0, Math.round((diffDays(today, curDate) / totalDays) * 100))) : 0;

  return (
    <Modal onClose={running ? returnNow : onClose} size="wide">
      <h2>Go on Vacation</h2>
      {!running && !status ? (
        <>
          <p className="muted small">
            Leave your staff in charge while the game simulates forward. You can return immediately at any moment while the simulation is running.
          </p>
          <div className="chip-group" style={{ marginBottom: 8 }}>
            <button type="button" className={`chip small ${mode === "days" ? "active" : ""}`} onClick={() => setMode("days")}>
              By days
            </button>
            <button type="button" className={`chip small ${mode === "date" ? "active" : ""}`} onClick={() => setMode("date")}>
              Return date
            </button>
            <button type="button" className={`chip small ${mode === "calendar" ? "active" : ""}`} onClick={() => setMode("calendar")}>
              Choose from calendar
            </button>
          </div>

          {mode === "days" && (
            <div className="holiday-box">
              <div className="row tight" style={{ marginBottom: 8 }}>
                {[3, 7, 14, 30, 60].map((n) => (
                  <button key={n} type="button" className={`secondary small ${days === n ? "active" : ""}`} onClick={() => setDays(n)}>
                    {n} days
                  </button>
                ))}
              </div>
              <label className="field">
                <span>Days away (1–180)</span>
                <input type="number" min={1} max={180} value={days} onChange={(e) => setDays(Math.max(1, Math.min(180, Number(e.target.value) || 1)))} />
              </label>
            </div>
          )}

          {mode === "date" && (
            <div className="holiday-box">
              <label className="field">
                <span>Date of return</span>
                <input
                  type="date"
                  min={addDays(today, 1)}
                  max={addDays(today, 180)}
                  value={returnDate}
                  onChange={(e) => setReturnDate(e.target.value)}
                />
              </label>
            </div>
          )}

          {mode === "calendar" && (
            <div className="holiday-cal">
              <div className="spread" style={{ marginBottom: 6 }}>
                <button type="button" className="secondary small" onClick={() => shiftMonth(-1)}>
                  ‹ Prev
                </button>
                <strong>
                  {MONTHS[calMonth]} {calYear}
                </strong>
                <button type="button" className="secondary small" onClick={() => shiftMonth(1)}>
                  Next ›
                </button>
              </div>
              <div className="holiday-cal-grid">
                {DOW.map((d) => (
                  <span key={d} className="muted small cal-dow">
                    {d}
                  </span>
                ))}
                {calendarCells.map((iso, i) => {
                  if (!iso) return <span key={`e-${i}`} />;
                  const past = iso <= today;
                  const picked = iso === returnDate;
                  const inRange = iso > today && iso < returnDate;
                  return (
                    <button
                      key={iso}
                      type="button"
                      disabled={past}
                      className={`cal-day ${picked ? "picked" : ""} ${inRange ? "range" : ""} ${iso === today ? "today" : ""}`}
                      onClick={() => setReturnDate(iso)}
                    >
                      {Number(iso.slice(8, 10))}
                    </button>
                  );
                })}
              </div>
            </div>
          )}

          <div className="holiday-options card">
            <strong className="small">While you are away</strong>
            <div className="holiday-opts-grid">
              <label className="check small">
                <input type="checkbox" checked={stopOnBid} onChange={(e) => setStopOnBid(e.target.checked)} /> Return if a transfer bid arrives
              </label>
              <label className="check small">
                <input type="checkbox" checked={stopOnInjury} onChange={(e) => setStopOnInjury(e.target.checked)} /> Return on serious injury (14+ days)
              </label>
              <label className="check small">
                <input type="checkbox" checked={stopOnUrgent} onChange={(e) => setStopOnUrgent(e.target.checked)} /> Return on urgent inbox / facility decision
              </label>
              <label className="check small">
                <input type="checkbox" checked={useCurrentTactic} onChange={(e) => setUseCurrentTactic(e.target.checked)} /> Keep current lineup &amp; tactic (unchecked = assistant picks XI)
              </label>
            </div>
            <label className="field" style={{ maxWidth: 320 }}>
              <span className="small muted">Incoming transfer offers</span>
              <select value={offerPolicy} onChange={(e) => setOfferPolicy(e.target.value as "leave" | "reject_all" | "accept_listed")}>
                <option value="leave">Leave for my return</option>
                <option value="reject_all">Reject all offers</option>
                <option value="accept_listed">Accept offers meeting asking price for listed players</option>
              </select>
            </label>
          </div>
          <p className="small">
            Today: <strong>{niceDate(today)}</strong> · Return: <strong>{niceDate(targetDate)}</strong> ({totalDays} day{totalDays === 1 ? "" : "s"})
          </p>
          {error && <p className="error">{error}</p>}
          <div className="row" style={{ justifyContent: "flex-end" }}>
            <button type="button" className="secondary" onClick={onClose}>
              Cancel
            </button>
            <button type="button" className="primary" disabled={totalDays <= 0} onClick={startVacation}>
              Start Vacation
            </button>
          </div>
        </>
      ) : (
        <div className="holiday-progress">
          <p className="strong">
            Current date: {niceDate(curDate)} → Return: {niceDate(targetDate)} ({pct}%)
          </p>
          <div className="bar" style={{ height: 10, marginBottom: 8 }}>
            <span style={{ width: `${pct}%` }} />
          </div>
          {status && <p className="small">{status}</p>}
          {matches.length > 0 && (
            <div className="holiday-results">
              <strong className="small">Matches while away:</strong>
              <ul>
                {matches.map((m, i) => (
                  <li key={i} className="small">
                    {m}
                  </li>
                ))}
              </ul>
            </div>
          )}
          {error && <p className="error">{error}</p>}
          <div className="row" style={{ justifyContent: "flex-end", marginTop: 10 }}>
            {running ? (
              <button type="button" className="primary" onClick={returnNow}>
                Return to Game Immediately
              </button>
            ) : (
              <button type="button" className="primary" onClick={onClose}>
                Back to Game
              </button>
            )}
          </div>
        </div>
      )}
    </Modal>
  );
}
