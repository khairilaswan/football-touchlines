import { useEffect, useState } from "react";
import { CountUp } from "../ui/motion";
import { money, niceDate } from "../api";
import Tabs from "../ui/Tabs";
import Modal from "../ui/Modal";
import Icon from "../ui/icons";
import { facilitiesApi } from "./api";
import type { ActionOption, FacilitiesChange, FacilitiesView, FacilityKind, FacilityRow, SituationAnswer, SituationRow } from "./types";
import { NationLink } from "../intl/NationLink";
import "./facilities.css";
import EstateView from "./estate/EstateView";
import { FarewellIfCustom } from "./estate/Farewell";

type Section = "estate" | "all" | "legacy" | "situations" | "board" | "log";

const CATEGORIES = {
  matchday: { label: "Matchday", icon: "fixtures" },
  training: { label: "Training & recovery", icon: "training" },
  support: { label: "Player support", icon: "squad" },
  operations: { label: "Club operations", icon: "facilities" },
} as const;
type Category = keyof typeof CATEGORIES;

const CATEGORY_BY_KIND: Record<FacilityKind, Category> = {
  stadium: "matchday",
  pitch: "matchday",
  locker_room: "matchday",
  training_ground: "training",
  training_equipment: "training",
  gym: "training",
  medical_centre: "training",
  canteen: "support",
  guest_house: "support",
  team_bus: "support",
  office: "operations",
  club_shop: "operations",
};

const STATUS_LABELS = {
  operational: "Operational",
  maintenance: "Needs maintenance",
  working: "Work underway",
  board: "Awaiting board",
  missing: "Not installed",
} as const;
type Status = keyof typeof STATUS_LABELS;

function facilityStatus(facility: FacilityRow): Status {
  if (facility.work) return "working";
  if (facility.waiting !== null) return "board";
  if (facility.level === 0) return "missing";
  return facility.condition_word === "Good" || facility.condition_word === "Excellent" ? "operational" : "maintenance";
}

const SORT_LABELS = {
  standard: "Club order",
  name: "Name A–Z",
  condition_low: "Lowest condition first",
  condition_high: "Highest condition first",
  level: "Highest level first",
  oldest: "Oldest first",
} as const;
type Sort = keyof typeof SORT_LABELS;

function compareFacilities(a: FacilityRow, b: FacilityRow, sort: Sort) {
  if (sort === "name") return a.name.localeCompare(b.name);
  if (sort === "level") return b.level - a.level;
  if (sort === "standard") return 0;
  // An unbuilt facility has no condition or age to compare.
  if (a.level === 0 || b.level === 0) return Number(a.level === 0) - Number(b.level === 0);
  if (sort === "oldest") return a.built - b.built;
  return sort === "condition_low" ? a.condition - b.condition : b.condition - a.condition;
}

function Levels({ f }: { f: FacilityRow }) {
  return (
    <span className="fac-levels" data-tip={`Level ${f.level} of 5. Clubs in this division usually have level ${f.usual}.`}>
      {[1, 2, 3, 4, 5].map((i) => (
        <i key={i} className={`${f.level >= i ? "on" : ""} ${i === f.usual ? "usual" : ""}`} />
      ))}
    </span>
  );
}

export function Condition({ value, word }: { value: number; word: string }) {
  const cls = value >= 65 ? "high" : value >= 45 ? "mid" : "low";
  return (
    <span className="fac-cond" data-tip={`Condition ${value} of 100: ${word.toLowerCase()}. It wears down every week; repairs bring it back.`}>
      <span className="fac-cond-label"><strong>{word}</strong><span className="small muted">{value}/100</span></span>
      <span className="track" aria-hidden="true">
        <span className={`fill ${cls}`} style={{ width: `${Math.min(100, value)}%` }} />
      </span>
    </span>
  );
}

function costText(a: ActionOption) {
  if (a.cost < 0) return `+${money(-a.cost)} back`;
  return money(a.cost);
}

function FacilityCard({ facility: f, busy, onAction }: { facility: FacilityRow; busy: boolean; onAction: (action: ActionOption) => void }) {
  const status = facilityStatus(f);
  const canChooseAction = !f.work && f.waiting === null && f.actions.length > 0;

  return (
    <article className="card fac-asset" aria-label={f.name}>
      <div className="fac-asset-head">
        <h4>{f.name}</h4>
        <span className={`fac-status ${status}`}>{STATUS_LABELS[status]}</span>
      </div>
      <p className="fac-location small muted">
        {f.places.join(", ")}{f.level > 0 && f.built > 0 && ` · Since ${f.built}`}
      </p>
      {f.level > 0 ? (
        <div className="fac-metrics">
          <div>
            <span className="small muted">Quality</span>
            <strong>{f.level_name}</strong>
            <Levels f={f} />
          </div>
          <div>
            <span className="small muted">Condition</span>
            <Condition value={f.condition} word={f.condition_word} />
          </div>
        </div>
      ) : (
        <p className="fac-unbuilt small muted">The club does not have this facility.</p>
      )}
      {f.work && <p className="fac-work small">Due to finish {niceDate(f.work.done)}</p>}
      <details className="fac-asset-details">
        <summary>{canChooseAction ? "Details & actions" : "Facility details"}<span aria-hidden="true">›</span></summary>
        <div className="fac-asset-body">
          <p className="small muted">{f.description}</p>
          <p className="small"><strong>Impact</strong> · {f.affects}</p>
          {canChooseAction && (
            <div className="fac-actions">
              {f.actions.map((action) => (
                <button
                  key={action.action}
                  className="secondary fac-action"
                  disabled={busy || !!action.blocked}
                  data-tip={action.blocked ?? (action.on_the_spot ? "You can sign this off" : "Requires board approval")}
                  onClick={() => onAction(action)}
                >
                  <span>{action.label}</span>
                  <span className="fac-action-cost">
                    <strong>{costText(action)}</strong>
                    <small>{action.on_the_spot ? "Direct approval" : "Board approval"}</small>
                  </span>
                </button>
              ))}
            </div>
          )}
        </div>
      </details>
    </article>
  );
}

/** The three answers to a reported problem; shared with the arrival popup. */
export function SituationButtons({ s, onAnswer, busy }: { s: SituationRow; onAnswer: (a: SituationAnswer) => void; busy: boolean }) {
  return (
    <div className="row tight wrap">
      <button
        className="primary"
        disabled={busy}
        onClick={() => onAnswer("fix")}
        data-tip={s.fix_to_board ? "Beyond what you can sign off: the repair goes to the next board meeting." : "Proper repair. Condition goes well up."}
      >
        {s.fix_to_board ? `Put it to the board (${money(s.fix_cost)})` : `Fix it properly (${money(s.fix_cost)})`}
      </button>
      <button className="secondary" disabled={busy} onClick={() => onAnswer("patch")} data-tip="A cheap patch. It helps a little, and it may come back.">
        Patch it up ({money(s.patch_cost)})
      </button>
      <button className="secondary" disabled={busy} onClick={() => onAnswer("leave")} data-tip="Costs nothing now. Condition drops, and whoever reported it notices.">
        Leave it
      </button>
    </div>
  );
}

/** Club > Facilities: the stadium, pitch, training ground and the rest. */
export default function FacilitiesPanel({ refresh, onChange }: { refresh: number; onChange: () => void }) {
  const [v, setV] = useState<FacilitiesView | null>(null);
  const [section, setSection] = useState<Section>("all");
  const [query, setQuery] = useState("");
  const [category, setCategory] = useState<Category | "">("");
  const [status, setStatus] = useState<Status | "">("");
  const [sort, setSort] = useState<Sort>("standard");
  const [note, setNote] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [confirm, setConfirm] = useState<{ f: FacilityRow; a: ActionOption } | null>(null);
  const [busy, setBusy] = useState(false);
  const [statueName, setStatueName] = useState("");
  const [statueRole, setStatueRole] = useState("Club Legend");
  const [satNation, setSatNation] = useState("");
  const [satCity, setSatCity] = useState("");

  useEffect(() => {
    facilitiesApi
      .view()
      .then((data) => {
        setV(data);
        if (!statueName && data.statue_candidates && data.statue_candidates.length > 0) {
          setStatueName(data.statue_candidates[0][0]);
          setStatueRole(data.statue_candidates[0][1]);
        }
        if (!satNation && data.satellite_options && data.satellite_options.length > 0) {
          setSatNation(data.satellite_options[0].nation);
          setSatCity(data.satellite_options[0].city);
        }
      })
      .catch((e) => setError(String(e)));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [refresh]);

  async function change(c: FacilitiesChange) {
    setError(null);
    setNote(null);
    setBusy(true);
    try {
      const r = await facilitiesApi.change(c);
      setV(r.view);
      setNote(r.message);
      onChange();
      return true;
    } catch (e) {
      setError(String(e));
      return false;
    } finally {
      setBusy(false);
    }
  }

  async function buildStatue() {
    if (!statueName.trim()) return;
    setError(null);
    setNote(null);
    setBusy(true);
    try {
      const r = await facilitiesApi.requestStatue(statueName.trim(), statueRole.trim() || "Club Legend");
      setV(r.view);
      setNote(r.message);
      onChange();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  async function buildSatellite() {
    if (!satNation || !satCity.trim()) return;
    setError(null);
    setNote(null);
    setBusy(true);
    try {
      const r = await facilitiesApi.requestSatellite(satNation, satCity.trim());
      setV(r.view);
      setNote(r.message);
      onChange();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  if (!v) return error ? <p className="error">{error}</p> : <p className="muted">Loading…</p>;
  const working = v.projects.length + (v.estate?.state.works ? 1 : 0);
  const search = query.trim().toLowerCase();
  const visible = v.facilities.filter((facility) => {
    const group = CATEGORY_BY_KIND[facility.kind];
    if (category && group !== category) return false;
    if (status && facilityStatus(facility) !== status) return false;
    const text = [facility.name, ...facility.places, CATEGORIES[group].label].join(" ");
    return text.toLowerCase().includes(search);
  }).sort((a, b) => compareFacilities(a, b, sort));

  function clearFilters() {
    setQuery("");
    setCategory("");
    setStatus("");
  }

  return (
    <div className="fac-panel">
      <header className="fac-head" style={section === "estate" ? { display: "none" } : undefined}>
        <div className="fac-heading">
          <div className="fac-heading-icon"><Icon name="facilities" size={23} /></div>
          <div>
            <span className="fac-eyebrow">{v.club} · Club infrastructure</span>
            <h2 className="screen-title">Facilities</h2>
            <p className="muted small">
              {v.stadium && `${v.stadium.name} · ${v.stadium.capacity.toLocaleString("en-GB")} seats · `}
              {v.training_ground}
            </p>
          </div>
          {working > 0 && <span className="fac-status working">{working} active {working === 1 ? "project" : "projects"}</span>}
        </div>
        <div className="fac-summary">
          <div className="card stat" data-tip="Club balance">
            <span className="muted small">Balance</span>
            <strong className={v.balance < 0 ? "negative" : ""}><CountUp value={v.balance} format={money} /></strong>
          </div>
          <div className="card stat" data-tip="The biggest bill you can sign off without the board">
            <span className="muted small">Approval limit</span>
            <strong><CountUp value={v.spot_limit} format={money} /></strong>
          </div>
          <div className="card stat" data-tip="Weekly running cost of facilities above this division's usual level">
            <span className="muted small">Extra upkeep</span>
            <strong>{money(v.upkeep_weekly)}/wk</strong>
          </div>
          <div className="card stat" data-tip="First-team training growth from the training ground and equipment, against a usual club in this division">
            <span className="muted small">Training effect</span>
            <strong className={v.training_factor > 1 ? "positive" : v.training_factor < 1 ? "negative" : ""}>
              {v.training_factor >= 1 ? "+" : ""}
              {Math.round((v.training_factor - 1) * 100)}%
            </strong>
          </div>
        </div>
      </header>

      {note && <p className="fac-note" role="status">{note}</p>}
      {error && <p className="error" role="alert">{error}</p>}

      <Tabs header
        value={section}
        onChange={setSection}
        tabs={[
          ["all", "All facilities", v.facilities.length, "Level, condition and what you can do with each one"],
          ["estate", "Club Estate", undefined, "Explore the stadium and training facilities in 3D"],
          ["legacy", "Statues & academies", ((v.statues?.length ?? 0) + (v.satellites?.length ?? 0)) || undefined, "Build club statues and overseas satellite youth academies"],
          ["situations", "Problems", v.situations.length > 0 ? v.situations.length : undefined, "Problems people reported when you visited"],
          ["board", "Board requests", v.proposals.length > 0 ? v.proposals.length : undefined, "Big works go to the next board meeting"],
          ["log", "Work log"],
        ]}
      />

      {section === "estate" && (
        <EstateView
          key={v.club}
          view={v}
          busy={busy}
          error={error}
          submit={change}
          board={() => setSection("board")}
          problems={() => setSection("situations")}
          card={(facility) => <FacilityCard facility={facility} busy={busy} onAction={(a) => setConfirm({ f: facility, a })} />}
        />
      )}

      {section === "legacy" && (
        <div className="fac-list">
          <section className="card">
            <h3>Club statues</h3>
            <p className="small muted">
              Honour legendary managers and players outside {v.stadium?.name ?? "the stadium"}. Statues boost club prestige and supporter pride.
            </p>
            {(v.statues?.length ?? 0) > 0 ? (
              <table className="fac-table" style={{ marginBottom: 14 }}>
                <thead>
                  <tr>
                    <th>Honouree</th>
                    <th>Role</th>
                    <th>Unveiled</th>
                    <th className="num">Cost</th>
                  </tr>
                </thead>
                <tbody>
                  {(v.statues ?? []).map((st) => (
                    <tr key={st.id}>
                      <td><strong>{st.honouree}</strong></td>
                      <td>{st.role}</td>
                      <td className="nowrap">{niceDate(st.built_date)}</td>
                      <td className="num">{money(st.cost)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            ) : (
              <p className="muted small" style={{ marginBottom: 12 }}>No statues built outside the ground yet.</p>
            )}
            <div className="fac-controls">
              {(v.statue_candidates?.length ?? 0) > 0 && (
                <div>
                  <label htmlFor="statue-candidate">Suggested legend</label>
                  <select
                    id="statue-candidate"
                    value={statueName}
                    onChange={(e) => {
                      const val = e.target.value;
                      const found = (v.statue_candidates ?? []).find(([n]) => n === val);
                      setStatueName(val);
                      if (found) setStatueRole(found[1]);
                    }}
                  >
                    {(v.statue_candidates ?? []).map(([n, r]) => (
                      <option key={`${n}-${r}`} value={n}>{n} ({r})</option>
                    ))}
                  </select>
                </div>
              )}
              <div>
                <label htmlFor="statue-name">Honouree name</label>
                <input id="statue-name" value={statueName} onChange={(e) => setStatueName(e.target.value)} placeholder="Club legend name" />
              </div>
              <div>
                <label htmlFor="statue-role">Inscription / role</label>
                <input id="statue-role" value={statueRole} onChange={(e) => setStatueRole(e.target.value)} placeholder="e.g. Club Legend, Manager" />
              </div>
              <div style={{ alignSelf: "end" }}>
                <button
                  className="primary"
                  disabled={busy || !statueName.trim() || !v.can_act}
                  onClick={buildStatue}
                  data-tip={v.can_act ? `Request a statue (${money(v.statue_cost ?? 350000)})` : "Only the manager, director or owner can request a statue"}
                >
                  Build statue ({money(v.statue_cost ?? 350000)})
                </button>
              </div>
            </div>
          </section>

          <section className="card">
            <h3>Overseas &amp; satellite youth academies</h3>
            <p className="small muted">
              Open youth academies in other cities or countries. Each satellite academy sends local prospects from that nation into your annual youth intake.
            </p>
            {(v.satellites?.length ?? 0) > 0 ? (
              <table className="fac-table" style={{ marginBottom: 14 }}>
                <thead>
                  <tr>
                    <th>Nation</th>
                    <th>City</th>
                    <th>Opened</th>
                    <th className="num">Upkeep</th>
                  </tr>
                </thead>
                <tbody>
                  {(v.satellites ?? []).map((sat) => (
                    <tr key={sat.id}>
                      <td><NationLink code={sat.nation} name={sat.nation_name} /></td>
                      <td><strong>{sat.city}</strong></td>
                      <td className="nowrap">{niceDate(sat.built_date)}</td>
                      <td className="num">{money(sat.upkeep_weekly)}/wk</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            ) : (
              <p className="muted small" style={{ marginBottom: 12 }}>No overseas or satellite youth academies opened yet.</p>
            )}
            {(v.satellite_options?.length ?? 0) > 0 && (() => {
              const opts = v.satellite_options ?? [];
              const sel = opts.find((o) => o.nation === satNation) ?? opts[0];
              return (
                <div className="fac-controls">
                  <div>
                    <label htmlFor="sat-nation">Country</label>
                    <select
                      id="sat-nation"
                      value={satNation}
                      onChange={(e) => {
                        const code = e.target.value;
                        setSatNation(code);
                        const found = opts.find((o) => o.nation === code);
                        if (found) setSatCity(found.city);
                      }}
                    >
                      {opts.map((o) => (
                        <option key={o.nation} value={o.nation}>
                          {o.nation_name} (Youth rating {o.youth_rating}) — {money(o.build_cost)}
                        </option>
                      ))}
                    </select>
                  </div>
                  <div>
                    <label htmlFor="sat-city">City</label>
                    <input id="sat-city" value={satCity} onChange={(e) => setSatCity(e.target.value)} placeholder="City name" />
                  </div>
                  <div style={{ alignSelf: "end" }}>
                    <div className="small muted" style={{ marginBottom: 4 }}>
                      {sel && (
                        <>
                          <NationLink code={sel.nation} name={sel.nation_name} /> · Youth {sel.youth_rating} · Upkeep {money(sel.upkeep_weekly)}/wk
                        </>
                      )}
                    </div>
                    <button
                      className="primary"
                      disabled={busy || !satNation || !satCity.trim() || !v.can_act}
                      onClick={buildSatellite}
                      data-tip={v.can_act ? "Request board funding to open this satellite youth academy" : "You cannot request academies in this role"}
                    >
                      Build academy ({sel ? money(sel.build_cost) : ""})
                    </button>
                  </div>
                </div>
              );
            })()}
          </section>
        </div>
      )}

      {section === "all" && (
        <>
          <section className="card fac-toolbar" aria-label="Filter and sort facilities">
            <div className="fac-toolbar-head">
              <div>
                <h3>Facility directory</h3>
                <p className="muted small" role="status">Showing {visible.length} of {v.facilities.length} facilities</p>
              </div>
              {(search || category || status) && <button className="secondary small" onClick={clearFilters}>Clear filters</button>}
            </div>
            <div className="fac-controls">
              <div>
                <label htmlFor="fac-search">Search</label>
                <input id="fac-search" type="search" placeholder="Facility or location" value={query} onChange={(e) => setQuery(e.target.value)} />
              </div>
              <div>
                <label htmlFor="fac-category">Category</label>
                <select id="fac-category" value={category} onChange={(e) => setCategory(e.target.value as Category | "")}>
                  <option value="">All categories</option>
                  {Object.entries(CATEGORIES).map(([key, group]) => <option key={key} value={key}>{group.label}</option>)}
                </select>
              </div>
              <div>
                <label htmlFor="fac-status">Status</label>
                <select id="fac-status" value={status} onChange={(e) => setStatus(e.target.value as Status | "")}>
                  <option value="">All statuses</option>
                  {Object.entries(STATUS_LABELS).map(([key, label]) => <option key={key} value={key}>{label}</option>)}
                </select>
              </div>
              <div>
                <label htmlFor="fac-sort">Sort within category</label>
                <select id="fac-sort" value={sort} onChange={(e) => setSort(e.target.value as Sort)}>
                  {Object.entries(SORT_LABELS).map(([key, label]) => <option key={key} value={key}>{label}</option>)}
                </select>
              </div>
            </div>
          </section>

          <details className="fac-rules">
            <summary>Approval & maintenance rules</summary>
            <ul className="small muted">
              {v.rules.map((rule) => <li key={rule}>{rule}</li>)}
            </ul>
          </details>

          {visible.length === 0 && (
            <div className="card fac-empty">
              <Icon name="facilities" size={26} />
              <strong>No matching facilities</strong>
              <p className="small muted">Change the search or filters to see more facilities.</p>
            </div>
          )}
          {Object.entries(CATEGORIES).map(([key, group]) => {
            const rows = visible.filter((facility) => CATEGORY_BY_KIND[facility.kind] === key);
            if (!rows.length) return null;

            return (
              <section key={key} className="fac-group" aria-label={group.label}>
                <div className="fac-group-head">
                  <span className="fac-group-icon"><Icon name={group.icon} size={17} /></span>
                  <h3>{group.label}</h3>
                  <span className="fac-count small">{rows.length}</span>
                </div>
                <div className="fac-grid">
                  {rows.map((facility) => (
                    <FacilityCard key={facility.kind} facility={facility} busy={busy} onAction={(a) => setConfirm({ f: facility, a })} />
                  ))}
                </div>
              </section>
            );
          })}
        </>
      )}

      {section === "situations" && (
        <div className="fac-list">
          {v.situations.length === 0 && <p className="muted">Nothing reported. When you visit the stadium, the training ground, the academy or the office, people may come to you with problems.</p>}
          {v.situations.map((s) => (
            <section key={s.id} className="card fac-situation">
              <h3>{s.title}</h3>
              <p className="small muted">
                {s.from} · {s.place_title} · {niceDate(s.date)} · {s.days_left <= 0 ? "left as it is tonight" : `${s.days_left} days to decide`}
              </p>
              <p>{s.text}</p>
              <SituationButtons s={s} busy={busy} onAnswer={(a) => change({ kind: "answer", id: s.id, answer: a })} />
            </section>
          ))}
        </div>
      )}

      {section === "board" && (
        <section className="card">
          {v.proposals.length === 0 ? (
            <p className="muted">Nothing is waiting. Big works (the stadium, buildings, or a bill over your limit) come here and go to the next board meeting.</p>
          ) : (
            <>
              <table className="fac-table">
                <thead>
                  <tr>
                    <th>Plan</th>
                    <th className="num">Cost</th>
                    <th>Put forward</th>
                    <th>Board meeting</th>
                    <th></th>
                  </tr>
                </thead>
                <tbody>
                  {v.proposals.map((p) => (
                    <tr key={p.id}>
                      <td>{p.label}</td>
                      <td className="num">{money(Math.abs(p.cost))}</td>
                      <td>{niceDate(p.proposed)}</td>
                      <td>{p.meeting ?? <span className="muted">not booked</span>}</td>
                      <td>
                        <button className="link small" disabled={busy} onClick={() => change({ kind: "withdraw", id: p.id })}>
                          Withdraw
                        </button>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
              <p className="small muted">At the meeting, choose “Present facility plans” (Schedule). If a delegate runs it, they present them for you.</p>
              {v.proposals.some((p) => !p.meeting) && (
                <button className="secondary" disabled={busy} onClick={() => change({ kind: "book_meeting" })}>
                  Book a board meeting
                </button>
              )}
            </>
          )}
        </section>
      )}

      {section === "log" && (
        <section className="card">
          {v.log.length === 0 ? (
            <p className="muted">Nothing yet.</p>
          ) : (
            <table className="fac-table">
              <tbody>
                {v.log.map(([d, t], i) => (
                  <tr key={i}>
                    <td className="nowrap">{niceDate(d)}</td>
                    <td>{t}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </section>
      )}

      {confirm && (
        <Modal
          title={confirm.a.label}
          onClose={() => setConfirm(null)}
          footer={
            <>
              <button className="secondary" onClick={() => setConfirm(null)}>
                Cancel
              </button>
              <button
                className="primary"
                disabled={busy}
                onClick={() => {
                  const c = confirm;
                  setConfirm(null);
                  change({ kind: "act", facility: c.f.kind, action: c.a.action });
                }}
              >
                {confirm.a.on_the_spot ? "Do it" : "Put it to the board"}
              </button>
            </>
          }
        >
          <p>
            {confirm.a.cost < 0 ? `The club gets about ${money(-confirm.a.cost)} back.` : `It costs ${money(confirm.a.cost)}.`}{" "}
            {confirm.a.on_the_spot
              ? "You can sign this off yourself, and work starts today."
              : "This is big works. It goes on the agenda of the next board meeting (one is booked if there is none), and the board decides there."}
          </p>
          <p className="small muted">{confirm.f.description}</p>
          {confirm.f.kind === "stadium" && confirm.a.action !== "repair" && v.stadium && !v.estate?.bowl?.rebuilt && (
            <FarewellIfCustom stadium={v.stadium} />
          )}
        </Modal>
      )}
    </div>
  );
}
