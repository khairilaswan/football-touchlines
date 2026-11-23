import { useEffect, useMemo, useState } from "react";
import { api, money } from "../../api";
import type { Id, SquadRow } from "../../types";
import HoverCard from "../../ui/HoverCard";
import Tabs from "../../ui/Tabs";
import Visuals from "../../analytics/Visuals";
import { pdsApi } from "../../pds/api";
import StateChips from "../../pds/StateChips";
import type { StateView } from "../../pds/types";
import SquadDepthPanel from "./SquadDepthPanel";

const ORDER = ["GK", "RB", "CB", "LB", "DM", "CM", "AM", "RW", "LW", "ST"];

type SortKey = "position" | "ability" | "age" | "condition" | "apps" | "goals" | "assists" | "rating" | "wage" | "value" | "expires";

/** True when the contract ends this coming summer. */
/** Only moods worth a look; the thresholds match the game's own mood words. */
function moodTag(m: number) {
  if (m >= 40) return <span className="tag good">Delighted</span>;
  if (m <= -40) return <span className="tag bad">Very unhappy</span>;
  if (m <= -15) return <span className="tag warn">Unhappy</span>;
  return null;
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
type Filter = "all" | "first" | "youth" | "loans";

function PlayerCard({ p, states }: { p: SquadRow; states?: StateView[] }) {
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
        Click for the full profile.
      </p>
    </>
  );
}

export default function SquadPanel({
  refresh,
  onPlayer,
  onManage,
  today,
}: {
  refresh: number;
  onPlayer: (id: Id) => void;
  onManage?: (id: Id) => void;
  today?: string;
}) {
  const [rows, setRows] = useState<SquadRow[]>([]);
  const [sort, setSort] = useState<SortKey>("position");
  const [moods, setMoods] = useState<Map<Id, number>>(new Map());
  const [states, setStates] = useState<Record<string, StateView[]>>({});
  const [view, setView] = useState<View>("overview");
  const [filter, setFilter] = useState<Filter>("all");

  useEffect(() => {
    api.squad().then(setRows);
    pdsApi
      .clubStates()
      .then(setStates)
      .catch(() => setStates({}));
    api
      .squadMoods()
      .then((m) => setMoods(new Map(m)))
      .catch(() => setMoods(new Map()));
  }, [refresh]);

  const sorted = useMemo(() => {
    const r = rows.filter((p) =>
      filter === "all" ? true : filter === "first" ? !p.youth && !p.loaned_to : filter === "youth" ? p.youth : !!p.loaned_to || !!p.loan_from,
    );
    const by: Record<SortKey, (a: SquadRow, b: SquadRow) => number> = {
      position: (a, b) => ORDER.indexOf(a.position) - ORDER.indexOf(b.position) || b.ability - a.ability,
      ability: (a, b) => b.ability - a.ability,
      age: (a, b) => a.age - b.age,
      condition: (a, b) => a.condition - b.condition,
      apps: (a, b) => b.apps - a.apps,
      goals: (a, b) => b.goals - a.goals || b.assists - a.assists,
      assists: (a, b) => b.assists - a.assists,
      rating: (a, b) => (b.average_rating ?? 0) - (a.average_rating ?? 0),
      wage: (a, b) => b.wage - a.wage,
      value: (a, b) => b.value - a.value,
      expires: (a, b) => (a.contract_expires ?? "9").localeCompare(b.contract_expires ?? "9"),
    };
    return r.sort(by[sort]);
  }, [rows, sort, filter]);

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
  const counts = {
    injured: rows.filter((p) => p.injury_days > 0).length,
    banned: rows.filter((p) => p.suspended > 0).length,
  };

  return (
    <>
      <header className="page-head spread">
        <h1>Squad</h1>
        <span className="muted">
          {rows.length} players · wages {money(rows.reduce((s, p) => s + p.wage, 0))} / wk · {counts.injured} injured · {counts.banned} suspended
        </span>
      </header>
      <div className="squad-tools">
        <Tabs header
          value={view}
          onChange={setView}
          tabs={[
            ["overview", "Overview"],
            ["depth", "Depth chart", undefined, "Visual squad planner: 1st choice, 2nd choice and top youth prospect at every position"],
            ["fitness", "Fitness and status", counts.injured + counts.banned || undefined],
            ["stats", "Season stats"],
            ["contracts", "Contracts"],
            ["charts", "Charts", undefined, "Happiness and hierarchy map, and every contract on a timeline"],
          ]}
        />
        <select value={filter} onChange={(e) => setFilter(e.target.value as Filter)} aria-label="Show">
          <option value="all">Everyone</option>
          <option value="first">First team</option>
          <option value="youth">Youth</option>
          <option value="loans">Loans in and out</option>
        </select>
      </div>
      {view === "depth" && <SquadDepthPanel rows={rows} today={today} refresh={refresh} />}
      {view === "charts" && <Visuals page="squad" refresh={rows.length} onPlayer={onPlayer} />}
      {view === "contracts" && <Visuals page="squad" only={["contracts"]} refresh={rows.length} onPlayer={onPlayer} />}
      {view !== "charts" && view !== "depth" && (
      <table>
        <thead>
          <tr>
            <th className="num">No.</th>
            <th>Name</th>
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
                <th className="num" data-tip="Yellow cards this season; every fifth brings a one-match ban">Yellows</th>
                <th>Mood and notes</th>
              </>
            )}
            {view === "stats" && (
              <>
                {head("apps", "Apps")}
                {head("goals", "Goals")}
                {head("assists", "Assists")}
                {head("rating", "Avg rating")}
                <th className="num" data-tip="Goals plus assists">G+A</th>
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
          </tr>
        </thead>
        <tbody>
          {sorted.map((p) => (
            <tr key={p.id} className="clickable" onClick={() => onPlayer(p.id)}>
              <td className="num muted">{p.number ?? ""}</td>
              <td>
                <HoverCard card={() => <PlayerCard p={p} states={states[p.id]} />}>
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
            </tr>
          ))}
        </tbody>
      </table>
      )}
    </>
  );
}
