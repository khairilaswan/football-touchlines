import type { Talks } from "./TeamTalk";

export type PostMatchStepId = "report" | "dressing_room" | "tunnel";
export type ReportSubView = "summary" | "players" | "whistle";

export interface PostMatchStepInfo {
  id: PostMatchStepId;
  step: number;
  label: string;
  statusText: string | null;
  done: boolean;
  /** True when this step has an active manager duty waiting to be addressed. */
  attention: boolean;
}

export interface PostMatchSequenceState {
  controls: boolean;
  hasTunnel: boolean;
  whistleCount: number;
  talked: boolean;
  individualTalkCount: number;
  tunnelTotal: number;
  tunnelDone: number;
}

export interface PostMatchPrimaryCta {
  label: string;
  intent: "advance" | "finish";
  targetStep: PostMatchStepId | null;
}

/** Returns how many individual players were addressed during the post-match talk. */
export function countIndividualTalks(talks: Pick<Talks, "players">): number {
  return Object.keys(talks.players ?? {}).length;
}

/** Returns true once the manager (or an invited speaker) has spoken in the post-match dressing room. */
export function hasGivenPostMatchTalk(
  talks: Pick<Talks, "team" | "players" | "guest">,
): boolean {
  return Boolean(talks.team) || countIndividualTalks(talks) > 0 || Boolean(talks.guest);
}

/**
 * Builds the ordered post-match sequence mirroring the pre-match stepper:
 *  - Manager controlling a side: Report & Pitch -> Dressing Room (-> In the Tunnel when encounters exist).
 *  - Spectator (controls = false): Full-Time Report only.
 */
export function buildPostMatchSteps(
  state: PostMatchSequenceState,
): PostMatchStepInfo[] {
  if (!state.controls) {
    return [
      {
        id: "report",
        step: 1,
        label: "Full-Time Report",
        statusText: null,
        done: false,
        attention: false,
      },
    ];
  }

  const steps: PostMatchStepInfo[] = [
    {
      id: "report",
      step: 1,
      label: "Report & Pitch",
      statusText:
        state.whistleCount > 0
          ? `${state.whistleCount} pitch ${state.whistleCount === 1 ? "action" : "actions"}`
          : null,
      done: state.whistleCount > 0,
      attention: false,
    },
    {
      id: "dressing_room",
      step: 2,
      label: "Dressing Room",
      statusText: state.talked
        ? state.individualTalkCount > 0
          ? `Spoken · ${state.individualTalkCount} 1-on-1`
          : "Spoken"
        : "Waiting",
      done: state.talked,
      attention: !state.talked,
    },
  ];

  if (state.hasTunnel && state.tunnelTotal > 0) {
    const allDone = state.tunnelDone >= state.tunnelTotal;
    steps.push({
      id: "tunnel",
      step: 3,
      label: "In the Tunnel",
      statusText: allDone
        ? "Done"
        : state.tunnelDone > 0
          ? `${state.tunnelDone}/${state.tunnelTotal} spoken`
          : `${state.tunnelTotal} waiting`,
      done: allDone,
      attention: !allDone,
    });
  }

  return steps;
}

/** Ensures the active step always resolves to an available step in the current sequence. */
export function resolveActivePostMatchStep(
  steps: readonly PostMatchStepInfo[],
  current: PostMatchStepId,
): PostMatchStepId {
  if (steps.some((s) => s.id === current)) return current;
  return steps[steps.length - 1]?.id ?? "report";
}

export function nextPostMatchStep(
  steps: readonly PostMatchStepInfo[],
  current: PostMatchStepId,
): PostMatchStepId | null {
  const idx = steps.findIndex((s) => s.id === current);
  if (idx < 0 || idx >= steps.length - 1) return null;
  return steps[idx + 1].id;
}

export function prevPostMatchStep(
  steps: readonly PostMatchStepInfo[],
  current: PostMatchStepId,
): PostMatchStepId | null {
  const idx = steps.findIndex((s) => s.id === current);
  if (idx <= 0) return null;
  return steps[idx - 1].id;
}

/** Primary bottom-right footer action guiding the manager naturally through the dressing room. */
export function postMatchPrimaryAction(
  steps: readonly PostMatchStepInfo[],
  current: PostMatchStepId,
  finishing: boolean,
): PostMatchPrimaryCta {
  if (finishing) {
    return { label: "Saving…", intent: "finish", targetStep: null };
  }
  const next = nextPostMatchStep(steps, current);
  if (next === "dressing_room") {
    return { label: "Dressing Room →", intent: "advance", targetStep: "dressing_room" };
  }
  if (next === "tunnel") {
    return { label: "In the Tunnel →", intent: "advance", targetStep: "tunnel" };
  }
  return { label: "Continue", intent: "finish", targetStep: null };
}

/** Context subtitle inside the Step 2 Dressing Room header bar. */
export function dressingRoomContextNote({
  talked,
  teamSpoken,
  guestName,
  individualCount,
  hasNextStep,
}: {
  talked: boolean;
  teamSpoken: boolean;
  guestName: string | null;
  individualCount: number;
  hasNextStep: boolean;
}): string {
  if (!talked) {
    return "Players are seated and waiting for your post-match reaction before heading home.";
  }
  const head = teamSpoken
    ? "Team addressed"
    : guestName
      ? `${guestName} spoke`
      : "Words delivered";
  const indiv =
    individualCount > 0
      ? ` · ${individualCount} individual ${individualCount === 1 ? "word" : "words"}`
      : "";
  const tail = hasNextStep
    ? " — head to the tunnel when ready."
    : " — continue when ready.";
  return `${head}${indiv}${tail}`;
}
