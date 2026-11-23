// Value against ability for a list of players (the transfer search): who
// is a bargain for his level and who is priced high. Drawn with the
// Analytics chart kit from the rows the search already returned.
import { useState } from "react";
import { PanelCard } from "../analytics/AnalyticsScreen";
import type { Panel, Point } from "../analytics/types";
import type { MarketPlayer } from "../types";
import { money } from "../api";
import "../analytics/analytics.css";

const median = (v: number[]) => {
  if (v.length === 0) return 0;
  const s = [...v].sort((a, b) => a - b);
  return s[Math.floor(s.length / 2)];
};

export function valuePanel(players: MarketPlayer[]): Panel {
  const points: Point[] = players.map((p) => {
    const ability = (p.ability_lo + p.ability_hi) / 2;
    const known = p.ability_lo === p.ability_hi;
    return {
      x: Math.round(ability * 10) / 10,
      y: Math.round((p.value / 1e6) * 100) / 100,
      size: Math.max(0, Math.min(1, (30 - p.age) / 12)),
      label: p.name,
      colour: p.shortlisted ? "accent" : p.listed ? "good" : "us",
      detail: `${p.position}, ${p.age} · ${p.club || "Free agent"} · ability ${known ? p.ability_lo : `${p.ability_lo}–${p.ability_hi} (scouted range)`} · ${money(p.value)}${p.wage ? ` · ${money(p.wage)}/wk` : ""}${p.shortlisted ? " · on your shortlist" : ""}${p.listed ? " · transfer listed" : ""}`,
      player: p.id,
    };
  });
  return {
    key: "value_vs_ability",
    title: "Value against ability",
    sub: `${players.length} players from this search. Further right is better, higher costs more; bigger circles are younger. Your shortlist is in the accent colour, listed players in green. Unscouted abilities sit at the middle of their range. Click a player to open him.`,
    size: "xl",
    chart: {
      type: "scatter",
      x_label: "Ability",
      y_label: "Value (£m)",
      points,
      x_ref: median(points.map((p) => p.x)),
      y_ref: median(points.map((p) => p.y)),
      quadrants: ["Pricey for his level", "Proven and pricey", "Cheap, lower level", "Bargains"],
    },
  };
}

export default function ValueScatter({ players, onPlayer }: { players: MarketPlayer[]; onPlayer: (id: number) => void }) {
  return (
    <div className="an an-embed">
      <div className="an-grid">
        <PanelCard p={valuePanel(players)} onPlayer={onPlayer} />
      </div>
    </div>
  );
}

/** A List / Value chart switch over a list of players. */
export function ListOrValueChart({ players, onPlayer, list }: { players: MarketPlayer[]; onPlayer: (id: number) => void; list: React.ReactNode }) {
  const [chart, setChart] = useState(false);
  return (
    <>
      <div className="tabs small" role="tablist">
        <button role="tab" aria-selected={!chart} className={!chart ? "active" : ""} onClick={() => setChart(false)}>
          List
        </button>
        <button role="tab" aria-selected={chart} className={chart ? "active" : ""} onClick={() => setChart(true)} data-tip="Value against ability for everyone in this list: spot the bargains">
          Value chart
        </button>
      </div>
      {chart ? <ValueScatter players={players} onPlayer={onPlayer} /> : list}
    </>
  );
}
