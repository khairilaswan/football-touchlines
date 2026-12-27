import { useRef, useState } from "react";
import { api, niceDate } from "../api";
import type { CareerHeader } from "../types";
import { useGameNav } from "../ui/GameNav";
import "./profileActions.css";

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

/**
 * Dedicated Holiday / Vacation screen under Portal > My Career > Holiday.
 * Works both for active managers (leaving staff in charge with callback rules)
 * and for Retired Spectator / Out of Work users simulating the living world forward.
 */
export default function HolidayPanel({
  header,
  onChange,
}: {
  header: CareerHeader;
  onChange: () => void;
}) {
  const nav = useGameNav();
  const isSpectator = Boolean(header.retired_spectator);
  const isUnemployed = Boolean(header.out_of_work) && !isSpectator;
  const noClub = isSpectator || isUnemployed;

  const [days, setDays] = useState(isSpectator ? 30 : 7);
  const [returnDate, setReturnDate] = useState(() => addDays(header.date, isSpectator ? 30 : 7));
  const [mode, setMode] = useState<"days" | "date">("days");

  const [stopOnBid, setStopOnBid] = useState(true);
  const [stopOnInjury, setStopOnInjury] = useState(true);
  const [stopOnUrgent, setStopOnUrgent] = useState(true);
  const [useCurrentTactic, setUseCurrentTactic] = useState(true);
  const [offerPolicy, setOfferPolicy] = useState<"leave" | "reject_all" | "accept_listed">("leave");

  const [running, setRunning] = useState(false);
  const [curDate, setCurDate] = useState(header.date);
  const [matches, setMatches] = useState<string[]>([]);
  const [status, setStatus] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const stopRef = useRef(false);

  const targetDate = mode === "days" ? addDays(header.date, Math.max(1, Math.min(365, days))) : returnDate;
  const totalDays = Math.max(0, diffDays(header.date, targetDate));
  const pct = totalDays > 0 ? Math.min(100, Math.max(0, Math.round((diffDays(header.date, curDate) / totalDays) * 100))) : 0;

  const presets = noClub ? [7, 14, 30, 90, 180] : [3, 7, 14, 30, 60];

  const startHoliday = async () => {
    if (totalDays <= 0) {
      setError("Pick a return date after today.");
      return;
    }
    setError(null);
    setRunning(true);
    setCurDate(header.date);
    setMatches([]);
    setStatus(isSpectator ? "Simulating the football world forward…" : "On holiday — your staff are handling day-to-day duties…");
    stopRef.current = false;
    let played = 0;
    let lastReason = isSpectator ? "Finished simulating forward." : "You are back.";
    let latestDate = header.date;
    const opts = {
      stop_on_bid: stopOnBid,
      stop_on_injury: stopOnInjury,
      stop_on_urgent: stopOnUrgent,
      use_current_tactic: useCurrentTactic,
      offer_policy: offerPolicy,
    };
    try {
      for (let i = 0; i < 400; i++) {
        if (stopRef.current) {
          lastReason = isSpectator ? "Paused simulation." : "You returned immediately from holiday.";
          break;
        }
        const step = await api.holidayStep(targetDate, i === 0 ? opts : undefined);
        latestDate = step.date;
        setCurDate(step.date);
        if (step.played_today) {
          played += 1;
          if (step.match_summary) {
            setMatches((m) => [...m, `${niceDate(step.date)}: ${step.match_summary}`]);
          }
        }
        if (step.done) {
          lastReason = step.reason ?? lastReason;
          break;
        }
        await new Promise((r) => window.setTimeout(r, 25));
      }
      setStatus(
        `${lastReason} It is now ${niceDate(latestDate)}.${played > 0 ? ` Matches played: ${played}.` : ""}`,
      );
      setRunning(false);
      onChange();
    } catch (e) {
      setError(String(e));
      setRunning(false);
    }
  };

  return (
    <div className="car-holiday-page">
      <header className="page-head spread">
        <div>
          <h1>{isSpectator ? "Simulate Forward" : "Go on Holiday"}</h1>
          <p className="muted small">
            {isSpectator
              ? "Spectator Mode — advance the living world week by week or season by season while competitions, transfers, and careers evolve."
              : isUnemployed
                ? "Advance the calendar while looking for your next role in the Job Centre."
                : `Leave ${header.club} in your backroom staff's hands while the calendar advances. You can return at any moment.`}
          </p>
        </div>
        {nav?.openHoliday && !running && (
          <button type="button" className="secondary" onClick={() => nav.openHoliday?.()}>
            Open Calendar Picker
          </button>
        )}
      </header>

      <div className="car-holiday-grid">
        <section className="card car-holiday-card">
          <div className="spread">
            <h3>Return Schedule</h3>
            <span className="muted small" style={{ fontVariantNumeric: "tabular-nums" }}>
              Today: <strong>{niceDate(header.date)}</strong>
            </span>
          </div>

          <div className="row tight" role="tablist" aria-label="Holiday duration mode">
            <button
              type="button"
              role="tab"
              aria-selected={mode === "days"}
              className={`secondary small ${mode === "days" ? "is-selected" : ""}`}
              onClick={() => setMode("days")}
              disabled={running}
            >
              By duration
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={mode === "date"}
              className={`secondary small ${mode === "date" ? "is-selected" : ""}`}
              onClick={() => {
                setReturnDate(addDays(header.date, days));
                setMode("date");
              }}
              disabled={running}
            >
              Specific date
            </button>
          </div>

          {mode === "days" ? (
            <div className="car-holiday-field-group">
              <div className="row tight wrap">
                {presets.map((n) => (
                  <button
                    key={n}
                    type="button"
                    className={`secondary small ${days === n ? "is-selected" : ""}`}
                    onClick={() => setDays(n)}
                    disabled={running}
                  >
                    {n} days
                  </button>
                ))}
              </div>
              <label className="field" style={{ maxWidth: 220 }}>
                <span className="small muted">Custom days (1–{noClub ? 365 : 180})</span>
                <input
                  type="number"
                  min={1}
                  max={noClub ? 365 : 180}
                  value={days}
                  disabled={running}
                  onChange={(e) => setDays(Math.max(1, Math.min(noClub ? 365 : 180, Number(e.target.value) || 1)))}
                />
              </label>
            </div>
          ) : (
            <label className="field" style={{ maxWidth: 240 }}>
              <span className="small muted">Return on date</span>
              <input
                type="date"
                min={addDays(header.date, 1)}
                max={addDays(header.date, noClub ? 365 : 180)}
                value={returnDate}
                disabled={running}
                onChange={(e) => setReturnDate(e.target.value)}
              />
            </label>
          )}

          <p className="small muted" style={{ fontVariantNumeric: "tabular-nums" }}>
            Returns <strong>{niceDate(targetDate)}</strong> ({totalDays} day{totalDays === 1 ? "" : "s"}). End of season always stops automatically.
          </p>

          {error && <p className="error small">{error}</p>}

          {running ? (
            <div className="car-holiday-progress">
              <div className="spread small" style={{ fontVariantNumeric: "tabular-nums" }}>
                <strong>Simulating: {niceDate(curDate)}</strong>
                <span>{pct}%</span>
              </div>
              <div className="bar" style={{ height: 8 }}>
                <span style={{ width: `${pct}%` }} />
              </div>
              <div className="row tight">
                <button
                  type="button"
                  className="primary"
                  onClick={() => {
                    stopRef.current = true;
                    setStatus("Returning immediately after today finishes…");
                  }}
                >
                  Return Immediately
                </button>
              </div>
            </div>
          ) : (
            <div className="row tight">
              <button type="button" className="primary" disabled={totalDays <= 0} onClick={startHoliday}>
                {isSpectator ? "Simulate Forward" : "Go on Holiday"}
              </button>
            </div>
          )}

          {status && !running && <div className="notice small">{status}</div>}
          {matches.length > 0 && (
            <div className="car-holiday-matches">
              <strong className="small">Results while away</strong>
              <ul className="plain small">
                {matches.map((m, i) => (
                  <li key={i}>{m}</li>
                ))}
              </ul>
            </div>
          )}
        </section>

        {!noClub && (
          <section className="card car-holiday-card">
            <h3>Staff Instructions &amp; Callbacks</h3>
            <p className="small muted">Decide what brings you back early and how your assistant handles matches and incoming bids.</p>
            <div className="car-holiday-checks">
              <label className="check small">
                <input type="checkbox" checked={stopOnBid} disabled={running} onChange={(e) => setStopOnBid(e.target.checked)} />
                Call me back if a club bids for one of my players
              </label>
              <label className="check small">
                <input type="checkbox" checked={stopOnInjury} disabled={running} onChange={(e) => setStopOnInjury(e.target.checked)} />
                Call me back on a serious squad injury (14+ days)
              </label>
              <label className="check small">
                <input type="checkbox" checked={stopOnUrgent} disabled={running} onChange={(e) => setStopOnUrgent(e.target.checked)} />
                Call me back on an urgent inbox or facility decision
              </label>
              <label className="check small">
                <input type="checkbox" checked={useCurrentTactic} disabled={running} onChange={(e) => setUseCurrentTactic(e.target.checked)} />
                Keep my current lineup &amp; tactic (uncheck to let assistant pick XI)
              </label>
            </div>
            <label className="field" style={{ maxWidth: 320 }}>
              <span className="small muted">Incoming transfer offers</span>
              <select
                value={offerPolicy}
                disabled={running}
                onChange={(e) => setOfferPolicy(e.target.value as "leave" | "reject_all" | "accept_listed")}
              >
                <option value="leave">Leave for my return</option>
                <option value="reject_all">Reject all offers</option>
                <option value="accept_listed">Accept offers meeting asking price for listed players</option>
              </select>
            </label>
          </section>
        )}
      </div>
    </div>
  );
}
