import { useEffect, useState } from "react";
import { CountUp } from "../../ui/motion";
import { InHeader } from "../../ui/HeaderSlot";
import { ClubLink } from "../../ui/GameNav";
import { api, money, niceDate } from "../../api";
import type { CareerHeader, Id, MarketView } from "../../types";
import type { SearchRow } from "../../recruitment/types";
import { recruitApi } from "../../recruitment/api";
import PlayerFinder from "../../recruitment/PlayerFinder";
import { DealCard, ProspectDialog, abilityText } from "./market";
import { EntityLink } from "../../ui/EntityCard";
import { ListOrValueChart } from "../../recruitment/ValueScatter";
import { usePrefs } from "../../ui/prefs";
import { isActivelyScouting, useHighlightVersion } from "../../ui/PlayerHighlightStore";
import { computeTransfersPulse } from "./v4BroadcastHelpers";

type Sub = "search" | "deals" | "news";

export default function TransfersPanel({
  header,
  refresh,
  onPlayer,
  onChange,
  onDeadlineDay,
}: {
  header: CareerHeader;
  refresh: number;
  onPlayer: (id: Id) => void;
  onChange: () => void;
  onDeadlineDay?: () => void;
}) {
  const [prefs] = usePrefs();
  const isV4 = prefs.uiVersion === "v4";
  useHighlightVersion();
  const [view, setView] = useState<MarketView | null>(null);
  const [sub, setSub] = useState<Sub>(() => (header.bids_waiting > 0 && !sessionStorage.getItem("fsw.finder") ? "deals" : "search"));
  // The assistant opened the player search with a filter on.
  useEffect(() => {
    const f = () => setSub("search");
    window.addEventListener("fsw-finder", f);
    return () => window.removeEventListener("fsw-finder", f);
  }, []);
  const [comps, setComps] = useState<[Id, string][]>([]);
  const [open, setOpen] = useState<Id | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api.marketView().then(setView).catch((e) => setError(String(e)));
  }, [refresh]);

  useEffect(() => {
    recruitApi
      .view()
      .then((v) => setComps(v.competitions))
      .catch(() => setComps([]));
  }, []);

  const update = (v: MarketView) => {
    setView(v);
    onChange();
  };

  if (!view) return <p className="muted">{error ?? "Loading…"}</p>;
  const live = view.deals.filter((d) => d.stage !== "done" && d.stage !== "collapsed");
  const finished = view.deals.filter((d) => d.stage === "done" || d.stage === "collapsed");
  const isDeadline = header.date.endsWith("-08-31") || header.date.endsWith("-01-31");

  const pulse = computeTransfersPulse(view);

  return (
    <>
      {isV4 ? (
        <section className="v4-screen-hero v4-transfers-hero" aria-label="Transfer Room broadcast overview">
          <div className="v4-hero-top">
            <div>
              <span className="v4-hero-kicker">RECRUITMENT &amp; NEGOTIATIONS</span>
              <h1 className="v4-hero-title">Transfer Room</h1>
            </div>
            <div className="row tight">
              {onDeadlineDay && isDeadline && (
                <button
                  type="button"
                  className="v4-cta-gloss"
                  onClick={onDeadlineDay}
                  data-tip="Enter live hour-by-hour Transfer Deadline Day coverage (09:00 → 23:00)"
                >
                  🔥 Enter Deadline Day
                </button>
              )}
              <span className={`v4-hero-ribbon ${pulse.windowOpen ? "is-live" : ""}`}>
                <span>
                  {view.window_open && view.window_closes
                    ? `WINDOW OPEN · CLOSES ${niceDate(view.window_closes, false)}`
                    : `WINDOW SHUT · OPENS ${niceDate(view.window_opens, false)}`}
                </span>
              </span>
            </div>
          </div>

          <div className="v4-kpi-grid">
            <div className="v4-kpi-card tone-volt">
              <span className="v4-kpi-label">Transfer Budget</span>
              <strong className="v4-kpi-val"><CountUp value={view.transfer_budget} format={money} /></strong>
              <span className="v4-kpi-sub">{pulse.windowLabel}</span>
            </div>
            <div className="v4-kpi-card tone-cyan">
              <span className="v4-kpi-label">Wage Headroom</span>
              <strong className={`v4-kpi-val ${view.wage_room < 0 ? "negative" : ""}`}>
                <CountUp value={view.wage_room} format={money} />/wk
              </strong>
              <div className="v4-meter-bar" aria-label={`Wage budget ${pulse.wageUsedPct}% committed`}>
                <span style={{ width: `${pulse.wageUsedPct}%` }} />
              </div>
              <span className="v4-kpi-sub">{pulse.wageUsedPct}% of {money(view.wage_budget)}/wk used</span>
            </div>
            <div className="v4-kpi-card tone-gold">
              <span className="v4-kpi-label">Active Deals</span>
              <strong className="v4-kpi-val">{pulse.liveDealsCount}</strong>
              <span className="v4-kpi-sub">{pulse.finishedDealsCount} completed / closed this window</span>
            </div>
            <div className="v4-kpi-card tone-crimson">
              <span className="v4-kpi-label">Instalments</span>
              <strong className="v4-kpi-val">{money(view.installments_due_to_us)}</strong>
              <span className="v4-kpi-sub">In · {money(view.installments_owed)} owed out</span>
            </div>
          </div>
        </section>
      ) : (
      <>
      <header className="page-head spread">
        <h1>Transfers</h1>
        <div className="row tight">
          {onDeadlineDay && isDeadline && (
            <button
              type="button"
              onClick={onDeadlineDay}
              data-tip="Enter live hour-by-hour Transfer Deadline Day coverage (09:00 → 23:00)"
            >
              🔥 Enter Deadline Day!
            </button>
          )}
          <span className={`tag ${view.window_open ? "good" : ""}`}>
            {view.window_open && view.window_closes
              ? `Window open until ${niceDate(view.window_closes, false)}`
              : `Window shut until ${niceDate(view.window_opens, false)}`}
          </span>
        </div>
      </header>
      <div className="cards">
        <div className="card stat">
          <small className="muted">Transfer budget</small>
          <strong><CountUp value={view.transfer_budget} format={money} /></strong>
        </div>
        <div className="card stat">
          <small className="muted">Wage room</small>
          <strong className={view.wage_room < 0 ? "negative" : ""}><CountUp value={view.wage_room} format={money} />/wk</strong>
          <small className="muted">of {money(view.wage_budget)}/wk</small>
        </div>
        <div className="card stat">
          <small className="muted">Instalments</small>
          <strong>
            {money(view.installments_due_to_us)} in · {money(view.installments_owed)} out
          </strong>
        </div>
      </div>
      </>
      )}
      {!view.can_trade && (
        <p className="muted small">
          {header.seat.owner && !header.seat.manager
            ? "Your manager runs signings. As owner you set the transfer and wage budgets on the Club screen."
            : "This career is over."}
        </p>
      )}
      {error && <p className="error small">{error}</p>}

      <InHeader>
      <div className="tabs header-tabs" role="tablist">
        {(
          [
            ["search", "Find players"],
            ["deals", `Deals${live.length ? ` (${live.length})` : ""}`],
            ["news", "Transfer news"],
          ] as [Sub, string][]
        ).map(([k, t]) => (
          <button key={k} role="tab" aria-selected={sub === k} className={`subtab ${sub === k ? "active" : ""}`} onClick={() => setSub(k)}>
            {t}
            {k === "deals" && header.bids_waiting > 0 && <span className="badge">{header.bids_waiting}</span>}
          </button>
        ))}
      </div>
      </InHeader>

      {sub === "search" && (
        <PlayerFinder
          competitions={comps}
          note="Abilities you have not scouted show as a range."
          refresh={refresh}
          table={(rows: SearchRow[]) => (
          <ListOrValueChart
            players={rows.map((r) => r.player)}
            onPlayer={setOpen}
            list={
          <table className="clickable">
            <thead>
              <tr>
                <th>Name</th>
                <th>Pos</th>
                <th className="num">Age</th>
                <th className="num">Ability</th>
                <th>Club</th>
                <th className="num">Value</th>
                <th className="num">Wage</th>
                <th>Contract</th>
                <th></th>
              </tr>
            </thead>
            <tbody>
              {rows.map(({ player: p }) => (
                <tr key={p.id} data-ctx-player={p.id} data-ctx-label={p.name} onClick={() => setOpen(p.id)}>
                  <td>
                    {p.shortlisted && "★ "}
                    <EntityLink kind="player" id={p.id}>{p.name}</EntityLink>
                  </td>
                  <td>{p.position}</td>
                  <td className="num">{p.age}</td>
                  <td className="num">{abilityText(p)}</td>
                  <td>
                    <ClubLink id={p.club_id} name={p.club} />
                    {p.tier ? <span className="muted small"> D{p.tier}</span> : null}
                  </td>
                  <td className="num">{money(p.value)}</td>
                  <td className="num">{p.wage ? money(p.wage) : "–"}</td>
                  <td className="small">{p.contract_expires ? p.contract_expires.slice(0, 4) : "Free"}</td>
                  <td>
                    {isActivelyScouting(p.id) && <span className="tag good">Scouting</span>}
                    {p.listed && <span className="tag warn">Listed</span>}
                    {p.loan_listed && <span className="tag">Loan</span>}
                    {p.on_loan && <span className="tag">On loan</span>}
                    {p.club_id === header.club_id && <span className="tag">Your player</span>}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
            }
          />
          )}
        />
      )}

      {sub === "deals" && (
        <>
          {live.length === 0 && <p className="muted">No talks running. Find a player to make an offer.</p>}
          {live.map((d) => (
            <DealCard key={d.id} deal={d} today={header.date} onView={update} onPlayer={setOpen} />
          ))}
          {finished.length > 0 && (
            <>
              <h3>Recently finished</h3>
              {finished.map((d) => (
                <DealCard key={d.id} deal={d} today={header.date} onView={update} onPlayer={setOpen} />
              ))}
            </>
          )}
        </>
      )}

      {sub === "news" && (
        <table>
          <thead>
            <tr>
              <th>Date</th>
              <th>Player</th>
              <th>From</th>
              <th>To</th>
              <th className="num">Fee</th>
            </tr>
          </thead>
          <tbody>
            {view.news.length === 0 && (
              <tr>
                <td colSpan={5} className="muted">
                  No moves yet.
                </td>
              </tr>
            )}
            {view.news.map((n, i) => (
              <tr
                key={i}
                className={n.to === header.club_id || n.from === header.club_id ? "highlight" : ""}
                data-ctx-player={n.player_id}
                data-ctx-label={n.player_name}
              >
                <td className="small">{niceDate(n.date, false)}</td>
                <td>
                  <EntityLink kind="player" id={n.player_id}>{n.player_name}</EntityLink>
                </td>
                <td>
                  <ClubLink id={n.from} name={n.from_name} />
                </td>
                <td>
                  <ClubLink id={n.to} name={n.to_name} />
                </td>
                <td className="num">{n.kind === "permanent" ? money(n.fee) : n.kind === "loan" ? "Loan" : "Free"}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}

      {open !== null && (
        <ProspectDialog
          playerId={open}
          today={header.date}
          deals={view.deals}
          onClose={() => {
            setOpen(null);
            api.marketView().then(setView);
            onChange();
          }}
          onView={update}
          onDetails={(id) => onPlayer(id)}
        />
      )}
    </>
  );
}
