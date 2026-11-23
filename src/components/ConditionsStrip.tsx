import type { MatchConditions } from "../types";
import "./conditions.css";

const ICON: Record<string, string> = {
  clear: "☀",
  overcast: "☁",
  rain: "🌧",
  wind: "🌬",
  hot: "🔥",
  snow: "❄",
};

function tone(pitch: number) {
  return pitch >= 80 ? "good" : pitch >= 62 ? "" : pitch >= 45 ? "ok" : "bad";
}

/**
 * The weather, temperature, pitch and referee for a match, in one line of
 * chips with the advice underneath. `confidence` marks a forecast.
 */
export default function ConditionsStrip({ c, confidence, advice = true, compact }: { c: MatchConditions; confidence?: number; advice?: boolean; compact?: boolean }) {
  const forecast = confidence !== undefined && confidence < 100;
  return (
    <div className={`conditions ${compact ? "compact" : ""}`}>
      <div className="conditions-chips">
        <span className="cond-chip" data-tip={forecast ? `Forecast, ${confidence}% sure. It may still change.` : "Weather at kick-off"}>
          <i aria-hidden>{ICON[c.weather] ?? "☁"}</i>
          {c.weather_label}
          {forecast && <small> (forecast)</small>}
        </span>
        <span className="cond-chip" data-tip="Temperature at kick-off. Heat tires players faster.">
          {c.temperature}°C
        </span>
        <span className={`cond-chip tone-${tone(c.pitch)}`} data-tip="The playing surface. A poor pitch slows passing, spoils first touches and causes more injuries.">
          Pitch: {c.pitch_label}
          <span className="cond-meter" aria-hidden>
            <span style={{ width: `${Math.max(4, Math.min(100, c.pitch))}%` }} />
          </span>
        </span>
        {c.referee_name ? (
          <span className="cond-chip" data-tip={`Strictness ${c.referee_strictness}/100. Whistle ${c.referee_style.whistle}, advantage ${c.referee_style.advantage}, consistency ${c.referee_style.consistency}, accuracy ${c.referee_style.accuracy}.`}>
            Referee: <strong>{c.referee_name}</strong>
            {c.referee_type && <small> · {c.referee_type}</small>}
          </span>
        ) : (
          <span className="cond-chip muted" data-tip="Referees are named two days before the match.">
            Referee not named yet
          </span>
        )}
      </div>
      {advice && c.advice.length > 0 && (
        <ul className="conditions-advice">
          {c.advice.map((a) => (
            <li key={a}>{a}</li>
          ))}
        </ul>
      )}
    </div>
  );
}
