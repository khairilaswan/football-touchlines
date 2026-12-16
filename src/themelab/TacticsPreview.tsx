import { useMemo, useState } from "react";
import {
  ASTON_VILLA_OPPONENT,
  INITIAL_SQUAD,
  STYLE_PRESETS,
  applyFormationChange,
  computeSynergies,
  computeTacticalMetrics,
  computeZoneCoverage,
  createInitialTacticSlots,
  getInitialBenchIds,
  quickPickBestXI,
  swapPlayerIntoSlot,
  type Duty,
  type FormationId,
  type InstructionState,
  type MentalityId,
  type StylePresetId,
  type TacticalPhase,
  type TacticSlotSnapshot,
} from "./tacticsPreviewData";
import TacticsInstructionsRail from "./TacticsInstructionsRail";
import TacticsPitchCanvas from "./TacticsPitchCanvas";
import TacticsSquadPanel from "./TacticsSquadPanel";
import "./tactics-preview.css";

type TacticsSection = "shape" | "set-pieces" | "opposition" | "match-plan";

const MENTALITIES: MentalityId[] = [
  "Very Defensive",
  "Defensive",
  "Cautious",
  "Balanced",
  "Positive",
  "Attacking",
];

const STYLES: StylePresetId[] = [
  "Direct Counter",
  "Gegenpress",
  "Control Possession",
  "Wing Play",
  "Vertical Tiki-Taka",
];

export default function TacticsPreview() {
  const [section, setSection] = useState<TacticsSection>("shape");
  const [tactics, setTactics] = useState<TacticSlotSnapshot[]>(() =>
    createInitialTacticSlots(),
  );
  const [activeSlotId, setActiveSlotId] = useState<number>(1);
  const [benchBySlot, setBenchBySlot] = useState<Record<number, string[]>>(() => {
    const initial = createInitialTacticSlots();
    return {
      1: getInitialBenchIds(initial[0].slots),
      2: getInitialBenchIds(initial[1].slots),
      3: getInitialBenchIds(initial[2].slots),
    };
  });

  const [phase, setPhase] = useState<TacticalPhase>("ip");
  const [selectedSlotIndex, setSelectedSlotIndex] = useState<number | null>(null);
  const [hoveredSlotIndex, setHoveredSlotIndex] = useState<number | null>(null);
  const [autoPick, setAutoPick] = useState(false);

  // Pitch overlays
  const [showZones, setShowZones] = useState(false);
  const [showOpponent, setShowOpponent] = useState(false);
  const [showCompare, setShowCompare] = useState(false);
  const [showMoves, setShowMoves] = useState(false);
  const [showLinks, setShowLinks] = useState(true);
  const [savedToast, setSavedToast] = useState<string | null>(null);

  // Set pieces & Match plan interactive states
  const [cornerRoutine, setCornerRoutine] = useState<"Near Post" | "Far Post" | "Short">("Near Post");
  const [markingScheme, setMarkingScheme] = useState<"Zonal + 2 Man" | "Strict Zonal" | "Man-to-Man">("Zonal + 2 Man");
  const [oppInstructions, setOppInstructions] = useState<Record<string, boolean>>({
    "Tight mark Ollie Watkins": true,
    "Force Bailey onto weaker foot": true,
    "Press Youri Tielemans aggressively": false,
    "Hard tackling on John McGinn": false,
  });
  const [matchRules, setMatchRules] = useState([
    { id: "r1", trigger: "Leading by 1+ after 75'", action: "Switch to Slot 1 (Direct Counter · Defensive) & Waste Time", enabled: true },
    { id: "r2", trigger: "Trailing after 60'", action: "Switch to Slot 2 (4-2-3-1 Gegenpress · Attacking) & Push Line High", enabled: true },
    { id: "r3", trigger: "Red card conceded", action: "Drop LCF to midfield pivot (4-4-1 Compact Block)", enabled: true },
    { id: "r4", trigger: "Wing-back condition < 72%", action: "Auto-suggest fresh WB sub (Barco / Gusto)", enabled: false },
  ]);

  const activeTactic =
    tactics.find((t) => t.id === activeSlotId) ?? tactics[0];
  const compareSlot =
    tactics.find((t) => t.id !== activeSlotId) ?? null;
  const activeBench = benchBySlot[activeSlotId] ?? [];

  const metrics = useMemo(
    () => computeTacticalMetrics(activeTactic, INITIAL_SQUAD),
    [activeTactic],
  );
  const synergies = useMemo(
    () => computeSynergies(activeTactic.slots, INITIAL_SQUAD),
    [activeTactic.slots],
  );
  const zones = useMemo(
    () => computeZoneCoverage(activeTactic, INITIAL_SQUAD, phase),
    [activeTactic, phase],
  );

  const patchActiveTactic = (updater: (cur: TacticSlotSnapshot) => TacticSlotSnapshot) => {
    setTactics((prev) =>
      prev.map((t) => (t.id === activeSlotId ? updater(t) : t)),
    );
  };

  const handleStyleChange = (nextStyle: StylePresetId) => {
    const preset = STYLE_PRESETS[nextStyle];
    patchActiveTactic((cur) => ({
      ...cur,
      style: nextStyle,
      mentality: preset.mentality,
      name: `${cur.formation} ${nextStyle}`,
      instructions: { ...preset.instructions },
    }));
  };

  const handleMentalityChange = (nextMentality: MentalityId) => {
    patchActiveTactic((cur) => ({ ...cur, mentality: nextMentality }));
  };

  const handleFormationChange = (nextFormation: FormationId) => {
    patchActiveTactic((cur) => applyFormationChange(cur, nextFormation));
    setSelectedSlotIndex(null);
  };

  const handlePatchInstructions = (patch: Partial<InstructionState>) => {
    patchActiveTactic((cur) => ({
      ...cur,
      instructions: { ...cur.instructions, ...patch },
    }));
  };

  const handleResetPhase = (targetPhase: TacticalPhase) => {
    if (targetPhase === "ip") {
      handlePatchInstructions({
        directness: 3,
        tempo: 3,
        width: 3,
        creativeFreedom: 3,
        timeWasting: "Less Often",
        buildUp: "Balanced",
        passReception: "Balanced",
        progressThrough: "Balanced",
        supportingRuns: "Balanced",
        finalThirdPatience: "Standard",
        dribbling: "Balanced",
        crossingStyle: "Mixed",
        shotsFromDistance: "Balanced",
      });
    } else if (targetPhase === "oop") {
      handlePatchInstructions({
        lineOfEngagement: 3,
        defensiveLine: 3,
        triggerPress: 3,
        pressingTrap: "Balanced",
        tackling: "Standard",
        preventShortGk: false,
        crossEngagement: "Balanced",
      });
    } else {
      handlePatchInstructions({
        onWin: "Balanced",
        onLoss: "Balanced",
        gkSpeed: "Standard",
        gkDistribution: "Mixed",
        gkTarget: "Anyone",
      });
    }
  };

  const handleUpdateSlotRole = (slotIndex: number, roleId: string, duty: Duty) => {
    patchActiveTactic((cur) => ({
      ...cur,
      slots: cur.slots.map((s) =>
        s.slotIndex === slotIndex ? { ...s, roleId, duty } : s,
      ),
    }));
  };

  const handleTogglePlayerInstruction = (slotIndex: number, instruction: string) => {
    patchActiveTactic((cur) => ({
      ...cur,
      slots: cur.slots.map((s) => {
        if (s.slotIndex !== slotIndex) return s;
        const exists = s.playerInstructions.includes(instruction);
        return {
          ...s,
          playerInstructions: exists
            ? s.playerInstructions.filter((x) => x !== instruction)
            : [...s.playerInstructions, instruction],
        };
      }),
    }));
  };

  const handleSwapPlayerToSlot = (targetSlotIndex: number, playerId: string) => {
    const res = swapPlayerIntoSlot(
      activeTactic.slots,
      activeBench,
      targetSlotIndex,
      playerId,
    );
    patchActiveTactic((cur) => ({ ...cur, slots: res.slots }));
    setBenchBySlot((prev) => ({ ...prev, [activeSlotId]: res.benchIds }));
  };

  const handleQuickPick = () => {
    const res = quickPickBestXI(activeTactic.slots, INITIAL_SQUAD);
    patchActiveTactic((cur) => ({ ...cur, slots: res.slots }));
    setBenchBySlot((prev) => ({ ...prev, [activeSlotId]: res.benchIds }));
    setSelectedSlotIndex(null);
  };

  const handleClearXI = () => {
    const allIds = INITIAL_SQUAD.map((p) => p.id);
    patchActiveTactic((cur) => ({
      ...cur,
      slots: cur.slots.map((s) => ({ ...s, playerId: null })),
    }));
    setBenchBySlot((prev) => ({ ...prev, [activeSlotId]: allIds.slice(0, 7) }));
    setSelectedSlotIndex(null);
  };

  const handleSave = () => {
    setSavedToast(`Saved "${activeTactic.name}" to Slot ${activeTactic.id}`);
    window.setTimeout(() => setSavedToast(null), 2600);
  };

  const strongSynergyCount = synergies.filter((s) => s.strength === "strong").length;

  return (
    <div className="tp-shell" data-screen="tactics-redesign-preview">
      {/* 1. Single Consolidated Tactics Sub-Nav (replaces 4 stacked duplicate bars) */}
      <div className="tp-subnav-bar">
        <nav className="tp-subnav-tabs" aria-label="Tactics sections">
          {(
            [
              ["shape", "Shape & Instructions"],
              ["set-pieces", "Set Pieces"],
              ["opposition", "Opposition"],
              ["match-plan", "Match Plan"],
            ] as [TacticsSection, string][]
          ).map(([id, label]) => (
            <button
              key={id}
              type="button"
              className={`tp-subnav-btn ${section === id ? "is-active" : ""}`}
              aria-current={section === id ? "page" : undefined}
              onClick={() => setSection(id)}
            >
              {label}
              {id === "shape" && metrics.mismatchCount > 0 && (
                <span className="tp-nav-count is-warn tp-mono" title={`${metrics.mismatchCount} role mismatches`}>
                  {metrics.mismatchCount}
                </span>
              )}
              {id === "match-plan" && (
                <span className="tp-nav-count tp-mono">
                  {matchRules.filter((r) => r.enabled).length}
                </span>
              )}
            </button>
          ))}
        </nav>

        {/* Next Match Context Strip */}
        <div className="tp-next-match">
          <span className="tp-next-label">Next Fixture</span>
          <span className="tp-sep" aria-hidden="true">·</span>
          <strong className="tp-next-opp">{ASTON_VILLA_OPPONENT.club} (A)</strong>
          <span className="tp-sep" aria-hidden="true">·</span>
          <span className="tp-mono tp-next-meta">6d · Expected {ASTON_VILLA_OPPONENT.formation}</span>
          {section === "shape" && (
            <button
              type="button"
              className={`tp-compare-quick ${showOpponent ? "is-active" : ""}`}
              aria-pressed={showOpponent}
              onClick={() => setShowOpponent((v) => !v)}
            >
              {showOpponent ? "Hide Villa overlay" : "Overlay on pitch"}
            </button>
          )}
        </div>
      </div>

      {/* 2. Neutral Dark Slate Tactic Strip (cleanly separated from green pitch grass) */}
      <div className="tp-tactic-strip" role="region" aria-label="Active tactic controls">
        <div className="tp-strip-left">
          {/* Tactic Slots */}
          <div className="tp-slot-tabs" role="tablist" aria-label="Saved tactic slots">
            {tactics.map((t) => (
              <button
                key={t.id}
                type="button"
                role="tab"
                aria-selected={t.id === activeSlotId}
                className={`tp-slot-btn ${t.id === activeSlotId ? "is-active" : ""}`}
                onClick={() => {
                  setActiveSlotId(t.id);
                  setSelectedSlotIndex(null);
                }}
              >
                <span className="tp-slot-idx tp-mono">{t.id}</span>
                <span className="tp-slot-name">{t.name}</span>
              </button>
            ))}
          </div>

          <div className="tp-strip-selects">
            <label className="tp-strip-field">
              <span>Style</span>
              <select
                aria-label="Tactical style"
                value={activeTactic.style}
                onChange={(e) => handleStyleChange(e.target.value as StylePresetId)}
              >
                {STYLES.map((st) => (
                  <option key={st} value={st}>
                    {st}
                  </option>
                ))}
              </select>
            </label>

            <label className="tp-strip-field">
              <span>Mentality</span>
              <select
                aria-label="Mentality"
                value={activeTactic.mentality}
                onChange={(e) => handleMentalityChange(e.target.value as MentalityId)}
              >
                {MENTALITIES.map((m) => (
                  <option key={m} value={m}>
                    {m}
                  </option>
                ))}
              </select>
            </label>

            <button type="button" className="tp-save-btn" onClick={handleSave}>
              Save
            </button>
          </div>
        </div>

        {/* Dynamic Health Meters */}
        <div className="tp-strip-metrics">
          <div className="tp-meter" data-testid="tactic-familiarity">
            <div className="tp-meter-top">
              <span>Familiarity</span>
              <strong className="tp-mono">{metrics.familiarity}%</strong>
            </div>
            <div className="tp-meter-track">
              <div
                className="tp-meter-fill is-good"
                style={{ width: `${metrics.familiarity}%` }}
              />
            </div>
          </div>

          <div className="tp-meter" data-testid="tactic-intensity">
            <div className="tp-meter-top">
              <span>Intensity</span>
              <strong className="tp-mono">{metrics.intensity}%</strong>
            </div>
            <div className="tp-meter-track">
              <div
                className={`tp-meter-fill ${metrics.intensity >= 75 ? "is-high" : "is-warn"}`}
                style={{ width: `${metrics.intensity}%` }}
              />
            </div>
          </div>

          <div className="tp-meter-divider" aria-hidden="true" />

          <div className="tp-strip-summary">
            <span className={`tp-summary-stat ${metrics.mismatchCount > 0 ? "is-warn" : "is-good"}`}>
              {metrics.mismatchCount > 0
                ? `${metrics.mismatchCount} out of role`
                : "All roles fit"}
            </span>
            <span className="tp-sep" aria-hidden="true">·</span>
            <span className="tp-summary-stat">
              {strongSynergyCount} strong {strongSynergyCount === 1 ? "link" : "links"}
            </span>
            <span className="tp-sep" aria-hidden="true">·</span>
            <span className="tp-summary-stat tp-mono">Avg fit {metrics.avgFit}%</span>
          </div>
        </div>
      </div>

      {savedToast && (
        <div className="tp-toast" role="status" aria-live="polite">
          {savedToast}
        </div>
      )}

      {/* 3. Main Workspace Content */}
      {section === "shape" && (
        <div className="tp-workstation">
          <TacticsInstructionsRail
            phase={phase}
            mentality={activeTactic.mentality}
            instructions={activeTactic.instructions}
            onPatch={handlePatchInstructions}
            onResetPhase={handleResetPhase}
          />

          <TacticsPitchCanvas
            tactic={activeTactic}
            compareSlot={compareSlot}
            squad={INITIAL_SQUAD}
            phase={phase}
            selectedSlotIndex={selectedSlotIndex}
            hoveredSlotIndex={hoveredSlotIndex}
            synergies={synergies}
            zones={zones}
            showZones={showZones}
            showOpponent={showOpponent}
            showCompare={showCompare}
            showMoves={showMoves}
            showLinks={showLinks}
            fluidity={metrics.fluidity}
            onChangePhase={(next) => {
              setPhase(next);
              if (next === "oop") setShowMoves(true);
            }}
            onChangeFormation={handleFormationChange}
            onToggleZones={() => setShowZones((v) => !v)}
            onToggleOpponent={() => setShowOpponent((v) => !v)}
            onToggleCompare={() => setShowCompare((v) => !v)}
            onToggleMoves={() => setShowMoves((v) => !v)}
            onToggleLinks={() => setShowLinks((v) => !v)}
            onSelectSlot={setSelectedSlotIndex}
            onHoverSlot={setHoveredSlotIndex}
            onUpdateSlotRole={handleUpdateSlotRole}
            onTogglePlayerInstruction={handleTogglePlayerInstruction}
            onDropPlayerOnSlot={handleSwapPlayerToSlot}
          />

          <TacticsSquadPanel
            slots={activeTactic.slots}
            benchIds={activeBench}
            squad={INITIAL_SQUAD}
            selectedSlotIndex={selectedSlotIndex}
            hoveredSlotIndex={hoveredSlotIndex}
            autoPick={autoPick}
            onToggleAutoPick={() => {
              setAutoPick((prev) => {
                const next = !prev;
                if (next) handleQuickPick();
                return next;
              });
            }}
            onQuickPick={handleQuickPick}
            onClearXI={handleClearXI}
            onSelectSlot={setSelectedSlotIndex}
            onSwapPlayerToSlot={handleSwapPlayerToSlot}
          />
        </div>
      )}

      {section === "set-pieces" && (
        <div className="tp-subview-grid">
          <section className="tp-sub-card">
            <h3>Attacking Corners</h3>
            <p className="tp-sub-desc">
              Primary delivery and target routines calibrated to your starting XI aerial height.
            </p>
            <div className="tp-choice-group" role="group" aria-label="Corner delivery target">
              {(["Near Post", "Far Post", "Short"] as const).map((r) => (
                <button
                  key={r}
                  type="button"
                  className={`tp-choice-btn ${cornerRoutine === r ? "is-selected" : ""}`}
                  aria-pressed={cornerRoutine === r}
                  onClick={() => setCornerRoutine(r)}
                >
                  {r}
                </button>
              ))}
            </div>
            <div className="tp-kv-list">
              <div className="tp-kv-row">
                <span>Left Corner Taker</span>
                <strong>#10 Cole Palmer (Left · Inswinger)</strong>
              </div>
              <div className="tp-kv-row">
                <span>Right Corner Taker</span>
                <strong>#24 Reece James (Right · Whipped)</strong>
              </div>
              <div className="tp-kv-row">
                <span>Primary Aerial Target</span>
                <strong>#5 Maxence Lacroix · #6 Levi Colwill</strong>
              </div>
              <div className="tp-kv-row">
                <span>Rest Defence (Stay Back)</span>
                <strong>#27 Malo Gusto · #25 Moisés Caicedo</strong>
              </div>
            </div>
          </section>

          <section className="tp-sub-card">
            <h3>Defensive Set Pieces</h3>
            <p className="tp-sub-desc">
              Protect the six-yard box against Aston Villa’s set-piece specialist routines.
            </p>
            <div className="tp-choice-group" role="group" aria-label="Defensive corner marking">
              {(["Zonal + 2 Man", "Strict Zonal", "Man-to-Man"] as const).map((m) => (
                <button
                  key={m}
                  type="button"
                  className={`tp-choice-btn ${markingScheme === m ? "is-selected" : ""}`}
                  aria-pressed={markingScheme === m}
                  onClick={() => setMarkingScheme(m)}
                >
                  {m}
                </button>
              ))}
            </div>
            <div className="tp-kv-list">
              <div className="tp-kv-row">
                <span>Six-Yard Zonal Line</span>
                <strong>Colwill · Lacroix · Anselmino</strong>
              </div>
              <div className="tp-kv-row">
                <span>Edge of Box Counter</span>
                <strong>Palmer · Welbeck</strong>
              </div>
              <div className="tp-kv-row">
                <span>Penalty Taker</span>
                <strong>#10 Cole Palmer (Composure 18)</strong>
              </div>
            </div>
          </section>
        </div>
      )}

      {section === "opposition" && (
        <div className="tp-subview-grid">
          <section className="tp-sub-card">
            <h3>Opposition Scout Brief · {ASTON_VILLA_OPPONENT.club}</h3>
            <p className="tp-sub-desc">
              {ASTON_VILLA_OPPONENT.fixture} · {ASTON_VILLA_OPPONENT.style} ({ASTON_VILLA_OPPONENT.formation})
            </p>
            <ul className="tp-threat-list">
              {ASTON_VILLA_OPPONENT.keyThreats.map((threat) => (
                <li key={threat}>{threat}</li>
              ))}
            </ul>
            <button
              type="button"
              className="tp-btn-primary-sm"
              onClick={() => {
                setShowOpponent(true);
                setSection("shape");
              }}
            >
              Inspect Villa 4-2-3-1 on Pitch
            </button>
          </section>

          <section className="tp-sub-card">
            <h3>Matchday Opposition Instructions</h3>
            <p className="tp-sub-desc">
              Targeted triggers applied automatically when Aston Villa build out from the back.
            </p>
            <div className="tp-rule-list">
              {Object.entries(oppInstructions).map(([label, enabled]) => (
                <button
                  key={label}
                  type="button"
                  className={`tp-rule-row ${enabled ? "is-enabled" : ""}`}
                  aria-pressed={enabled}
                  onClick={() =>
                    setOppInstructions((prev) => ({ ...prev, [label]: !prev[label] }))
                  }
                >
                  <span>{label}</span>
                  <strong className="tp-mono">{enabled ? "ACTIVE" : "OFF"}</strong>
                </button>
              ))}
            </div>
          </section>
        </div>
      )}

      {section === "match-plan" && (
        <div className="tp-subview-single">
          <section className="tp-sub-card">
            <h3>Conditional Match Plan Rules</h3>
            <p className="tp-sub-desc">
              Pre-configured tactical adjustments triggered by match state without pausing flow.
            </p>
            <div className="tp-rule-list">
              {matchRules.map((rule) => (
                <button
                  key={rule.id}
                  type="button"
                  className={`tp-rule-row ${rule.enabled ? "is-enabled" : ""}`}
                  aria-pressed={rule.enabled}
                  onClick={() =>
                    setMatchRules((prev) =>
                      prev.map((r) =>
                        r.id === rule.id ? { ...r, enabled: !r.enabled } : r,
                      ),
                    )
                  }
                >
                  <div className="tp-rule-copy">
                    <span className="tp-rule-trigger">{rule.trigger}</span>
                    <span className="tp-rule-action">{rule.action}</span>
                  </div>
                  <strong className="tp-mono">{rule.enabled ? "ENABLED" : "PAUSED"}</strong>
                </button>
              ))}
            </div>
          </section>
        </div>
      )}
    </div>
  );
}
