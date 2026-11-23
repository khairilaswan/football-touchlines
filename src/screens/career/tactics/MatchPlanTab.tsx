import type { Id, MatchPlan, MenState, PlanPreset, PlanRule, PlannedSub, ScoreState, Tactic } from "../../../types";
import { mentalityName, MENTALITIES } from "./controls";

const MAX_RULES = 8;
const MAX_SUBS = 5;

export const PRESETS: [PlanPreset, string, string][] = [
  ["none", "No preset", "Only the mentality or shape below change"],
  ["protect_lead", "Protect the lead", "Drop deeper, keep more players back and slow the game down"],
  ["chase_goal", "Chase a goal", "All forward: more direct, more shots, more men in the box"],
  ["ten_men", "Down to ten men", "Narrower and more compact, press less"],
  ["opponent_ten_men", "Opponent down to ten", "Push on and stretch the pitch to use the spare man"],
  ["extra_time", "Extra time: save legs", "Press less and slow the tempo"],
  ["keep_ball", "Keep the ball", "Short, slow passing and work it into the box"],
  ["sit_deep", "Sit deep and counter", "Low block, deep line, break quickly"],
  ["press_high", "Press high", "Engage high, press hard and counter-press"],
];

export const SCORES: [ScoreState, string][] = [
  ["any", "Any score"],
  ["winning", "Winning"],
  ["drawing", "Drawing"],
  ["losing", "Losing"],
  ["winning_by2", "Winning by 2+"],
  ["losing_by2", "Losing by 2+"],
  ["not_winning", "Not winning"],
  ["not_losing", "Not losing"],
];

const MEN: [MenState, string][] = [
  ["any", "Any numbers"],
  ["fewer_men", "We have fewer players"],
  ["more_men", "They have fewer players"],
];

const blankRule = (n: number): PlanRule => ({
  name: `Rule ${n}`,
  when: { from_minute: 60, to_minute: 0, score: "any", men: "any", tired_below: 0, weather: "", opponent_formation: "" },
  then: { preset: "none", mentality: null, formation: null },
  revert: true,
});

/** The rules a match plan follows, planned substitutions and handing the touchline to the assistant. */
export default function MatchPlanTab({
  tactic,
  formations,
  templates,
  lineup,
  bench,
  name,
  disabled,
  commit,
  saved = [],
}: {
  tactic: Tactic;
  /** Names of the saved tactics, for Plan B and Plan C. */
  saved?: string[];
  formations: string[];
  templates: PlanRule[];
  lineup: (Id | null)[];
  bench: Id[];
  name: (id: Id | null) => string;
  disabled?: boolean;
  commit: (t: Tactic) => void;
}) {
  const plan = tactic.match_plan;
  const set = (patch: Partial<MatchPlan>) => commit({ ...tactic, match_plan: { ...plan, ...patch } });
  const setRule = (i: number, r: PlanRule) => set({ rules: plan.rules.map((x, k) => (k === i ? r : x)) });
  const setSub = (i: number, s: PlannedSub) => set({ subs: plan.subs.map((x, k) => (k === i ? s : x)) });
  const starters = lineup.filter((x): x is Id => x != null);
  const num = (v: string, max: number) => Math.max(0, Math.min(max, Math.round(Number(v) || 0)));

  const planRule = (label: string) => plan.rules.findIndex((r) => r.name === label && !!r.then.tactic);
  const setPlanB = (label: string, r: PlanRule | null) => {
    const i = planRule(label);
    if (r === null) set({ rules: plan.rules.filter((_, k) => k !== i) });
    else if (i >= 0) setRule(i, r);
    else set({ rules: [...plan.rules, r] });
  };

  return (
    <div style={{ display: "grid", gap: 12 }}>
      <section className="card">
        <div className="row tight spread">
          <h2>Plan B and Plan C</h2>
        </div>
        <p className="muted small">
          Switch to one of your saved tactics during the match: its shape, team instructions, roles and partnerships. Players keep their places and take the roles of the nearest spot. If the bench is running your substitutions, they keep doing so in the new shape.
        </p>
        {saved.length === 0 ? (
          <p className="plan-off-note">Save a tactic first (name it at the top of this screen), then pick it here as your Plan B.</p>
        ) : (
          <div className="planb-grid">
            {["Plan B", "Plan C"].map((label) => {
              const i = planRule(label);
              const r = i >= 0 ? plan.rules[i] : null;
              const fresh = (): PlanRule => ({
                name: label,
                when: { from_minute: label === "Plan B" ? 60 : 75, to_minute: 0, score: label === "Plan B" ? "losing" : "winning", men: "any", tired_below: 0, weather: "", opponent_formation: "" },
                then: { preset: "none", mentality: null, formation: null, tactic: saved[0] },
                revert: true,
              });
              return (
                <div key={label} className={`planb card ${r ? "on" : ""}`}>
                  <label className="plan-switch-row">
                    <input type="checkbox" checked={!!r} disabled={disabled || (!r && plan.rules.length >= MAX_RULES)} onChange={(e) => setPlanB(label, e.target.checked ? fresh() : null)} />
                    <strong>{label}</strong>
                    <span className="muted small">{r ? `switches to “${r.then.tactic}”` : "off"}</span>
                  </label>
                  {r && (
                    <div className="planb-body">
                      <span>Switch to</span>
                      <select aria-label={`${label} tactic`} value={r.then.tactic ?? ""} disabled={disabled} onChange={(e) => setPlanB(label, { ...r, then: { ...r.then, tactic: e.target.value } })}>
                        {!saved.includes(r.then.tactic ?? "") && <option value={r.then.tactic ?? ""}>{r.then.tactic} (deleted)</option>}
                        {saved.map((n) => (
                          <option key={n}>{n}</option>
                        ))}
                      </select>
                      <span>when</span>
                      <select aria-label={`${label} score`} value={r.when.score} disabled={disabled} onChange={(e) => setPlanB(label, { ...r, when: { ...r.when, score: e.target.value as ScoreState } })}>
                        {SCORES.map(([v, t]) => (
                          <option key={v} value={v}>
                            {t.toLowerCase()}
                          </option>
                        ))}
                      </select>
                      <span>from minute</span>
                      <input type="number" min={0} max={120} style={{ width: 64 }} aria-label={`${label} minute`} value={r.when.from_minute} disabled={disabled} onChange={(e) => setPlanB(label, { ...r, when: { ...r.when, from_minute: num(e.target.value, 120) } })} />
                      <label className="toggle" data-tip="Go back to the main tactic if the score changes again.">
                        <input type="checkbox" checked={r.revert} disabled={disabled} onChange={(e) => setPlanB(label, { ...r, revert: e.target.checked })} /> Switch back when it no longer applies
                      </label>
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        )}
      </section>

      <section className="card">
        <div className="row tight spread">
          <h2>Match plan</h2>
          <label className={`plan-switch ${plan.off ? "is-off" : "is-on"}`} data-tip="Switch the whole plan off without losing it: no rules, planned substitutions or assistant on the touchline until you switch it back on.">
            <input type="checkbox" checked={!plan.off} disabled={disabled} onChange={(e) => set({ off: !e.target.checked })} />
            <span className="plan-switch-track" aria-hidden />
            Use match plan
          </label>
          <label className="check" data-tip="The assistant manager makes tactical changes and substitutions during matches, as an AI manager would. You can take back control at any time from the touchline.">
            <input type="checkbox" checked={plan.delegate} disabled={disabled || plan.off} onChange={(e) => set({ delegate: e.target.checked })} />
            Let the assistant run the touchline
          </label>
        </div>
        <p className="muted small">
          Rules change the tactic by themselves as soon as their conditions hold, checked every minute in the order listed; when two hold at once, the later one is applied on top. A rule that reverts puts the previous instructions back once its conditions stop holding. Plans work in every match, watched or not. Clubs run by the computer
          follow plans of their own built from their manager's character.
        </p>
        {plan.off && <p className="plan-off-note">The match plan is switched off. Nothing below is used in matches until you switch it back on.</p>}
        {plan.rules.filter((r) => !r.then.tactic).length === 0 && <p className="muted">No rules yet: the team keeps the same tactic all match unless you change it.</p>}
        {plan.rules.map((r, i) => r.then.tactic ? null : (
          <div key={i} className="plan-rule card">
            <div className="row tight spread" style={{ flexWrap: "wrap" }}>
              <input aria-label="Rule name" defaultValue={r.name} key={`${i}-${r.name}`} maxLength={30} disabled={disabled} onBlur={(e) => e.target.value.trim() && e.target.value !== r.name && setRule(i, { ...r, name: e.target.value.trim() })} />
              <span className="row tight">
                <button className="secondary small" disabled={disabled || i === 0} aria-label="Move up" onClick={() => set({ rules: plan.rules.map((x, k) => (k === i - 1 ? r : k === i ? plan.rules[i - 1] : x)) })}>
                  ↑
                </button>
                <button className="secondary small" disabled={disabled} onClick={() => set({ rules: plan.rules.filter((_, k) => k !== i) })}>
                  Remove
                </button>
              </span>
            </div>
            <div className="instr-grid">
              <div className="instr">
                <span>When</span>
                <span className="row tight" style={{ flexWrap: "wrap" }}>
                  from
                  <input type="number" min={0} max={120} style={{ width: 60 }} aria-label="From minute" value={r.when.from_minute} disabled={disabled} onChange={(e) => setRule(i, { ...r, when: { ...r.when, from_minute: num(e.target.value, 120) } })} />
                  to
                  <input type="number" min={0} max={120} style={{ width: 60 }} aria-label="To minute" value={r.when.to_minute || ""} placeholder="end" disabled={disabled} onChange={(e) => setRule(i, { ...r, when: { ...r.when, to_minute: num(e.target.value, 120) } })} />
                  min
                </span>
              </div>
              <div className="instr">
                <span>Score</span>
                <select value={r.when.score} disabled={disabled} onChange={(e) => setRule(i, { ...r, when: { ...r.when, score: e.target.value as ScoreState } })}>
                  {SCORES.map(([v, t]) => (
                    <option key={v} value={v}>
                      {t}
                    </option>
                  ))}
                </select>
              </div>
              <div className="instr">
                <span>Players</span>
                <select value={r.when.men} disabled={disabled} onChange={(e) => setRule(i, { ...r, when: { ...r.when, men: e.target.value as MenState } })}>
                  {MEN.map(([v, t]) => (
                    <option key={v} value={v}>
                      {t}
                    </option>
                  ))}
                </select>
              </div>
              <div className="instr" data-tip="Only when the team's average energy is below this. 0 ignores tiredness.">
                <span>Tired below</span>
                <span className="row tight">
                  <input type="number" min={0} max={100} step={5} style={{ width: 60 }} aria-label="Tired below" value={r.when.tired_below || ""} placeholder="—" disabled={disabled} onChange={(e) => setRule(i, { ...r, when: { ...r.when, tired_below: num(e.target.value, 100) } })} />%
                </span>
              </div>
              <div className="instr">
                <span>Their shape</span>
                <select value={r.when.opponent_formation} disabled={disabled} onChange={(e) => setRule(i, { ...r, when: { ...r.when, opponent_formation: e.target.value } })}>
                  <option value="">Any</option>
                  {formations.map((f) => (
                    <option key={f}>{f}</option>
                  ))}
                </select>
              </div>
              <div className="instr">
                <span>Weather</span>
                <select value={r.when.weather} disabled={disabled} onChange={(e) => setRule(i, { ...r, when: { ...r.when, weather: e.target.value } })}>
                  <option value="">Any</option>
                  <option value="rain">Rain</option>
                  <option value="snow">Snow</option>
                  <option value="wind">Wind</option>
                  <option value="hot">Heat</option>
                </select>
              </div>
            </div>
            <div className="instr-grid">
              <div className="instr">
                <span>Then</span>
                <select value={r.then.preset} disabled={disabled} onChange={(e) => setRule(i, { ...r, then: { ...r.then, preset: e.target.value as PlanPreset } })}>
                  {PRESETS.map(([v, t, tip]) => (
                    <option key={v} value={v} title={tip}>
                      {t}
                    </option>
                  ))}
                </select>
              </div>
              <div className="instr">
                <span>Mentality</span>
                <select value={r.then.mentality ?? ""} disabled={disabled} onChange={(e) => setRule(i, { ...r, then: { ...r.then, mentality: e.target.value === "" ? null : Number(e.target.value) } })}>
                  <option value="">No change</option>
                  {r.then.mentality != null && !MENTALITIES.some(([, v]) => v === r.then.mentality) && <option value={r.then.mentality}>{`${mentalityName(r.then.mentality)} (${r.then.mentality})`}</option>}
                  {MENTALITIES.map(([n, v]) => (
                    <option key={n} value={v}>
                      {n}
                    </option>
                  ))}
                </select>
              </div>
              <div className="instr">
                <span>Shape</span>
                <select value={r.then.formation ?? ""} disabled={disabled} onChange={(e) => setRule(i, { ...r, then: { ...r.then, formation: e.target.value || null } })}>
                  <option value="">No change</option>
                  {formations.map((f) => (
                    <option key={f}>{f}</option>
                  ))}
                </select>
              </div>
              <label className="toggle" data-tip="Go back to the earlier instructions once the conditions no longer hold.">
                <input type="checkbox" checked={r.revert} disabled={disabled} onChange={(e) => setRule(i, { ...r, revert: e.target.checked })} /> Revert afterwards
              </label>
            </div>
          </div>
        ))}
        <div className="row tight" style={{ flexWrap: "wrap" }}>
          <button className="secondary small" disabled={disabled || plan.rules.length >= MAX_RULES} onClick={() => set({ rules: [...plan.rules, blankRule(plan.rules.length + 1)] })}>
            Add a rule
          </button>
          {templates
            .filter((t) => !plan.rules.some((r) => r.name === t.name))
            .map((t) => (
              <button key={t.name} className="secondary small" disabled={disabled || plan.rules.length >= MAX_RULES} onClick={() => set({ rules: [...plan.rules, t] })} data-tip={`From minute ${t.when.from_minute}: ${PRESETS.find((p) => p[0] === t.then.preset)?.[1]}`}>
                + {t.name}
              </button>
            ))}
        </div>
      </section>

      <section className="card">
        <h2>Planned substitutions</h2>
        <p className="muted small">Made at the minute given if both players are available and the score fits. They count towards the five changes.</p>
        <table className="lineup-table">
          <tbody>
            {plan.subs.map((s, i) => (
              <tr key={i}>
                <td>
                  <input type="number" min={1} max={120} style={{ width: 56 }} aria-label="Minute" value={s.minute} disabled={disabled} onChange={(e) => setSub(i, { ...s, minute: Math.max(1, num(e.target.value, 120)) })} />′
                </td>
                <td>
                  <select aria-label="Off" value={s.off ?? ""} disabled={disabled} onChange={(e) => setSub(i, { ...s, off: e.target.value === "" ? null : Number(e.target.value) })}>
                    <option value="">Off…</option>
                    {starters.map((id) => (
                      <option key={id} value={id}>
                        {name(id)}
                      </option>
                    ))}
                  </select>
                </td>
                <td>
                  <select aria-label="On" value={s.on ?? ""} disabled={disabled} onChange={(e) => setSub(i, { ...s, on: e.target.value === "" ? null : Number(e.target.value) })}>
                    <option value="">On…</option>
                    {bench.map((id) => (
                      <option key={id} value={id}>
                        {name(id)}
                      </option>
                    ))}
                  </select>
                </td>
                <td>
                  <select aria-label="Score" value={s.score} disabled={disabled} onChange={(e) => setSub(i, { ...s, score: e.target.value as ScoreState })}>
                    {SCORES.map(([v, t]) => (
                      <option key={v} value={v}>
                        {t}
                      </option>
                    ))}
                  </select>
                </td>
                <td>
                  <button className="secondary small" disabled={disabled} onClick={() => set({ subs: plan.subs.filter((_, k) => k !== i) })}>
                    Remove
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
        <button
          className="secondary small"
          disabled={disabled || plan.subs.length >= MAX_SUBS || !starters.length || !bench.length}
          onClick={() => set({ subs: [...plan.subs, { minute: 65, off: starters[starters.length - 1] ?? null, on: bench[0] ?? null, score: "any" }] })}
        >
          Plan a substitution
        </button>
        {plan.subs.length > 0 && <p className="muted small">A substitution with only one player chosen is dropped when saved.</p>}
      </section>
      <p className="muted small">Current mentality: {mentalityName(tactic.instructions.mentality)}.</p>
    </div>
  );
}
