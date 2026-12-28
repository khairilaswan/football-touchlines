import { useEffect, useId, useMemo, useRef, useState } from "react";
import Crest from "../../../components/Crest";
import { recruitApi } from "../../../recruitment/api";
import { anApi } from "../../../analytics/api";
import type {
  CompareCandidate,
  CompareRadarView,
  PlayerAnalysisView,
  PlayerMapKind,
  RadarMetric,
  RadarPage,
} from "../../../analytics/types";
import "./playerAnalysis.css";

const MAP_OPTIONS: { kind: PlayerMapKind; label: string; shortTitle: string; sub: string }[] = [
  { kind: "chances", label: "Chances Created", shortTitle: "CHANCES CREATED", sub: "Key passes & assists" },
  { kind: "touch", label: "Touch Map", shortTitle: "TOUCH MAP", sub: "All touches & box presence" },
  { kind: "heat", label: "Heat Map", shortTitle: "HEAT MAP", sub: "Positional density" },
  { kind: "xg", label: "xG Map", shortTitle: "XG MAP", sub: "Shots & goals sized by xG" },
  { kind: "pass", label: "Pass Map", shortTitle: "PASS MAP", sub: "Pass directions & progression" },
  { kind: "position", label: "Position Map", shortTitle: "POSITION MAP", sub: "Average roles & match zones" },
];

function useHoverTip() {
  const [tip, setTip] = useState<{ x: number; y: number; content: React.ReactNode } | null>(null);
  const show = (e: React.MouseEvent, content: React.ReactNode) => {
    const x = Math.min(window.innerWidth - 290, e.clientX + 14);
    const y = Math.min(window.innerHeight - 130, e.clientY + 12);
    setTip({ x: Math.max(8, x), y: Math.max(8, y), content });
  };
  const hide = () => setTip(null);
  const node = tip ? (
    <div className="pa-tip" style={{ left: tip.x, top: tip.y }}>
      {tip.content}
    </div>
  ) : null;
  return { show, hide, node };
}

// ============================================================
// Vertical Pitch SVG Geometry (Attacking Upwards)
// ============================================================

function HalfPitchLines() {
  return (
    <g fill="none" stroke="var(--pa-pitch-line)" strokeWidth={0.38} strokeLinecap="round" strokeLinejoin="round">
      <rect x={0} y={0} width={68} height={52.5} fill="var(--pa-pitch-bg)" />
      {/* Goal */}
      <rect x={30.34} y={-2.2} width={7.32} height={2.2} />
      {/* 6-yard box */}
      <rect x={24.84} y={0} width={18.32} height={5.5} />
      {/* 18-yard box */}
      <rect x={13.84} y={0} width={40.32} height={16.5} />
      {/* Penalty spot & arc */}
      <circle cx={34} cy={11} r={0.55} fill="var(--pa-pitch-line)" stroke="none" />
      <path d="M 26.69 16.5 A 9.15 9.15 0 0 0 41.31 16.5" />
      {/* Center semicircle & spot */}
      <path d="M 24.85 52.5 A 9.15 9.15 0 0 1 43.15 52.5" />
      <circle cx={34} cy={52.5} r={0.55} fill="var(--pa-pitch-line)" stroke="none" />
    </g>
  );
}

function FullPitchLines({ thirds }: { thirds?: boolean }) {
  return (
    <g fill="none" stroke="var(--pa-pitch-line)" strokeWidth={0.44} strokeLinecap="round" strokeLinejoin="round">
      <rect x={0} y={0} width={68} height={105} fill="var(--pa-pitch-bg)" />
      {thirds && (
        <g stroke="var(--pa-pitch-sub)" strokeDasharray="1.8 1.8" strokeWidth={0.35}>
          <line x1={0} y1={35} x2={68} y2={35} />
          <line x1={0} y1={70} x2={68} y2={70} />
        </g>
      )}
      {/* Top (attacking) goal & boxes */}
      <rect x={30.34} y={-2.2} width={7.32} height={2.2} />
      <rect x={24.84} y={0} width={18.32} height={5.5} />
      <rect x={13.84} y={0} width={40.32} height={16.5} />
      <circle cx={34} cy={11} r={0.55} fill="var(--pa-pitch-line)" stroke="none" />
      <path d="M 26.69 16.5 A 9.15 9.15 0 0 0 41.31 16.5" />
      {/* Halfway line & center circle */}
      <line x1={0} y1={52.5} x2={68} y2={52.5} />
      <circle cx={34} cy={52.5} r={9.15} />
      <circle cx={34} cy={52.5} r={0.6} fill="var(--pa-pitch-line)" stroke="none" />
      {/* Bottom (own) goal & boxes */}
      <rect x={30.34} y={105} width={7.32} height={2.2} />
      <rect x={24.84} y={99.5} width={18.32} height={5.5} />
      <rect x={13.84} y={88.5} width={40.32} height={16.5} />
      <circle cx={34} cy={94} r={0.55} fill="var(--pa-pitch-line)" stroke="none" />
      <path d="M 26.69 88.5 A 9.15 9.15 0 0 1 41.31 88.5" />
    </g>
  );
}

// ============================================================
// Left Card: Interactive 6-Map Pitch Analysis
// ============================================================

function PitchMapCard({
  data,
  initialFixture,
  onClearInitialFixture,
}: {
  data: PlayerAnalysisView;
  initialFixture?: number | null;
  onClearInitialFixture?: () => void;
}) {
  const uid = useId().replace(/:/g, "");
  const tip = useHoverTip();
  const [mapKind, setMapKind] = useState<PlayerMapKind>("xg");
  const [menuOpen, setMenuOpen] = useState(false);
  const menuRef = useRef<HTMLDivElement>(null);

  // Default to the player's primary league competition if present in analysed matches, else "all".
  const defaultComp = useMemo(() => {
    const analysedComps = new Set(data.summary_by_match.map((s) => s.competition_id));
    const league = data.competitions.find((c) => c.kind === "league" && analysedComps.has(c.id));
    return league ? String(league.id) : "all";
  }, [data]);

  const [compFilter, setCompFilter] = useState<string>(defaultComp);
  const [matchFilter, setMatchFilter] = useState<string>("all");

  // Map-specific layer toggles
  const [showGoals, setShowGoals] = useState(true);
  const [showShots, setShowShots] = useState(true);
  const [showAssists, setShowAssists] = useState(true);
  const [showKeyPasses, setShowKeyPasses] = useState(true);
  const [showBoxTouches, setShowBoxTouches] = useState(true);
  const [showOtherTouches, setShowOtherTouches] = useState(true);
  const [heatMode, setHeatMode] = useState<"all" | "in" | "out">("all");
  const [showPassComp, setShowPassComp] = useState(true);
  const [showPassProg, setShowPassProg] = useState(true);
  const [showPassInc, setShowPassInc] = useState(true);
  const [showPosIn, setShowPosIn] = useState(true);
  const [showPosOut, setShowPosOut] = useState(true);
  const [showPosMatches, setShowPosMatches] = useState(true);

  const lastPlayerRef = useRef<number>(data.player_id);
  useEffect(() => {
    if (lastPlayerRef.current !== data.player_id) {
      lastPlayerRef.current = data.player_id;
      setCompFilter(defaultComp);
      setMatchFilter("all");
    } else if (compFilter !== "all" && !data.competitions.some((c) => String(c.id) === compFilter)) {
      setCompFilter(defaultComp);
      setMatchFilter("all");
    }
  }, [data.player_id, data.competitions, defaultComp, compFilter]);

  useEffect(() => {
    if (initialFixture != null) {
      const m = data.matches.find((x) => x.fixture_id === initialFixture);
      if (m) {
        setCompFilter(String(m.competition_id));
        setMatchFilter(String(m.fixture_id));
      }
      onClearInitialFixture?.();
    }
  }, [initialFixture, data.matches, onClearInitialFixture]);

  useEffect(() => {
    if (!menuOpen) return;
    const onDown = (e: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) setMenuOpen(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setMenuOpen(false);
    };
    window.addEventListener("mousedown", onDown);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("mousedown", onDown);
      window.removeEventListener("keydown", onKey);
    };
  }, [menuOpen]);

  // Competition options that have analysed map data (fallback to all competitions).
  const compOptions = useMemo(() => {
    const analysed = new Set(data.summary_by_match.map((s) => s.competition_id));
    const filtered = data.competitions.filter((c) => analysed.has(c.id));
    return filtered.length > 0 ? filtered : data.competitions;
  }, [data]);

  const matchOptions = useMemo(
    () => (compFilter === "all" ? data.matches : data.matches.filter((m) => String(m.competition_id) === compFilter)),
    [data.matches, compFilter],
  );

  const matchPass = (compId: number, fixtureId: number) =>
    (compFilter === "all" || String(compId) === compFilter) && (matchFilter === "all" || String(fixtureId) === matchFilter);

  const fShots = useMemo(() => data.shots.filter((s) => matchPass(s.competition_id, s.fixture_id)), [data.shots, compFilter, matchFilter]);
  const fChances = useMemo(() => data.chances.filter((c) => matchPass(c.competition_id, c.fixture_id)), [data.chances, compFilter, matchFilter]);
  const fPasses = useMemo(() => data.passes.filter((p) => matchPass(p.competition_id, p.fixture_id)), [data.passes, compFilter, matchFilter]);
  const fTouches = useMemo(() => data.touches.filter((t) => matchPass(t.competition_id, t.fixture_id)), [data.touches, compFilter, matchFilter]);
  const fHeats = useMemo(() => data.heats.filter((h) => matchPass(h.competition_id, h.fixture_id)), [data.heats, compFilter, matchFilter]);
  const fPositions = useMemo(() => data.positions.filter((p) => matchPass(p.competition_id, p.fixture_id)), [data.positions, compFilter, matchFilter]);
  const fSummaries = useMemo(
    () => data.summary_by_match.filter((s) => matchPass(s.competition_id, s.fixture_id)),
    [data.summary_by_match, compFilter, matchFilter],
  );

  const agg = useMemo(() => {
    return fSummaries.reduce(
      (a, s) => ({
        minutes: a.minutes + s.minutes,
        goals: a.goals + s.goals,
        assists: a.assists + s.assists,
        shots: a.shots + s.shots,
        sot: a.sot + s.shots_on_target,
        xg: a.xg + s.xg,
        xa: a.xa + s.xa,
        keyPasses: a.keyPasses + s.key_passes,
        touches: a.touches + s.touches,
        tib: a.tib + s.touches_in_box,
        passes: a.passes + s.passes,
        passesComp: a.passesComp + s.passes_completed,
        progressive: a.progressive + s.progressive,
        distance: a.distance + s.distance,
        sprints: a.sprints + s.sprints,
      }),
      {
        minutes: 0,
        goals: 0,
        assists: 0,
        shots: 0,
        sot: 0,
        xg: 0,
        xa: 0,
        keyPasses: 0,
        touches: 0,
        tib: 0,
        passes: 0,
        passesComp: 0,
        progressive: 0,
        distance: 0,
        sprints: 0,
      },
    );
  }, [fSummaries]);

  // Combined heat grid (12x8) for Heat Map
  const heatGrid = useMemo(() => {
    const cols = fHeats[0]?.cols ?? 12;
    const rows = fHeats[0]?.rows ?? 8;
    const vals = new Array<number>(cols * rows).fill(0);
    for (const h of fHeats) {
      for (let i = 0; i < vals.length; i++) {
        const vin = h.heat_in[i] ?? 0;
        const vout = h.heat_out[i] ?? 0;
        vals[i] += heatMode === "in" ? vin : heatMode === "out" ? vout : vin + vout;
      }
    }
    const max = Math.max(...vals, 0);
    let def = 0,
      mid = 0,
      att = 0;
    for (let i = 0; i < vals.length; i++) {
      const cx = i % cols;
      const frac = (cx + 0.5) / cols;
      if (frac < 1 / 3) def += vals[i];
      else if (frac < 2 / 3) mid += vals[i];
      else att += vals[i];
    }
    const total = def + mid + att;
    return {
      cols,
      rows,
      vals,
      max,
      defPct: total > 0 ? Math.round((def / total) * 100) : 0,
      midPct: total > 0 ? Math.round((mid / total) * 100) : 0,
      attPct: total > 0 ? Math.round((att / total) * 100) : 0,
    };
  }, [fHeats, heatMode]);

  // Average positions across filtered matches for Position Map
  const avgPos = useMemo(() => {
    let wIn = 0,
      xIn = 0,
      yIn = 0,
      wOut = 0,
      xOut = 0,
      yOut = 0;
    const posMins = new Map<string, number>();
    for (const mp of fPositions) {
      const w = Math.max(1, mp.minutes);
      if (mp.avg_in[0] > 0 || mp.avg_in[1] > 0) {
        xIn += mp.avg_in[0] * w;
        yIn += mp.avg_in[1] * w;
        wIn += w;
      }
      if (mp.avg_out[0] > 0 || mp.avg_out[1] > 0) {
        xOut += mp.avg_out[0] * w;
        yOut += mp.avg_out[1] * w;
        wOut += w;
      }
      posMins.set(mp.pos, (posMins.get(mp.pos) ?? 0) + mp.minutes);
    }
    const topPos = [...posMins.entries()].sort((a, b) => b[1] - a[1])[0]?.[0] ?? data.position;
    return {
      inPos: wIn > 0 ? ([xIn / wIn, yIn / wIn] as [number, number]) : null,
      outPos: wOut > 0 ? ([xOut / wOut, yOut / wOut] as [number, number]) : null,
      primary: topPos,
    };
  }, [fPositions, data.position]);

  const activeOpt = MAP_OPTIONS.find((o) => o.kind === mapKind) ?? MAP_OPTIONS[3];

  // Counts for checkboxes & KPIs
  const goalShots = fShots.filter((s) => s.goal);
  const totalXg = fShots.reduce((acc, s) => acc + s.xg, 0);
  const shotCount = fShots.length;
  const goalCount = goalShots.length;

  const assistChances = fChances.filter((c) => c.assist);
  const keyOnlyChances = fChances.filter((c) => !c.assist);
  const totalXa = fChances.reduce((acc, c) => acc + c.xg, 0) || agg.xa;

  const boxTouches = fTouches.filter((t) => t.in_box);
  const otherTouches = fTouches.filter((t) => !t.in_box);
  const finalThirdTouches = fTouches.filter((t) => t.x >= 2 / 3).length;
  const shownOtherTouches = useMemo(() => {
    if (otherTouches.length <= 420) return otherTouches;
    const stride = Math.ceil(otherTouches.length / 420);
    return otherTouches.filter((_, idx) => idx % stride === 0);
  }, [otherTouches]);

  const progPasses = fPasses.filter((p) => p.completed && (p.progressive || p.key_pass || p.assist));
  const stdCompPasses = fPasses.filter((p) => p.completed && !p.progressive && !p.key_pass && !p.assist);
  const incPasses = fPasses.filter((p) => !p.completed);
  const shownStdPasses = stdCompPasses.length > 260 ? stdCompPasses.slice(0, 260) : stdCompPasses;
  const shownIncPasses = incPasses.length > 140 ? incPasses.slice(0, 140) : incPasses;

  const isHalfPitch = mapKind === "xg";

  const hasMapData =
    mapKind === "xg"
      ? fShots.length > 0
      : mapKind === "chances"
        ? fChances.length > 0
        : mapKind === "touch"
          ? fTouches.length > 0
          : mapKind === "heat"
            ? heatGrid.max > 0
            : mapKind === "pass"
              ? fPasses.length > 0
              : fPositions.length > 0;

  // Build 4 KPI cards per map type
  const kpis: [string, string][] = useMemo(() => {
    const mins = Math.max(1, agg.minutes);
    switch (mapKind) {
      case "xg":
        return [
          [totalXg.toFixed(2), "XG"],
          [shotCount > 0 ? (totalXg / shotCount).toFixed(2) : "0.00", "XG PER SHOT"],
          [String(goalCount), "GOALS"],
          [shotCount > 0 ? (goalCount / shotCount).toFixed(2) : "0.00", "GOALS PER SHOT"],
        ];
      case "chances": {
        const chN = Math.max(fChances.length, agg.keyPasses);
        const aN = Math.max(assistChances.length, agg.assists);
        return [
          [totalXa.toFixed(2), "XA"],
          [chN > 0 ? (totalXa / chN).toFixed(2) : "0.00", "XA PER CHANCE"],
          [String(aN), "ASSISTS"],
          [String(chN), "CHANCES"],
        ];
      }
      case "touch": {
        const tTot = Math.max(fTouches.length, agg.touches);
        const tBox = Math.max(boxTouches.length, agg.tib);
        const f3Pct = fTouches.length > 0 ? Math.round((finalThirdTouches / fTouches.length) * 100) : heatGrid.attPct;
        return [
          [String(tTot), "TOUCHES"],
          [agg.minutes > 0 ? ((tTot / mins) * 90).toFixed(1) : "0.0", "TOUCHES / 90"],
          [String(tBox), "IN OPP. BOX"],
          [`${f3Pct}%`, "FINAL THIRD"],
        ];
      }
      case "heat":
        return [
          [`${heatGrid.attPct}%`, "FINAL THIRD"],
          [`${heatGrid.midPct}%`, "MIDDLE THIRD"],
          [`${heatGrid.defPct}%`, "DEF. THIRD"],
          [String(fHeats.length), "MATCHES"],
        ];
      case "pass": {
        const pTot = Math.max(fPasses.length, agg.passes);
        const pComp = Math.max(progPasses.length + stdCompPasses.length, agg.passesComp);
        const pProg = Math.max(progPasses.length, agg.progressive);
        const acc = pTot > 0 ? Math.round((pComp / pTot) * 100) : 0;
        return [
          [String(pTot), "PASSES"],
          [`${acc}%`, "PASS ACCURACY"],
          [String(pProg), "PROGRESSIVE"],
          [agg.minutes > 0 ? ((pTot / mins) * 90).toFixed(1) : "0.0", "PASSES / 90"],
        ];
      }
      case "position": {
        const avgX = avgPos.inPos ? Math.round(avgPos.inPos[0] * 100) : 0;
        return [
          [avgPos.primary, "PRIMARY POS"],
          [avgPos.inPos ? `${avgX}%` : "—", "AVG DEPTH"],
          [agg.minutes > 0 ? ((agg.distance / 1000 / mins) * 90).toFixed(1) : "0.0", "KM / 90"],
          [agg.minutes > 0 ? ((agg.sprints / mins) * 90).toFixed(1) : "0.0", "SPRINTS / 90"],
        ];
      }
    }
  }, [
    mapKind,
    totalXg,
    shotCount,
    goalCount,
    fChances.length,
    assistChances.length,
    totalXa,
    fTouches.length,
    boxTouches.length,
    finalThirdTouches,
    fPasses.length,
    progPasses.length,
    stdCompPasses.length,
    heatGrid,
    fHeats.length,
    avgPos,
    agg,
  ]);

  const toHalf = (x: number, y: number): [number, number] => [y * 68, Math.min(51.4, Math.max(0.7, (1 - x) * 105))];
  const toFull = (x: number, y: number): [number, number] => [y * 68, Math.min(104.2, Math.max(0.8, (1 - x) * 105))];

  return (
    <section className="pa-card">
      <div className="pa-map-head" ref={menuRef}>
        <button
          type="button"
          className="pa-map-trigger"
          aria-expanded={menuOpen}
          aria-haspopup="listbox"
          onClick={() => setMenuOpen((o) => !o)}
        >
          <span>{activeOpt.shortTitle}</span>
          <span className="pa-map-trigger-right">
            <span className="pa-map-trigger-div" />
            <span className={`pa-map-chevron ${menuOpen ? "open" : ""}`}>▾</span>
          </span>
        </button>
        {menuOpen && (
          <div className="pa-map-menu" role="listbox" aria-label="Select analysis map">
            {MAP_OPTIONS.map((opt) => (
              <button
                key={opt.kind}
                type="button"
                role="option"
                aria-selected={opt.kind === mapKind}
                className={`pa-map-option ${opt.kind === mapKind ? "active" : ""}`}
                onClick={() => {
                  setMapKind(opt.kind);
                  setMenuOpen(false);
                }}
              >
                <span>
                  {opt.label}
                  <span className="pa-map-option-sub">{opt.sub}</span>
                </span>
                {opt.kind === mapKind && <span aria-hidden>✓</span>}
              </button>
            ))}
          </div>
        )}
      </div>

      <div className="pa-map-body">
        <div className="pa-pitch-wrap">
          {isHalfPitch ? (
            <svg viewBox="-1.5 -3.4 71 57.6" className="pa-pitch-svg" role="img" aria-label={`${data.player_name} xG Map`}>
              <HalfPitchLines />
              {/* xG Map shots (sorted largest underneath so small circles stay hoverable) */}
              {[...fShots]
                .sort((a, b) => b.xg - a.xg)
                .map((s, idx) => {
                  if (s.goal && !showGoals) return null;
                  if (!s.goal && !showShots) return null;
                  const [cx, cy] = toHalf(s.x, s.y);
                  const r = 0.72 + Math.sqrt(Math.max(0.015, s.xg)) * 2.95;
                  return (
                    <circle
                      key={idx}
                      cx={cx}
                      cy={cy}
                      r={r}
                      fill={s.goal ? "var(--pa-rose)" : "var(--pa-rose-soft)"}
                      fillOpacity={s.goal ? 0.86 : 0.35}
                      stroke="var(--pa-rose)"
                      strokeWidth={s.goal ? 0.35 : 0.42}
                      className="pa-dot-interactive"
                      onMouseMove={(e) =>
                        tip.show(
                          e,
                          <>
                            <strong>
                              {s.goal ? "Goal" : s.on_target ? "Saved" : "Off target"} · {s.xg.toFixed(2)} xG
                            </strong>
                            <span>
                              {s.minute}' vs {s.opponent} ({s.date_short}, {s.result})
                            </span>
                            <span className="muted">
                              {s.phase}
                              {s.header ? " · Header" : ""}
                            </span>
                          </>,
                        )
                      }
                      onMouseLeave={tip.hide}
                    />
                  );
                })}
              <text x={66.5} y={50.6} textAnchor="end" className="pa-pitch-watermark">
                Touchlines Analyst
              </text>
            </svg>
          ) : (
            <svg viewBox="-1.5 -3.4 71 111.8" className="pa-pitch-svg" role="img" aria-label={`${data.player_name} ${activeOpt.label}`}>
              <defs>
                <clipPath id={`clip-${uid}`}>
                  <rect x={0} y={0} width={68} height={105} />
                </clipPath>
                <filter id={`blur-${uid}`} x="-20%" y="-20%" width="140%" height="140%">
                  <feGaussianBlur stdDeviation="4.4" />
                </filter>
                <marker id={`arr-rose-${uid}`} viewBox="0 0 8 8" refX="6.2" refY="4" markerWidth="4.2" markerHeight="4.2" orient="auto-start-reverse">
                  <path d="M 0 1 L 7 4 L 0 7 z" fill="var(--pa-rose)" />
                </marker>
                <marker id={`arr-vio-${uid}`} viewBox="0 0 8 8" refX="6.2" refY="4" markerWidth="4" markerHeight="4" orient="auto-start-reverse">
                  <path d="M 0 1 L 7 4 L 0 7 z" fill="var(--pa-violet)" />
                </marker>
                <marker id={`arr-ok-${uid}`} viewBox="0 0 8 8" refX="6.2" refY="4" markerWidth="3.6" markerHeight="3.6" orient="auto-start-reverse">
                  <path d="M 0 1 L 7 4 L 0 7 z" fill="var(--pa-pass-ok)" />
                </marker>
                <marker id={`arr-inc-${uid}`} viewBox="0 0 8 8" refX="6.2" refY="4" markerWidth="3.4" markerHeight="3.4" orient="auto-start-reverse">
                  <path d="M 0 1 L 7 4 L 0 7 z" fill="var(--pa-pass-inc)" />
                </marker>
              </defs>

              <FullPitchLines thirds={mapKind === "position" || mapKind === "heat"} />

              {/* ---- HEAT MAP ---- */}
              {mapKind === "heat" && heatGrid.max > 0 && (
                <g clipPath={`url(#clip-${uid})`} filter={`url(#blur-${uid})`}>
                  {heatGrid.vals.map((v, idx) => {
                    if (v <= 0) return null;
                    const norm = v / heatGrid.max;
                    const gx = idx % heatGrid.cols;
                    const gy = Math.floor(idx / heatGrid.cols);
                    const fx = (gx + 0.5) / heatGrid.cols;
                    const fy = (gy + 0.5) / heatGrid.rows;
                    const [cx, cy] = toFull(fx, fy);
                    const fill = norm > 0.72 ? "var(--pa-indigo)" : norm > 0.42 ? "var(--pa-rose)" : "var(--pa-violet)";
                    return <circle key={idx} cx={cx} cy={cy} r={6.8 + norm * 4.5} fill={fill} fillOpacity={0.14 + norm * 0.72} />;
                  })}
                </g>
              )}

              {/* ---- TOUCH MAP ---- */}
              {mapKind === "touch" && (
                <g>
                  {showOtherTouches &&
                    shownOtherTouches.map((t, idx) => {
                      const [cx, cy] = toFull(t.x, t.y);
                      return (
                        <circle
                          key={`o${idx}`}
                          cx={cx}
                          cy={cy}
                          r={1.15}
                          fill="var(--pa-violet)"
                          fillOpacity={0.62}
                          stroke="var(--pa-pitch-bg)"
                          strokeWidth={0.22}
                          className="pa-dot-interactive"
                          onMouseMove={(e) => tip.show(e, <><strong>Touch</strong><span>Depth {Math.round(t.x * 100)}% along pitch</span></>)}
                          onMouseLeave={tip.hide}
                        />
                      );
                    })}
                  {showBoxTouches &&
                    boxTouches.map((t, idx) => {
                      const [cx, cy] = toFull(t.x, t.y);
                      return (
                        <circle
                          key={`b${idx}`}
                          cx={cx}
                          cy={cy}
                          r={1.55}
                          fill="var(--pa-rose)"
                          fillOpacity={0.9}
                          stroke="var(--pa-pitch-bg)"
                          strokeWidth={0.28}
                          className="pa-dot-interactive"
                          onMouseMove={(e) => tip.show(e, <><strong>Touch in Opp. Box</strong><span>Danger zone touch ({Math.round(t.x * 100)}% depth)</span></>)}
                          onMouseLeave={tip.hide}
                        />
                      );
                    })}
                </g>
              )}

              {/* ---- CHANCES CREATED ---- */}
              {mapKind === "chances" && (
                <g>
                  {fChances.map((c, idx) => {
                    if (c.assist && !showAssists) return null;
                    if (!c.assist && !showKeyPasses) return null;
                    const [x0, y0] = toFull(c.x0, c.y0);
                    const [x1, y1] = toFull(c.x1, c.y1);
                    const col = c.assist ? "var(--pa-rose)" : "var(--pa-violet)";
                    const r = 1.0 + Math.sqrt(Math.max(0.02, c.xg)) * 2.5;
                    return (
                      <g
                        key={idx}
                        className="pa-dot-interactive"
                        onMouseMove={(e) =>
                          tip.show(
                            e,
                            <>
                              <strong>
                                {c.assist ? "Assist" : "Key Pass"} · {c.xg.toFixed(2)} xA
                              </strong>
                              <span>
                                {c.minute}' vs {c.opponent} ({c.date_short})
                              </span>
                              {c.shooter && <span className="muted">Shot by {c.shooter}</span>}
                            </>,
                          )
                        }
                        onMouseLeave={tip.hide}
                      >
                        <line
                          x1={x0}
                          y1={y0}
                          x2={x1}
                          y2={y1}
                          stroke={col}
                          strokeWidth={c.assist ? 0.72 : 0.52}
                          strokeOpacity={c.assist ? 0.92 : 0.65}
                          markerEnd={c.assist ? `url(#arr-rose-${uid})` : `url(#arr-vio-${uid})`}
                        />
                        <circle cx={x0} cy={y0} r={0.8} fill={col} />
                        <circle cx={x1} cy={y1} r={r} fill={c.assist ? col : "none"} fillOpacity={0.35} stroke={col} strokeWidth={0.45} />
                      </g>
                    );
                  })}
                </g>
              )}

              {/* ---- PASS MAP ---- */}
              {mapKind === "pass" && (
                <g>
                  {showPassInc &&
                    shownIncPasses.map((p, idx) => {
                      const [x0, y0] = toFull(p.x0, p.y0);
                      const [x1, y1] = toFull(p.x1, p.y1);
                      return (
                        <line
                          key={`i${idx}`}
                          x1={x0}
                          y1={y0}
                          x2={x1}
                          y2={y1}
                          stroke="var(--pa-pass-inc)"
                          strokeWidth={0.38}
                          strokeDasharray="1.2 1.1"
                          strokeOpacity={0.5}
                          markerEnd={`url(#arr-inc-${uid})`}
                          className="pa-dot-interactive"
                          onMouseMove={(e) =>
                            tip.show(e, <><strong>Incomplete Pass</strong><span>{p.minute}' vs {p.opponent} ({p.date_short})</span></>)
                          }
                          onMouseLeave={tip.hide}
                        />
                      );
                    })}
                  {showPassComp &&
                    shownStdPasses.map((p, idx) => {
                      const [x0, y0] = toFull(p.x0, p.y0);
                      const [x1, y1] = toFull(p.x1, p.y1);
                      return (
                        <line
                          key={`c${idx}`}
                          x1={x0}
                          y1={y0}
                          x2={x1}
                          y2={y1}
                          stroke="var(--pa-pass-ok)"
                          strokeWidth={0.44}
                          strokeOpacity={0.55}
                          markerEnd={`url(#arr-ok-${uid})`}
                          className="pa-dot-interactive"
                          onMouseMove={(e) =>
                            tip.show(e, <><strong>Completed Pass</strong><span>{p.minute}' vs {p.opponent} ({p.date_short})</span></>)
                          }
                          onMouseLeave={tip.hide}
                        />
                      );
                    })}
                  {showPassProg &&
                    progPasses.map((p, idx) => {
                      const [x0, y0] = toFull(p.x0, p.y0);
                      const [x1, y1] = toFull(p.x1, p.y1);
                      return (
                        <line
                          key={`p${idx}`}
                          x1={x0}
                          y1={y0}
                          x2={x1}
                          y2={y1}
                          stroke="var(--pa-rose)"
                          strokeWidth={0.62}
                          strokeOpacity={0.88}
                          markerEnd={`url(#arr-rose-${uid})`}
                          className="pa-dot-interactive"
                          onMouseMove={(e) =>
                            tip.show(
                              e,
                              <>
                                <strong>{p.assist ? "Assist" : p.key_pass ? "Key Pass" : "Progressive Pass"}</strong>
                                <span>
                                  {p.minute}' vs {p.opponent} ({p.date_short})
                                </span>
                              </>,
                            )
                          }
                          onMouseLeave={tip.hide}
                        />
                      );
                    })}
                </g>
              )}

              {/* ---- POSITION MAP ---- */}
              {mapKind === "position" && (
                <g>
                  {showPosMatches &&
                    fPositions.map((mp, idx) => {
                      const [cx, cy] = toFull(mp.avg_in[0], mp.avg_in[1]);
                      return (
                        <circle
                          key={idx}
                          cx={cx}
                          cy={cy}
                          r={2.1}
                          fill="var(--pa-violet)"
                          fillOpacity={0.35}
                          stroke="var(--pa-violet)"
                          strokeWidth={0.4}
                          className="pa-dot-interactive"
                          onMouseMove={(e) =>
                            tip.show(
                              e,
                              <>
                                <strong>
                                  {mp.pos} · vs {mp.opponent} ({mp.date_short})
                                </strong>
                                <span>
                                  {mp.minutes}' · {(mp.distance / 1000).toFixed(1)} km · {mp.sprints} sprints
                                </span>
                              </>,
                            )
                          }
                          onMouseLeave={tip.hide}
                        />
                      );
                    })}
                  {showPosIn && showPosOut && avgPos.inPos && avgPos.outPos && (
                    <line
                      x1={toFull(avgPos.outPos[0], avgPos.outPos[1])[0]}
                      y1={toFull(avgPos.outPos[0], avgPos.outPos[1])[1]}
                      x2={toFull(avgPos.inPos[0], avgPos.inPos[1])[0]}
                      y2={toFull(avgPos.inPos[0], avgPos.inPos[1])[1]}
                      stroke="var(--pa-ink-soft)"
                      strokeWidth={0.55}
                      strokeDasharray="1.4 1.1"
                      markerEnd={`url(#arr-rose-${uid})`}
                    />
                  )}
                  {showPosOut && avgPos.outPos && (() => {
                    const [cx, cy] = toFull(avgPos.outPos[0], avgPos.outPos[1]);
                    return (
                      <g
                        className="pa-dot-interactive"
                        onMouseMove={(e) =>
                          tip.show(
                            e,
                            <>
                              <strong>Avg Position · Out of Possession</strong>
                              <span>Depth {Math.round(avgPos.outPos![0] * 100)}% along pitch</span>
                            </>,
                          )
                        }
                        onMouseLeave={tip.hide}
                      >
                        <circle cx={cx} cy={cy} r={3.6} fill="var(--pa-indigo)" stroke="var(--pa-pitch-bg)" strokeWidth={0.65} />
                        <text x={cx} y={cy + 1.0} textAnchor="middle" fill="#fff" fontSize={2.4} fontWeight={800}>
                          OOP
                        </text>
                      </g>
                    );
                  })()}
                  {showPosIn && avgPos.inPos && (() => {
                    const [cx, cy] = toFull(avgPos.inPos[0], avgPos.inPos[1]);
                    return (
                      <g
                        className="pa-dot-interactive"
                        onMouseMove={(e) =>
                          tip.show(
                            e,
                            <>
                              <strong>Avg Position · In Possession ({avgPos.primary})</strong>
                              <span>Depth {Math.round(avgPos.inPos![0] * 100)}% along pitch</span>
                            </>,
                          )
                        }
                        onMouseLeave={tip.hide}
                      >
                        <circle cx={cx} cy={cy} r={4.3} fill="var(--pa-rose)" stroke="var(--pa-pitch-bg)" strokeWidth={0.7} />
                        <text x={cx} y={cy + 1.1} textAnchor="middle" fill="#fff" fontSize={2.7} fontWeight={800}>
                          {avgPos.primary}
                        </text>
                      </g>
                    );
                  })()}
                </g>
              )}

              {/* Subtle pitch annotations */}
              <text x={2} y={103.3} className="pa-pitch-dir">
                ↑ Attacking
              </text>
              <text x={66.5} y={103.3} textAnchor="end" className="pa-pitch-watermark">
                Touchlines Analyst
              </text>
            </svg>
          )}

          {!hasMapData && (
            <div className="pa-pitch-empty">
              <span>
                {data.analysed_matches === 0
                  ? "No analysed match events recorded yet for this player."
                  : `No ${activeOpt.label.toLowerCase()} events for the current filter.`}
              </span>
            </div>
          )}
        </div>

        {/* Right Controls Column */}
        <div className="pa-controls">
          <select
            className="pa-select"
            aria-label="Filter by competition"
            value={compFilter}
            onChange={(e) => {
              setCompFilter(e.target.value);
              setMatchFilter("all");
            }}
          >
            <option value="all">All competitions</option>
            {compOptions.map((c) => (
              <option key={c.id} value={String(c.id)}>
                {c.name}
              </option>
            ))}
          </select>

          <select
            className="pa-select"
            aria-label="Filter by match"
            value={matchFilter}
            onChange={(e) => setMatchFilter(e.target.value)}
          >
            <option value="all">All</option>
            {matchOptions.map((m) => (
              <option key={`${m.season}-${m.fixture_id}`} value={String(m.fixture_id)}>
                {m.label}
              </option>
            ))}
          </select>

          {/* Map-specific checkboxes & scale legend */}
          {mapKind === "xg" && (
            <>
              <div className="pa-checks">
                <label className="pa-check">
                  <input type="checkbox" checked={showGoals} onChange={(e) => setShowGoals(e.target.checked)} />
                  <span className="pa-swatch-dot" style={{ background: "var(--pa-rose)" }} />
                  <span>Goals ({goalCount})</span>
                </label>
                <label className="pa-check">
                  <input type="checkbox" checked={showShots} onChange={(e) => setShowShots(e.target.checked)} />
                  <span className="pa-swatch-dot" style={{ background: "transparent", borderColor: "var(--pa-rose)" }} />
                  <span>Shots ({shotCount})</span>
                </label>
              </div>
              <div className="pa-scale">
                <span className="pa-scale-label">
                  Low
                  <br />
                  xG
                </span>
                <span className="pa-scale-dots" aria-hidden>
                  {[3, 5, 7, 9, 12, 15].map((d) => (
                    <i key={d} style={{ width: d, height: d }} />
                  ))}
                </span>
                <span className="pa-scale-label">
                  High
                  <br />
                  xG
                </span>
              </div>
            </>
          )}

          {mapKind === "chances" && (
            <>
              <div className="pa-checks">
                <label className="pa-check">
                  <input type="checkbox" checked={showAssists} onChange={(e) => setShowAssists(e.target.checked)} />
                  <span className="pa-swatch-dot" style={{ background: "var(--pa-rose)" }} />
                  <span>Assists ({assistChances.length})</span>
                </label>
                <label className="pa-check">
                  <input type="checkbox" checked={showKeyPasses} onChange={(e) => setShowKeyPasses(e.target.checked)} />
                  <span className="pa-swatch-dot" style={{ background: "transparent", borderColor: "var(--pa-violet)" }} />
                  <span>Key Passes ({keyOnlyChances.length})</span>
                </label>
              </div>
              <div className="pa-scale">
                <span className="pa-scale-label">
                  Low
                  <br />
                  xA
                </span>
                <span className="pa-scale-dots" aria-hidden>
                  {[4, 6, 8, 11, 14].map((d) => (
                    <i key={d} style={{ width: d, height: d }} />
                  ))}
                </span>
                <span className="pa-scale-label">
                  High
                  <br />
                  xA
                </span>
              </div>
            </>
          )}

          {mapKind === "touch" && (
            <div className="pa-checks">
              <label className="pa-check">
                <input type="checkbox" checked={showBoxTouches} onChange={(e) => setShowBoxTouches(e.target.checked)} />
                <span className="pa-swatch-dot" style={{ background: "var(--pa-rose)" }} />
                <span>In Opp. Box ({boxTouches.length})</span>
              </label>
              <label className="pa-check">
                <input type="checkbox" checked={showOtherTouches} onChange={(e) => setShowOtherTouches(e.target.checked)} />
                <span className="pa-swatch-dot" style={{ background: "var(--pa-violet)" }} />
                <span>Outside Box ({otherTouches.length})</span>
              </label>
            </div>
          )}

          {mapKind === "heat" && (
            <>
              <div className="pa-seg-small" role="group" aria-label="Possession phase">
                {(
                  [
                    ["all", "All"],
                    ["in", "In Poss."],
                    ["out", "Out of Poss."],
                  ] as const
                ).map(([k, lbl]) => (
                  <button key={k} type="button" className={heatMode === k ? "active" : ""} onClick={() => setHeatMode(k)}>
                    {lbl}
                  </button>
                ))}
              </div>
              <div className="pa-scale">
                <span>Low</span>
                <span className="pa-heat-bar" aria-hidden />
                <span>High</span>
              </div>
            </>
          )}

          {mapKind === "pass" && (
            <div className="pa-checks">
              <label className="pa-check">
                <input type="checkbox" checked={showPassProg} onChange={(e) => setShowPassProg(e.target.checked)} />
                <span className="pa-swatch-line" style={{ background: "var(--pa-rose)" }} />
                <span>Progressive ({progPasses.length})</span>
              </label>
              <label className="pa-check">
                <input type="checkbox" checked={showPassComp} onChange={(e) => setShowPassComp(e.target.checked)} />
                <span className="pa-swatch-line" style={{ background: "var(--pa-pass-ok)" }} />
                <span>Completed ({stdCompPasses.length})</span>
              </label>
              <label className="pa-check">
                <input type="checkbox" checked={showPassInc} onChange={(e) => setShowPassInc(e.target.checked)} />
                <span className="pa-swatch-line dashed" />
                <span>Incomplete ({incPasses.length})</span>
              </label>
            </div>
          )}

          {mapKind === "position" && (
            <div className="pa-checks">
              <label className="pa-check">
                <input type="checkbox" checked={showPosIn} onChange={(e) => setShowPosIn(e.target.checked)} />
                <span className="pa-swatch-dot" style={{ background: "var(--pa-rose)" }} />
                <span>In Possession Avg</span>
              </label>
              <label className="pa-check">
                <input type="checkbox" checked={showPosOut} onChange={(e) => setShowPosOut(e.target.checked)} />
                <span className="pa-swatch-dot" style={{ background: "var(--pa-indigo)" }} />
                <span>Out of Poss. Avg</span>
              </label>
              <label className="pa-check">
                <input type="checkbox" checked={showPosMatches} onChange={(e) => setShowPosMatches(e.target.checked)} />
                <span className="pa-swatch-dot" style={{ background: "var(--pa-violet)" }} />
                <span>Match Avgs ({fPositions.length})</span>
              </label>
            </div>
          )}

          {/* 2x2 KPI Stat Cards */}
          <div className="pa-kpis">
            {kpis.map(([val, lbl]) => (
              <div className="pa-kpi" key={lbl}>
                <strong>{val}</strong>
                <span>{lbl}</span>
              </div>
            ))}
          </div>
        </div>
      </div>

      {tip.node}
    </section>
  );
}

// ============================================================
// Right Card: Opta-Style 9-Wedge Polar Area Player Radars
// ============================================================

function wedgePath(cx: number, cy: number, r0: number, r1: number, startDeg: number, endDeg: number): string {
  const rad = (d: number) => (d * Math.PI) / 180;
  const x0 = cx + r0 * Math.cos(rad(startDeg));
  const y0 = cy + r0 * Math.sin(rad(startDeg));
  const x1 = cx + r1 * Math.cos(rad(startDeg));
  const y1 = cy + r1 * Math.sin(rad(startDeg));
  const x2 = cx + r1 * Math.cos(rad(endDeg));
  const y2 = cy + r1 * Math.sin(rad(endDeg));
  const x3 = cx + r0 * Math.cos(rad(endDeg));
  const y3 = cy + r0 * Math.sin(rad(endDeg));
  const large = endDeg - startDeg > 180 ? 1 : 0;
  return `M ${x0.toFixed(2)} ${y0.toFixed(2)} L ${x1.toFixed(2)} ${y1.toFixed(2)} A ${r1.toFixed(2)} ${r1.toFixed(2)} 0 ${large} 1 ${x2.toFixed(2)} ${y2.toFixed(2)} L ${x3.toFixed(2)} ${y3.toFixed(2)} A ${r0.toFixed(2)} ${r0.toFixed(2)} 0 ${large} 0 ${x0.toFixed(2)} ${y0.toFixed(2)} Z`;
}

function groupFill(group: number): string {
  if (group === 0) return "var(--pa-indigo)";
  if (group === 1) return "var(--pa-violet)";
  return "var(--pa-pink)";
}

function PlayerRadarsCard({ data }: { data: PlayerAnalysisView }) {
  const tip = useHoverTip();
  const [mode, setMode] = useState<"player" | "compare">("player");
  const [pageIdx, setPageIdx] = useState(0);
  const [showExplainer, setShowExplainer] = useState(false);
  const [hoveredIdx, setHoveredIdx] = useState<number | null>(null);

  // Compare state
  const [compareId, setCompareId] = useState<number | null>(null);
  const [compareData, setCompareData] = useState<CompareRadarView | null>(null);
  const [compareBusy, setCompareBusy] = useState(false);
  const [searchText, setSearchText] = useState("");
  const [searchResults, setSearchResults] = useState<CompareCandidate[] | null>(null);
  const searchSeqRef = useRef(0);

  useEffect(() => {
    searchSeqRef.current += 1;
    setPageIdx(0);
    setMode("player");
    setCompareId(data.compare_candidates[0]?.id ?? null);
    setCompareData(null);
    setSearchText("");
    setSearchResults(null);
  }, [data.player_id, data.compare_candidates]);

  useEffect(() => {
    if (mode !== "compare" || compareId === null) return;
    let live = true;
    setCompareBusy(true);
    anApi
      .playerRadarCompare(data.player_id, compareId)
      .then((res) => live && setCompareData(res))
      .catch(() => live && setCompareData(null))
      .finally(() => live && setCompareBusy(false));
    return () => {
      live = false;
    };
  }, [mode, compareId, data.player_id]);

  useEffect(() => () => { searchSeqRef.current += 1; }, []);

  const runSearch = async () => {
    const seq = ++searchSeqRef.current;
    const q = searchText.trim();
    if (!q) {
      setSearchResults(null);
      return;
    }
    try {
      const res = await recruitApi.searchPage({
        name: q,
        free_agents: false,
        listed_only: false,
        shortlist: false,
        include_own: true,
        paging: { page: 0, per_page: 10, sort: "ability", asc: false },
      });
      if (seq !== searchSeqRef.current) return;
      setSearchResults(
        res.rows
          .filter((r) => r.player.id !== data.player_id)
          .map((r) => ({
            id: r.player.id,
            name: r.player.name,
            position: r.player.position,
            club: r.player.club ?? "Free agent",
            club_code: "",
            kit: null,
            apps: 0,
            minutes: 0,
          })),
      );
    } catch {
      if (seq !== searchSeqRef.current) return;
      setSearchResults([]);
    }
  };

  const pages = data.radar_pages;
  const page: RadarPage | undefined = pages[pageIdx] ?? pages[0];
  const cmpPage: RadarPage | undefined = mode === "compare" && compareData ? compareData.radar_pages[pageIdx] : undefined;

  const n = page?.metrics.length ?? 9;
  const step = 360 / Math.max(1, n);
  const cx = 160;
  const cy = 160;
  const r0 = 16;
  const R = 84;
  const rLabel = r0 + R + 13;
  const rBadge = r0 + R + 33;

  // Build stepped polar outline path for Compare player B (hook runs unconditionally).
  const compareArcPaths = useMemo(() => {
    if (!cmpPage) return null;
    const rad = (d: number) => (d * Math.PI) / 180;
    const parts: string[] = [];
    const dots: { x: number; y: number; pct: number }[] = [];
    cmpPage.metrics.forEach((m, i) => {
      const a0 = -90 + i * step + 1.5;
      const a1 = -90 + (i + 1) * step - 1.5;
      const amid = (a0 + a1) / 2;
      const r = r0 + Math.max(3, (m.percentile / 100) * R);
      const sx = cx + r * Math.cos(rad(a0));
      const sy = cy + r * Math.sin(rad(a0));
      const ex = cx + r * Math.cos(rad(a1));
      const ey = cy + r * Math.sin(rad(a1));
      parts.push(`M ${sx.toFixed(2)} ${sy.toFixed(2)} A ${r.toFixed(2)} ${r.toFixed(2)} 0 0 1 ${ex.toFixed(2)} ${ey.toFixed(2)}`);
      dots.push({ x: cx + r * Math.cos(rad(amid)), y: cy + r * Math.sin(rad(amid)), pct: m.percentile });
    });
    return { parts, dots };
  }, [cmpPage, step]);

  if (!page) return null;

  const metricTooltip = (m: RadarMetric, b?: RadarMetric) => (
    <>
      <strong>{m.full_label}</strong>
      <div>
        {data.player_name}: <strong>{m.percentile}th</strong> pct · {m.display_value}
      </div>
      <span className="muted">{m.raw_detail}</span>
      {b && compareData && (
        <div style={{ marginTop: 4, borderTop: "1px solid var(--border)", paddingTop: 4 }}>
          {compareData.player_name}: <strong>{b.percentile}th</strong> pct · {b.display_value}
        </div>
      )}
    </>
  );

  const candidates = searchResults ?? data.compare_candidates;

  return (
    <section className="pa-card">
      <header className="pa-band-head">
        <h3>PLAYER RADARS</h3>
        <span className="muted small">
          {pageIdx + 1} / {pages.length}
        </span>
      </header>

      <div className="pa-radar-body">
        <div className="pa-mode-pill" role="tablist" aria-label="Radar mode">
          <button type="button" role="tab" aria-selected={mode === "player"} className={mode === "player" ? "active" : ""} onClick={() => setMode("player")}>
            PLAYER
          </button>
          <button type="button" role="tab" aria-selected={mode === "compare"} className={mode === "compare" ? "active" : ""} onClick={() => setMode("compare")}>
            COMPARE
          </button>
        </div>

        {/* Player identity / Comparison header */}
        <div className="pa-radar-player">
          {data.club_kit && (
            <Crest
              club={data.club_id ?? undefined}
              seed={data.club_kit.crest}
              primary={data.club_kit.primary}
              secondary={data.club_kit.secondary}
              code={data.club_kit.code}
              size={22}
              title={data.club_name}
            />
          )}
          <span className="pa-radar-player-name">{data.player_name}</span>
          {mode === "compare" && compareData && (
            <>
              <span className="pa-radar-vs">vs</span>
              {compareData.club_kit && (
                <Crest
                  seed={compareData.club_kit.crest}
                  primary={compareData.club_kit.primary}
                  secondary={compareData.club_kit.secondary}
                  code={compareData.club_kit.code}
                  size={20}
                  title={compareData.club_name}
                />
              )}
              <span className="pa-radar-player-name" style={{ color: "var(--pa-compare)" }}>
                {compareData.player_name}
              </span>
            </>
          )}
        </div>

        {mode === "compare" && (
          <div className="pa-compare-picker">
            <form
              className="pa-compare-search"
              onSubmit={(e) => {
                e.preventDefault();
                runSearch();
              }}
            >
              <input
                type="search"
                placeholder="Search any player to compare…"
                value={searchText}
                onChange={(e) => {
                  setSearchText(e.target.value);
                  if (!e.target.value.trim()) {
                    searchSeqRef.current += 1;
                    setSearchResults(null);
                  }
                }}
              />
              <button type="submit" className="secondary small">
                Find
              </button>
            </form>
            <div className="pa-compare-list">
              {candidates.slice(0, 12).map((c) => (
                <button
                  key={c.id}
                  type="button"
                  className={`pa-cand-btn ${compareId === c.id ? "active" : ""}`}
                  onClick={() => setCompareId(c.id)}
                >
                  <span>{c.name}</span>
                  <span style={{ opacity: 0.7 }}>{c.club_code || c.position}</span>
                </button>
              ))}
              {candidates.length === 0 && <span className="muted small">No matching players found.</span>}
            </div>
          </div>
        )}

        {/* Polar Area / Pizza SVG */}
        <svg viewBox="0 0 320 320" className="pa-radar-svg" role="img" aria-label={`${data.player_name} ${page.title} radar`}>
          {/* Subtle guide rings */}
          {[25, 50, 75, 100].map((p) => (
            <circle key={p} cx={cx} cy={cy} r={r0 + (p / 100) * R} fill="none" stroke="var(--pa-ring)" strokeWidth={p === 50 ? 0.9 : 0.6} />
          ))}

          {/* 9 Wedges */}
          {page.metrics.map((m, i) => {
            const startDeg = -90 + i * step;
            const endDeg = startDeg + step;
            const midDeg = startDeg + step / 2;
            const rad = (midDeg * Math.PI) / 180;
            const rOuter = r0 + Math.max(3, (m.percentile / 100) * R);
            const lx = cx + rLabel * Math.cos(rad);
            const ly = cy + rLabel * Math.sin(rad);
            const bx = cx + rBadge * Math.cos(rad);
            const by = cy + rBadge * Math.sin(rad);
            // Tangential rotation, flipped upright on bottom arc so every label reads cleanly
            let rot = midDeg + 90;
            const normMid = ((midDeg % 360) + 360) % 360;
            if (normMid > 20 && normMid < 160) rot += 180;
            const cmpMetric = cmpPage?.metrics[i];
            const isHot = hoveredIdx === i;

            return (
              <g
                key={m.key}
                onMouseEnter={() => setHoveredIdx(i)}
                onMouseMove={(e) => tip.show(e, metricTooltip(m, cmpMetric))}
                onMouseLeave={() => {
                  setHoveredIdx(null);
                  tip.hide();
                }}
              >
                {/* Invisible hit wedge up to outer ring for effortless hovering */}
                <path d={wedgePath(cx, cy, r0, r0 + R + 44, startDeg, endDeg)} fill="transparent" style={{ cursor: "pointer" }} />
                {/* Active percentile wedge */}
                <path
                  d={wedgePath(cx, cy, r0, rOuter, startDeg, endDeg)}
                  fill={groupFill(m.group)}
                  fillOpacity={mode === "compare" ? (isHot ? 0.85 : 0.62) : isHot ? 1 : 0.92}
                  stroke="var(--pa-card-bg)"
                  strokeWidth={1.6}
                  className="pa-radar-wedge"
                />
                {/* Tangential ring label */}
                <text
                  x={lx}
                  y={ly}
                  textAnchor="middle"
                  dominantBaseline="central"
                  transform={`rotate(${rot.toFixed(1)} ${lx.toFixed(1)} ${ly.toFixed(1)})`}
                  className="pa-radar-ring-label"
                >
                  {m.label}
                </text>
                {/* Circular percentile badge */}
                <circle
                  cx={bx}
                  cy={by}
                  r={11.5}
                  fill="var(--pa-badge-bg)"
                  stroke={isHot ? groupFill(m.group) : "transparent"}
                  strokeWidth={1.6}
                />
                <text x={bx} y={by + 0.5} textAnchor="middle" dominantBaseline="central" className="pa-radar-badge-text">
                  {m.percentile}
                </text>
              </g>
            );
          })}

          {/* Compare Player B stepped arc overlay */}
          {mode === "compare" && compareArcPaths && (
            <g pointerEvents="none">
              {compareArcPaths.parts.map((d, i) => (
                <path key={i} d={d} fill="none" stroke="var(--pa-compare)" strokeWidth={2.6} strokeLinecap="round" />
              ))}
              {compareArcPaths.dots.map((pt, i) => (
                <circle key={i} cx={pt.x} cy={pt.y} r={3.4} fill="var(--pa-compare)" stroke="var(--pa-card-bg)" strokeWidth={1.4} />
              ))}
            </g>
          )}

          {/* Crisp inner donut hole */}
          <circle cx={cx} cy={cy} r={r0} fill="var(--pa-card-bg)" />
        </svg>

        {/* Active preset title + 3 color group legend */}
        <div className="pa-radar-page-title">{page.title}</div>
        <div className="pa-radar-legend">
          {page.groups.map((g, gi) => (
            <span key={g}>
              <i style={{ background: groupFill(gi) }} />
              {g}
            </span>
          ))}
        </div>

        {/* 6 Pagination Dots + prev/next arrows */}
        <div className="pa-radar-pager">
          <button
            type="button"
            className="pa-pager-arrow"
            aria-label="Previous radar"
            onClick={() => setPageIdx((i) => (i - 1 + pages.length) % pages.length)}
          >
            ‹
          </button>
          <div className="pa-dots" role="tablist" aria-label="Radar categories">
            {pages.map((pg, i) => (
              <button
                key={pg.id}
                type="button"
                role="tab"
                aria-selected={i === pageIdx}
                aria-label={pg.title}
                data-tip={pg.title}
                className={`pa-dot ${i === pageIdx ? "active" : ""}`}
                onClick={() => setPageIdx(i)}
              />
            ))}
          </div>
          <button
            type="button"
            className="pa-pager-arrow"
            aria-label="Next radar"
            onClick={() => setPageIdx((i) => (i + 1) % pages.length)}
          >
            ›
          </button>
        </div>

        {/* Compare breakdown rows */}
        {mode === "compare" && (
          compareBusy ? (
            <p className="muted small">Computing comparison percentiles…</p>
          ) : cmpPage && compareData ? (
            <div className="pa-compare-rows">
              {page.metrics.map((m, i) => {
                const b = cmpPage.metrics[i];
                if (!b) return null;
                const aWins = m.percentile > b.percentile;
                const bWins = b.percentile > m.percentile;
                return (
                  <div className="pa-cmp-row" key={m.key}>
                    <span className={`pa-cmp-num ${aWins ? "win-a" : ""}`} data-tip={`${data.player_name}: ${m.display_value}`}>
                      {m.percentile}
                    </span>
                    <span className="pa-cmp-mid">{m.label}</span>
                    <span className={`pa-cmp-num ${bWins ? "win-b" : ""}`} data-tip={`${compareData.player_name}: ${b.display_value}`}>
                      {b.percentile}
                    </span>
                  </div>
                );
              })}
            </div>
          ) : null
        )}

        {/* Footnote + Full explainer toggle */}
        <footer className="pa-radar-foot">
          {data.radar_footnote}
          <button type="button" className="pa-explainer-btn" onClick={() => setShowExplainer((v) => !v)}>
            {showExplainer ? "Hide explainer" : "Full explainer"}
          </button>
          {showExplainer && <div className="pa-explainer-box">{data.radar_explainer}</div>}
        </footer>
      </div>

      {tip.node}
    </section>
  );
}

// ============================================================
// Exported Analysis Tab View
// ============================================================

export default function PlayerAnalysisPanel({
  data,
  initialFixture,
  onClearInitialFixture,
}: {
  data: PlayerAnalysisView;
  initialFixture?: number | null;
  onClearInitialFixture?: () => void;
}) {
  return (
    <div className="pa-root">
      <div className="pa-grid">
        <PitchMapCard data={data} initialFixture={initialFixture} onClearInitialFixture={onClearInitialFixture} />
        <PlayerRadarsCard data={data} />
      </div>
    </div>
  );
}
