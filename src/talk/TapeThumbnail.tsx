import type { TapeHighlight } from "../types";
import { buildThumbnailGeometry, shortSurname } from "./filmHelpers";

/**
 * Compact static mini-pitch thumbnail for a Coach's Tape moment.
 * Visualises the ball carrier, the unmarked teammate + dashed passing lane
 * (or shot trajectory), and lets the manager jump straight to that moment on the 2D pitch.
 */
export default function TapeThumbnail({
  highlight,
  teamColor = "#3b82f6",
  active = false,
  canWatch = false,
  onWatch,
}: {
  highlight: TapeHighlight;
  teamColor?: string;
  active?: boolean;
  canWatch?: boolean;
  onWatch?: () => void;
}) {
  const geo = buildThumbnailGeometry(highlight);
  const actorShort = shortSurname(highlight.actor_name);
  const targetShort = highlight.target_name ? shortSurname(highlight.target_name) : null;
  const laneColor = geo.isPositive ? "#34d399" : "#facc15";

  const svg = (
    <svg
      className="ms-tape-thumb-svg"
      viewBox="0 0 100 64"
      width="112"
      height="72"
      aria-hidden="true"
    >
      {/* Grass stripes */}
      <rect x="0" y="0" width="100" height="64" rx="4" fill="#18472b" />
      <rect x="16" y="0" width="16" height="64" fill="rgba(255,255,255,0.035)" />
      <rect x="48" y="0" width="16" height="64" fill="rgba(255,255,255,0.035)" />
      <rect x="80" y="0" width="16" height="64" fill="rgba(255,255,255,0.035)" />

      {/* Pitch markings (attacking left -> right) */}
      <rect x="4" y="4" width="92" height="56" fill="none" stroke="rgba(255,255,255,0.28)" strokeWidth="0.9" />
      <line x1="50" y1="4" x2="50" y2="60" stroke="rgba(255,255,255,0.22)" strokeWidth="0.8" />
      <circle cx="50" cy="32" r="8.5" fill="none" stroke="rgba(255,255,255,0.22)" strokeWidth="0.8" />
      {/* Left penalty box */}
      <rect x="4" y="16" width="14" height="32" fill="none" stroke="rgba(255,255,255,0.24)" strokeWidth="0.8" />
      {/* Right (attacking) penalty box + goal */}
      <rect x="82" y="16" width="14" height="32" fill="none" stroke="rgba(255,255,255,0.34)" strokeWidth="0.9" />
      <rect x="96" y="25" width="2.5" height="14" fill="none" stroke="rgba(255,255,255,0.5)" strokeWidth="0.9" />

      {/* Shot line (for wasteful_shot / clinical finish) */}
      {geo.shotGoal && (
        <line
          x1={geo.actor.x}
          y1={geo.actor.y}
          x2={geo.shotGoal.x}
          y2={geo.shotGoal.y}
          stroke={geo.isPositive ? "#34d399" : "#f87171"}
          strokeWidth="1.6"
          strokeDasharray={geo.isPositive ? undefined : "2.5 2"}
          opacity="0.88"
        />
      )}

      {/* Unmarked teammate halo + passing lane */}
      {geo.target && (
        <>
          <circle
            cx={geo.target.x}
            cy={geo.target.y}
            r="8.5"
            fill="rgba(250, 204, 21, 0.14)"
            stroke="rgba(250, 204, 21, 0.45)"
            strokeWidth="0.8"
            strokeDasharray="2 1.5"
          />
          <line
            x1={geo.actor.x}
            y1={geo.actor.y}
            x2={geo.target.x}
            y2={geo.target.y}
            stroke={laneColor}
            strokeWidth="1.8"
            strokeDasharray="3.2 2.2"
          />
          <circle
            cx={geo.target.x}
            cy={geo.target.y}
            r="3.8"
            fill={teamColor}
            stroke={laneColor}
            strokeWidth="1.4"
          />
          {targetShort && (
            <text
              x={geo.target.x}
              y={geo.target.y < 18 ? geo.target.y + 10.5 : geo.target.y - 6}
              textAnchor="middle"
              fontSize="6.4"
              fontWeight="700"
              fill="#fef08a"
            >
              {targetShort.slice(0, 9)}
            </text>
          )}
        </>
      )}

      {/* Actor dot + ball */}
      <circle
        cx={geo.actor.x}
        cy={geo.actor.y}
        r="4.1"
        fill={teamColor}
        stroke="#38d9a9"
        strokeWidth="1.5"
      />
      <circle
        cx={geo.actor.x + 3.2}
        cy={geo.actor.y + 2.6}
        r="1.7"
        fill="#ffffff"
        stroke="#111827"
        strokeWidth="0.6"
      />
      <text
        x={geo.actor.x}
        y={geo.actor.y > 48 ? geo.actor.y - 6.5 : geo.actor.y + 10.5}
        textAnchor="middle"
        fontSize="6.4"
        fontWeight="700"
        fill="#ecfdf5"
      >
        {actorShort.slice(0, 9)}
      </text>

      {/* Minute stamp */}
      <rect x="5" y="5" width="18" height="9.5" rx="2" fill="rgba(8, 13, 22, 0.78)" />
      <text x="14" y="11.8" textAnchor="middle" fontSize="6.2" fontWeight="700" fill="#f8fafc">
        {highlight.minute}'
      </text>
    </svg>
  );

  if (canWatch && onWatch) {
    return (
      <button
        type="button"
        className={`ms-tape-thumb-btn${active ? " is-active" : ""}`}
        onClick={onWatch}
        aria-label={`Watch ${highlight.minute}' clip: ${highlight.title}`}
        title="Play this moment on the 2D pitch"
      >
        {svg}
        <span className="ms-tape-thumb-play" aria-hidden="true">▶</span>
      </button>
    );
  }

  return (
    <div className={`ms-tape-thumb-wrap${active ? " is-active" : ""}`}>
      {svg}
    </div>
  );
}
