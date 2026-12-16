import { useState } from "react";
import {
  getActiveInstructionsCount,
  type InstructionState,
  type MentalityId,
  type TacticalPhase,
} from "./tacticsPreviewData";

interface TacticsInstructionsRailProps {
  phase: TacticalPhase;
  mentality: MentalityId;
  instructions: InstructionState;
  onPatch: (patch: Partial<InstructionState>) => void;
  onResetPhase: (phase: TacticalPhase) => void;
}

const DIRECTNESS_WORDS = ["Much Shorter", "Shorter", "Mixed", "More Direct", "Much Direct"] as const;
const TEMPO_WORDS = ["Much Lower", "Lower", "Standard", "Higher", "Much Higher"] as const;
const WIDTH_WORDS = ["Very Narrow", "Narrower", "Standard", "Wider", "Very Wide"] as const;
const FREEDOM_WORDS = ["Very Disciplined", "Disciplined", "Balanced", "Expressive", "Very Expressive"] as const;
const ENGAGEMENT_WORDS = ["Very Low Block", "Low Block", "Mid Block", "High Press", "Very High"] as const;
const LINE_WORDS = ["Much Deeper", "Lower", "Standard", "Higher", "Much Higher"] as const;
const PRESS_WORDS = ["Rarely", "Less Often", "Standard", "More Often", "Relentless"] as const;

const MENTALITY_SCORE: Record<MentalityId, number> = {
  "Very Defensive": 18,
  Defensive: 32,
  Cautious: 44,
  Balanced: 56,
  Positive: 74,
  Attacking: 90,
};

interface StepperRowProps {
  id: string;
  label: string;
  value: number;
  words: readonly [string, string, string, string, string];
  isActive: boolean;
  onChange: (next: number) => void;
}

function StepperRow({ id, label, value, words, isActive, onChange }: StepperRowProps) {
  return (
    <div className={`tp-inst-row ${isActive ? "is-override" : ""}`}>
      <div className="tp-inst-head">
        <span className="tp-inst-label">{label}</span>
        <span className="tp-inst-value">{words[value - 1]}</span>
      </div>
      <div className="tp-step-bar" role="group" aria-label={label}>
        {[1, 2, 3, 4, 5].map((step) => {
          const filled = step <= value;
          const isCurrent = step === value;
          return (
            <button
              key={`${id}-${step}`}
              type="button"
              className={`tp-step-seg ${filled ? "is-filled" : ""} ${isCurrent ? "is-current" : ""}`}
              aria-label={`${label}: ${words[step - 1]}`}
              aria-pressed={isCurrent}
              onClick={() => onChange(step)}
            />
          );
        })}
      </div>
    </div>
  );
}

interface ChoiceRowProps<T extends string> {
  label: string;
  value: T;
  options: readonly T[];
  isActive: boolean;
  onChange: (next: T) => void;
}

function ChoiceRow<T extends string>({
  label,
  value,
  options,
  isActive,
  onChange,
}: ChoiceRowProps<T>) {
  return (
    <div className={`tp-inst-row ${isActive ? "is-override" : ""}`}>
      <div className="tp-inst-head">
        <span className="tp-inst-label">{label}</span>
        <span className="tp-inst-value">{value}</span>
      </div>
      <div className="tp-choice-group" role="group" aria-label={label}>
        {options.map((opt) => (
          <button
            key={opt}
            type="button"
            className={`tp-choice-btn ${value === opt ? "is-selected" : ""}`}
            aria-pressed={value === opt}
            onClick={() => onChange(opt)}
          >
            {opt.replace("Play Through Press", "Through").replace("Bypass Press", "Bypass").replace("Pass Into Space", "Into Space").replace("Counter-Attack", "Counter").replace("Counter-Press", "Counter-Press").replace("Distribute Quickly", "Quick").replace("Slow Pace Down", "Slow").replace("Hit Early Crosses", "Early Cross").replace("Work Into Box", "Work Box").replace("Run At Defense", "Run At Def").replace("Shoot On Sight", "Shoot").replace("Be Selective", "Selective").replace("Stop Crosses", "Stop").replace("Invite Crosses", "Invite").replace("Trap Outside", "Outside").replace("Trap Inside", "Inside").replace("Stay On Feet", "Stay Up").replace("Get Stuck In", "Stuck In")}
          </button>
        ))}
      </div>
    </div>
  );
}

export default function TacticsInstructionsRail({
  phase,
  mentality,
  instructions,
  onPatch,
  onResetPhase,
}: TacticsInstructionsRailProps) {
  const [showAll, setShowAll] = useState(false);

  const activeCount = getActiveInstructionsCount(instructions, phase);
  const phaseTitle =
    phase === "ip"
      ? "In Possession"
      : phase === "oop"
        ? "Out of Possession"
        : "In Transition";

  const mentalityPct = MENTALITY_SCORE[mentality];
  const tempoPct = instructions.tempo * 20;
  const directPct = instructions.directness * 20;
  const pressPct = instructions.triggerPress * 20;

  return (
    <aside className="tp-rail" aria-label={`${phaseTitle} instructions`}>
      {/* Compact Visual Style Fingerprint */}
      <section className="tp-fingerprint" aria-label="Tactical style profile">
        <div className="tp-fingerprint-head">
          <span className="tp-rail-kicker">Style Profile</span>
          <span className="tp-rail-sub">{mentality}</span>
        </div>
        <div className="tp-fp-grid">
          <div className="tp-fp-item">
            <div className="tp-fp-meta">
              <span>Risk</span>
              <span className="tp-mono">{mentalityPct}</span>
            </div>
            <div className="tp-fp-track">
              <div className="tp-fp-fill" style={{ width: `${mentalityPct}%` }} />
            </div>
          </div>
          <div className="tp-fp-item">
            <div className="tp-fp-meta">
              <span>Tempo</span>
              <span className="tp-mono">{TEMPO_WORDS[instructions.tempo - 1]}</span>
            </div>
            <div className="tp-fp-track">
              <div className="tp-fp-fill" style={{ width: `${tempoPct}%` }} />
            </div>
          </div>
          <div className="tp-fp-item">
            <div className="tp-fp-meta">
              <span>Direct</span>
              <span className="tp-mono">{DIRECTNESS_WORDS[instructions.directness - 1]}</span>
            </div>
            <div className="tp-fp-track">
              <div className="tp-fp-fill" style={{ width: `${directPct}%` }} />
            </div>
          </div>
          <div className="tp-fp-item">
            <div className="tp-fp-meta">
              <span>Press</span>
              <span className="tp-mono">{PRESS_WORDS[instructions.triggerPress - 1]}</span>
            </div>
            <div className="tp-fp-track">
              <div className="tp-fp-fill" style={{ width: `${pressPct}%` }} />
            </div>
          </div>
        </div>
      </section>

      {/* Active Phase Header + Show Active / All Toggle */}
      <div className="tp-rail-bar">
        <div className="tp-rail-title-wrap">
          <h3 className="tp-rail-title">{phaseTitle}</h3>
          <span className="tp-rail-count tp-mono" data-testid="active-instructions-count">
            {activeCount} active
          </span>
        </div>

        <div className="tp-rail-bar-actions">
          <button
            type="button"
            className="tp-text-btn"
            aria-expanded={showAll}
            onClick={() => setShowAll((prev) => !prev)}
          >
            {showAll ? "Active only" : "Show all"}
          </button>
          {activeCount > 0 && (
            <button
              type="button"
              className="tp-text-btn is-muted"
              onClick={() => onResetPhase(phase)}
              aria-label={`Reset ${phaseTitle} instructions to balanced`}
            >
              Reset
            </button>
          )}
        </div>
      </div>

      {/* Inline Editable Instructions Body */}
      <div className="tp-rail-scroll">
        {phase === "ip" && (
          <>
            {(showAll || instructions.directness !== 3) && (
              <StepperRow
                id="directness"
                label="Passing Directness"
                value={instructions.directness}
                words={DIRECTNESS_WORDS}
                isActive={instructions.directness !== 3}
                onChange={(v) => onPatch({ directness: v })}
              />
            )}
            {(showAll || instructions.tempo !== 3) && (
              <StepperRow
                id="tempo"
                label="Tempo"
                value={instructions.tempo}
                words={TEMPO_WORDS}
                isActive={instructions.tempo !== 3}
                onChange={(v) => onPatch({ tempo: v })}
              />
            )}
            {(showAll || instructions.buildUp !== "Balanced") && (
              <ChoiceRow
                label="Build-Up Strategy"
                value={instructions.buildUp}
                options={["Play Through Press", "Balanced", "Bypass Press"] as const}
                isActive={instructions.buildUp !== "Balanced"}
                onChange={(v) => onPatch({ buildUp: v })}
              />
            )}
            {(showAll || instructions.passReception !== "Balanced") && (
              <ChoiceRow
                label="Pass Reception"
                value={instructions.passReception}
                options={["Into Feet", "Balanced", "Pass Into Space"] as const}
                isActive={instructions.passReception !== "Balanced"}
                onChange={(v) => onPatch({ passReception: v })}
              />
            )}
            {(showAll || instructions.width !== 3) && (
              <StepperRow
                id="width"
                label="Attacking Width"
                value={instructions.width}
                words={WIDTH_WORDS}
                isActive={instructions.width !== 3}
                onChange={(v) => onPatch({ width: v })}
              />
            )}
            {(showAll || instructions.creativeFreedom !== 3) && (
              <StepperRow
                id="freedom"
                label="Creative Freedom"
                value={instructions.creativeFreedom}
                words={FREEDOM_WORDS}
                isActive={instructions.creativeFreedom !== 3}
                onChange={(v) => onPatch({ creativeFreedom: v })}
              />
            )}
            {(showAll || instructions.supportingRuns !== "Balanced") && (
              <ChoiceRow
                label="Supporting Runs"
                value={instructions.supportingRuns}
                options={["Overlap", "Balanced", "Underlap"] as const}
                isActive={instructions.supportingRuns !== "Balanced"}
                onChange={(v) => onPatch({ supportingRuns: v })}
              />
            )}
            {(showAll || instructions.finalThirdPatience !== "Standard") && (
              <ChoiceRow
                label="Final Third Delivery"
                value={instructions.finalThirdPatience}
                options={["Work Into Box", "Standard", "Hit Early Crosses"] as const}
                isActive={instructions.finalThirdPatience !== "Standard"}
                onChange={(v) => onPatch({ finalThirdPatience: v })}
              />
            )}
            {(showAll || instructions.dribbling !== "Balanced") && (
              <ChoiceRow
                label="Dribbling"
                value={instructions.dribbling}
                options={["Dribble Less", "Balanced", "Run At Defense"] as const}
                isActive={instructions.dribbling !== "Balanced"}
                onChange={(v) => onPatch({ dribbling: v })}
              />
            )}
            {(showAll || instructions.shotsFromDistance !== "Balanced") && (
              <ChoiceRow
                label="Shots From Distance"
                value={instructions.shotsFromDistance}
                options={["Be Selective", "Balanced", "Shoot On Sight"] as const}
                isActive={instructions.shotsFromDistance !== "Balanced"}
                onChange={(v) => onPatch({ shotsFromDistance: v })}
              />
            )}
          </>
        )}

        {phase === "oop" && (
          <>
            {(showAll || instructions.lineOfEngagement !== 3) && (
              <StepperRow
                id="engagement"
                label="Line of Engagement"
                value={instructions.lineOfEngagement}
                words={ENGAGEMENT_WORDS}
                isActive={instructions.lineOfEngagement !== 3}
                onChange={(v) => onPatch({ lineOfEngagement: v })}
              />
            )}
            {(showAll || instructions.defensiveLine !== 3) && (
              <StepperRow
                id="defline"
                label="Defensive Line"
                value={instructions.defensiveLine}
                words={LINE_WORDS}
                isActive={instructions.defensiveLine !== 3}
                onChange={(v) => onPatch({ defensiveLine: v })}
              />
            )}
            {(showAll || instructions.triggerPress !== 3) && (
              <StepperRow
                id="press"
                label="Trigger Press"
                value={instructions.triggerPress}
                words={PRESS_WORDS}
                isActive={instructions.triggerPress !== 3}
                onChange={(v) => onPatch({ triggerPress: v })}
              />
            )}
            {(showAll || instructions.pressingTrap !== "Balanced") && (
              <ChoiceRow
                label="Pressing Trap"
                value={instructions.pressingTrap}
                options={["Trap Inside", "Balanced", "Trap Outside"] as const}
                isActive={instructions.pressingTrap !== "Balanced"}
                onChange={(v) => onPatch({ pressingTrap: v })}
              />
            )}
            {(showAll || instructions.crossEngagement !== "Balanced") && (
              <ChoiceRow
                label="Cross Engagement"
                value={instructions.crossEngagement}
                options={["Invite Crosses", "Balanced", "Stop Crosses"] as const}
                isActive={instructions.crossEngagement !== "Balanced"}
                onChange={(v) => onPatch({ crossEngagement: v })}
              />
            )}
            {(showAll || instructions.tackling !== "Standard") && (
              <ChoiceRow
                label="Tackling"
                value={instructions.tackling}
                options={["Stay On Feet", "Standard", "Get Stuck In"] as const}
                isActive={instructions.tackling !== "Standard"}
                onChange={(v) => onPatch({ tackling: v })}
              />
            )}
            {(showAll || instructions.preventShortGk) && (
              <div className={`tp-inst-row ${instructions.preventShortGk ? "is-override" : ""}`}>
                <div className="tp-inst-head">
                  <span className="tp-inst-label">Short GK Distribution</span>
                  <button
                    type="button"
                    className={`tp-toggle-inline ${instructions.preventShortGk ? "is-on" : ""}`}
                    aria-pressed={instructions.preventShortGk}
                    onClick={() => onPatch({ preventShortGk: !instructions.preventShortGk })}
                  >
                    {instructions.preventShortGk ? "Prevent Short" : "Allow"}
                  </button>
                </div>
              </div>
            )}
          </>
        )}

        {phase === "transition" && (
          <>
            {(showAll || instructions.onWin !== "Balanced") && (
              <ChoiceRow
                label="When Possession Won"
                value={instructions.onWin}
                options={["Hold Shape", "Balanced", "Counter-Attack"] as const}
                isActive={instructions.onWin !== "Balanced"}
                onChange={(v) => onPatch({ onWin: v })}
              />
            )}
            {(showAll || instructions.onLoss !== "Balanced") && (
              <ChoiceRow
                label="When Possession Lost"
                value={instructions.onLoss}
                options={["Regroup", "Balanced", "Counter-Press"] as const}
                isActive={instructions.onLoss !== "Balanced"}
                onChange={(v) => onPatch({ onLoss: v })}
              />
            )}
            {(showAll || instructions.gkSpeed !== "Standard") && (
              <ChoiceRow
                label="GK Pace of Distribution"
                value={instructions.gkSpeed}
                options={["Slow Pace Down", "Standard", "Distribute Quickly"] as const}
                isActive={instructions.gkSpeed !== "Standard"}
                onChange={(v) => onPatch({ gkSpeed: v })}
              />
            )}
            {(showAll || instructions.gkDistribution !== "Mixed") && (
              <ChoiceRow
                label="GK Delivery Type"
                value={instructions.gkDistribution}
                options={["Roll Out", "Short Kicks", "Mixed", "Long Kicks"] as const}
                isActive={instructions.gkDistribution !== "Mixed"}
                onChange={(v) => onPatch({ gkDistribution: v })}
              />
            )}
          </>
        )}

        {!showAll && activeCount === 0 && (
          <div className="tp-rail-empty">
            <p>All {phaseTitle.toLowerCase()} instructions are set to balanced defaults.</p>
            <button type="button" className="tp-btn-subtle" onClick={() => setShowAll(true)}>
              Customize instructions
            </button>
          </div>
        )}

        {!showAll && activeCount > 0 && (
          <button
            type="button"
            className="tp-expand-more"
            onClick={() => setShowAll(true)}
          >
            + Edit more {phaseTitle.toLowerCase()} instructions
          </button>
        )}
      </div>
    </aside>
  );
}
