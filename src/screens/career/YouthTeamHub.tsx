import { useState } from "react";
import type { Id } from "../../types";
import Tabs from "../../ui/Tabs";
import PagePanel from "../../pages/PagePanel";
import SquadPanel from "./SquadPanel";
import TacticsPanel from "./TacticsPanel";
import TrainingPanel from "./TrainingPanel";

type HubTab = "squad" | "tactics" | "training" | "fixtures";

/**
 * Full team hub for U21 / Reserves (`team="reserve"`) and U18 Squad (`team="youth"`).
 * Reuses the exact First Team Squad, Tactics (every tab), and Training (every tab)
 * components alongside divisional Fixtures & Table, Squad Movement/Contracts, and Staff.
 */
export default function YouthTeamHub({
  team,
  refresh,
  onPlayer,
  onManage,
  onChange,
  today,
}: {
  team: "reserve" | "youth";
  refresh: number;
  onPlayer: (id: Id) => void;
  onManage?: (id: Id) => void;
  onChange: () => void | Promise<void>;
  today?: string;
}) {
  const [tab, setTab] = useState<HubTab>("squad");
  const isU21 = team === "reserve";
  const pageKey = isU21 ? "u21" : "u18";

  return (
    <div className="youth-team-hub">
      <div className="page-head" style={{ marginBottom: 8 }}>
        <div>
          <h2 className="screen-title">{isU21 ? "U21 / Reserves" : "U18 Squad"}</h2>
          <p className="muted small">
            {isU21
              ? "Full U21 / Reserves management: squad, tactics, weekly training, senior availability and divisional league campaign."
              : "Full Under-18 management: squad, tactics, weekly training, scholarships, pro contracts and divisional U18 League."}
          </p>
        </div>
      </div>

      <Tabs<HubTab>
        header
        value={tab}
        onChange={setTab}
        tabs={[
          ["squad", "Squad", undefined, "Full squad table, depth, fitness, stats and contracts"],
          ["tactics", "Tactics", undefined, "Full tactical board, roles, instructions, set pieces, opposition and match plan"],
          ["training", "Training", undefined, "Full weekly training schedule, individual focus, coaches and report"],
          [
            "fixtures",
            isU21 ? "Fixtures, Table & Availability" : "Fixtures, Table & Contracts",
            undefined,
            isU21
              ? "U21 League table, upcoming fixtures, recent results, senior availability and staff"
              : "U18 League table, upcoming fixtures, recent results, scholarships, pro contracts and staff",
          ],
        ]}
      />

      {tab === "squad" && <SquadPanel key={`sq-${team}`} team={team} refresh={refresh} onPlayer={onPlayer} onManage={onManage} today={today} />}
      {tab === "tactics" && <TacticsPanel key={`ta-${team}`} team={team} refresh={refresh} onPlayer={onPlayer} />}
      {tab === "training" && <TrainingPanel key={`tr-${team}`} team={team} refresh={refresh} onPlayer={onPlayer} />}
      {tab === "fixtures" && <PagePanel key={`pg-${pageKey}`} pageKey={pageKey} refresh={refresh} onChange={onChange} />}
    </div>
  );
}
