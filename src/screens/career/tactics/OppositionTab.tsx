import type { OppInstruction, Position, ShowFoot, Tactic, TacticView } from "../../../types";
import { Seg } from "./controls";

const POSITIONS: Position[] = ["GK", "LB", "CB", "RB", "DM", "CM", "LW", "AM", "RW", "ST"];
const BLANK: Omit<OppInstruction, "player" | "position"> = { tight: false, press: 0, tackle: 0, show: "default" };

/** One row of opposition instructions. */
function Row({ label, sub, value, onChange, disabled }: { label: string; sub?: string; value: OppInstruction | undefined; onChange: (v: OppInstruction | null) => void; disabled?: boolean }) {
  const v = value ?? ({ player: null, position: null, ...BLANK } as OppInstruction);
  const set = (patch: Partial<OppInstruction>) => {
    const next = { ...v, ...patch };
    const empty = !next.tight && next.press === 0 && next.tackle === 0 && next.show === "default";
    onChange(empty ? null : next);
  };
  return (
    <tr className={value ? "highlight" : ""}>
      <td>
        {label}
        {sub && <div className="muted small">{sub}</div>}
      </td>
      <td>
        <Seg
          value={v.press}
          disabled={disabled}
          onChange={(p) => set({ press: p })}
          options={[
            [-1, "Less", "Let them have the ball"],
            [0, "—"],
            [1, "More", "Close them down whenever they get it"],
          ]}
        />
      </td>
      <td>
        <label className="toggle" data-tip="Stay close and deny them space to receive.">
          <input type="checkbox" disabled={disabled} checked={v.tight} onChange={(e) => set({ tight: e.target.checked })} /> Tight
        </label>
      </td>
      <td>
        <Seg
          value={v.tackle}
          disabled={disabled}
          onChange={(t) => set({ tackle: t })}
          options={[
            [-1, "Ease off", "Stay on your feet against them"],
            [0, "—"],
            [1, "Hard", "Go in hard; more fouls"],
          ]}
        />
      </td>
      <td>
        <Seg<ShowFoot>
          value={v.show}
          disabled={disabled}
          onChange={(s) => set({ show: s })}
          options={[
            ["default", "—"],
            ["weaker", "Weaker foot", "Force them onto their weaker foot"],
            ["left", "Left", "Show them onto the left foot"],
            ["right", "Right", "Show them onto the right foot"],
          ]}
        />
      </td>
    </tr>
  );
}

/** Instructions about the opponent's players, by position or by name. */
export default function OppositionTab({ view, disabled, commit }: { view: TacticView; disabled?: boolean; commit: (t: Tactic) => void }) {
  const t = view.tactic;
  const list = t.opposition;
  const put = (match: (o: OppInstruction) => boolean, next: OppInstruction | null) => {
    const rest = list.filter((o) => !match(o));
    commit({ ...t, opposition: next ? [...rest, next] : rest });
  };
  const opp = view.opponent;
  const footWord = (f: string) => (f === "both" ? "two-footed" : `${f} foot`);
  return (
    <div style={{ display: "grid", gap: 14 }}>
      <section className="card">
        <h2>By position</h2>
        <p className="muted small">Applies to whoever plays there for any opponent. A named player below overrides their position.</p>
        <table className="opp-table">
          <thead>
            <tr>
              <th>Their</th>
              <th>Closing down</th>
              <th>Marking</th>
              <th>Tackling</th>
              <th>Show onto</th>
            </tr>
          </thead>
          <tbody>
            {POSITIONS.map((p) => (
              <Row key={p} label={p} value={list.find((o) => o.player == null && o.position === p)} disabled={disabled} onChange={(v) => put((o) => o.player == null && o.position === p, v && { ...v, player: null, position: p })} />
            ))}
          </tbody>
        </table>
      </section>
      <section className="card">
        <h2>{opp ? `Next opponent: ${opp.name}` : "Next opponent"}</h2>
        {!opp && <p className="muted">No match coming up.</p>}
        {opp && (
          <>
            <p className="muted small">
              Usually plays {opp.formation}. What you know about their players depends on your scouting. Instructions on named players carry over to later matches until you clear them.
            </p>
            <table className="opp-table">
              <thead>
                <tr>
                  <th>Player</th>
                  <th>Closing down</th>
                  <th>Marking</th>
                  <th>Tackling</th>
                  <th>Show onto</th>
                </tr>
              </thead>
              <tbody>
                {opp.players.map((p) => (
                  <Row
                    key={p.id}
                    label={`${p.position} ${p.name}`}
                    sub={`Ability about ${p.ability}, ${footWord(p.foot)}`}
                    value={list.find((o) => o.player === p.id)}
                    disabled={disabled}
                    onChange={(v) => put((o) => o.player === p.id, v && { ...v, player: p.id, position: null })}
                  />
                ))}
              </tbody>
            </table>
          </>
        )}
      </section>
    </div>
  );
}
