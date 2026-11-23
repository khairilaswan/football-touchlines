import type { LiveSnapshot } from "../../../types";

const mins = (s: number) => `${Math.floor(s / 60)}:${String(Math.round(s % 60)).padStart(2, "0")}`;

/**
 * How much a shout would land right now. A shout is at full strength once
 * the last one is 15 minutes old, or straight after a goal or a sending-off.
 */
export default function ShoutMeter({ snapshot, side }: { snapshot: LiveSnapshot; side: number }) {
  const power = snapshot.shout_power[side] ?? 1;
  const ready = snapshot.shout_ready_in[side] ?? 0;
  const full = power >= 1;
  const label = full
    ? ready > 0
      ? "Full effect now, after a big moment"
      : "Full effect"
    : `${Math.round(power * 100)}% effect. Full in ${mins(ready)}, or straight after a goal or sending-off`;
  return (
    <div className="shout-meter" data-tip="Each shout is strongest once every 15 minutes. Something big on the pitch resets that.">
      <div className="shout-bar" role="meter" aria-label="Shout effectiveness" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(power * 100)}>
        <span className={full ? "full" : "part"} style={{ width: `${Math.round(power * 100)}%` }} />
      </div>
      <span className="muted small">{label}</span>
    </div>
  );
}
