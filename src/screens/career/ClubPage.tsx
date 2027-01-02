import { MatchLink } from "../../ui/MatchLink";
import { useEffect, useState } from "react";
import { api, label, money, niceDate, ordinal, scoreText } from "../../api";
import type { FixtureRow, Id } from "../../types";
import Crest from "../../components/Crest";
import Kit from "../../components/Kit";
import Modal from "../../ui/Modal";
import Tabs from "../../ui/Tabs";
import { ClubLink, CompetitionLink, PlayerLink } from "../../ui/GameNav";
import { useFollows } from "../../ui/FollowStore";
import { NationLink } from "../../intl/NationLink";
import FixtureList from "./FixtureList";
import { abilityText } from "./market";
import { recruitApi } from "../../recruitment/api";
import { roleName } from "../../recruitment/types";
import type { ClubPage as Page, ClubPlayer } from "../../recruitment/types";
import "../../recruitment/recruitment.css";
import { EntityLink } from "../../ui/EntityCard";
import { usePrefs } from "../../ui/prefs";
import { V4ClubBroadcastHeader } from "../../ui/V4EntityHeaders";

type Sub = "overview" | "squad" | "staff" | "fixtures" | "history" | "transfers" | "ground";

function Knowledge({ value }: { value: number }) {
  return (
    <span className="knowledge" data-tip={`Your scouts know ${value}% of this player`}>
      <span style={{ width: `${value}%` }} />
    </span>
  );
}

function PlayerTable({ rows, own, loanColumn }: { rows: ClubPlayer[]; own: boolean; loanColumn?: string }) {
  const [scouted, setScouted] = useState<Record<number, string>>({});
  const [scoutErr, setScoutErr] = useState<string | null>(null);
  if (rows.length === 0) return <p className="muted">Nobody here.</p>;
  return (
    <div className="table-scroll">
    {scoutErr && <p className="error small">{scoutErr}</p>}
    <table>
      <thead>
        <tr>
          <th className="num">No.</th>
          <th>Name</th>
          <th>Pos</th>
          <th className="num">Age</th>
          <th>Nat</th>
          <th className="num" data-tip="Ability as your scouts judge it; a range until they know the player well">
            Ability
          </th>
          {!own && <th data-tip="How much your scouts know">Known</th>}
          <th className="num">Apps</th>
          <th className="num">Gls</th>
          <th className="num">Ast</th>
          <th className="num">Avg</th>
          <th className="num">Value</th>
          <th>Contract</th>
          {loanColumn && <th>{loanColumn}</th>}
        </tr>
      </thead>
      <tbody>
        {rows.map((p) => (
          <tr key={p.id} data-ctx-player={p.id} data-ctx-label={p.name}>
            <td className="num muted">{p.squad_number ?? ""}</td>
            <td>
              <PlayerLink id={p.id} name={p.name} />
              {p.injured && (
                <span className="tag bad" data-tip="Injured">
                  INJ
                </span>
              )}
              {p.listed && <span className="tag warn">Listed</span>}
              {p.shortlisted && <span className="muted"> ★</span>}
            </td>
            <td>
              <span className={`pos pos-${p.position}`}>{p.position}</span>
              {p.other_positions.length > 0 && <small className="muted"> {p.other_positions.join(" ")}</small>}
            </td>
            <td className="num">{p.age}</td>
            <td className="muted">
              <NationLink code={p.nationality} name={p.nationality} />
            </td>
            <td className="num">{abilityText(p)}</td>
            {!own && (
              <td>
                <div className="row tight">
                  <Knowledge value={p.knowledge} />
                  {p.knowledge < 100 && (
                    <button
                      type="button"
                      className="secondary small"
                      disabled={!!scouted[p.id]}
                      onClick={async () => {
                        try {
                          const due = await api.scoutPlayer(p.id);
                          setScoutErr(null);
                          setScouted((s) => ({ ...s, [p.id]: due }));
                        } catch (e) {
                          setScoutErr(String(e));
                        }
                      }}
                      data-tip={scouted[p.id] ? `Scout report due ${niceDate(scouted[p.id], false)}` : `Send a scout to watch ${p.name}`}
                    >
                      {scouted[p.id] ? "Scouting" : "Scout"}
                    </button>
                  )}
                </div>
              </td>
            )}
            <td className="num">{p.apps}</td>
            <td className="num">{p.goals}</td>
            <td className="num">{p.assists}</td>
            <td className="num">{p.average_rating?.toFixed(2) ?? "–"}</td>
            <td className="num">{money(p.value)}</td>
            <td className="muted">{p.contract_expires?.slice(0, 4) ?? "–"}</td>
            {loanColumn && <td>{p.loan_club ? <ClubLink id={p.loan_club[0]} name={p.loan_club[1]} /> : ""}</td>}
          </tr>
        ))}
      </tbody>
    </table>
    </div>
  );
}

/** The page for any club, opened by clicking its name anywhere in a career. */
export default function ClubPage({
  clubId,
  onClose,
  onScout,
  fullPage = false,
  onOpenFullPage,
}: {
  clubId: Id;
  onClose: () => void;
  onScout?: (clubId: Id) => void;
  fullPage?: boolean;
  onOpenFullPage?: () => void;
}) {
  const [prefs] = usePrefs();
  const isV4 = prefs.uiVersion === "v4";
  const [expanded, setExpanded] = useState(false);
  const showV4BroadcastHeader = isV4 && (expanded || fullPage);
  const [page, setPage] = useState<Page | null>(null);
  const [ownCaptainId, setOwnCaptainId] = useState<Id | null>(null);
  const [sub, setSub] = useState<Sub>("overview");
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    setPage(null);
    setOwnCaptainId(null);
    setError(null);
    setSub("overview");
    recruitApi
      .clubPage(clubId)
      .then((res) => {
        setPage(res);
        if (res.own) {
          api
            .tacticView()
            .then((t) => setOwnCaptainId(t.tactic?.takers?.captain ?? null))
            .catch(() => setOwnCaptainId(null));
        }
      })
      .catch((e) => setError(String(e)));
  }, [clubId]);

  if (error) {
    if (fullPage) {
      return (
        <div className="entity-fullpage-shell">
          <div className="entity-fullpage-topbar">
            <button type="button" className="secondary small" onClick={onClose}>
              ← Back
            </button>
          </div>
          <p className="error">{error}</p>
        </div>
      );
    }
    return (
      <Modal title="Club" onClose={onClose} size="profile">
        <p className="error">{error}</p>
      </Modal>
    );
  }
  if (!page) {
    if (fullPage) {
      return (
        <div className="entity-fullpage-shell">
          <div className="entity-fullpage-topbar">
            <button type="button" className="secondary small" onClick={onClose}>
              ← Back
            </button>
          </div>
          <p className="muted">Loading club…</p>
        </div>
      );
    }
    return (
      <Modal title="Club" onClose={onClose} size="profile">
        <p className="muted">Loading club…</p>
      </Modal>
    );
  }
  const { club, stadium, owner, location, standing } = page;
  const played = page.fixtures.filter((f) => f.home_goals !== null);
  const upcoming = page.fixtures.filter((f) => f.home_goals === null);

  const tabs: [Sub, string, (string | number)?, string?][] = [
    ["overview", "Overview"],
    ["squad", "Squad", page.squad.length],
    ["staff", "Staff", page.staff.length],
    ["fixtures", "Fixtures", undefined, "Results and fixtures this season"],
    ["history", "History", undefined, "Seasons, honours and records"],
    ["transfers", "Transfers", page.moves.length || undefined],
    ["ground", "Stadium and location"],
  ];

  const clubActions = (
    <>
      {onOpenFullPage && !fullPage && (
        <button type="button" className="secondary small" onClick={onOpenFullPage} data-tip="Open club profile in full-page view">
          Open full page ↗
        </button>
      )}
      <ClubFollowButton clubId={club.id} clubName={club.name} />
      {page.can_scout && onScout && (
        <button className="secondary" onClick={() => onScout(clubId)} data-tip="Send a scout to watch this club's players">
          {page.scouted_by ? `Scouted by ${page.scouted_by}` : "Scout this club"}
        </button>
      )}
    </>
  );

  const clubBody = (
    <>
      {showV4BroadcastHeader ? (
        <V4ClubBroadcastHeader
          page={page}
          preferredCaptainId={ownCaptainId}
          compact={false}
          modalBleed={!fullPage}
          actions={clubActions}
        />
      ) : (
        <header className="page-head club-head club-page-head">
          <Crest club={club.id} seed={page.kit.crest} primary={page.kit.primary} secondary={page.kit.secondary} code={page.kit.code} size={60} title={`${club.name} crest`} />
          <Kit primary={club.home_kit.primary} secondary={club.home_kit.secondary} pattern={club.home_kit.pattern} details={club.home_kit.details} size={44} />
          <Kit primary={club.away_kit.primary} secondary={club.away_kit.secondary} pattern={club.away_kit.pattern} details={club.away_kit.details} size={44} />
          <div>
            <h2>{club.name}</h2>
            <p className="muted">
              “{club.nickname}” · {club.town}, {location.region} · founded {club.founded} · <CompetitionLink id={page.competition_id} name={page.competition} />
            </p>
          </div>
          <div className="push row tight">
            {clubActions}
          </div>
        </header>
      )}
      <Tabs tabs={tabs} value={sub} onChange={setSub} small />

      {sub === "overview" && (
        <div className="club-overview">
          <div className="cards">
            <section className="card">
              <h3>This season</h3>
              {standing && standing.played === 0 ? (
                <p className="muted">
                  The season has not started.
                  {page.expected_position ? ` Expected to finish ${ordinal(page.expected_position)} of ${standing.of}.` : ""}
                </p>
              ) : standing ? (
                <>
                  <p className="big">
                    {ordinal(standing.position)} <small className="muted">of {standing.of}</small>
                  </p>
                  <dl>
                    <dt>Played</dt>
                    <dd>{standing.played}</dd>
                    <dt>Points</dt>
                    <dd>{standing.points}</dd>
                    <dt>Goal difference</dt>
                    <dd>{standing.goal_difference > 0 ? `+${standing.goal_difference}` : standing.goal_difference}</dd>
                    <dt>Form</dt>
                    <dd className="form">
                      {standing.form
                        ? standing.form.split("").map((c, i) => (
                            <span key={i} className={`f-${c}`}>
                              {c}
                            </span>
                          ))
                        : "–"}
                    </dd>
                    {page.expected_position && (
                      <>
                        <dt data-tip="Where the board and the pundits expect them to finish">Expected</dt>
                        <dd>{ordinal(page.expected_position)}</dd>
                      </>
                    )}
                  </dl>
                </>
              ) : (
                <p className="muted">Not in a league table yet.</p>
              )}
            </section>
            <section className="card">
              <h3>Club</h3>
              <dl>
                <dt>Reputation</dt>
                <dd data-tip={`${club.reputation} of 100`}>{page.reputation_word}</dd>
                <dt>Supporters</dt>
                <dd>{club.fan_base.toLocaleString()}</dd>
                <dt>Manager</dt>
                <dd>{page.manager ? page.manager[1] : page.own ? "You" : "Vacant"}</dd>
                <dt>Colours</dt>
                <dd>{club.colours.join(" and ")}</dd>
                <dt>Rivals</dt>
                <dd>
                  {page.rivals.length === 0
                    ? "None"
                    : page.rivals.map(([id, name], i) => (
                        <span key={id}>
                          {i > 0 && ", "}
                          <ClubLink id={id} name={name} />
                        </span>
                      ))}
                </dd>
              </dl>
            </section>
            <section className="card">
              <h3>Squad</h3>
              <dl>
                <dt>First team</dt>
                <dd>{page.squad.length} players</dd>
                <dt>Academy</dt>
                <dd>{page.youth.length} players</dd>
                <dt>Out on loan</dt>
                <dd>{page.loaned_out.length}</dd>
                <dt>Average age</dt>
                <dd>{page.average_age.toFixed(1)}</dd>
                <dt>Squad value</dt>
                <dd>{money(page.squad_value)}</dd>
                <dt>Wage bill</dt>
                <dd>{money(page.wage_bill_weekly)} / wk</dd>
              </dl>
            </section>
            <section className="card">
              <h3>Owner and money</h3>
              {owner && (
                <dl>
                  <dt>Owner</dt>
                  <dd>
                    <EntityLink kind="owner" id={owner.id}>{owner.name}</EntityLink> <span className="muted">({label(owner.kind)})</span>
                  </dd>
                  <dt>Owner's wealth</dt>
                  <dd>{money(owner.wealth)}</dd>
                  <dt>Ambition</dt>
                  <dd>{owner.ambition}</dd>
                </dl>
              )}
              <dl>
                <dt>Finances</dt>
                <dd>{page.finance_word}</dd>
                {page.finances && (
                  <>
                    <dt>Balance</dt>
                    <dd className={page.finances.balance < 0 ? "negative" : ""}>{money(page.finances.balance)}</dd>
                    <dt>Transfer budget</dt>
                    <dd>{money(page.finances.transfer_budget)}</dd>
                  </>
                )}
              </dl>
            </section>
          </div>
          <div className="grid-2">
            <section>
              <h3>Recent results</h3>
              <MatchList rows={played.slice(-5).reverse()} clubId={clubId} empty="No matches played yet." />
            </section>
            <section>
              <h3>Next matches</h3>
              <MatchList rows={upcoming.slice(0, 5)} clubId={clubId} empty="No fixtures left this season." />
            </section>
          </div>
          <section>
            <h3>Top players this season</h3>
            {page.squad.every((p) => p.apps === 0) ? (
              <p className="muted">No matches played yet.</p>
            ) : (
              <PlayerTable
                rows={[...page.squad]
                  .filter((p) => p.apps > 0)
                  .sort((a, b) => b.goals + b.assists - (a.goals + a.assists) || (b.average_rating ?? 0) - (a.average_rating ?? 0))
                  .slice(0, 6)}
                own={page.own}
              />
            )}
          </section>
        </div>
      )}

      {sub === "squad" && (
        <>
          <h3>First team</h3>
          <PlayerTable rows={page.squad} own={page.own} />
          {(page.reserves?.length ?? 0) > 0 && (
            <>
              <h3>U21 / Reserves</h3>
              <PlayerTable rows={page.reserves!} own={page.own} />
            </>
          )}
          <h3>Academy (U18)</h3>
          <PlayerTable rows={page.youth} own={page.own} />
          {page.squad.some((p) => p.loan_club) && <p className="muted small">Players with a club in the last column are here on loan.</p>}
          {page.loaned_out.length > 0 && (
            <>
              <h3>Out on loan</h3>
              <PlayerTable rows={page.loaned_out} own={page.own} loanColumn="At" />
            </>
          )}
        </>
      )}

      {sub === "staff" && (
        <table>
          <thead>
            <tr>
              <th>Name</th>
              <th>Job</th>
              <th className="num">Age</th>
              <th>Nat</th>
              <th className="num" data-tip="How good they are at their job (the attributes that matter for it)">
                Rating
              </th>
              <th className="num">Reputation</th>
              <th>Formation</th>
              <th>Style</th>
              <th>Contract</th>
            </tr>
          </thead>
          <tbody>
            {page.staff.map((s) => (
              <tr key={s.id}>
                <td>
                  <strong><EntityLink kind="staff" id={s.id}>{s.name}</EntityLink></strong>
                </td>
                <td>{roleName(s.role)}</td>
                <td className="num">{s.age}</td>
                <td className="muted">
                  <NationLink code={s.nationality} name={s.nationality} />
                </td>
                <td className="num">{s.rating}</td>
                <td className="num">{s.reputation}</td>
                <td>{s.preferred_formation}</td>
                <td>{label(s.preferred_style)}</td>
                <td className="muted">{s.contract_expires?.slice(0, 4) ?? "–"}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}

      {sub === "fixtures" && <FixtureList rows={page.fixtures} clubId={clubId} />}

      {sub === "history" && (
        <>
          <div className="cards">
            <section className="card">
              <h3>Honours</h3>
              {page.honours.length === 0 ? (
                <p className="muted">No trophies or promotions in the seasons played so far.</p>
              ) : (
                <dl>
                  {page.honours.map((h) => (
                    <div key={h.competition} className="dl-row">
                      <dt>
                        {h.competition_id ? <CompetitionLink id={h.competition_id} name={h.competition} /> : h.competition}{" "}
                        <strong>×{h.years.length}</strong>
                      </dt>
                      <dd className="muted">{h.years.map((y) => `${y}/${String((y + 1) % 100).padStart(2, "0")}`).join(", ")}</dd>
                    </div>
                  ))}
                </dl>
              )}
            </section>
            <section className="card">
              <h3>All-time club records</h3>
              <dl>
                <dt>Top scorer</dt>
                <dd>
                  {page.records?.top_scorer ? (
                    <>
                      <PlayerLink id={page.records.top_scorer[0]} name={page.records.top_scorer[1]} /> ({page.records.top_scorer[2]} goals)
                    </>
                  ) : (
                    "–"
                  )}
                </dd>
                <dt>Most appearances</dt>
                <dd>
                  {page.records?.most_apps ? (
                    <>
                      <PlayerLink id={page.records.most_apps[0]} name={page.records.most_apps[1]} /> ({page.records.most_apps[2]} apps)
                    </>
                  ) : (
                    "–"
                  )}
                </dd>
                <dt>Youngest appearance</dt>
                <dd>
                  {page.records?.youngest_player ? (
                    <>
                      <PlayerLink id={page.records.youngest_player[0]} name={page.records.youngest_player[1]} /> (age {page.records.youngest_player[2]})
                    </>
                  ) : (
                    "–"
                  )}
                </dd>
                <dt>Record signing</dt>
                <dd>
                  {page.records?.record_fee_paid ? (
                    <>
                      <PlayerLink id={page.records.record_fee_paid[0]} name={page.records.record_fee_paid[1]} /> — {money(page.records.record_fee_paid[2])} ({page.records.record_fee_paid[3]})
                    </>
                  ) : (
                    "–"
                  )}
                </dd>
                <dt>Record sale</dt>
                <dd>
                  {page.records?.record_fee_received ? (
                    <>
                      <PlayerLink id={page.records.record_fee_received[0]} name={page.records.record_fee_received[1]} /> — {money(page.records.record_fee_received[2])} ({page.records.record_fee_received[3]})
                    </>
                  ) : (
                    "–"
                  )}
                </dd>
                <dt>Biggest win</dt>
                <dd>{page.biggest_win ? <>{page.biggest_win.home} <MatchLink fixture={page.biggest_win.id}>{scoreText(page.biggest_win)}</MatchLink> {page.biggest_win.away}</> : "–"}</dd>
                <dt>Heaviest defeat</dt>
                <dd>{page.worst_defeat ? <>{page.worst_defeat.home} <MatchLink fixture={page.worst_defeat.id}>{scoreText(page.worst_defeat)}</MatchLink> {page.worst_defeat.away}</> : "–"}</dd>
                <dt>Founded</dt>
                <dd>{club.founded}</dd>
              </dl>
            </section>
          </div>
          <h3>Season by season</h3>
          {page.history.length === 0 ? (
            <p className="muted">The club's record starts with the first season of this career. Finished seasons appear here.</p>
          ) : (
            <div className="table-scroll">
              <table>
                <thead>
                  <tr>
                    <th>Season</th>
                    <th>Division</th>
                    <th className="num">Finished</th>
                    <th>Honours and moves</th>
                  </tr>
                </thead>
                <tbody>
                  {page.history.map((h) => (
                    <tr key={h.year}>
                      <td>
                        {h.year}/{String((h.year + 1) % 100).padStart(2, "0")}
                      </td>
                      <td>
                        {h.competition_id ? <CompetitionLink id={h.competition_id} name={h.competition} /> : (h.competition || "–")}
                      </td>
                      <td className="num">{h.position ? ordinal(h.position) : "–"}</td>
                      <td>
                        {h.champions && <span className="tag good">Champions</span>}
                        {h.promoted && <span className="tag good">Promoted</span>}
                        {h.relegated && <span className="tag bad">Relegated</span>}
                        {h.cups.map((c) => (
                          <span key={c} className="tag good">
                            Won {c}
                          </span>
                        ))}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </>
      )}

      {sub === "transfers" &&
        (page.moves.length === 0 ? (
          <p className="muted">No transfers in or out yet.</p>
        ) : (
          <table>
            <thead>
              <tr>
                <th>Date</th>
                <th></th>
                <th>Player</th>
                <th>From / to</th>
                <th className="num">Fee</th>
              </tr>
            </thead>
            <tbody>
              {page.moves.map((m, i) => (
                <tr key={i}>
                  <td className="small">{niceDate(m.date, false)}</td>
                  <td>{m.incoming ? <span className="tag good">In</span> : <span className="tag">Out</span>}</td>
                  <td>
                    <PlayerLink id={m.player_id} name={m.player} />
                  </td>
                  <td>
                    <ClubLink id={m.other_id} name={m.other} />
                  </td>
                  <td className="num">{m.kind === "permanent" ? money(m.fee) : m.kind === "loan" ? "Loan" : "Free"}</td>
                </tr>
              ))}
            </tbody>
          </table>
        ))}

      {sub === "ground" && (
        <div className="cards">
          <section className="card">
            <h3>Stadium</h3>
            {stadium && (
              <>
                <p className="big">{stadium.name}</p>
                <dl>
                  <dt>Capacity</dt>
                  <dd>{stadium.capacity.toLocaleString()}</dd>
                  <dt>Pitch</dt>
                  <dd>
                    {stadium.pitch_length_m} × {stadium.pitch_width_m} m, {label(stadium.surface)}
                  </dd>
                  <dt>Covered seats</dt>
                  <dd>{stadium.covered_pct}%</dd>
                  <dt>Opened</dt>
                  <dd>{stadium.opened}</dd>
                  <dt>Average crowd</dt>
                  <dd>{averageCrowd(page) ?? "–"}</dd>
                </dl>
              </>
            )}
          </section>
          <section className="card">
            <h3>Location</h3>
            <dl>
              <dt>Town</dt>
              <dd>
                {location.town}
                {location.population_k ? <span className="muted"> (about {location.population_k.toLocaleString()}k people)</span> : null}
              </dd>
              <dt>Region</dt>
              <dd>
                {location.region}
                {location.half ? <span className="muted">, {location.half} of the country</span> : null}
              </dd>
              <dt>Country</dt>
              <dd>{location.country}</dd>
            </dl>
          </section>
          <section className="card wide-card">
            <h3>Clubs nearby</h3>
            {location.neighbours.length === 0 ? (
              <p className="muted">No other clubs in the region.</p>
            ) : (
              <ul className="plain">
                {location.neighbours.map(([id, name, tier]) => (
                  <li key={id}>
                    <ClubLink id={id} name={name} /> <span className="muted small">{tier >= 5 ? "Feeder league" : `Division ${tier}`}</span>
                  </li>
                ))}
              </ul>
            )}
          </section>
        </div>
      )}
    </>
  );

  if (fullPage) {
    return (
      <div className="entity-fullpage-shell">
        <div className="entity-fullpage-topbar">
          <button type="button" className="secondary small" onClick={onClose}>
            ← Back
          </button>
        </div>
        {clubBody}
      </div>
    );
  }

  return (
    <Modal
      onClose={onClose}
      size="profile"
      expanded={expanded}
      onExpandedChange={setExpanded}
      className={showV4BroadcastHeader ? "v4-entity-modal" : undefined}
    >
      {clubBody}
    </Modal>
  );
}

function ClubFollowButton({ clubId, clubName }: { clubId: Id; clubName: string }) {
  const follows = useFollows();
  const following = follows.has("club", clubId);
  return (
    <button
      type="button"
      className={`secondary ${following ? "active" : ""}`}
      onClick={() => follows.toggle("club", clubId, clubName)}
      data-tip="Follow this club to highlight their stories in News"
    >
      {following ? "★ Following" : "☆ Follow"}
    </button>
  );
}

/** A short list of matches from one club's side: date, opponent, venue, score. */
function MatchList({ rows, clubId, empty }: { rows: FixtureRow[]; clubId: Id; empty: string }) {
  if (rows.length === 0) return <p className="muted">{empty}</p>;
  return (
    <table className="compact-fixtures">
      <tbody>
        {rows.map((f) => {
          const home = f.home_id === clubId;
          const done = f.home_goals !== null && f.away_goals !== null;
          let res = "";
          if (done) {
            const us = home ? f.home_goals! : f.away_goals!;
            const them = home ? f.away_goals! : f.home_goals!;
            res = us > them ? "w" : us < them ? "l" : "d";
            if (f.penalties) res = (home ? f.penalties[0] > f.penalties[1] : f.penalties[1] > f.penalties[0]) ? "w" : "l";
          }
          return (
            <tr key={f.id} className={res ? `res-${res}` : ""}>
              <td className="muted small">{niceDate(f.date, false)}</td>
              <td className="muted small">{f.neutral ? "N" : home ? "H" : "A"}</td>
              <td>
                <ClubLink id={home ? f.away_id : f.home_id} name={home ? f.away : f.home} />
              </td>
              <td className="muted small">
                <CompetitionLink id={f.competition_id} name={f.competition} />
              </td>
              <td className="num strong">
                <MatchLink fixture={f.id} played={done}>{done ? scoreText(f) : "v"}</MatchLink>
              </td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}

function averageCrowd(page: Page): string | null {
  const home = page.fixtures.filter((f) => f.home_id === page.club.id && !f.neutral && f.attendance !== null);
  if (home.length === 0) return null;
  return Math.round(home.reduce((s, f) => s + (f.attendance ?? 0), 0) / home.length).toLocaleString();
}
