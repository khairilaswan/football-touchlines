// Match Lab venue, kick-off time, stadium, crowd, and visual atmosphere controls.
// Works both as a compact inline bar above the pitch (with an expandable drawer)
// and as a full section inside Conditions and engine.
import { useEffect, useState } from "react";
import { api, inDesktop } from "../../api";
import type { Bowl } from "../../facilities/estate/stadium";
import type { StadiumPackInfo } from "../../types";
import {
  AtmosphereLevel,
  clampInt,
  computeCrowdCounts,
  DATE_PRESETS,
  defaultLabScene,
  fillPctFromAttendance,
  FloodlightMode,
  formatKickoffTime,
  KICKOFF_PRESETS,
  type LabClubVenue,
  LabSceneSettings,
  PitchSurface,
  PLACE_PRESETS,
  resolveStadiumSpec,
  STADIUM_PRESETS,
} from "./labScene";
import type { Weather } from "./labTypes";

const ATMOSPHERES: [AtmosphereLevel, string][] = [
  ["quiet", "Quiet"],
  ["normal", "Normal"],
  ["electric", "Electric"],
  ["cauldron", "Cauldron"],
];

const SURFACES: [PitchSurface, string][] = [
  ["grass", "Grass"],
  ["hybrid", "Hybrid"],
  ["artificial", "Artificial"],
];

const WEATHER_OPTIONS: [Weather | "match", string][] = [
  ["match", "Use match condition"],
  ["clear", "Clear"],
  ["overcast", "Overcast"],
  ["rain", "Rain"],
  ["wind", "Wind"],
  ["hot", "Hot"],
  ["snow", "Snow"],
];

const BOWL_STYLES: [Bowl["style"], string][] = [
  ["heritage", "Heritage"],
  ["contemporary", "Contemporary"],
  ["arena", "Arena"],
];

export default function SceneBar({
  scene,
  onChange,
  compact = true,
  today,
  clubVenue,
}: {
  scene: LabSceneSettings;
  onChange: (next: LabSceneSettings) => void;
  /** Compact inline bar for Watch / Replay; false renders expanded form for SetupDrawer. */
  compact?: boolean;
  today?: string;
  /** Home club's real ground (from the open world/career), offered as "Home club's ground". */
  clubVenue?: LabClubVenue | null;
}) {
  const [expanded, setExpanded] = useState(!compact);
  const [packs, setPacks] = useState<StadiumPackInfo[]>([]);

  useEffect(() => {
    if (!inDesktop) return;
    api
      .listStadiumPacks()
      .then((list) => setPacks(list.filter((p) => p.enabled && p.slugs.length > 0)))
      .catch(() => setPacks([]));
  }, []);

  const patch = (p: Partial<LabSceneSettings>) => onChange({ ...scene, ...p });
  const resolved = resolveStadiumSpec(scene, clubVenue);
  const crowd = computeCrowdCounts(resolved.capacity, scene.crowdFillPct, scene.awaySharePct);

  const stadiumValue =
    scene.stadiumKind === "club" && clubVenue
      ? "club"
      : scene.stadiumKind === "preset" || scene.stadiumKind === "club"
        ? `preset:${scene.stadiumPresetId}`
        : scene.stadiumKind === "pack"
          ? `pack:${scene.stadiumAsset}`
          : "custom";

  const onStadiumSelect = (val: string) => {
    if (val === "club" && clubVenue) {
      patch({
        stadiumKind: "club",
        stadiumName: clubVenue.name,
        capacity: clubVenue.capacity,
        coveredPct: clubVenue.coveredPct,
      });
    } else if (val.startsWith("preset:")) {
      const id = val.slice("preset:".length);
      const found = STADIUM_PRESETS.find((p) => p.id === id) ?? STADIUM_PRESETS[3];
      patch({
        stadiumKind: "preset",
        stadiumPresetId: found.id,
        stadiumName: found.label.replace(/\s*\([^)]*\)$/, ""),
        capacity: found.capacity,
        coveredPct: found.coveredPct,
        bowlStyle: found.style,
      });
    } else if (val.startsWith("pack:")) {
      const slug = val.slice("pack:".length);
      const label = slug
        .split("-")
        .map((w) => (w ? w[0].toUpperCase() + w.slice(1) : ""))
        .join(" ");
      patch({
        stadiumKind: "pack",
        stadiumAsset: slug,
        stadiumName: label,
      });
    } else {
      patch({
        stadiumKind: "custom",
        stadiumName: scene.stadiumName || "Match Lab Ground",
      });
    }
  };

  const timeInputValue = formatKickoffTime(scene.kickoff);

  return (
    <div className={compact ? "lab-scene-bar" : "lab-scene-full"} role="region" aria-label="Venue, time and crowd settings">
      <div className="lab-scene-primary">
        <div className="lab-scene-group">
          <label className="lab-inline" htmlFor={compact ? "lab-kickoff-compact" : "lab-kickoff-full"}>
            <span>Kick-off</span>
            <input
              id={compact ? "lab-kickoff-compact" : "lab-kickoff-full"}
              type="time"
              className="lab-time-input"
              value={timeInputValue}
              onChange={(e) => {
                const [hh, mm] = e.target.value.split(":").map(Number);
                if (Number.isFinite(hh) && Number.isFinite(mm)) {
                  patch({ kickoff: clampInt(hh * 60 + mm, 0, 1439) });
                }
              }}
            />
          </label>
          <div className="ds-segment lab-scene-seg" role="group" aria-label="Kick-off time presets">
            {KICKOFF_PRESETS.map((k) => (
              <button
                key={k.label}
                type="button"
                className={scene.kickoff === k.minutes ? "active" : ""}
                onClick={() => patch({ kickoff: k.minutes })}
              >
                {k.label}
              </button>
            ))}
          </div>
        </div>

        <label className="lab-inline">
          <span>Stadium</span>
          <select
            aria-label="Stadium"
            value={stadiumValue}
            onChange={(e) => onStadiumSelect(e.target.value)}
            className="lab-stadium-select"
          >
            {clubVenue && (
              <optgroup label="Home club's ground">
                <option value="club">
                  Club: {clubVenue.name} ({clubVenue.capacity.toLocaleString()})
                </option>
              </optgroup>
            )}
            <optgroup label="Procedural grounds">
              {STADIUM_PRESETS.map((p) => (
                <option key={p.id} value={`preset:${p.id}`}>
                  {p.label}
                </option>
              ))}
            </optgroup>
            {packs.length > 0 &&
              packs.map((pack) => (
                <optgroup key={pack.id} label={`3D Pack · ${pack.name}`}>
                  {pack.slugs.map((slug) => (
                    <option key={slug} value={`pack:${slug}`}>
                      {slug
                        .split("-")
                        .map((w) => (w ? w[0].toUpperCase() + w.slice(1) : ""))
                        .join(" ")}
                    </option>
                  ))}
                </optgroup>
              ))}
            <optgroup label="Custom">
              <option value="custom">Custom stadium…</option>
            </optgroup>
          </select>
        </label>

        <div className="lab-scene-group lab-crowd-group">
          <label className="lab-inline" htmlFor={compact ? "lab-crowd-num-compact" : "lab-crowd-num-full"}>
            <span>Crowd</span>
            <input
              id={compact ? "lab-crowd-num-compact" : "lab-crowd-num-full"}
              type="number"
              min={0}
              max={resolved.capacity}
              step={Math.max(100, Math.round(resolved.capacity / 50))}
              value={crowd.attendance}
              aria-label="Crowd attendance"
              className="lab-crowd-number"
              onChange={(e) => {
                const n = Number(e.target.value);
                if (Number.isFinite(n)) {
                  patch({ crowdFillPct: fillPctFromAttendance(n, resolved.capacity) });
                }
              }}
            />
          </label>
          <input
            type="range"
            min={0}
            max={100}
            value={scene.crowdFillPct}
            aria-label="Crowd fill percentage"
            className="lab-crowd-range"
            onChange={(e) => patch({ crowdFillPct: clampInt(Number(e.target.value), 0, 100) })}
          />
          <span className="lab-crowd-pct muted small">
            {scene.crowdFillPct}% / {resolved.capacity.toLocaleString()}
          </span>
        </div>

        {compact && (
          <button
            type="button"
            className={`secondary small lab-scene-toggle${expanded ? " active" : ""}`}
            aria-expanded={expanded}
            onClick={() => setExpanded((v) => !v)}
          >
            {expanded ? "Hide scene options" : "More scene options"}
          </button>
        )}
      </div>

      {expanded && (
        <div className="lab-scene-extra">
          <div className="lab-scene-grid">
            <div className="lab-scene-col">
              <h4>Sky & lighting</h4>
              <div className="lab-row wrap">
                <label className="lab-inline">
                  <span>Date</span>
                  <input
                    type="date"
                    value={scene.date}
                    onChange={(e) => e.target.value && patch({ date: e.target.value })}
                  />
                </label>
                <div className="ds-segment lab-scene-seg">
                  {DATE_PRESETS.map((d) => (
                    <button
                      key={d.date}
                      type="button"
                      className={scene.date === d.date ? "active" : ""}
                      onClick={() => patch({ date: d.date })}
                    >
                      {d.label.split(" ")[0]}
                    </button>
                  ))}
                </div>
              </div>
              <div className="lab-row wrap">
                <label className="lab-inline">
                  <span>Location</span>
                  <select value={scene.placeId} onChange={(e) => patch({ placeId: e.target.value })}>
                    {PLACE_PRESETS.map((p) => (
                      <option key={p.id} value={p.id}>
                        {p.label}
                      </option>
                    ))}
                  </select>
                </label>
                <label className="lab-inline">
                  <span>Floodlights</span>
                  <select
                    value={scene.floodlights}
                    onChange={(e) => patch({ floodlights: e.target.value as FloodlightMode })}
                  >
                    <option value="auto">Auto (sun & cloud)</option>
                    <option value="on">Force on</option>
                    <option value="off">Force off</option>
                  </select>
                </label>
              </div>
            </div>

            <div className="lab-scene-col">
              <h4>Crowd & atmosphere</h4>
              <div className="lab-row wrap">
                <div className="ds-segment lab-scene-seg" role="group" aria-label="Crowd fill presets">
                  {[
                    [0, "Empty (0%)"],
                    [35, "Sparse"],
                    [75, "Busy"],
                    [100, "Sellout"],
                  ].map(([pct, label]) => (
                    <button
                      key={String(pct)}
                      type="button"
                      className={scene.crowdFillPct === pct ? "active" : ""}
                      onClick={() => patch({ crowdFillPct: Number(pct) })}
                    >
                      {label}
                    </button>
                  ))}
                </div>
              </div>
              <div className="lab-row wrap">
                <label className="lab-inline">
                  <span>Away fans</span>
                  <input
                    type="range"
                    min={0}
                    max={50}
                    value={scene.awaySharePct}
                    onChange={(e) => patch({ awaySharePct: clampInt(Number(e.target.value), 0, 50) })}
                    style={{ width: 88 }}
                  />
                  <span className="lab-num">{scene.awaySharePct}% ({crowd.awayAttendance.toLocaleString()})</span>
                </label>
                <label className="lab-inline">
                  <span>Atmosphere</span>
                  <select
                    value={scene.atmosphere}
                    onChange={(e) => patch({ atmosphere: e.target.value as AtmosphereLevel })}
                  >
                    {ATMOSPHERES.map(([id, label]) => (
                      <option key={id} value={id}>
                        {label}
                      </option>
                    ))}
                  </select>
                </label>
                <label className="lab-check">
                  <input type="checkbox" checked={scene.derby} onChange={(e) => patch({ derby: e.target.checked })} />
                  Derby
                </label>
              </div>
            </div>

            <div className="lab-scene-col">
              <h4>Pitch, stadium & visuals</h4>
              <div className="lab-row wrap">
                <label className="lab-inline">
                  <span>Surface</span>
                  <select value={scene.surface} onChange={(e) => patch({ surface: e.target.value as PitchSurface })}>
                    {SURFACES.map(([id, label]) => (
                      <option key={id} value={id}>
                        {label}
                      </option>
                    ))}
                  </select>
                </label>
                <label className="lab-inline" title="Hot-swap visual weather on the 3D scene without restarting the match">
                  <span>3D weather</span>
                  <select
                    value={scene.weatherOverride}
                    onChange={(e) => patch({ weatherOverride: e.target.value as Weather | "match" })}
                  >
                    {WEATHER_OPTIONS.map(([id, label]) => (
                      <option key={id} value={id}>
                        {label}
                      </option>
                    ))}
                  </select>
                </label>
              </div>
              {scene.stadiumKind === "custom" && (
                <div className="lab-row wrap">
                  <label className="lab-inline">
                    <span>Name</span>
                    <input
                      value={scene.stadiumName}
                      onChange={(e) => patch({ stadiumName: e.target.value })}
                      style={{ width: 130 }}
                    />
                  </label>
                  <label className="lab-inline">
                    <span>Capacity</span>
                    <input
                      type="number"
                      min={500}
                      max={110000}
                      step={500}
                      value={scene.capacity}
                      onChange={(e) => patch({ capacity: clampInt(Number(e.target.value), 500, 110000) })}
                      style={{ width: 82 }}
                    />
                  </label>
                  <label className="lab-inline">
                    <span>Roof</span>
                    <input
                      type="number"
                      min={0}
                      max={100}
                      step={5}
                      value={scene.coveredPct}
                      onChange={(e) => patch({ coveredPct: clampInt(Number(e.target.value), 0, 100) })}
                      style={{ width: 58 }}
                    />
                    %
                  </label>
                  <label className="lab-inline">
                    <span>Style</span>
                    <select
                      value={scene.bowlStyle}
                      onChange={(e) => patch({ bowlStyle: e.target.value as Bowl["style"] })}
                    >
                      {BOWL_STYLES.map(([id, label]) => (
                        <option key={id} value={id}>
                          {label}
                        </option>
                      ))}
                    </select>
                  </label>
                </div>
              )}
              <div className="lab-row wrap">
                <label className="lab-inline" title="Override home kit colour in 3D/2D to test kit contrast">
                  <span>Home kit</span>
                  <input
                    type="color"
                    value={scene.kitOverrideHome || "#034694"}
                    onChange={(e) => patch({ kitOverrideHome: e.target.value })}
                    className="lab-color-input"
                  />
                </label>
                <label className="lab-inline" title="Override away kit colour in 3D/2D to test kit contrast">
                  <span>Away kit</span>
                  <input
                    type="color"
                    value={scene.kitOverrideAway || "#ef0107"}
                    onChange={(e) => patch({ kitOverrideAway: e.target.value })}
                    className="lab-color-input"
                  />
                </label>
                {(scene.kitOverrideHome || scene.kitOverrideAway) && (
                  <button
                    type="button"
                    className="link small"
                    onClick={() => patch({ kitOverrideHome: "", kitOverrideAway: "" })}
                  >
                    Reset kits
                  </button>
                )}
                <button
                  type="button"
                  className="link small"
                  onClick={() => onChange(defaultLabScene(today))}
                >
                  Reset scene
                </button>
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
