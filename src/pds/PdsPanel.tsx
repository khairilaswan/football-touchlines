import { useEffect, useMemo, useState } from "react";
import { niceDate } from "../api";
import { PlayerLink } from "../ui/GameNav";
import Tabs from "../ui/Tabs";
import { pdsApi } from "./api";
import { iconOf } from "./icons";
import StateChips from "./StateChips";
import type { CatalogueEntry, MatchReport, PdsOverview } from "./types";
import "./pds.css";

type Section = "now" | "log" | "matches" | "guide";

/** The post-match lines of one report: standouts and why they played that way. */
export function PeakLines({ report, ours }: { report: MatchReport; ours?: number }) {
  return (
    <div>
      {report.lines.map((l) => (
        <div key={l.player} className={`pds-peak ${l.peak ? "peak" : ""}`}>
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
            <div className="causes">Nothing you know of behind it: just a good day.</div>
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

/** Squad > Player states: who is flying, who is down, and why. */
export default function PdsPanel({ refresh }: { refresh?: number }) {
  const [v, setV] = useState<PdsOverview | null>(null);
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
  }, [section]);

  const shownCat = useMemo(() => {
    const f = filter.trim().toLowerCase();
    return cat.filter((c) => !f || c.name.toLowerCase().includes(f) || c.blurb.toLowerCase().includes(f) || c.effect.toLowerCase().includes(f));
  }, [cat, filter]);

  if (error) return <p className="error">{error}</p>;
  if (!v) return <p className="muted">Loading…</p>;

  const up = v.players.filter((p) => p.states.some((s) => s.good));
  const down = v.players.filter((p) => p.states.some((s) => !s.good));
  const unknown = v.players.filter((p) => p.hidden_hint && !p.states.length);

  return (
    <div className="pds-page">
      <Tabs
        value={section}
        onChange={setSection}
        tabs={[
          ["now", "Right now", v.players.length || undefined, "Who is lifted, who is down, and the team's own mood"],
          ["log", "Log", v.log.length || undefined, "Every state you know about, when it started and ended, and how you found out"],
          ["matches", "Match reports", v.reports.length || undefined, "Standout performances and what was behind them"],
          ["guide", "All states", undefined, "Every state there is, what it does and how long it lasts"],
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
            {v.team.length ? <StateChips states={v.team} named /> : <p className="muted small">Nothing affecting the whole side right now.</p>}
            {v.manager.length > 0 && (
              <>
                <h3 style={{ marginTop: 12 }}>You</h3>
                <StateChips states={v.manager} named />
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
                  <StateChips states={p.states.filter((s) => s.good)} hidden={p.hidden_hint} named />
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
                  <StateChips states={p.states.filter((s) => !s.good)} hidden={p.hidden_hint} named />
                </div>
              ))
            ) : (
              <p className="muted small">Nobody you know of is struggling.</p>
            )}
            {unknown.length > 0 && (
              <p className="muted small" style={{ marginTop: 8 }} data-tip="Get closer to them, ask a teammate or your assistant, or watch the papers.">
                Something you can't see is going on with {unknown.length} player{unknown.length > 1 ? "s" : ""}: {unknown.map((p) => p.name).join(", ")}.
              </p>
            )}
          </div>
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
            Players are not machines. Praise, a recall, a derby, a home crowd, a leader's shout or a hat-trick can lift a player for a match or a few weeks; a broken promise, a night out or a
            bad run can drag him down. Some players are swept up easily and others barely notice. Lifts can push an attribute past 100 for a while (physical up to 120, technical and
            goalkeeping 125, mental 130). Within one kind of state only the strongest lift and the strongest drop count, and some states stack. Values in <span className="pds-gold">gold</span>{" "}
            are above 100, <span className="pds-up">green</span> are lifted and <span className="pds-down">red</span> are down. Some states are hidden until you get close to the player, a
            teammate tells you, or a reporter writes about it.
          </p>
          <input placeholder="Search states…" value={filter} onChange={(e) => setFilter(e.target.value)} style={{ margin: "8px 0" }} />
          {shownCat.map((c) => (
            <div className="pds-row" key={c.kind}>
              <span className="pds-who">
                {iconOf(c.icon)} <strong className={c.good ? "pds-up" : "pds-down"}>{c.name}</strong>
                {c.team && <span className="muted small"> (team)</span>}
              </span>
              <span className="small">
                {c.blurb} <span className="muted">· {c.effect} · {c.length}</span>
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
