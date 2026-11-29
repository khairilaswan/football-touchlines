// A player's roles (with and without the ball) and player instructions,
// edited with the main game's own tactics controls, so the lab offers
// exactly the roles and instructions the game does.
import { useState } from "react";
import Modal from "../../ui/Modal";
import { PlanEditor } from "../../screens/career/tactics/controls";
import { RunPicker } from "../../screens/career/tactics/TacticsPlus";
import "../../screens/career/tactics/tactics-v2.css";
import type { Catalogue as TacticsCatalogue, Id, PlayerInstructions, Position, Slot, SlotPlan } from "../../types";

/** Every player instruction left to the role, as the game's defaults have it. */
export const NO_INSTRUCTIONS: PlayerInstructions = {
  shooting: 0,
  dribbling: 0,
  passing: 0,
  crossing: 0,
  forward_runs: 0,
  width: 0,
  channels: false,
  hold_position: false,
  roam: false,
  dribble_direction: "standard",
  hold_up: false,
  cross_from: "standard",
  cross_target: "any",
  pressing: 0,
  tackling: 0,
  mark_tightly: false,
  mark_position: null,
  mark_player: null,
  stay_back: false,
  attack_space: "auto",
  through_balls: 0,
  cutbacks: false,
  weak_side: false,
  third_man: false,
  stay_forward: false,
  drop_deeper: false,
  press_player: null,
  protect: null,
  shadow_playmaker: false,
  cover_full_back: false,
  zone: null,
  run: null,
  effort: 0,
};

/** Whether one instruction is set (the game has a few more than this file names: they count when on). */
const isSet = (k: string, v: unknown) => {
  if (!(k in NO_INSTRUCTIONS)) return v !== false && v != null;
  const none = (NO_INSTRUCTIONS as unknown as Record<string, unknown>)[k];
  return v !== undefined && JSON.stringify(v) !== JSON.stringify(none);
};

/** How many of a plan's player instructions are set. */
export function instructionCount(plan: SlotPlan | undefined): number {
  if (!plan?.instructions) return 0;
  return Object.entries(plan.instructions).filter(([k, v]) => isSet(k, v)).length;
}

/** The roles in a slot as words: "Ball-playing defender", or both phases' when they differ. */
export function roleWords(plan: SlotPlan | undefined, tcat: TacticsCatalogue | null): string {
  if (!plan || !tcat) return "";
  const name = (r: string) => tcat.roles.find((x) => x.role === r)?.name ?? r.replace(/_/g, " ");
  const ip = plan.custom?.name ?? name(plan.role);
  return plan.oop_role && plan.oop_role !== plan.role ? `${ip} / ${name(plan.oop_role)}` : ip;
}

export default function PlanDialog({
  title,
  plan: start,
  tcat,
  slot,
  oopPosition,
  ratings,
  likes,
  dislikes,
  opponents,
  teammates,
  applyLabel = "Apply",
  onApply,
  onClose,
}: {
  title: string;
  plan: SlotPlan;
  tcat: TacticsCatalogue;
  /** The slot in the shape with the ball (its position, and where a drawn run starts). */
  slot: Slot;
  oopPosition: Position;
  ratings?: Record<string, number>;
  likes?: string[];
  dislikes?: string[];
  opponents?: { id: Id; name: string; position: Position }[];
  teammates?: { slot: number; label: string }[];
  applyLabel?: string;
  /** `roles` is true when either role changed, not only the instructions. */
  onApply: (plan: SlotPlan, roles: boolean) => void;
  onClose: () => void;
}) {
  const [plan, setPlan] = useState<SlotPlan>(start);
  const dirty = JSON.stringify(plan) !== JSON.stringify(start);
  const rolesChanged = plan.role !== start.role || (plan.oop_role ?? null) !== (start.oop_role ?? null);
  const set = instructionCount(plan);
  return (
    <Modal
      title={title}
      onClose={onClose}
      size="wide"
      footer={
        <div className="lab-row">
          <span className="muted small">{set === 0 ? "No player instructions: the role decides." : `${set} player instruction${set === 1 ? "" : "s"} set.`}</span>
          <span className="ds-status-fill" />
          <button className="secondary" disabled={set === 0} onClick={() => setPlan({ ...plan, instructions: clearInstructions(plan.instructions) })} title="Back to the role's defaults">
            Clear instructions
          </button>
          <button className="secondary" onClick={onClose}>
            Cancel
          </button>
          <button disabled={!dirty} onClick={() => (onApply(plan, rolesChanged), onClose())}>
            {applyLabel}
          </button>
        </div>
      }
    >
      <PlanEditor
        plan={plan}
        roles={tcat.roles}
        defaults={tcat.defaults}
        position={slot.position}
        oopPosition={oopPosition}
        ratings={ratings}
        likes={likes}
        dislikes={dislikes}
        opponents={opponents}
        teammates={teammates}
        onChange={setPlan}
      />
      {slot.position !== "GK" && <RunPicker plan={plan} slot={slot} onChange={setPlan} />}
    </Modal>
  );
}

/** Every instruction back to "leave it to the role". */
function clearInstructions(pi: PlayerInstructions): PlayerInstructions {
  const out: Record<string, unknown> = { ...NO_INSTRUCTIONS };
  // The game's other instructions (drawing fouls, time-wasting, targeting a player) go off too.
  for (const [k, v] of Object.entries(pi)) if (!(k in NO_INSTRUCTIONS) && typeof v === "boolean") out[k] = false;
  return out as unknown as PlayerInstructions;
}
