import "./analysis.css";
import { useMemo, useState } from "react";
import type { AnalysisView, Id } from "../../../types";
import { Seg } from "./controls";

const GX = 12;
const GY = 8;
const L = 105;
const W = 68;

type Mode = "heat" | "positions" | "network" | "shots" | "actions" | "zones";

function PitchLines() {
  return (
    <g className="an-lines" fill="none">
      <rect x={0} y={0} width={L} height={W} />
      <line x1={L / 2} y1={0} x2={L / 2} y2={W} />
      <circle cx={L / 2} cy={W / 2} r={9.15} />
      <rect x={0} y={(W - 40.3) / 2} width={16.5} height={40.3} />
      <rect x={L - 16.5} y={(W - 40.3) / 2} width={16.5} height={40.3} />
      <rect x={0} y={(W - 18.3) / 2} width={5.5} height={18.3} />
      <rect x={L - 5.5} y={(W - 18.3) / 2} width={5.5} height={18.3} />
    </g>
  );
}

/** Maps of one match from the analysis record: each team attacks left to right. */
export default function AnalysisMaps({ view }: { view: AnalysisView }) {
  const a = view.analysis;
  const [team, setTeam] = useState<number>(view.side ?? 0);
  const [mode, setMode] = useState<Mode>("heat");
  const [player, setPlayer] = useState<Id | null>(null);
  const [phase, setPhase] = useState<"in" | "out">("in");
  const names = useMemo(() => new Map(view.names.map(([id, n, num]) => [id, { name: n, num }])), [view]);
  const short = (id: Id) => (names.get(id)?.name ?? "?").split(" ").slice(-1)[0];
  const players = a.players.filter((p) => p.team === team && p.touches + p.tackles + p.interceptions > 0);
  const t = a.teams[team];
  const heat = player != null ? (a.players.find((p) => p.id === player)?.heat ?? []) : t.heat;
  const maxHeat = Math.max(1, ...heat);
  const maxLink = Math.max(1, ...t.network.map((n) => n[2]));
  const teamNames = [view.home, view.away];
  const zoneTotal = Math.max(1, t.zones[0] + t.zones[1] + t.zones[2]);
  const dirTotal = Math.max(1, t.directions[0] + t.directions[1] + t.directions[2]);
  const avg = (id: Id) => {
    const p = a.players.find((x) => x.id === id);
    if (!p) return null;
    const [x, y] = phase === "in" ? p.avg_in : p.avg_out;
    return x === 0 && y === 0 ? null : { x: x * L, y: y * W };
  };

  return (
    <div className="analysis-maps">
      <div className="row tight" style={{ flexWrap: "wrap" }}>
        <Seg
          value={team}
          onChange={(v) => {
            setTeam(v);
            setPlayer(null);
          }}
          options={[
            [0, view.home],
            [1, view.away],
          ]}
        />
        <Seg<Mode>
          value={mode}
          onChange={setMode}
          options={[
            ["heat", "Heatmap", "Where the team or a player spent the match"],
            ["positions", "Average positions", "Where each player stood on average"],
            ["network", "Pass network", "Who passed to whom: thicker lines mean more passes"],
            ["shots", "Shots", "Every shot: size shows the chance, filled ones were goals"],
            ["actions", "Defensive actions", "Tackles, interceptions, fouls and clearances"],
            ["zones", "Zones", "Possession by third and pass directions"],
          ]}
        />
        {mode === "heat" && (
          <select aria-label="Player heatmap" value={player ?? ""} onChange={(e) => setPlayer(e.target.value === "" ? null : Number(e.target.value))}>
            <option value="">Whole team</option>
            {players.map((p) => (
              <option key={p.id} value={p.id}>
                {names.get(p.id)?.name ?? p.id}
              </option>
            ))}
          </select>
        )}
        {mode === "positions" && (
          <Seg
            value={phase}
            onChange={setPhase}
            options={[
              ["in", "With the ball"],
              ["out", "Without"],
            ]}
          />
        )}
      </div>
      {mode !== "zones" ? (
        <svg className="analysis-pitch" viewBox={`-2 -2 ${L + 4} ${W + 4}`} role="img" aria-label={`${teamNames[team]}: ${mode}`}>
          <rect x={-2} y={-2} width={L + 4} height={W + 4} className="an-grass" />
          {mode === "heat" &&
            heat.map((v, i) => {
              const cx = i % GX;
              const cy = Math.floor(i / GX);
              const o = v / maxHeat;
              return o > 0.02 ? <rect key={i} x={(cx * L) / GX} y={(cy * W) / GY} width={L / GX} height={W / GY} className="an-heat" style={{ opacity: 0.1 + 0.8 * o }} /> : null;
            })}
          <PitchLines />
          {mode === "positions" &&
            players.map((p) => {
              const pt = avg(p.id);
              return pt ? (
                <g key={p.id}>
                  <circle cx={pt.x} cy={pt.y} r={2.6} className={`an-dot t${team}`} />
                  <text x={pt.x} y={pt.y + 1} className="an-num">
                    {names.get(p.id)?.num ?? ""}
                  </text>
                  <text x={pt.x} y={pt.y + 5.2} className="an-label">
                    {short(p.id)}
                  </text>
                </g>
              ) : null;
            })}
          {mode === "network" && (
            <>
              {t.network.map(([from, to, n], i) => {
                const pa = a.players.find((x) => x.id === from)?.avg_in;
                const pb = a.players.find((x) => x.id === to)?.avg_in;
                if (!pa || !pb || n < 2) return null;
                return <line key={i} x1={pa[0] * L} y1={pa[1] * W} x2={pb[0] * L} y2={pb[1] * W} className="an-link" style={{ strokeWidth: 0.2 + (n / maxLink) * 1.2, opacity: 0.25 + 0.7 * (n / maxLink) }} />;
              })}
              {players.map((p) => (
                <g key={p.id}>
                  <circle cx={p.avg_in[0] * L} cy={p.avg_in[1] * W} r={1.1 + Math.min(1.2, p.passes / 40)} className={`an-dot t${team}`} />
                  <text x={p.avg_in[0] * L} y={p.avg_in[1] * W + 4.2} className="an-label">
                    {short(p.id)}
                  </text>
                </g>
              ))}
            </>
          )}
          {mode === "shots" &&
            a.shots
              .filter((s) => s.team === team)
              .map((s, i) => (
                <circle key={i} cx={s.x * L} cy={s.y * W} r={0.8 + Math.sqrt(s.xg) * 3} className={`an-shot ${s.goal ? "goal" : s.on_target ? "on" : "off"}`}>
                  <title>{`${s.minute}′ ${names.get(s.player)?.name ?? ""}: ${s.goal ? "goal" : s.on_target ? "on target" : "off target"}, ${s.xg.toFixed(2)} xG${s.header ? ", header" : ""}${s.set_piece ? ", set piece" : ""}`}</title>
                </circle>
              ))}
          {mode === "actions" &&
            a.actions
              .filter((x) => x.team === team)
              .map((x, i) => (
                <g key={i} className={`an-act ${x.kind}`}>
                  <title>{`${x.minute}′ ${names.get(x.player)?.name ?? ""}: ${x.kind}`}</title>
                  {x.kind === "tackle" ? (
                    <circle cx={x.x * L} cy={x.y * W} r={1.1} />
                  ) : x.kind === "interception" ? (
                    <rect x={x.x * L - 1} y={x.y * W - 1} width={2} height={2} />
                  ) : x.kind === "foul" ? (
                    <path d={`M${x.x * L - 1} ${x.y * W - 1} l2 2 m0 -2 l-2 2`} />
                  ) : (
                    <path d={`M${x.x * L} ${x.y * W - 1.3} l1.2 2.2 h-2.4 z`} />
                  )}
                </g>
              ))}
          <path d={`M${L / 2 - 6} ${W + 1} h12 l-2 -1 m2 1 l-2 1`} className="an-arrow" />
        </svg>
      ) : (
        <div className="analysis-zones">
          <h4>Time on the ball by third</h4>
          <div className="zone-bars">
            {["Own third", "Middle third", "Final third"].map((z, k) => (
              <div key={z}>
                <span className="muted small">{z}</span>
                <span className="bar">
                  <i style={{ width: `${(t.zones[k] / zoneTotal) * 100}%` }} />
                </span>
                <strong>{Math.round((t.zones[k] / zoneTotal) * 100)}%</strong>
              </div>
            ))}
          </div>
          <h4>Pass directions</h4>
          <div className="zone-bars">
            {["Forward", "Sideways", "Backward"].map((z, k) => (
              <div key={z}>
                <span className="muted small">{z}</span>
                <span className="bar">
                  <i style={{ width: `${(t.directions[k] / dirTotal) * 100}%` }} />
                </span>
                <strong>{t.directions[k]}</strong>
              </div>
            ))}
          </div>
        </div>
      )}
      <div className="an-facts">
        <span data-tip="Share of the time on the ball in the final third, against the opponent">Field tilt {team === 0 ? a.field_tilt : 100 - a.field_tilt}%</span>
        <span>Crosses {t.crosses}</span>
        <span>Cutbacks {t.cutbacks}</span>
        <span>Switches {t.switches}</span>
        <span>Through balls {t.through_balls}</span>
        <span data-tip="Balls won within five seconds of losing them">Counter-press wins {t.counter_press_wins}</span>
        <span data-tip="Balls won within 40 m of the opponent's goal">High turnovers {t.high_turnovers}</span>
        <span>Offside {t.offsides}</span>
      </div>
      {mode === "shots" && <p className="muted small">Filled: goal. Ringed: on target. Faint: off target. Bigger circles were better chances.</p>}
      {mode === "actions" && <p className="muted small">Circles: tackles. Squares: interceptions. Crosses: fouls. Triangles: clearances.</p>}
    </div>
  );
}
