import { useEffect, useMemo, useRef, useState } from "react";
import { api, money } from "../../api";
import type { Id, Position, SquadRow, TacticView } from "../../types";
import HoverCard from "../../ui/HoverCard";
import Tabs from "../../ui/Tabs";
import Visuals from "../../analytics/Visuals";
import { pdsApi } from "../../pds/api";
import StateChips from "../../pds/StateChips";
import type { StateView } from "../../pds/types";
import SquadDepthPanel from "./SquadDepthPanel";

const ORDER = ["GK", "RB", "CB", "LB", "DM", "CM", "AM", "RW", "LW", "ST"];

type SortKey =
  | "picked"
  | "position"
  | "name"
  | "ability"
  | "age"
  | "condition"
  | "apps"
  | "goals"
  | "assists"
  | "ga"
  | "rating"
  | "wage"
  | "value"
  | "expires"
  | "yellows";

type ExtraCol = "picked" | "assists" | "ga" | "wage" | "value" | "expires" | "release" | "yellows" | "mood";

const EXTRA_COLS: { key: ExtraCol; label: string; tip: string }[] = [
  { key: "picked", label: "Picked", tip: "Current role/position in your matchday Tactics (Starting XI or Bench)" },
  { key: "assists", label: "Assists", tip: "Assists this season" },
  { key: "ga", label: "G+A", tip: "Goals plus assists" },
  { key: "wage", label: "Wage / wk", tip: "Weekly wage" },
  { key: "value", label: "Value", tip: "Estimated market value" },
  { key: "expires", label: "Contract", tip: "Contract expiry year" },
  { key: "release", label: "Release clause", tip: "Minimum fee release clause" },
  { key: "yellows", label: "Yellows", tip: "Yellow cards this season" },
  { key: "mood", label: "Mood", tip: "Player happiness / morale" },
];

const EXTRA_STORAGE = "fsw.squad.extraCols";

function loadExtraCols(): ExtraCol[] {
  try {
    const raw = JSON.parse(localStorage.getItem(EXTRA_STORAGE) ?? "null");
    if (Array.isArray(raw)) {
      const valid = new Set(EXTRA_COLS.map((c) => c.key));
      return raw.filter((x): x is ExtraCol => typeof x === "string" && valid.has(x as ExtraCol));
    }
  } catch {
    /* ignore */
  }
  return ["picked"];
}

function prettyRole(role: string | undefined): string {
  if (!role) return "";
  return role
    .split("_")
    .map((w) => (w ? w[0].toUpperCase() + w.slice(1) : ""))
    .join(" ");
}

interface PickedInfo {
  order: number;
  kind: "xi" | "bench";
  label: string;
  tip: string;
}

/** Only moods worth a look; the thresholds match the game's own mood words. */
function moodTag(m: number) {
  if (m >= 40) return <span className="tag good">Delighted</span>;
  if (m <= -40) return <span className="tag bad">Very unhappy</span>;
  if (m <= -15) return <span className="tag warn">Unhappy</span>;
  return null;
}

function moodWord(m: number) {
  if (m >= 40) return <span className="tag good">Delighted</span>;
  if (m >= 15) return <span className="tag good">Happy</span>;
  if (m <= -40) return <span className="tag bad">Very unhappy</span>;
  if (m <= -15) return <span className="tag warn">Unhappy</span>;
  return <span className="muted small">Content</span>;
}

function expiring(p: SquadRow, today?: string) {
  if (!today || !p.contract_expires) return false;
  const [y, m] = today.split("-").map(Number);
  return p.contract_expires === `${m >= 7 ? y + 1 : y}-06-30`;
}

/** Tiring or Jaded: months of matches without enough rest (fresh players show nothing). */
export function FreshnessTag({ f }: { f: SquadRow["freshness"] | undefined }) {
  if (f === "jaded")
    return (
      <span className="tag bad" data-tip="Jaded: too much football without a break. Slower to recover, tires in matches and gets hurt more easily. A week on Rest or a few games out freshens him up.">
        Jaded
      </span>
    );
  if (f === "tiring")
    return (
      <span className="tag warn" data-tip="Tiring: the matches are catching up with him. A lighter week or a game on the bench soon keeps him fresh.">
        Tiring
      </span>
    );
  return null;
}

function status(p: SquadRow) {
  if (p.injury_days > 0) return <span className="tag bad">Injured {p.injury_days}d</span>;
  if (p.suspended > 0) return <span className="tag bad">Banned {p.suspended}</span>;
  if (p.yellows >= 4) return <span className="tag warn">{p.yellows} yellows</span>;
  return <FreshnessTag f={p.freshness} />;
}

function contractTags(p: SquadRow) {
  return (
    <>
      {p.loaned_to && <span className="tag">On loan at {p.loaned_to}</span>}
      {p.loan_from && <span className="tag">Loan from {p.loan_from}</span>}
      {p.leaving && <span className="tag bad">Leaving in summer</span>}
      {p.listed && <span className="tag warn">Listed</span>}
      {p.loan_listed && <span className="tag">Loan list</span>}
    </>
  );
}

type View = "overview" | "depth" | "fitness" | "stats" | "contracts" | "charts";
type Filter = "all" | "first" | "reserves" | "picked" | "unpicked" | "youth" | "loans";
type PosGroup = "all" | "GK" | "DEF" | "MID" | "FWD";
type StatusFilter = "all" | "available" | "unavailable" | "listed" | "expiring";

function matchesPosGroup(pos: Position, group: PosGroup): boolean {
  if (group === "all") return true;
  if (group === "GK") return pos === "GK";
  if (group === "DEF") return pos === "RB" || pos === "CB" || pos === "LB";
  if (group === "MID") return pos === "DM" || pos === "CM" || pos === "AM";
  return pos === "RW" || pos === "LW" || pos === "ST";
}

function PlayerCard({ p, states, picked }: { p: SquadRow; states?: StateView[]; picked?: PickedInfo }) {
  return (
    <>
      <h4>
        {p.number != null && <span className="muted">{p.number}. </span>}
        {p.name}
      </h4>
      <div className="muted small">
        <span className={`pos pos-${p.position}`}>{p.position}</span> {p.other_positions.join(" ")} · age {p.age} · {p.potential_hint}
      </div>
      <dl style={{ marginTop: 8 }}>
        {picked && (
          <>
            <dt>Tactic</dt>
            <dd>{picked.tip}</dd>
          </>
        )}
        <dt>Ability</dt>
        <dd>{p.ability}</dd>
        <dt>Fitness</dt>
        <dd>{Math.round(p.condition * 100)}%</dd>
        <dt>Season</dt>
        <dd>
          {p.apps} apps, {p.goals} goals, {p.assists} assists{p.average_rating ? `, avg ${p.average_rating.toFixed(1)}` : ""}
        </dd>
        <dt>Contract</dt>
        <dd>
          {money(p.wage)}/wk to {p.contract_expires?.slice(0, 4) ?? "–"}
        </dd>
        <dt>Value</dt>
        <dd>{money(p.value)}</dd>
        {states && states.length > 0 && (
          <>
            <dt>States</dt>
            <dd>
              <StateChips states={states} named />
            </dd>
          </>
        )}
      </dl>
      <p className="muted small" style={{ margin: "6px 0 0" }}>
        Click for profile · Right-click for quick actions.
      </p>
    </>
  );
}

export default function SquadPanel({
  refresh,
  onPlayer,
  onManage,
  today,
  team,
  embedded = false,
}: {
  refresh: number;
  onPlayer: (id: Id) => void;
  onManage?: (id: Id) => void;
  today?: string;
  team?: "senior" | "reserve" | "youth";
  embedded?: boolean;
}) {
  const [rows, setRows] = useState<SquadRow[]>([]);
  const [tactic, setTactic] = useState<TacticView | null>(null);
  const [sort, setSort] = useState<SortKey>("position");
  const [moods, setMoods] = useState<Map<Id, number>>(new Map());
  const [states, setStates] = useState<Record<string, StateView[]>>({});
  const [view, setView] = useState<View>("overview");
  const [filter, setFilter] = useState<Filter>(() => (team && team !== "senior" ? "all" : "first"));
  const [posFilter, setPosFilter] = useState<PosGroup>("all");
  const [statusFilter, setStatusFilter] = useState<StatusFilter>("all");
  const [query, setQuery] = useState("");
  const [extraCols, setExtraCols] = useState<ExtraCol[]>(loadExtraCols);
  const [colsOpen, setColsOpen] = useState(false);
  const colsRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    api.squad(undefined, team).then(setRows);
    api
      .tacticView(team)
      .then(setTactic)
      .catch(() => setTactic(null));
    pdsApi
      .clubStates()
      .then(setStates)
      .catch(() => setStates({}));
    api
      .squadMoods()
      .then((m) => setMoods(new Map(m)))
      .catch(() => setMoods(new Map()));
  }, [refresh, team]);

  useEffect(() => {
    if (!colsOpen) return;
    const onDown = (e: MouseEvent) => {
      if (colsRef.current && !colsRef.current.contains(e.target as Node)) setColsOpen(false);
    };
    window.addEventListener("mousedown", onDown);
    return () => window.removeEventListener("mousedown", onDown);
  }, [colsOpen]);

  const toggleExtra = (key: ExtraCol) => {
    setExtraCols((prev) => {
      const next = prev.includes(key) ? prev.filter((k) => k !== key) : [...prev, key];
      try {
        localStorage.setItem(EXTRA_STORAGE, JSON.stringify(next));
      } catch {
        /* ignore */
      }
      return next;
    });
  };

  const resetCols = () => {
    const def: ExtraCol[] = ["picked"];
    setExtraCols(def);
    try {
      localStorage.setItem(EXTRA_STORAGE, JSON.stringify(def));
    } catch {
      /* ignore */
    }
  };

  /** Map each player ID to their Starting XI slot or Bench position from Tactics. */
  const pickedMap = useMemo(() => {
    const m = new Map<Id, PickedInfo>();
    if (!tactic) return m;
    tactic.lineup.forEach((pid, idx) => {
      if (!pid) return;
      const slot = tactic.slots[idx];
      const plan = tactic.tactic.plans?.[idx];
      const pos = slot?.position ?? "XI";
      const role = prettyRole(plan?.role);
      m.set(pid, {
        order: idx,
        kind: "xi",
        label: pos,
        tip: role ? `Starting XI · ${pos} (${role})` : `Starting XI · ${pos}`,
      });
    });
    tactic.bench.forEach((pid, idx) => {
      if (!pid || m.has(pid)) return;
      m.set(pid, {
        order: 20 + idx,
        kind: "bench",
        label: `S${idx + 1}`,
        tip: `Substitute #${idx + 1} on the bench`,
      });
    });
    return m;
  }, [tactic]);

  /** Extra columns to show on the current view without duplicating built-in columns. */
  const activeExtras = useMemo(() => {
    const builtIn: Record<View, Set<ExtraCol>> = {
      overview: new Set(),
      fitness: new Set(["yellows", "mood"]),
      stats: new Set(["assists", "ga"]),
      contracts: new Set(["wage", "value", "expires", "release"]),
      depth: new Set(),
      charts: new Set(),
    };
    const skip = builtIn[view];
    return EXTRA_COLS.filter((c) => extraCols.includes(c.key) && !skip.has(c.key));
  }, [extraCols, view]);

  const showPickedCol = extraCols.includes("picked");

  const sorted = useMemo(() => {
    const q = query.trim().toLowerCase();
    const r = rows.filter((p) => {
      const role = p.squad_role ?? (p.youth ? "youth" : "senior");
      if (filter === "first" && (role !== "senior" || !!p.loaned_to)) return false;
      if (filter === "reserves" && role !== "reserve") return false;
      if (filter === "youth" && role !== "youth") return false;
      if (filter === "loans" && !p.loaned_to && !p.loan_from) return false;
      if (filter === "picked" && !pickedMap.has(p.id)) return false;
      if (filter === "unpicked" && pickedMap.has(p.id)) return false;

      if (!matchesPosGroup(p.position, posFilter)) return false;

      if (statusFilter === "available" && (p.injury_days > 0 || p.suspended > 0 || !!p.loaned_to)) return false;
      if (statusFilter === "unavailable" && p.injury_days === 0 && p.suspended === 0) return false;
      if (statusFilter === "listed" && !p.listed && !p.loan_listed) return false;
      if (statusFilter === "expiring" && !expiring(p, today)) return false;

      if (q) {
        const pickedLabel = pickedMap.get(p.id)?.label.toLowerCase() ?? "";
        const hay = `${p.name} ${p.position} ${p.other_positions.join(" ")} ${p.number ?? ""} ${pickedLabel}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });

    const by: Record<SortKey, (a: SquadRow, b: SquadRow) => number> = {
      picked: (a, b) =>
        (pickedMap.get(a.id)?.order ?? 999) - (pickedMap.get(b.id)?.order ?? 999) ||
        ORDER.indexOf(a.position) - ORDER.indexOf(b.position) ||
        b.ability - a.ability,
      position: (a, b) => ORDER.indexOf(a.position) - ORDER.indexOf(b.position) || b.ability - a.ability,
      name: (a, b) => a.name.localeCompare(b.name),
      ability: (a, b) => b.ability - a.ability,
      age: (a, b) => a.age - b.age,
      condition: (a, b) => a.condition - b.condition,
      apps: (a, b) => b.apps - a.apps,
      goals: (a, b) => b.goals - a.goals || b.assists - a.assists,
      assists: (a, b) => b.assists - a.assists,
      ga: (a, b) => b.goals + b.assists - (a.goals + a.assists),
      rating: (a, b) => (b.average_rating ?? 0) - (a.average_rating ?? 0),
      wage: (a, b) => b.wage - a.wage,
      value: (a, b) => b.value - a.value,
      expires: (a, b) => (a.contract_expires ?? "9").localeCompare(b.contract_expires ?? "9"),
      yellows: (a, b) => b.yellows - a.yellows,
    };
    return [...r].sort(by[sort]);
  }, [rows, sort, filter, posFilter, statusFilter, query, pickedMap, today]);

  const head = (key: SortKey, text: string, tip?: string, num = true) => (
    <th className={`${num ? "num" : ""} sortable ${sort === key ? "sorted" : ""}`} onClick={() => setSort(key)} data-tip={tip}>
      {text}
    </th>
  );

  const contractCell = (p: SquadRow) => (
    <td className={expiring(p, today) ? "negative" : "muted"}>
      {onManage && !p.loaned_to ? (
        <button
          className={`link ${expiring(p, today) ? "negative" : ""}`}
          data-tip="Contract, listing and release"
          onClick={(e) => {
            e.stopPropagation();
            onManage(p.id);
          }}
        >
          {p.contract_expires?.slice(0, 4) ?? "–"} ›
        </button>
      ) : (
        (p.contract_expires?.slice(0, 4) ?? "")
      )}
    </td>
  );

  const renderExtraHeader = (key: ExtraCol) => {
    switch (key) {
      case "picked":
        return null; // Rendered right next to No. / Name for fast visual scanning
      case "assists":
        return head("assists", "Ast", "Assists this season");
      case "ga":
        return head("ga", "G+A", "Goals plus assists");
      case "wage":
        return head("wage", "Wage / wk");
      case "value":
        return head("value", "Value");
      case "expires":
        return head("expires", "Contract", "Contract expiry year", false);
      case "release":
        return (
          <th key="release" className="num">
            Release
          </th>
        );
      case "yellows":
        return head("yellows", "Yel", "Yellow cards this season");
      case "mood":
        return <th key="mood">Mood</th>;
    }
  };

  const renderExtraCell = (p: SquadRow, key: ExtraCol) => {
    switch (key) {
      case "picked":
        return null;
      case "assists":
        return (
          <td key="assists" className="num">
            {p.assists}
          </td>
        );
      case "ga":
        return (
          <td key="ga" className="num">
            {p.goals + p.assists}
          </td>
        );
      case "wage":
        return (
          <td key="wage" className="num">
            {money(p.wage)}
          </td>
        );
      case "value":
        return (
          <td key="value" className="num">
            {money(p.value)}
          </td>
        );
      case "expires":
        return <span key="expires" style={{ display: "contents" }}>{contractCell(p)}</span>;
      case "release":
        return (
          <td key="release" className="num muted">
            {p.release_clause ? money(p.release_clause) : "–"}
          </td>
        );
      case "yellows":
        return (
          <td key="yellows" className="num">
            {p.yellows || ""}
          </td>
        );
      case "mood":
        return <td key="mood">{moodWord(moods.get(p.id) ?? 0)}</td>;
    }
  };

  const counts = {
    injured: rows.filter((p) => p.injury_days > 0).length,
    banned: rows.filter((p) => p.suspended > 0).length,
  };
  const hasFilters = filter !== "all" || posFilter !== "all" || statusFilter !== "all" || query.trim() !== "";
  const trailingExtras = activeExtras.filter((c) => c.key !== "picked");

  const isSubTeam = !!team && team !== "senior";
  const tabs: [View, string, (string | number)?, string?][] = [
    ["overview", "Overview"],
    ["depth", "Depth chart", undefined, "Visual squad planner: 1st choice, 2nd choice and top youth prospect at every position"],
    ["fitness", "Fitness and status", counts.injured + counts.banned || undefined],
    ["stats", "Season stats"],
    ["contracts", "Contracts"],
  ];
  if (!isSubTeam) {
    tabs.push(["charts", "Charts", undefined, "Happiness and hierarchy map, and every contract on a timeline"]);
  }

  return (
    <>
      {!embedded && (
        <header className="page-head spread">
          {!isSubTeam && <h1>Squad</h1>}
          <span className="muted">
            {rows.length} players · wages {money(rows.reduce((s, p) => s + p.wage, 0))} / wk · {counts.injured} injured · {counts.banned} suspended
          </span>
        </header>
      )}
      <div className="squad-tools">
        <Tabs header={!embedded} variant={embedded ? "underline" : "default"} value={view} onChange={setView} tabs={tabs} />
      </div>

      {view !== "charts" && view !== "depth" && (
        <div className="squad-filter-bar">
          <div className="squad-search-wrap">
            <input
              type="search"
              className="squad-search"
              placeholder="Search player, position, #…"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              aria-label="Search squad"
            />
          </div>

          <select value={filter} onChange={(e) => setFilter(e.target.value as Filter)} aria-label="Squad group">
            {team && team !== "senior" ? (
              <>
                <option value="all">Full squad</option>
                <option value="picked">Picked (XI & Bench)</option>
                <option value="unpicked">Not in matchday squad</option>
              </>
            ) : (
              <>
                <option value="first">First team</option>
                <option value="all">Everyone (Club-wide)</option>
                <option value="picked">Picked (XI & Bench)</option>
                <option value="unpicked">Not in matchday squad</option>
                <option value="reserves">U21 / Reserves</option>
                <option value="youth">Youth (U18)</option>
                <option value="loans">Loans in and out</option>
              </>
            )}
          </select>

          <select value={posFilter} onChange={(e) => setPosFilter(e.target.value as PosGroup)} aria-label="Position line">
            <option value="all">All positions</option>
            <option value="GK">Goalkeepers</option>
            <option value="DEF">Defenders</option>
            <option value="MID">Midfielders</option>
            <option value="FWD">Forwards</option>
          </select>

          <select value={statusFilter} onChange={(e) => setStatusFilter(e.target.value as StatusFilter)} aria-label="Availability">
            <option value="all">Any status</option>
            <option value="available">Available</option>
            <option value="unavailable">Injured / Banned</option>
            <option value="listed">Transfer / Loan Listed</option>
            <option value="expiring">Contract Expiring</option>
          </select>

          <div className="squad-cols-wrap" ref={colsRef}>
            <button
              type="button"
              className="secondary small"
              onClick={() => setColsOpen((o) => !o)}
              aria-expanded={colsOpen}
              data-tip="Show or hide extra columns in the squad table"
            >
              + Columns ({extraCols.length}) ▾
            </button>
            {colsOpen && (
              <div className="squad-cols-menu" role="menu">
                <div className="spread small muted" style={{ padding: "2px 4px 6px", borderBottom: "1px solid var(--border)" }}>
                  <span>Extra columns</span>
                  <button type="button" className="link small" onClick={resetCols}>
                    Reset
                  </button>
                </div>
                {EXTRA_COLS.map((c) => (
                  <label key={c.key} className="squad-col-opt" data-tip={c.tip}>
                    <input type="checkbox" checked={extraCols.includes(c.key)} onChange={() => toggleExtra(c.key)} />
                    <span>{c.label}</span>
                  </label>
                ))}
              </div>
            )}
          </div>

          {hasFilters && (
            <span className="squad-filter-count muted small">
              Showing <strong>{sorted.length}</strong> of {rows.length}{" "}
              <button
                type="button"
                className="link small"
                onClick={() => {
                  setQuery("");
                  setFilter("all");
                  setPosFilter("all");
                  setStatusFilter("all");
                }}
              >
                Clear
              </button>
            </span>
          )}
        </div>
      )}

      {view === "depth" && <SquadDepthPanel rows={rows} today={today} refresh={refresh} />}
      {view === "charts" && !isSubTeam && <Visuals page="squad" refresh={rows.length} onPlayer={onPlayer} />}
      {view === "contracts" && !isSubTeam && <Visuals page="squad" only={["contracts"]} refresh={rows.length} onPlayer={onPlayer} />}
      {view !== "charts" && view !== "depth" && (
        <table>
          <thead>
            <tr>
              {showPickedCol && head("picked", "Picked", "Picked slot in your current Tactics (Starting XI or Bench)", false)}
              <th className="num">No.</th>
              {head("name", "Name", undefined, false)}
              {head("position", "Pos", undefined, false)}
              {head("age", "Age")}
              {view === "overview" && (
                <>
                  {head("ability", "Ability", "Current ability, 1 to 100")}
                  <th>Outlook</th>
                  {head("condition", "Fitness")}
                  <th>Status</th>
                  {head("apps", "Apps")}
                  {head("goals", "Gls")}
                  {head("rating", "Avg", "Average match rating")}
                </>
              )}
              {view === "fitness" && (
                <>
                  {head("condition", "Fitness", "Match fitness. Below 75% players tire quickly and pick up more injuries.")}
                  <th className="num">Injury</th>
                  <th className="num">Ban</th>
                  <th className="num" data-tip="Yellow cards this season; every fifth brings a one-match ban">
                    Yellows
                  </th>
                  <th>Mood and notes</th>
                </>
              )}
              {view === "stats" && (
                <>
                  {head("apps", "Apps")}
                  {head("goals", "Goals")}
                  {head("assists", "Assists")}
                  {head("rating", "Avg rating")}
                  {head("ga", "G+A", "Goals plus assists")}
                </>
              )}
              {view === "contracts" && (
                <>
                  {head("wage", "Wage / wk")}
                  {head("value", "Value")}
                  {head("expires", "Expires", "Year the contract ends; red ends this summer", false)}
                  <th className="num">Release clause</th>
                  <th>Notes</th>
                </>
              )}
              {trailingExtras.map((c) => renderExtraHeader(c.key))}
            </tr>
          </thead>
          <tbody>
            {sorted.map((p) => {
              const picked = pickedMap.get(p.id);
              return (
                <tr
                  key={p.id}
                  className={`clickable ${picked?.kind === "xi" ? "squad-row-xi" : ""}`}
                  data-ctx-player={p.id}
                  data-ctx-label={p.name}
                  data-ctx-own="1"
                  onClick={() => onPlayer(p.id)}
                >
                  {showPickedCol && (
                    <td>
                      {picked ? (
                        <span className={`picked-pill ${picked.kind}`} data-tip={picked.tip}>
                          {picked.label}
                        </span>
                      ) : (
                        <span className="muted small">–</span>
                      )}
                    </td>
                  )}
                  <td className="num muted">{p.number ?? ""}</td>
                  <td>
                    <HoverCard card={() => <PlayerCard p={p} states={states[p.id]} picked={picked} />}>
                      <strong>{p.name}</strong>
                    </HoverCard>
                    {states[p.id] && (
                      <>
                        {" "}
                        <StateChips states={states[p.id]} max={3} />
                      </>
                    )}
                    {p.youth && <small className="muted"> youth</small>}
                  </td>
                  <td>
                    <span className={`pos pos-${p.position}`}>{p.position}</span>
                    {p.other_positions.length > 0 && <small className="muted"> {p.other_positions.join(" ")}</small>}
                  </td>
                  <td className="num">{p.age}</td>
                  {view === "overview" && (
                    <>
                      <td className="num">{p.ability}</td>
                      <td className="muted small">{p.potential_hint}</td>
                      <td className="num">
                        <span className={p.condition < 0.75 ? "negative" : ""}>{Math.round(p.condition * 100)}%</span>
                      </td>
                      <td>
                        {status(p)}
                        {contractTags(p)}
                        {moodTag(moods.get(p.id) ?? 0)}
                      </td>
                      <td className="num">{p.apps}</td>
                      <td className="num">{p.goals}</td>
                      <td className="num">{p.average_rating?.toFixed(1) ?? ""}</td>
                    </>
                  )}
                  {view === "fitness" && (
                    <>
                      <td className="num">
                        <span className="energy" style={{ marginRight: 6 }}>
                          <span style={{ width: `${p.condition * 100}%`, background: p.condition > 0.85 ? "#2e9e5b" : p.condition > 0.7 ? "#c9a227" : "#c94a3f" }} />
                        </span>
                        {Math.round(p.condition * 100)}%
                      </td>
                      <td className="num">{p.injury_days > 0 ? <span className="negative">{p.injury_days} days</span> : ""}</td>
                      <td className="num">{p.suspended > 0 ? <span className="negative">{p.suspended}</span> : ""}</td>
                      <td className="num">{p.yellows}</td>
                      <td>
                        {moodTag(moods.get(p.id) ?? 0)}
                        {status(p)}
                      </td>
                    </>
                  )}
                  {view === "stats" && (
                    <>
                      <td className="num">{p.apps}</td>
                      <td className="num">{p.goals}</td>
                      <td className="num">{p.assists}</td>
                      <td className="num strong">{p.average_rating?.toFixed(2) ?? ""}</td>
                      <td className="num">{p.goals + p.assists}</td>
                    </>
                  )}
                  {view === "contracts" && (
                    <>
                      <td className="num">{money(p.wage)}</td>
                      <td className="num">{money(p.value)}</td>
                      {contractCell(p)}
                      <td className="num">{p.release_clause ? money(p.release_clause) : ""}</td>
                      <td>{contractTags(p)}</td>
                    </>
                  )}
                  {trailingExtras.map((c) => renderExtraCell(p, c.key))}
                </tr>
              );
            })}
            {sorted.length === 0 && (
              <tr>
                <td colSpan={18} className="muted" style={{ textAlign: "center", padding: "18px 8px" }}>
                  No players match those filters.
                </td>
              </tr>
            )}
          </tbody>
        </table>
      )}
    </>
  );
}
