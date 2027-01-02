import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { niceDate, koText } from "../../api";
import type { CareerHeader, FixtureRow, MatchForecast } from "../../types";
import ConditionsStrip from "../../components/ConditionsStrip";
import Crest from "../../components/Crest";
import Kit from "../../components/Kit";
import { pdsApi } from "../../pds/api";
import StateChips, { ImpactArrows } from "../../pds/StateChips";
import type { MatchdayOverview } from "../../pds/types";
import { CompetitionLink } from "../../ui/GameNav";
import { usePrefs } from "../../ui/prefs";
import { getCachedPreMatch, preMatchCacheKey, prefetchPreMatch } from "./preMatchLoad";

function MatchdayPdsStrip({ md, showNumbers }: { md: MatchdayOverview; showNumbers: boolean }) {
  const hasAny = md.team.length > 0 || md.players.length > 0 || md.opponent_intel.length > 0 || md.opponent_team.length > 0;
  if (!hasAny) return null;
  const lifted = md.players.filter((p) => p.net > 0).slice(0, 3);
  const dipped = md.players.filter((p) => p.net < 0).slice(0, 3);
  return (
    <div className="pds-prematch-box">
      {md.team.length > 0 && (
        <div className="pds-prematch-row">
          <strong>Matchday mood:</strong>
          <StateChips states={md.team} named showNumbers={showNumbers} />
        </div>
      )}
      {lifted.length > 0 && (
        <div className="pds-prematch-row">
          <strong className="pds-up">Flying:</strong>
          {lifted.map((p) => (
            <span key={p.id} className="pds-prematch-row">
              <span>{p.name}</span>
              <ImpactArrows impact={p.impact} compact />
            </span>
          ))}
        </div>
      )}
      {dipped.length > 0 && (
        <div className="pds-prematch-row">
          <strong className="pds-down">Struggling:</strong>
          {dipped.map((p) => (
            <span key={p.id} className="pds-prematch-row">
              <span>{p.name}</span>
              <ImpactArrows impact={p.impact} compact />
            </span>
          ))}
        </div>
      )}
      {(md.opponent_team.length > 0 || md.opponent_intel.length > 0) && (
        <div className="pds-prematch-row">
          <strong>{md.opponent_name} intel:</strong>
          {md.opponent_team.length > 0 && <StateChips states={md.opponent_team} named max={2} showNumbers={showNumbers} />}
          {md.opponent_intel.slice(0, 2).map((p) => (
            <span key={p.id} className="pds-prematch-row">
              <span className="muted">{p.name}</span>
              <StateChips states={p.states} named max={1} showNumbers={showNumbers} />
            </span>
          ))}
        </div>
      )}
    </div>
  );
}

function ConditionsPlaceholder() {
  return (
    <div className="v4-prematch-cond-placeholder" aria-hidden="true">
      <div className="v4-prematch-skel-row">
        <span className="v4-prematch-skel-chip" style={{ width: 78 }} />
        <span className="v4-prematch-skel-chip" style={{ width: 54 }} />
        <span className="v4-prematch-skel-chip" style={{ width: 124 }} />
        <span className="v4-prematch-skel-chip" style={{ width: 176 }} />
      </div>
      <span className="v4-prematch-skel-line" />
    </div>
  );
}

export default function PreMatch({
  fixture,
  header,
  busy,
  onPlay,
  onTactics,
  onClose,
  initialForecast,
  initialMd,
}: {
  fixture: FixtureRow;
  header: CareerHeader;
  busy: string | null;
  onPlay: (watch: boolean) => void;
  onTactics: () => void;
  onClose: () => void;
  initialForecast?: MatchForecast | null;
  initialMd?: MatchdayOverview | null;
}) {
  const [prefs] = usePrefs();
  const isV4 = prefs.uiVersion === "v4";
  const cacheKey = preMatchCacheKey(header.date, fixture.id);
  const cached = getCachedPreMatch(cacheKey);
  const hasPreset = initialForecast !== undefined || initialMd !== undefined;

  const [forecast, setForecast] = useState<MatchForecast | null>(() =>
    initialForecast !== undefined ? initialForecast : (cached?.forecast ?? null),
  );
  const [md, setMd] = useState<MatchdayOverview | null>(() =>
    initialMd !== undefined ? initialMd : (cached?.md ?? null),
  );
  const [loading, setLoading] = useState<boolean>(() => !hasPreset && !cached);

  useEffect(() => {
    if (hasPreset) {
      setForecast(initialForecast ?? null);
      setMd(initialMd ?? null);
      setLoading(false);
      return;
    }
    const hit = getCachedPreMatch(cacheKey);
    if (hit) {
      setForecast(hit.forecast);
      setMd(hit.md);
      setLoading(false);
      return;
    }
    let live = true;
    setLoading(true);
    prefetchPreMatch(
      cacheKey,
      () => invoke<MatchForecast>("match_forecast", { fixture: fixture.id }),
      () => pdsApi.matchday(fixture.id),
    ).then((bundle) => {
      if (!live) return;
      setForecast(bundle.forecast);
      setMd(bundle.md);
      setLoading(false);
    });
    return () => {
      live = false;
    };
  }, [cacheKey, fixture.id, hasPreset, initialForecast, initialMd]);

  if (isV4) {
    return (
      <div className="modal-backdrop">
        <div className="modal prematch v4-prematch-modal" role="dialog" aria-label="Match day" data-testid="prematch-modal">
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
                <Kit primary={fixture.home_kit.primary} secondary={fixture.home_kit.secondary} pattern={fixture.home_kit.pattern} details={fixture.home_kit.details} size={44} />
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
                <Kit primary={fixture.away_kit.primary} secondary={fixture.away_kit.secondary} pattern={fixture.away_kit.pattern} details={fixture.away_kit.details} size={44} />
                <Crest club={fixture.away_id} seed={fixture.away_kit.crest} primary={fixture.away_kit.primary} secondary={fixture.away_kit.secondary} code={fixture.away_kit.code} size={58} />
              </div>
              <strong>{fixture.away}</strong>
              <small>AWAY SIDE</small>
            </div>
          </div>

          <p className="v4-prematch-venue">{fixture.venue}</p>
          <div className="v4-prematch-cond">
            {forecast ? (
              <ConditionsStrip c={forecast.conditions} confidence={forecast.confidence} />
            ) : loading ? (
              <ConditionsPlaceholder />
            ) : null}
          </div>
          {md && <MatchdayPdsStrip md={md} showNumbers={prefs.pdsNumbers} />}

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
      <div className="modal prematch" role="dialog" aria-label="Match day" data-testid="prematch-modal">
        <p className="muted small">
          <CompetitionLink id={fixture.competition_id} name={fixture.competition} />, {fixture.round_name} · {niceDate(fixture.date)} · {koText(fixture)}
        </p>
        <div className="versus big-versus">
          <div>
            <Crest club={fixture.home_id} seed={fixture.home_kit.crest} primary={fixture.home_kit.primary} secondary={fixture.home_kit.secondary} code={fixture.home_kit.code} size={52} />
            <Kit primary={fixture.home_kit.primary} secondary={fixture.home_kit.secondary} pattern={fixture.home_kit.pattern} details={fixture.home_kit.details} size={40} />
            <strong>{fixture.home}</strong>
          </div>
          <span className="muted">v</span>
          <div>
            <Crest club={fixture.away_id} seed={fixture.away_kit.crest} primary={fixture.away_kit.primary} secondary={fixture.away_kit.secondary} code={fixture.away_kit.code} size={52} />
            <Kit primary={fixture.away_kit.primary} secondary={fixture.away_kit.secondary} pattern={fixture.away_kit.pattern} details={fixture.away_kit.details} size={40} />
            <strong>{fixture.away}</strong>
          </div>
        </div>
        <p className="muted small center-text">{fixture.venue}</p>
        <div className="v4-prematch-cond">
          {forecast ? (
            <ConditionsStrip c={forecast.conditions} confidence={forecast.confidence} />
          ) : loading ? (
            <ConditionsPlaceholder />
          ) : null}
        </div>
        {md && <MatchdayPdsStrip md={md} showNumbers={prefs.pdsNumbers} />}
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
