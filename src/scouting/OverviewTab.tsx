// Scouting overview: the network, budget, philosophy, partners, schools and record.
import { useState } from "react";
import { money, niceDate } from "../api";
import { PlayerLink } from "../ui/GameNav";
import { scoutApi } from "./api";
import type { NationView, Overview, Philosophy } from "./types";
import { Empty, Meter, Panel } from "./ui";

export default function OverviewTab({ o, reload, go }: { o: Overview; reload: () => void; go: (tab: string) => void }) {
  const [error, setError] = useState<string | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const [nation, setNation] = useState<string | null>(null);
  const act = async (task: () => Promise<unknown>) => {
    setError(null);
    try {
      const out = await task();
      setNote(typeof out === "string" ? out : null);
      reload();
    } catch (e) {
      setError(String(e));
    }
  };
  const b = o.budget;
  const k = o.kpis;
  const shown = o.nations.find((n) => n.code === nation) ?? null;
  const usedPct = b.total > 0 ? Math.round((b.spent / b.total) * 100) : 0;

  return (
    <div className="sc-overview">
      <div className="sc-kpis">
        <button className="sc-kpi" onClick={() => go("reports")}>
          <small>New reports</small>
          <strong>{o.counts.new_reports}</strong>
        </button>
        <button className="sc-kpi" onClick={() => go("meeting")}>
          <small>Meeting agenda</small>
          <strong>{o.counts.meeting}</strong>
        </button>
        <button className="sc-kpi" onClick={() => go("intel")}>
          <small>New intel</small>
          <strong>{o.counts.intel}</strong>
        </button>
        <button className="sc-kpi" onClick={() => go("assignments")}>
          <small>Active assignments</small>
          <strong>{o.counts.assignments}</strong>
        </button>
        <div className="sc-kpi">
          <small>Budget left</small>
          <strong>{money(b.left)}</strong>
          <Meter value={100 - usedPct} tone={usedPct > 90 ? "bad" : usedPct > 70 ? "warn" : "good"} tip={`${usedPct}% of the season's budget spent`} wide />
        </div>
      </div>
      {note && <p className="sc-note">{note}</p>}
      {error && <p className="error small">{error}</p>}

      <div className="sc-grid">
        <Panel title="How we scout">
          <div className="sc-philos">
            {o.philosophies.map(([key, name, blurb]) => (
              <button
                key={key}
                className={`sc-philo ${o.philosophy === key ? "active" : ""}`}
                disabled={!o.can_act}
                onClick={() => act(() => scoutApi.setPhilosophy(key as Philosophy))}
              >
                <strong>{name}</strong>
                <small>{blurb}</small>
              </button>
            ))}
          </div>
          <label className="sc-switch">
            <input type="checkbox" checked={o.delegate} disabled={!o.can_act || !o.head} onChange={(e) => act(() => scoutApi.setDelegate(e.target.checked))} />
            <span>
              <strong>Let {o.head ?? "a head of recruitment"} run it</strong>
              <small className="muted">
                {o.head
                  ? "He sets assignments when scouts are free and puts his top finds on the shortlist each week."
                  : "Hire a chief scout or head of recruitment to hand this over."}
              </small>
            </span>
          </label>
        </Panel>

        <Panel title="Budget this season">
          <dl className="sc-dl">
            <dt>Total</dt>
            <dd>{money(b.total)}</dd>
            {b.lines.map(([l, v]) => (
              <span key={l} className="dl-row">
                <dt>{l}</dt>
                <dd>{money(v)}</dd>
              </span>
            ))}
            <dt>
              <strong>Left</strong>
            </dt>
            <dd>
              <strong>{money(b.left)}</strong>
            </dd>
          </dl>
          <p className="muted small">
            A scout costs {money(b.week_home)} a week at home and {money(b.week_abroad)} abroad.{" "}
            {!b.abroad_ok && <span className="sc-warn">The money for trips abroad has run out, so scouts abroad are paused.</span>}
          </p>
        </Panel>
      </div>

      <Panel title="Scouting network" action={<span className="muted small">Click a country for its regions and leagues</span>}>
        <div className="sc-map">
          {o.nations.map((n) => (
            <NationTile key={n.code} n={n} active={nation === n.code} onClick={() => setNation(nation === n.code ? null : n.code)} />
          ))}
        </div>
        {shown && (
          <div className="sc-nation">
            <div className="sc-grid">
              <div>
                <h4>Regions in {shown.name}</h4>
                {shown.regions.length ? (
                  shown.regions.map((r) => (
                    <div key={r.name} className="sc-bar-row">
                      <span>{r.name}</span>
                      <Meter value={r.knowledge} wide />
                      <span className="small muted">{r.knowledge}%</span>
                    </div>
                  ))
                ) : (
                  <p className="muted small">No regions on record.</p>
                )}
              </div>
              <div>
                <h4>Leagues and data</h4>
                {shown.leagues.map(([id, name, has]) => (
                  <div key={id} className="sc-bar-row">
                    <span>{name}</span>
                    {has ? (
                      <span className="sc-tag good">Data pack</span>
                    ) : (
                      <button className="small secondary" disabled={!o.can_act} onClick={() => act(() => scoutApi.buyPack(id))}>
                        Buy data ({money(b.pack_price)})
                      </button>
                    )}
                  </div>
                ))}
                <p className="muted small">A data pack adds league percentiles to reports and raises what you know about every player there.</p>
              </div>
            </div>
          </div>
        )}
      </Panel>

      <div className="sc-grid">
        <Panel title={`Partner clubs (${o.partners.length} of ${o.max_partners})`}>
          {o.partners.length === 0 && <p className="muted small">A partner club tips you off about its best young players and sends you reports from its league.</p>}
          {o.partners.map(([id, name, nation, since]) => (
            <div key={id} className="sc-bar-row">
              <span>
                <strong>{name}</strong> <span className="muted small">{nation}</span>
              </span>
              <span className="muted small">since {niceDate(since, true)}</span>
              {o.can_act && (
                <button className="small secondary" onClick={() => act(() => scoutApi.partnerDrop(id))}>
                  End
                </button>
              )}
            </div>
          ))}
          {o.can_act && o.partners.length < o.max_partners && o.partner_candidates.length > 0 && (
            <>
              <h4>Clubs open to a deal</h4>
              {o.partner_candidates.slice(0, 6).map(([id, name, nation, tier]) => (
                <div key={id} className="sc-bar-row">
                  <span>
                    {name} <span className="muted small">{nation}, tier {tier}</span>
                  </span>
                  <button className="small secondary" onClick={() => act(() => scoutApi.partnerAdd(id))}>
                    Partner ({money(b.partner_price)} a season)
                  </button>
                </div>
              ))}
            </>
          )}
        </Panel>

        <Panel title="Schools network">
          <p className="muted small">Local scouts watch school and grassroots football. A bigger network brings more and better kids to your youth intake.</p>
          <div className="sc-levels">
            {Array.from({ length: o.school_levels + 1 }, (_, i) => (
              <button key={i} className={`small ${o.schools_level === i ? "" : "secondary"}`} disabled={!o.can_act} onClick={() => act(() => scoutApi.schools(i))}>
                {i === 0 ? "None" : `Level ${i}`}
              </button>
            ))}
          </div>
          {o.schools_level > 0 && <p className="muted small">Costs {money(b.school_price * o.schools_level)} a month.</p>}
          {o.school_finds.length > 0 && (
            <table className="sc-mini">
              <tbody>
                {o.school_finds.map((f, i) => (
                  <tr key={i}>
                    <td>
                      <strong>{f.name}</strong>
                    </td>
                    <td className="muted small">
                      {f.age}, {f.position}
                    </td>
                    <td>{"★".repeat(f.promise)}</td>
                    <td className="small muted">{f.joined ? <PlayerLink id={f.joined} name="Joined" /> : `Intake ${f.ready_for}`}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </Panel>
      </div>

      <div className="sc-grid">
        <Panel title={`Recruitment record ${k.season}`}>
          <p>{k.verdict}</p>
          <div className="sc-kpis small-kpis">
            <div className="sc-kpi">
              <small>Signings</small>
              <strong>{k.signings}</strong>
            </div>
            <div className="sc-kpi">
              <small>Scouted first</small>
              <strong>{k.scouted_share}%</strong>
            </div>
            <div className="sc-kpi">
              <small>Fees</small>
              <strong>{money(k.fees)}</strong>
            </div>
            <div className="sc-kpi">
              <small>Worth now</small>
              <strong>{money(k.value_now)}</strong>
            </div>
            <div className="sc-kpi">
              <small>Regulars</small>
              <strong>{k.regulars}</strong>
            </div>
            <div className="sc-kpi">
              <small>Avg rating</small>
              <strong>{k.avg_rating?.toFixed(2) ?? "–"}</strong>
            </div>
          </div>
          {k.rows.length > 0 && (
            <table className="sc-mini">
              <thead>
                <tr>
                  <th>Player</th>
                  <th className="num">Fee</th>
                  <th className="num">Worth now</th>
                  <th className="num">Minutes</th>
                  <th className="num">Rating</th>
                </tr>
              </thead>
              <tbody>
                {k.rows.map((r) => (
                  <tr key={r.player}>
                    <td>
                      <PlayerLink id={r.player} name={r.name} />
                      {r.scouted && (
                        <span className="sc-tag" data-tip="Your scouts reported on him before he signed">
                          Scouted
                        </span>
                      )}
                      {r.sold_for !== null && <span className="muted small"> sold for {money(r.sold_for)}</span>}
                    </td>
                    <td className="num">{money(r.fee)}</td>
                    <td className="num">{money(r.value_now)}</td>
                    <td className="num">{r.minutes_share}%</td>
                    <td className="num">{r.rating?.toFixed(2) ?? "–"}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </Panel>

        <Panel title="On the road">
          {o.stories.length ? (
            <ul className="sc-stories">
              {o.stories.map(([d, t], i) => (
                <li key={i}>
                  <span className="muted small">{niceDate(d, false)}</span> {t}
                </li>
              ))}
            </ul>
          ) : (
            <Empty>No stories from the scouts yet.</Empty>
          )}
        </Panel>
      </div>
    </div>
  );
}

function NationTile({ n, active, onClick }: { n: NationView; active: boolean; onClick: () => void }) {
  const level = n.knowledge >= 70 ? "high" : n.knowledge >= 40 ? "mid" : n.knowledge > 0 ? "low" : "none";
  return (
    <button className={`sc-nation-tile k-${level} ${active ? "active" : ""}`} onClick={onClick} data-tip={`${n.name}: ${n.knowledge}% known, ${n.players_known} players on file`}>
      <span className="sc-nt-head">
        <strong>{n.name}</strong>
        {n.home && <span className="sc-tag">Home</span>}
      </span>
      <Meter value={n.knowledge} wide />
      <span className="sc-nt-foot small">
        {n.scouts.length > 0 && <span>🔭 {n.scouts.length}</span>}
        {n.partners.length > 0 && <span>🤝 {n.partners.length}</span>}
        {n.leagues.some(([, , has]) => has) && <span>📊</span>}
        <span className="muted">{n.knowledge}%</span>
      </span>
    </button>
  );
}
