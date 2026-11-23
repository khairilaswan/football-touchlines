import { ReactNode, useEffect, useState } from "react";
import { label } from "../api";
import type { Id, Position } from "../types";
import { recruitApi } from "./api";
import type { PlayerSearch, SearchRow } from "./types";
import { parseMoney } from "../screens/career/market";
import { COLUMNS, KEEPING } from "../screens/career/PlayerProfile";
import { PITCH_SPOTS } from "../ui/pitchSpots";
import PositionPitch from "./PositionPitch";
import "./recruitment.css";

/** Every attribute, grouped as on the player profile. */
const ATTRIBUTE_GROUPS: [string, string[]][] = [...COLUMNS, ["Goalkeeping", KEEPING]];

/** Any screen (or the assistant) can change the open player search: detail is a part of a PlayerSearch. */
export const FINDER_EVENT = "fsw-finder";

export const POSITIONS: Position[] = ["GK", "RB", "CB", "LB", "DM", "CM", "AM", "RW", "LW", "ST"];
export const ATTRIBUTES = [
  "pace",
  "acceleration",
  "stamina",
  "strength",
  "passing",
  "dribbling",
  "crossing",
  "finishing",
  "heading",
  "tackling",
  "marking",
  "vision",
  "decisions",
  "composure",
  "work_rate",
  "leadership",
  "reflexes",
  "handling",
];


const EMPTY: PlayerSearch = { free_agents: false, listed_only: false, shortlist: false, any_position: true };

const SORTS: [string, string][] = [
  ["ability", "Ability"],
  ["potential", "Potential"],
  ["age", "Age"],
  ["value", "Value"],
  ["wage", "Wage"],
  ["contract", "Contract end"],
  ["knowledge", "How well known"],
  ["name", "Name"],
];

/**
 * The player search used by Transfers > Find players and Recruitment >
 * Player search: every filter (league, nationality, foot, contract, wage,
 * potential, attributes...), sorting, and pages of 200 players.
 */
export default function PlayerFinder({
  competitions,
  table,
  note,
  start,
  refresh,
}: {
  competitions: [Id, string][];
  table: (rows: SearchRow[]) => ReactNode;
  note?: string;
  /** Filters to start with (e.g. free agents only). */
  start?: Partial<PlayerSearch>;
  /** Changes when the game moves on: the same search runs again. */
  refresh?: number;
}) {
  const [q, setQ] = useState<PlayerSearch>(() => {
    // A filter the assistant asked for before this screen opened.
    let asked: Partial<PlayerSearch> = {};
    try {
      asked = JSON.parse(sessionStorage.getItem("fsw.finder") ?? "{}");
    } catch {
      asked = {};
    }
    sessionStorage.removeItem("fsw.finder");
    return { ...EMPTY, ...start, ...asked };
  });
  const [spots, setSpots] = useState<string[]>([]);
  const [showPitch, setShowPitch] = useState(false);
  const [maxValue, setMaxValue] = useState("");
  const [maxWage, setMaxWage] = useState("");
  const [rows, setRows] = useState<SearchRow[] | null>(null);
  const [total, setTotal] = useState(0);
  const [page, setPage] = useState(0);
  const [per, setPer] = useState(200);
  const [sort, setSort] = useState("ability");
  const [asc, setAsc] = useState(false);
  const [nats, setNats] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);
  const run = (s: PlayerSearch, pg = 0, so = sort, up = asc) => {
    setRows(null);
    recruitApi
      .searchPage({ ...s, max_value: parseMoney(maxValue), max_wage: parseMoney(maxWage), paging: { page: pg, per_page: 200, sort: so, asc: up } })
      .then((r) => {
        setRows(r.rows);
        setTotal(r.total);
        setPage(r.page);
        setPer(r.per_page);
      })
      .catch((e) => setError(String(e)));
  };
  useEffect(() => {
    run(q);
    recruitApi.nationalities().then(setNats);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  useEffect(() => {
    if (refresh !== undefined && rows) run(q, page);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [refresh]);
  const set = (patch: Partial<PlayerSearch>) => {
    const s = { ...q, ...patch };
    setQ(s);
    run(s);
  };
  // The assistant can switch filters on ("only realistic targets").
  useEffect(() => {
    const f = (e: Event) => {
      const patch = (e as CustomEvent).detail as Partial<PlayerSearch>;
      sessionStorage.removeItem("fsw.finder");
      setQ((old) => {
        const s = { ...old, ...patch };
        run(s);
        return s;
      });
    };
    window.addEventListener(FINDER_EVENT, f);
    return () => window.removeEventListener(FINDER_EVENT, f);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [maxValue, maxWage, sort, asc]);
  const pickSpots = (keys: string[]) => {
    setSpots(keys);
    const positions = [...new Set(PITCH_SPOTS.filter((p) => keys.includes(p.key)).map((p) => p.position))];
    set({ positions, position: null });
  };
  const attrs = q.attributes ?? [];
  const setAttrs = (list: [string, number][]) => set({ attributes: list, attribute: null });
  const num = (v: string) => (v ? Number(v) : null);
  const pages = Math.max(1, Math.ceil(total / per));
  const pager = (
    <div className="row tight pager">
      <span className="muted small">
        {total === 0 ? "No players" : `${(page * per + 1).toLocaleString()}–${Math.min(total, (page + 1) * per).toLocaleString()} of ${total.toLocaleString()} players`}
      </span>
      <button className="secondary small" disabled={page === 0 || !rows} onClick={() => run(q, page - 1)}>
        ‹ Previous
      </button>
      <span className="small">
        Page {page + 1} of {pages}
      </span>
      <button className="secondary small" disabled={page + 1 >= pages || !rows} onClick={() => run(q, page + 1)}>
        Next ›
      </button>
    </div>
  );
  return (
    <>
      <div className="filters row wrap">
        <input placeholder="Name" value={q.name ?? ""} onChange={(e) => setQ({ ...q, name: e.target.value })} onKeyDown={(e) => e.key === "Enter" && run(q)} />
        <select
          value={q.position ?? ""}
          onChange={(e) => {
            setSpots([]);
            set({ position: (e.target.value || null) as Position | null, positions: [] });
          }}
        >
          <option value="">{spots.length ? "Positions from the pitch" : "Any position"}</option>
          {POSITIONS.map((p) => (
            <option key={p}>{p}</option>
          ))}
        </select>
        <button type="button" className={`secondary ${showPitch ? "on" : ""}`} onClick={() => setShowPitch(!showPitch)} data-tip="Pick one or more positions on a pitch">
          Pitch{spots.length ? ` (${spots.length})` : ""}
        </button>
        <select value={q.competition_id ?? ""} onChange={(e) => set({ competition_id: num(e.target.value) })}>
          <option value="">Any league</option>
          {competitions.map(([id, n]) => (
            <option key={id} value={id}>
              {n}
            </option>
          ))}
        </select>
        <select value={q.max_age ?? ""} onChange={(e) => set({ max_age: num(e.target.value) })}>
          <option value="">Any age</option>
          {[19, 21, 23, 25, 28, 30, 33].map((a) => (
            <option key={a} value={a}>
              Up to {a}
            </option>
          ))}
        </select>
        <select value={q.min_ability ?? ""} onChange={(e) => set({ min_ability: num(e.target.value) })} data-tip="Players who might be at least this good">
          <option value="">Any ability</option>
          {[40, 50, 55, 60, 65, 70, 75, 80].map((a) => (
            <option key={a} value={a}>
              Ability {a}+
            </option>
          ))}
        </select>
        <select
          value={q.min_potential ?? ""}
          onChange={(e) => set({ min_potential: num(e.target.value) })}
          data-tip="Only players whose potential your scouts have judged"
        >
          <option value="">Any potential</option>
          {[55, 60, 65, 70, 75, 80, 85].map((a) => (
            <option key={a} value={a}>
              Potential {a}+
            </option>
          ))}
        </select>
        <select value={q.nationality ?? ""} onChange={(e) => set({ nationality: e.target.value || null })}>
          <option value="">Any nationality</option>
          {nats.map((n) => (
            <option key={n}>{n}</option>
          ))}
        </select>
        <select value={q.foot ?? ""} onChange={(e) => set({ foot: (e.target.value || null) as "left" | "right" | null })}>
          <option value="">Either foot</option>
          <option value="left">Left-footed</option>
          <option value="right">Right-footed</option>
        </select>
        <select value={q.contract_months ?? ""} onChange={(e) => set({ contract_months: num(e.target.value) })}>
          <option value="">Any contract</option>
          <option value="6">Ends within 6 months</option>
          <option value="12">Ends within a year</option>
        </select>
        <button type="button" className="secondary" onClick={() => setAttrs([...attrs, ["pace", 70]])} data-tip="Add an attribute minimum; players must meet every one">
          + Attribute{attrs.length ? ` (${attrs.length})` : ""}
        </button>
        <select value={q.min_knowledge ?? ""} onChange={(e) => set({ min_knowledge: num(e.target.value) })}>
          <option value="">Any knowledge</option>
          <option value="50">Scouted (50%+)</option>
          <option value="75">Well known (75%+)</option>
        </select>
        <input
          className="short"
          placeholder="Max value"
          value={maxValue}
          onChange={(e) => setMaxValue(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && run(q)}
        />
        <input
          className="short"
          placeholder="Max wage/wk"
          value={maxWage}
          onChange={(e) => setMaxWage(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && run(q)}
        />
        <label className="check">
          <input type="checkbox" checked={q.free_agents} onChange={(e) => set({ free_agents: e.target.checked })} /> Free agents
        </label>
        <label className="check" data-tip="Players entering the final 6 months of their contract (or final month domestically in England) whom your club can approach on a Bosman pre-contract">
          <input type="checkbox" checked={!!q.bosman_only} onChange={(e) => set({ bosman_only: e.target.checked })} /> Bosman eligible
        </label>
        <label className="check">
          <input type="checkbox" checked={q.listed_only} onChange={(e) => set({ listed_only: e.target.checked })} /> Listed
        </label>
        <label className="check">
          <input type="checkbox" checked={!!q.youth} onChange={(e) => set({ youth: e.target.checked })} /> Academy players
        </label>
        <label className="check" data-tip="Only players who would talk to you, whose club's asking price fits your transfer budget (free agents and players with six months left cost nothing) and whose wage demand fits your wage budget">
          <input type="checkbox" checked={!!q.realistic} onChange={(e) => set({ realistic: e.target.checked })} /> Realistic only
        </label>
        <label className="check" data-tip="Include your own players in the results">
          <input type="checkbox" checked={!!q.include_own} onChange={(e) => set({ include_own: e.target.checked })} /> Show my players
        </label>
        <label className="check" data-tip="Also players for whom the position is a second one">
          <input type="checkbox" checked={!!q.any_position} onChange={(e) => set({ any_position: e.target.checked })} /> Can play there
        </label>
        <button className="secondary" onClick={() => run(q)}>
          Search
        </button>
        <button
          className="secondary"
          onClick={() => {
            setMaxValue("");
            setMaxWage("");
            setSpots([]);
            set(EMPTY);
          }}
        >
          Clear
        </button>
      </div>
      {(showPitch || attrs.length > 0) && (
        <div className="finder-extra">
          {showPitch && <PositionPitch selected={spots} onChange={pickSpots} />}
          {attrs.length > 0 && (
            <div className="finder-attrs">
              <span className="muted small">Attributes (all must match, on what your scouts know)</span>
              {attrs.map(([n, v], i) => (
                <div key={i} className="row">
                  <select value={n} onChange={(e) => setAttrs(attrs.map((x, j) => (j === i ? [e.target.value, x[1]] : x)))}>
                    {ATTRIBUTE_GROUPS.map(([g, list]) => (
                      <optgroup key={g} label={g}>
                        {list.map((a) => (
                          <option key={a} value={a}>
                            {label(a)}
                          </option>
                        ))}
                      </optgroup>
                    ))}
                  </select>
                  <select value={v} onChange={(e) => setAttrs(attrs.map((x, j) => (j === i ? [x[0], Number(e.target.value)] : x)))}>
                    {[40, 50, 55, 60, 65, 70, 75, 80, 85, 90].map((m) => (
                      <option key={m} value={m}>
                        {m}+
                      </option>
                    ))}
                  </select>
                  <button type="button" className="secondary small" onClick={() => setAttrs(attrs.filter((_, j) => j !== i))} aria-label="Remove">
                    ×
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>
      )}
      <div className="row spread wrap">
        <div className="row tight">
          <span className="muted small">Sort by</span>
          <select
            value={sort}
            onChange={(e) => {
              setSort(e.target.value);
              run(q, 0, e.target.value, asc);
            }}
          >
            {SORTS.map(([k, n]) => (
              <option key={k} value={k}>
                {n}
              </option>
            ))}
          </select>
          <button
            className="secondary small"
            onClick={() => {
              setAsc(!asc);
              run(q, 0, sort, !asc);
            }}
            data-tip="Flip the order"
          >
            {asc ? "Lowest first ▲" : "Highest first ▼"}
          </button>
        </div>
        {pager}
      </div>
      {error && <p className="error small">{error}</p>}
      {!rows ? <p className="muted">Searching…</p> : rows.length === 0 ? <p className="muted">Nobody matches.</p> : table(rows)}
      {rows && rows.length > 0 && pages > 1 && pager}
      <p className="muted small">
        {note ? `${note} ` : ""}Showing {per} players a page.
      </p>
    </>
  );
}
