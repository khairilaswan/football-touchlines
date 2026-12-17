import { useEffect, useState } from "react";
import { api } from "../../api";
import { pagesApi } from "../../pages/api";
import type { Id, YouthTeamConfig } from "../../types";
import SquadPanel from "./SquadPanel";
import TacticsPanel from "./TacticsPanel";
import TrainingPanel from "./TrainingPanel";
import YouthTeamMatchHub from "./YouthTeamMatchHub";
import "./youthTeamHub.css";

export type YouthHubTab = "squad" | "tactics" | "training" | "fixtures";
export type YouthHubNavStyle = "inline" | "rail";

/**
 * Full team hub for U21 / Reserves (`team="reserve"`) and U18 Squad (`team="youth"`).
 * Uses a single non-portaled header bar (Option A: `navStyle="inline"`, default) or
 * slim left sub-nav rail (Option B: `navStyle="rail"`), with uniform Broadcast V4
 * delegation/mirror checkboxes and embedded underline sub-tabs inside each section.
 */
export default function YouthTeamHub({
  team,
  refresh,
  onPlayer,
  onManage,
  onChange,
  today,
  navStyle = "inline",
  initialTab = "squad",
}: {
  team: "reserve" | "youth";
  refresh: number;
  onPlayer: (id: Id) => void;
  onManage?: (id: Id) => void;
  onChange: () => void | Promise<void>;
  today?: string;
  navStyle?: YouthHubNavStyle;
  initialTab?: YouthHubTab;
}) {
  const [tab, setTab] = useState<YouthHubTab>(initialTab);
  const [cfg, setCfg] = useState<YouthTeamConfig | null>(null);
  const [tick, setTick] = useState(0);
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState<string | null>(null);

  const isU21 = team === "reserve";
  const pageKey = isU21 ? "u21" : "u18";
  const teamShort = isU21 ? "U21" : "U18";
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

  const sections: { key: YouthHubTab; label: string; tip: string }[] = [
    { key: "squad", label: "Squad", tip: "Full squad table, depth, fitness, stats and contracts" },
    { key: "tactics", label: "Tactics", tip: "Full tactical board, roles, instructions, set pieces, opposition and match plan" },
    { key: "training", label: "Training", tip: "Full weekly training schedule, individual focus, coaches and report" },
    {
      key: "fixtures",
      label: "Fixtures & Table",
      tip: isU21
        ? "U21 League table, upcoming fixtures, recent results, senior availability and staff"
        : "U18 League table, upcoming fixtures, recent results, scholarships, pro contracts and staff",
    },
  ];

  const renderCheckboxes = (vertical: boolean) =>
    cfg ? (
      <div className={vertical ? "yth-rail-checks" : "yth-checks"}>
        <label
          className={`yth-check ${busy ? "is-disabled" : ""}`}
          data-tip="Mirror your First Team formation & tactic (builds club-wide tactical familiarity). Untick to customize."
        >
          <input
            type="checkbox"
            checked={cfg.mirror_tactic}
            disabled={busy}
            onChange={() => toggle("toggle_team_mirror")}
          />
          <span>Mirror 1st team tactic</span>
        </label>
        <label
          className={`yth-check ${busy ? "is-disabled" : ""}`}
          data-tip={`Let your ${teamShort} coach manage matchday selection automatically, or untick to take direct control.`}
        >
          <input
            type="checkbox"
            checked={cfg.delegated}
            disabled={busy}
            onChange={() => toggle("toggle_delegate")}
          />
          <span>Delegate matches to coach</span>
        </label>
        <label
          className={`yth-check ${busy ? "is-disabled" : ""}`}
          data-tip="Attend the next league match from the touchline (boosts standout prospects and sends a touchline report)."
        >
          <input
            type="checkbox"
            checked={cfg.attend_next}
            disabled={busy}
            onChange={() => toggle("toggle_team_attend")}
          />
          <span>Attend next match</span>
        </label>
      </div>
    ) : null;

  return (
    <div className={`youth-team-hub ${navStyle === "rail" ? "is-rail" : "is-inline"}`}>
      {navStyle === "inline" && (
        <div className="yth-topbar">
          <div className="yth-topbar-left">
            <div className="yth-title-block">
              <h2 className="yth-title">{isU21 ? "U21 / Reserves" : "U18 Squad"}</h2>
              {cfg && <span className="yth-subtag">{cfg.formation}</span>}
            </div>
            <div className="yth-seg" role="tablist" aria-label={`${teamShort} team sections`}>
              {sections.map((s) => (
                <button
                  key={s.key}
                  type="button"
                  role="tab"
                  aria-selected={tab === s.key}
                  className={`yth-seg-btn ${tab === s.key ? "active" : ""}`}
                  onClick={() => setTab(s.key)}
                  data-tip={s.tip}
                >
                  {s.label}
                </button>
              ))}
            </div>
          </div>
          {renderCheckboxes(false)}
        </div>
      )}

      {note && (
        <div className="yth-note-bar" role="status">
          {note}
        </div>
      )}

      <div className="yth-body">
        {navStyle === "rail" && (
          <aside className="yth-rail" aria-label={`${teamShort} navigation`}>
            <div className="yth-rail-head">
              <h2 className="yth-title">{isU21 ? "U21 / Reserves" : "U18 Squad"}</h2>
              <span className="yth-subtag">{cfg ? `${cfg.formation} · ${cfg.delegated ? "Coach-led" : "Manager-led"}` : "Development squad"}</span>
            </div>

            <nav className="yth-rail-nav" role="tablist" aria-orientation="vertical" aria-label={`${teamShort} team sections`}>
              {sections.map((s) => (
                <button
                  key={s.key}
                  type="button"
                  role="tab"
                  aria-selected={tab === s.key}
                  className={`yth-rail-btn ${tab === s.key ? "active" : ""}`}
                  onClick={() => setTab(s.key)}
                  data-tip={s.tip}
                >
                  <span>{s.label}</span>
                </button>
              ))}
            </nav>

            {cfg && (
              <div className="yth-rail-section">
                <span className="yth-rail-sec-lbl">Control & Matchday</span>
                {renderCheckboxes(true)}
              </div>
            )}
          </aside>
        )}

        <div className="yth-workspace">
          {tab === "squad" && (
            <SquadPanel
              key={`sq-${team}`}
              team={team}
              refresh={effectiveRefresh}
              onPlayer={onPlayer}
              onManage={onManage}
              today={today}
              embedded
            />
          )}
          {tab === "tactics" && (
            <TacticsPanel
              key={`ta-${team}`}
              team={team}
              refresh={effectiveRefresh}
              onPlayer={onPlayer}
              embedded
              mirrorLocked={Boolean(cfg?.mirror_tactic)}
            />
          )}
          {tab === "training" && (
            <TrainingPanel
              key={`tr-${team}`}
              team={team}
              refresh={effectiveRefresh}
              onPlayer={onPlayer}
              embedded
            />
          )}
          {tab === "fixtures" && (
            <YouthTeamMatchHub
              key={`mh-${team}`}
              team={team}
              refresh={effectiveRefresh}
              attendNext={Boolean(cfg?.attend_next)}
              delegated={Boolean(cfg?.delegated)}
              busy={busy}
              onToggleAttend={() => toggle("toggle_team_attend")}
              onChange={onChange}
            />
          )}
        </div>
      </div>
    </div>
  );
}
