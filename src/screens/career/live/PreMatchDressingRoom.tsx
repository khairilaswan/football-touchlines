import { useMemo } from "react";
import type { LiveStart, Position } from "../../../types";
import { resolveAwayKit } from "./kitColors";
import type { Talks } from "./TeamTalk";
import "./pre-match-stage.css";

const WEATHER_LABEL: Record<string, string> = {
  clear: "Clear skies",
  sunny: "Sunny",
  cloudy: "Overcast",
  rain: "Rain",
  heavy_rain: "Heavy rain",
  windy: "Breezy",
  snow: "Snow",
  fog: "Misty",
};

const POS_ORDER: Record<Position, number> = {
  GK: 0,
  LB: 1,
  CB: 2,
  RB: 3,
  DM: 4,
  CM: 5,
  AM: 6,
  LW: 7,
  RW: 8,
  ST: 9,
};

function pitchQualityLabel(v: number): string {
  if (v >= 85) return "Excellent";
  if (v >= 70) return "Very good";
  if (v >= 55) return "Good";
  if (v >= 40) return "Worn";
  return "Heavy";
}

function surname(full: string): string {
  const parts = full.trim().split(/\s+/);
  return parts.length > 1 ? parts[parts.length - 1] : full;
}

export interface PreMatchDressingRoomProps {
  start: LiveStart;
  homeFormation: string;
  awayFormation: string;
  talks: Talks;
  onOpenTalk: () => void;
  onOpenTactics: () => void;
  onKickOff: () => void;
}

/**
 * Dressing-room pre-match stage rendered in place of the live pitch canvas
 * while `preMatch` is true, so players never appear in kick-off formations
 * before the manager has given the team talk and headed out to kick off.
 */
export default function PreMatchDressingRoom({
  start,
  homeFormation,
  awayFormation,
  talks,
  onOpenTalk,
  onOpenTactics,
  onKickOff,
}: PreMatchDressingRoomProps) {
  const { home, away } = start;
  const awayKit = useMemo(
    () => resolveAwayKit(home.kit_primary, away.kit_primary, away.kit_secondary),
    [home.kit_primary, away.kit_primary, away.kit_secondary],
  );
  const individualCount = Object.keys(talks.players ?? {}).length;
  const talked = Boolean(talks.team) || individualCount > 0;

  const homeXI = useMemo(
    () => [...home.starters].sort((a, b) => (POS_ORDER[a.natural_position] ?? 99) - (POS_ORDER[b.natural_position] ?? 99)),
    [home.starters],
  );
  const awayXI = useMemo(
    () => [...away.starters].sort((a, b) => (POS_ORDER[a.natural_position] ?? 99) - (POS_ORDER[b.natural_position] ?? 99)),
    [away.starters],
  );

  const weatherText = WEATHER_LABEL[String(start.weather).toLowerCase()] ?? String(start.weather);
  const tempText = start.conditions?.temperature != null ? `${Math.round(start.conditions.temperature)}°C` : null;
  const pitchText = start.conditions?.pitch != null ? `Pitch: ${start.conditions.pitch_label || pitchQualityLabel(start.conditions.pitch)}` : null;
  const refText = start.conditions?.referee_name ? `Ref: ${start.conditions.referee_name}` : null;
  const crowdText = (start.attendance ?? 0) > 0 ? `Crowd ${start.attendance!.toLocaleString()}` : null;

  return (
    <section className="pmd-stage" aria-label="Dressing room before kick-off" data-testid="prematch-dressing-room">
      <div className="pmd-backdrop-glow" aria-hidden="true" />

      <div className="pmd-inner">
        {/* Quiet unboxed matchday metadata line */}
        <header className="pmd-meta-bar">
          <span>{start.competition}</span>
          <span aria-hidden="true">·</span>
          <span>{start.stadium}</span>
          {crowdText && (
            <>
              <span aria-hidden="true">·</span>
              <span>{crowdText}</span>
            </>
          )}
          <span aria-hidden="true">·</span>
          <span>
            {weatherText}
            {tempText ? ` (${tempText})` : ""}
          </span>
          {pitchText && (
            <>
              <span aria-hidden="true">·</span>
              <span>{pitchText}</span>
            </>
          )}
          {refText && (
            <>
              <span aria-hidden="true">·</span>
              <span>{refText}</span>
            </>
          )}
        </header>

        {/* Matchup banner */}
        <div className="pmd-matchup">
          <div className="pmd-club is-home">
            <span
              className="pmd-crest"
              style={{ background: home.kit_primary, borderColor: home.kit_secondary }}
              aria-hidden="true"
            >
              {home.short_name.slice(0, 3).toUpperCase()}
            </span>
            <div className="pmd-club-info">
              <div className="pmd-club-name">{home.name}</div>
              <div className="pmd-club-sub">
                Home · {homeFormation}
                {start.side === 0 ? " · Your side" : ""}
              </div>
            </div>
          </div>

          <div className="pmd-vs-block">
            <span className="pmd-vs-kicker">Dressing room</span>
            <strong className="pmd-vs-mark">VS</strong>
            <span className="pmd-vs-note">Players have not taken the pitch yet</span>
          </div>

          <div className="pmd-club is-away">
            <div className="pmd-club-info is-right">
              <div className="pmd-club-name">{away.name}</div>
              <div className="pmd-club-sub">
                {start.side === 1 ? "Your side · " : ""}
                {awayFormation} · Away
              </div>
            </div>
            <span
              className="pmd-crest"
              style={{ background: awayKit.primary, borderColor: awayKit.secondary }}
              aria-hidden="true"
            >
              {away.short_name.slice(0, 3).toUpperCase()}
            </span>
          </div>
        </div>

        {/* Starting XIs side-by-side preview */}
        <div className="pmd-lineups">
          <div className="pmd-xi-col">
            <div className="pmd-xi-head">
              <strong>{home.short_name} Starting XI</strong>
              <span>{homeFormation}</span>
            </div>
            <ul className="pmd-xi-list">
              {homeXI.map((p) => (
                <li key={p.id} className="pmd-xi-row">
                  <span className={`pos pos-${p.natural_position}`}>{p.natural_position}</span>
                  <span className="pmd-xi-num">{p.number}</span>
                  <span className="pmd-xi-name">{surname(p.name)}</span>
                </li>
              ))}
            </ul>
          </div>

          <div className="pmd-xi-col">
            <div className="pmd-xi-head">
              <strong>{away.short_name} Starting XI</strong>
              <span>{awayFormation}</span>
            </div>
            <ul className="pmd-xi-list">
              {awayXI.map((p) => (
                <li key={p.id} className="pmd-xi-row">
                  <span className={`pos pos-${p.natural_position}`}>{p.natural_position}</span>
                  <span className="pmd-xi-num">{p.number}</span>
                  <span className="pmd-xi-name">{surname(p.name)}</span>
                </li>
              ))}
            </ul>
          </div>
        </div>

        {/* Dressing room status + clear action hierarchy */}
        <footer className="pmd-actions-bar">
          <div className="pmd-talk-status">
            <strong>{talked ? "Team talk delivered" : "Waiting in the dressing room"}</strong>
            <span>
              {talked
                ? `${talks.team ? "Team addressed" : "Ready"}${individualCount > 0 ? ` · ${individualCount} individual ${individualCount === 1 ? "word" : "words"}` : ""}. Head out to the touchline when ready.`
                : start.atmosphere_note ?? "Give your pre-match team talk or make last-minute tactical tweaks before kick-off."}
            </span>
          </div>

          <div className="pmd-btns">
            <button type="button" className="secondary" onClick={onOpenTactics}>
              Tactics &amp; Subs
            </button>
            <button
              type="button"
              className={talked ? "secondary" : "pmd-btn-primary"}
              onClick={onOpenTalk}
            >
              {talked ? "Team Talk ✓" : "Give Team Talk"}
            </button>
            <button
              type="button"
              className={talked ? "pmd-btn-primary" : "secondary"}
              onClick={onKickOff}
            >
              Head Out &amp; Kick Off
            </button>
          </div>
        </footer>
      </div>
    </section>
  );
}
