import { useState } from "react";
import Modal from "./Modal";
import Tabs from "./Tabs";
import { LAYOUTS, THEMES, V2_COLORS, V2_LAYOUTS, motionReduced, resetThemeToDevDefaults, usePrefs } from "./prefs";
import AiSetup from "../intro/AiSetup";
import VoiceSettings from "../voice/VoiceSettings";

export default function OptionsDialog({ onClose, onShortcuts, name }: { onClose: () => void; onShortcuts?: () => void; name?: string }) {
  const [prefs, save] = usePrefs();
  const [tab, setTab] = useState<"look" | "ai" | "voice">("look");
  const [saved, setSaved] = useState(0);
  const motionNote =
    prefs.motion === "reduce"
      ? "Animations are off."
      : prefs.motion === "full"
        ? "Animations are on, even if the computer asks for less motion."
        : motionReduced()
          ? "This computer asks for less motion, so animations are off."
          : "Animations are on. They turn off if the computer's \"reduce motion\" setting is switched on.";
  return (
    <Modal title="Options" onClose={onClose} size="wide">
      <Tabs<"look" | "ai" | "voice">
        tabs={[
          ["look", "Look and feel", undefined, "Themes, layouts, animations and help tips"],
          ["ai", "AI", undefined, "How people talk to you: no AI, a model on this PC or an online service, plus advanced settings"],
          ["voice", "Voice and sound", undefined, "People read their lines aloud (a voice engine on this PC), the match crowd and voice input"],
        ]}
        value={tab}
        onChange={setTab}
      />
      {tab === "ai" && (
        <>
          <AiSetup key={saved} name={name} doneLabel="Save AI settings" advancedOpen onDone={() => setSaved((n) => n + 1)} />
          {saved > 0 && <p className="small muted">Saved.</p>}
        </>
      )}
      {tab === "voice" && <VoiceSettings />}
      {tab === "look" && (
      <>
      <section>
        <div className="spread" style={{ marginBottom: 8 }}>
          <h3 style={{ margin: 0 }}>Theme Version</h3>
          <button
            type="button"
            className="secondary small"
            onClick={() => resetThemeToDevDefaults()}
            title="Restore the default theme configured in Dev Studio"
          >
            Reset to default
          </button>
        </div>
        <div className="v2-version-bar" role="radiogroup" aria-label="Theme Version">
          <button
            type="button"
            className={`v2-version-card ${prefs.uiVersion === "v2" ? "active" : ""}`}
            aria-pressed={prefs.uiVersion === "v2"}
            onClick={() => save({ ...prefs, uiVersion: "v2" })}
          >
            <strong>Theme V2 — Floodlight POV</strong>
            <small className="muted">
              Photorealistic interactive Manager&apos;s Office &amp; club locations, topbar or left-sidebar navigation, 4 POV layouts and 5 telemetry palettes.
            </small>
          </button>
          <button
            type="button"
            className={`v2-version-card ${prefs.uiVersion === "v1" ? "active" : ""}`}
            aria-pressed={prefs.uiVersion === "v1"}
            onClick={() => save({ ...prefs, uiVersion: "v1" })}
          >
            <strong>Theme V1 — Classic</strong>
            <small className="muted">
              Original Today&apos;s Desk portal with all 10 classic colour themes and 5 shell layouts.
            </small>
          </button>
        </div>
      </section>

      {prefs.uiVersion === "v2" ? (
        <>
          <section>
            <h3>V2 Colour Palette</h3>
            <div className="theme-grid">
              {V2_COLORS.map((c) => (
                <button
                  key={c.id}
                  className={`theme-pick ${prefs.v2Color === c.id ? "active" : ""}`}
                  onClick={() => save({ ...prefs, v2Color: c.id })}
                  aria-pressed={prefs.v2Color === c.id}
                >
                  <span className="theme-swatch" style={{ background: c.swatch[0] }}>
                    <span style={{ background: c.swatch[1] }} />
                    <span style={{ background: c.swatch[2] }} />
                  </span>
                  {c.name}
                </button>
              ))}
            </div>
          </section>
          <section>
            <h3>V2 Layout (Interactive POV)</h3>
            <div className="layout-grid">
              {V2_LAYOUTS.map((l) => (
                <button
                  key={l.id}
                  className={`layout-pick ${prefs.v2Layout === l.id ? "active" : ""}`}
                  onClick={() => save({ ...prefs, v2Layout: l.id })}
                  aria-pressed={prefs.v2Layout === l.id}
                >
                  <strong>{l.name}</strong>
                  <small className="muted">{l.description}</small>
                </button>
              ))}
            </div>
          </section>
        </>
      ) : (
        <>
          <section>
            <h3>Theme (V1)</h3>
            <div className="theme-grid">
              {THEMES.map((t) => (
                <button key={t.id} className={`theme-pick ${prefs.theme === t.id ? "active" : ""}`} onClick={() => save({ ...prefs, theme: t.id })} aria-pressed={prefs.theme === t.id}>
                  <span className="theme-swatch" style={{ background: t.swatch[0] }}>
                    <span style={{ background: t.swatch[1] }} />
                    <span style={{ background: t.swatch[2] }} />
                  </span>
                  {t.name}
                </button>
              ))}
            </div>
          </section>
          <section>
            <h3>Layout (V1)</h3>
            <div className="layout-grid">
              {LAYOUTS.map((l) => (
                <button key={l.id} className={`layout-pick ${prefs.layout === l.id ? "active" : ""}`} onClick={() => save({ ...prefs, layout: l.id })} aria-pressed={prefs.layout === l.id}>
                  <span className={`layout-thumb thumb-${l.id}`}>
                    <i />
                    <b />
                  </span>
                  <strong>{l.name}</strong>
                  <small className="muted">{l.description}</small>
                </button>
              ))}
            </div>
          </section>
        </>
      )}
      <section>
        <h3>Attribute Scale</h3>
        <div className="row tight" role="radiogroup" aria-label="Attribute Scale">
          <button
            type="button"
            className={prefs.attrScale !== "20" ? "" : "secondary"}
            aria-pressed={prefs.attrScale !== "20"}
            onClick={() => save({ ...prefs, attrScale: "100" })}
          >
            0–100 (Standard)
          </button>
          <button
            type="button"
            className={prefs.attrScale === "20" ? "" : "secondary"}
            aria-pressed={prefs.attrScale === "20"}
            onClick={() => save({ ...prefs, attrScale: "20" })}
          >
            0–20 (FM Style)
          </button>
        </div>
        <p className="small muted">
          0–20 keeps the exact ratio (1–5 = 1, 6–10 = 2, …, 86–90 = 18, 91–95 = 19, 96–100 = 20). Underlying simulation ratings are unchanged.
        </p>
      </section>
      <section>
        <h3>Menu</h3>
        <div className="row tight" role="group" aria-label="Menu">
          <button className={prefs.menu !== "full" ? "" : "secondary"} aria-pressed={prefs.menu !== "full"} onClick={() => save({ ...prefs, menu: "simple" })}>
            Simple
          </button>
          <button className={prefs.menu === "full" ? "" : "secondary"} aria-pressed={prefs.menu === "full"} onClick={() => save({ ...prefs, menu: "full" })}>
            Full
          </button>
        </div>
        <p className="small muted">
          Simple opens one menu group at a time and keeps the rarer screens under More. Full lists every screen. Either way, Ctrl+K finds any screen by name, and the pin
          beside a menu row keeps that screen at the top of the menu.
        </p>
        {prefs.pins.length > 0 && (
          <p>
            <button className="secondary small" onClick={() => save({ ...prefs, pins: [] })}>
              Unpin all ({prefs.pins.length})
            </button>
          </p>
        )}
      </section>
      <section>
        <label className="check">
          <input type="checkbox" checked={prefs.tips} onChange={(e) => save({ ...prefs, tips: e.target.checked })} />
          Show help when the pointer rests on a setting or statistic
        </label>
        <label className="check">
          <input type="checkbox" checked={prefs.undo} onChange={(e) => save({ ...prefs, undo: e.target.checked })} />
          Offer Undo for a few seconds after leaving a screen (Back always works: Alt+← or Backspace)
        </label>
      </section>
      <section>
        <h3>Animations</h3>
        <div className="row tight" role="radiogroup" aria-label="Animations">
          {(
            [
              ["system", "Follow this computer", "Animate unless the computer's own \"reduce motion\" setting is on"],
              ["full", "On", "Sliding menus and popups, number count-ups, button feedback, tab changes, goal and full-time flashes"],
              ["reduce", "Reduce motion", "Turn the animations off: things appear at once (better for slower PCs and motion sickness)"],
            ] as const
          ).map(([id, label, tip]) => (
            <button key={id} className={prefs.motion === id ? "" : "secondary"} aria-pressed={prefs.motion === id} onClick={() => save({ ...prefs, motion: id })} data-tip={tip}>
              {label}
            </button>
          ))}
        </div>
        <p className="small muted">{motionNote}</p>
      </section>
      <section>
        <h3>Confirmations</h3>
        <label className="check">
          <input type="checkbox" checked={prefs.confirmMove} onChange={(e) => save({ ...prefs, confirmMove: e.target.checked })} />
          Ask before going to another place
        </label>
        <label className="check">
          <input type="checkbox" checked={prefs.confirmWalkOut} onChange={(e) => save({ ...prefs, confirmWalkOut: e.target.checked })} />
          Warn before walking out of a conversation face to face or a meeting (it upsets the people there)
        </label>
      </section>
      <section>
        <h3>Developer</h3>
        <label className="check">
          <input type="checkbox" checked={prefs.devStudio} onChange={(e) => save({ ...prefs, devStudio: e.target.checked })} />
          Show the Developer Studio in the menu, under World (every gameplay number, presets and mods, test bench)
        </label>
      </section>
      <section>
        {onShortcuts && (
          <p>
            <button className="secondary" onClick={onShortcuts}>
              Keyboard shortcuts
            </button>
          </p>
        )}
      </section>
      </>
      )}
    </Modal>
  );
}
