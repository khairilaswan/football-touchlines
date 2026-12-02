import { useEffect, useState } from "react";
import { api } from "../../api";
import { pagesApi } from "../../pages/api";
import type { Id, YouthTeamConfig } from "../../types";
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
  const [cfg, setCfg] = useState<YouthTeamConfig | null>(null);
  const [tick, setTick] = useState(0);
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState<string | null>(null);

  const isU21 = team === "reserve";
  const pageKey = isU21 ? "u21" : "u18";
  const effectiveRefresh = refresh + tick;

  useEffect(() => {
    let live = true;
    api
      .youthTeamConfig(team)
      .then((c) => live && setCfg(c))
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [team, effectiveRefresh]);

  async function toggle(command: string) {
    setBusy(true);
    setNote(null);
    try {
      const res = await pagesApi.act(pageKey, command, { team: pageKey });
      if (res.message) setNote(res.message);
      setTick((n) => n + 1);
      await onChange();
    } catch (e) {
      setNote(String(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="youth-team-hub">
      <div className="page-head spread" style={{ marginBottom: 8, alignItems: "flex-start", gap: 12, flexWrap: "wrap" }}>
        <div>
          <h2 className="screen-title">{isU21 ? "U21 / Reserves" : "U18 Squad"}</h2>
          <p className="muted small">
            {isU21
              ? "Full U21 / Reserves management: squad, tactics, weekly training, senior availability and divisional league campaign."
              : "Full Under-18 management: squad, tactics, weekly training, scholarships, pro contracts and divisional U18 League."}
          </p>
          {note && (
            <p className="small muted" style={{ marginTop: 4 }}>
              {note}
            </p>
          )}
        </div>
        {cfg && (
          <div className="row tight" style={{ flexWrap: "wrap" }}>
            <button
              type="button"
              className={`small ${cfg.mirror_tactic ? "primary" : "secondary"}`}
              disabled={busy}
              onClick={() => toggle("toggle_team_mirror")}
              data-tip="Mirror your First Team formation & tactic (builds club-wide tactical familiarity). Turning ON resets any custom shape."
            >
              {cfg.mirror_tactic ? "Mirroring 1st Team ✓" : "Mirror 1st Team: OFF"}
            </button>
            <button
              type="button"
              className={`small ${cfg.delegated ? "primary" : "secondary"}`}
              disabled={busy}
              onClick={() => toggle("toggle_delegate")}
              data-tip="Let your U21/U18 coach manage matchday selection automatically, or take direct control."
            >
              {cfg.delegated ? "Coach Delegated ✓" : "Manager Control"}
            </button>
            <button
              type="button"
              className={`small ${cfg.attend_next ? "primary" : "secondary"}`}
              disabled={busy}
              onClick={() => toggle("toggle_team_attend")}
              data-tip="Attend the next league match from the touchline (boosts standout players and sends a touchline report)."
            >
              {cfg.attend_next ? "Attending Next Match ✓" : "Attend Next Match"}
            </button>
          </div>
        )}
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

      {tab === "squad" && (
        <SquadPanel key={`sq-${team}`} team={team} refresh={effectiveRefresh} onPlayer={onPlayer} onManage={onManage} today={today} />
      )}
      {tab === "tactics" && <TacticsPanel key={`ta-${team}`} team={team} refresh={effectiveRefresh} onPlayer={onPlayer} />}
      {tab === "training" && <TrainingPanel key={`tr-${team}`} team={team} refresh={effectiveRefresh} onPlayer={onPlayer} />}
      {tab === "fixtures" && <PagePanel key={`pg-${pageKey}`} pageKey={pageKey} refresh={effectiveRefresh} onChange={onChange} />}
    </div>
  );
}
