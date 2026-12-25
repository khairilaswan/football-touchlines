import type { DutyView } from "./types";

export type DutyLabelInput = Pick<DutyView, "holder" | "kind" | "editable" | "seat" | "mode">;

/** How a job is run, in plain words, for the pill on each row. */
export function styleOf(d: DutyLabelInput): [string, string] {
  if (d.holder.kind === "me") return ["You", "is-mine"];
  if (d.kind === "report") return ["Reports to you", "is-tell"];
  if (!d.editable) {
    if (d.holder.kind === "board" || d.seat === "owner") return ["Board handles it", "is-locked"];
    if (d.seat === "director") return ["DoF handles it", "is-locked"];
    return ["Manager handles it", "is-locked"];
  }
  if (d.kind === "live") return ["Runs it in matches", "is-live"];
  if (d.kind === "setting") return ["Handles it", "is-tell"];
  switch (d.mode) {
    case "ask":
      return ["Asks you first", "is-ask"];
    case "suggest":
      return ["Suggests only", "is-suggest"];
    case "quiet":
      return ["Does it quietly", "is-quiet"];
    default:
      return ["Does it, tells you", "is-tell"];
  }
}
