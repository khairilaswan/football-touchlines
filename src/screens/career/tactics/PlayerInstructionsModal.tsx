import { useEffect, useMemo, useState } from "react";
import type {
  AttackSpace,
  Catalogue,
  CrossTarget,
  Instructions,
  OpponentPlayer,
  PlayerInstructions,
  Position,
  RoleEntry,
  Slot,
  SlotPlan,
  TacticalRole,
} from "../../../types";
import { mentalityName } from "./controls";
import {
  applyPlayerInstructionChange,
  defaultPlayerInstructions,
  playerOptionConflict,
} from "./instructionConflicts";

const ZONES: [string, string, [number, number, number, number] | null][] = [
  ["", "Anywhere", null],
  ["left", "Left Flank", [0, 1, 0, 0.3]],
  ["lhs", "Left Half-Space", [0, 1, 0.2, 0.45]],
  ["centre", "Centre", [0, 1, 0.33, 0.67]],
  ["rhs", "Right Half-Space", [0, 1, 0.55, 0.8]],
  ["right", "Right Flank", [0, 1, 0.7, 1]],
  ["final", "Final Third", [0.66, 1, 0, 1]],
  ["middle", "Middle Third", [0.33, 0.7, 0, 1]],
];

const POSITIONS: Position[] = ["GK", "LB", "CB", "RB", "DM", "CM", "AM", "LW", "RW", "ST"];

function zoneKey(z: PlayerInstructions["zone"]): string {
  if (!z) return "";
  return (
    ZONES.find(
      ([, , v]) =>
        v &&
        Math.abs(v[0] - z.x0) < 0.02 &&
        Math.abs(v[1] - z.x1) < 0.02 &&
        Math.abs(v[2] - z.y0) < 0.02 &&
        Math.abs(v[3] - z.y1) < 0.02,
    )?.[0] ?? "custom"
  );
}

const QUICK_PRESETS: { name: string; desc: string; patch: Partial<PlayerInstructions> }[] = [
  {
    name: "Safe & Simple",
    desc: "Take fewer risks, dribble less, hold position.",
    patch: { passing: -1, dribbling: -1, hold_position: true, roam: false },
  },
  {
    name: "Expressive Runner",
    desc: "Dribble more, take more risks, roam from position, move into channels.",
    patch: { dribbling: 1, passing: 1, roam: true, hold_position: false, channels: true },
  },
  {
    name: "Aggressive Presser",
    desc: "Trigger press more often, tackle harder, mark tighter.",
    patch: { pressing: 1, tackling: 1, mark_tightly: true },
  },
  {
    name: "Early Crosser",
    desc: "Cross more often, hit early crosses from deep, stay wider.",
    patch: { crossing: 1, cross_from: "deep", width: 1, cutbacks: false },
  },
  {
    name: "Box Finisher",
    desc: "Shoot more often, get further forward, attack the box.",
    patch: { shooting: 1, forward_runs: 1, attack_space: "box", stay_back: false },
  },
];

export interface PlayerInstructionsModalProps {
  plan: SlotPlan;
  slotIndex: number;
  slot: Slot;
  oopSlot: Slot;
  targetLabel: string;
  catalogue: Catalogue;
  teamInstructions: Instructions;
  ratings?: Record<string, number>;
  likes?: string[];
  dislikes?: string[];
  opponents?: OpponentPlayer[];
  teammates: { slot: number; label: string; plan?: SlotPlan }[];
  disabled?: boolean;
  onSave: (next: SlotPlan) => void;
  onClose: () => void;
}

export default function PlayerInstructionsModal({
  plan,
  slotIndex,
  slot,
  oopSlot,
  targetLabel,
  catalogue,
  teamInstructions,
  ratings,
  likes,
  dislikes,
  opponents,
  teammates,
  disabled,
  onSave,
  onClose,
}: PlayerInstructionsModalProps) {
  const [draft, setDraft] = useState<SlotPlan>(() => ({
    ...plan,
    instructions: { ...defaultPlayerInstructions(), ...plan.instructions },
  }));
  const [history, setHistory] = useState<SlotPlan[]>([]);
  const [presetsOpen, setPresetsOpen] = useState(false);
  const [toast, setToast] = useState<string | null>(null);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  useEffect(() => {
    if (!toast) return;
    const t = window.setTimeout(() => setToast(null), 2600);
    return () => window.clearTimeout(t);
  }, [toast]);

  const ipRoles = useMemo(
    () => catalogue.roles.filter((r) => r.positions.includes(slot.position) && r.phase !== "out_of_possession"),
    [catalogue.roles, slot.position],
  );
  const oopRoles = useMemo(
    () => catalogue.roles.filter((r) => r.positions.includes(oopSlot.position) && r.phase !== "in_possession"),
    [catalogue.roles, oopSlot.position],
  );

  const ipEntry: RoleEntry | undefined = catalogue.roles.find((r) => r.role === draft.role);
  const effectiveOopRole =
    draft.oop_role ??
    (ipEntry && ipEntry.phase === "both" && ipEntry.positions.includes(oopSlot.position)
      ? draft.role
      : (catalogue.defaults.find(([p]) => p === oopSlot.position)?.[1] ?? draft.role));
  const oopEntry: RoleEntry | undefined = catalogue.roles.find((r) => r.role === effectiveOopRole);

  const allows = useMemo(() => new Set([...(ipEntry?.allows ?? []), ...(oopEntry?.allows ?? [])]), [ipEntry, oopEntry]);
  const roleDefaults: Record<string, string> = useMemo(
    () => ({ ...(ipEntry?.defaults ?? {}), ...(oopEntry?.defaults ?? {}) }),
    [ipEntry, oopEntry],
  );

  const pi = draft.instructions;
  const isKeeper = slot.position === "GK";

  const pushDraft = (next: SlotPlan, cleared?: string[]) => {
    setHistory((h) => [...h.slice(-24), draft]);
    setDraft(next);
    if (cleared && cleared.length > 0) {
      setToast(`Replaced ${cleared.join(" & ")}`);
    }
  };

  const patchPi = (patch: Partial<PlayerInstructions>) => {
    if (disabled) return;
    const { next, cleared } = applyPlayerInstructionChange(pi, patch);
    pushDraft({ ...draft, instructions: next }, cleared);
  };

  const toggleLean = (key: keyof PlayerInstructions, target: -1 | 1) => {
    const cur = (pi[key] as number | undefined) ?? 0;
    patchPi({ [key]: cur === target ? 0 : target } as Partial<PlayerInstructions>);
  };

  const undo = () => {
    if (history.length === 0) return;
    const prev = history[history.length - 1];
    setHistory((h) => h.slice(0, -1));
    setDraft(prev);
  };

  const revert = () => {
    setHistory((h) => [...h.slice(-24), draft]);
    setDraft({ ...plan, instructions: { ...defaultPlayerInstructions(), ...plan.instructions } });
    setToast("Reverted to saved instructions");
  };

  const clearAll = () => {
    pushDraft({ ...draft, instructions: defaultPlayerInstructions() });
    setToast("Cleared all custom instructions");
  };

  const applyPreset = (patch: Partial<PlayerInstructions>, label: string) => {
    // Only apply fields allowed by the current role(s)
    const filtered: Partial<PlayerInstructions> = {};
    const check = (allowKey: string, field: keyof PlayerInstructions) => {
      if (field in patch && allows.has(allowKey)) {
        (filtered as Record<string, unknown>)[field] = patch[field];
      }
    };
    check("passing", "passing");
    check("dribbling", "dribbling");
    check("shooting", "shooting");
    check("crossing", "crossing");
    check("cross_from", "cross_from");
    check("forward_runs", "forward_runs");
    check("width", "width");
    check("freedom", "hold_position");
    check("freedom", "roam");
    check("channels", "channels");
    check("pressing", "pressing");
    check("tackling", "tackling");
    check("mark_tightly", "mark_tightly");
    check("attack_space", "attack_space");
    check("stay_back", "stay_back");
    check("cutbacks", "cutbacks");
    const { next } = applyPlayerInstructionChange(defaultPlayerInstructions(), filtered);
    pushDraft({ ...draft, instructions: next });
    setPresetsOpen(false);
    setToast(`Applied preset: ${label}`);
  };

  const copyFromSlot = (otherPlan: SlotPlan, label: string) => {
    pushDraft({
      ...draft,
      instructions: { ...defaultPlayerInstructions(), ...otherPlan.instructions },
    });
    setPresetsOpen(false);
    setToast(`Copied instructions from ${label}`);
  };

  // Visual state helper for any button
  const btnState = (
    allowKey: string,
    isSelected: boolean,
    isRolePart: boolean,
    conflictKey: string,
    conflictVal: unknown,
    teamHint?: string,
  ): { cls: string; unavailable: boolean; tip: string } => {
    const unavailable = !allows.has(allowKey);
    if (unavailable) {
      return {
        cls: "is-unavailable",
        unavailable: true,
        tip: `Unavailable for ${ipEntry?.name ?? draft.role}${oopEntry && oopEntry.role !== ipEntry?.role ? ` / ${oopEntry.name}` : ""}`,
      };
    }
    const conflict = !isSelected ? playerOptionConflict(pi, conflictKey, conflictVal) : null;
    if (isSelected) {
      return {
        cls: "is-selected",
        unavailable: false,
        tip: teamHint ? `Selected · ${teamHint}` : "Selected (click to reset to role default)",
      };
    }
    if (conflict) {
      return {
        cls: "is-conflict",
        unavailable: false,
        tip: `Conflicting · ${conflict} on click`,
      };
    }
    if (isRolePart) {
      return {
        cls: "is-role",
        unavailable: false,
        tip: `Part of Role (${ipEntry?.name ?? draft.role})`,
      };
    }
    return {
      cls: "",
      unavailable: false,
      tip: teamHint ?? "",
    };
  };

  const pressWord = pi.pressing < 0 ? "Less Often" : pi.pressing > 0 ? "More Often" : roleDefaults.pressing === "1" ? "More Often (Role)" : roleDefaults.pressing === "-1" ? "Less Often (Role)" : "Standard";
  const passWord = pi.passing < 0 ? "Shorter / Fewer Risks" : pi.passing > 0 ? "Direct / More Risks" : roleDefaults.passing === "1" ? "More Risks (Role)" : roleDefaults.passing === "-1" ? "Fewer Risks (Role)" : "Standard";

  const roleOptionLabel = (r: RoleEntry) => {
    const fit = ratings?.[r.role];
    const like = likes?.includes(r.role) ? " ♥" : "";
    const dislike = dislikes?.includes(r.role) ? " ✕" : "";
    return `${r.name}${fit !== undefined ? ` (${fit})` : ""}${like}${dislike}`;
  };

  const teamOverridePassing =
    pi.passing > 0 && teamInstructions.directness < 42
      ? "Overrides team's Shorter Passing for this player"
      : pi.passing < 0 && teamInstructions.directness > 58
        ? "Overrides team's Direct Passing for this player"
        : undefined;
  const teamOverrideShooting =
    pi.shooting > 0 && teamInstructions.patience === "work_into_box"
      ? "Overrides team's Work Ball Into Box for this player"
      : pi.shooting < 0 && teamInstructions.shots === "more"
        ? "Overrides team's Shoot on Sight for this player"
        : undefined;

  // Compute interactive states for pitch diagrams
  const channelsState = btnState("channels", pi.channels, roleDefaults.channels === "true", "channels", !pi.channels);
  const holdUpState = btnState("hold_up", pi.hold_up, roleDefaults.hold_up === "true", "hold_up", !pi.hold_up);
  const holdPosState = btnState("freedom", pi.hold_position, roleDefaults.stay_back === "true", "hold_position", !pi.hold_position);
  const roamState = btnState("freedom", pi.roam, roleDefaults.roam === "true", "roam", !pi.roam);
  const markTightState = btnState("mark_tightly", pi.mark_tightly, roleDefaults.mark_tightly === "true", "mark_tightly", !pi.mark_tightly);
  const tackleHardState = btnState("tackling", pi.tackling > 0, roleDefaults.tackling === "1", "tackling", 1);
  const tackleEaseState = btnState("tackling", pi.tackling < 0, roleDefaults.tackling === "-1", "tackling", -1);
  const dribbleMoreState = btnState("dribbling", pi.dribbling > 0, roleDefaults.dribbling === "1", "dribbling", 1);
  const dribbleLessState = btnState("dribbling", pi.dribbling < 0, roleDefaults.dribbling === "-1", "dribbling", -1);
  const shootMoreState = btnState("shooting", pi.shooting > 0, roleDefaults.shooting === "1", "shooting", 1, teamOverrideShooting);
  const shootLessState = btnState("shooting", pi.shooting < 0, roleDefaults.shooting === "-1", "shooting", -1, teamOverrideShooting);
  const passRiskMoreState = btnState("passing", pi.passing > 0, roleDefaults.passing === "1", "passing", 1, teamOverridePassing);
  const passRiskLessState = btnState("passing", pi.passing < 0, roleDefaults.passing === "-1", "passing", -1, teamOverridePassing);
  const crossMoreState = btnState("crossing", pi.crossing > 0, roleDefaults.crossing === "1", "crossing", 1);
  const crossLessState = btnState("crossing", pi.crossing < 0, roleDefaults.crossing === "-1", "crossing", -1);
  const earlyCrossState = btnState("cross_from", pi.cross_from === "deep", roleDefaults.cross_from === "deep", "cross_from", "deep");
  const bylineCrossState = btnState("cross_from", pi.cross_from === "byline", roleDefaults.cross_from === "byline", "cross_from", "byline");
  const cutInsideState = btnState("dribble_direction", pi.dribble_direction === "cut_inside", roleDefaults.dribble_direction === "cut_inside", "dribble_direction", "cut_inside");
  const runWideState = btnState("dribble_direction", pi.dribble_direction === "run_wide", roleDefaults.dribble_direction === "run_wide", "dribble_direction", "run_wide");
  const cutbacksState = btnState("cutbacks", pi.cutbacks, false, "cutbacks", !pi.cutbacks);
  const fwdMoreState = btnState("forward_runs", pi.forward_runs > 0, roleDefaults.forward_runs === "1", "forward_runs", 1);
  const fwdLessState = btnState("forward_runs", pi.forward_runs < 0, roleDefaults.forward_runs === "-1", "forward_runs", -1);
  const stayWiderState = btnState("width", pi.width > 0, roleDefaults.width === "1", "width", 1);
  const sitNarrowState = btnState("width", pi.width < 0, roleDefaults.width === "-1", "width", -1);
  const stayBackState = btnState("stay_back", pi.stay_back, roleDefaults.stay_back === "true", "stay_back", !pi.stay_back);
  const dropDeepState = btnState("drop_deeper", pi.drop_deeper, false, "drop_deeper", !pi.drop_deeper);
  const thirdManState = btnState("third_man", pi.third_man, false, "third_man", !pi.third_man);
  const weakSideState = btnState("weak_side", pi.weak_side, false, "weak_side", !pi.weak_side);
  const stayFwdState = btnState("stay_forward", pi.stay_forward, roleDefaults.stay_forward === "true", "stay_forward", !pi.stay_forward);
  const shadowPmState = btnState("shadow_playmaker", pi.shadow_playmaker, false, "shadow_playmaker", !pi.shadow_playmaker);
  const coverFbState = btnState("cover_full_back", pi.cover_full_back, false, "cover_full_back", !pi.cover_full_back);
  const throughMoreState = btnState("through_balls", pi.through_balls > 0, roleDefaults.through_balls === "1", "through_balls", 1);
  const throughLessState = btnState("through_balls", pi.through_balls < 0, roleDefaults.through_balls === "-1", "through_balls", -1);

  return (
    <div className="pi-modal-backdrop" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="pi-modal" role="dialog" aria-modal="true" aria-label="Player Instructions">
        <header className="pi-modal-titlebar">
          <h2>PLAYER INSTRUCTIONS</h2>
          {toast && <span className="pi-toast">{toast}</span>}
          <button type="button" className="pi-close-x" onClick={onClose} aria-label="Close">
            ×
          </button>
        </header>

        {/* Top Role / OOP Role / Mentality / Target strip */}
        <section className="pi-header-strip">
          <div className="pi-header-fields">
            <label className="pi-field">
              <span className="pi-kicker">IN-POSSESSION ROLE</span>
              <select
                value={draft.role}
                disabled={disabled}
                onChange={(e) => pushDraft({ ...draft, role: e.target.value as TacticalRole })}
              >
                {ipRoles.map((r) => (
                  <option key={r.role} value={r.role}>
                    {roleOptionLabel(r)}
                  </option>
                ))}
              </select>
            </label>

            <label className="pi-field">
              <span className="pi-kicker">OUT-OF-POSSESSION ROLE</span>
              <select
                value={effectiveOopRole}
                disabled={disabled || oopRoles.length === 0}
                onChange={(e) => pushDraft({ ...draft, oop_role: e.target.value as TacticalRole })}
              >
                {oopRoles.map((r) => (
                  <option key={r.role} value={r.role}>
                    {roleOptionLabel(r)}
                  </option>
                ))}
              </select>
            </label>

            <div className="pi-field pi-readonly">
              <span className="pi-kicker">MENTALITY</span>
              <strong className="pi-mentality-val">{mentalityName(teamInstructions.mentality)}</strong>
            </div>

            <div className="pi-field pi-readonly">
              <span className="pi-kicker">INSTRUCTIONS FOR:</span>
              <strong className="pi-target-val">{targetLabel}</strong>
            </div>
          </div>

          {ipEntry && (
            <div className="pi-role-desc-box">
              <p>{ipEntry.description}</p>
              <p className="pi-role-move">
                <span>➚</span> {ipEntry.movement}
                {oopEntry && oopEntry.role !== ipEntry.role && (
                  <>
                    {" · "}
                    <strong>Without ball ({oopEntry.name}):</strong> {oopEntry.description}
                  </>
                )}
              </p>
            </div>
          )}
        </section>

        {/* Main 3-Column FM Grid */}
        <div className="pi-cols-3">
          {/* COLUMN 1: WHEN OPPOSITION HAS THE BALL */}
          <div className="pi-col">
            <h3 className="pi-col-head">WHEN OPPOSITION HAS THE BALL…</h3>

            <div className="pi-group">
              <span className="pi-subkicker">TRIGGER PRESS</span>
              <div className="pi-bar-label">{pressWord}</div>
              <div className={`pi-step-bar ${!allows.has("pressing") ? "is-unavailable" : ""}`}>
                {(
                  [
                    [-1, "Less"],
                    [0, "Default"],
                    [1, "More"],
                  ] as const
                ).map(([v, lbl]) => {
                  const sel = pi.pressing === v && v !== 0;
                  const roleDef = pi.pressing === 0 && roleDefaults.pressing === String(v);
                  return (
                    <button
                      key={v}
                      type="button"
                      disabled={disabled || !allows.has("pressing")}
                      className={`pi-step-seg ${sel ? "is-selected" : roleDef ? "is-role" : pi.pressing === 0 && v === 0 ? "is-neutral" : ""}`}
                      onClick={() => patchPi({ pressing: v })}
                      data-tip={`Trigger press: ${lbl}`}
                    >
                      {lbl}
                    </button>
                  );
                })}
              </div>

              <button
                type="button"
                className={`pi-btn ${markTightState.cls}`}
                disabled={disabled || markTightState.unavailable}
                data-tip={markTightState.tip}
                onClick={() => patchPi({ mark_tightly: !pi.mark_tightly })}
              >
                Mark Tighter
              </button>
            </div>

            <div className="pi-group">
              <span className="pi-subkicker">TACKLING</span>
              <button
                type="button"
                className={`pi-btn ${tackleHardState.cls}`}
                disabled={disabled || tackleHardState.unavailable}
                data-tip={tackleHardState.tip}
                onClick={() => toggleLean("tackling", 1)}
              >
                Tackle Harder
              </button>
              <button
                type="button"
                className={`pi-btn ${tackleEaseState.cls}`}
                disabled={disabled || tackleEaseState.unavailable}
                data-tip={tackleEaseState.tip}
                onClick={() => toggleLean("tackling", -1)}
              >
                Ease Off Tackles
              </button>
            </div>

            <div className="pi-group">
              <label className="pi-select-block">
                <span className="pi-subkicker">MARK SPECIFIC PLAYER</span>
                <select
                  disabled={disabled || !allows.has("mark") || !opponents?.length}
                  value={pi.mark_player ?? ""}
                  onChange={(e) => patchPi({ mark_player: e.target.value ? Number(e.target.value) : null })}
                >
                  <option value="">None</option>
                  {(opponents ?? []).map((o) => (
                    <option key={o.id} value={o.id}>
                      {o.position} · {o.name}
                    </option>
                  ))}
                </select>
              </label>

              <label className="pi-select-block">
                <span className="pi-subkicker">MARK SPECIFIC POSITION</span>
                <select
                  disabled={disabled || !allows.has("mark")}
                  value={pi.mark_position ?? ""}
                  onChange={(e) => patchPi({ mark_position: (e.target.value || null) as Position | null })}
                >
                  <option value="">None</option>
                  {POSITIONS.filter((p) => p !== "GK").map((p) => (
                    <option key={p} value={p}>
                      {p}
                    </option>
                  ))}
                </select>
              </label>
            </div>

            {!isKeeper && (
              <div className="pi-group pi-adv-group">
                <span className="pi-subkicker">ADVANCED DEFENDING</span>
                <label className="pi-select-block">
                  <span className="pi-mini-lbl">Press Specific Player</span>
                  <select
                    disabled={disabled || !allows.has("press_player") || !opponents?.length}
                    value={pi.press_player ?? ""}
                    onChange={(e) => patchPi({ press_player: e.target.value ? Number(e.target.value) : null })}
                  >
                    <option value="">None</option>
                    {(opponents ?? []).map((o) => (
                      <option key={o.id} value={o.id}>
                        {o.position} · {o.name}
                      </option>
                    ))}
                  </select>
                </label>

                <label className="pi-select-block">
                  <span className="pi-mini-lbl">Protect Teammate</span>
                  <select
                    disabled={disabled || !allows.has("protect")}
                    value={pi.protect ?? ""}
                    onChange={(e) => patchPi({ protect: e.target.value === "" ? null : Number(e.target.value) })}
                  >
                    <option value="">None</option>
                    {teammates
                      .filter((t) => t.slot !== slotIndex)
                      .map((t) => (
                        <option key={t.slot} value={t.slot}>
                          {t.label}
                        </option>
                      ))}
                  </select>
                </label>

                <div className="pi-btn-stack">
                  <button
                    type="button"
                    className={`pi-btn ${shadowPmState.cls}`}
                    disabled={disabled || shadowPmState.unavailable}
                    data-tip={shadowPmState.tip || "Follow the opponent's playmaker to deny them space."}
                    onClick={() => patchPi({ shadow_playmaker: !pi.shadow_playmaker })}
                  >
                    Shadow Playmaker
                  </button>
                  <button
                    type="button"
                    className={`pi-btn ${coverFbState.cls}`}
                    disabled={disabled || coverFbState.unavailable}
                    data-tip={coverFbState.tip || "Drop back into the full-back slot when they push up."}
                    onClick={() => patchPi({ cover_full_back: !pi.cover_full_back })}
                  >
                    Cover Full-Back
                  </button>
                  <button
                    type="button"
                    className={`pi-btn ${stayFwdState.cls}`}
                    disabled={disabled || stayFwdState.unavailable}
                    data-tip={stayFwdState.tip || "Stay up the pitch when defending as a counter-attacking outlet."}
                    onClick={() => patchPi({ stay_forward: !pi.stay_forward })}
                  >
                    Stay Forward
                  </button>
                </div>
              </div>
            )}
          </div>

          {/* COLUMN 2: WHEN TEAM HAS THE BALL */}
          <div className="pi-col">
            <h3 className="pi-col-head">WHEN TEAM HAS THE BALL…</h3>

            {/* Interactive Off-Ball Pitch Diagram */}
            <div className="pi-diagram-card">
              <svg viewBox="0 0 180 120" className="pi-diagram-svg" aria-hidden="true">
                <rect x="4" y="4" width="172" height="112" rx="4" fill="#181b20" stroke="rgba(255,255,255,0.12)" />
                {/* Penalty area + D */}
                <rect x="38" y="4" width="104" height="36" fill="none" stroke="rgba(255,255,255,0.16)" strokeWidth="1.2" />
                <path d="M68 40 A22 22 0 0 0 112 40" fill="none" stroke="rgba(255,255,255,0.16)" strokeWidth="1.2" />
                <circle cx="90" cy="24" r="1.8" fill="rgba(255,255,255,0.28)" />

                {/* Channel highlight zones */}
                {(pi.channels || roleDefaults.channels === "true") && (
                  <>
                    <path
                      d="M42 44 L64 44 L60 100 L30 100 Z"
                      fill={pi.channels ? "rgba(34,197,94,0.22)" : "rgba(132,204,22,0.18)"}
                      stroke={pi.channels ? "#22c55e" : "#84cc16"}
                      strokeWidth="1"
                      strokeDasharray="3 2"
                    />
                    <path
                      d="M116 44 L138 44 L150 100 L120 100 Z"
                      fill={pi.channels ? "rgba(34,197,94,0.22)" : "rgba(132,204,22,0.18)"}
                      stroke={pi.channels ? "#22c55e" : "#84cc16"}
                      strokeWidth="1"
                      strokeDasharray="3 2"
                    />
                  </>
                )}

                {/* Forward / Drop arrows */}
                {(pi.forward_runs > 0 || pi.attack_space === "box") && (
                  <path d="M90 62 V26 M84 34 L90 25 L96 34" fill="none" stroke="#22c55e" strokeWidth="2.4" strokeLinecap="round" />
                )}
                {(pi.drop_deeper || pi.stay_back || pi.forward_runs < 0) && (
                  <path d="M90 74 V104 M84 96 L90 105 L96 96" fill="none" stroke="#38bdf8" strokeWidth="2.2" strokeLinecap="round" />
                )}

                {/* Width arrows */}
                {pi.width > 0 && (
                  <>
                    <path d="M76 68 H24 M32 63 L24 68 L32 73" fill="none" stroke="#22c55e" strokeWidth="2" strokeLinecap="round" />
                    <path d="M104 68 H156 M148 63 L156 68 L148 73" fill="none" stroke="#22c55e" strokeWidth="2" strokeLinecap="round" />
                  </>
                )}
                {pi.width < 0 && (
                  <>
                    <path d="M36 68 H74 M66 63 L74 68 L66 73" fill="none" stroke="#22c55e" strokeWidth="2" strokeLinecap="round" />
                    <path d="M144 68 H106 M114 63 L106 68 L114 73" fill="none" stroke="#22c55e" strokeWidth="2" strokeLinecap="round" />
                  </>
                )}

                {/* Roam ring */}
                {pi.roam && (
                  <circle cx="90" cy="68" r="24" fill="none" stroke="#22c55e" strokeWidth="1.4" strokeDasharray="4 3" />
                )}

                {/* Player marker */}
                <circle cx="90" cy="68" r="6.5" fill="#dc2626" stroke="#22c55e" strokeWidth="2" />
              </svg>

              <button
                type="button"
                className={`pi-btn ${channelsState.cls}`}
                disabled={disabled || channelsState.unavailable}
                data-tip={channelsState.tip || "Drift into the gaps between full-back and centre-back."}
                onClick={() => patchPi({ channels: !pi.channels })}
              >
                Move Into Channels
              </button>
            </div>

            <div className="pi-group">
              <span className="pi-subkicker">FREEDOM OF MOVEMENT</span>
              <button
                type="button"
                className={`pi-btn ${holdPosState.cls}`}
                disabled={disabled || holdPosState.unavailable}
                data-tip={holdPosState.tip}
                onClick={() => patchPi({ hold_position: !pi.hold_position })}
              >
                Hold Position
              </button>
              <button
                type="button"
                className={`pi-btn ${roamState.cls}`}
                disabled={disabled || roamState.unavailable}
                data-tip={roamState.tip}
                onClick={() => patchPi({ roam: !pi.roam })}
              >
                Roam From Position
              </button>
            </div>

            <div className="pi-group">
              <span className="pi-subkicker">RUNS &amp; POSITIONING</span>
              <div className="pi-btn-pair">
                <button
                  type="button"
                  className={`pi-btn ${fwdMoreState.cls}`}
                  disabled={disabled || fwdMoreState.unavailable}
                  data-tip={fwdMoreState.tip}
                  onClick={() => toggleLean("forward_runs", 1)}
                >
                  Get Further Forward
                </button>
                <button
                  type="button"
                  className={`pi-btn ${fwdLessState.cls}`}
                  disabled={disabled || fwdLessState.unavailable}
                  data-tip={fwdLessState.tip}
                  onClick={() => toggleLean("forward_runs", -1)}
                >
                  Fewer Forward Runs
                </button>
              </div>
              <div className="pi-btn-pair">
                <button
                  type="button"
                  className={`pi-btn ${stayWiderState.cls}`}
                  disabled={disabled || stayWiderState.unavailable}
                  data-tip={stayWiderState.tip}
                  onClick={() => toggleLean("width", 1)}
                >
                  Stay Wider
                </button>
                <button
                  type="button"
                  className={`pi-btn ${sitNarrowState.cls}`}
                  disabled={disabled || sitNarrowState.unavailable}
                  data-tip={sitNarrowState.tip}
                  onClick={() => toggleLean("width", -1)}
                >
                  Sit Narrower
                </button>
              </div>
            </div>

            {!isKeeper && (
              <div className="pi-group pi-adv-group">
                <span className="pi-subkicker">ADVANCED MOVEMENT &amp; SHAPE</span>
                <div className="pi-btn-pair">
                  <button
                    type="button"
                    className={`pi-btn ${stayBackState.cls}`}
                    disabled={disabled || stayBackState.unavailable}
                    data-tip={stayBackState.tip}
                    onClick={() => patchPi({ stay_back: !pi.stay_back })}
                  >
                    Stay Back
                  </button>
                  <button
                    type="button"
                    className={`pi-btn ${dropDeepState.cls}`}
                    disabled={disabled || dropDeepState.unavailable}
                    data-tip={dropDeepState.tip}
                    onClick={() => patchPi({ drop_deeper: !pi.drop_deeper })}
                  >
                    Drop Deeper
                  </button>
                </div>
                <div className="pi-btn-pair">
                  <button
                    type="button"
                    className={`pi-btn ${thirdManState.cls}`}
                    disabled={disabled || thirdManState.unavailable}
                    data-tip={thirdManState.tip || "Run beyond when a teammate lays the ball off."}
                    onClick={() => patchPi({ third_man: !pi.third_man })}
                  >
                    Third-Man Runs
                  </button>
                  <button
                    type="button"
                    className={`pi-btn ${weakSideState.cls}`}
                    disabled={disabled || weakSideState.unavailable}
                    data-tip={weakSideState.tip || "Hold position on the far side ready for a switch."}
                    onClick={() => patchPi({ weak_side: !pi.weak_side })}
                  >
                    Wait On Far Side
                  </button>
                </div>

                <label className="pi-select-block">
                  <span className="pi-mini-lbl">Attack Space</span>
                  <select
                    disabled={disabled || !allows.has("attack_space")}
                    value={pi.attack_space}
                    onChange={(e) => patchPi({ attack_space: e.target.value as AttackSpace })}
                  >
                    <option value="auto">Role Default</option>
                    <option value="half_space">Half-Space</option>
                    <option value="wide">Wide</option>
                    <option value="box">The Box</option>
                  </select>
                </label>

                <label className="pi-select-block">
                  <span className="pi-mini-lbl">Stay In Zone</span>
                  <select
                    disabled={disabled || !allows.has("zone")}
                    value={zoneKey(pi.zone)}
                    onChange={(e) => {
                      const z = ZONES.find(([k]) => k === e.target.value)?.[2];
                      patchPi({ zone: z ? { x0: z[0], x1: z[1], y0: z[2], y1: z[3] } : null });
                    }}
                  >
                    {ZONES.map(([k, lbl]) => (
                      <option key={k} value={k}>
                        {lbl}
                      </option>
                    ))}
                    {zoneKey(pi.zone) === "custom" && <option value="custom">Custom Area</option>}
                  </select>
                </label>

                <div className="pi-mini-seg-row">
                  <span className="pi-mini-lbl">Energy Effort</span>
                  <div className="pi-step-bar compact">
                    {(
                      [
                        [-1, "Conserve"],
                        [0, "Auto"],
                        [1, "Push"],
                      ] as const
                    ).map(([v, lbl]) => (
                      <button
                        key={v}
                        type="button"
                        disabled={disabled || !allows.has("effort")}
                        className={`pi-step-seg ${(pi.effort ?? 0) === v && v !== 0 ? "is-selected" : (pi.effort ?? 0) === 0 && v === 0 ? "is-neutral" : ""}`}
                        onClick={() => patchPi({ effort: v })}
                      >
                        {lbl}
                      </button>
                    ))}
                  </div>
                </div>
              </div>
            )}
          </div>

          {/* COLUMN 3: WHEN PLAYER HAS THE BALL */}
          <div className="pi-col pi-col-wide">
            <h3 className="pi-col-head">WHEN PLAYER HAS THE BALL…</h3>

            <div className="pi-ball-split">
              {/* Left sub-column: On-Ball Diagram + Passing Directness + Crossing */}
              <div className="pi-ball-left">
                <div className="pi-diagram-card">
                  <button
                    type="button"
                    className={`pi-holdup-pitch ${holdUpState.cls}`}
                    disabled={disabled || holdUpState.unavailable}
                    data-tip={holdUpState.tip || "Shield the ball and wait for teammates to arrive."}
                    onClick={() => patchPi({ hold_up: !pi.hold_up })}
                  >
                    <svg viewBox="0 0 180 116" className="pi-diagram-svg" aria-hidden="true">
                      <rect x="4" y="4" width="172" height="108" rx="4" fill="#181b20" stroke="rgba(255,255,255,0.12)" />
                      <rect x="38" y="4" width="104" height="32" fill="none" stroke="rgba(255,255,255,0.16)" strokeWidth="1.2" />
                      <circle cx="90" cy="20" r="1.8" fill="rgba(255,255,255,0.28)" />
                      {/* Hold Up Ball semicircle (FM Pic 2 style!) */}
                      <path
                        d="M32 42 A58 58 0 0 0 148 42 Z"
                        className="pi-holdup-arc"
                      />
                      <text x="90" y="74" textAnchor="middle" className="pi-holdup-text">
                        Hold Up Ball
                      </text>
                      {/* Cut inside / Run wide / Early cross overlays */}
                      {pi.dribble_direction === "cut_inside" && (
                        <path d="M52 44 Q72 28 86 24" fill="none" stroke="#22c55e" strokeWidth="2.2" />
                      )}
                      {pi.dribble_direction === "run_wide" && (
                        <path d="M90 42 Q128 36 154 22" fill="none" stroke="#22c55e" strokeWidth="2.2" />
                      )}
                      {pi.cross_from === "deep" && (
                        <path d="M22 92 Q54 44 90 22" fill="none" stroke="#facc15" strokeWidth="2.2" strokeDasharray="4 2" />
                      )}
                      <circle cx="90" cy="42" r="6" fill="#dc2626" stroke="#22c55e" strokeWidth="2" />
                    </svg>
                  </button>
                </div>

                <div className="pi-group">
                  <span className="pi-subkicker">PASSING DIRECTNESS</span>
                  <div className="pi-bar-label">{passWord}</div>
                  <div className={`pi-step-bar ${!allows.has("passing") ? "is-unavailable" : ""}`}>
                    {(
                      [
                        [-1, "Shorter"],
                        [0, "Default"],
                        [1, "More Direct"],
                      ] as const
                    ).map(([v, lbl]) => {
                      const sel = pi.passing === v && v !== 0;
                      const roleDef = pi.passing === 0 && roleDefaults.passing === String(v);
                      return (
                        <button
                          key={v}
                          type="button"
                          disabled={disabled || !allows.has("passing")}
                          className={`pi-step-seg ${sel ? "is-selected" : roleDef ? "is-role" : pi.passing === 0 && v === 0 ? "is-neutral" : ""}`}
                          onClick={() => patchPi({ passing: v })}
                        >
                          {lbl}
                        </button>
                      );
                    })}
                  </div>
                </div>

                <div className="pi-group">
                  <span className="pi-subkicker">CROSSING &amp; DELIVERY</span>
                  <div className="pi-btn-pair">
                    <button
                      type="button"
                      className={`pi-btn ${crossMoreState.cls}`}
                      disabled={disabled || crossMoreState.unavailable}
                      data-tip={crossMoreState.tip}
                      onClick={() => toggleLean("crossing", 1)}
                    >
                      Cross More
                    </button>
                    <button
                      type="button"
                      className={`pi-btn ${crossLessState.cls}`}
                      disabled={disabled || crossLessState.unavailable}
                      data-tip={crossLessState.tip}
                      onClick={() => toggleLean("crossing", -1)}
                    >
                      Cross Less
                    </button>
                  </div>
                  <div className="pi-btn-pair">
                    <button
                      type="button"
                      className={`pi-btn ${earlyCrossState.cls}`}
                      disabled={disabled || earlyCrossState.unavailable}
                      data-tip={earlyCrossState.tip || "Whip early crosses from deeper before the defence sets."}
                      onClick={() => patchPi({ cross_from: pi.cross_from === "deep" ? "standard" : "deep" })}
                    >
                      Hit Early Crosses
                    </button>
                    <button
                      type="button"
                      className={`pi-btn ${bylineCrossState.cls}`}
                      disabled={disabled || bylineCrossState.unavailable}
                      data-tip={bylineCrossState.tip || "Drive all the way to the byline before crossing."}
                      onClick={() => patchPi({ cross_from: pi.cross_from === "byline" ? "standard" : "byline" })}
                    >
                      Cross From Byline
                    </button>
                  </div>
                  <button
                    type="button"
                    className={`pi-btn ${cutbacksState.cls}`}
                    disabled={disabled || cutbacksState.unavailable}
                    data-tip={cutbacksState.tip || "Pull the ball back from the byline instead of crossing high."}
                    onClick={() => patchPi({ cutbacks: !pi.cutbacks })}
                  >
                    Look For Cutbacks
                  </button>
                  <label className="pi-select-block">
                    <span className="pi-mini-lbl">Aim Crosses At</span>
                    <select
                      disabled={disabled || !allows.has("cross_target")}
                      value={pi.cross_target}
                      onChange={(e) => patchPi({ cross_target: e.target.value as CrossTarget })}
                    >
                      <option value="any">Anywhere</option>
                      <option value="near_post">Near Post</option>
                      <option value="centre">Centre</option>
                      <option value="far_post">Far Post</option>
                      <option value="target_forward">Target Forward</option>
                    </select>
                  </label>
                </div>
              </div>

              {/* Right sub-column: Dribbling, Shooting, Passing Risks, Through Balls */}
              <div className="pi-ball-right">
                <div className="pi-group">
                  <span className="pi-subkicker">DRIBBLING</span>
                  <button
                    type="button"
                    className={`pi-btn ${dribbleMoreState.cls}`}
                    disabled={disabled || dribbleMoreState.unavailable}
                    data-tip={dribbleMoreState.tip}
                    onClick={() => toggleLean("dribbling", 1)}
                  >
                    Dribble More
                  </button>
                  <button
                    type="button"
                    className={`pi-btn ${dribbleLessState.cls}`}
                    disabled={disabled || dribbleLessState.unavailable}
                    data-tip={dribbleLessState.tip}
                    onClick={() => toggleLean("dribbling", -1)}
                  >
                    Dribble Less
                  </button>
                  <button
                    type="button"
                    className={`pi-btn ${cutInsideState.cls}`}
                    disabled={disabled || cutInsideState.unavailable}
                    data-tip={cutInsideState.tip || "Carry the ball inside onto the stronger foot."}
                    onClick={() => patchPi({ dribble_direction: pi.dribble_direction === "cut_inside" ? "standard" : "cut_inside" })}
                  >
                    Cut Inside With Ball
                  </button>
                  <button
                    type="button"
                    className={`pi-btn ${runWideState.cls}`}
                    disabled={disabled || runWideState.unavailable}
                    data-tip={runWideState.tip || "Take defenders down the outside toward the byline."}
                    onClick={() => patchPi({ dribble_direction: pi.dribble_direction === "run_wide" ? "standard" : "run_wide" })}
                  >
                    Run Wide With Ball
                  </button>
                </div>

                <div className="pi-group">
                  <span className="pi-subkicker">SHOOTING</span>
                  <button
                    type="button"
                    className={`pi-btn ${shootMoreState.cls}`}
                    disabled={disabled || shootMoreState.unavailable}
                    data-tip={shootMoreState.tip}
                    onClick={() => toggleLean("shooting", 1)}
                  >
                    Shoot More Often
                  </button>
                  <button
                    type="button"
                    className={`pi-btn ${shootLessState.cls}`}
                    disabled={disabled || shootLessState.unavailable}
                    data-tip={shootLessState.tip}
                    onClick={() => toggleLean("shooting", -1)}
                  >
                    Shoot Less Often
                  </button>
                </div>

                <div className="pi-group">
                  <span className="pi-subkicker">PASSING RISKS</span>
                  <button
                    type="button"
                    className={`pi-btn ${passRiskMoreState.cls}`}
                    disabled={disabled || passRiskMoreState.unavailable}
                    data-tip={passRiskMoreState.tip}
                    onClick={() => toggleLean("passing", 1)}
                  >
                    Take More Risks
                  </button>
                  <button
                    type="button"
                    className={`pi-btn ${passRiskLessState.cls}`}
                    disabled={disabled || passRiskLessState.unavailable}
                    data-tip={passRiskLessState.tip}
                    onClick={() => toggleLean("passing", -1)}
                  >
                    Take Fewer Risks
                  </button>
                </div>

                <div className="pi-group">
                  <span className="pi-subkicker">THROUGH BALLS</span>
                  <button
                    type="button"
                    className={`pi-btn ${throughMoreState.cls}`}
                    disabled={disabled || throughMoreState.unavailable}
                    data-tip={throughMoreState.tip}
                    onClick={() => toggleLean("through_balls", 1)}
                  >
                    More Through Balls
                  </button>
                  <button
                    type="button"
                    className={`pi-btn ${throughLessState.cls}`}
                    disabled={disabled || throughLessState.unavailable}
                    data-tip={throughLessState.tip}
                    onClick={() => toggleLean("through_balls", -1)}
                  >
                    Fewer Through Balls
                  </button>
                </div>
              </div>
            </div>
          </div>
        </div>

        {/* Bottom Legend + Action Bar (FM Pic 2) */}
        <footer className="pi-modal-footer">
          <div className="pi-legend">
            <span><i className="pi-dot selected" /> Selected</span>
            <span><i className="pi-dot role" /> Part Of Role</span>
            <span><i className="pi-dot conflict" /> Conflicting (Auto-replaces)</span>
            <span><i className="pi-dot unavail" /> Unavailable</span>
          </div>

          <div className="pi-footer-actions">
            <button
              type="button"
              className="pi-act-ok"
              disabled={disabled}
              onClick={() => {
                onSave(draft);
                onClose();
              }}
            >
              ✓ Ok
            </button>
            <button type="button" className="pi-act-btn" onClick={onClose}>
              Cancel
            </button>
            <button type="button" className="pi-act-btn" disabled={disabled || history.length === 0} onClick={undo}>
              Undo
            </button>
            <button type="button" className="pi-act-btn" disabled={disabled} onClick={revert}>
              Revert
            </button>
            <button type="button" className="pi-act-btn" disabled={disabled} onClick={clearAll}>
              Clear
            </button>

            <div className="pi-presets-wrap">
              <button
                type="button"
                className="pi-act-btn"
                disabled={disabled}
                onClick={() => setPresetsOpen((o) => !o)}
              >
                Presets… ▾
              </button>
              {presetsOpen && (
                <div className="pi-presets-menu" role="menu">
                  <div className="pi-presets-kicker">QUICK ARCHETYPES</div>
                  {QUICK_PRESETS.map((p) => (
                    <button
                      key={p.name}
                      type="button"
                      role="menuitem"
                      onClick={() => applyPreset(p.patch, p.name)}
                      data-tip={p.desc}
                    >
                      <strong>{p.name}</strong>
                      <small>{p.desc}</small>
                    </button>
                  ))}
                  {teammates.some((t) => t.slot !== slotIndex && t.plan) && (
                    <>
                      <div className="pi-presets-kicker">COPY FROM SLOT</div>
                      {teammates
                        .filter((t) => t.slot !== slotIndex && t.plan)
                        .map((t) => (
                          <button
                            key={t.slot}
                            type="button"
                            role="menuitem"
                            onClick={() => copyFromSlot(t.plan!, t.label)}
                          >
                            {t.label}
                          </button>
                        ))}
                    </>
                  )}
                </div>
              )}
            </div>
          </div>
        </footer>
      </div>
    </div>
  );
}
