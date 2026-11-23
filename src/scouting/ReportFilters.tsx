import { useMemo, useState } from "react";
import { parseMoney } from "../screens/career/market";
import type { Rec, Row } from "./types";

const POSITIONS = ["GK", "RB", "CB", "LB", "DM", "CM", "AM", "RW", "LW", "ST"];
const RECS: [Rec, string][] = [
  ["sign", "Sign"],
  ["consider", "Consider"],
  ["monitor", "Monitor"],
  ["avoid", "Avoid"],
];

interface Filter {
  name: string;
  position: string;
  rec: string;
  scout: string;
  nation: string;
  club: string;
  maxAge: string;
  maxValue: string;
  contract: string;
  minPotential: string;
  unread: boolean;
  free: boolean;
}

const EMPTY: Filter = { name: "", position: "", rec: "", scout: "", nation: "", club: "", maxAge: "", maxValue: "", contract: "", minPotential: "", unread: false, free: false };

function months(iso: string | null, today: string): number {
  if (!iso) return 0;
  const [y, m] = iso.split("-").map(Number);
  const [ty, tm] = today.split("-").map(Number);
  return (y - ty) * 12 + (m - tm);
}

/**
 * Filters for Recruitment > Reports: who, where, verdict, scout, age, value,
 * contract, potential and unread. Columns sort by clicking their heading.
 */
export function useReportFilters(rows: Row[] | null, today: string) {
  const [f, setF] = useState<Filter>(EMPTY);
  const set = (p: Partial<Filter>) => setF({ ...f, ...p });
  const scouts = useMemo(() => [...new Set((rows ?? []).map((r) => r.by ?? r.scout).filter(Boolean))].sort(), [rows]);
  const nations = useMemo(() => [...new Set((rows ?? []).map((r) => r.nation).filter(Boolean))].sort(), [rows]);
  const shown = useMemo(() => {
    if (!rows) return null;
    const name = f.name.trim().toLowerCase();
    const club = f.club.trim().toLowerCase();
    const maxValue = parseMoney(f.maxValue);
    return rows.filter(
      (r) =>
        (!name || r.player.name.toLowerCase().includes(name)) &&
        (!club || r.player.club.toLowerCase().includes(club)) &&
        (!f.position || r.player.position === f.position) &&
        (!f.rec || r.rec === f.rec) &&
        (!f.scout || (r.by ?? r.scout) === f.scout) &&
        (!f.nation || r.nation === f.nation) &&
        (!f.maxAge || r.player.age <= Number(f.maxAge)) &&
        (maxValue === null || r.player.value <= maxValue) &&
        (!f.contract || (r.player.contract_expires !== null && months(r.player.contract_expires, today) <= Number(f.contract))) &&
        (!f.minPotential || r.potential_stars >= Number(f.minPotential)) &&
        (!f.unread || r.new) &&
        (!f.free || r.player.club_id === null),
    );
  }, [rows, f, today]);

  const bar = (
    <div className="filters row wrap">
      <input placeholder="Name" value={f.name} onChange={(e) => set({ name: e.target.value })} />
      <input className="short" placeholder="Club" value={f.club} onChange={(e) => set({ club: e.target.value })} />
      <select value={f.position} onChange={(e) => set({ position: e.target.value })}>
        <option value="">Any position</option>
        {POSITIONS.map((p) => (
          <option key={p}>{p}</option>
        ))}
      </select>
      <select value={f.rec} onChange={(e) => set({ rec: e.target.value })}>
        <option value="">Any verdict</option>
        {RECS.map(([k, n]) => (
          <option key={k} value={k}>
            {n}
          </option>
        ))}
      </select>
      <select value={f.scout} onChange={(e) => set({ scout: e.target.value })}>
        <option value="">Any scout</option>
        {scouts.map((s) => (
          <option key={s}>{s}</option>
        ))}
      </select>
      <select value={f.nation} onChange={(e) => set({ nation: e.target.value })}>
        <option value="">Any nationality</option>
        {nations.map((n) => (
          <option key={n}>{n}</option>
        ))}
      </select>
      <select value={f.maxAge} onChange={(e) => set({ maxAge: e.target.value })}>
        <option value="">Any age</option>
        {[19, 21, 23, 25, 28, 30, 33].map((a) => (
          <option key={a} value={a}>
            Up to {a}
          </option>
        ))}
      </select>
      <select value={f.minPotential} onChange={(e) => set({ minPotential: e.target.value })}>
        <option value="">Any potential</option>
        {[6, 7, 8, 9].map((s) => (
          <option key={s} value={s}>
            {s / 2}★ potential or more
          </option>
        ))}
      </select>
      <select value={f.contract} onChange={(e) => set({ contract: e.target.value })}>
        <option value="">Any contract</option>
        <option value="6">Ends within 6 months</option>
        <option value="12">Ends within a year</option>
      </select>
      <input className="short" placeholder="Max value" value={f.maxValue} onChange={(e) => set({ maxValue: e.target.value })} />
      <label className="check">
        <input type="checkbox" checked={f.unread} onChange={(e) => set({ unread: e.target.checked })} /> Unread only
      </label>
      <label className="check">
        <input type="checkbox" checked={f.free} onChange={(e) => set({ free: e.target.checked })} /> Free agents
      </label>
      <button className="secondary" onClick={() => setF(EMPTY)}>
        Clear
      </button>
      {rows && shown && (
        <span className="muted small">
          {shown.length} of {rows.length} reports
        </span>
      )}
    </div>
  );
  return { bar, shown };
}
