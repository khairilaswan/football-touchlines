import type { AreaImpact, StateView } from "./types";
import { iconOf } from "./icons";
import { loadPrefs } from "../ui/prefs";
import "./pds.css";

/** The tooltip for one state: what it is, why he has it, what it does, how long. */
export function stateTip(
  s: Pick<StateView, "name" | "cause" | "effect" | "length" | "blurb" | "stacks"> & { effect_qualitative?: string },
  showNumbers?: boolean,
): string {
  const numeric = showNumbers ?? loadPrefs().pdsNumbers;
  const lines = [`${s.name}${s.stacks > 1 ? ` ×${s.stacks}` : ""}`];
  if (s.blurb) lines.push(s.blurb);
  if (s.cause) lines.push(`Why: ${s.cause}`);
  const eff = numeric ? s.effect : s.effect_qualitative || s.effect;
  if (eff) lines.push(`Feel: ${eff}`);
  if (s.length) lines.push(`Lasts: ${s.length}`);
  return lines.join("\n");
}

/** Known Performance Dynamics states as small icons (or chips with names).
 * Passive identity/context states are omitted from compact icon strips by default
 * to prevent icon soup, and styled subtly when included on profiles. */
export default function StateChips({
  states,
  named,
  max,
  includePassive = false,
  showNumbers,
}: {
  states: StateView[];
  /** Legacy prop kept for call-site compatibility; PDS v2 replaces '?' radar badges with staff clues. */
  hidden?: boolean;
  /** Show the state's name beside its icon. */
  named?: boolean;
  /** Show at most this many active states, then "+N". */
  max?: number;
  /** Include passive identity states (armband, hometown, contract year, last dance). */
  includePassive?: boolean;
  /** Override whether exact % numbers are shown in tooltips. */
  showNumbers?: boolean;
}) {
  const active = states.filter((s) => !s.passive);
  const passive = includePassive ? states.filter((s) => s.passive) : [];
  if (!active.length && !passive.length) return null;
  const shown = max ? active.slice(0, max) : active;
  const more = active.length - shown.length;
  return (
    <span className={`pds-chips ${named ? "named" : ""}`}>
      {shown.map((s, i) => (
        <span
          key={`${s.kind}-${i}`}
          className={`pds-chip ${s.good ? "good" : "bad"} ${s.team ? "team" : ""}`}
          data-tip={stateTip(s, showNumbers)}
        >
          <span className="pds-icon">{iconOf(s.icon)}</span>
          {named && <span className="pds-name">{s.name}</span>}
          {s.stacks > 1 && <sup>{s.stacks}</sup>}
        </span>
      ))}
      {more > 0 && (
        <span className="pds-chip more" data-tip={active.slice(shown.length).map((s) => s.name).join("\n")}>
          +{more}
        </span>
      )}
      {passive.map((s, i) => (
        <span
          key={`p-${s.kind}-${i}`}
          className="pds-chip passive"
          data-tip={stateTip(s, showNumbers)}
        >
          <span className="pds-icon">{iconOf(s.icon)}</span>
          {named && <span className="pds-name">{s.name}</span>}
        </span>
      ))}
    </span>
  );
}

/** Directional Matchday readiness arrows (no raw numbers by default). */
export function ImpactArrows({ impact, compact }: { impact: AreaImpact; compact?: boolean }) {
  const entries: [string, number][] = [
    ["Tec", impact.technical],
    ["Men", impact.mental],
    ["Phy", impact.physical],
    ["GK", impact.keeping],
  ].filter(([, v]) => v !== 0) as [string, number][];
  if (!entries.length) return null;
  const sym = (v: number) => (v >= 2 ? "▲▲" : v === 1 ? "▲" : v <= -2 ? "▼▼" : "▼");
  return (
    <span className="pds-impact">
      {entries.map(([label, v]) => (
        <span
          key={label}
          className={`pds-impact-pill ${v > 0 ? "up" : "down"}`}
          data-tip={`${label}: ${v >= 2 ? "strong matchday lift" : v === 1 ? "matchday lift" : v <= -2 ? "heavy matchday drop" : "matchday dip"}`}
        >
          {!compact && <span className="muted">{label}</span>} {sym(v)}
        </span>
      ))}
    </span>
  );
}

/** A small icon for a state the live screen only knows by its key. */
export function LiveStateIcons({
  kinds,
  lookup,
}: {
  kinds: string[];
  lookup: Map<string, { name: string; icon: string; good: boolean; effect: string; effect_qualitative?: string; blurb: string }>;
}) {
  if (!kinds.length) return null;
  const numeric = loadPrefs().pdsNumbers;
  return (
    <span className="pds-chips pds-live">
      {kinds.map((k, i) => {
        const e = lookup.get(k);
        if (!e) return null;
        const eff = numeric ? e.effect : e.effect_qualitative || e.effect;
        return (
          <span key={`${k}-${i}`} className={`pds-chip ${e.good ? "good" : "bad"}`} data-tip={`${e.name}\n${e.blurb}\nFeel: ${eff}`}>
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
