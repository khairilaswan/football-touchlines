import { useState } from "react";
import {
  CLUB_THEMES,
  getClubTheme,
  getTimePalette,
  type LabFormationKey,
  type LabRoomId,
  type LabTimeOfDay,
  type LabViewMode,
  type LabWeather,
  type SceneActionEvent,
} from "./sceneData";
import { PureOfficeSvg, PureTrainingSvg } from "./PureSvgScenes";
import { HybridOfficeScene, HybridTrainingScene } from "./HybridSvgScenes";
import "./sceneLab.css";

interface SceneLabProps {
  onBack?: () => void;
  standaloneBrowser?: boolean;
}

const FORMATIONS_LIST: LabFormationKey[] = ["4-2-3-1", "4-3-3", "3-4-2-1"];

export default function SceneLab({ onBack, standaloneBrowser = false }: SceneLabProps) {
  const [room, setRoom] = useState<LabRoomId>("office");
  const [viewMode, setViewMode] = useState<LabViewMode>("split");
  const [clubId, setClubId] = useState<string>("chelsea");
  const [time, setTime] = useState<LabTimeOfDay>("morning");
  const [weather, setWeather] = useState<LabWeather>("clear");
  const [formation, setFormation] = useState<LabFormationKey>("4-2-3-1");
  const [lastAction, setLastAction] = useState<SceneActionEvent | null>(null);

  const club = getClubTheme(clubId);
  const pal = getTimePalette(time);

  const showPure = viewMode === "split" || viewMode === "pure";
  const showHybrid = viewMode === "split" || viewMode === "hybrid";

  return (
    <main className="scene-lab" data-screen="scene-lab">
      <header className="lab-topbar">
        <div className="lab-brand-group">
          {onBack && (
            <button type="button" className="lab-back-btn" onClick={onBack}>
              ← Title
            </button>
          )}
          <div className="lab-title-block">
            <h1>Location SVG Lab</h1>
            <span className="lab-subtitle">
              Compare Pure Vector SVG vs Hybrid Photo + SVG · Hover &amp; click any room object
            </span>
          </div>
        </div>

        <div className="lab-switchers">
          <div className="lab-seg" role="group" aria-label="Room selector">
            <button
              type="button"
              className={`lab-seg-btn ${room === "office" ? "is-active" : ""}`}
              aria-pressed={room === "office"}
              onClick={() => setRoom("office")}
            >
              Manager&apos;s Office
            </button>
            <button
              type="button"
              className={`lab-seg-btn ${room === "training_ground" ? "is-active" : ""}`}
              aria-pressed={room === "training_ground"}
              onClick={() => setRoom("training_ground")}
            >
              Training Ground
            </button>
          </div>

          <div className="lab-seg" role="group" aria-label="Comparison view mode">
            <button
              type="button"
              className={`lab-seg-btn ${viewMode === "split" ? "is-active" : ""}`}
              aria-pressed={viewMode === "split"}
              onClick={() => setViewMode("split")}
            >
              Side-by-Side
            </button>
            <button
              type="button"
              className={`lab-seg-btn ${viewMode === "pure" ? "is-active" : ""}`}
              aria-pressed={viewMode === "pure"}
              onClick={() => setViewMode("pure")}
            >
              Focus A (Pure SVG)
            </button>
            <button
              type="button"
              className={`lab-seg-btn ${viewMode === "hybrid" ? "is-active" : ""}`}
              aria-pressed={viewMode === "hybrid"}
              onClick={() => setViewMode("hybrid")}
            >
              Focus B (Hybrid)
            </button>
          </div>
        </div>
      </header>

      <section className="lab-controls-bar" aria-label="Live scene simulation controls">
        <div className="lab-control-item">
          <label htmlFor="lab-club-select">Club identity</label>
          <select
            id="lab-club-select"
            value={clubId}
            onChange={(e) => setClubId(e.target.value)}
          >
            {CLUB_THEMES.map((c) => (
              <option key={c.id} value={c.id}>
                {c.name} ({c.shortCode})
              </option>
            ))}
          </select>
        </div>

        <div className="lab-control-item">
          <span>Time of day</span>
          <div className="lab-seg compact" role="group" aria-label="Time of day">
            {(["morning", "afternoon", "night"] as LabTimeOfDay[]).map((t) => {
              const tp = getTimePalette(t);
              return (
                <button
                  key={t}
                  type="button"
                  className={`lab-seg-btn ${time === t ? "is-active" : ""}`}
                  aria-pressed={time === t}
                  onClick={() => setTime(t)}
                >
                  {tp.clock} {tp.label}
                </button>
              );
            })}
          </div>
        </div>

        <div className="lab-control-item">
          <span>Weather</span>
          <div className="lab-seg compact" role="group" aria-label="Weather">
            <button
              type="button"
              className={`lab-seg-btn ${weather === "clear" ? "is-active" : ""}`}
              aria-pressed={weather === "clear"}
              onClick={() => setWeather("clear")}
            >
              Clear
            </button>
            <button
              type="button"
              className={`lab-seg-btn ${weather === "rain" ? "is-active" : ""}`}
              aria-pressed={weather === "rain"}
              onClick={() => setWeather("rain")}
            >
              Rain
            </button>
          </div>
        </div>

        {room === "office" && (
          <div className="lab-control-item">
            <span>Formation</span>
            <div className="lab-seg compact" role="group" aria-label="Live formation">
              {FORMATIONS_LIST.map((f) => (
                <button
                  key={f}
                  type="button"
                  className={`lab-seg-btn ${formation === f ? "is-active" : ""}`}
                  aria-pressed={formation === f}
                  onClick={() => setFormation(f)}
                >
                  {f}
                </button>
              ))}
            </div>
          </div>
        )}

        <div className="lab-live-meta">
          <span>{club.name}</span>
          <span aria-hidden="true">·</span>
          <span>{pal.clock}</span>
          <span aria-hidden="true">·</span>
          <span>{weather === "rain" ? "Rain (masked outdoors)" : "Clear sky"}</span>
        </div>
      </section>

      <section
        className={`lab-stage-grid ${viewMode === "split" ? "is-split" : "is-single"}`}
        aria-label="Interactive location comparison"
      >
        {showPure && (
          <article className="lab-card" data-approach="pure">
            <div className="lab-card-head">
              <div>
                <h2>Approach A · Architectural Vector SVG</h2>
                <p>
                  Serious dark-studio vector architecture: slate grain, recessed LED coves, real-time sky &amp; Opta-style tactical HUD for {club.name}.
                </p>
              </div>
              <span className="lab-card-meta">Infinite resolution · Zero IP risk</span>
            </div>
            <div className="lab-viewport">
              {room === "office" ? (
                <PureOfficeSvg
                  club={club}
                  time={time}
                  weather={weather}
                  formation={formation}
                  onAction={setLastAction}
                />
              ) : (
                <PureTrainingSvg
                  club={club}
                  time={time}
                  weather={weather}
                  onAction={setLastAction}
                />
              )}
            </div>
          </article>
        )}

        {showHybrid && (
          <article className="lab-card" data-approach="hybrid">
            <div className="lab-card-head">
              <div>
                <h2>Approach B · Blank-Screen Photo + 3D SVG Screens</h2>
                <p>
                  Clean blank-screen photography with 4-corner perspective-locked SVG screens inside the real whiteboard, TV, laptop, phone &amp; shelter monitor.
                </p>
              </div>
              <span className="lab-card-meta">Photorealistic · Bezel-locked SVG</span>
            </div>
            <div className="lab-viewport">
              {room === "office" ? (
                <HybridOfficeScene
                  club={club}
                  time={time}
                  weather={weather}
                  formation={formation}
                  onAction={setLastAction}
                />
              ) : (
                <HybridTrainingScene
                  club={club}
                  time={time}
                  weather={weather}
                  onAction={setLastAction}
                />
              )}
            </div>
          </article>
        )}
      </section>

      <footer className="lab-feedback-bar" aria-live="polite">
        {lastAction ? (
          <div className="lab-feedback-content">
            <strong>
              {lastAction.approach === "pure" ? "Approach A" : "Approach B"} · {lastAction.title}
            </strong>
            <span aria-hidden="true">→</span>
            <span className="lab-feedback-dest">{lastAction.destination}</span>
            <span aria-hidden="true">·</span>
            <span className="lab-feedback-detail">{lastAction.detail}</span>
          </div>
        ) : (
          <div className="lab-feedback-content is-idle">
            <span>
              Hover over objects in either room to preview animations, or click the whiteboard, laptop, phone, monitor, shelter, agility poles, or pitch drill to test interactions.
            </span>
          </div>
        )}
        {standaloneBrowser && (
          <span className="lab-desktop-note">
            Interactive preview mode · Full career runs in desktop app
          </span>
        )}
      </footer>
    </main>
  );
}
