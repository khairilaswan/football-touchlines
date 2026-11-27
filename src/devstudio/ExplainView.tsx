import { useMemo, useState } from "react";
import { fmt } from "./api";
import type { Studio } from "./types";

/** Live values by key, with the default as a fallback for keys that moved. */
function useValues(studio: Studio) {
  return useMemo(() => {
    const m = new Map(studio.knobs.map((k) => [k.key, k.value]));
    return (key: string, fallback: number) => m.get(key) ?? fallback;
  }, [studio.knobs]);
}

const signed = (v: number, digits = 1) => `${v > 0 ? "+" : ""}${v.toFixed(digits)}%`;

function Slider({ label, value, min, max, step, onChange, show }: { label: string; value: number; min: number; max: number; step: number; onChange: (v: number) => void; show: string }) {
  return (
    <label className="ds-calc-input">
      <span>{label}</span>
      <input type="range" min={min} max={max} step={step} value={value} onChange={(e) => onChange(Number(e.target.value))} />
      <strong className="num">{show}</strong>
    </label>
  );
}

function Bar({ label, value, note }: { label: string; value: number; note?: string }) {
  const w = Math.min(50, Math.abs(value) * 2.5);
  return (
    <div className="ds-explain-bar">
      <span>{label}</span>
      <div className="track">
        <span className={value >= 0 ? "up" : "down"} style={value >= 0 ? { left: "50%", width: `${w}%` } : { right: "50%", width: `${w}%` }} />
      </div>
      <strong className={`num ${value > 0.05 ? "ds-up" : value < -0.05 ? "ds-down" : "muted"}`}>{signed(value, 2)}</strong>
      {note && <small className="muted">{note}</small>}
    </div>
  );
}

/** Works out, with the numbers in use, what tiredness, home, talks and prices do. */
export default function ExplainView({ studio }: { studio: Studio }) {
  const v = useValues(studio);
  return (
    <div className="ds-explain">
      <PlayerLevel v={v} />
      <Shouts v={v} />
      <Crowd v={v} />
    </div>
  );
}

type V = (key: string, fallback: number) => number;

function PlayerLevel({ v }: { v: V }) {
  const [fitness, setFitness] = useState(0.75);
  const [energy, setEnergy] = useState(0.65);
  const [stamina, setStamina] = useState(65);
  const [natFit, setNatFit] = useState(65);
  const [det, setDet] = useState(60);
  const [home, setHome] = useState(true);
  const [team, setTeam] = useState(0.3);
  const [me, setMe] = useState(0);
  const [pace, setPace] = useState(70);
  const [overdraft, setOverdraft] = useState(false);

  const cap = Math.min(1, Math.max(v("engine.min_energy", 0.15), fitness + v("engine.energy.cap_headroom", 0)));
  const effEnergy = Math.min(energy, cap);
  const rawPower = Math.min(1, Math.max(0, 0.35 * effEnergy + 0.65 * Math.min(1, effEnergy / 0.45)));
  const odSetting = v("engine.energy.overdraft", 1);
  const detScale = Math.min(1.15, Math.max(0.85, 0.85 + 0.3 * (det / 100)));
  const odPower = overdraft && odSetting > 0 ? Math.min(1, odSetting * v("engine.energy.overdraft_power_keep", 0.65) * detScale) : 0;
  const energyPower = Math.max(rawPower, odPower);

  const moveImpact = v("engine.energy.movement_impact", 0.22);
  const physImpact = v("engine.energy.physical_impact", 0.22);
  const burstBoost = v("engine.energy.burst_boost", 0.05);
  const moveMult = moveImpact <= 0 && burstBoost <= 0 ? 1 : Math.max(0.4, 1 - moveImpact + (moveImpact + burstBoost) * energyPower);
  const physMult = physImpact <= 0 ? 1 : Math.max(0.4, 1 - physImpact + (physImpact + burstBoost) * energyPower);

  const stamMult = Math.min(1.8, Math.max(0.4, v("engine.energy.stamina_drain_base", 1.45) - v("engine.energy.stamina_drain_cut", 0.85) * (stamina / 100)));
  const sprintDrain = v("engine.energy.drain_sprint", 0.085) * stamMult;
  const sprintSecs = sprintDrain > 0 ? cap / sprintDrain : Infinity;

  const nfMult = Math.max(0.1, v("engine.energy.nf_refill_base", 0.55) + v("engine.energy.nf_refill_gain", 0.9) * (natFit / 100));
  const walkRefill = v("engine.energy.refill_rate", 0.036) * nfMult;
  const refillSecs = walkRefill > 0 ? cap / walkRefill : Infinity;

  const soften = Math.min(1.3, Math.max(0.5, 1 - v("pds.live.determination_soften", 0.35) * (det / 100 - 0.5) * 2));
  const fatigue = 1 - v("engine.fatigue_loss", 0.22) * (1 - fitness) * soften;
  const homeF = home ? v("engine.home_advantage", 1.015) : 1;
  const moodF = 1 + v("engine.mood_effect", 0.03) * (team + me);
  const total = fatigue * homeF * moodF;
  const speed = (v("engine.speed_base", 5.2) + v("engine.speed_pace", 3.6) * (pace / 100)) * (v("engine.speed_tired", 0.7) + v("engine.speed_energy", 0.3) * fitness) * moveMult;
  const dailyRec = (v("training.day.daily_recovery_base", 0.06) + v("training.day.daily_recovery_nf", 0.07) * (natFit / 100)) * 100;

  return (
    <section className="ds-card">
      <h3 className="ds-card-title">A player's level, fitness and short-burst energy</h3>
      <p className="muted small">
        Fitness caps your short-burst Energy (plus cap headroom). Stamina slows Energy drain; Natural Fitness speeds Energy refill and overnight Fitness recovery.
      </p>
      <div className="ds-calc">
        <div className="ds-calc-inputs">
          <Slider label="Match fitness" value={fitness} min={0.15} max={1} step={0.01} onChange={setFitness} show={`${Math.round(fitness * 100)}%`} />
          <Slider label="Burst energy" value={effEnergy} min={0} max={cap} step={0.01} onChange={setEnergy} show={`${Math.round(effEnergy * 100)}% / ${Math.round(cap * 100)}%`} />
          <Slider label="Stamina" value={stamina} min={1} max={100} step={1} onChange={setStamina} show={String(stamina)} />
          <Slider label="Natural fitness" value={natFit} min={1} max={100} step={1} onChange={setNatFit} show={String(natFit)} />
          <Slider label="Determination" value={det} min={1} max={100} step={1} onChange={setDet} show={String(det)} />
          <Slider label="Team mood" value={team} min={-1} max={1} step={0.05} onChange={setTeam} show={team.toFixed(2)} />
          <Slider label="Own mood" value={me} min={-1} max={1} step={0.05} onChange={setMe} show={me.toFixed(2)} />
          <Slider label="Pace" value={pace} min={1} max={100} step={1} onChange={setPace} show={String(pace)} />
          <label className="ds-calc-input">
            <span>Venue</span>
            <div className="ds-segment">
              <button className={home ? "active" : ""} onClick={() => setHome(true)}>
                Home
              </button>
              <button className={!home ? "active" : ""} onClick={() => setHome(false)}>
                Away
              </button>
            </div>
            <span />
          </label>
          <label className="ds-calc-input">
            <span>Overdrafting</span>
            <div className="ds-segment">
              <button className={!overdraft ? "active" : ""} onClick={() => setOverdraft(false)}>
                Normal
              </button>
              <button className={overdraft ? "active" : ""} onClick={() => setOverdraft(true)}>
                Redlining
              </button>
            </div>
            <span />
          </label>
        </div>
        <div className="ds-calc-out">
          <Bar label="Fitness drag" value={(fatigue - 1) * 100} note={`determination softens it ×${soften.toFixed(2)}`} />
          <Bar label="Energy → movement" value={(moveMult - 1) * 100} note="pace, accel, agility" />
          <Bar label="Energy → physicals" value={(physMult - 1) * 100} note={physImpact > 0 ? "strength, jump, balance, dives" : "off (movement-only)"} />
          <Bar label="Home advantage" value={(homeF - 1) * 100} />
          <Bar label="Mood (talks and shouts)" value={(moodF - 1) * 100} />
          <div className="ds-total">
            <span>Base attribute level</span>
            <strong className="num">{(total * 100).toFixed(1)}%</strong>
          </div>
          <div className="ds-total small">
            <span>Top sprint speed</span>
            <strong className="num">{speed.toFixed(2)} m/s</strong>
          </div>
          <div className="ds-total small">
            <span>Full burst duration / walk refill</span>
            <strong className="num">
              {Number.isFinite(sprintSecs) ? `${sprintSecs.toFixed(1)}s` : "∞"} / {Number.isFinite(refillSecs) ? `${refillSecs.toFixed(1)}s` : "∞"}
            </strong>
          </div>
          <div className="ds-total small">
            <span>Overnight fitness recovery</span>
            <strong className="num">+{dailyRec.toFixed(1)}% / day</strong>
          </div>
        </div>
      </div>
    </section>
  );
}

function Shouts({ v }: { v: V }) {
  const [talk, setTalk] = useState(false);
  const w = talk ? v("engine.shouts.team_talk_weight", 1.5) : 1;
  const mood = v("engine.mood_effect", 0.03);
  const tackles = v("engine.fire_tackles", 0.2);
  const fouls = v("engine.fire_fouls", 0.35);
  const noise = v("engine.focus_noise_cut", 0.3);
  const fade = v("engine.shout_fade", 0.93);
  const half = fade > 0 && fade < 1 ? Math.log(0.5) / Math.log(fade) : Infinity;
  const s = (k: string, d: number) => v(`engine.shouts.${k}`, d);
  const rows: [string, string, number, number, number][] = [
    ["Encourage", "level or behind", s("encourage_not_ahead", 0.5), 0, 0],
    ["Encourage", "ahead", s("encourage_ahead", 0.2), 0, 0],
    ["Praise", "level or ahead", s("praise_not_behind", 0.5), 0, 0],
    ["Praise", "behind", s("praise_behind", -0.2), 0, 0],
    ["Demand more", "behind", s("demand_behind.1", 0.55), s("demand_behind.2", 0.15), 0],
    ["Demand more", "level", s("demand_level.1", 0.25), s("demand_level.2", 0.1), 0],
    ["Demand more", "ahead", s("demand_ahead", -0.3), 0, 0],
    ["Fire up", "any time", s("fire_up.1", 0.2), s("fire_up.2", 0.6), 0],
    ["Calm down", "any time", s("calm", 0.1), s("calm_fire", -0.6), s("calm_focus", 0.2)],
    ["Focus", "late, winning", s("focus_late_lead.1", 0.3), 0, s("focus_late_lead.2", 0.8)],
    ["Focus", "otherwise", s("focus.1", 0.15), 0, s("focus.2", 0.6)],
  ];
  const clamp = (x: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, x));
  return (
    <section className="ds-card">
      <div className="ds-card-head">
        <div>
          <h3 className="ds-card-title">Shouts and team talks</h3>
          <p className="muted small">
            What each tone does to the whole side straight after it lands. It fades: half gone after about {Number.isFinite(half) ? `${half.toFixed(0)} minutes` : "never"}.
          </p>
        </div>
        <div className="ds-segment">
          <button className={!talk ? "active" : ""} onClick={() => setTalk(false)}>
            Touchline shout
          </button>
          <button className={talk ? "active" : ""} onClick={() => setTalk(true)}>
            Team talk ×{fmt(v("engine.shouts.team_talk_weight", 1.5))}
          </button>
        </div>
      </div>
      <table className="ds-grid">
        <thead>
          <tr>
            <th>Tone</th>
            <th>When</th>
            <th className="num">Attributes</th>
            <th className="num">Tackles</th>
            <th className="num">Fouls</th>
            <th className="num">Bad decisions</th>
          </tr>
        </thead>
        <tbody>
          {rows.map(([tone, when, m, f, fo], i) => {
            const mm = clamp(m * w, -1, 1);
            const ff = clamp(f * w, -1, 1);
            const oo = clamp(fo * w, 0, 1);
            const cell = (x: number, good = true) => <td className={`num ${Math.abs(x) < 0.05 ? "muted" : (x > 0) === good ? "ds-up" : "ds-down"}`}>{Math.abs(x) < 0.05 ? "–" : signed(x)}</td>;
            return (
              <tr key={i}>
                <td>
                  <strong>{tone}</strong>
                </td>
                <td className="muted small">{when}</td>
                {cell(mm * mood * 100)}
                {cell(ff * tackles * 100)}
                {cell(ff * fouls * 100, false)}
                {cell(-oo * noise * 100, false)}
              </tr>
            );
          })}
        </tbody>
      </table>
    </section>
  );
}

function Crowd({ v }: { v: V }) {
  const [tier, setTier] = useState(1);
  const [fans, setFans] = useState(30000);
  const [price, setPrice] = useState<number | null>(null);
  const [capacity, setCapacity] = useState(25000);
  const base = v(`budget.base_ticket.${tier}`, [40, 26, 21, 14, 8][tier - 1]);
  const p = price ?? base;
  const factor = Math.min(v("budget.price_effect.2", 1.6), Math.max(v("budget.price_effect.1", 0.3), Math.pow(base / Math.max(1, p), v("budget.price_elasticity", 0.7))));
  const demand = fans * v("budget.interest_league", 0.45) * factor;
  const crowd = Math.max(v("budget.min_crowd", 300), Math.min(capacity, Math.round(demand)));
  return (
    <section className="ds-card">
      <h3 className="ds-card-title">Crowd and gate for a league match</h3>
      <p className="muted small">The home crowd from the fan base, the ticket price against the tier's normal price, and the ground's capacity (before the random spread of a real match day, about −15% to +10%).</p>
      <div className="ds-calc">
        <div className="ds-calc-inputs">
          <label className="ds-calc-input">
            <span>Tier</span>
            <select value={tier} onChange={(e) => { setTier(Number(e.target.value)); setPrice(null); }}>
              {[1, 2, 3, 4, 5].map((t) => (
                <option key={t} value={t}>
                  Tier {t}
                </option>
              ))}
            </select>
            <span />
          </label>
          <Slider label="Fan base" value={fans} min={500} max={120000} step={500} onChange={setFans} show={fans.toLocaleString("en-GB")} />
          <Slider label="Capacity" value={capacity} min={1000} max={90000} step={500} onChange={setCapacity} show={capacity.toLocaleString("en-GB")} />
          <Slider label="Ticket price" value={p} min={5} max={200} step={1} onChange={setPrice} show={`£${p}`} />
        </div>
        <div className="ds-calc-out">
          <div className="ds-total small">
            <span>Normal price for the tier</span>
            <strong className="num">£{fmt(base, "whole")}</strong>
          </div>
          <div className="ds-total small">
            <span>Price effect on demand</span>
            <strong className="num">×{factor.toFixed(2)}</strong>
          </div>
          <div className="ds-total small">
            <span>Supporters who want to come</span>
            <strong className="num">{Math.round(demand).toLocaleString("en-GB")}</strong>
          </div>
          <div className="ds-total">
            <span>Crowd</span>
            <strong className="num">{crowd.toLocaleString("en-GB")}</strong>
          </div>
          <div className="ds-total">
            <span>Gate</span>
            <strong className="num">£{(crowd * p).toLocaleString("en-GB")}</strong>
          </div>
        </div>
      </div>
    </section>
  );
}
