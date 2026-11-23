import { useEffect, useState } from "react";
import { api } from "../api";
import type { ClubRow, CompetitionRow } from "../types";
import { studioApi } from "./api";
import type { BenchReport, PresetInfo, Sim, Studio, VsReport } from "./types";

const CURRENT = "__current__";

function show(v: number, f: string) {
  if (f === "pct") return `${v.toFixed(1)}%`;
  return v.toFixed(f === "n1" ? 1 : 2);
}

/** Plays the same matches twice and shows what the numbers change. */
export default function BenchView({ studio, inCareer }: { studio: Studio; inCareer: boolean }) {
  const [sim, setSim] = useState<Sim>("engine");
  const [n, setN] = useState(200);
  const [against, setAgainst] = useState(CURRENT);
  const [presets, setPresets] = useState<PresetInfo[]>([]);
  const [report, setReport] = useState<BenchReport | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    studioApi.presets().then(setPresets).catch(() => {});
  }, []);

  if (!inCareer)
    return (
      <div className="ds-empty">
        <p>The test bench plays matches between the clubs of a loaded world.</p>
        <p className="muted small">Start or load a game, then open the Developer Studio from World &gt; More on the menu (or Ctrl+K).</p>
      </div>
    );

  const run = async () => {
    setBusy(true);
    setError(null);
    try {
      setReport(await studioApi.bench(sim, n, against === CURRENT ? null : against));
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };
  const label = against === CURRENT ? "Your numbers" : against;
  return (
    <div className="ds-bench">
      <section className="ds-card">
        <h3 className="ds-card-title">Match test bench</h3>
        <p className="muted small">
          Plays the same fixtures from this world twice, with the same random seeds: once with the game defaults and once with {against === CURRENT ? "the numbers in use" : `the preset "${against}"`}. Every difference comes from the numbers. Nothing in your save changes.
        </p>
        <div className="ds-toolbar">
          <div className="ds-segment" role="group" aria-label="Simulation">
            <button className={sim === "engine" ? "active" : ""} onClick={() => setSim("engine")} data-tip="The full 2D engine: the matches you watch">
              2D engine
            </button>
            <button className={sim === "quick" ? "active" : ""} onClick={() => setSim("quick")} data-tip="The instant result used for matches nobody watches">
              Instant results
            </button>
          </div>
          <label className="ds-pick">
            <span className="muted small">Matches</span>
            <select value={n} onChange={(e) => setN(Number(e.target.value))}>
              {[50, 100, 200, 500, 1000].map((x) => (
                <option key={x} value={x}>
                  {x}
                </option>
              ))}
            </select>
          </label>
          <label className="ds-pick">
            <span className="muted small">Against the defaults</span>
            <select value={against} onChange={(e) => setAgainst(e.target.value)}>
              <option value={CURRENT}>Numbers in use ({studio.changed} changed)</option>
              {presets.filter((p) => p.changes > 0).map((p) => (
                <option key={p.name} value={p.name}>
                  {p.name}
                </option>
              ))}
            </select>
          </label>
          <button onClick={run} disabled={busy}>
            {busy ? "Playing…" : "Run"}
          </button>
        </div>
        {busy && <div className="ds-progress" aria-label="Running" />}
      </section>
      <AgainstTeam sim={sim} n={n} />
      {error && <p className="error">{error}</p>}
      {report && (
        <section className="ds-card">
          <p className="muted small">
            {report.matches} matches each, {report.sim === "engine" ? "2D engine" : "instant results"}, in {report.seconds.toFixed(1)} s.
          </p>
          <table className="ds-grid">
            <thead>
              <tr>
                <th>Measure</th>
                <th className="num">Defaults</th>
                <th className="num">{label}</th>
                <th className="num">Difference</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {report.rows.map((r) => {
                const d = r.b - r.a;
                const rel = r.a !== 0 ? (d / Math.abs(r.a)) * 100 : 0;
                const w = Math.min(100, Math.abs(rel) * 2);
                return (
                  <tr key={r.key}>
                    <td>{r.label}</td>
                    <td className="num muted">{show(r.a, r.format)}</td>
                    <td className="num">
                      <strong>{show(r.b, r.format)}</strong>
                    </td>
                    <td className={`num ${Math.abs(rel) < 0.5 ? "muted" : d > 0 ? "ds-up" : "ds-down"}`}>
                      {d > 0 ? "+" : ""}
                      {show(d, r.format)}
                      {r.a !== 0 && Math.abs(rel) >= 0.5 && <span className="small"> ({rel > 0 ? "+" : ""}{rel.toFixed(0)}%)</span>}
                    </td>
                    <td className="ds-barcell">
                      <span className={`ds-bar ${d >= 0 ? "up" : "down"}`} style={{ width: `${w}%` }} />
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </section>
      )}
    </div>
  );
}

const OWN = "__own__";

/** Your club, with any tactic, against any club you pick. */
function AgainstTeam({ sim, n }: { sim: Sim; n: number }) {
  const [comps, setComps] = useState<CompetitionRow[]>([]);
  const [comp, setComp] = useState<number | null>(null);
  const [clubs, setClubs] = useState<ClubRow[]>([]);
  const [club, setClub] = useState<number | null>(null);
  const [home, setHome] = useState(true);
  const [saved, setSaved] = useState<string[]>([]);
  const [tactic, setTactic] = useState(OWN);
  const [report, setReport] = useState<VsReport | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    api
      .competitions()
      .then((cs) => {
        const leagues = cs.filter((c) => c.kind === "league").sort((a, b) => a.nation_name.localeCompare(b.nation_name) || (a.tier ?? 9) - (b.tier ?? 9));
        setComps(leagues);
        if (leagues.length) setComp(leagues[0].id);
      })
      .catch(() => {});
    api
      .tacticView()
      .then((v) => setSaved(v.saved))
      .catch(() => {});
  }, []);
  useEffect(() => {
    if (comp === null) return;
    api
      .leagueClubs(comp)
      .then((cs) => {
        const sorted = [...cs].sort((a, b) => a.name.localeCompare(b.name));
        setClubs(sorted);
        setClub(sorted[0]?.id ?? null);
      })
      .catch(() => setClubs([]));
  }, [comp]);
  const run = async () => {
    if (club === null) return;
    setBusy(true);
    setError(null);
    try {
      setReport(await studioApi.benchVs(sim, Math.min(n, 500), club, home, tactic === OWN ? null : tactic));
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };
  const pct = (v: number) => `${v.toFixed(1)}%`;
  const rows: [string, (s: VsReport["us"]) => string][] = [
    ["Goals", (s) => s.goals.toFixed(2)],
    ["Expected goals", (s) => s.xg.toFixed(2)],
    ["Shots", (s) => s.shots.toFixed(1)],
    ["Possession", (s) => pct(s.possession)],
    ["Pass completion", (s) => pct(s.pass_completion)],
  ];
  return (
    <>
      <section className="ds-card">
        <h3 className="ds-card-title">Against a team</h3>
        <p className="muted small">
          Plays your club against any club you pick, many times with different random seeds, using your current tactic or one of your saved tactics. Use it to try a plan before a big match. Nothing in your save changes.
        </p>
        <div className="ds-toolbar">
          <label className="ds-pick">
            <span className="muted small">League</span>
            <select value={comp ?? ""} onChange={(e) => setComp(Number(e.target.value))}>
              {comps.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.nation_name}: {c.name}
                </option>
              ))}
            </select>
          </label>
          <label className="ds-pick">
            <span className="muted small">Opponent</span>
            <select value={club ?? ""} onChange={(e) => setClub(Number(e.target.value))}>
              {clubs.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.name}
                </option>
              ))}
            </select>
          </label>
          <div className="ds-segment" role="group" aria-label="Venue">
            <button className={home ? "active" : ""} onClick={() => setHome(true)}>
              Home
            </button>
            <button className={!home ? "active" : ""} onClick={() => setHome(false)}>
              Away
            </button>
          </div>
          <label className="ds-pick">
            <span className="muted small">Your tactic</span>
            <select value={tactic} onChange={(e) => setTactic(e.target.value)}>
              <option value={OWN}>The tactic in use</option>
              {saved.map((s) => (
                <option key={s} value={s}>
                  {s}
                </option>
              ))}
            </select>
          </label>
          <button onClick={run} disabled={busy || club === null}>
            {busy ? "Playing…" : "Play"}
          </button>
        </div>
        {busy && <div className="ds-progress" aria-label="Running" />}
        {error && <p className="error">{error}</p>}
      </section>
      {report && (
        <section className="ds-card">
          <p className="muted small">
            {report.tactic} against {report.opponent} ({report.home ? "home" : "away"}), {report.matches} matches, {report.sim === "engine" ? "2D engine" : "instant results"}, in {report.seconds.toFixed(1)} s.
          </p>
          <div className="ds-vs-result">
            <span className="ds-vs-w" style={{ flex: Math.max(report.win, 0.5) }}>Won {pct(report.win)}</span>
            <span className="ds-vs-d" style={{ flex: Math.max(report.draw, 0.5) }}>Drew {pct(report.draw)}</span>
            <span className="ds-vs-l" style={{ flex: Math.max(report.loss, 0.5) }}>Lost {pct(report.loss)}</span>
          </div>
          <table className="ds-grid">
            <thead>
              <tr>
                <th>Per match</th>
                <th className="num">You</th>
                <th className="num">{report.opponent}</th>
              </tr>
            </thead>
            <tbody>
              {rows.map(([label, f]) => (
                <tr key={label}>
                  <td>{label}</td>
                  <td className="num">
                    <strong>{f(report.us)}</strong>
                  </td>
                  <td className="num">{f(report.them)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </section>
      )}
    </>
  );
}
