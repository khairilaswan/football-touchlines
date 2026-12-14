import { useEffect, useMemo, useState } from "react";
import { niceDate } from "../api";
import { PlayerLink } from "../ui/GameNav";
import { usePrefs } from "../ui/prefs";
import Tabs from "../ui/Tabs";
import { pdsApi } from "./api";
import { iconOf } from "./icons";
import StateChips, { ImpactArrows } from "./StateChips";
import type { CatalogueEntry, MatchReport, MatchdayOverview, PdsOverview } from "./types";
import "./pds.css";

type Section = "now" | "matchday" | "log" | "matches" | "guide";

/** The post-match lines of one report: standouts, flops and why they played that way. */
export function PeakLines({ report, ours }: { report: MatchReport; ours?: number }) {
  return (
    <div>
      {report.lines.map((l) => (
        <div key={l.player} className={`pds-peak ${l.peak ? "peak" : ""} ${l.flop ? "flop" : ""}`}>
          <strong className="num">{l.rating.toFixed(1)}</strong> <PlayerLink id={l.player} name={l.name} />
          {ours !== undefined && l.team !== ours && <span className="muted small"> (opponent)</span>}
          <span> · {l.headline}</span>
          {(l.goals > 0 || l.assists > 0) && (
            <span className="muted small">
              {" "}
              ({[l.goals && `${l.goals} goal${l.goals > 1 ? "s" : ""}`, l.assists && `${l.assists} assist${l.assists > 1 ? "s" : ""}`].filter(Boolean).join(", ")})
            </span>
          )}
          {l.causes.length > 0 ? (
            <div className="causes">Behind it: {l.causes.join(", ")}</div>
          ) : (
            <div className="causes">
              {l.flop ? "Nothing you know of behind it — worth checking in with him." : "Nothing you know of behind it: just a good day."}
            </div>
          )}
        </div>
      ))}
      {report.swings.length > 0 && (
        <details>
          <summary className="muted small">How the mood swung ({report.swings.length})</summary>
          <ul className="pds-log">
            {report.swings.map((s, i) => (
              <li key={i}>{s}</li>
            ))}
          </ul>
        </details>
      )}
    </div>
  );
}

/** Squad > Player states: who is flying, who is down, staff observations, matchday readiness and reports. */
export default function PdsPanel({ refresh }: { refresh?: number }) {
  const [prefs] = usePrefs();
  const [v, setV] = useState<PdsOverview | null>(null);
  const [md, setMd] = useState<MatchdayOverview | null>(null);
  const [cat, setCat] = useState<CatalogueEntry[]>([]);
  const [section, setSection] = useState<Section>("now");
  const [error, setError] = useState<string | null>(null);
  const [filter, setFilter] = useState("");

  const load = () => pdsApi.overview().then(setV).catch((e) => setError(String(e)));
  useEffect(() => {
    load();
  }, [refresh]);
  useEffect(() => {
    if (section === "guide" && !cat.length) pdsApi.catalogue().then(setCat).catch(() => {});
    if (section === "matchday") pdsApi.matchday().then(setMd).catch(() => setMd(null));
  }, [section, refresh]);

  const shownCat = useMemo(() => {
    const f = filter.trim().toLowerCase();
    return cat.filter(
      (c) =>
        !f ||
        c.name.toLowerCase().includes(f) ||
        c.blurb.toLowerCase().includes(f) ||
        c.effect_qualitative.toLowerCase().includes(f) ||
        c.effect.toLowerCase().includes(f),
    );
  }, [cat, filter]);

  if (error) return <p className="error">{error}</p>;
  if (!v) return <p className="muted">Loading…</p>;

  const up = v.players.filter((p) => p.states.some((s) => !s.passive && s.good));
  const down = v.players.filter((p) => p.states.some((s) => !s.passive && !s.good));
  const activeCount = v.players.filter((p) => p.states.some((s) => !s.passive)).length;

  return (
    <div className="pds-page">
      <Tabs
        value={section}
        onChange={setSection}
        tabs={[
          ["now", "Right now", activeCount + v.clues.length || undefined, "Who is lifted, who is down, staff observations, and the team's mood"],
          ["matchday", v.is_matchday ? "Matchday ready" : "Next match", undefined, "Fixture-aware readiness (Home, Cup, Derby, Fresh legs) and scouted opponent intel"],
          ["log", "Log", v.log.length || undefined, "Every state you know about, when it started and ended, and how you found out"],
          ["matches", "Match reports", v.reports.length || undefined, "Standout and nightmare performances and what was behind them"],
          ["guide", "All states", undefined, "Every state there is, how it feels and how long it lasts"],
        ]}
      />
      {v.off && (
        <p className="tag warn">
          Performance Dynamics are switched off for this save. Players play to their attributes only.{" "}
          <button className="link" onClick={() => pdsApi.setOff(false).then(load)}>
            Switch back on
          </button>
        </p>
      )}

      {section === "now" && (
        <div className="pds-grid">
          <div className="pds-card">
            <h3>The team</h3>
            {v.team.length ? <StateChips states={v.team} named showNumbers={prefs.pdsNumbers} /> : <p className="muted small">Nothing affecting the whole side right now.</p>}
            {v.manager.length > 0 && (
              <>
                <h3 style={{ marginTop: 12 }}>You</h3>
                <StateChips states={v.manager} named showNumbers={prefs.pdsNumbers} />
              </>
            )}
            <p className="muted small" style={{ marginTop: 10 }} data-tip="How much your team talks and touchline shouts lift or rattle players. It comes from your man management, how much the squad trusts you, and your own states.">
              Your voice in the dressing room:{" "}
              <span className="pds-meter">
                <span style={{ width: `${Math.min(100, (v.talk_power / 1.6) * 100)}%` }} />
              </span>{" "}
              {v.talk_power >= 1.15 ? "they hang on your words" : v.talk_power >= 0.9 ? "they listen" : "it isn't landing"}
            </p>
          </div>
          <div className="pds-card">
            <h3>Lifted ({up.length})</h3>
            {up.length ? (
              up.map((p) => (
                <div className="pds-row" key={p.id}>
                  <span className="pds-who">
                    <span className="muted small">{p.position}</span> <PlayerLink id={p.id} name={p.name} />
                  </span>
                  <StateChips states={p.states.filter((s) => !s.passive && s.good)} named max={3} showNumbers={prefs.pdsNumbers} />
                </div>
              ))
            ) : (
              <p className="muted small">Nobody is flying right now.</p>
            )}
          </div>
          <div className="pds-card">
            <h3>Down ({down.length})</h3>
            {down.length ? (
              down.map((p) => (
                <div className="pds-row" key={p.id}>
                  <span className="pds-who">
                    <span className="muted small">{p.position}</span> <PlayerLink id={p.id} name={p.name} />
                  </span>
                  <StateChips states={p.states.filter((s) => !s.passive && !s.good)} named max={3} showNumbers={prefs.pdsNumbers} />
                </div>
              ))
            ) : (
              <p className="muted small">Nobody you know of is struggling.</p>
            )}
          </div>
          <div className="pds-card">
            <h3>Staff observations ({v.clues.length})</h3>
            {v.clues.length ? (
              v.clues.map((c, i) => (
                <div className="pds-clue" key={`${c.player}-${i}`}>
                  <div>
                    <span className="muted small">{c.position}</span> <PlayerLink id={c.player} name={c.name} />
                    <span className="muted small"> · {c.role} ({c.by})</span>
                  </div>
                  <div className="small">&ldquo;{c.text}&rdquo;</div>
                </div>
              ))
            ) : (
              <p className="muted small">
                Nothing unusual flagged by your coaches or medical staff. Build trust with players, keep your captain close, and hire sharp backroom staff to spot hidden issues early.
              </p>
            )}
          </div>
        </div>
      )}

      {section === "matchday" && (
        <div className="pds-grid">
          {!md ? (
            <div className="pds-card">
              <p className="muted small">No upcoming fixture to preview right now.</p>
            </div>
          ) : (
            <>
              <div className="pds-card">
                <h3>
                  {md.title} <span className="muted small">{niceDate(md.date, false)}</span>
                </h3>
                <p className="muted small" style={{ marginTop: 0 }}>
                  Fixture-aware states (Home, Cup, Derby, Fresh legs) combine here. On-the-day surprises still unfold after kick-off.
                </p>
                {md.team.length ? <StateChips states={md.team} named showNumbers={prefs.pdsNumbers} /> : <p className="muted small">No special team mood for this fixture.</p>}
                {md.players.length > 0 && (
                  <div style={{ marginTop: 10 }}>
                    {md.players.slice(0, 12).map((p) => (
                      <div className="pds-row" key={p.id}>
                        <span className="pds-who">
                          <span className="muted small">{p.position}</span> <PlayerLink id={p.id} name={p.name} />
                        </span>
                        <ImpactArrows impact={p.impact} />
                        <StateChips states={p.states} named max={2} showNumbers={prefs.pdsNumbers} />
                      </div>
                    ))}
                  </div>
                )}
              </div>
              <div className="pds-card">
                <h3>{md.opponent_name} — scouting &amp; public intel</h3>
                {md.opponent_team.length > 0 && (
                  <div style={{ marginBottom: 8 }}>
                    <StateChips states={md.opponent_team} named showNumbers={prefs.pdsNumbers} />
                  </div>
                )}
                {md.opponent_intel.length ? (
                  md.opponent_intel.map((p) => (
                    <div className="pds-row" key={p.id}>
                      <span className="pds-who">
                        <span className="muted small">{p.position}</span> <PlayerLink id={p.id} name={p.name} />
                      </span>
                      <StateChips states={p.states} named max={2} showNumbers={prefs.pdsNumbers} />
                    </div>
                  ))
                ) : (
                  <p className="muted small">No dressing-room intel uncovered on {md.opponent_name} yet. Stronger scouts and analysts uncover hidden issues in the days before kick-off.</p>
                )}
              </div>
            </>
          )}
        </div>
      )}

      {section === "log" && (
        <div className="pds-card">
          {v.log.length ? (
            <ul className="pds-log">
              {v.log.map((e, i) => (
                <li key={i} className={e.on ? "" : "off"}>
                  <span className="date">{niceDate(e.date, false)}</span>
                  <span>{iconOf(e.icon)}</span>
                  <span>
                    {e.player ? <PlayerLink id={e.player} name={e.who} /> : <strong>{e.who}</strong>} {e.on ? "gained" : "lost"} <strong className={e.good ? "pds-up" : "pds-down"}>{e.name}</strong>: {e.cause}
                    {e.how && <span className="muted small"> (you heard {e.how})</span>}
                  </span>
                </li>
              ))}
            </ul>
          ) : (
            <p className="muted small">Nothing logged yet. States show up here as they start and end.</p>
          )}
        </div>
      )}

      {section === "matches" && (
        <div className="pds-grid">
          {v.reports.length ? (
            v.reports.map((r) => (
              <div className="pds-card" key={r.fixture_id}>
                <h3>
                  {r.title} <span className="muted small">{niceDate(r.date, false)}</span>
                </h3>
                <PeakLines report={r} />
              </div>
            ))
          ) : (
            <p className="muted small">No match reports yet. One appears after each of your matches.</p>
          )}
        </div>
      )}

      {section === "guide" && (
        <div className="pds-card">
          <p className="small">
            Players are not machines. Praise, a recall, a derby, a home crowd, a leader&apos;s shout or a hat-trick can lift a player for a match or a few weeks; a broken promise, a night out or a
            bad run can drag him down. Midweek you see the human mood and staff observations; on Matchday everything combines into fixture readiness, and live swings unfold on the pitch.
            Hidden states are uncovered through trust, teammates (unless they cover for a close mate), backroom staff, press leaks, or opposition scouting.
          </p>
          <input placeholder="Search states…" value={filter} onChange={(e) => setFilter(e.target.value)} style={{ margin: "8px 0" }} />
          {shownCat.map((c) => (
            <div className="pds-row" key={c.kind}>
              <span className="pds-who">
                {iconOf(c.icon)} <strong className={c.good ? "pds-up" : "pds-down"}>{c.name}</strong>
                {c.team && <span className="muted small"> (team)</span>}
                {c.passive && <span className="muted small"> (context)</span>}
              </span>
              <span className="small">
                {c.blurb} <span className="muted">· {prefs.pdsNumbers ? c.effect : c.effect_qualitative} · {c.length}</span>
              </span>
            </div>
          ))}
          <p style={{ marginTop: 10 }}>
            {v.off ? (
              <button onClick={() => pdsApi.setOff(false).then(load)}>Switch Performance Dynamics on</button>
            ) : (
              <button className="ghost" data-tip="Players then play to their attributes only. You can switch it back on any time." onClick={() => pdsApi.setOff(true).then(load)}>
                Switch Performance Dynamics off for this save
              </button>
            )}
          </p>
        </div>
      )}
    </div>
  );
}
