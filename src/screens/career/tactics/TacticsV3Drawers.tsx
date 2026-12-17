import type { CrossStyle, Instructions, Slot } from "../../../types";
import { applyTeamInstructionChange, teamOptionConflict } from "./instructionConflicts";

function stepWord(v: number, words: [string, string, string, string, string]): string {
  if (v < 20) return words[0];
  if (v < 42) return words[1];
  if (v < 58) return words[2];
  if (v < 78) return words[3];
  return words[4];
}

/** Live mini pitch SVG showing our 11 slots (adjusts width or overlays pressing/counter arrows). */
function MiniFormationPitch({
  slots,
  widthScale = 1,
  arrows,
  engageLine,
  defLine,
}: {
  slots: Slot[];
  widthScale?: number;
  arrows?: "press" | "regroup" | "counter" | "hold" | null;
  engageLine?: number;
  defLine?: number;
}) {
  const toSvg = (s: Slot) => {
    const cx = 50 + (s.y - 0.5) * 82 * widthScale;
    const cy = 10 + (1 - s.x / 0.85) * 118;
    return { x: Math.max(8, Math.min(92, cx)), y: Math.max(10, Math.min(132, cy)) };
  };
  const engY = engageLine !== undefined ? 74 - (engageLine / 100) * 44 : null;
  const defY = defLine !== undefined ? 114 - (defLine / 100) * 42 : null;

  return (
    <svg viewBox="0 0 100 140" className="v3d-mini-pitch" aria-hidden="true">
      <rect x="2" y="2" width="96" height="136" fill="rgba(0,0,0,0.12)" stroke="rgba(255,255,255,0.45)" strokeWidth="1" />
      <line x1="2" y1="70" x2="98" y2="70" stroke="rgba(255,255,255,0.38)" strokeWidth="0.9" />
      <circle cx="50" cy="70" r="13" fill="none" stroke="rgba(255,255,255,0.38)" strokeWidth="0.9" />
      <rect x="24" y="2" width="52" height="18" fill="none" stroke="rgba(255,255,255,0.38)" strokeWidth="0.9" />
      <rect x="36" y="2" width="28" height="7" fill="none" stroke="rgba(255,255,255,0.3)" strokeWidth="0.8" />
      <rect x="24" y="120" width="52" height="18" fill="none" stroke="rgba(255,255,255,0.38)" strokeWidth="0.9" />
      <rect x="36" y="131" width="28" height="7" fill="none" stroke="rgba(255,255,255,0.3)" strokeWidth="0.8" />

      {/* Defensive shape horizontal lines (image_4.png) */}
      {engY !== null && (
        <g>
          <line x1="0" y1={engY} x2="100" y2={engY} stroke="#ffffff" strokeWidth="2.4" />
          <path d={`M94 ${engY - 6} L94 ${engY + 6} M91 ${engY - 3} L94 ${engY - 6} L97 ${engY - 3} M91 ${engY + 3} L94 ${engY + 6} L97 ${engY + 3}`} stroke="#ffffff" strokeWidth="1.2" fill="none" />
        </g>
      )}
      {defY !== null && (
        <g>
          <line x1="0" y1={defY} x2="100" y2={defY} stroke="#ffffff" strokeWidth="2.4" />
          <path d={`M6 ${defY - 6} L6 ${defY + 6} M3 ${defY - 3} L6 ${defY - 6} L9 ${defY - 3} M3 ${defY + 3} L6 ${defY + 6} L9 ${defY + 3}`} stroke="#ffffff" strokeWidth="1.2" fill="none" />
        </g>
      )}

      {/* Transition directional arrows (image_3.png) */}
      {arrows &&
        slots.map((s, i) => {
          if (i === 0) return null;
          const p = toSvg(s);
          const dy = arrows === "counter" || arrows === "press" ? -10 : arrows === "regroup" ? 10 : 0;
          const dx = arrows === "press" ? (s.y < 0.5 ? 6 : -6) : 0;
          if (dx === 0 && dy === 0) return null;
          return (
            <line
              key={`a-${i}`}
              x1={p.x}
              y1={p.y}
              x2={p.x + dx}
              y2={p.y + dy}
              stroke="#22c55e"
              strokeWidth="2"
              strokeLinecap="round"
            />
          );
        })}

      {/* 11 Player Dots */}
      {slots.map((s, i) => {
        const p = toSvg(s);
        return (
          <circle
            key={i}
            cx={p.x}
            cy={p.y}
            r={i === 0 ? 3.5 : 3.7}
            fill={i === 0 ? "#38bdf8" : "#ef4444"}
            stroke="#0b1510"
            strokeWidth="1"
          />
        );
      })}
    </svg>
  );
}

/* =====================================================================
   DRAWER 1: IN POSSESSION (image_2.png)
   ===================================================================== */
export function InPossessionDrawer({
  value,
  slots,
  disabled,
  onChange,
}: {
  value: Instructions;
  slots: Slot[];
  disabled?: boolean;
  onChange: (next: Instructions, commit: boolean) => void;
}) {
  const commitIns = (candidate: Instructions, commit = true) => {
    const { next } = applyTeamInstructionChange(value, candidate);
    onChange(next, commit);
  };
  const set = <K extends keyof Instructions>(k: K, v: Instructions[K], commit = true) =>
    commitIns({ ...value, [k]: v }, commit);
  const setAdv = <K extends keyof Instructions["advanced"]>(k: K, v: Instructions["advanced"][K]) =>
    commitIns({ ...value, advanced: { ...value.advanced, [k]: v } }, true);

  const widthWord = stepWord(value.width, ["Very Narrow", "Fairly Narrow", "Standard", "Fairly Wide", "Very Wide"]);
  const dirWord = stepWord(value.directness, ["Much Shorter", "Shorter", "Standard", "More Direct", "Much More Direct"]);
  const tempoWord = stepWord(value.tempo, ["Much Lower", "Lower", "Standard", "Higher", "Much Higher"]);
  const wasteWord = value.time_wasting
    ? value.advanced.waste_level === "more"
      ? "Frequently"
      : "Sometimes"
    : "Never";

  const widthScale = 0.72 + (value.width / 100) * 0.48;

  const toggleSupport = (target: Instructions["support_runs"]) => {
    const cur = value.support_runs;
    if (cur === target) {
      set("support_runs", "balanced");
      return;
    }
    // Combine left+right overlaps or underlaps naturally!
    if ((cur === "overlap_left" && target === "overlap_right") || (cur === "overlap_right" && target === "overlap_left")) {
      set("support_runs", "overlap_both");
      return;
    }
    if ((cur === "underlap_left" && target === "underlap_right") || (cur === "underlap_right" && target === "underlap_left")) {
      set("support_runs", "underlap_both");
      return;
    }
    set("support_runs", target);
  };

  const hasOverlapL = value.support_runs === "overlap_left" || value.support_runs === "overlap_both";
  const hasOverlapR = value.support_runs === "overlap_right" || value.support_runs === "overlap_both";
  const hasUnderlapL = value.support_runs === "underlap_left" || value.support_runs === "underlap_both";
  const hasUnderlapR = value.support_runs === "underlap_right" || value.support_runs === "underlap_both";

  const toggleFocus = (f: "left" | "centre" | "right") => {
    if (value.focus === f) set("focus", "mixed");
    else if ((value.focus === "left" && f === "right") || (value.focus === "right" && f === "left")) set("focus", "flanks");
    else if (value.focus === "flanks" && f === "left") set("focus", "right");
    else if (value.focus === "flanks" && f === "right") set("focus", "left");
    else set("focus", f);
  };

  const isFocusL = value.focus === "left" || value.focus === "flanks";
  const isFocusC = value.focus === "centre";
  const isFocusR = value.focus === "right" || value.focus === "flanks";

  return (
    <div className="v3d-drawer">
      <div className="v3d-cols-3">
        {/* Column 1: ATTACKING WIDTH */}
        <div className="v3d-col">
          <div className="v3d-head">
            <span>ATTACKING WIDTH</span>
            <small>{widthWord}</small>
          </div>
          <input
            type="range"
            className="v3d-slider"
            min={0}
            max={100}
            step={5}
            value={value.width}
            disabled={disabled}
            onChange={(e) => set("width", Number(e.target.value), false)}
            onPointerUp={(e) => set("width", Number((e.target as HTMLInputElement).value), true)}
          />
          <div className="v3d-pitch-box">
            <MiniFormationPitch slots={slots} widthScale={widthScale} />
          </div>
        </div>

        {/* Column 2: APPROACH PLAY */}
        <div className="v3d-col">
          <div className="v3d-head">
            <span>APPROACH PLAY</span>
          </div>
          <button
            type="button"
            className={`v3d-toggle-btn ${value.reception === "space" ? "is-on" : ""}`}
            disabled={disabled}
            onClick={() => set("reception", value.reception === "space" ? "balanced" : "space")}
          >
            Pass Into Space
          </button>

          <div className="v3d-zone-pitch">
            <div className="v3d-zone-row cols-4">
              <button type="button" className={hasOverlapL ? "is-on" : ""} disabled={disabled} onClick={() => toggleSupport("overlap_left")}>
                Overlap Left
              </button>
              <button type="button" className={hasUnderlapL ? "is-on" : ""} disabled={disabled} onClick={() => toggleSupport("underlap_left")}>
                Underlap Left
              </button>
              <button type="button" className={hasUnderlapR ? "is-on" : ""} disabled={disabled} onClick={() => toggleSupport("underlap_right")}>
                Underlap Right
              </button>
              <button type="button" className={hasOverlapR ? "is-on" : ""} disabled={disabled} onClick={() => toggleSupport("overlap_right")}>
                Overlap Right
              </button>
            </div>
            <div className="v3d-zone-row cols-3">
              <button type="button" className={isFocusL ? "is-on" : ""} disabled={disabled} onClick={() => toggleFocus("left")}>
                Focus Play Down The Left
              </button>
              <button type="button" className={isFocusC ? "is-on" : ""} disabled={disabled} onClick={() => toggleFocus("centre")}>
                Focus Play Through The Middle
              </button>
              <button type="button" className={isFocusR ? "is-on" : ""} disabled={disabled} onClick={() => toggleFocus("right")}>
                Focus Play Down The Right
              </button>
            </div>
            <div className="v3d-zone-row cols-1">
              <button
                type="button"
                className={value.build_up === "play_through" ? "is-on" : value.build_up === "bypass" ? "is-conflict" : ""}
                disabled={disabled}
                onClick={() => set("build_up", value.build_up === "play_through" ? "balanced" : "play_through")}
              >
                Play Out Of Defense
              </button>
            </div>
          </div>

          <div className="v3d-slider-block">
            <div className="v3d-head compact">
              <span>PASSING DIRECTNESS</span>
              <small>{dirWord}</small>
            </div>
            <input
              type="range"
              className="v3d-slider"
              min={0}
              max={100}
              step={5}
              value={value.directness}
              disabled={disabled}
              onChange={(e) => set("directness", Number(e.target.value), false)}
              onPointerUp={(e) => set("directness", Number((e.target as HTMLInputElement).value), true)}
            />
          </div>

          <div className="v3d-slider-block">
            <div className="v3d-head compact">
              <span>TEMPO</span>
              <small>{tempoWord}</small>
            </div>
            <input
              type="range"
              className="v3d-slider"
              min={0}
              max={100}
              step={5}
              value={value.tempo}
              disabled={disabled}
              onChange={(e) => set("tempo", Number(e.target.value), false)}
              onPointerUp={(e) => set("tempo", Number((e.target as HTMLInputElement).value), true)}
            />
          </div>

          <div className="v3d-slider-block">
            <div className="v3d-head compact">
              <span>TIME WASTING</span>
              <small>{wasteWord}</small>
            </div>
            <input
              type="range"
              className="v3d-slider"
              min={0}
              max={2}
              step={1}
              value={!value.time_wasting ? 0 : value.advanced.waste_level === "more" ? 2 : 1}
              disabled={disabled}
              onChange={(e) => {
                const n = Number(e.target.value);
                onChange(
                  {
                    ...value,
                    time_wasting: n > 0,
                    advanced: { ...value.advanced, waste_level: n === 2 ? "more" : "standard" },
                  },
                  true,
                );
              }}
            />
          </div>
        </div>

        {/* Column 3: FINAL THIRD */}
        <div className="v3d-col">
          <div className="v3d-head">
            <span>FINAL THIRD</span>
          </div>
          <select
            className="v3d-select"
            value={value.cross_style}
            disabled={disabled}
            onChange={(e) => set("cross_style", e.target.value as CrossStyle)}
          >
            <option value="mixed">Mixed Crosses</option>
            <option value="low">Low Crosses</option>
            <option value="whipped">Whipped Crosses</option>
            <option value="floated">Floated Crosses</option>
          </select>

          <div className="v3d-zone-pitch final-third">
            <div className="v3d-zone-row cols-1">
              <button
                type="button"
                className={
                  value.patience === "work_into_box"
                    ? "is-on"
                    : teamOptionConflict(value, "work_into_box", true)
                      ? "is-conflict"
                      : ""
                }
                data-tip={
                  value.patience === "work_into_box"
                    ? "Selected"
                    : teamOptionConflict(value, "work_into_box", true) ?? "Be patient and work clear openings into the box"
                }
                disabled={disabled}
                onClick={() => set("patience", value.patience === "work_into_box" ? "standard" : "work_into_box")}
              >
                Work Ball Into Box
              </button>
            </div>
            <div className="v3d-zone-row cols-3">
              <button
                type="button"
                className={
                  value.patience === "early_crosses"
                    ? "is-on"
                    : teamOptionConflict(value, "early_crosses", true)
                      ? "is-conflict"
                      : ""
                }
                data-tip={
                  value.patience === "early_crosses"
                    ? "Selected"
                    : teamOptionConflict(value, "early_crosses", true) ?? "Whip crosses in early from deeper wide areas"
                }
                disabled={disabled}
                onClick={() => set("patience", value.patience === "early_crosses" ? "standard" : "early_crosses")}
              >
                Hit Early Crosses
              </button>
              <button
                type="button"
                className={
                  value.shots === "more"
                    ? "is-on"
                    : teamOptionConflict(value, "shots", "more")
                      ? "is-conflict"
                      : ""
                }
                data-tip={
                  value.shots === "more"
                    ? "Selected"
                    : teamOptionConflict(value, "shots", "more") ?? "Encourage shots whenever there is a sight of goal"
                }
                disabled={disabled}
                onClick={() => set("shots", value.shots === "more" ? "standard" : "more")}
              >
                Shoot On Sight
              </button>
              <button
                type="button"
                className={
                  value.patience === "early_crosses"
                    ? "is-on"
                    : teamOptionConflict(value, "early_crosses", true)
                      ? "is-conflict"
                      : ""
                }
                data-tip={
                  value.patience === "early_crosses"
                    ? "Selected"
                    : teamOptionConflict(value, "early_crosses", true) ?? "Whip crosses in early from deeper wide areas"
                }
                disabled={disabled}
                onClick={() => set("patience", value.patience === "early_crosses" ? "standard" : "early_crosses")}
              >
                Hit Early Crosses
              </button>
            </div>
          </div>

          <button
            type="button"
            className={`v3d-toggle-btn ${value.advanced.play_for_set_pieces ? "is-on" : ""}`}
            disabled={disabled}
            onClick={() => setAdv("play_for_set_pieces", !value.advanced.play_for_set_pieces)}
          >
            Play for Set Pieces
          </button>

          <div className="v3d-btn-group">
            <span className="v3d-subhead">DRIBBLING</span>
            <button
              type="button"
              className={`v3d-toggle-btn ${value.dribbling === "less" ? "is-on" : value.dribbling === "more" ? "is-conflict" : ""}`}
              disabled={disabled}
              onClick={() => set("dribbling", value.dribbling === "less" ? "standard" : "less")}
            >
              Dribble Less
            </button>
            <button
              type="button"
              className={`v3d-toggle-btn ${value.dribbling === "more" ? "is-on" : value.dribbling === "less" ? "is-conflict" : ""}`}
              disabled={disabled}
              onClick={() => set("dribbling", value.dribbling === "more" ? "standard" : "more")}
            >
              Run At Defense
            </button>
          </div>

          <div className="v3d-btn-group">
            <span className="v3d-subhead">CREATIVE FREEDOM</span>
            <button
              type="button"
              className={`v3d-toggle-btn ${value.creative_freedom >= 65 ? "is-on" : value.creative_freedom <= 35 ? "is-conflict" : ""}`}
              disabled={disabled}
              onClick={() => set("creative_freedom", value.creative_freedom >= 65 ? 50 : 75)}
            >
              Be More Expressive
            </button>
            <button
              type="button"
              className={`v3d-toggle-btn ${value.creative_freedom <= 35 ? "is-on" : value.creative_freedom >= 65 ? "is-conflict" : ""}`}
              disabled={disabled}
              onClick={() => set("creative_freedom", value.creative_freedom <= 35 ? 50 : 25)}
            >
              Be More Disciplined
            </button>
          </div>
        </div>
      </div>

      <footer className="v3d-legend">
        <span><i className="dot-sel" /> Selected</span>
        <span><i className="dot-unavail" /> Conflicting / Opposite</span>
      </footer>
    </div>
  );
}

/* =====================================================================
   DRAWER 2: IN TRANSITION (image_3.png)
   ===================================================================== */
export function InTransitionDrawer({
  value,
  slots,
  disabled,
  onChange,
}: {
  value: Instructions;
  slots: Slot[];
  disabled?: boolean;
  onChange: (next: Instructions, commit: boolean) => void;
}) {
  const set = <K extends keyof Instructions>(k: K, v: Instructions[K]) => {
    const { next } = applyTeamInstructionChange(value, { ...value, [k]: v });
    onChange(next, true);
  };

  return (
    <div className="v3d-drawer">
      <div className="v3d-cols-3">
        {/* Col 1: WHEN POSSESSION HAS BEEN LOST */}
        <div className="v3d-col">
          <div className="v3d-head">
            <span>WHEN POSSESSION HAS BEEN LOST</span>
          </div>
          <div className="v3d-btn-group">
            <button
              type="button"
              className={`v3d-toggle-btn ${value.on_loss === "counter_press" ? "is-on" : value.on_loss === "regroup" ? "is-conflict" : ""}`}
              disabled={disabled}
              onClick={() => set("on_loss", value.on_loss === "counter_press" ? "balanced" : "counter_press")}
            >
              Counter-Press
            </button>
            <button
              type="button"
              className={`v3d-toggle-btn ${value.on_loss === "regroup" ? "is-on" : value.on_loss === "counter_press" ? "is-conflict" : ""}`}
              disabled={disabled}
              onClick={() => set("on_loss", value.on_loss === "regroup" ? "balanced" : "regroup")}
            >
              Regroup
            </button>
          </div>
          <div className="v3d-pitch-box">
            <MiniFormationPitch
              slots={slots}
              arrows={value.on_loss === "counter_press" ? "press" : value.on_loss === "regroup" ? "regroup" : null}
            />
          </div>
        </div>

        {/* Col 2: WHEN POSSESSION HAS BEEN WON */}
        <div className="v3d-col">
          <div className="v3d-head">
            <span>WHEN POSSESSION HAS BEEN WON</span>
          </div>
          <div className="v3d-btn-group">
            <button
              type="button"
              className={`v3d-toggle-btn ${value.on_win === "counter" ? "is-on" : value.on_win === "hold_shape" ? "is-conflict" : ""}`}
              disabled={disabled}
              onClick={() => set("on_win", value.on_win === "counter" ? "balanced" : "counter")}
            >
              Counter
            </button>
            <button
              type="button"
              className={`v3d-toggle-btn ${value.on_win === "hold_shape" ? "is-on" : value.on_win === "counter" ? "is-conflict" : ""}`}
              disabled={disabled}
              onClick={() => set("on_win", value.on_win === "hold_shape" ? "balanced" : "hold_shape")}
            >
              Hold Shape
            </button>
          </div>
          <div className="v3d-pitch-box">
            <MiniFormationPitch
              slots={slots}
              arrows={value.on_win === "counter" ? "counter" : value.on_win === "hold_shape" ? "hold" : null}
            />
          </div>
        </div>

        {/* Col 3: GOALKEEPER IN POSSESSION */}
        <div className="v3d-col">
          <div className="v3d-head">
            <span>GOALKEEPER IN POSSESSION</span>
          </div>
          <div className="v3d-btn-group">
            <button
              type="button"
              className={`v3d-toggle-btn ${value.gk_speed === "quickly" ? "is-on" : value.gk_speed === "slow_down" ? "is-conflict" : ""}`}
              disabled={disabled}
              onClick={() => set("gk_speed", value.gk_speed === "quickly" ? "balanced" : "quickly")}
            >
              Distribute Quickly
            </button>
            <button
              type="button"
              className={`v3d-toggle-btn ${value.gk_speed === "slow_down" ? "is-on" : value.gk_speed === "quickly" ? "is-conflict" : ""}`}
              disabled={disabled}
              onClick={() => set("gk_speed", value.gk_speed === "slow_down" ? "balanced" : "slow_down")}
            >
              Slow Pace Down
            </button>
          </div>

          <span className="v3d-subhead">DISTRIBUTE TO AREA / PLAYER</span>
          <div className="v3d-zone-pitch">
            <div className="v3d-zone-row cols-1">
              <button
                type="button"
                className={value.gk_target === "over_defence" ? "is-on" : value.gk_target !== "any" ? "is-conflict" : ""}
                disabled={disabled}
                onClick={() => set("gk_target", value.gk_target === "over_defence" ? "any" : "over_defence")}
              >
                Distribute Over Opposition Defence
              </button>
            </div>
            <div className="v3d-zone-row cols-3">
              <button
                type="button"
                className={value.gk_target === "flanks" ? "is-on" : value.gk_target !== "any" ? "is-conflict" : ""}
                disabled={disabled}
                onClick={() => set("gk_target", value.gk_target === "flanks" ? "any" : "flanks")}
              >
                Distribute to Flanks
              </button>
              <button
                type="button"
                className={value.gk_target === "target_forward" || value.gk_target === "playmaker" ? "is-on" : value.gk_target !== "any" ? "is-conflict" : ""}
                disabled={disabled}
                onClick={() =>
                  set("gk_target", value.gk_target === "playmaker" ? "target_forward" : value.gk_target === "target_forward" ? "any" : "playmaker")
                }
              >
                {value.gk_target === "target_forward" ? "Target Forward" : "Playmaker"}
              </button>
              <button
                type="button"
                className={value.gk_target === "flanks" ? "is-on" : value.gk_target !== "any" ? "is-conflict" : ""}
                disabled={disabled}
                onClick={() => set("gk_target", value.gk_target === "flanks" ? "any" : "flanks")}
              >
                Distribute to Flanks
              </button>
            </div>
            <div className="v3d-zone-row cols-3">
              <button
                type="button"
                className={value.gk_target === "full_backs" ? "is-on" : ""}
                disabled={disabled}
                onClick={() => set("gk_target", value.gk_target === "full_backs" ? "any" : "full_backs")}
              >
                Full-Backs
              </button>
              <button
                type="button"
                className={value.gk_target === "centre_backs" ? "is-on" : ""}
                disabled={disabled}
                onClick={() => set("gk_target", value.gk_target === "centre_backs" ? "any" : "centre_backs")}
              >
                Centre-Backs
              </button>
              <button
                type="button"
                className={value.gk_target === "full_backs" ? "is-on" : ""}
                disabled={disabled}
                onClick={() => set("gk_target", value.gk_target === "full_backs" ? "any" : "full_backs")}
              >
                Full-Backs
              </button>
            </div>
          </div>

          <div className="v3d-btn-group">
            <span className="v3d-subhead">DISTRIBUTION TYPE</span>
            {(
              [
                ["short", "Take Short Kicks"],
                ["quick_throw", "Roll It Out / Quick Throws"],
                ["long", "Take Long Kicks"],
                ["target_man", "Kick To Target Man"],
              ] as const
            ).map(([k, lbl]) => (
              <button
                key={k}
                type="button"
                className={`v3d-toggle-btn ${value.distribution === k ? "is-on" : value.distribution !== "mixed" ? "is-conflict" : ""}`}
                disabled={disabled}
                onClick={() => set("distribution", value.distribution === k ? "mixed" : k)}
              >
                {lbl}
              </button>
            ))}
          </div>
        </div>
      </div>

      <footer className="v3d-legend">
        <span><i className="dot-sel" /> Selected</span>
        <span><i className="dot-unavail" /> Conflicting / Opposite</span>
      </footer>
    </div>
  );
}

/* =====================================================================
   DRAWER 3: OUT OF POSSESSION (image_4.png)
   ===================================================================== */
export function OutOfPossessionDrawer({
  value,
  slots,
  disabled,
  onChange,
}: {
  value: Instructions;
  slots: Slot[];
  disabled?: boolean;
  onChange: (next: Instructions, commit: boolean) => void;
}) {
  const set = <K extends keyof Instructions>(k: K, v: Instructions[K], commit = true) => {
    const { next } = applyTeamInstructionChange(value, { ...value, [k]: v });
    onChange(next, commit);
  };

  const engWord = stepWord(value.engagement, ["Very Low Block", "Low Block", "Mid Block", "High Press", "Very High Press"]);
  const lineWord = stepWord(value.line_height, ["Much Deeper", "Lower", "Standard", "Higher", "Much Higher"]);
  const pressWord = stepWord(value.pressing, ["Rarely", "Less Often", "Standard", "More Often", "Much More Often"]);

  return (
    <div className="v3d-drawer">
      <div className="v3d-cols-2">
        {/* Col 1: DEFENSIVE SHAPE */}
        <div className="v3d-col">
          <div className="v3d-head">
            <span>DEFENSIVE SHAPE</span>
          </div>
          <div className="v3d-def-shape-wrap">
            <div className="v3d-line-ctrl">
              <span className="v3d-line-lbl">LINE OF ENGAGEMENT</span>
              <strong>{engWord}</strong>
              <input
                type="range"
                className="v3d-slider"
                min={0}
                max={100}
                step={5}
                value={value.engagement}
                disabled={disabled}
                onChange={(e) => set("engagement", Number(e.target.value), false)}
                onPointerUp={(e) => set("engagement", Number((e.target as HTMLInputElement).value), true)}
              />
            </div>

            <div className="v3d-pitch-box large">
              <MiniFormationPitch slots={slots} engageLine={value.engagement} defLine={value.line_height} />
            </div>

            <div className="v3d-line-ctrl">
              <span className="v3d-line-lbl">DEFENSIVE LINE</span>
              <strong>{lineWord}</strong>
              <input
                type="range"
                className="v3d-slider"
                min={0}
                max={100}
                step={5}
                value={value.line_height}
                disabled={disabled}
                onChange={(e) => set("line_height", Number(e.target.value), false)}
                onPointerUp={(e) => set("line_height", Number((e.target as HTMLInputElement).value), true)}
              />
            </div>
          </div>
        </div>

        {/* Col 2: PRESSING, TACKLING, TRAPS & CROSS ENGAGEMENT */}
        <div className="v3d-col">
          <div className="v3d-slider-block">
            <div className="v3d-head">
              <span>TRIGGER PRESS</span>
              <small>{pressWord}</small>
            </div>
            <input
              type="range"
              className="v3d-slider"
              min={0}
              max={100}
              step={5}
              value={value.pressing}
              disabled={disabled}
              onChange={(e) => set("pressing", Number(e.target.value), false)}
              onPointerUp={(e) => set("pressing", Number((e.target as HTMLInputElement).value), true)}
            />
          </div>

          <button
            type="button"
            className={`v3d-toggle-btn ${value.prevent_short_gk ? "is-on" : ""}`}
            disabled={disabled}
            onClick={() => set("prevent_short_gk", !value.prevent_short_gk)}
          >
            Prevent Short GK Distribution
          </button>

          <div className="v3d-btn-group">
            <span className="v3d-subhead">TACKLING</span>
            <button
              type="button"
              className={`v3d-toggle-btn ${value.tackling === "stay_on_feet" ? "is-on" : value.tackling === "get_stuck_in" ? "is-conflict" : ""}`}
              disabled={disabled}
              onClick={() => set("tackling", value.tackling === "stay_on_feet" ? "normal" : "stay_on_feet")}
            >
              Stay On Feet
            </button>
            <button
              type="button"
              className={`v3d-toggle-btn ${value.tackling === "get_stuck_in" ? "is-on" : value.tackling === "stay_on_feet" ? "is-conflict" : ""}`}
              disabled={disabled}
              onClick={() => set("tackling", value.tackling === "get_stuck_in" ? "normal" : "get_stuck_in")}
            >
              Get Stuck In
            </button>
          </div>

          <div className="v3d-btn-group">
            <span className="v3d-subhead">DEFENSIVE LINE</span>
            <button
              type="button"
              className={`v3d-toggle-btn ${value.line_behaviour === "step_up" ? "is-on" : value.line_behaviour === "drop_off" ? "is-conflict" : ""}`}
              disabled={disabled}
              onClick={() => set("line_behaviour", value.line_behaviour === "step_up" ? "balanced" : "step_up")}
            >
              Step Up More
            </button>
            <button
              type="button"
              className={`v3d-toggle-btn ${value.line_behaviour === "drop_off" ? "is-on" : value.line_behaviour === "step_up" ? "is-conflict" : ""}`}
              disabled={disabled}
              onClick={() => set("line_behaviour", value.line_behaviour === "drop_off" ? "balanced" : "drop_off")}
            >
              Drop Off More
            </button>
          </div>

          <div className="v3d-btn-group">
            <span className="v3d-subhead">PRESSING TRAP</span>
            <button
              type="button"
              className={`v3d-toggle-btn ${value.trap === "inside" ? "is-on" : value.trap === "outside" ? "is-conflict" : ""}`}
              disabled={disabled}
              onClick={() => set("trap", value.trap === "inside" ? "none" : "inside")}
            >
              Trap Inside
            </button>
            <button
              type="button"
              className={`v3d-toggle-btn ${value.trap === "outside" ? "is-on" : value.trap === "inside" ? "is-conflict" : ""}`}
              disabled={disabled}
              onClick={() => set("trap", value.trap === "outside" ? "none" : "outside")}
            >
              Trap Outside
            </button>
          </div>

          <div className="v3d-btn-group">
            <span className="v3d-subhead">CROSS ENGAGEMENT</span>
            <button
              type="button"
              className={`v3d-toggle-btn ${value.cross_engagement === "stop" ? "is-on" : value.cross_engagement === "invite" ? "is-conflict" : ""}`}
              disabled={disabled}
              onClick={() => set("cross_engagement", value.cross_engagement === "stop" ? "balanced" : "stop")}
            >
              Stop Crosses
            </button>
            <button
              type="button"
              className={`v3d-toggle-btn ${value.cross_engagement === "invite" ? "is-on" : value.cross_engagement === "stop" ? "is-conflict" : ""}`}
              disabled={disabled}
              onClick={() => set("cross_engagement", value.cross_engagement === "invite" ? "balanced" : "invite")}
            >
              Invite Crosses
            </button>
          </div>
        </div>
      </div>

      <footer className="v3d-legend">
        <span><i className="dot-sel" /> Selected</span>
        <span><i className="dot-unavail" /> Conflicting / Opposite</span>
      </footer>
    </div>
  );
}
