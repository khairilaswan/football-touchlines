import { useEffect, useState } from "react";
import { money } from "../../api";
import type { CareerHeader, Id } from "../../types";
import Modal from "../../ui/Modal";
import Tabs from "../../ui/Tabs";
import { ClubLink } from "../../ui/GameNav";
import { ProspectDialog, abilityText, parseMoney } from "./market";
import { recruitApi } from "../../recruitment/api";
import { STAFF_ROLES, roleName } from "../../recruitment/types";
import type {
  RecruitView,
  ReportRow,
  StaffCandidate,
  StaffRole,
  StaffSearch,
} from "../../recruitment/types";
import "../../recruitment/recruitment.css";
import "../../scouting/scouting.css";
import { scoutApi } from "../../scouting/api";
import type { Overview, Row } from "../../scouting/types";
import ScoutReport from "../../scouting/ReportDialog";
import OverviewTab from "../../scouting/OverviewTab";
import { AssignDialog, AssignmentsTab, ScoutsTab } from "../../scouting/AssignTab";
import { IntelTab, MeetingTab } from "../../scouting/DeskTabs";
import { ShortlistTab } from "../../scouting/ShortlistTab";
import { Intro, RowTable } from "../../scouting/ui";
import { useGrow } from "../../ui/useGrow";
import { EntityLink } from "../../ui/EntityCard";
import PlayerFinder from "../../recruitment/PlayerFinder";
import { ListOrValueChart } from "../../recruitment/ValueScatter";
import { useReportFilters } from "../../scouting/ReportFilters";

type Sub = "overview" | "scouts" | "assignments" | "reports" | "meeting" | "shortlist" | "intel" | "search" | "staff";

export function Stars({ half, tip }: { half: number; tip?: string }) {
  const full = Math.floor(half / 2);
  const hasHalf = half % 2 === 1;
  return (
    <span className="stars-row" data-tip={tip} aria-label={`${half / 2} stars`}>
      {"★".repeat(full)}
      {hasHalf ? "⯪" : ""}
      <span className="dim">{"★".repeat(5 - full - (hasHalf ? 1 : 0))}</span>
    </span>
  );
}

function Knowledge({ value }: { value: number }) {
  return (
    <span className="knowledge" data-tip={`Your scouts know ${value}% of this player`}>
      <span style={{ width: `${value}%` }} />
    </span>
  );
}

function GradeTag({ row }: { row: ReportRow }) {
  if (!row.graded)
    return (
      <span className="grade grade-D" data-tip="Not scouted enough to grade">
        ?
      </span>
    );
  return (
    <span className={`grade grade-${row.grade}`} data-tip={row.grade_text}>
      {row.grade}
    </span>
  );
}

/** Report rows: grade, stars, knowledge and the market facts. */
function ReportTable({ rows, onOpen, extra }: { rows: ReportRow[]; onOpen: (id: Id) => void; extra?: (r: ReportRow) => React.ReactNode }) {
  // A big search can return thousands of players: draw the rows near the
  // screen, more as it scrolls.
  const [drawn, more] = useGrow(rows, { as: "tr" });
  if (rows.length === 0) return <p className="muted">Nothing here yet.</p>;
  return (
    <table className="clickable">
      <thead>
        <tr>
          <th data-tip="The scouts' recommendation: A sign him, B first team, C squad or future, D not good enough">Grade</th>
          <th>Name</th>
          <th>Pos</th>
          <th className="num">Age</th>
          <th>Club</th>
          <th data-tip="Current ability against your first eleven">Now</th>
          <th data-tip="Potential against your first eleven">Potential</th>
          <th className="num">Ability</th>
          <th>Known</th>
          <th className="num">Value</th>
          <th>Contract</th>
          {extra && <th></th>}
        </tr>
      </thead>
      <tbody>
        {drawn.map((r) => (
          <tr key={r.player.id} data-ctx-player={r.player.id} data-ctx-label={r.player.name} onClick={() => onOpen(r.player.id)}>
            <td>
              <GradeTag row={r} />
            </td>
            <td>
              {r.new && <span className="new-dot" data-tip="New report" />}
              {r.player.shortlisted && "★ "}
              <EntityLink kind="player" id={r.player.id}>{r.player.name}</EntityLink>
            </td>
            <td>{r.player.position}</td>
            <td className="num">{r.player.age}</td>
            <td>
              <ClubLink id={r.player.club_id} name={r.player.club} />
            </td>
            <td>
              <Stars half={r.current_stars} />
            </td>
            <td>{r.player.potential ? <Stars half={r.potential_stars} /> : <span className="muted small">Unknown</span>}</td>
            <td className="num">{abilityText(r.player)}</td>
            <td>
              <Knowledge value={r.knowledge} />
            </td>
            <td className="num">{money(r.player.value)}</td>
            <td className="small">{r.player.contract_expires ? r.player.contract_expires.slice(0, 4) : "Free"}</td>
            {extra && <td>{extra(r)}</td>}
          </tr>
        ))}
        {more}
      </tbody>
    </table>
  );
}

/** The full scouting report on one player. */

function HireDialog({ c, onClose, onDone }: { c: StaffCandidate; onClose: () => void; onDone: (msg: string) => void }) {
  const [wage, setWage] = useState(String(c.demand));
  const [years, setYears] = useState(2);
  const [error, setError] = useState<string | null>(null);
  const submit = async () => {
    setError(null);
    const w = parseMoney(wage);
    if (w === null) {
      setError("Enter a weekly wage, e.g. 1500 or 1.5k.");
      return;
    }
    try {
      onDone(await recruitApi.hireStaff(c.id, w, years));
    } catch (e) {
      setError(String(e));
    }
  };
  return (
    <Modal title={`Hire ${c.name}`} onClose={onClose} footer={<button onClick={submit}>Offer the job</button>}>
      <p>
        {roleName(c.role)}, {c.age}, {c.club === "Unattached" ? "unattached" : `at ${c.club}`}. Rating {c.rating}, reputation {c.reputation}.
      </p>
      <p className="muted small">
        Asks about {money(c.demand)} a week.
        {c.compensation > 0 && ` ${c.club} wants ${money(c.compensation)} in compensation, paid when he joins.`}
      </p>
      <div className="row wrap">
        <label className="field">
          <span>Wage per week</span>
          <input value={wage} onChange={(e) => setWage(e.target.value)} />
        </label>
        <label className="field">
          <span>Years</span>
          <select value={years} onChange={(e) => setYears(Number(e.target.value))}>
            {[1, 2, 3, 4].map((y) => (
              <option key={y} value={y}>
                {y}
              </option>
            ))}
          </select>
        </label>
      </div>
      {error && <p className="error small">{error}</p>}
    </Modal>
  );
}

function StaffAttrs({ c }: { c: StaffCandidate }) {
  const a = c.attributes;
  const pairs: [string, number][] = [
    ["Coaching", a.coaching],
    ["Tactical", a.tactical],
    ["Man mgmt", a.man_management],
    ["Motivation", a.motivation],
    ["Judging ability", a.judging_ability],
    ["Judging potential", a.judging_potential],
    ["Medical", a.medical],
    ["Fitness", a.fitness],
    ["Youth", a.youth_development],
    ["Discipline", a.discipline],
    ["Adaptability", c.adaptability],
  ];
  const extras: [string, number | undefined][] = [
    ["Attacking", a.attacking],
    ["Defending", a.defending],
    ["Possession", a.possession],
    ["Technical", a.technical],
    ["Set pieces", a.set_pieces],
    ["GK distribution", a.gk_distribution],
    ["GK handling", a.gk_handling],
    ["GK shot stopping", a.gk_shot_stopping],
    ["Determination", a.determination],
    ["Authority", a.authority],
    ["Judging staff", a.judging_staff],
    ["Negotiating", a.negotiating],
    ["Analysing data", a.analysing_data],
    ["Player data", a.judging_player_data],
    ["Team data", a.judging_team_data],
    ["Presenting data", a.presenting_data],
    ["Sports science", a.sports_science],
  ];
  for (const [k, v] of extras) {
    if (v != null && v > 0) pairs.push([k, v]);
  }
  return (
    <div className="attr-mini">
      {pairs.map(([k, v]) => (
        <span key={k} style={{ display: "contents" }}>
          <span>{k}</span>
          <span>{v}</span>
        </span>
      ))}
    </div>
  );
}

export function StaffTab({ canAct, onChange, hideMine }: { canAct: boolean; onChange: () => void; hideMine?: boolean }) {
  const [mine, setMine] = useState<StaffCandidate[] | null>(null);
  const [q, setQ] = useState<StaffSearch>({ role: "scout", free_only: false, shortlist: false });
  const [rows, setRows] = useState<StaffCandidate[] | null>(null);
  const [hire, setHire] = useState<StaffCandidate | null>(null);
  const [open, setOpen] = useState<Id | null>(null);
  const [confirming, setConfirming] = useState<Id | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const load = (search: StaffSearch) => {
    setRows(null);
    recruitApi
      .staffSearch(search)
      .then(setRows)
      .catch((e) => setError(String(e)));
  };
  const loadMine = () => recruitApi.myStaff().then(setMine);
  useEffect(() => {
    load(q);
    loadMine();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  const set = (patch: Partial<StaffSearch>) => {
    const s = { ...q, ...patch };
    setQ(s);
    load(s);
  };
  const act = async (task: () => Promise<string | void>) => {
    setError(null);
    setNote(null);
    try {
      const msg = await task();
      if (msg) setNote(msg);
      load(q);
      loadMine();
      onChange();
    } catch (e) {
      setError(String(e));
    }
  };

  return (
    <>
      {!hideMine && <h3>Your staff</h3>}
      {hideMine ? null : !mine ? (
        <p className="muted">Loading…</p>
      ) : (
        <table className="clickable">
          <thead>
            <tr>
              <th>Name</th>
              <th>Job</th>
              <th className="num">Age</th>
              <th className="num">Rating</th>
              <th className="num">Wage</th>
              <th>Contract</th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            {mine.map((s) => (
              <tr key={s.id} onClick={() => setOpen(open === s.id ? null : s.id)}>
                <td>
                  <strong><EntityLink kind="staff" id={s.id}>{s.name}</EntityLink></strong>
                  {open === s.id && <StaffAttrs c={s} />}
                </td>
                <td>{roleName(s.role)}</td>
                <td className="num">{s.age}</td>
                <td className="num">{s.rating}</td>
                <td className="num">{s.wage ? money(s.wage) : "–"}</td>
                <td className="small">{s.contract_expires?.slice(0, 4) ?? "–"}</td>
                <td>
                  {canAct && s.role !== "manager" && (
                    <button
                      className={confirming === s.id ? "small danger" : "secondary small"}
                      data-tip="The club pays off half of the rest of the contract"
                      onClick={(e) => {
                        e.stopPropagation();
                        if (confirming === s.id) {
                          setConfirming(null);
                          act(() => recruitApi.releaseStaff(s.id));
                        } else setConfirming(s.id);
                      }}
                    >
                      {confirming === s.id ? "Confirm release" : "Release"}
                    </button>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}

      <h3>Find staff</h3>
      <div className="filters row wrap">
        <input placeholder="Name" value={q.name ?? ""} onChange={(e) => setQ({ ...q, name: e.target.value })} onKeyDown={(e) => e.key === "Enter" && load(q)} />
        <select value={q.role ?? ""} onChange={(e) => set({ role: (e.target.value || null) as StaffRole | null })}>
          <option value="">Any job</option>
          {STAFF_ROLES.map(([k, t]) => (
            <option key={k} value={k}>
              {t}
            </option>
          ))}
        </select>
        <select value={q.min_rating ?? ""} onChange={(e) => set({ min_rating: e.target.value ? Number(e.target.value) : null })}>
          <option value="">Any rating</option>
          {[40, 50, 60, 70].map((r) => (
            <option key={r} value={r}>
              {r}+
            </option>
          ))}
        </select>
        <label className="check">
          <input type="checkbox" checked={!!q.free_only} onChange={(e) => set({ free_only: e.target.checked })} /> Unattached only
        </label>
        <label className="check">
          <input type="checkbox" checked={!!q.shortlist} onChange={(e) => set({ shortlist: e.target.checked })} /> Shortlist
        </label>
        <button className="secondary" onClick={() => load(q)}>
          Search
        </button>
      </div>
      {note && <p className="small">{note}</p>}
      {error && <p className="error small">{error}</p>}
      {!rows ? (
        <p className="muted">Searching…</p>
      ) : rows.length === 0 ? (
        <p className="muted">Nobody matches.</p>
      ) : (
        <table className="clickable">
          <thead>
            <tr>
              <th>Name</th>
              <th>Job</th>
              <th className="num">Age</th>
              <th className="num" data-tip="How good they are at their job">
                Rating
              </th>
              <th className="num">Rep</th>
              <th>Club</th>
              <th className="num">Asks</th>
              <th className="num" data-tip="What their club wants to let them go">
                Comp.
              </th>
              <th>Interest</th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            {rows.map((s) => (
              <tr key={s.id} onClick={() => setOpen(open === s.id ? null : s.id)}>
                <td>
                  {s.shortlisted && "★ "}
                  <strong><EntityLink kind="staff" id={s.id}>{s.name}</EntityLink></strong>
                  {open === s.id && <StaffAttrs c={s} />}
                </td>
                <td>{roleName(s.role)}</td>
                <td className="num">{s.age}</td>
                <td className="num">{s.rating}</td>
                <td className="num">{s.reputation}</td>
                <td>{s.club_id ? <ClubLink id={s.club_id} name={s.club} /> : <span className="muted">Unattached</span>}</td>
                <td className="num">{money(s.demand)}</td>
                <td className="num">{s.compensation ? money(s.compensation) : "–"}</td>
                <td className="small">
                  {s.willing ? (
                    <span className="tag good">Open</span>
                  ) : (
                    <span data-tip={s.note} className="tag bad">
                      No
                    </span>
                  )}
                </td>
                <td className="row tight">
                  <button
                    className="secondary small"
                    onClick={(e) => {
                      e.stopPropagation();
                      act(() => recruitApi.toggleStaffShortlist(s.id));
                    }}
                    data-tip={s.shortlisted ? "Remove from staff shortlist" : "Add to staff shortlist"}
                  >
                    {s.shortlisted ? "★" : "☆"}
                  </button>
                  {canAct && s.role !== "manager" && (
                    <button
                      className="small"
                      disabled={!s.willing}
                      onClick={(e) => {
                        e.stopPropagation();
                        setHire(s);
                      }}
                    >
                      Hire
                    </button>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      <p className="muted small">Managers are appointed from the Club screen. Click a row to see the attributes.</p>
      {hire && (
        <HireDialog
          c={hire}
          onClose={() => setHire(null)}
          onDone={(msg) => {
            setHire(null);
            setNote(msg);
            load(q);
            loadMine();
            onChange();
          }}
        />
      )}
    </>
  );
}

function SearchTab({ view, onOpen }: { view: RecruitView; onOpen: (id: Id) => void }) {
  return (
    <PlayerFinder
      competitions={view.competitions}
      note="Abilities your scouts do not know well show as a range; potential shows once they have seen enough."
      table={(rows) => <ListOrValueChart players={rows.map((r) => r.player)} onPlayer={onOpen} list={<ReportTable rows={rows} onOpen={onOpen} />} />}
    />
  );
}

/** Recruitment: scouts and their assignments, reports, the shortlist, player and staff search. */
export default function RecruitmentPanel({ header, refresh, onChange }: { header: CareerHeader; refresh: number; onChange: () => void }) {
  const [view, setView] = useState<RecruitView | null>(null);
  const [o, setO] = useState<Overview | null>(null);
  const [sub, setSub] = useState<Sub>("overview");
  const [report, setReport] = useState<Id | null>(null);
  const [talks, setTalks] = useState<Id | null>(null);
  const [assign, setAssign] = useState<{ scout?: Id } | null>(null);
  const [rows, setRows] = useState<Row[] | null>(null);
  const [tick, setTick] = useState(0);
  const [error, setError] = useState<string | null>(null);

  const reportFilter = useReportFilters(rows, header.date);
  const reload = () => {
    recruitApi
      .view()
      .then(setView)
      .catch((e) => setError(String(e)));
    scoutApi
      .overview()
      .then(setO)
      .catch((e) => setError(String(e)));
    scoutApi.reports().then(setRows);
    setTick((t) => t + 1);
  };
  useEffect(() => {
    reload();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [refresh]);

  if (!view || !o) return <p className="muted">{error ?? "Loading…"}</p>;
  const c = o.counts;
  const tabs: [Sub, string, (string | number)?, string?][] = [
    ["overview", "Overview", undefined, "The scouting network, budget, partners and record"],
    ["scouts", "Scouts", view.scouts.length || undefined, "Your scouts as people: judging, contacts, biases and record"],
    ["assignments", "Assignments", c.assignments + c.focus_new || undefined, "Where your scouts are, and your recruitment focuses"],
    ["reports", "Reports", c.new_reports || undefined, "What the scouts have found"],
    ["meeting", "Meeting", c.meeting || undefined, "This week's recruitment meeting"],
    ["shortlist", "Shortlist", c.shortlist || undefined, "Players you are tracking; compare them with your squad"],
    ["intel", "Intel", c.intel || undefined, "Agents, tips, leaks, rivals and the contract radar"],
    ["search", "Player search", undefined, "Search every player with scouting filters"],
    ["staff", "Staff", undefined, "Find, hire and release staff"],
  ];
  const canAct = view.can_act;
  const go = (t: string) => setSub(t as Sub);

  return (
    <div className="sc-screen">
      <Tabs header tabs={tabs} value={sub} onChange={setSub} />
      {!canAct && <p className="muted small">You can look, but the manager or director of football runs recruitment.</p>}
      {error && <p className="error small">{error}</p>}

      {sub === "overview" && <OverviewTab o={o} reload={reload} go={go} />}
      {sub === "scouts" && <ScoutsTab key={tick} canAct={canAct} onAssign={(s) => setAssign({ scout: s?.id })} />}
      {sub === "assignments" && <AssignmentsTab key={tick} canAct={canAct} view={view} reloadView={reload} onOpen={setReport} onAssign={() => setAssign({})} />}
      {sub === "reports" && (
        <>
          <Intro
            action={
              c.new_reports > 0 && (
                <button className="secondary small" onClick={() => scoutApi.reportsSeen().then(reload)}>
                  Mark all as read
                </button>
              )
            }
          >
            Every player your scouts have written about, newest first. Filter them below and click a column heading to sort. Click one for the full report: the verdict, each scout's view, character, medical,
            data and clips.
          </Intro>
          {reportFilter.bar}
          {reportFilter.shown ? <RowTable rows={reportFilter.shown} onOpen={setReport} /> : <p className="muted">Loading…</p>}
        </>
      )}
      {sub === "meeting" && <MeetingTab key={tick} canAct={canAct} onOpen={setReport} onChange={reload} />}
      {sub === "shortlist" && <ShortlistTab key={tick} canAct={canAct} onOpen={setReport} onChange={reload} />}
      {sub === "intel" && <IntelTab key={tick} canAct={canAct} onOpen={setReport} onChange={reload} />}
      {sub === "search" && <SearchTab view={view} onOpen={setReport} />}
      {sub === "staff" && (
        <StaffTab
          canAct={canAct}
          onChange={() => {
            reload();
            onChange();
          }}
        />
      )}

      {report !== null && (
        <ScoutReport
          playerId={report}
          onClose={() => {
            setReport(null);
            reload();
          }}
          onTalks={
            canAct
              ? (id) => {
                  setReport(null);
                  setTalks(id);
                }
              : undefined
          }
        />
      )}
      {talks !== null && (
        <ProspectDialog
          playerId={talks}
          today={header.date}
          onClose={() => {
            setTalks(null);
            reload();
            onChange();
          }}
          onView={() => onChange()}
          onDetails={() => undefined}
        />
      )}
      {assign && (
        <AssignDialog
          scoutId={assign.scout}
          onClose={() => setAssign(null)}
          onDone={() => {
            setAssign(null);
            reload();
          }}
        />
      )}
    </div>
  );
}

/** Sends a scout to watch one club (from the club page). */
export function ScoutClubDialog({ clubId, onClose }: { clubId: Id; onClose: () => void }) {
  const [name, setName] = useState<string | null>(null);
  useEffect(() => {
    recruitApi
      .clubPage(clubId)
      .then((p) => setName(p.club.name))
      .catch(() => setName("The club"));
  }, [clubId]);
  if (name === null) return null;
  return <AssignDialog start={{ kind: "club", id: clubId }} startName={name} onClose={onClose} onDone={onClose} />;
}
