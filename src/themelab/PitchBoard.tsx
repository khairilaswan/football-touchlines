import type { FormationKey, MentalityKey, ShowcaseThemeId, SquadPlayer } from "./themeData";
import { FORMATIONS, formatRating } from "./themeData";

interface PitchBoardProps {
  themeId: ShowcaseThemeId;
  formation: FormationKey;
  mentality: MentalityKey;
  players: SquadPlayer[];
  selectedPlayerId: string;
  onSelectPlayer: (id: string) => void;
  ratingScale: "100" | "20";
  blueprintLight?: boolean;
  terraceDark?: boolean;
  accentHex?: string;
  perspective3D?: boolean;
}

interface PitchVisual {
  bg: string;
  stripe: string;
  line: string;
  gridLine?: string;
  nodeBg: string;
  nodeText: string;
  nodeBorder: string;
  nodeActiveBg: string;
  nodeActiveText: string;
  nodeActiveBorder: string;
  labelColor: string;
  labelBg: string;
}

function getPitchVisual(
  themeId: ShowcaseThemeId,
  blueprintLight: boolean,
  terraceDark: boolean,
  accentHex?: string,
): PitchVisual {
  switch (themeId) {
    case "super-sunday":
      return {
        bg: "#0F1C17",
        stripe: "#13231D",
        line: "rgba(212, 255, 0, 0.34)",
        nodeBg: "#151922",
        nodeText: "#F5F7FA",
        nodeBorder: "rgba(255,255,255,0.28)",
        nodeActiveBg: "#D4FF00",
        nodeActiveText: "#0E1015",
        nodeActiveBorder: "#FFFFFF",
        labelColor: "#F5F7FA",
        labelBg: "rgba(14, 16, 21, 0.88)",
      };
    case "dynamic-club": {
      const accent = accentHex || "#C8102E";
      return {
        bg: "#12261C",
        stripe: "#162E22",
        line: "rgba(255, 255, 255, 0.32)",
        nodeBg: "#11161F",
        nodeText: "#FFFFFF",
        nodeBorder: "rgba(255, 255, 255, 0.45)",
        nodeActiveBg: accent,
        nodeActiveText: "#FFFFFF",
        nodeActiveBorder: "#FFFFFF",
        labelColor: "#FFFFFF",
        labelBg: "rgba(13, 16, 22, 0.86)",
      };
    }
    case "executive-boardroom":
      return {
        bg: "#141917",
        stripe: "#181E1B",
        line: "rgba(214, 178, 110, 0.34)",
        nodeBg: "#18191D",
        nodeText: "#F5F2EB",
        nodeBorder: "rgba(214, 178, 110, 0.52)",
        nodeActiveBg: "#D6B26E",
        nodeActiveText: "#121316",
        nodeActiveBorder: "#F5F2EB",
        labelColor: "#F5F2EB",
        labelBg: "rgba(18, 19, 22, 0.90)",
      };
    case "terrace-retro":
      return terraceDark
        ? {
            bg: "#0E3325",
            stripe: "#134230",
            line: "rgba(255, 255, 255, 0.55)",
            nodeBg: "#0D1829",
            nodeText: "#FFFFFF",
            nodeBorder: "#F5A623",
            nodeActiveBg: "#F5A623",
            nodeActiveText: "#0D1829",
            nodeActiveBorder: "#FFFFFF",
            labelColor: "#FFFFFF",
            labelBg: "#0D1829",
          }
        : {
            bg: "#1F7A4C",
            stripe: "#258956",
            line: "rgba(242, 239, 230, 0.72)",
            nodeBg: "#F2EFE6",
            nodeText: "#101828",
            nodeBorder: "#101828",
            nodeActiveBg: "#1B56E0",
            nodeActiveText: "#FFFFFF",
            nodeActiveBorder: "#101828",
            labelColor: "#101828",
            labelBg: "#F2EFE6",
          };
    case "matchday-editorial":
      return {
        bg: "#EFECE4",
        stripe: "#E8E4DA",
        line: "rgba(17, 18, 20, 0.30)",
        nodeBg: "#FFFFFF",
        nodeText: "#111214",
        nodeBorder: "#111214",
        nodeActiveBg: "#E63926",
        nodeActiveText: "#FFFFFF",
        nodeActiveBorder: "#111214",
        labelColor: "#111214",
        labelBg: "rgba(247, 245, 240, 0.94)",
      };
    case "tunnel-daylight":
      return {
        bg: "#E9F2EE",
        stripe: "#DFECE6",
        line: "rgba(14, 159, 110, 0.38)",
        nodeBg: "#FFFFFF",
        nodeText: "#111827",
        nodeBorder: "#CBD5E1",
        nodeActiveBg: "#1D5BFF",
        nodeActiveText: "#FFFFFF",
        nodeActiveBorder: "#1D5BFF",
        labelColor: "#111827",
        labelBg: "rgba(255, 255, 255, 0.94)",
      };
    case "tactical-blueprint":
      return blueprintLight
        ? {
            bg: "#E2E6EC",
            stripe: "#E2E6EC",
            line: "rgba(11, 31, 58, 0.44)",
            gridLine: "rgba(11, 31, 58, 0.08)",
            nodeBg: "#FFFFFF",
            nodeText: "#0B1F3A",
            nodeBorder: "#0B1F3A",
            nodeActiveBg: "#0B1F3A",
            nodeActiveText: "#C8FF2E",
            nodeActiveBorder: "#0B1F3A",
            labelColor: "#0B1F3A",
            labelBg: "rgba(255, 255, 255, 0.92)",
          }
        : {
            bg: "#091A32",
            stripe: "#091A32",
            line: "rgba(200, 255, 46, 0.42)",
            gridLine: "rgba(148, 197, 255, 0.11)",
            nodeBg: "#0F294A",
            nodeText: "#EEF6FF",
            nodeBorder: "rgba(148, 197, 255, 0.55)",
            nodeActiveBg: "#C8FF2E",
            nodeActiveText: "#08172B",
            nodeActiveBorder: "#FFFFFF",
            labelColor: "#EEF6FF",
            labelBg: "rgba(8, 23, 43, 0.92)",
          };
  }
}

export default function PitchBoard({
  themeId,
  formation,
  mentality,
  players,
  selectedPlayerId,
  onSelectPlayer,
  ratingScale,
  blueprintLight = false,
  terraceDark = false,
  accentHex,
  perspective3D = false,
}: PitchBoardProps) {
  const nodes = FORMATIONS[formation];
  const visual = getPitchVisual(themeId, blueprintLight, terraceDark, accentHex);
  const playerMap = new Map(players.map((p) => [p.id, p]));
  const pressOffset = mentality === "high-press" ? -4.5 : mentality === "controlled" ? 2.5 : 0;

  return (
    <div className={`tl-pitch-stage ${perspective3D ? "is-3d" : ""}`}>
      <div className="tl-pitch-wrap" data-testid="tactics-pitch">
      <svg
        viewBox="0 0 360 480"
        className="tl-pitch-svg"
        role="img"
        aria-label={`Interactive ${formation} tactical pitch`}
      >
        <rect x="0" y="0" width="360" height="480" fill={visual.bg} />

        {/* Mowed turf stripes or architectural drafting grid */}
        {visual.gridLine ? (
          <g stroke={visual.gridLine} strokeWidth="1">
            {Array.from({ length: 12 }, (_, i) => (
              <line key={`vx-${i}`} x1={i * 30} y1="0" x2={i * 30} y2="480" />
            ))}
            {Array.from({ length: 16 }, (_, i) => (
              <line key={`hy-${i}`} x1="0" y1={i * 30} x2="360" y2={i * 30} />
            ))}
          </g>
        ) : (
          <g>
            {[0, 2, 4, 6, 8].map((band) => (
              <rect
                key={band}
                x="14"
                y={14 + band * 45.2}
                width="332"
                height="45.2"
                fill={visual.stripe}
              />
            ))}
          </g>
        )}

        {/* Outer pitch markings */}
        <g fill="none" stroke={visual.line} strokeWidth="1.6">
          <rect x="16" y="16" width="328" height="448" />
          <line x1="16" y1="240" x2="344" y2="240" />
          <circle cx="180" cy="240" r="44" />
          <circle cx="180" cy="240" r="2.5" fill={visual.line} />
          {/* Top attacking penalty box */}
          <rect x="88" y="16" width="184" height="72" />
          <rect x="134" y="16" width="92" height="26" />
          <path d="M 142 88 A 42 42 0 0 0 218 88" />
          {/* Bottom defending penalty box */}
          <rect x="88" y="392" width="184" height="72" />
          <rect x="134" y="438" width="92" height="26" />
          <path d="M 142 392 A 42 42 0 0 1 218 392" />
        </g>

        {/* Pressing line indicator */}
        <line
          x1="22"
          y1={mentality === "high-press" ? 132 : mentality === "controlled" ? 214 : 174}
          x2="338"
          y2={mentality === "high-press" ? 132 : mentality === "controlled" ? 214 : 174}
          stroke={visual.nodeActiveBg}
          strokeWidth="1.25"
          strokeDasharray="5 5"
          opacity="0.72"
        />
        <text
          x="334"
          y={(mentality === "high-press" ? 132 : mentality === "controlled" ? 214 : 174) - 6}
          textAnchor="end"
          fontSize="9.5"
          fontWeight="700"
          fill={visual.line}
          className="tl-pitch-mono"
        >
          {mentality === "high-press"
            ? "HIGH PRESS LINE"
            : mentality === "controlled"
              ? "MID-BLOCK LINE"
              : "BALANCED LINE"}
        </text>
      </svg>

      {/* Interactive native HTML buttons overlaid at exact pitch coordinates for accessibility & keyboard support */}
      <div className="tl-pitch-nodes">
        {nodes.map((node) => {
          const p = playerMap.get(node.playerId);
          if (!p) return null;
          const isSelected = p.id === selectedPlayerId;
          const shiftedY = node.slot === "GK" ? node.y : Math.max(12, Math.min(82, node.y + pressOffset));
          const shortLast = p.name.split(" ")[1]?.split("-")[0] ?? p.name;

          return (
            <button
              key={node.playerId}
              type="button"
              className={`tl-pitch-node ${isSelected ? "is-selected" : ""}`}
              style={{
                left: `${node.x}%`,
                top: `${shiftedY}%`,
              }}
              aria-pressed={isSelected}
              aria-label={`Select ${p.name}, ${node.slot}, rating ${formatRating(p.rating, ratingScale)}`}
              onClick={() => onSelectPlayer(p.id)}
            >
              <span
                className="tl-pitch-disc"
                style={{
                  background: isSelected ? visual.nodeActiveBg : visual.nodeBg,
                  color: isSelected ? visual.nodeActiveText : visual.nodeText,
                  borderColor: isSelected ? visual.nodeActiveBorder : visual.nodeBorder,
                }}
              >
                {p.shirt}
              </span>
              <span
                className="tl-pitch-name"
                style={{
                  background: visual.labelBg,
                  color: visual.labelColor,
                  borderColor: isSelected ? visual.nodeActiveBg : "transparent",
                }}
              >
                {shortLast} · {formatRating(p.rating, ratingScale)}
              </span>
            </button>
          );
        })}
      </div>
      </div>
    </div>
  );
}
