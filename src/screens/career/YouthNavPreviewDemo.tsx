import { useMemo, useState } from "react";
import type { Id } from "../../types";
import Tabs from "../../ui/Tabs";
import TacticsV4Screen from "./tactics/TacticsV4Screen";
import {
  V4_PREVIEW_CATALOGUE,
  V4_PREVIEW_KIT,
  V4_PREVIEW_SQUAD,
  applyPreviewTacticCommit,
  createInitialV4TacticsPreviewState,
} from "./tactics/v4TacticsPreviewFixture";
import YouthTeamMatchHub from "./YouthTeamMatchHub";
import type { YouthHubNavStyle, YouthHubTab } from "./YouthTeamHub";
import { SAMPLE_YOUTH_COMPS_HUB } from "./ft10PreviewData";
import "./youthTeamHub.css";

type TacticSubTab = "overview" | "fit" | "set_pieces" | "opposition" | "plan" | "lab" | "share";
type SquadSubTab = "overview" | "depth" | "fitness" | "stats" | "contracts";
type TrainingSubTab = "plan" | "squad" | "coaches" | "report";

/**
 * Interactive browser preview for comparing Option A (Inline Segmented Header + Underline Sub-tabs)
 * vs Option B (Slim Left Sub-nav Rail) on U21 / Reserves and U18 Squad screens, complete with
 * live Broadcast V4 checkboxes, fixed non-clipped TacticsV4Screen, and the new 2-column Match Hub.
 */
export default function YouthNavPreviewDemo({
  onPlayer,
  onOpenYouthComps,
}: {
  onPlayer: (id: Id) => void;
  onOpenYouthComps: () => void;
}) {
  const [navStyle, setNavStyle] = useState<YouthHubNavStyle>("inline");
  const [team, setTeam] = useState<"reserve" | "youth">("reserve");
  const [tab, setTab] = useState<YouthHubTab>("tactics");
  const [tacticSubTab, setTacticSubTab] = useState<TacticSubTab>("overview");
  const [squadSubTab, setSquadSubTab] = useState<SquadSubTab>("overview");
  const [trainingSubTab, setTrainingSubTab] = useState<TrainingSubTab>("plan");

  // Interactive Broadcast V4 checkboxes
  const [mirrorTactic, setMirrorTactic] = useState(false);
  const [delegated, setDelegated] = useState(true);
  const [attendNext, setAttendNext] = useState(false);

  const [tacticsState, setTacticsState] = useState(() => createInitialV4TacticsPreviewState());

  const isU21 = team === "reserve";
  const teamShort = isU21 ? "U21" : "U18";

  const sections: { key: YouthHubTab; label: string }[] = useMemo(
    () => [
      { key: "squad", label: "Squad" },
      { key: "tactics", label: "Tactics" },
      { key: "training", label: "Training" },
      { key: "fixtures", label: "Fixtures & Table" },
    ],
    [],
  );

  const renderCheckboxes = (vertical: boolean) => (
    <div className={vertical ? "yth-rail-checks" : "yth-checks"}>
      <label className="yth-check" data-tip="Mirror First Team formation & instructions">
        <input
          type="checkbox"
          checked={mirrorTactic}
          onChange={(e) => setMirrorTactic(e.target.checked)}
        />
        <span>Mirror 1st team tactic</span>
      </label>
      <label className="yth-check" data-tip={`Let your ${teamShort} coach handle matchday selection`}>
        <input
          type="checkbox"
          checked={delegated}
          onChange={(e) => setDelegated(e.target.checked)}
        />
        <span>Delegate matches to coach</span>
      </label>
      <label className="yth-check" data-tip={`Attend the next ${teamShort} match from the touchline`}>
        <input
          type="checkbox"
          checked={attendNext}
          onChange={(e) => setAttendNext(e.target.checked)}
        />
        <span>Attend next match</span>
      </label>
    </div>
  );

  return (
    <div className={`youth-team-hub ${navStyle === "rail" ? "is-rail" : "is-inline"}`}>
      {/* Live Option A vs Option B Comparison Switcher */}
      <div className="yth-preview-banner" role="region" aria-label="Navigation layout preview switcher">
        <div className="yth-preview-banner-info">
          <strong>U21 / U18 Multi-Tier Navigation Preview</strong>
          <span>
            {navStyle === "inline"
              ? "Option A: Compact inline header bar + lightweight underline sub-tabs (full width for Tactics & tables)."
              : "Option B: Slim 186px left sub-nav rail with stacked sections and grouped Control & Matchday checkboxes."}
          </span>
        </div>

        <div className="yth-preview-controls">
          <div className="yth-seg" role="group" aria-label="Choose navigation option">
            <button
              type="button"
              className={`yth-seg-btn ${navStyle === "inline" ? "active" : ""}`}
              onClick={() => setNavStyle("inline")}
            >
              Option A: Inline Header
            </button>
            <button
              type="button"
              className={`yth-seg-btn ${navStyle === "rail" ? "active" : ""}`}
              onClick={() => setNavStyle("rail")}
            >
              Option B: Left Sub-nav Rail
            </button>
          </div>

          <div className="yth-seg" role="group" aria-label="Switch youth squad">
            <button
              type="button"
              className={`yth-seg-btn ${isU21 ? "active" : ""}`}
              onClick={() => setTeam("reserve")}
            >
              U21 / Reserves
            </button>
            <button
              type="button"
              className={`yth-seg-btn ${!isU21 ? "active" : ""}`}
              onClick={() => setTeam("youth")}
            >
              U18 Squad
            </button>
          </div>
        </div>
      </div>

      {/* OPTION A: Single-line Inline Header Bar */}
      {navStyle === "inline" && (
        <div className="yth-topbar">
          <div className="yth-topbar-left">
            <div className="yth-title-block">
              <h2 className="yth-title">{isU21 ? "U21 / Reserves" : "U18 Squad"}</h2>
              <span className="yth-subtag">{tacticsState.view.tactic.formation}</span>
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
                >
                  {s.label}
                </button>
              ))}
            </div>
          </div>
          {renderCheckboxes(false)}
        </div>
      )}

      <div className="yth-body">
        {/* OPTION B: Slim Left Sub-nav Rail */}
        {navStyle === "rail" && (
          <aside className="yth-rail" aria-label={`${teamShort} navigation`}>
            <div className="yth-rail-head">
              <h2 className="yth-title">{isU21 ? "U21 / Reserves" : "U18 Squad"}</h2>
              <span className="yth-subtag">
                {tacticsState.view.tactic.formation} · {delegated ? "Coach-led" : "Manager-led"}
              </span>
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
                >
                  <span>{s.label}</span>
                </button>
              ))}
            </nav>

            <div className="yth-rail-section">
              <span className="yth-rail-sec-lbl">Control & Matchday</span>
              {renderCheckboxes(true)}
            </div>
          </aside>
        )}

        {/* MAIN WORKSPACE */}
        <div className="yth-workspace">
          {tab === "tactics" && (
            <>
              <Tabs<TacticSubTab>
                variant="underline"
                value={tacticSubTab}
                onChange={setTacticSubTab}
                tabs={[
                  ["overview", "Shape & Instructions"],
                  ["fit", "Roles & Fit", 2],
                  ["set_pieces", "Set Pieces"],
                  ["opposition", "Opposition"],
                  ["plan", "Match Plan", 4],
                  ["lab", "Analysis"],
                  ["share", "Share & Workshop"],
                ]}
              />

              {mirrorTactic && (
                <div className="yth-mirror-lock" role="status">
                  <span>
                    <strong>Mirroring First Team tactic ({tacticsState.view.tactic.formation})</strong> — tactical shape & instructions follow your senior setup. Untick <em>Mirror 1st team tactic</em> to customize.
                  </span>
                </div>
              )}

              {tacticSubTab === "overview" ? (
                <TacticsV4Screen
                  view={tacticsState.view}
                  catalogue={V4_PREVIEW_CATALOGUE}
                  squad={V4_PREVIEW_SQUAD}
                  lineup={tacticsState.view.lineup}
                  bench={tacticsState.view.bench}
                  kit={V4_PREVIEW_KIT}
                  disabled={mirrorTactic}
                  editable={!mirrorTactic}
                  nextFixtureLabel={isU21 ? "vs Burnley U21 (4-4-1-1)" : "vs Arsenal U18 (4-3-3)"}
                  onPlayer={onPlayer}
                  onCommit={(next) => setTacticsState((cur) => applyPreviewTacticCommit(cur, next))}
                  onSetInstructions={(nextInstr) =>
                    setTacticsState((cur) =>
                      applyPreviewTacticCommit(cur, { ...cur.view.tactic, instructions: nextInstr, style: null }),
                    )
                  }
                  onApplyStyle={(styleName) => {
                    const found = V4_PREVIEW_CATALOGUE.styles.find((s) => s.name === styleName);
                    if (!found) return;
                    setTacticsState((cur) =>
                      applyPreviewTacticCommit(cur, {
                        ...cur.view.tactic,
                        formation: found.tactic.formation,
                        instructions: found.tactic.instructions,
                        plans: found.tactic.plans,
                        style: found.name,
                        shape: [],
                        oop_shape: [],
                      }),
                    );
                  }}
                  onSetSlot={(slotIdx, playerId) => {
                    setTacticsState((cur) => {
                      const nextLineup = [...cur.view.lineup];
                      const prevInSlot = nextLineup[slotIdx] ?? null;
                      if (playerId !== null) {
                        const existingXi = nextLineup.indexOf(playerId);
                        if (existingXi >= 0 && existingXi !== slotIdx) nextLineup[existingXi] = prevInSlot;
                      }
                      nextLineup[slotIdx] = playerId;
                      return applyPreviewTacticCommit(cur, { ...cur.view.tactic, auto_select: false, lineup: nextLineup });
                    });
                  }}
                  onSwapSlots={(slotA, slotB) => {
                    setTacticsState((cur) => {
                      const nextLineup = [...cur.view.lineup];
                      const tmp = nextLineup[slotA] ?? null;
                      nextLineup[slotA] = nextLineup[slotB] ?? null;
                      nextLineup[slotB] = tmp;
                      return applyPreviewTacticCommit(cur, { ...cur.view.tactic, auto_select: false, lineup: nextLineup });
                    });
                  }}
                  onMoveSlot={(targetPhase, slotIndex, x, y) => {
                    setTacticsState((cur) => {
                      const baseSlots = targetPhase === "ip" ? [...cur.view.slots] : [...cur.view.oop_slots];
                      if (!baseSlots[slotIndex]) return cur;
                      baseSlots[slotIndex] = { ...baseSlots[slotIndex], x, y };
                      return applyPreviewTacticCommit(
                        cur,
                        targetPhase === "ip"
                          ? { ...cur.view.tactic, shape: baseSlots }
                          : { ...cur.view.tactic, oop_shape: baseSlots },
                      );
                    });
                  }}
                  onAssignToEmptySpot={() => {}}
                  onSetBench={() => {}}
                  onSetPlan={(slotIndex, plan) => {
                    setTacticsState((cur) => {
                      const nextPlans = [...cur.view.tactic.plans];
                      nextPlans[slotIndex] = plan;
                      return applyPreviewTacticCommit(cur, { ...cur.view.tactic, plans: nextPlans });
                    });
                  }}
                  onLoadSaved={() => {}}
                  onSaveNamed={() => {}}
                  onDeleteSaved={() => {}}
                  onOpenAnalysis={() => setTacticSubTab("lab")}
                />
              ) : (
                <div className="ymh-card" style={{ padding: 18 }}>
                  <h3 className="ymh-card-title" style={{ marginBottom: 6 }}>
                    {teamShort} Tactics · {tacticSubTab.replace("_", " ")}
                  </h3>
                  <p className="muted small" style={{ margin: 0 }}>
                    Embedded underline sub-tab view inside {navStyle === "inline" ? "Option A (Inline Header)" : "Option B (Left Sub-nav Rail)"} — zero overlapping header bars.
                  </p>
                </div>
              )}
            </>
          )}

          {tab === "fixtures" && (
            <YouthTeamMatchHub
              team={team}
              refresh={0}
              attendNext={attendNext}
              delegated={delegated}
              onToggleAttend={() => setAttendNext((v) => !v)}
              onChange={() => {}}
              onOpenComps={onOpenYouthComps}
              initialHubData={SAMPLE_YOUTH_COMPS_HUB}
            />
          )}

          {tab === "squad" && (
            <>
              <Tabs<SquadSubTab>
                variant="underline"
                value={squadSubTab}
                onChange={setSquadSubTab}
                tabs={[
                  ["overview", "Overview"],
                  ["depth", "Depth chart"],
                  ["fitness", "Fitness & status", 1],
                  ["stats", "Season stats"],
                  ["contracts", "Contracts"],
                ]}
              />
              <div className="ymh-card" style={{ padding: 16 }}>
                <div className="ymh-card-head" style={{ padding: "0 0 10px", marginBottom: 10 }}>
                  <div>
                    <h3 className="ymh-card-title">{isU21 ? "U21 / Reserves Squad" : "U18 Squad"} · {squadSubTab}</h3>
                    <span className="ymh-card-meta">18 players · Avg age {isU21 ? "19.8" : "17.1"} · 1 injured</span>
                  </div>
                </div>
                <div className="ymh-list">
                  {V4_PREVIEW_SQUAD.slice(0, 8).map((p) => (
                    <div key={p.id} className="ymh-perf-row">
                      <span className="ymh-perf-name">
                        <button type="button" className="link inline" onClick={() => onPlayer(p.id)}>
                          {p.name}
                        </button>
                      </span>
                      <span className="ymh-perf-pos">{p.position}</span>
                      <span className="ymh-perf-num">Age {Math.min(p.age, isU21 ? 20 : 18)}</span>
                      <span className="ymh-perf-rat">{p.ability}</span>
                    </div>
                  ))}
                </div>
              </div>
            </>
          )}

          {tab === "training" && (
            <>
              <Tabs<TrainingSubTab>
                variant="underline"
                value={trainingSubTab}
                onChange={setTrainingSubTab}
                tabs={[
                  ["plan", "Season calendar"],
                  ["squad", "Players"],
                  ["coaches", "Coaches"],
                  ["report", "Reports"],
                ]}
              />
              <div className="ymh-card" style={{ padding: 18 }}>
                <h3 className="ymh-card-title" style={{ marginBottom: 6 }}>
                  {teamShort} Weekly Training · {trainingSubTab}
                </h3>
                <p className="muted small" style={{ margin: 0 }}>
                  {delegated
                    ? `Managed by your ${teamShort} Head Coach. Untick "Delegate matches to coach" to take direct control.`
                    : `Direct manager control active for ${teamShort} weekly sessions and individual focuses.`}
                </p>
              </div>
            </>
          )}
        </div>
      </div>
    </div>
  );
}
