import type { DeepReport } from "./types";

export interface MedicalActionDescriptor {
  /** True when a real in-person physical medical is permitted (free agent, active trial, or agreed transfer fee). */
  canPhysicalMedical: boolean;
  /** Button label shown before the check is run. */
  buttonLabel: string;
  /** Short explanation clarifying why this is a physical medical vs a records review. */
  explanation: string;
}

/**
 * Real-world football rule: a club cannot run an in-person physical medical on a player
 * contracted to another club without permission (granted once a fee/loan is agreed,
 * while the player is on trial, or when the player is a free agent).
 * Before agreement, the medical department can only review public injury records and workload.
 */
export function describeMedicalAction(
  r: Pick<DeepReport, "player" | "trial" | "medical" | "costs">,
  formatMoney: (n: number) => string,
): MedicalActionDescriptor {
  const isFreeAgent = r.player.club_id === null || r.player.club_id === 0 || !r.player.club;
  const onTrial = Boolean(r.trial);
  const canPhysical =
    r.medical.can_physical_medical !== undefined
      ? r.medical.can_physical_medical
      : isFreeAgent || onTrial;

  const costText = formatMoney(r.costs.medical);
  if (canPhysical) {
    const reason = isFreeAgent
      ? "As a free agent, he can attend an in-person medical at your training ground."
      : onTrial
        ? "He is currently on trial with your squad, so your doctors can examine him directly."
        : "With transfer terms agreed, the selling club has granted permission for a full physical medical.";
    return {
      canPhysicalMedical: true,
      buttonLabel: `Run physical medical (${costText})`,
      explanation: reason,
    };
  }

  return {
    canPhysicalMedical: false,
    buttonLabel: `Review injury records (${costText})`,
    explanation: `Contracted to ${r.player.club} — a physical medical requires an agreed fee, a trial, or free-agent status. Your medical team can review public injury records and match workload instead.`,
  };
}
