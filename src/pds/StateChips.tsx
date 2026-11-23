import type { StateView } from "./types";
import { iconOf } from "./icons";
import "./pds.css";

/** The tooltip for one state: what it is, why he has it, what it does, how long. */
export function stateTip(s: Pick<StateView, "name" | "cause" | "effect" | "length" | "blurb" | "stacks">): string {
  const lines = [`${s.name}${s.stacks > 1 ? ` ×${s.stacks}` : ""}`];
  if (s.blurb) lines.push(s.blurb);
  if (s.cause) lines.push(`Why: ${s.cause}`);
  if (s.effect) lines.push(`Effect: ${s.effect}`);
  if (s.length) lines.push(`Lasts: ${s.length}`);
  return lines.join("\n");
}

/** Known Performance Dynamics states as small icons (or chips with names). */
export default function StateChips({
  states,
  hidden,
  named,
  max,
}: {
  states: StateView[];
  /** Something is going on with him that you have not found out about. */
  hidden?: boolean;
  /** Show the state's name beside its icon. */
  named?: boolean;
  /** Show at most this many, then "+N". */
  max?: number;
}) {
  if (!states.length && !hidden) return null;
  const shown = max ? states.slice(0, max) : states;
  const more = states.length - shown.length;
  return (
    <span className={`pds-chips ${named ? "named" : ""}`}>
      {shown.map((s, i) => (
        <span key={`${s.kind}-${i}`} className={`pds-chip ${s.good ? "good" : "bad"} ${s.team ? "team" : ""}`} data-tip={stateTip(s)}>
          <span className="pds-icon">{iconOf(s.icon)}</span>
          {named && <span className="pds-name">{s.name}</span>}
          {s.stacks > 1 && <sup>{s.stacks}</sup>}
        </span>
      ))}
      {more > 0 && (
        <span className="pds-chip more" data-tip={states.slice(shown.length).map((s) => s.name).join("\n")}>
          +{more}
        </span>
      )}
      {hidden && (
        <span className="pds-chip hidden" data-tip={"Something is affecting him that you don't know about yet.\nGet closer to him, ask a teammate or your assistant, or watch the papers."}>
          ?
        </span>
      )}
    </span>
  );
}

/** A small icon for a state the live screen only knows by its key. */
export function LiveStateIcons({ kinds, lookup }: { kinds: string[]; lookup: Map<string, { name: string; icon: string; good: boolean; effect: string; blurb: string }> }) {
  if (!kinds.length) return null;
  return (
    <span className="pds-chips pds-live">
      {kinds.map((k, i) => {
        const e = lookup.get(k);
        if (!e) return null;
        return (
          <span key={`${k}-${i}`} className={`pds-chip ${e.good ? "good" : "bad"}`} data-tip={`${e.name}\n${e.blurb}\nEffect: ${e.effect}`}>
            <span className="pds-icon">{iconOf(e.icon)}</span>
          </span>
        );
      })}
    </span>
  );
}

/** The class for an attribute value with states applied. */
export function boostClass(base: number, effective: number | undefined): string {
  if (effective === undefined || effective === base) return "";
  if (effective > 100) return "pds-gold";
  return effective > base ? "pds-up" : "pds-down";
}
