import type { NpcScheduleBlock } from "../types";
import { formatClockMin } from "./npcScheduleHelpers";

export interface PlayerDayScheduleCardProps {
  playerName: string;
  dateLabel?: string;
  blocks: NpcScheduleBlock[];
  onResolveClash?: (excuse: boolean) => void;
}

/**
 * Optional player-profile schedule card (hidden behind the scenes by default;
 * enabled via Options -> "Show player daily schedule on player profiles").
 * Displays 1-hour club sessions, :00/:30 personal blocks (1h–3h), transit windows,
 * both-ways lateness warnings, and inline Excuse / Require controls for pending clash asks.
 */
export default function PlayerDayScheduleCard({
  playerName,
  dateLabel,
  blocks,
  onResolveClash,
}: PlayerDayScheduleCardProps) {
  const pendingClash = blocks.find((b) => b.kind === "personal" && b.clash_status === "requested");

  return (
    <section className="card npc-schedule-card" data-testid="player-day-schedule-card" aria-label="Player daily schedule">
      <div className="npc-schedule-head">
        <div>
          <h3>Today&apos;s Schedule</h3>
          <p className="small muted">
            {dateLabel ? `${dateLabel} · ` : ""}Club training, travel buffers &amp; personal hours
          </p>
        </div>
        <span className="npc-schedule-opt-tag">Profile Option On</span>
      </div>

      {pendingClash && (
        <div className="clash-ask-banner" role="status" data-testid="profile-clash-ask">
          <div className="clash-ask-copy">
            <strong>Permission request</strong>
            <span>
              {playerName} asked to be excused from the clashing training hour to attend{" "}
              <em>{pendingClash.label}</em> ({formatClockMin(pendingClash.start_min)}–
              {formatClockMin(pendingClash.end_min)}).
            </span>
          </div>
          {onResolveClash && (
            <div className="clash-ask-actions">
              <button type="button" className="small" onClick={() => onResolveClash(true)}>
                Excuse from session
              </button>
              <button type="button" className="secondary small" onClick={() => onResolveClash(false)}>
                Require training
              </button>
            </div>
          )}
        </div>
      )}

      {blocks.length === 0 ? (
        <p className="small muted">No club sessions or personal commitments scheduled today.</p>
      ) : (
        <ul className="npc-schedule-list">
          {blocks.map((b, idx) => {
            const isTransit = b.kind === "travel";
            const isCancelled = b.clash_status === "cancelled";
            const isExcused = b.clash_status === "excused";
            const arriveClock = b.late_minutes > 0 ? formatClockMin(b.start_min + b.late_minutes) : null;
            return (
              <li
                key={`${b.kind}-${b.start_min}-${idx}`}
                className={`npc-schedule-row k-${b.kind} ${isCancelled ? "is-cancelled" : ""} ${isExcused ? "is-excused" : ""} ${b.late_minutes > 0 ? "is-late" : ""}`}
              >
                <span className="npc-schedule-time">
                  {formatClockMin(b.start_min)}–{formatClockMin(b.end_min)}
                </span>
                <div className="npc-schedule-main">
                  <div className="npc-schedule-title-line">
                    <span className="npc-schedule-title">
                      {isTransit ? "🚗 " : b.kind === "training" ? "🏃 " : b.kind === "match" ? "⚽ " : "📌 "}
                      {b.label}
                    </span>
                    {b.duration_hours > 0 && (
                      <span className="npc-schedule-dur">{b.duration_hours}h</span>
                    )}
                    {!isTransit && (
                      <span className="npc-schedule-venue">@ {b.place_label}</span>
                    )}
                  </div>
                  <div className="npc-schedule-meta">
                    {isTransit && b.late_minutes > 0 && (
                      <span className="npc-late-badge">
                        ⚠️ {b.travel_minutes}m travel · arrives {formatClockMin(b.end_min)} ({b.late_minutes}m late)
                      </span>
                    )}
                    {isTransit && b.late_minutes === 0 && (
                      <span className="npc-ok-badge">
                        {b.travel_minutes}m transit · arrives on time
                      </span>
                    )}
                    {!isTransit && b.late_minutes > 0 && !isCancelled && (
                      <span className="npc-late-badge">
                        ⚠️ {b.late_minutes}m late{arriveClock ? ` (arrives ${arriveClock})` : ""}
                      </span>
                    )}
                    {b.clash_status === "requested" && (
                      <span className="npc-clash-badge is-requested">Awaiting your ruling</span>
                    )}
                    {isExcused && b.kind === "personal" && (
                      <span className="npc-clash-badge is-excused">Excused to attend</span>
                    )}
                    {isExcused && b.kind === "training" && (
                      <span className="npc-clash-badge is-excused">Excused</span>
                    )}
                    {isCancelled && (
                      <span className="npc-clash-badge is-cancelled">Cancelled for training</span>
                    )}
                  </div>
                </div>
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}
