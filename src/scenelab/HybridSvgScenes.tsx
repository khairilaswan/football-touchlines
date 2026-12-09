import { useEffect, useId, useMemo, useRef, useState, type ReactNode } from "react";
import officeCleanImg from "../assets/images/hybrid_office_clean_1796805369325.jpg";
import trainingDayImg from "../assets/images/hybrid_training_day_1796805368949.jpg";
import { quadToCssMatrix3d, quadToSvgPoints, type Quad2D } from "./perspective";
import {
  getFormationSpec,
  getTimePalette,
  sparklinePoints,
  type LabClubTheme,
  type LabFormationKey,
  type LabTimeOfDay,
  type LabWeather,
  type SceneActionEvent,
} from "./sceneData";

const STAGE_W = 1376;
const STAGE_H = 768;

interface OfficeProps {
  club: LabClubTheme;
  time: LabTimeOfDay;
  weather: LabWeather;
  formation: LabFormationKey;
  onAction: (ev: SceneActionEvent) => void;
}

interface TrainingProps {
  club: LabClubTheme;
  time: LabTimeOfDay;
  weather: LabWeather;
  onAction: (ev: SceneActionEvent) => void;
}

/**
 * Pixel-measured 4-corner inner-bezel quads in native 1376x768 photo coordinates
 * [topLeft, topRight, bottomRight, bottomLeft].
 */
const OFFICE_QUADS: Record<"whiteboard" | "tv" | "laptop" | "phone", Quad2D> = {
  whiteboard: [
    { x: 74, y: 66 },
    { x: 398, y: 228 },
    { x: 398, y: 429 },
    { x: 74, y: 509 },
  ],
  tv: [
    { x: 1012, y: 241 },
    { x: 1293, y: 122 },
    { x: 1306, y: 474 },
    { x: 1021, y: 422 },
  ],
  laptop: [
    { x: 614, y: 521 },
    { x: 770, y: 521 },
    { x: 773, y: 623 },
    { x: 611, y: 623 },
  ],
  phone: [
    { x: 897, y: 662 },
    { x: 938, y: 662 },
    { x: 962, y: 697 },
    { x: 917, y: 697 },
  ],
};

const TRAINING_QUADS: Record<"shelterMonitor" | "pitchRadar", Quad2D> = {
  shelterMonitor: [
    { x: 198, y: 328 },
    { x: 323, y: 328 },
    { x: 323, y: 416 },
    { x: 198, y: 416 },
  ],
  pitchRadar: [
    { x: 864, y: 500 },
    { x: 1286, y: 500 },
    { x: 1356, y: 716 },
    { x: 940, y: 716 },
  ],
};

const RAIN_DROPS = Array.from({ length: 48 }, (_, i) => ({
  x: ((i * 83) % 1344) + 16,
  y: ((i * 47) % 620) + 18,
  len: 20 + (i % 3) * 10,
  delay: ((i * 0.08) % 0.84).toFixed(2),
}));

/**
 * Scales a fixed 1376x768 coordinate space cleanly inside `.lab-viewport`
 * so the photograph, SVG overlay, and CSS matrix3d-warped screens remain
 * mathematically pixel-locked at every browser size with zero drift.
 */
function ScaledStage({ children }: { children: ReactNode }) {
  const hostRef = useRef<HTMLDivElement>(null);
  const [scale, setScale] = useState(0.5);

  useEffect(() => {
    const el = hostRef.current;
    if (!el) return;
    const update = () => {
      const rect = el.getBoundingClientRect();
      if (rect.width > 0 && rect.height > 0) {
        setScale(Math.min(rect.width / STAGE_W, rect.height / STAGE_H));
      }
    };
    update();
    const ro = new ResizeObserver(update);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  return (
    <div ref={hostRef} className="lab-scaled-host">
      <div
        className="lab-scaled-stage"
        style={{
          width: `${STAGE_W}px`,
          height: `${STAGE_H}px`,
          transform: `translate(-50%, -50%) scale(${scale})`,
        }}
      >
        {children}
      </div>
    </div>
  );
}

interface ProjectedScreenProps {
  srcW: number;
  srcH: number;
  quad: Quad2D;
  hovered: boolean;
  blendMode?: "normal" | "multiply";
  label: string;
  onHoverChange: (active: boolean) => void;
  onActivate: () => void;
  children: ReactNode;
}

function ProjectedScreen({
  srcW,
  srcH,
  quad,
  hovered,
  blendMode = "normal",
  label,
  onHoverChange,
  onActivate,
  children,
}: ProjectedScreenProps) {
  const matrix = useMemo(() => quadToCssMatrix3d(srcW, srcH, quad), [srcW, srcH, quad]);

  return (
    <button
      type="button"
      aria-label={label}
      className={`lab-proj-screen ${hovered ? "is-hovered" : ""}`}
      style={{
        width: `${srcW}px`,
        height: `${srcH}px`,
        transform: matrix,
        mixBlendMode: blendMode,
      }}
      onMouseEnter={() => onHoverChange(true)}
      onMouseLeave={() => onHoverChange(false)}
      onFocus={() => onHoverChange(true)}
      onBlur={() => onHoverChange(false)}
      onClick={onActivate}
    >
      {children}
    </button>
  );
}

export function HybridOfficeScene({ club, time, weather, formation, onAction }: OfficeProps) {
  const uid = useId().replace(/:/g, "");
  const [hovered, setHovered] = useState<string | null>(null);
  const formSpec = getFormationSpec(formation);

  const emit = (hotspotId: string, title: string, destination: string, detail: string) =>
    onAction({ room: "office", approach: "hybrid", hotspotId, title, destination, detail });

  // Subtle ambient lighting grade for morning / golden afternoon / cool executive night
  const imgFilter =
    time === "morning"
      ? "brightness(1.04) contrast(1.02)"
      : time === "afternoon"
        ? "brightness(1.0) contrast(1.04) sepia(0.14) saturate(1.08)"
        : "brightness(0.84) contrast(1.08) saturate(0.92)";

  return (
    <ScaledStage>
      {/* 1. Clean blank-screen photorealistic office backdrop */}
      <img
        src={officeCleanImg}
        alt=""
        className="lab-stage-photo"
        style={{ filter: imgFilter }}
        draggable={false}
      />

      {/* 2. Projected SVG Screen: Left Blank Magnetic Glass Whiteboard (multiply ink blends into real glass shading!) */}
      <ProjectedScreen
        srcW={560}
        srcH={400}
        quad={OFFICE_QUADS.whiteboard}
        hovered={hovered === "whiteboard"}
        blendMode="multiply"
        label={`Tactics Whiteboard showing ${formation}`}
        onHoverChange={(a) => setHovered(a ? "whiteboard" : null)}
        onActivate={() =>
          emit("whiteboard", "Tactics Whiteboard", "Tactics & Formation", `Live ${formation} magnetic board for ${club.name}`)
        }
      >
        <svg viewBox="0 0 560 400" width="560" height="400" className="lab-screen-svg">
          {/* Header scribbled/printed along top of glass whiteboard */}
          <text x="26" y="34" fill="#1e293b" fontSize="16" fontWeight="800" letterSpacing="0.06em">
            {club.shortCode} · {formation} MATCH PLAN
          </text>
          <text x="534" y="34" textAnchor="end" fill="#475569" fontSize="13.5" fontWeight="700">
            VS {club.nextOpponent.toUpperCase()}
          </text>
          <line x1="26" y1="46" x2="534" y2="46" stroke="#64748b" strokeWidth="1.5" opacity="0.6" />

          {/* Clean dry-erase pitch diagram (left 2/3) */}
          <g stroke="#334155" strokeWidth="1.9" fill="none" opacity="0.72">
            <rect x="34" y="64" width="330" height="308" rx="3" />
            <line x1="34" y1="218" x2="364" y2="218" />
            <circle cx="199" cy="218" r="38" />
            <circle cx="199" cy="218" r="2.5" fill="#334155" />
            <rect x="116" y="64" width="166" height="48" />
            <rect x="154" y="64" width="90" height="18" />
            <rect x="116" y="324" width="166" height="48" />
            <rect x="154" y="354" width="90" height="18" />
          </g>

          {/* Animated passing lanes */}
          {formSpec.lanes.map(([a, b], idx) => {
            const p1 = formSpec.nodes[a];
            const p2 = formSpec.nodes[b];
            return (
              <line
                key={idx}
                x1={34 + (p1.x / 100) * 330}
                y1={64 + (p1.y / 100) * 308}
                x2={34 + (p2.x / 100) * 330}
                y2={64 + (p2.y / 100) * 308}
                stroke={club.primary}
                strokeWidth="2.8"
                strokeDasharray="8 6"
                className="svg-dash-flow"
                opacity="0.88"
              />
            );
          })}

          {/* Magnetic tactical tokens */}
          {formSpec.nodes.map((node, idx) => {
            const cx = 34 + (node.x / 100) * 330;
            const cy = 64 + (node.y / 100) * 308;
            const isGk = idx === 0;
            return (
              <g key={`${formation}-${idx}`}>
                <circle
                  cx={cx}
                  cy={cy}
                  r="12"
                  fill={isGk ? "#b45309" : club.primary}
                  stroke="#0f172a"
                  strokeWidth="1.5"
                />
                <text x={cx} y={cy + 4} textAnchor="middle" fill="#ffffff" fontSize="9" fontWeight="800">
                  {node.role}
                </text>
              </g>
            );
          })}

          {/* Right-column dry-erase tactical bullet notes */}
          <g fill="#1e293b">
            <text x="390" y="88" fontSize="13" fontWeight="800" letterSpacing="0.05em">
              KEY TRIGGERS
            </text>
            <line x1="390" y1="98" x2="532" y2="98" stroke="#64748b" strokeWidth="1.2" />
            <text x="390" y="126" fontSize="12.5" fontWeight="600">
              • High press on CB pass
            </text>
            <text x="390" y="154" fontSize="12.5" fontWeight="600">
              • Overload right half-space
            </text>
            <text x="390" y="182" fontSize="12.5" fontWeight="600">
              • Rest defence: 3 + 2 shape
            </text>
            <text x="390" y="232" fontSize="13" fontWeight="800" letterSpacing="0.05em">
              SET PIECES
            </text>
            <line x1="390" y1="242" x2="532" y2="242" stroke="#64748b" strokeWidth="1.2" />
            <text x="390" y="270" fontSize="12.5" fontWeight="600">
              • Near-post flick (Corners)
            </text>
            <text x="390" y="298" fontSize="12.5" fontWeight="600">
              • Zonal 6-yard screen
            </text>
            <rect x="390" y="330" width="142" height="36" rx="4" fill="none" stroke={club.primary} strokeWidth="2" />
            <text x="461" y="353" textAnchor="middle" fill={club.primary} fontSize="13" fontWeight="800">
              FITNESS {club.squadFitness}%
            </text>
          </g>
        </svg>
      </ProjectedScreen>

      {/* 3. Projected SVG Screen: Right Blank 4K OLED Wall TV */}
      <ProjectedScreen
        srcW={520}
        srcH={310}
        quad={OFFICE_QUADS.tv}
        hovered={hovered === "tv"}
        label={`4K Wall Analytics Monitor showing position #${club.leaguePos}`}
        onHoverChange={(a) => setHovered(a ? "tv" : null)}
        onActivate={() =>
          emit("tv", "4K Analytics Monitor", "Competitions & Boardroom", `League #${club.leaguePos} · Board trust ${club.trustPct}%`)
        }
      >
        <svg viewBox="0 0 520 310" width="520" height="310" className="lab-screen-svg">
          <defs>
            <linearGradient id={`tv-bg-${uid}`} x1="0" y1="0" x2="1" y2="1">
              <stop offset="0%" stopColor="#0b121c" />
              <stop offset="100%" stopColor="#070b12" />
            </linearGradient>
            <linearGradient id={`tv-sheen-${uid}`} x1="0" y1="0" x2="1" y2="1">
              <stop offset="0%" stopColor="#ffffff" stopOpacity="0.11" />
              <stop offset="35%" stopColor="#ffffff" stopOpacity="0.02" />
              <stop offset="100%" stopColor="#ffffff" stopOpacity="0.04" />
            </linearGradient>
          </defs>
          <rect width="520" height="310" fill={`url(#tv-bg-${uid})`} />
          <rect width="520" height="5" fill={club.primary} />

          {/* Header bar */}
          <text x="24" y="38" fill="#f8fafc" fontSize="17" fontWeight="800" letterSpacing="0.04em">
            {club.name.toUpperCase()} · SEASON TRACKER
          </text>
          <text x="496" y="38" textAnchor="end" fill="#2fd482" fontSize="16" fontWeight="800">
            POS #{club.leaguePos}
          </text>
          <line x1="24" y1="52" x2="496" y2="52" stroke="#1e293b" strokeWidth="1.5" />

          {/* Chart grid */}
          {[88, 128, 168, 208].map((gy) => (
            <line key={gy} x1="24" y1={gy} x2="340" y2={gy} stroke="#1e293b" strokeWidth="1" />
          ))}
          <polyline
            fill="none"
            stroke={club.accent}
            strokeWidth="4.2"
            strokeLinecap="round"
            strokeLinejoin="round"
            points={sparklinePoints(club.posTrend, 34, 78, 294, 122)}
          />

          {/* Right KPI stack: Board Trust */}
          <rect x="364" y="72" width="132" height="138" rx="6" fill="#111a27" stroke="#1e293b" strokeWidth="1.2" />
          <text x="430" y="96" textAnchor="middle" fill="#94a3b8" fontSize="11" fontWeight="700" letterSpacing="0.08em">
            BOARD TRUST
          </text>
          <text x="430" y="146" textAnchor="middle" fill="#2fd482" fontSize="38" fontWeight="800">
            {club.trustPct}%
          </text>
          <rect x="382" y="170" width="96" height="10" rx="5" fill="#1e293b" />
          <rect x="382" y="170" width={Math.round((club.trustPct / 100) * 96)} height="10" rx="5" fill="#2fd482" />
          <text x="430" y="198" textAnchor="middle" fill="#64748b" fontSize="10" fontWeight="600">
            CONFIDENCE STABLE
          </text>

          {/* Recent Form Strip */}
          <text x="24" y="246" fill="#94a3b8" fontSize="11.5" fontWeight="700" letterSpacing="0.08em">
            LAST 5 MATCHES
          </text>
          {club.form.map((res, idx) => {
            const col = res === "W" ? "#16a34a" : res === "D" ? "#d97706" : "#dc2626";
            return (
              <g key={idx} transform={`translate(${24 + idx * 44}, 256)`}>
                <rect width="34" height="30" rx="5" fill={col} fillOpacity="0.24" stroke={col} strokeWidth="1.6" />
                <text x="17" y="20" textAnchor="middle" fill="#f8fafc" fontSize="14" fontWeight="800">
                  {res}
                </text>
              </g>
            );
          })}

          <text x="496" y="276" textAnchor="end" fill="#cbd5e1" fontSize="13" fontWeight="700">
            NEXT: {club.nextOpponent}
          </text>

          {/* Subtle screen glass sheen */}
          <rect width="520" height="310" fill={`url(#tv-sheen-${uid})`} pointerEvents="none" />
        </svg>
      </ProjectedScreen>

      {/* 4. Projected SVG Screen: Real Open Aluminum Laptop Display (NO fake laptop body!) */}
      <ProjectedScreen
        srcW={320}
        srcH={200}
        quad={OFFICE_QUADS.laptop}
        hovered={hovered === "laptop"}
        label={`Manager Laptop Inbox with ${club.unreadInbox} unread messages`}
        onHoverChange={(a) => setHovered(a ? "laptop" : null)}
        onActivate={() =>
          emit("laptop", "Manager Laptop", "Inbox & Media", `${club.unreadInbox} unread briefings inside your real desk laptop`)
        }
      >
        <svg viewBox="0 0 320 200" width="320" height="200" className="lab-screen-svg">
          <rect width="320" height="200" fill="#0b1320" />
          <rect width="320" height="32" fill={club.primary} />
          <text x="14" y="21" fill={club.secondary} fontSize="13" fontWeight="800" letterSpacing="0.06em">
            INBOX · {club.shortCode}
          </text>
          <rect x="234" y="7" width="74" height="18" rx="9" fill="#16a34a" />
          <text x="271" y="19.5" textAnchor="middle" fill="#ffffff" fontSize="11" fontWeight="800">
            {club.unreadInbox} NEW
          </text>

          {/* Realistic dark email list */}
          {[
            { sender: "Chief Scout", subj: `Report: ${club.nextOpponent}`, unread: true },
            { sender: "Head Physio", subj: `Squad ${club.squadFitness}% fit (${club.knocks} knocks)`, unread: true },
            { sender: "Board Chair", subj: "Monthly financial review", unread: false },
            { sender: "Media Officer", subj: "Pre-match press briefing", unread: false },
          ].map((m, idx) => (
            <g key={idx} transform={`translate(12, ${44 + idx * 36})`}>
              <rect
                width="296"
                height="30"
                rx="4"
                fill={m.unread ? "#132035" : "#0e1726"}
                stroke={m.unread ? "#233959" : "#162133"}
                strokeWidth="1"
              />
              {m.unread && <circle cx="12" cy="15" r="3.5" fill={club.accent} />}
              <text x="24" y="13" fill="#f1f5f9" fontSize="10.5" fontWeight="700">
                {m.sender}
              </text>
              <text x="24" y="24" fill="#94a3b8" fontSize="9.5">
                {m.subj}
              </text>
            </g>
          ))}
        </svg>
      </ProjectedScreen>

      {/* 5. Projected SVG Screen: Real Flat Smartphone Glass on Desk (NO fake phone body!) */}
      <ProjectedScreen
        srcW={140}
        srcH={220}
        quad={OFFICE_QUADS.phone}
        hovered={hovered === "phone"}
        label={`Smartphone with ${club.kickfeedBuzz} Kickfeed alerts`}
        onHoverChange={(a) => setHovered(a ? "phone" : null)}
        onActivate={() =>
          emit("phone", "Club Smartphone", "Kickfeed & Direct Messages", `${club.kickfeedBuzz} live social & agent notifications`)
        }
      >
        <svg viewBox="0 0 140 220" width="140" height="220" className="lab-screen-svg">
          <rect width="140" height="220" fill="#091322" />
          <rect x="0" y="0" width="140" height="44" fill={club.primary} />
          <text x="70" y="29" textAnchor="middle" fill={club.secondary} fontSize="18" fontWeight="800">
            KICKFEED
          </text>
          <circle cx="70" cy="108" r="36" fill={club.accent} fillOpacity="0.18" stroke={club.accent} strokeWidth="3" />
          <text x="70" y="118" textAnchor="middle" fill="#ffffff" fontSize="28" fontWeight="800">
            +{club.kickfeedBuzz}
          </text>
          <text x="70" y="176" textAnchor="middle" fill="#cbd5e1" fontSize="14" fontWeight="700">
            NEW BUZZ
          </text>
        </svg>
      </ProjectedScreen>

      {/* 6. Precision Architectural SVG Overlay: Subtle hover bezel accents + non-screen physical props (Leather Folder & Door) + Glass Rain */}
      <svg viewBox={`0 0 ${STAGE_W} ${STAGE_H}`} className="lab-stage-svg-overlay" aria-hidden="true">
        {/* Crisp hover bezel outlines on the 4 screens */}
        {hovered === "whiteboard" && (
          <polygon points={quadToSvgPoints(OFFICE_QUADS.whiteboard)} fill="none" stroke={club.accent} strokeWidth="2.5" opacity="0.9" />
        )}
        {hovered === "tv" && (
          <polygon points={quadToSvgPoints(OFFICE_QUADS.tv)} fill="none" stroke={club.accent} strokeWidth="2.5" opacity="0.9" />
        )}
        {hovered === "laptop" && (
          <polygon points={quadToSvgPoints(OFFICE_QUADS.laptop)} fill="none" stroke={club.accent} strokeWidth="2.2" opacity="0.9" />
        )}
        {hovered === "phone" && (
          <polygon points={quadToSvgPoints(OFFICE_QUADS.phone)} fill="none" stroke={club.accent} strokeWidth="2.2" opacity="0.9" />
        )}

        {/* Real Physical Leather Folder on Left Desk (hover rim glow only — NO cartoon pasted card!) */}
        <g
          className="lab-svg-hit"
          onMouseEnter={() => setHovered("dossier")}
          onMouseLeave={() => setHovered(null)}
          onClick={() =>
            emit("dossier", "Matchday Leather Folder", "Next Match Preparation", `${club.nextOpponent} · ${club.nextKickoff} tactical dossier`)
          }
        >
          <polygon
            points="418,614 522,614 474,705 344,705"
            fill={hovered === "dossier" ? club.accent : "transparent"}
            fillOpacity={hovered === "dossier" ? "0.14" : "0"}
            stroke={hovered === "dossier" ? club.accent : "transparent"}
            strokeWidth="2.2"
          />
          {hovered === "dossier" && (
            <g transform="translate(346, 578)">
              <rect width="176" height="28" rx="5" fill="#090e14" fillOpacity="0.92" stroke={club.accent} strokeWidth="1" />
              <text x="88" y="18" textAnchor="middle" fill="#f8fafc" fontSize="11.5" fontWeight="700">
                Match Brief · {club.nextOpponent}
              </text>
            </g>
          )}
        </g>

        {/* Real Smoked-Oak Office Door (hover highlight only) */}
        <g
          className="lab-svg-hit"
          onMouseEnter={() => setHovered("door")}
          onMouseLeave={() => setHovered(null)}
          onClick={() =>
            emit("door", "Office Door", "Club Corridor / Locations", "Walk to Training Ground, Boardroom, or Stadium")
          }
        >
          <rect
            x="534"
            y="174"
            width="146"
            height="358"
            fill={hovered === "door" ? club.accent : "transparent"}
            fillOpacity={hovered === "door" ? "0.08" : "0"}
            stroke={hovered === "door" ? club.accent : "transparent"}
            strokeWidth="2"
          />
          {hovered === "door" && (
            <g transform="translate(544, 146)">
              <rect width="126" height="24" rx="4" fill="#090e14" fillOpacity="0.92" stroke={club.accent} strokeWidth="1" />
              <text x="63" y="16" textAnchor="middle" fill="#f8fafc" fontSize="11" fontWeight="700">
                Club Corridor →
              </text>
            </g>
          )}
        </g>

        {/* Subtle rain condensation streaks across corridor glass partition when Rain is active */}
        {weather === "rain" && (
          <g opacity="0.28" pointerEvents="none">
            {RAIN_DROPS.slice(0, 14).map((r, i) => (
              <line
                key={i}
                x1={724 + (r.x % 174)}
                y1={182 + (r.y % 320)}
                x2={724 + (r.x % 174) - 4}
                y2={182 + (r.y % 320) + 18}
                stroke="#dbeafe"
                strokeWidth="1.2"
                className="svg-rain-drop"
                style={{ animationDelay: `${r.delay}s` }}
              />
            ))}
          </g>
        )}
      </svg>
    </ScaledStage>
  );
}

export function HybridTrainingScene({ club, time, weather, onAction }: TrainingProps) {
  const uid = useId().replace(/:/g, "");
  const [hovered, setHovered] = useState<string | null>(null);
  const pal = getTimePalette(time);

  const emit = (hotspotId: string, title: string, destination: string, detail: string) =>
    onAction({ room: "training_ground", approach: "hybrid", hotspotId, title, destination, detail });

  // True daylight base photo grades naturally into Morning, Golden Afternoon, or Floodlit Night!
  const photoFilter =
    time === "morning"
      ? weather === "rain"
        ? "brightness(0.88) contrast(1.06) saturate(0.88)"
        : "brightness(1.0) contrast(1.02)"
      : time === "afternoon"
        ? "brightness(0.94) contrast(1.06) sepia(0.22) saturate(1.16)"
        : "brightness(0.36) contrast(1.22) saturate(0.82) hue-rotate(-14deg)";

  return (
    <ScaledStage>
      {/* 1. Clean natural daylight training ground photo */}
      <img
        src={trainingDayImg}
        alt=""
        className="lab-stage-photo"
        style={{ filter: photoFilter }}
        draggable={false}
      />

      {/* 2. Projected SVG Screen: Real Built-in Blank Black Monitor Inside the Dugout Shelter! */}
      <ProjectedScreen
        srcW={250}
        srcH={176}
        quad={TRAINING_QUADS.shelterMonitor}
        hovered={hovered === "shelter"}
        label={`Built-in Shelter Physio Telemetry showing ${club.squadFitness}% fitness`}
        onHoverChange={(a) => setHovered(a ? "shelter" : null)}
        onActivate={() =>
          emit(
            "shelter",
            "Built-in Dugout Telemetry",
            "Medical & Recovery",
            `${club.squadFitness}% match-fit · ${club.knocks} knocks tracked live`,
          )
        }
      >
        <svg viewBox="0 0 250 176" width="250" height="176" className="lab-screen-svg">
          <rect width="250" height="176" fill="#08101a" />
          <rect width="250" height="4" fill={club.primary} />
          <text x="14" y="26" fill="#94a3b8" fontSize="12" fontWeight="700" letterSpacing="0.06em">
            PHYSIO · {club.squadFitness}% FIT
          </text>
          <text x="236" y="26" textAnchor="end" fill="#f59e0b" fontSize="11.5" fontWeight="800">
            {club.knocks} KNOCKS
          </text>
          <line x1="14" y1="36" x2="236" y2="36" stroke="#1e293b" strokeWidth="1.2" />
          <g stroke="#132234" strokeWidth="1">
            <line x1="14" y1="72" x2="236" y2="72" />
            <line x1="14" y1="102" x2="236" y2="102" />
            <line x1="14" y1="132" x2="236" y2="132" />
          </g>

          {/* Persistent dim ECG baseline + glowing animated sweep */}
          <path
            d="M14 102 L58 102 L72 64 L88 134 L106 76 L124 102 L166 102 L180 70 L196 126 L212 102 L236 102"
            fill="none"
            stroke="#2fd482"
            strokeWidth="2.2"
            strokeOpacity="0.3"
          />
          <path
            d="M14 102 L58 102 L72 64 L88 134 L106 76 L124 102 L166 102 L180 70 L196 126 L212 102 L236 102"
            fill="none"
            stroke="#2fd482"
            strokeWidth="3.2"
            strokeLinecap="round"
            strokeLinejoin="round"
            className="svg-ecg-pulse"
          />

          <text x="14" y="158" fill="#64748b" fontSize="10.5" fontWeight="700">
            LOAD OPTIMAL · {club.shortCode} SQUAD
          </text>
          <circle cx="228" cy="154" r="4.5" fill="#2fd482" />
        </svg>
      </ProjectedScreen>

      {/* 3. Projected SVG Overlay: Opta / Broadcast Ground Tactical Radar Lying Flat on the Real Pitch! */}
      <ProjectedScreen
        srcW={420}
        srcH={240}
        quad={TRAINING_QUADS.pitchRadar}
        hovered={hovered === "drill"}
        label={`Live pitch tactical drill for ${club.name}`}
        onHoverChange={(a) => setHovered(a ? "drill" : null)}
        onActivate={() =>
          emit("drill", "Tactical Pitch Drill", "Weekly Training Schedule", `${club.shortCode} pressing & possession telemetry`)
        }
      >
        <svg viewBox="0 0 420 240" width="420" height="240" className="lab-screen-svg">
          {/* Translucent turf-projected pressing rings */}
          <ellipse
            cx="210"
            cy="122"
            rx="168"
            ry="94"
            fill={club.primary}
            fillOpacity={hovered === "drill" ? "0.22" : "0.12"}
            stroke="#ffffff"
            strokeOpacity="0.72"
            strokeWidth="2.5"
            strokeDasharray="10 7"
          />
          <ellipse
            cx="210"
            cy="122"
            rx="82"
            ry="46"
            fill="none"
            stroke={club.accent}
            strokeOpacity="0.82"
            strokeWidth="2"
          />
          {/* Animated passing lane diamond */}
          <polygon
            points="92,122 210,56 328,122 210,188"
            fill="none"
            stroke={club.accent}
            strokeWidth="3"
            strokeDasharray="8 6"
            className="svg-dash-flow"
          />
          {/* Ground tactical beacons */}
          {[
            { x: 92, y: 122, num: "6" },
            { x: 210, y: 56, num: "8" },
            { x: 328, y: 122, num: "10" },
            { x: 210, y: 188, num: "9" },
            { x: 210, y: 122, num: "4", press: true },
          ].map((n) => (
            <g key={n.num}>
              <circle
                cx={n.x}
                cy={n.y}
                r="16"
                fill={n.press ? "#d97706" : club.primary}
                fillOpacity="0.92"
                stroke="#ffffff"
                strokeWidth="2.5"
              />
              <text x={n.x} y={n.y + 5.5} textAnchor="middle" fill="#ffffff" fontSize="14" fontWeight="800">
                {n.num}
              </text>
            </g>
          ))}
        </svg>
      </ProjectedScreen>

      {/* 4. Atmospheric & Interactive SVG Layer: Night Floodlights from Real Towers, Masked Outdoor Rain, Agility Weave */}
      <svg viewBox={`0 0 ${STAGE_W} ${STAGE_H}`} className="lab-stage-svg-overlay" aria-hidden="true">
        <defs>
          <linearGradient id={`ht-night-sky-${uid}`} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor="#040a18" stopOpacity="0.82" />
            <stop offset="52%" stopColor="#0a162c" stopOpacity="0.45" />
            <stop offset="100%" stopColor="#081224" stopOpacity="0.18" />
          </linearGradient>

          <linearGradient id={`ht-beam-${uid}`} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor="#e0f2fe" stopOpacity="0.65" />
            <stop offset="48%" stopColor="#bae6fd" stopOpacity="0.2" />
            <stop offset="100%" stopColor="#bae6fd" stopOpacity="0" />
          </linearGradient>

          <radialGradient id={`ht-bloom-${uid}`} cx="50%" cy="50%" r="50%">
            <stop offset="0%" stopColor="#ffffff" stopOpacity="1" />
            <stop offset="30%" stopColor="#dbeafe" stopOpacity="0.68" />
            <stop offset="100%" stopColor="#38bdf8" stopOpacity="0" />
          </radialGradient>

          {/* Shelter rain exclusion mask matching the exact real curved dugout silhouette */}
          <mask id={`ht-rain-mask-${uid}`}>
            <rect width={STAGE_W} height={STAGE_H} fill="#ffffff" />
            <path d="M124 636 L124 374 Q124 256 244 254 L368 252 L534 326 L534 514 L368 636 Z" fill="#000000" />
          </mask>
        </defs>

        {/* Night deep twilight sky tint */}
        {time === "night" && <rect width={STAGE_W} height={STAGE_H} fill={`url(#ht-night-sky-${uid})`} pointerEvents="none" />}

        {/* Volumetric floodlights emanating dead-center from the 2 REAL steel floodlight heads! */}
        {pal.floodlightsOn && (
          <g className="svg-floodlight-sway" pointerEvents="none">
            {/* Tower 1 (tall foreground head at 634, 62) */}
            <polygon points="634,62 420,768 1020,768" fill={`url(#ht-beam-${uid})`} />
            <circle cx="634" cy="62" r="76" fill={`url(#ht-bloom-${uid})`} />
            <circle cx="634" cy="62" r="11" fill="#ffffff" />

            {/* Tower 2 (mid-distance head at 664, 220) */}
            <polygon points="664,220 530,768 900,768" fill={`url(#ht-beam-${uid})`} opacity="0.72" />
            <circle cx="664" cy="220" r="40" fill={`url(#ht-bloom-${uid})`} />
            <circle cx="664" cy="220" r="6" fill="#ffffff" />
          </g>
        )}

        {/* Interactive Agility Slalom Poles & Speed Ladder Trace (aligned to the real orange poles & ladder!) */}
        <g
          className="lab-svg-hit"
          onMouseEnter={() => setHovered("agility")}
          onMouseLeave={() => setHovered(null)}
          onClick={() =>
            emit("agility", "Agility Poles & Speed Ladder", "Training Intensity & Conditioning", "Sprint weave & sharpness session")
          }
        >
          <rect x="614" y="372" width="142" height="236" fill="transparent" />
          <path
            d="M618 492 Q646 462 674 490 T728 486 T756 476"
            fill="none"
            stroke={hovered === "agility" ? "#fde047" : "#fb923c"}
            strokeWidth={hovered === "agility" ? "3.2" : "2.2"}
            strokeDasharray="7 5"
            className="svg-dash-flow"
          />
          {hovered === "agility" && (
            <g transform="translate(612, 344)">
              <rect width="146" height="24" rx="4" fill="#090e14" fillOpacity="0.92" stroke="#fb923c" strokeWidth="1" />
              <text x="73" y="16" textAnchor="middle" fill="#f8fafc" fontSize="11" fontWeight="700">
                Agility &amp; Conditioning →
              </text>
            </g>
          )}
        </g>

        {/* Crisp hover bezel highlights */}
        {hovered === "shelter" && (
          <polygon
            points={quadToSvgPoints(TRAINING_QUADS.shelterMonitor)}
            fill="none"
            stroke="#2fd482"
            strokeWidth="2.4"
            pointerEvents="none"
          />
        )}

        {/* Outdoor rain masked strictly outside the real dugout shelter */}
        {weather === "rain" && (
          <g mask={`url(#ht-rain-mask-${uid})`} pointerEvents="none">
            {RAIN_DROPS.map((r, i) => (
              <line
                key={i}
                x1={r.x}
                y1={r.y}
                x2={r.x - 11}
                y2={r.y + r.len}
                stroke="#e0f2fe"
                strokeWidth="1.35"
                strokeOpacity="0.52"
                className="svg-rain-drop"
                style={{ animationDelay: `${r.delay}s` }}
              />
            ))}
          </g>
        )}
      </svg>
    </ScaledStage>
  );
}
