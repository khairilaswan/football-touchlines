import { useMemo, useState } from "react";
import type { LiveStart, MatchDetails, TeamSheet } from "../../../types";
import Crest from "../../../components/Crest";
import { MiniJersey } from "../tactics/TacticsV3Popovers";
import { toBoard } from "../tactics/ShapeBoard";
import { resolveAwayKit } from "./kitColors";
import { teamCodes } from "./three/television";
import {
  broadcastLineupState,
  buildBroadcastTicker,
  surname,
  walkoutBeatAt,
  type PreMatchStage,
} from "./preMatchSequence";

function FormPills({ form }: { form: string }) {
  const chars = form.trim().toUpperCase().slice(-5).split("");
  if (chars.length === 0) return null;
  return (
    <div className="pmb-form-row" aria-label={`Recent form ${chars.join(" ")}`}>
      {chars.map((c, i) => (
        <span
          key={`${c}-${i}`}
          className={`pmb-form-pill ${c === "W" ? "is-w" : c === "L" ? "is-l" : "is-d"}`}
        >
          {c}
        </span>
      ))}
    </div>
  );
}

function BroadcastLineupCard({
  sheet,
  sideIndex,
  kitPrimary,
  kitSecondary,
  competition,
  standing,
  progress,
}: {
  sheet: TeamSheet;
  sideIndex: 0 | 1;
  kitPrimary: string;
  kitSecondary: string;
  competition: string;
  standing: MatchDetails["standing"][0];
  progress: number;
}) {
  const startersWithSpots = useMemo(() => {
    return sheet.starters.map((p, idx) => {
      const slot = sheet.slots[idx];
      const raw = slot ? toBoard(slot.x, slot.y) : { left: 50, top: 88 - idx * 7 };
      return {
        player: p,
        left: Math.max(10, Math.min(90, raw.left)),
        top: Math.max(11, Math.min(90, raw.top)),
        isCaptain: sheet.captain_id === p.id,
      };
    });
  }, [sheet]);

  return (
    <div
      className="pmb-lineup-card"
      data-testid={`broadcast-lineup-${sideIndex === 0 ? "home" : "away"}`}
      style={
        {
          "--pmb-club-primary": kitPrimary,
          "--pmb-club-secondary": kitSecondary,
        } as React.CSSProperties
      }
    >
      <div className="pmb-card-header">
        <div className="pmb-card-club">
          <Crest
            club={sheet.club_id}
            seed={sheet.club_id}
            primary={kitPrimary}
            secondary={kitSecondary}
            code={sheet.short_name.slice(0, 3).toUpperCase()}
            size={48}
          />
          <div className="pmb-card-club-copy">
            <strong>{sheet.name}</strong>
            <span>
              {sideIndex === 0 ? "HOME STARTING XI" : "AWAY STARTING XI"} · {sheet.formation}
            </span>
          </div>
        </div>
        <span className="pmb-comp-ribbon">
          <span>{competition}</span>
        </span>
      </div>

      <div className="pmb-card-body">
        {/* V4 Translucent Broadcast Formation Pitch */}
        <div className="pmb-pitch-panel">
          <svg className="pmb-pitch-svg" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
            <rect x="2" y="2" width="96" height="96" fill="none" stroke="rgba(255,255,255,0.22)" strokeWidth="0.6" />
            <line x1="2" y1="50" x2="98" y2="50" stroke="rgba(255,255,255,0.18)" strokeWidth="0.5" />
            <circle cx="50" cy="50" r="11" fill="none" stroke="rgba(255,255,255,0.18)" strokeWidth="0.5" />
            <rect x="23" y="2" width="54" height="15" fill="none" stroke="rgba(255,255,255,0.2)" strokeWidth="0.5" />
            <rect x="35" y="2" width="30" height="6" fill="none" stroke="rgba(255,255,255,0.16)" strokeWidth="0.5" />
            <rect x="23" y="83" width="54" height="15" fill="none" stroke="rgba(255,255,255,0.2)" strokeWidth="0.5" />
            <rect x="35" y="92" width="30" height="6" fill="none" stroke="rgba(255,255,255,0.16)" strokeWidth="0.5" />
          </svg>

          {startersWithSpots.map(({ player, left, top, isCaptain }, idx) => (
            <div
              key={player.id}
              className="pmb-pitch-node"
              style={{
                left: `${left}%`,
                top: `${top}%`,
                animationDelay: `${idx * 35}ms`,
              }}
            >
              <div className="pmb-node-kit">
                <MiniJersey
                  gk={player.natural_position === "GK"}
                  number={player.number}
                  kit={{ primary: kitPrimary, secondary: kitSecondary, pattern: "plain" }}
                  size={48}
                />
                {isCaptain && <span className="pmb-cap-badge" title="Captain">C</span>}
              </div>
              <div className="pmb-node-plate">
                <span className="pmb-node-num">{player.number}</span>
                <span className="pmb-node-name">{surname(player.name)}</span>
              </div>
            </div>
          ))}
        </div>

        {/* Right V4 Broadcast Info Rail: Manager, Form, Substitutes */}
        <aside className="pmb-info-rail">
          <div className="pmb-rail-section">
            <span className="pmb-rail-label">Head Coach</span>
            <strong className="pmb-rail-coach">{sheet.manager_name || "Head Coach"}</strong>
          </div>

          {standing && (
            <div className="pmb-rail-section">
              <span className="pmb-rail-label">
                Recent Form {standing.position ? `· #${standing.position}` : ""}
              </span>
              {standing.form ? <FormPills form={standing.form} /> : <span className="pmb-rail-muted">Season opener</span>}
            </div>
          )}

          <div className="pmb-rail-section pmb-rail-subs">
            <span className="pmb-rail-label">Substitutes</span>
            <ul className="pmb-subs-list">
              {sheet.bench.map((b) => (
                <li key={b.id}>
                  <span className="pmb-sub-num">{b.number}</span>
                  <span className="pmb-sub-name">{surname(b.name)}</span>
                  <span className={`pos pos-${b.natural_position}`}>{b.natural_position}</span>
                </li>
              ))}
            </ul>
          </div>
        </aside>
      </div>

      <div className="pmb-card-footer">
        <span className="pmb-brand-mark">TOUCHLINES LIVE BROADCAST</span>
        <span className="pmb-progress-track" aria-hidden="true">
          <span className="pmb-progress-fill" style={{ width: `${Math.round(progress * 100)}%` }} />
        </span>
      </div>
    </div>
  );
}

export interface PreMatchBroadcastOverlayProps {
  stage: Extract<PreMatchStage, "broadcast_lineups" | "walkout">;
  start: LiveStart;
  details: MatchDetails | null;
  elapsedSec: number;
  onStartWalkout: () => void;
  onSkipToKickOff: () => void;
  crowdMuted?: boolean;
  onToggleCrowdMute?: () => void;
}

export default function PreMatchBroadcastOverlay({
  stage,
  start,
  details,
  elapsedSec,
  onStartWalkout,
  onSkipToKickOff,
  crowdMuted,
  onToggleCrowdMute,
}: PreMatchBroadcastOverlayProps) {
  const [manualTeam, setManualTeam] = useState<0 | 1 | null>(null);
  const awayKit = useMemo(
    () => resolveAwayKit(start.home.kit_primary, start.away.kit_primary, start.away.kit_secondary),
    [start.home.kit_primary, start.away.kit_primary, start.away.kit_secondary],
  );
  const codes = useMemo(() => teamCodes(start.home.short_name, start.away.short_name), [start.home.short_name, start.away.short_name]);
  const tickerLines = useMemo(() => buildBroadcastTicker(start, details), [start, details]);
  const tickerIdx = tickerLines.length > 0 ? Math.floor(elapsedSec / 3.4) % tickerLines.length : 0;

  const cardState = stage === "broadcast_lineups" ? broadcastLineupState(elapsedSec, manualTeam) : null;
  const beat = stage === "walkout" ? walkoutBeatAt(elapsedSec) : null;

  const walkoutLabel =
    beat === "procession"
      ? "PLAYERS EMERGE FROM THE TUNNEL"
      : beat === "lineup"
        ? "OFFICIAL PRE-MATCH LINE-UP"
        : "FINAL TEAM HUDDLES · KICK-OFF IMMINENT";

  return (
    <div className="pmb-overlay" data-testid={`prematch-overlay-${stage}`}>
      {/* Top Broadcast Chrome: V4 Scorebug + Controls */}
      <div className="pmb-top-bar">
        <div className="pmb-scorebug" aria-label="Pre-match broadcast scorebug">
          <span className="pmb-bug-tag">PRE-MATCH</span>
          <span className="pmb-bug-team" style={{ borderBottomColor: start.home.kit_primary }}>
            {codes[0]}
          </span>
          <span className="pmb-bug-vs">VS</span>
          <span className="pmb-bug-team" style={{ borderBottomColor: awayKit.primary }}>
            {codes[1]}
          </span>
        </div>

        <div className="pmb-top-actions">
          {onToggleCrowdMute && (
            <button
              type="button"
              className={`pmb-mute-btn${crowdMuted ? " is-muted" : ""}`}
              onClick={onToggleCrowdMute}
              aria-label={crowdMuted ? "Unmute match audio" : "Mute match audio"}
              aria-pressed={Boolean(crowdMuted)}
              data-tip={crowdMuted ? "Unmute crowd audio" : "Mute crowd audio"}
            >
              <span aria-hidden="true">{crowdMuted ? "🔇" : "🔊"}</span>
            </button>
          )}
          {stage === "broadcast_lineups" && (
            <div className="pmb-side-toggle" role="group" aria-label="Inspect starting XI">
              <button
                type="button"
                className={cardState?.kind === "lineup" && cardState.team === 0 ? "is-on" : ""}
                onClick={() => setManualTeam(0)}
              >
                {codes[0]} XI
              </button>
              <button
                type="button"
                className={cardState?.kind === "lineup" && cardState.team === 1 ? "is-on" : ""}
                onClick={() => setManualTeam(1)}
              >
                {codes[1]} XI
              </button>
            </div>
          )}

          {stage === "broadcast_lineups" ? (
            <button type="button" className="v4-cta-gloss small pmb-cta" onClick={onStartWalkout}>
              Kick Off →
            </button>
          ) : (
            <button type="button" className="v4-cta-gloss small pmb-cta" onClick={onSkipToKickOff}>
              Skip »
            </button>
          )}
        </div>
      </div>

      {/* Center Stage: Broadcast Formation Card or Unobstructed Walkout Pill */}
      <div className="pmb-center">
        {stage === "broadcast_lineups" && cardState?.kind === "establishing" && (
          <div className="pmb-establishing-banner">
            <span className="pmb-est-kicker">{start.competition}</span>
            <strong>
              {start.home.name} <span className="pmb-est-vs">vs</span> {start.away.name}
            </strong>
            <span className="pmb-est-sub">{start.stadium} · Live Broadcast Build-Up</span>
          </div>
        )}

        {stage === "broadcast_lineups" && cardState?.kind === "wipe" && (
          <div className="pmb-wipe-flash" aria-hidden="true">
            <span>TOUCHLINES LIVE</span>
          </div>
        )}

        {stage === "broadcast_lineups" && cardState?.kind === "lineup" && (
          <BroadcastLineupCard
            sheet={cardState.team === 0 ? start.home : start.away}
            sideIndex={cardState.team}
            kitPrimary={cardState.team === 0 ? start.home.kit_primary : awayKit.primary}
            kitSecondary={cardState.team === 0 ? start.home.kit_secondary : awayKit.secondary}
            competition={start.competition}
            standing={details?.standing[cardState.team] ?? null}
            progress={cardState.progress}
          />
        )}

        {stage === "walkout" && (
          <div className="pmb-walkout-lower">
            <span className="pmb-walkout-dot" aria-hidden="true" />
            <span>{walkoutLabel}</span>
          </div>
        )}
      </div>

      {/* Bottom Broadcast Commentary Ticker */}
      {tickerLines.length > 0 && (
        <div className="pmb-ticker" aria-live="polite">
          <span className="pmb-ticker-pill">LIVE</span>
          <span key={tickerIdx} className="pmb-ticker-text">
            {tickerLines[tickerIdx]}
          </span>
        </div>
      )}
    </div>
  );
}
