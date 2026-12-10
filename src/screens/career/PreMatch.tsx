import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { niceDate, koText } from "../../api";
import type { CareerHeader, FixtureRow, MatchForecast } from "../../types";
import ConditionsStrip from "../../components/ConditionsStrip";
import Crest from "../../components/Crest";
import Kit from "../../components/Kit";
import { CompetitionLink } from "../../ui/GameNav";
import { usePrefs } from "../../ui/prefs";

export default function PreMatch({
  fixture,
  header,
  busy,
  onPlay,
  onTactics,
  onClose,
}: {
  fixture: FixtureRow;
  header: CareerHeader;
  busy: string | null;
  onPlay: (watch: boolean) => void;
  onTactics: () => void;
  onClose: () => void;
}) {
  const [prefs] = usePrefs();
  const isV4 = prefs.uiVersion === "v4";
  const [forecast, setForecast] = useState<MatchForecast | null>(null);
  useEffect(() => {
    let live = true;
    invoke<MatchForecast>("match_forecast", { fixture: fixture.id })
      .then((f) => live && setForecast(f))
      .catch(() => live && setForecast(null));
    return () => {
      live = false;
    };
  }, [fixture.id]);

  if (isV4) {
    return (
      <div className="modal-backdrop">
        <div className="modal prematch v4-prematch-modal" role="dialog" aria-label="Match day">
          <div className="v4-prematch-top">
            <p className="v4-hero-meta" style={{ margin: 0 }}>
              <CompetitionLink id={fixture.competition_id} name={fixture.competition} />
              <span className="v4-dot" aria-hidden="true">·</span>
              <span>{fixture.round_name}</span>
              <span className="v4-dot" aria-hidden="true">·</span>
              <span>{niceDate(fixture.date)}</span>
              <span className="v4-dot" aria-hidden="true">·</span>
              <span>{koText(fixture)}</span>
            </p>
            <span className="v4-hero-ribbon is-live">
              <span>MATCHDAY LIVE</span>
            </span>
          </div>

          <div className="v4-prematch-stage">
            <div className="v4-prematch-side">
              <div className="v4-prematch-badges">
                <Crest club={fixture.home_id} seed={fixture.home_kit.crest} primary={fixture.home_kit.primary} secondary={fixture.home_kit.secondary} code={fixture.home_kit.code} size={58} />
                <Kit primary={fixture.home_kit.primary} secondary={fixture.home_kit.secondary} pattern={fixture.home_kit.pattern} size={44} />
              </div>
              <strong>{fixture.home}</strong>
              <small>HOME SIDE</small>
            </div>

            <div className="v4-hero-vs-3d">
              <div className="v4-hero-vs-inner">
                <strong>VS</strong>
                <span>{koText(fixture)}</span>
              </div>
            </div>

            <div className="v4-prematch-side">
              <div className="v4-prematch-badges">
                <Kit primary={fixture.away_kit.primary} secondary={fixture.away_kit.secondary} pattern={fixture.away_kit.pattern} size={44} />
                <Crest club={fixture.away_id} seed={fixture.away_kit.crest} primary={fixture.away_kit.primary} secondary={fixture.away_kit.secondary} code={fixture.away_kit.code} size={58} />
              </div>
              <strong>{fixture.away}</strong>
              <small>AWAY SIDE</small>
            </div>
          </div>

          <p className="v4-prematch-venue">{fixture.venue}</p>
          {forecast && (
            <div className="v4-prematch-cond">
              <ConditionsStrip c={forecast.conditions} confidence={forecast.confidence} />
            </div>
          )}

          <div className="v4-prematch-actions">
            {header.seat.manager && (
              <button className="secondary v4-sec-gloss" onClick={onTactics} disabled={busy !== null}>
                Change tactics
              </button>
            )}
            <button className="secondary v4-sec-gloss" onClick={() => onPlay(false)} disabled={busy !== null} data-tip="Skip straight to the result">
              Quick result
            </button>
            <button className="v4-cta-gloss" onClick={() => onPlay(true)} disabled={busy !== null} data-tip={header.seat.manager ? "Watch in 2D and manage from the touchline: substitutions, tactics and shouts" : "Watch the match in 2D"}>
              {busy ?? (header.seat.manager ? "Go to the touchline" : "Watch live")}
            </button>
          </div>
          <button className="close" aria-label="Close" onClick={onClose} disabled={busy !== null}>
            ×
          </button>
        </div>
      </div>
    );
  }

  return (
    <div className="modal-backdrop">
      <div className="modal prematch" role="dialog" aria-label="Match day">
        <p className="muted small">
          <CompetitionLink id={fixture.competition_id} name={fixture.competition} />, {fixture.round_name} · {niceDate(fixture.date)} · {koText(fixture)}
        </p>
        <div className="versus big-versus">
          <div>
            <Crest club={fixture.home_id} seed={fixture.home_kit.crest} primary={fixture.home_kit.primary} secondary={fixture.home_kit.secondary} code={fixture.home_kit.code} size={52} />
            <Kit primary={fixture.home_kit.primary} secondary={fixture.home_kit.secondary} pattern={fixture.home_kit.pattern} size={40} />
            <strong>{fixture.home}</strong>
          </div>
          <span className="muted">v</span>
          <div>
            <Crest club={fixture.away_id} seed={fixture.away_kit.crest} primary={fixture.away_kit.primary} secondary={fixture.away_kit.secondary} code={fixture.away_kit.code} size={52} />
            <Kit primary={fixture.away_kit.primary} secondary={fixture.away_kit.secondary} pattern={fixture.away_kit.pattern} size={40} />
            <strong>{fixture.away}</strong>
          </div>
        </div>
        <p className="muted small center-text">{fixture.venue}</p>
        {forecast && <ConditionsStrip c={forecast.conditions} confidence={forecast.confidence} />}
        <div className="row end">
          {header.seat.manager && (
            <button className="secondary" onClick={onTactics} disabled={busy !== null}>
              Change tactics
            </button>
          )}
          <button className="secondary" onClick={() => onPlay(false)} disabled={busy !== null} data-tip="Skip straight to the result">
            Quick result
          </button>
          <button onClick={() => onPlay(true)} disabled={busy !== null} data-tip={header.seat.manager ? "Watch in 2D and manage from the touchline: substitutions, tactics and shouts" : "Watch the match in 2D"}>
            {busy ?? (header.seat.manager ? "Go to the touchline" : "Watch live")}
          </button>
        </div>
        <button className="close" aria-label="Close" onClick={onClose} disabled={busy !== null}>
          ×
        </button>
      </div>
    </div>
  );
}
