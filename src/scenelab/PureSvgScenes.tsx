import { useId, useState } from "react";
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

const RAIN_STREAKS = Array.from({ length: 44 }, (_, i) => ({
  x: ((i * 89) % 1340) + 18,
  y: ((i * 53) % 620) + 20,
  len: 20 + (i % 3) * 9,
  delay: ((i * 0.085) % 0.85).toFixed(2),
}));

const DRILL_NODES = [
  { id: "n1", x: 1005, y: 558, num: "6", role: "DM", isKeeper: false },
  { id: "n2", x: 1124, y: 526, num: "8", role: "CM", isKeeper: false },
  { id: "n3", x: 1218, y: 572, num: "10", role: "AM", isKeeper: false },
  { id: "n4", x: 1102, y: 618, num: "9", role: "ST", isKeeper: false },
  { id: "n5", x: 1112, y: 569, num: "4", role: "CB", isKeeper: true },
];

export function PureOfficeSvg({ club, time, weather, formation, onAction }: OfficeProps) {
  const uid = useId().replace(/:/g, "");
  const [hovered, setHovered] = useState<string | null>(null);
  const pal = getTimePalette(time);
  const formSpec = getFormationSpec(formation);

  // Subtle architectural dusk/morning window palette (no cartoon bright cyan)
  const winSky =
    time === "morning"
      ? ["#293e58", "#506e8c", "#95adc2"]
      : time === "afternoon"
        ? ["#242f49", "#6e514b", "#c9956b"]
        : ["#050912", "#0b1426", "#162540"];

  const emit = (hotspotId: string, title: string, destination: string, detail: string) =>
    onAction({ room: "office", approach: "pure", hotspotId, title, destination, detail });

  return (
    <svg
      viewBox="0 0 1376 768"
      className="lab-svg-canvas"
      role="img"
      aria-label={`Pure architectural vector Manager's Office for ${club.name}`}
    >
      <defs>
        {/* Soft architectural ambient shadow */}
        <filter id={`ao-${uid}`} x="-12%" y="-12%" width="124%" height="124%">
          <feDropShadow dx="0" dy="10" stdDeviation="12" floodColor="#000000" floodOpacity="0.62" />
        </filter>

        {/* Warm recessed ceiling cove glow */}
        <linearGradient id={`cove-${uid}`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor="#fde6bc" stopOpacity={time === "night" ? "0.26" : "0.18"} />
          <stop offset="35%" stopColor="#d4a36a" stopOpacity="0.06" />
          <stop offset="100%" stopColor="#0e1319" stopOpacity="0" />
        </linearGradient>

        {/* Matte charcoal architectural walls */}
        <linearGradient id={`wall-back-${uid}`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor="#21262c" />
          <stop offset="45%" stopColor="#161b21" />
          <stop offset="100%" stopColor="#0d1116" />
        </linearGradient>
        <linearGradient id={`wall-left-${uid}`} x1="0" y1="0" x2="1" y2="0">
          <stop offset="0%" stopColor="#23282f" />
          <stop offset="65%" stopColor="#191e24" />
          <stop offset="100%" stopColor="#11151b" />
        </linearGradient>
        <linearGradient id={`wall-right-${uid}`} x1="1" y1="0" x2="0" y2="0">
          <stop offset="0%" stopColor="#23282f" />
          <stop offset="65%" stopColor="#191e24" />
          <stop offset="100%" stopColor="#11151b" />
        </linearGradient>
        <linearGradient id={`ceil-${uid}`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor="#1c1612" />
          <stop offset="100%" stopColor="#2a211b" />
        </linearGradient>

        {/* Smoked walnut executive desk */}
        <linearGradient id={`desk-top-${uid}`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor="#463123" />
          <stop offset="48%" stopColor="#5c402c" />
          <stop offset="90%" stopColor="#3c291c" />
          <stop offset="100%" stopColor="#281a11" />
        </linearGradient>
        <linearGradient id={`desk-pad-${uid}`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor="#1e2228" />
          <stop offset="100%" stopColor="#121519" />
        </linearGradient>

        {/* Exterior stadium curtain-wall sky */}
        <linearGradient id={`sky-${uid}`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor={winSky[0]} />
          <stop offset="56%" stopColor={winSky[1]} />
          <stop offset="100%" stopColor={winSky[2]} />
        </linearGradient>

        {/* Glass whiteboard ceramic surface */}
        <linearGradient id={`wb-surface-${uid}`} x1="0" y1="0" x2="1" y2="1">
          <stop offset="0%" stopColor="#eef2f6" />
          <stop offset="42%" stopColor="#dde4ec" />
          <stop offset="100%" stopColor="#c9d3de" />
        </linearGradient>

        {/* Subtle angled glass glare */}
        <linearGradient id={`glass-sheen-${uid}`} x1="0" y1="0" x2="1" y2="1">
          <stop offset="0%" stopColor="#ffffff" stopOpacity="0.16" />
          <stop offset="32%" stopColor="#ffffff" stopOpacity="0.03" />
          <stop offset="60%" stopColor="#ffffff" stopOpacity="0" />
          <stop offset="100%" stopColor="#ffffff" stopOpacity="0.06" />
        </linearGradient>

        {/* Gallery lamp spotlight over whiteboard */}
        <radialGradient id={`wb-lamp-${uid}`} cx="50%" cy="0%" r="72%">
          <stop offset="0%" stopColor="#fff3d6" stopOpacity="0.34" />
          <stop offset="55%" stopColor="#fde6bc" stopOpacity="0.08" />
          <stop offset="100%" stopColor="#ffffff" stopOpacity="0" />
        </radialGradient>

        {/* Night floodlight haze outside window */}
        <radialGradient id={`win-glow-${uid}`} cx="50%" cy="62%" r="55%">
          <stop offset="0%" stopColor="#cfe8ff" stopOpacity={pal.floodlightsOn ? "0.34" : "0.08"} />
          <stop offset="100%" stopColor="#1e3a5f" stopOpacity="0" />
        </radialGradient>

        <clipPath id={`win-clip-${uid}`}>
          <rect x="692" y="168" width="214" height="364" />
        </clipPath>
      </defs>

      {/* ── Architectural 1-Point Perspective Room Shell ── */}
      {/* Back wall */}
      <rect x="440" y="120" width="496" height="428" fill={`url(#wall-back-${uid})`} />
      {/* Left angled wall */}
      <polygon points="0,0 440,120 440,548 0,768" fill={`url(#wall-left-${uid})`} />
      {/* Right angled wall */}
      <polygon points="1376,0 936,120 936,548 1376,768" fill={`url(#wall-right-${uid})`} />
      {/* Dark oak coffered ceiling */}
      <polygon points="0,0 1376,0 936,120 440,120" fill={`url(#ceil-${uid})`} />
      {/* Smoked oak flooring */}
      <polygon points="0,768 440,548 936,548 1376,768" fill="#171412" />

      {/* Architectural slate panel seams */}
      <g stroke="#ffffff" strokeOpacity="0.045" strokeWidth="1">
        <line x1="210" y1="57" x2="210" y2="663" />
        <line x1="340" y1="93" x2="340" y2="598" />
        <line x1="1036" y1="93" x2="1036" y2="598" />
        <line x1="1166" y1="57" x2="1166" y2="663" />
        <line x1="440" y1="120" x2="440" y2="548" />
        <line x1="936" y1="120" x2="936" y2="548" />
      </g>

      {/* Recessed linear LED ceiling cove lighting */}
      <polygon points="0,0 440,120 440,210 0,130" fill={`url(#cove-${uid})`} />
      <polygon points="1376,0 936,120 936,210 1376,130" fill={`url(#cove-${uid})`} />
      <rect x="440" y="120" width="496" height="90" fill={`url(#cove-${uid})`} />
      <line x1="518" y1="92" x2="858" y2="92" stroke="#fff4d8" strokeWidth="4" strokeLinecap="round" opacity="0.92" />
      <line x1="452" y1="120" x2="924" y2="120" stroke="#fde2b0" strokeWidth="1.5" opacity="0.55" />
      <line x1="395" y1="0" x2="462" y2="114" stroke="#ffefc9" strokeWidth="3.5" opacity="0.72" />
      <line x1="981" y1="0" x2="914" y2="114" stroke="#ffefc9" strokeWidth="3.5" opacity="0.72" />

      {/* Subtle club-identity brass/enamel architectural strip along the wall dado */}
      <line x1="442" y1="538" x2="934" y2="538" stroke={club.primary} strokeWidth="2.5" opacity="0.6" />

      {/* ── Architectural Smoked-Oak Office Door (back-left) ── */}
      <g
        className={`svg-interactive ${hovered === "door" ? "is-hovered" : ""}`}
        tabIndex={0}
        role="button"
        aria-label="Step out to Club Corridor"
        onMouseEnter={() => setHovered("door")}
        onMouseLeave={() => setHovered(null)}
        onClick={() =>
          emit("door", "Executive Office Door", "Club Corridor / Locations", "Walk to Training Ground, Boardroom, or Stadium")
        }
      >
        <rect x="488" y="164" width="166" height="376" fill="#0d0f12" />
        <rect x="495" y="171" width="152" height="369" fill="#231c18" stroke="#362c25" strokeWidth="1" />
        {/* Wood grain vertical veneers */}
        <line x1="530" y1="171" x2="530" y2="540" stroke="#18120f" strokeWidth="1" opacity="0.6" />
        <line x1="572" y1="171" x2="572" y2="540" stroke="#2d241e" strokeWidth="1" opacity="0.5" />
        {/* Frosted glass vertical vision strip */}
        <rect x="598" y="206" width="26" height="296" fill="#9fb0c2" fillOpacity="0.24" stroke="#121519" strokeWidth="2" />
        <rect x="598" y="206" width="26" height="296" fill={`url(#glass-sheen-${uid})`} />
        {/* Brushed stainless door handle */}
        <rect x="626" y="388" width="16" height="4" rx="2" fill="#cbd5e1" />
        <circle cx="639" cy="390" r="2.5" fill="#94a3b8" />
        {/* Subtle club crest plaque beside door */}
        <g transform="translate(662, 232)">
          <path d="M0 0 H20 V15 C20 22 10 27 10 27 C10 27 0 22 0 15 Z" fill={club.primary} stroke="#cbd5e1" strokeWidth="1" />
          <text x="10" y="16" textAnchor="middle" fill={club.secondary} fontSize="6.5" fontWeight="800">
            {club.shortCode}
          </text>
        </g>
        {hovered === "door" && (
          <g>
            <rect x="495" y="171" width="152" height="369" fill="none" stroke={club.accent} strokeWidth="2" opacity="0.85" />
            <rect x="506" y="142" width="130" height="20" rx="4" fill="#090e14" fillOpacity="0.92" stroke={club.accent} strokeWidth="1" />
            <text x="571" y="155" textAnchor="middle" fill="#f1f5f9" fontSize="10" fontWeight="600">
              Club Corridor →
            </text>
          </g>
        )}
      </g>

      {/* ── Architectural Stadium-View Glass Curtain Wall (back-right) ── */}
      <g>
        <rect x="688" y="164" width="222" height="376" fill="#0a0e14" stroke="#29313a" strokeWidth="2" />
        <g clipPath={`url(#win-clip-${uid})`}>
          <rect x="692" y="168" width="214" height="364" fill={`url(#sky-${uid})`} />
          <rect x="692" y="168" width="214" height="364" fill={`url(#win-glow-${uid})`} />
          {/* Atmospheric horizontal haze bands (zero cartoon clouds!) */}
          <rect x="692" y="310" width="214" height="58" fill={winSky[2]} opacity="0.22" />
          <rect x="692" y="346" width="214" height="36" fill="#ffffff" opacity={time === "night" ? "0.04" : "0.1"} />

          {/* Architectural stadium roof cantilever & distant floodlight masts */}
          <path d="M692 384 L742 356 L870 356 L906 378 L906 532 L692 532 Z" fill="#101824" />
          <path d="M742 356 L870 356 L878 366 L734 366 Z" fill="#1e293b" />
          {/* Club fascia LED band across distant stadium bowl */}
          <line x1="736" y1="398" x2="876" y2="398" stroke={club.primary} strokeWidth="3" opacity="0.9" />
          <line x1="736" y1="402" x2="876" y2="402" stroke={club.accent} strokeWidth="1" opacity="0.6" />
          {/* Stadium floodlight masts visible through window */}
          <line x1="726" y1="296" x2="726" y2="365" stroke="#334155" strokeWidth="2" />
          <line x1="882" y1="298" x2="882" y2="368" stroke="#334155" strokeWidth="2" />
          {pal.floodlightsOn && (
            <>
              <circle cx="726" cy="296" r="14" fill="#e0f2fe" opacity="0.32" />
              <circle cx="726" cy="296" r="4" fill="#ffffff" opacity="0.95" />
              <circle cx="882" cy="298" r="14" fill="#e0f2fe" opacity="0.32" />
              <circle cx="882" cy="298" r="4" fill="#ffffff" opacity="0.95" />
              <polygon points="726,296 778,440 698,440" fill="#bae6fd" opacity="0.09" />
              <polygon points="882,298 906,440 830,440" fill="#bae6fd" opacity="0.09" />
            </>
          )}

          {/* Rain streaks strictly clipped behind window glass */}
          {weather === "rain" && (
            <g stroke="#cbd5e1" strokeWidth="1.2" opacity="0.52">
              {RAIN_STREAKS.slice(0, 18).map((r, i) => (
                <line
                  key={i}
                  x1={692 + (r.x % 210)}
                  y1={170 + (r.y % 320)}
                  x2={692 + (r.x % 210) - 6}
                  y2={170 + (r.y % 320) + 22}
                  className="svg-rain-drop"
                  style={{ animationDelay: `${r.delay}s` }}
                />
              ))}
            </g>
          )}
          {/* Subtle glass mullion & glare */}
          <rect x="692" y="168" width="214" height="364" fill={`url(#glass-sheen-${uid})`} />
          <line x1="799" y1="168" x2="799" y2="532" stroke="#1e2630" strokeWidth="3" />
        </g>
      </g>

      {/* ── Left Wall: Angled Architectural Glass Tactical Whiteboard ── */}
      <g
        className={`svg-interactive ${hovered === "whiteboard" ? "is-hovered" : ""}`}
        tabIndex={0}
        role="button"
        aria-label={`Tactics Whiteboard showing ${formation}`}
        onMouseEnter={() => setHovered("whiteboard")}
        onMouseLeave={() => setHovered(null)}
        onClick={() =>
          emit("whiteboard", "Tactics Whiteboard", "Tactics & Formation", `Active shape: ${formation} (${club.name})`)
        }
      >
        {/* Brushed aluminum gallery lamp above whiteboard */}
        <line x1="184" y1="86" x2="344" y2="162" stroke="#cbd5e1" strokeWidth="5" strokeLinecap="round" />
        <line x1="186" y1="87" x2="342" y2="161" stroke="#fff7df" strokeWidth="2.5" strokeLinecap="round" />

        {/* Architectural perspective frame */}
        <g filter={`url(#ao-${uid})`}>
          <polygon
            points="66,70 402,216 402,444 66,518"
            fill={`url(#wb-surface-${uid})`}
            stroke={hovered === "whiteboard" ? club.accent : "#9aa5b4"}
            strokeWidth={hovered === "whiteboard" ? "3" : "4"}
            strokeLinejoin="round"
          />
          <polygon points="66,70 402,216 402,444 66,518" fill={`url(#wb-lamp-${uid})`} />
        </g>

        {/* Perspective-skewed tactical pitch & live formation */}
        <g transform="translate(86, 108) matrix(0.95, 0.25, 0, 0.84, 0, 0)">
          <text x="6" y="14" fill="#1e293b" fontSize="11" fontWeight="800" letterSpacing="0.06em">
            {club.shortCode} · {formation}
          </text>
          <text x="298" y="14" textAnchor="end" fill="#475569" fontSize="9.5" fontWeight="700">
            VS {club.nextOpponent.toUpperCase()}
          </text>
          <line x1="4" y1="22" x2="302" y2="22" stroke="#94a3b8" strokeWidth="1" />

          {/* Precision dry-erase pitch diagram */}
          <g stroke="#64748b" strokeWidth="1.2" fill="none" opacity="0.72">
            <rect x="18" y="34" width="270" height="304" rx="2" />
            <line x1="18" y1="186" x2="288" y2="186" />
            <circle cx="153" cy="186" r="32" />
            <rect x="86" y="34" width="134" height="44" />
            <rect x="86" y="294" width="134" height="44" />
          </g>

          {/* Animated passing lanes */}
          {formSpec.lanes.map(([a, b], idx) => {
            const p1 = formSpec.nodes[a];
            const p2 = formSpec.nodes[b];
            return (
              <line
                key={idx}
                x1={18 + (p1.x / 100) * 270}
                y1={34 + (p1.y / 100) * 304}
                x2={18 + (p2.x / 100) * 270}
                y2={34 + (p2.y / 100) * 304}
                stroke={club.primary}
                strokeWidth={hovered === "whiteboard" ? "2.4" : "1.8"}
                strokeDasharray="6 5"
                className="svg-dash-flow"
                opacity="0.88"
              />
            );
          })}

          {/* Enamel tactical magnets */}
          {formSpec.nodes.map((node, idx) => {
            const cx = 18 + (node.x / 100) * 270;
            const cy = 34 + (node.y / 100) * 304;
            const isGk = idx === 0;
            return (
              <g key={`${formation}-${idx}`}>
                <circle cx={cx + 1.5} cy={cy + 2} r="9" fill="#0f172a" opacity="0.22" />
                <circle
                  cx={cx}
                  cy={cy}
                  r="8.5"
                  fill={isGk ? "#d97706" : club.primary}
                  stroke="#ffffff"
                  strokeWidth="1.6"
                />
                <text x={cx} y={cy + 2.8} textAnchor="middle" fill={isGk ? "#ffffff" : club.secondary} fontSize="6.5" fontWeight="800">
                  {node.role}
                </text>
              </g>
            );
          })}
        </g>

        {/* Glass sheen across whiteboard */}
        <polygon points="66,70 402,216 402,444 66,518" fill={`url(#glass-sheen-${uid})`} pointerEvents="none" />
      </g>

      {/* ── Right Wall: Angled Matte-OLED 4K Analytics Display ── */}
      <g
        className={`svg-interactive ${hovered === "tv" ? "is-hovered" : ""}`}
        tabIndex={0}
        role="button"
        aria-label="League Standings and Board Trust display"
        onMouseEnter={() => setHovered("tv")}
        onMouseLeave={() => setHovered(null)}
        onClick={() =>
          emit(
            "tv",
            "4K Analytics Display",
            "Competitions & Boardroom",
            `League pos #${club.leaguePos} · Board trust ${club.trustPct}%`,
          )
        }
      >
        <g filter={`url(#ao-${uid})`}>
          <polygon
            points="992,226 1304,116 1304,484 992,434"
            fill="#090e16"
            stroke={hovered === "tv" ? club.accent : "#27313d"}
            strokeWidth={hovered === "tv" ? "2.6" : "3"}
            strokeLinejoin="round"
          />
        </g>

        {/* Perspective-skewed crisp OLED analytics UI */}
        <g transform="translate(1010, 232) matrix(0.92, -0.24, 0, 0.9, 0, 0)">
          <text x="8" y="20" fill="#94a3b8" fontSize="10" fontWeight="700" letterSpacing="0.08em">
            LEAGUE STANDINGS · #{club.leaguePos}
          </text>
          <text x="294" y="20" textAnchor="end" fill="#2fd482" fontSize="10.5" fontWeight="800">
            TRUST {club.trustPct}%
          </text>
          <line x1="8" y1="30" x2="294" y2="30" stroke="#1e293b" strokeWidth="1" />

          {/* Subtle horizontal grid */}
          <g stroke="#1e293b" strokeWidth="1">
            <line x1="8" y1="62" x2="294" y2="62" />
            <line x1="8" y1="96" x2="294" y2="96" />
            <line x1="8" y1="130" x2="294" y2="130" />
          </g>

          {/* Position sparkline */}
          <polyline
            fill="none"
            stroke={club.accent}
            strokeWidth="3"
            strokeLinecap="round"
            strokeLinejoin="round"
            points={sparklinePoints(club.posTrend, 16, 48, 268, 90)}
          />

          {/* Recent form strip */}
          <text x="8" y="176" fill="#64748b" fontSize="9.5" fontWeight="700" letterSpacing="0.06em">
            RECENT FORM
          </text>
          {club.form.map((res, idx) => {
            const col = res === "W" ? "#16a34a" : res === "D" ? "#d97706" : "#dc2626";
            return (
              <g key={idx} transform={`translate(${8 + idx * 32}, 188)`}>
                <rect width="24" height="22" rx="4" fill={col} fillOpacity="0.22" stroke={col} strokeWidth="1.2" />
                <text x="12" y="15" textAnchor="middle" fill="#f8fafc" fontSize="11" fontWeight="800">
                  {res}
                </text>
              </g>
            );
          })}

          {/* Trust bar */}
          <rect x="180" y="193" width="114" height="10" rx="5" fill="#1e293b" />
          <rect x="180" y="193" width={Math.round((club.trustPct / 100) * 114)} height="10" rx="5" fill="#2fd482" />
        </g>

        {/* Diagonal OLED glass reflection */}
        <polygon points="992,226 1304,116 1304,484 992,434" fill={`url(#glass-sheen-${uid})`} pointerEvents="none" />
      </g>

      {/* ── Foreground Executive Smoked-Walnut Desk ── */}
      <g>
        {/* Desk shadow on floor */}
        <polygon points="98,742 1278,742 1330,768 46,768" fill="#05070a" opacity="0.82" />
        {/* Desk top surface */}
        <polygon points="282,584 1094,584 1278,742 98,742" fill={`url(#desk-top-${uid})`} stroke="#6e4d36" strokeWidth="1" />
        {/* Desk front bevel edge */}
        <rect x="98" y="742" width="1180" height="26" fill="#23160e" />
        <line x1="98" y1="742" x2="1278" y2="742" stroke="#855e43" strokeWidth="1.2" opacity="0.5" />
        {/* Matte stitched leather desk mat */}
        <polygon
          points="514,622 862,622 924,724 452,724"
          fill={`url(#desk-pad-${uid})`}
          stroke="#2f353d"
          strokeWidth="1.5"
        />
      </g>

      {/* ── Desk Prop 1: Real Leather Matchday Dossier (left) ── */}
      <g
        className={`svg-interactive ${hovered === "dossier" ? "is-hovered" : ""}`}
        tabIndex={0}
        role="button"
        aria-label={`Matchday Brief vs ${club.nextOpponent}`}
        onMouseEnter={() => setHovered("dossier")}
        onMouseLeave={() => setHovered(null)}
        onClick={() =>
          emit("dossier", "Matchday Briefing Dossier", "Next Match Preparation", `${club.nextOpponent} · ${club.nextKickoff}`)
        }
      >
        <g filter={`url(#ao-${uid})`}>
          <polygon
            points="396,626 508,626 472,702 350,702"
            fill="#1a1f26"
            stroke={hovered === "dossier" ? club.accent : "#38414e"}
            strokeWidth={hovered === "dossier" ? "2" : "1.2"}
          />
        </g>
        <polygon points="404,634 494,634 464,692 366,692" fill="#222933" />
        <line x1="396" y1="654" x2="468" y2="654" stroke={club.primary} strokeWidth="3" />
        <text x="394" y="672" fill="#e2e8f0" fontSize="9.5" fontWeight="700">
          {club.nextOpponent}
        </text>
        <text x="386" y="685" fill="#94a3b8" fontSize="8">
          {club.nextKickoff} · Scout Brief
        </text>
      </g>

      {/* ── Desk Prop 2: Space-Grey Aluminum Laptop (center) ── */}
      <g
        className={`svg-interactive ${hovered === "laptop" ? "is-hovered" : ""}`}
        tabIndex={0}
        role="button"
        aria-label={`Manager Laptop with ${club.unreadInbox} unread messages`}
        onMouseEnter={() => setHovered("laptop")}
        onMouseLeave={() => setHovered(null)}
        onClick={() =>
          emit("laptop", "Manager Laptop", "Inbox & Media", `${club.unreadInbox} unread messages awaiting review`)
        }
      >
        {/* Aluminum lid + ultra-thin dark bezel */}
        <g filter={`url(#ao-${uid})`}>
          <rect
            x="604"
            y="518"
            width="168"
            height="112"
            rx="6"
            fill="#0c1016"
            stroke={hovered === "laptop" ? club.accent : "#475569"}
            strokeWidth={hovered === "laptop" ? "2.4" : "1.8"}
          />
        </g>
        {/* Dark crisp Inbox display */}
        <rect x="611" y="525" width="154" height="98" rx="3" fill="#0d1520" />
        <rect x="611" y="525" width="154" height="16" rx="2" fill={club.primary} fillOpacity="0.88" />
        <text x="618" y="536" fill={club.secondary} fontSize="7.5" fontWeight="800" letterSpacing="0.05em">
          INBOX · {club.shortCode}
        </text>
        <rect x="722" y="528" width="37" height="10" rx="5" fill="#16a34a" />
        <text x="740.5" y="535.5" textAnchor="middle" fill="#ffffff" fontSize="6.8" fontWeight="800">
          {club.unreadInbox} NEW
        </text>
        {/* Crisp message rows */}
        <rect x="618" y="549" width="96" height="5" rx="2" fill="#cbd5e1" opacity="0.82" />
        <rect x="618" y="559" width="134" height="4" rx="2" fill="#475569" />
        <rect x="618" y="571" width="110" height="5" rx="2" fill="#94a3b8" opacity="0.8" />
        <rect x="618" y="581" width="126" height="4" rx="2" fill="#334155" />
        <rect x="618" y="593" width="84" height="5" rx="2" fill="#64748b" />
        <rect x="611" y="525" width="154" height="98" rx="3" fill={`url(#glass-sheen-${uid})`} pointerEvents="none" />

        {/* Aluminum keyboard deck */}
        <polygon points="604,630 772,630 792,692 584,692" fill="#4b5563" stroke="#64748b" strokeWidth="1" />
        <polygon points="618,638 758,638 768,666 608,666" fill="#111827" />
        <polygon points="658,671 718,671 722,687 654,687" fill="#374151" />
      </g>

      {/* ── Desk Prop 3: Flat Smartphone (right) ── */}
      <g
        className={`svg-interactive ${hovered === "phone" ? "is-hovered" : ""}`}
        tabIndex={0}
        role="button"
        aria-label={`Smartphone with ${club.kickfeedBuzz} Kickfeed notifications`}
        onMouseEnter={() => setHovered("phone")}
        onMouseLeave={() => setHovered(null)}
        onClick={() =>
          emit("phone", "Club Smartphone", "Kickfeed & Direct Messages", `${club.kickfeedBuzz} active social mentions`)
        }
      >
        <g filter={`url(#ao-${uid})`}>
          <polygon
            points="892,658 946,658 972,704 912,704"
            fill="#0b1017"
            stroke={hovered === "phone" ? club.accent : "#475569"}
            strokeWidth={hovered === "phone" ? "2" : "1.4"}
          />
        </g>
        <polygon points="898,663 941,663 963,698 917,698" fill="#0f1b2e" />
        <line x1="908" y1="673" x2="942" y2="673" stroke={club.accent} strokeWidth="2.5" />
        <text x="932" y="689" textAnchor="middle" fill="#e2e8f0" fontSize="8.5" fontWeight="800">
          +{club.kickfeedBuzz}
        </text>
      </g>

      </svg>
  );
}

export function PureTrainingSvg({ club, time, weather, onAction }: TrainingProps) {
  const uid = useId().replace(/:/g, "");
  const [hovered, setHovered] = useState<string | null>(null);
  const pal = getTimePalette(time);

  // Realistic overcast/golden/night atmospheric sky (NO cartoon bright blue or sun circle!)
  const skyCols =
    time === "morning"
      ? ["#647b93", "#9fb4c7", "#d9e3eb"]
      : time === "afternoon"
        ? ["#3c4e6b", "#99735d", "#dfb184"]
        : ["#050a14", "#0c172b", "#182942"];

  const turfLight = time === "night" ? "#1d4222" : time === "afternoon" ? "#436b2c" : "#44732d";
  const turfDark = time === "night" ? "#16341a" : time === "afternoon" ? "#355821" : "#376123";

  const emit = (hotspotId: string, title: string, destination: string, detail: string) =>
    onAction({ room: "training_ground", approach: "pure", hotspotId, title, destination, detail });

  return (
    <svg
      viewBox="0 0 1376 768"
      className="lab-svg-canvas"
      role="img"
      aria-label={`Pure architectural vector Training Ground for ${club.name}`}
    >
      <defs>
        <linearGradient id={`t-sky-${uid}`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor={skyCols[0]} />
          <stop offset="58%" stopColor={skyCols[1]} />
          <stop offset="100%" stopColor={skyCols[2]} />
        </linearGradient>

        <linearGradient id={`t-mist-${uid}`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor={skyCols[2]} stopOpacity="0" />
          <stop offset="65%" stopColor={skyCols[2]} stopOpacity={time === "night" ? "0.22" : "0.52"} />
          <stop offset="100%" stopColor={skyCols[2]} stopOpacity="0" />
        </linearGradient>

        <linearGradient id={`t-turf-${uid}`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor={turfLight} />
          <stop offset="100%" stopColor={turfDark} />
        </linearGradient>

        <linearGradient id={`t-beam-${uid}`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor="#e0f2fe" stopOpacity="0.46" />
          <stop offset="55%" stopColor="#bae6fd" stopOpacity="0.14" />
          <stop offset="100%" stopColor="#bae6fd" stopOpacity="0" />
        </linearGradient>

        <radialGradient id={`t-lamp-${uid}`} cx="50%" cy="50%" r="50%">
          <stop offset="0%" stopColor="#ffffff" stopOpacity="1" />
          <stop offset="35%" stopColor="#bae6fd" stopOpacity="0.55" />
          <stop offset="100%" stopColor="#38bdf8" stopOpacity="0" />
        </radialGradient>

        <linearGradient id={`t-glass-${uid}`} x1="0" y1="0" x2="1" y2="1">
          <stop offset="0%" stopColor="#0f1722" stopOpacity="0.72" />
          <stop offset="100%" stopColor="#1e293b" stopOpacity="0.42" />
        </linearGradient>

        {/* Rain mask excludes interior of smoked-glass coaching dugout */}
        <mask id={`t-rain-mask-${uid}`}>
          <rect width="1376" height="768" fill="#ffffff" />
          <path d="M124 636 L124 374 Q124 258 242 256 L368 254 L530 324 L530 512 L368 636 Z" fill="#000000" />
        </mask>
      </defs>

      {/* ── Atmospheric Overcast / Dusk / Night Sky Dome ── */}
      <rect width="1376" height="404" fill={`url(#t-sky-${uid})`} />

      {/* Subtle realistic atmospheric cloud strata (soft bands, zero cartoon ovals) */}
      {time !== "night" && (
        <g opacity={time === "morning" ? "0.24" : "0.18"}>
          <rect x="0" y="96" width="1376" height="42" fill="#ffffff" opacity="0.22" />
          <rect x="0" y="180" width="1376" height="68" fill="#e2e8f0" opacity="0.18" />
        </g>
      )}

      {/* Horizon treeline silhouette */}
      <path
        d="M0 398 L0 338 L46 330 L88 346 L142 322 L192 350 L254 334 L318 358 L412 348 L480 364 L640 366 L938 354 L966 292 L1002 280 L1038 308 L1068 274 L1106 300 L1146 286 L1188 320 L1246 350 L1328 332 L1376 346 L1376 398 Z"
        fill={time === "night" ? "#0b141d" : "#1d2d25"}
      />

      {/* Modern Dark-Glass Architectural Training Complex */}
      <g>
        <rect x="684" y="318" width="510" height="80" fill={time === "night" ? "#111924" : "#222c36"} />
        <rect x="684" y="318" width="510" height="4" fill={club.primary} opacity="0.85" />
        {/* Glass curtain bays */}
        {[704, 772, 840, 908, 976, 1044, 1112].map((gx) => (
          <g key={gx}>
            <rect
              x={gx}
              y="330"
              width="58"
              height="60"
              fill={time === "night" ? "#1c2d42" : "#304254"}
              stroke="#141c24"
              strokeWidth="1.5"
            />
            {time === "night" && (
              <rect x={gx + 4} y="352" width="50" height="28" fill="#fde68a" opacity="0.16" />
            )}
          </g>
        ))}
        {/* Architectural center entrance atrium */}
        <rect x="816" y="308" width="64" height="90" fill="#18222d" stroke="#334155" strokeWidth="2" />
        <rect x="824" y="318" width="48" height="76" fill={time === "night" ? "#26394f" : "#445d74"} />
        {/* Crisp dark architectural fascia signboard mounted cleanly in front of trees */}
        <rect x="892" y="295" width="276" height="20" rx="2" fill="#0f1722" fillOpacity="0.94" stroke="#334155" strokeWidth="1" />
        <text
          x="1030"
          y="308.5"
          textAnchor="middle"
          fill="#e2e8f0"
          fontSize="9.5"
          fontWeight="700"
          letterSpacing="0.14em"
        >
          {club.name.toUpperCase()} PERFORMANCE CENTRE
        </text>
      </g>

      {/* Atmospheric horizon mist */}
      <rect x="0" y="324" width="1376" height="92" fill={`url(#t-mist-${uid})`} />

      {/* ── Two Tall Steel Lattice Floodlight Towers ── */}
      {[
        { x: 632, top: 62, bottom: 400, w: 6 },
        { x: 668, top: 214, bottom: 400, w: 3.5 },
      ].map((m, i) => (
        <g key={i}>
          <rect x={m.x - m.w / 2} y={m.top} width={m.w} height={m.bottom - m.top} fill="#475569" />
          <rect x={m.x - 14} y={m.top - 10} width="28" height="14" rx="2" fill="#1e293b" stroke="#64748b" strokeWidth="1" />
          {pal.floodlightsOn && (
            <g className="svg-floodlight-sway">
              <polygon
                points={`${m.x},${m.top} ${m.x - 190},768 ${m.x + 280},768`}
                fill={`url(#t-beam-${uid})`}
              />
              <circle cx={m.x} cy={m.top} r={i === 0 ? 52 : 30} fill={`url(#t-lamp-${uid})`} />
              <circle cx={m.x} cy={m.top} r={i === 0 ? 9 : 5} fill="#ffffff" />
            </g>
          )}
        </g>
      ))}

      {/* ── Manicured Perspective Turf Pitch ── */}
      <rect x="0" y="398" width="1376" height="370" fill={`url(#t-turf-${uid})`} />
      {/* Realistic mowed mowing bands receding in perspective */}
      {[420, 466, 524, 598, 688].map((y, idx) => (
        <rect
          key={y}
          x="0"
          y={y}
          width="1376"
          height={22 + idx * 9}
          fill="#ffffff"
          opacity={time === "night" ? "0.025" : "0.045"}
        />
      ))}

      {/* Crisp chalk touchlines & penalty box */}
      <g stroke="#e2e8f0" strokeWidth="2.5" opacity={time === "night" ? "0.42" : "0.78"}>
        <line x1="726" y1="400" x2="1280" y2="768" />
        <line x1="946" y1="542" x2="1376" y2="542" />
        <line x1="420" y1="636" x2="934" y2="636" strokeDasharray="36 24" strokeOpacity="0.52" />
      </g>

      {/* Distant goal frame */}
      <g stroke="#e2e8f0" strokeWidth="2" fill="none" opacity="0.65">
        <rect x="1040" y="376" width="82" height="24" />
      </g>

      {/* ── Interactive 1: Curved Smoked-Glass Coaching & Physio Shelter ── */}
      <g
        className={`svg-interactive ${hovered === "shelter" ? "is-hovered" : ""}`}
        tabIndex={0}
        role="button"
        aria-label="Medical and Squad Load shelter monitor"
        onMouseEnter={() => setHovered("shelter")}
        onMouseLeave={() => setHovered(null)}
        onClick={() =>
          emit(
            "shelter",
            "Dugout Physio Monitor",
            "Medical & Recovery",
            `${club.squadFitness}% match-fit · ${club.knocks} minor knocks monitored`,
          )
        }
      >
        {/* Ground shadow under shelter */}
        <polygon points="124,636 370,636 532,516 286,516" fill="#060c08" opacity="0.55" />
        {/* Shelter back/side glass */}
        <path
          d="M126 636 L126 374 Q126 258 242 256 L368 254 L530 326 L530 512 L368 636 Z"
          fill={`url(#t-glass-${uid})`}
          stroke={hovered === "shelter" ? club.accent : "#1e293b"}
          strokeWidth={hovered === "shelter" ? "3" : "5"}
        />
        {/* Structural dark steel ribs */}
        <line x1="368" y1="254" x2="368" y2="636" stroke="#111827" strokeWidth="6" />
        <path d="M126 476 L368 476 L530 434" fill="none" stroke="#1e293b" strokeWidth="4" />

        {/* Built-in dark glass Physio Telemetry Screen */}
        <rect
          x="194"
          y="324"
          width="134"
          height="94"
          rx="4"
          fill="#090f18"
          stroke={hovered === "shelter" ? "#2fd482" : "#334155"}
          strokeWidth="1.8"
        />
        <text x="203" y="340" fill="#94a3b8" fontSize="8" fontWeight="700" letterSpacing="0.06em">
          SQUAD LOAD · {club.squadFitness}%
        </text>
        <text x="319" y="340" textAnchor="end" fill="#f59e0b" fontSize="8" fontWeight="700">
          {club.knocks} KNOCKS
        </text>
        <line x1="203" y1="346" x2="319" y2="346" stroke="#1e293b" strokeWidth="1" />
        <line x1="203" y1="366" x2="319" y2="366" stroke="#132232" strokeWidth="1" />
        <line x1="203" y1="382" x2="319" y2="382" stroke="#132232" strokeWidth="1" />
        <path
          d="M204 382 L226 382 L236 364 L246 398 L258 370 L269 382 L294 382 L302 366 L310 392 L318 382"
          fill="none"
          stroke="#2fd482"
          strokeWidth="1.6"
          strokeOpacity="0.28"
        />
        <path
          d="M204 382 L226 382 L236 364 L246 398 L258 370 L269 382 L294 382 L302 366 L310 392 L318 382"
          fill="none"
          stroke="#2fd482"
          strokeWidth="2.2"
          strokeLinecap="round"
          strokeLinejoin="round"
          className="svg-ecg-pulse"
        />
        <text x="203" y="409" fill="#64748b" fontSize="7.5" fontWeight="600">
          HRV OPTIMAL · RECOVERY GREEN
        </text>
      </g>

      {/* ── Interactive 2: Agility Slalom Poles & Speed Ladder ── */}
      <g
        className={`svg-interactive ${hovered === "agility" ? "is-hovered" : ""}`}
        tabIndex={0}
        role="button"
        aria-label="Fitness and Conditioning agility setup"
        onMouseEnter={() => setHovered("agility")}
        onMouseLeave={() => setHovered(null)}
        onClick={() =>
          emit("agility", "Agility & Conditioning Rig", "Training Intensity & Conditioning", "High-tempo sprint & sharpness block")
        }
      >
        {/* Perspective speed ladder */}
        <g stroke="#f97316" strokeWidth="2.4" opacity="0.92">
          <line x1="678" y1="528" x2="668" y2="604" />
          <line x1="726" y1="528" x2="736" y2="604" />
          {[536, 550, 566, 582, 598].map((ly) => (
            <line key={ly} x1="672" y1={ly} x2="732" y2={ly} stroke="#fb923c" strokeWidth="2" />
          ))}
        </g>

        {/* Slalom poles */}
        {[622, 650, 678, 706, 734].map((px, idx) => (
          <g key={px}>
            <ellipse cx={px} cy={494 - idx * 3} rx="6" ry="2.2" fill="#090e14" opacity="0.45" />
            <line x1={px} y1={494 - idx * 3} x2={px} y2={382 - idx * 2} stroke="#f97316" strokeWidth="3" strokeLinecap="round" />
          </g>
        ))}

        {/* Animated weave trace */}
        <path
          d="M604 504 Q636 476 664 494 T722 486 T762 478"
          fill="none"
          stroke={hovered === "agility" ? "#fde047" : "#fb923c"}
          strokeWidth={hovered === "agility" ? "2.6" : "1.8"}
          strokeDasharray="6 5"
          className="svg-dash-flow"
        />
      </g>

      {/* ── Interactive 3: Opta / Broadcast Tactical Drill Zone (Zero Cartoon Sprites!) ── */}
      <g
        className={`svg-interactive ${hovered === "drill" ? "is-hovered" : ""}`}
        tabIndex={0}
        role="button"
        aria-label={`Tactical Pitch Session for ${club.name}`}
        onMouseEnter={() => setHovered("drill")}
        onMouseLeave={() => setHovered(null)}
        onClick={() =>
          emit("drill", "Tactical Rondo & Pressing Drill", "Weekly Training Schedule", `Live ${club.shortCode} possession & press block`)
        }
      >
        {/* Perspective ground tactical ring */}
        <ellipse
          cx="1114"
          cy="572"
          rx="168"
          ry="64"
          fill={club.primary}
          fillOpacity={hovered === "drill" ? "0.18" : "0.1"}
          stroke="#e2e8f0"
          strokeWidth="1.5"
          strokeDasharray="7 5"
        />
        <ellipse
          cx="1114"
          cy="572"
          rx="84"
          ry="31"
          fill="none"
          stroke={club.accent}
          strokeWidth="1.2"
          opacity="0.65"
        />

        {/* Animated passing vectors */}
        <path
          d="M1005 558 L1124 526 L1218 572 L1102 618 Z"
          fill="none"
          stroke={club.accent}
          strokeWidth="2"
          strokeDasharray="6 5"
          className="svg-dash-flow"
        />

        {/* Serious Opta-style numbered tactical tracking beacons */}
        {DRILL_NODES.map((p) => (
          <g key={p.id}>
            <ellipse cx={p.x} cy={p.y + 8} rx="14" ry="5" fill="#050b07" opacity="0.5" />
            <ellipse
              cx={p.x}
              cy={p.y + 2}
              rx="13"
              ry="5"
              fill="none"
              stroke={p.isKeeper ? "#f59e0b" : club.accent}
              strokeWidth="1.6"
              opacity="0.85"
            />
            <circle
              cx={p.x}
              cy={p.y - 6}
              r="10"
              fill={p.isKeeper ? "#d97706" : club.primary}
              stroke="#ffffff"
              strokeWidth="1.6"
            />
            <text x={p.x} y={p.y - 2.5} textAnchor="middle" fill={p.isKeeper ? "#ffffff" : club.secondary} fontSize="8.5" fontWeight="800">
              {p.num}
            </text>
          </g>
        ))}

        {/* Clean broadcast tag */}
        <g transform="translate(1038, 488)">
          <rect width="154" height="22" rx="4" fill="#090e14" fillOpacity="0.86" stroke={hovered === "drill" ? club.accent : "#334155"} strokeWidth="1" />
          <text x="77" y="14.5" textAnchor="middle" fill="#f1f5f9" fontSize="9.5" fontWeight="700" letterSpacing="0.04em">
            {club.shortCode} PRESSING DRILL · LIVE
          </text>
        </g>
      </g>

      {/* ── Masked Outdoor Rain (strictly outside dugout shelter) ── */}
      {weather === "rain" && (
        <g mask={`url(#t-rain-mask-${uid})`} pointerEvents="none">
          {RAIN_STREAKS.map((r, i) => (
            <line
              key={i}
              x1={r.x}
              y1={r.y}
              x2={r.x - 10}
              y2={r.y + r.len}
              stroke="#dbeafe"
              strokeWidth="1.2"
              strokeOpacity="0.46"
              className="svg-rain-drop"
              style={{ animationDelay: `${r.delay}s` }}
            />
          ))}
        </g>
      )}

    </svg>
  );
}
