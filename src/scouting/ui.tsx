// Small shared pieces for the scouting screens.
import { useState, type ReactNode } from "react";
import { money } from "../api";
import { ClubLink } from "../ui/GameNav";
import { EntityLink } from "../ui/EntityCard";
import { abilityText } from "../screens/career/market";
import type { ReportRow } from "../recruitment/types";
import type { Rec, Row } from "./types";
import type { Id } from "../types";

const REC_TIP: Record<Rec, string> = {
  sign: "The scout says: sign him",
  consider: "The scout says: worth considering",
  monitor: "The scout says: young, keep watching him",
  avoid: "The scout says: not for us",
};

/** Sign, Consider, Monitor or Avoid, as a coloured pill. */
export function RecBadge({ rec, label }: { rec: Rec | null; label?: string | null }) {
  if (!rec) return <span className="rec rec-none" data-tip="No recommendation yet">–</span>;
  return (
    <span className={`rec rec-${rec}`} data-tip={REC_TIP[rec]}>
      {label ?? rec}
    </span>
  );
}

/** Five stars in halves (1 to 10). */
export function Stars({ half, tip }: { half: number; tip?: string }) {
  const full = Math.floor(half / 2);
  const hasHalf = half % 2 === 1;
  return (
    <span className="stars-row" data-tip={tip} aria-label={`${half / 2} stars`}>
      {"★".repeat(full)}
      {hasHalf ? "⯪" : ""}
      <span className="dim">{"★".repeat(Math.max(0, 5 - full - (hasHalf ? 1 : 0)))}</span>
    </span>
  );
}

/** A thin bar from 0 to 100, with an optional tone. */
export function Meter({ value, tip, tone, wide }: { value: number; tip?: string; tone?: "good" | "warn" | "bad"; wide?: boolean }) {
  const v = Math.max(0, Math.min(100, value));
  return (
    <span className={`sc-meter ${tone ?? ""} ${wide ? "wide" : ""}`} data-tip={tip ?? `${v}%`}>
      <span style={{ width: `${v}%` }} />
    </span>
  );
}

export function confidenceTone(c: number): "good" | "warn" | "bad" {
  return c >= 70 ? "good" : c >= 45 ? "warn" : "bad";
}

/** Where a report came from: hidden gem, partner club and so on. */
export function TagChips({ tags }: { tags: string[] }) {
  if (tags.length === 0) return null;
  return (
    <span className="sc-tags">
      {tags.map((t) => (
        <span key={t} className="sc-tag">
          {t}
        </span>
      ))}
    </span>
  );
}

/** A titled panel in the shell style. */
export function Panel({ title, action, children, className }: { title: ReactNode; action?: ReactNode; children: ReactNode; className?: string }) {
  return (
    <section className={`card sc-panel ${className ?? ""}`}>
      <h3>
        {title}
        {action && <span className="sc-panel-action">{action}</span>}
      </h3>
      {children}
    </section>
  );
}

/** A one-line explainer at the top of a tab, with an optional action on the right. */
export function Intro({ children, action }: { children: ReactNode; action?: ReactNode }) {
  return (
    <div className="sc-intro">
      <p>{children}</p>
      {action && <div className="row tight">{action}</div>}
    </div>
  );
}

export function Empty({ children }: { children: ReactNode }) {
  return <div className="sc-empty">{children}</div>;
}

/** The main list of scouted players. */
type SortKey = "verdict" | "name" | "pos" | "age" | "club" | "now" | "potential" | "sure" | "value" | "contract" | "date";
const REC_ORDER: Record<string, number> = { sign: 4, consider: 3, monitor: 2, avoid: 1 };
const POS_ORDER = ["GK", "RB", "CB", "LB", "DM", "CM", "AM", "RW", "LW", "ST"];

function sortValue(r: Row, k: SortKey): number | string {
  switch (k) {
    case "verdict":
      return REC_ORDER[r.rec ?? ""] ?? 0;
    case "name":
      return r.player.name;
    case "pos":
      return POS_ORDER.indexOf(r.player.position);
    case "age":
      return r.player.age;
    case "club":
      return r.player.club;
    case "now":
      return r.current_stars;
    case "potential":
      return r.player.potential ? r.potential_stars : -1;
    case "sure":
      return r.confidence ?? r.knowledge;
    case "value":
      return r.player.value;
    case "contract":
      return r.player.contract_expires ?? "9999";
    case "date":
      return r.date;
  }
}

/** Sorts report rows by a column; `desc` puts the highest first. */
export function sortRows(rows: Row[], k: SortKey, desc: boolean): Row[] {
  return [...rows].sort((a, b) => {
    const x = sortValue(a, k);
    const y = sortValue(b, k);
    const o = typeof x === "string" && typeof y === "string" ? x.localeCompare(y) : Number(x) - Number(y);
    return (desc ? -o : o) || a.player.id - b.player.id;
  });
}

export function RowTable({
  rows: given,
  onOpen,
  extra,
  select,
}: {
  rows: Row[];
  onOpen: (id: Id) => void;
  extra?: (r: Row) => ReactNode;
  select?: { ids: Id[]; toggle: (id: Id) => void };
}) {
  // Click a column heading to sort by it; click again to flip the order.
  const [sort, setSort] = useState<{ k: SortKey; desc: boolean } | null>(null);
  if (given.length === 0) return <Empty>Nothing here yet.</Empty>;
  const rows = sort ? sortRows(given, sort.k, sort.desc) : given;
  const th = (k: SortKey, text: string, tip?: string, num?: boolean) => (
    <th
      className={`sortable ${num ? "num" : ""} ${sort?.k === k ? "sorted" : ""}`}
      data-tip={tip ?? "Click to sort"}
      onClick={() => setSort(sort?.k === k ? { k, desc: !sort.desc } : { k, desc: k !== "name" && k !== "club" && k !== "pos" && k !== "contract" })}
    >
      {text}
      {sort?.k === k ? (sort.desc ? " ▼" : " ▲") : ""}
    </th>
  );
  return (
    <table className="clickable sc-table">
      <thead>
        <tr>
          {select && <th></th>}
          {th("verdict", "Verdict", "What the scouts recommend")}
          {th("name", "Name")}
          {th("pos", "Pos")}
          {th("age", "Age", undefined, true)}
          {th("club", "Club")}
          {th("now", "Now", "Current ability against your first eleven")}
          {th("potential", "Potential", "Potential against your first eleven")}
          {th("sure", "Sure", "How sure the scouts are")}
          {th("value", "Value", undefined, true)}
          {th("contract", "Contract")}
          {extra && <th></th>}
        </tr>
      </thead>
      <tbody>
        {rows.map((r) => (
          <tr key={r.player.id} onClick={() => onOpen(r.player.id)}>
            {select && (
              <td onClick={(e) => e.stopPropagation()}>
                <input type="checkbox" checked={select.ids.includes(r.player.id)} onChange={() => select.toggle(r.player.id)} aria-label="Compare" />
              </td>
            )}
            <td>
              <RecBadge rec={r.rec} label={r.rec_label} />
            </td>
            <td>
              {r.new && <span className="new-dot" data-tip="New report" />}
              <strong>
                <EntityLink kind="player" id={r.player.id}>
                  {r.player.name}
                </EntityLink>
              </strong>
              {r.disagree && (
                <span className="sc-flag" data-tip="The scouts disagree about him">
                  ⚖
                </span>
              )}
              {r.rivals > 0 && (
                <span className="sc-flag warn" data-tip="Other clubs are watching him">
                  👀
                </span>
              )}
              {r.heat > 0 && (
                <span className="sc-flag bad" data-tip="Word is out that you want him: the price is going up">
                  🔥
                </span>
              )}
              <div>
                <TagChips tags={r.tags} />
              </div>
            </td>
            <td>{r.player.position}</td>
            <td className="num">{r.player.age}</td>
            <td>
              <ClubLink id={r.player.club_id} name={r.player.club} />
              <div className="muted small">{r.nation}</div>
            </td>
            <td>
              <Stars half={r.current_stars} tip={r.by ? `${r.by}'s view` : undefined} />
            </td>
            <td>
              {r.by || r.player.potential ? (
                <Stars half={r.potential_stars} tip={r.by ? `${r.by}'s view` : undefined} />
              ) : (
                <span className="muted small">Unknown</span>
              )}
            </td>
            <td>{r.confidence !== null ? <Meter value={r.confidence} tone={confidenceTone(r.confidence)} tip={`${r.confidence}% sure`} /> : <Meter value={r.knowledge} tip={`${r.knowledge}% known`} />}</td>
            <td className="num">{money(r.player.value)}</td>
            <td className="small">{r.player.contract_expires ? r.player.contract_expires.slice(0, 4) : "Free"}</td>
            {extra && <td onClick={(e) => e.stopPropagation()}>{extra(r)}</td>}
          </tr>
        ))}
      </tbody>
    </table>
  );
}

/** A plain list of players (search results, radar). */
export function PlainTable({ rows, onOpen, extra, compact }: { rows: ReportRow[]; onOpen: (id: Id) => void; extra?: (r: ReportRow) => ReactNode; compact?: boolean }) {
  if (rows.length === 0) return <Empty>Nobody fits.</Empty>;
  return (
    <table className="clickable sc-table">
      <thead>
        <tr>
          <th>Name</th>
          <th>Pos</th>
          <th className="num">Age</th>
          <th>Club</th>
          <th>Now</th>
          {!compact && <th>Potential</th>}
          {!compact && <th className="num">Ability</th>}
          <th className="num">Value</th>
          <th>Contract</th>
          {extra && <th></th>}
        </tr>
      </thead>
      <tbody>
        {rows.map((r) => (
          <tr key={r.player.id} onClick={() => onOpen(r.player.id)}>
            <td>
              <strong>{r.player.name}</strong>
            </td>
            <td>{r.player.position}</td>
            <td className="num">{r.player.age}</td>
            <td>{r.player.club_id ? <ClubLink id={r.player.club_id} name={r.player.club} /> : <span className="muted">Free agent</span>}</td>
            <td>
              <Stars half={r.current_stars} />
            </td>
            {!compact && <td>{r.player.potential ? <Stars half={r.potential_stars} /> : <span className="muted small">Unknown</span>}</td>}
            {!compact && <td className="num">{abilityText(r.player)}</td>}
            <td className="num">{money(r.player.value)}</td>
            <td className="small">{r.player.contract_expires ? r.player.contract_expires.slice(0, 7) : "Free"}</td>
            {extra && <td onClick={(e) => e.stopPropagation()}>{extra(r)}</td>}
          </tr>
        ))}
      </tbody>
    </table>
  );
}
