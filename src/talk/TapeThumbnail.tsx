import type { TapeHighlight } from "../types";
import { buildThumbnailGeometry, stripLeadingMinute } from "./filmHelpers";

/**
 * Compact static mini-pitch thumbnail for a Coach's Tape moment.
 * Visualises the ball carrier, the unmarked teammate + dashed passing lane
 * (or shot trajectory), and lets the manager jump straight to that moment on the 2D pitch.
 */
export default function TapeThumbnail({
  highlight,
  teamColor = "#3b82f6",
  attacksRight = true,
  active = false,
  canWatch = false,
  onWatch,
}: {
  highlight: TapeHighlight;
  teamColor?: string;
  attacksRight?: boolean;
  active?: boolean;
  canWatch?: boolean;
  onWatch?: () => void;
}) {
  const geo = buildThumbnailGeometry(highlight, attacksRight);
  const laneColor = geo.isPositive ? "#34d399" : "#facc15";
  const cleanTitle = stripLeadingMinute(highlight.title, highlight.minute);

  // Compute arrowhead tip shortened to the target dot's perimeter.
  let arrowPoints: string | null = null;
  if (geo.target) {
    const dx = geo.target.x - geo.actor.x;
    const dy = geo.target.y - geo.actor.y;
    const len = Math.hypot(dx, dy);
    if (len > 10) {
      const ux = dx / len;
      const uy = dy / len;
      const tx = geo.target.x - ux * 5.2;
      const ty = geo.target.y - uy * 5.2;
      const angle = Math.atan2(dy, dx);
      const head = 4.6;
      const p1x = tx - head * Math.cos(angle - Math.PI / 6);
      const p1y = ty - head * Math.sin(angle - Math.PI / 6);
      const p2x = tx - head * Math.cos(angle + Math.PI / 6);
      const p2y = ty - head * Math.sin(angle + Math.PI / 6);
      arrowPoints = `${tx.toFixed(1)},${ty.toFixed(1)} ${p1x.toFixed(1)},${p1y.toFixed(1)} ${p2x.toFixed(1)},${p2y.toFixed(1)}`;
    }
  }

  const svg = (
    <svg
      className="ms-tape-thumb-svg"
      viewBox="0 0 100 64"
      width="98"
      height="63"
      aria-hidden="true"
    >
      {/* Grass stripes */}
      <rect x="0" y="0" width="100" height="64" rx="4" fill="#18472b" />
      <rect x="16" y="0" width="16" height="64" fill="rgba(255,255,255,0.035)" />
      <rect x="48" y="0" width="16" height="64" fill="rgba(255,255,255,0.035)" />
      <rect x="80" y="0" width="16" height="64" fill="rgba(255,255,255,0.035)" />

      {/* Pitch markings (attacking goal highlighted on matching side of half) */}
      <rect x="4" y="4" width="92" height="56" fill="none" stroke="rgba(255,255,255,0.28)" strokeWidth="0.9" />
      <line x1="50" y1="4" x2="50" y2="60" stroke="rgba(255,255,255,0.22)" strokeWidth="0.8" />
      <circle cx="50" cy="32" r="8.5" fill="none" stroke="rgba(255,255,255,0.22)" strokeWidth="0.8" />
      {/* Left penalty box + goal */}
      <rect
        x="4"
        y="16"
        width="14"
        height="32"
        fill="none"
        stroke={geo.attacksRight ? "rgba(255,255,255,0.22)" : "rgba(255,255,255,0.38)"}
        strokeWidth={geo.attacksRight ? "0.8" : "0.95"}
      />
      {!geo.attacksRight && (
        <rect x="1.5" y="25" width="2.5" height="14" fill="none" stroke="rgba(255,255,255,0.55)" strokeWidth="0.9" />
      )}
      {/* Right penalty box + goal */}
      <rect
        x="82"
        y="16"
        width="14"
        height="32"
        fill="none"
        stroke={geo.attacksRight ? "rgba(255,255,255,0.38)" : "rgba(255,255,255,0.22)"}
        strokeWidth={geo.attacksRight ? "0.95" : "0.8"}
      />
      {geo.attacksRight && (
        <rect x="96" y="25" width="2.5" height="14" fill="none" stroke="rgba(255,255,255,0.55)" strokeWidth="0.9" />
      )}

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

      {/* Unmarked teammate halo + passing lane + arrowhead */}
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
          {arrowPoints && <polygon points={arrowPoints} fill={laneColor} />}
          <circle
            cx={geo.target.x}
            cy={geo.target.y}
            r="4"
            fill={teamColor}
            stroke={laneColor}
            strokeWidth="1.5"
          />
        </>
      )}

      {/* Off-ball defensive tracking halo */}
      {geo.isOffBall && (
        <circle
          cx={geo.actor.x}
          cy={geo.actor.y}
          r="9"
          fill="rgba(251, 191, 36, 0.14)"
          stroke="rgba(251, 191, 36, 0.65)"
          strokeWidth="1"
          strokeDasharray="2.2 1.8"
        />
      )}

      {/* Actor dot + ball (ball omitted on off-ball tracking lapses) */}
      <circle
        cx={geo.actor.x}
        cy={geo.actor.y}
        r="4.3"
        fill={teamColor}
        stroke={geo.isOffBall ? "#fbbf24" : "#38d9a9"}
        strokeWidth="1.6"
      />
      {!geo.isOffBall && (
        <circle
          cx={geo.actor.x + (geo.attacksRight ? 3.2 : -3.2)}
          cy={geo.actor.y + 2.6}
          r="1.8"
          fill="#ffffff"
          stroke="#111827"
          strokeWidth="0.6"
        />
      )}

      {/* Minute stamp */}
      <rect x="5" y="5" width="19" height="10" rx="2" fill="rgba(8, 13, 22, 0.8)" />
      <text x="14.5" y="12" textAnchor="middle" fontSize="6.4" fontWeight="700" fill="#f8fafc">
        {highlight.minute}'
      </text>

      {/* Attacking direction cue matching replay half */}
      <rect x="81" y="5" width="14" height="10" rx="2" fill="rgba(8, 13, 22, 0.72)" />
      <text x="88" y="12.2" textAnchor="middle" fontSize="6.5" fontWeight="700" fill="rgba(248, 250, 252, 0.88)">
        {geo.attacksRight ? "→" : "←"}
      </text>

      {/* Open space tag bottom-left when available */}
      {geo.openSpaceM !== null && geo.openSpaceM >= 3 && (
        <>
          <rect x="5" y="49" width="23" height="10" rx="2" fill="rgba(8, 13, 22, 0.78)" />
          <text x="16.5" y="56" textAnchor="middle" fontSize="5.8" fontWeight="700" fill="#fde047">
            {Math.round(geo.openSpaceM)}m
          </text>
        </>
      )}
    </svg>
  );

  if (canWatch && onWatch) {
    return (
      <button
        type="button"
        className={`ms-tape-thumb-btn${active ? " is-active" : ""}`}
        onClick={onWatch}
        aria-label={`Watch ${highlight.minute}' clip: ${cleanTitle}`}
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
