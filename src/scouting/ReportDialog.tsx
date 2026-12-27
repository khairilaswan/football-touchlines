// The full scouting report on one player, in tabs.
import { useEffect, useState } from "react";
import { api, label, money, niceDate } from "../api";
import Modal from "../ui/Modal";
import Tabs from "../ui/Tabs";
import { ClubLink, useGameNav } from "../ui/GameNav";
import { abilityText } from "../screens/career/market";
import type { Id } from "../types";
import type { ReportRow } from "../recruitment/types";
import { scoutApi } from "./api";
import ClipPlayer from "./ClipPlayer";
import type { Clips, DecoyCandidate, DeepReport, ScoutCard, SimilarMode } from "./types";
import { Meter, PlainTable, RecBadge, Stars, TagChips, confidenceTone } from "./ui";
import { describeMedicalAction } from "./medicalPolicy";

type Sub = "summary" | "scouts" | "character" | "medical" | "future" | "data" | "clips" | "similar";

export default function ReportDialog({
  playerId,
  onClose,
  onTalks,
  onOpen,
}: {
  playerId: Id;
  onClose: () => void;
  onTalks?: (id: Id) => void;
  onOpen?: (id: Id) => void;
}) {
  const [id, setId] = useState(playerId);
  const [r, setR] = useState<DeepReport | null>(null);
  const [sub, setSub] = useState<Sub>("summary");
  const [error, setError] = useState<string | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const nav = useGameNav();

  const load = () =>
    scoutApi
      .report(id)
      .then(setR)
      .catch((e) => setError(String(e)));
  useEffect(() => {
    setR(null);
    setSub("summary");
    setNote(null);
    load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [id]);

  const act = async (task: () => Promise<unknown>) => {
    setError(null);
    setBusy(true);
    try {
      const out = await task();
      if (typeof out === "string") setNote(out);
      await load();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  if (!r)
    return (
      <Modal title="Scouting report" onClose={onClose} size="huge">
        <p className="muted">{error ?? "Loading…"}</p>
      </Modal>
    );
  const p = r.player;
  const tabs: [Sub, string, (string | number)?, string?][] = [
    ["summary", "Summary", undefined, "The verdict, the deal and what to do next"],
    ["scouts", "Scouts' views", r.opinions.length || undefined, "Each scout's own report"],
    ["character", "Character", undefined, "Personality, references and private life"],
    ["medical", "Medical", undefined, "Injury history and the medical"],
    ["future", "Future", undefined, "Development, settling in and price"],
    ["data", "Data", undefined, "Numbers against his league"],
    ["clips", "Clips", undefined, "Watch him in a match"],
    ["similar", "Similar", undefined, "Players like him"],
  ];
  const conf = r.confidence;

  return (
    <Modal
      title={null}
      onClose={onClose}
      size="huge"
      className="sc-report"
      footer={
        <>
          {note && <span className="sc-note">{note}</span>}
          {error && <span className="error small">{error}</span>}
          <span className="spacer" />
          <button className="secondary" disabled={busy} onClick={() => act(() => api.toggleShortlist(p.id))}>
            {p.shortlisted ? "★ On shortlist" : "☆ Shortlist"}
          </button>
          {nav && (
            <button className="secondary" onClick={() => nav.openPlayer(p.id)}>
              Player profile
            </button>
          )}
          {onTalks && <button onClick={() => onTalks(p.id)}>Transfer talks</button>}
        </>
      }
    >
      <header className="sc-report-head">
        <div className="sc-report-id">
          <RecBadge rec={r.rec} label={r.rec_label} />
          <div>
            <h2>{p.name}</h2>
            <p className="muted">
              {p.position}
              {r.other_positions.length > 0 && ` (also ${r.other_positions.join(", ")})`} · {p.age} · {r.nationality} · {label(r.foot)} foot · {r.height_cm} cm ·{" "}
              <ClubLink id={p.club_id} name={p.club} />
            </p>
            <TagChips tags={r.tags} />
          </div>
        </div>
        <div className="sc-report-facts">
          <div>
            <small>Now</small>
            <Stars
              half={r.headline?.now ?? r.current_stars}
              tip={r.headline ? `${r.headline.by}'s view of current ability against your first eleven` : "Current ability against your first eleven"}
            />
          </div>
          <div>
            <small>Potential</small>
            {r.headline || p.potential ? (
              <Stars
                half={r.headline?.later ?? r.potential_stars}
                tip={r.headline ? `${r.headline.by}'s view of potential against your first eleven` : "Potential against your first eleven"}
              />
            ) : (
              <span className="muted">Unknown</span>
            )}
          </div>
          <div>
            <small>Sure</small>
            <span className="sc-big">{conf}%</span>
            <Meter value={conf} tone={confidenceTone(conf)} tip="How sure the scouts are" />
          </div>
          <div>
            <small>Value</small>
            <span className="sc-big">{money(p.value)}</span>
          </div>
        </div>
      </header>
      <Tabs tabs={tabs} value={sub} onChange={setSub} />
      <div className="sc-report-body">
        {sub === "summary" && <Summary r={r} busy={busy} act={act} />}
        {sub === "scouts" && <ScoutsTab r={r} busy={busy} act={act} />}
        {sub === "character" && <Character r={r} busy={busy} act={act} />}
        {sub === "medical" && <MedicalTab r={r} busy={busy} act={act} />}
        {sub === "future" && <Future r={r} />}
        {sub === "data" && <DataTab r={r} busy={busy} act={act} />}
        {sub === "clips" && <ClipsTab id={p.id} />}
        {sub === "similar" && <Similar id={p.id} onOpen={(x) => (onOpen ? onOpen(x) : setId(x))} />}
      </div>
    </Modal>
  );
}

type Act = (task: () => Promise<unknown>) => void;

function Summary({ r, busy, act }: { r: DeepReport; busy: boolean; act: Act }) {
  const p = r.player;
  const [scouts, setScouts] = useState<ScoutCard[]>([]);
  const [who, setWho] = useState<string>("me");
  const [decoys, setDecoys] = useState<DecoyCandidate[]>([]);
  const [decoyId, setDecoyId] = useState<string>("");
  useEffect(() => {
    scoutApi.scouts().then(setScouts).catch(() => undefined);
  }, []);
  useEffect(() => {
    scoutApi
      .decoyCandidates(p.id)
      .then((list) => {
        setDecoys(list);
        setDecoyId(list[0] ? String(list[0].id) : "");
      })
      .catch(() => setDecoys([]));
  }, [p.id]);
  const watcher = () => {
    if (who === "me") return { who: "me" as const };
    const [kind, sid] = who.split(":");
    return kind === "together" ? { who: "together" as const, id: Number(sid) } : { who: "scout" as const, id: Number(sid) };
  };
  return (
    <div className="sc-report-grid">
      <div className="sc-col">
        <section className="sc-box">
          <h4>Verdict</h4>
          <p className="verdict">{r.headline?.note || r.verdict}</p>
          {r.headline && (
            <p className="muted small">
              {r.headline.by}, {r.report_age_days === 0 ? "today" : `${r.report_age_days} days ago`}
              {r.headline.in_person ? ", seen in person" : ""}.
            </p>
          )}
          {r.disagree && <p className="sc-warn small">The scouts do not agree about him. See their views.</p>}
        </section>
        <div className="report-cols">
          <section className="sc-box">
            <h4>Strengths</h4>
            {r.pros.length ? (
              <ul className="pros">
                {r.pros.map((x) => (
                  <li key={x}>{x}</li>
                ))}
              </ul>
            ) : (
              <p className="muted small">Nothing stands out yet.</p>
            )}
          </section>
          <section className="sc-box">
            <h4>Weaknesses</h4>
            {r.cons.length ? (
              <ul className="cons">
                {r.cons.map((x) => (
                  <li key={x}>{x}</li>
                ))}
              </ul>
            ) : (
              <p className="muted small">None seen yet.</p>
            )}
          </section>
        </div>
        {r.role_fit.length > 0 && (
          <section className="sc-box">
            <h4>How he fits your tactic</h4>
            <table className="sc-mini">
              <tbody>
                {r.role_fit.map((f) => (
                  <tr key={f.role}>
                    <td>{f.role}</td>
                    <td>
                      <Meter value={f.rating} tone={f.yours !== null && f.rating > f.yours ? "good" : undefined} tip={`Fit ${f.rating} of 100`} /> <strong>{f.rating}</strong>
                    </td>
                    <td className="muted small">
                      {f.in_tactic ? `${f.in_tactic} in your tactic` : "Not in your tactic"}
                      {f.yours !== null ? `; your best there: ${f.yours}` : ""}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </section>
        )}
        <section className="sc-box">
          <h4>What you know</h4>
          <div className="sc-layers">
            {r.layers.map((l) => (
              <div key={l.name} className={`sc-layer ${l.open ? "open" : ""}`} data-tip={l.how}>
                <span>{l.open ? "✓" : "🔒"}</span>
                {l.name}
                <small className="muted">{l.how}</small>
              </div>
            ))}
          </div>
        </section>
      </div>
      <div className="sc-col">
        <section className="sc-box">
          <h4>The deal</h4>
          <dl className="sc-dl">
            <dt>Contract</dt>
            <dd>{p.contract_expires ? niceDate(p.contract_expires, true) : "None"}</dd>
            <dt>Wage now</dt>
            <dd>{p.wage ? `${money(p.wage)}/wk` : "–"}</dd>
            {r.asking_price !== null && (
              <>
                <dt>Fee estimate</dt>
                <dd>{money(r.asking_price)}</dd>
              </>
            )}
            {r.expected_wage !== null && (
              <>
                <dt>Would want</dt>
                <dd>{money(r.expected_wage)}/wk</dd>
              </>
            )}
            <dt>Ability</dt>
            <dd>{abilityText(p)}</dd>
          </dl>
          {r.interest && <p className="small">{r.interest}</p>}
          {r.heat > 0 && <p className="sc-warn small">Word is out that you want him. His price is up {r.heat * 4}%.</p>}
          {r.rivals.length > 0 && <p className="sc-warn small">Also watching him: {r.rivals.join(", ")}.</p>}
        </section>
        <section className="sc-box">
          <h4>Next steps</h4>
          <div className="sc-step">
            <div>
              <strong>Watch him play</strong>
              <p className="muted small">
                {r.watch.booked ? `Booked: ${r.watch.booked}.` : r.watch.next_match ? `Next match: ${r.watch.next_match}.` : "No match coming up."}
                {r.watch.seen_live > 0 && ` Seen live ${r.watch.seen_live} times.`}
              </p>
            </div>
            <div className="row tight">
              <select value={who} onChange={(e) => setWho(e.target.value)} disabled={!!r.watch.booked}>
                <option value="me">I go myself</option>
                {scouts.map((s) => (
                  <option key={`s${s.id}`} value={`scout:${s.id}`}>
                    Send {s.name}
                  </option>
                ))}
                {scouts.map((s) => (
                  <option key={`t${s.id}`} value={`together:${s.id}`}>
                    Go with {s.name}
                  </option>
                ))}
              </select>
              <button className="small" disabled={busy || !!r.watch.booked || !r.watch.next_match} onClick={() => act(() => scoutApi.watch(p.id, watcher()))}>
                Book
              </button>
            </div>
          </div>
          <div className="sc-step">
            <div>
              <strong>Invite him on trial</strong>
              <p className="muted small">{r.trial ?? r.trial_block ?? `A week with your squad. Costs ${money(r.costs.trial)}.`}</p>
            </div>
            <button className="small secondary" disabled={busy || !!r.trial_block || !!r.trial} onClick={() => act(() => scoutApi.trial(p.id))}>
              Invite
            </button>
          </div>
          <div className="sc-step">
            <div>
              <strong>Second look</strong>
              <p className="muted small">Send another scout who has not seen him recently. Takes a few days; abroad uses trip budget ({money(r.costs.trip)}).</p>
            </div>
            <button className="small secondary" disabled={busy} onClick={() => act(() => scoutApi.secondLook(p.id))}>
              Ask
            </button>
          </div>
          <div className="sc-step">
            <div>
              <strong>Plant a decoy story</strong>
              <p className="muted small">Leak interest in another player to draw press and rivals away from {p.name}. Can backfire.</p>
            </div>
            <div className="row tight">
              {decoys.length > 0 && (
                <select value={decoyId} onChange={(e) => setDecoyId(e.target.value)} disabled={busy}>
                  {decoys.map((d) => (
                    <option key={d.id} value={d.id}>
                      {d.name} ({d.club})
                    </option>
                  ))}
                </select>
              )}
              <button
                className="small secondary"
                disabled={busy || decoys.length === 0}
                onClick={() => act(() => scoutApi.decoy(p.id, decoyId ? Number(decoyId) : null))}
              >
                Leak
              </button>
            </div>
          </div>
          <p className="muted small">Scouting budget left: {money(r.costs.budget_left)}.</p>
        </section>
      </div>
    </div>
  );
}

function ScoutsTab({ r, busy, act }: { r: DeepReport; busy: boolean; act: Act }) {
  if (r.opinions.length === 0) return <p className="muted">No scout has written about him yet. The report comes from what the club knows.</p>;
  return (
    <div className="sc-opinions">
      {r.disagree && <p className="sc-warn">The scouts disagree. Pick the one you trust: his view becomes the club's verdict.</p>}
      {r.opinions.map((o, i) => (
        <section key={i} className={`sc-box sc-opinion ${o.trusted ? "trusted" : ""}`}>
          <div className="spread">
            <div>
              <RecBadge rec={o.rec} label={o.rec_label} /> <strong>{o.by}</strong>
              <span className="muted small">
                {" "}
                · {niceDate(o.date, false)} ({o.age_days} days ago){o.in_person ? " · seen in person" : ""}
              </span>
            </div>
            {o.scout !== null && (
              <button className="small secondary" disabled={busy || o.trusted} onClick={() => act(() => scoutApi.trust(r.player.id, o.scout!))}>
                {o.trusted ? "Trusted" : "Trust this view"}
              </button>
            )}
          </div>
          <p>{o.note}</p>
          <div className="sc-opinion-facts small">
            <span>
              Now <Stars half={o.now} />
            </span>
            <span>
              Later <Stars half={o.later} />
            </span>
            <span>
              Sure <Meter value={o.confidence} tone={confidenceTone(o.confidence)} /> {o.confidence}%
            </span>
          </div>
          <p className="muted small">
            {o.record}
            {o.bias ? ` · Known to lean: ${o.bias}.` : ""}
          </p>
          <TagChips tags={o.tags} />
        </section>
      ))}
      <p className="muted small">You can also question a scout's rating by talking to him: open Talk, pick the scout and choose "Question their rating".</p>
    </div>
  );
}

function Character({ r, busy, act }: { r: DeepReport; busy: boolean; act: Act }) {
  return (
    <div className="sc-report-grid">
      <div className="sc-col">
        <section className="sc-box">
          <h4>Personality</h4>
          <ul>
            {r.personality.map((x) => (
              <li key={x}>{x}</li>
            ))}
          </ul>
        </section>
        <section className="sc-box">
          <h4>Off the pitch</h4>
          {r.private_life.length ? (
            <ul>
              {r.private_life.map((x) => (
                <li key={x}>{x}</li>
              ))}
            </ul>
          ) : (
            <p className="muted small">Nothing known. References and his social media tell you more.</p>
          )}
          {r.states.length > 0 && (
            <div className="sc-states">
              {r.states.map((s) => (
                <span key={s.name} className={`sc-tag ${s.good ? "good" : "bad"}`} data-tip={`${s.blurb} ${s.cause}. ${s.effect}`}>
                  {s.icon} {s.name}
                </span>
              ))}
            </div>
          )}
        </section>
      </div>
      <div className="sc-col">
        <section className="sc-box">
          <h4>References</h4>
          {r.references.length ? (
            r.references.map((x, i) => (
              <blockquote key={i} className="sc-quote">
                “{x.text}”<cite>{x.who}</cite>
              </blockquote>
            ))
          ) : (
            <p className="muted small">{r.references_status === "Not asked" ? "Nobody asked yet. Former coaches and team-mates say what he is really like." : `Replies are ${r.references_status.toLowerCase()}.`}</p>
          )}
          {r.references.length === 0 && (
            <button className="small secondary" disabled={busy || r.references_status !== "Not asked"} onClick={() => act(() => scoutApi.references(r.player.id))}>
              Ask former coaches ({money(r.costs.references)})
            </button>
          )}
        </section>
      </div>
    </div>
  );
}

function MedicalTab({ r, busy, act }: { r: DeepReport; busy: boolean; act: Act }) {
  const m = r.medical;
  const action = describeMedicalAction(r, money);
  return (
    <div className="sc-report-grid">
      <section className="sc-box">
        <h4>Injury risk</h4>
        <p>
          <span className={`sc-risk ${m.risk.toLowerCase()}`}>{m.risk}</span>
        </p>
        <p>{m.summary}</p>
        {!m.checked && (
          <>
            <p className="muted small">{action.explanation}</p>
            <button className="small" disabled={busy} onClick={() => act(() => scoutApi.medical(r.player.id))}>
              {action.buttonLabel}
            </button>
          </>
        )}
      </section>
      <section className="sc-box">
        <h4>History</h4>
        {m.history.length ? (
          <table className="sc-mini">
            <tbody>
              {m.history.map(([d, what, days], i) => (
                <tr key={i}>
                  <td className="muted">{niceDate(d, true)}</td>
                  <td>{what}</td>
                  <td className="num">{days} days</td>
                </tr>
              ))}
            </tbody>
          </table>
        ) : (
          <p className="muted small">No injuries on record.</p>
        )}
        <p className="muted small">{m.injured_days} days out in all.</p>
      </section>
    </div>
  );
}

function Future({ r }: { r: DeepReport }) {
  const max = Math.max(100, ...r.projection.map((x) => x.hi));
  const prices = r.prices;
  const pmax = Math.max(1, ...prices.map(([, v]) => v));
  return (
    <div className="sc-report-grid">
      <div className="sc-col">
        <section className="sc-box">
          <h4>Next three years</h4>
          {r.projection.length ? (
            <div className="sc-proj">
              {r.projection.map((x) => (
                <div key={x.year} className="sc-proj-row">
                  <span className="muted small">
                    {x.year} (age {x.age})
                  </span>
                  <span className="sc-proj-bar">
                    <span className="range" style={{ left: `${(x.lo / max) * 100}%`, width: `${((x.hi - x.lo) / max) * 100}%` }} />
                    <span className="mid" style={{ left: `${(x.mid / max) * 100}%` }} />
                  </span>
                  <span className="small">
                    {x.lo}–{x.hi}
                  </span>
                </div>
              ))}
            </div>
          ) : (
            <p className="muted small">Not enough known to say.</p>
          )}
          <p className="muted small">The bar shows the likely range of his ability; the line is the best guess.</p>
        </section>
        <section className="sc-box">
          <h4>Settling in</h4>
          <p>
            <strong>{r.adaptation.chance}%</strong> chance he settles quickly. {r.adaptation.verdict}
          </p>
          <ul className="small">
            {r.adaptation.lines.map((x) => (
              <li key={x}>{x}</li>
            ))}
          </ul>
        </section>
      </div>
      <section className="sc-box">
        <h4>Price trend</h4>
        <p>{r.price_trend}</p>
        {prices.length > 1 && (
          <div className="sc-spark">
            {prices.map(([d, v]) => (
              <span key={d} style={{ height: `${Math.max(4, (v / pmax) * 100)}%` }} data-tip={`${niceDate(d, true)}: ${money(v)}`} />
            ))}
          </div>
        )}
      </section>
    </div>
  );
}

function DataTab({ r, busy, act }: { r: DeepReport; busy: boolean; act: Act }) {
  const d = r.data;
  if (!d.available)
    return (
      <div className="sc-box">
        <h4>No data on this league</h4>
        <p className="muted">
          You have not bought the data pack for {d.competition ? d.competition[1] : "his league"}. With it, your analysts compare every player there with others
          in his position.
        </p>
        {d.competition && (
          <button disabled={busy} onClick={() => act(() => scoutApi.buyPack(d.competition![0]))}>
            Buy the data pack ({money(d.pack_price)} a season)
          </button>
        )}
      </div>
    );
  return (
    <section className="sc-box">
      <h4>
        Against other {d.group} in {d.competition?.[1]}
      </h4>
      <p className="muted small">
        {d.apps > 0
          ? `${d.apps} games, ${d.minutes} minutes this season, per 90 minutes.`
          : "No games yet this season, so these are estimates from what the scouts have seen."}{" "}
        Bars show where he ranks: further right means better than more players.
      </p>
      <div className="sc-pct">
        {d.metrics.map((m) => (
          <div key={m.key} className="sc-pct-row">
            <span>{m.label}</span>
            <span className="sc-pct-bar">
              <span className={m.pct >= 70 ? "good" : m.pct >= 35 ? "" : "bad"} style={{ width: `${m.pct}%` }} />
            </span>
            <span className="num small">{m.text}</span>
            <span className="num small muted">{m.pct}th</span>
          </div>
        ))}
      </div>
    </section>
  );
}

function ClipsTab({ id }: { id: Id }) {
  const [c, setC] = useState<Clips | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    scoutApi
      .clips(id)
      .then(setC)
      .catch((e) => setError(String(e)));
  }, [id]);
  if (!c) return <p className="muted">{error ?? "Cutting the video…"}</p>;
  return (
    <>
      <p className="muted small">{c.summary}</p>
      <ClipPlayer data={c} />
    </>
  );
}

function Similar({ id, onOpen }: { id: Id; onOpen: (id: Id) => void }) {
  const [mode, setMode] = useState<SimilarMode>("any");
  const [rows, setRows] = useState<ReportRow[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    setRows(null);
    scoutApi
      .similar(id, mode)
      .then(setRows)
      .catch((e) => setError(String(e)));
  }, [id, mode]);
  return (
    <>
      <div className="row tight">
        {(
          [
            ["any", "Most alike"],
            ["cheaper", "Cheaper"],
            ["younger", "Younger"],
          ] as [SimilarMode, string][]
        ).map(([k, t]) => (
          <button key={k} className={`small ${mode === k ? "" : "secondary"}`} onClick={() => setMode(k)}>
            {t}
          </button>
        ))}
      </div>
      <p className="muted small">Players your scouts know who play like him.</p>
      {rows ? <PlainTable rows={rows} onOpen={onOpen} /> : <p className="muted">{error ?? "Searching…"}</p>}
    </>
  );
}
