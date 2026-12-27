import { useEffect, useState } from "react";
import Modal from "./Modal";
import Tabs from "./Tabs";
import { agendaApi } from "../agenda/api";
import {
  DISPLAY_MODE_OPTIONS,
  LAYOUTS,
  THEMES,
  UI_ZOOM_OPTIONS,
  V2_COLORS,
  V2_LAYOUTS,
  V3_ACCENTS,
  V3_ATTR_PREVIEW,
  V3_HEADER_STYLES,
  V3_LAYOUTS,
  V3_SCALINGS,
  V4_COLORS,
  V4_HEADER_STYLES,
  V4_LAYOUTS,
  motionReduced,
  resetThemeToDevDefaults,
  usePrefs,
} from "./prefs";
import { applyDisplayMode, useDisplayZoomState } from "./displayController";
import AiSetup from "../intro/AiSetup";
import VoiceSettings from "../voice/VoiceSettings";
import BugReportSettings from "./BugReportSettings";

export default function OptionsDialog({ onClose, onShortcuts, name }: { onClose: () => void; onShortcuts?: () => void; name?: string }) {
  const [prefs, save] = usePrefs();
  const zoomState = useDisplayZoomState();
  const [tab, setTab] = useState<"look" | "ai" | "voice" | "bugs">("look");
  const [saved, setSaved] = useState(0);
  const [inboxReminders, setInboxReminders] = useState<boolean | null>(null);

  useEffect(() => {
    if (!name) return;
    let alive = true;
    agendaApi
      .view()
      .then((v) => {
        if (alive && v.active) setInboxReminders(Boolean(v.inbox_reminders));
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [name]);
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
      <Tabs<"look" | "ai" | "voice" | "bugs">
        tabs={[
          ["look", "Look and feel", undefined, "Themes, layouts, animations and help tips"],
          ["ai", "AI", undefined, "How people talk to you: no AI, a model on this PC or an online service, plus advanced settings"],
          ["voice", "Voice and sound", undefined, "People read their lines aloud (a voice engine on this PC), the match crowd and voice input"],
          ["bugs", "Bug reports", undefined, "Copy a report or open the log and saves folders. Nothing is sent anywhere"],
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
      {tab === "bugs" && <BugReportSettings />}
      {tab === "look" && (
      <>
      <section className="v3-display-section">
        <div className="spread" style={{ marginBottom: 8 }}>
          <h3 style={{ margin: 0 }}>Display &amp; Interface Zoom</h3>
          <span className="v3-zoom-readout" data-testid="zoom-readout">
            {prefs.uiZoom === "auto"
              ? `Auto · ${Math.round(zoomState.effectiveZoom * 100)}% (${zoomState.logicalWidth}×${zoomState.logicalHeight})`
              : `${Math.round(zoomState.effectiveZoom * 100)}% (${zoomState.logicalWidth}×${zoomState.logicalHeight})`}
          </span>
        </div>
        <div className="v3-scale-seg" role="radiogroup" aria-label="Display Mode">
          {DISPLAY_MODE_OPTIONS.map((m) => (
            <button
              key={m.id}
              type="button"
              className={prefs.displayMode === m.id ? "active" : ""}
              aria-pressed={prefs.displayMode === m.id}
              onClick={() => {
                save({ ...prefs, displayMode: m.id });
                void applyDisplayMode(m.id);
              }}
              title={m.description}
            >
              {m.label}
            </button>
          ))}
        </div>
        <p className="small muted" style={{ marginTop: 6, marginBottom: 10 }}>
          {DISPLAY_MODE_OPTIONS.find((m) => m.id === prefs.displayMode)?.description}
        </p>

        <div className="v3-scale-seg v3-zoom-seg" role="radiogroup" aria-label="Interface Zoom">
          {UI_ZOOM_OPTIONS.map((z) => (
            <button
              key={z.id}
              type="button"
              className={prefs.uiZoom === z.id ? "active" : ""}
              aria-pressed={prefs.uiZoom === z.id}
              onClick={() => save({ ...prefs, uiZoom: z.id })}
              title={z.description}
            >
              {z.label}
            </button>
          ))}
        </div>
        <p className="small muted" style={{ marginTop: 6 }}>
          {UI_ZOOM_OPTIONS.find((z) => z.id === prefs.uiZoom)?.description} Shortcuts: <code>F11</code> fullscreen, <code>Ctrl + / −</code> zoom, <code>Ctrl + 0</code> auto.
        </p>
      </section>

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
        <div className="v2-version-bar v4-version-bar" role="radiogroup" aria-label="Theme Version">
          <button
            type="button"
            className={`v2-version-card ${prefs.uiVersion === "v4" ? "active" : ""}`}
            aria-pressed={prefs.uiVersion === "v4"}
            onClick={() => save({ ...prefs, uiVersion: "v4" })}
          >
            <span className="v3-ver-head">
              <strong>Theme V4 — Super Sunday Broadcast</strong>
              <span className="v4-ver-badge">NEW</span>
            </span>
            <small className="muted">
              Glossy translucent matchday studio with floodlight beams, carbon weave, 3D depth, 4 layouts and 6 vivid colour packs.
            </small>
          </button>
          <button
            type="button"
            className={`v2-version-card ${prefs.uiVersion === "v3" ? "active" : ""}`}
            aria-pressed={prefs.uiVersion === "v3"}
            onClick={() => save({ ...prefs, uiVersion: "v3" })}
          >
            <span className="v3-ver-head">
              <strong>Theme V3 — Modern Portal</strong>
            </span>
            <small className="muted">
              Sleek obsidian-indigo tile portal or interactive Location Parallax POV, dual-tier club navigation, vertical competition cards and dual-pitch tactics.
            </small>
          </button>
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

      {prefs.uiVersion === "v4" ? (
        <>
          <section className="v3-opt-group">
            <h3>V4 Broadcast Layout</h3>
            <div className="v4-layout-grid">
              {V4_LAYOUTS.map((l) => (
                <button
                  key={l.id}
                  type="button"
                  className={`layout-pick ${prefs.v4Layout === l.id ? "active" : ""}`}
                  onClick={() => save({ ...prefs, v4Layout: l.id })}
                  aria-pressed={prefs.v4Layout === l.id}
                >
                  <strong>{l.name}</strong>
                  <small className="muted">{l.description}</small>
                </button>
              ))}
            </div>
          </section>

          <section className="v3-opt-group">
            <h3>V4 Studio Colour Pack</h3>
            <div className="v4-color-grid">
              {V4_COLORS.map((c) => (
                <button
                  key={c.id}
                  type="button"
                  className={`theme-pick v4-color-pick ${prefs.v4Color === c.id ? "active" : ""}`}
                  onClick={() => save({ ...prefs, v4Color: c.id })}
                  aria-pressed={prefs.v4Color === c.id}
                >
                  <span className="v4-color-swatch-bar" aria-hidden="true">
                    <span style={{ background: c.swatch[0] }} />
                    <span style={{ background: c.swatch[1] }} />
                    <span style={{ background: c.swatch[2] }} />
                  </span>
                  <span className="v4-color-pick-name">{c.name}</span>
                  <small className="muted">{c.tagline}</small>
                </button>
              ))}
            </div>
            <div className="v3-attr-preview-bar" aria-label="Attribute colour scale preview">
              <span className="small muted">Rating Scale Preview</span>
              <div className="v3-attr-pills">
                {V3_ATTR_PREVIEW.map((item) => (
                  <span
                    key={item.value}
                    className="v3-attr-pill"
                    style={{ background: item.bg, color: item.color }}
                  >
                    {item.value}
                  </span>
                ))}
              </div>
            </div>
          </section>

          <section className="v3-opt-group">
            <h3>Scaling Mode</h3>
            <div className="v3-scale-seg" role="radiogroup" aria-label="Scaling Mode">
              {V3_SCALINGS.map((s) => (
                <button
                  key={s.id}
                  type="button"
                  className={prefs.v4Scaling === s.id ? "active" : ""}
                  aria-pressed={prefs.v4Scaling === s.id}
                  onClick={() => save({ ...prefs, v4Scaling: s.id })}
                  title={s.description}
                >
                  {s.name}
                </button>
              ))}
            </div>
            <p className="small muted" style={{ marginTop: 6 }}>
              {V3_SCALINGS.find((s) => s.id === prefs.v4Scaling)?.description}
            </p>
          </section>

          <section className="v3-opt-group">
            <h3>Top Navigation Bar Style</h3>
            <div className="v3-scale-seg v3-seg-two" role="radiogroup" aria-label="Top Navigation Bar Style">
              {V4_HEADER_STYLES.map((h) => (
                <button
                  key={h.id}
                  type="button"
                  className={prefs.v4Header === h.id ? "active" : ""}
                  aria-pressed={prefs.v4Header === h.id}
                  onClick={() => save({ ...prefs, v4Header: h.id })}
                  title={h.description}
                >
                  {h.name}
                </button>
              ))}
            </div>
            <p className="small muted" style={{ marginTop: 6 }}>
              {V4_HEADER_STYLES.find((h) => h.id === prefs.v4Header)?.description}
            </p>
          </section>
        </>
      ) : prefs.uiVersion === "v3" ? (
        <>
          <section className="v3-opt-group">
            <h3>V3 Home Layout</h3>
            <div className="layout-grid">
              {V3_LAYOUTS.map((l) => (
                <button
                  key={l.id}
                  type="button"
                  className={`layout-pick ${prefs.v3Layout === l.id ? "active" : ""}`}
                  onClick={() => save({ ...prefs, v3Layout: l.id })}
                  aria-pressed={prefs.v3Layout === l.id}
                >
                  <strong>{l.name}</strong>
                  <small className="muted">{l.description}</small>
                </button>
              ))}
            </div>
          </section>

          <section className="v3-opt-group">
            <h3>Scaling Mode</h3>
            <div className="v3-scale-seg" role="radiogroup" aria-label="Scaling Mode">
              {V3_SCALINGS.map((s) => (
                <button
                  key={s.id}
                  type="button"
                  className={prefs.v3Scaling === s.id ? "active" : ""}
                  aria-pressed={prefs.v3Scaling === s.id}
                  onClick={() => save({ ...prefs, v3Scaling: s.id })}
                  title={s.description}
                >
                  {s.name}
                </button>
              ))}
            </div>
            <p className="small muted" style={{ marginTop: 6 }}>
              {V3_SCALINGS.find((s) => s.id === prefs.v3Scaling)?.description}
            </p>
          </section>

          <section className="v3-opt-group">
            <h3>V3 Accent &amp; Skin Palette</h3>
            <div className="theme-grid">
              {V3_ACCENTS.map((c) => (
                <button
                  key={c.id}
                  type="button"
                  className={`theme-pick ${prefs.v3Accent === c.id ? "active" : ""}`}
                  onClick={() => save({ ...prefs, v3Accent: c.id })}
                  aria-pressed={prefs.v3Accent === c.id}
                >
                  <span className="theme-swatch" style={{ background: c.swatch[0] }}>
                    <span style={{ background: c.swatch[1] }} />
                    <span style={{ background: c.swatch[2] }} />
                  </span>
                  {c.name}
                </button>
              ))}
            </div>
            <div className="v3-attr-preview-bar" aria-label="Attribute colour scale preview">
              <span className="small muted">Rating Scale Preview</span>
              <div className="v3-attr-pills">
                {V3_ATTR_PREVIEW.map((item) => (
                  <span
                    key={item.value}
                    className="v3-attr-pill"
                    style={{ background: item.bg, color: item.color }}
                  >
                    {item.value}
                  </span>
                ))}
              </div>
            </div>
          </section>

          <section className="v3-opt-group">
            <h3>Top Navigation Bar Style</h3>
            <div className="v3-scale-seg v3-seg-two" role="radiogroup" aria-label="Top Navigation Bar Style">
              {V3_HEADER_STYLES.map((h) => (
                <button
                  key={h.id}
                  type="button"
                  className={prefs.v3Header === h.id ? "active" : ""}
                  aria-pressed={prefs.v3Header === h.id}
                  onClick={() => save({ ...prefs, v3Header: h.id })}
                  title={h.description}
                >
                  {h.name}
                </button>
              ))}
            </div>
            <p className="small muted" style={{ marginTop: 6 }}>
              {V3_HEADER_STYLES.find((h) => h.id === prefs.v3Header)?.description}
            </p>
          </section>
        </>
      ) : prefs.uiVersion === "v2" ? (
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
        <h3>Colours</h3>
        <div className="row tight" role="radiogroup" aria-label="Colours">
          {(
            [
              ["standard", "Standard", "Green for good and red for bad"],
              ["red-green", "Red-green safe", "Blue for good and orange for bad, easier to tell apart with red-green colour blindness"],
            ] as const
          ).map(([id, label, tip]) => (
            <button key={id} className={prefs.colourVision === id ? "" : "secondary"} aria-pressed={prefs.colourVision === id} onClick={() => save({ ...prefs, colourVision: id })} data-tip={tip}>
              {label}
            </button>
          ))}
        </div>
        <p className="small muted">
          {prefs.colourVision === "red-green"
            ? "Good shows in blue and bad in orange across menus, tables and attribute bars. Club kits, crests and the match pitch keep their own colours."
            : "Good shows in green and bad in red. Choose Red-green safe if those are hard to tell apart."}
        </p>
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
        <h3>Conversations</h3>
        <div className="row tight" role="radiogroup" aria-label="Quick replies and suggestions">
          <button
            type="button"
            className={prefs.chatQuickReplies !== "expanded" ? "" : "secondary"}
            aria-pressed={prefs.chatQuickReplies !== "expanded"}
            onClick={() => save({ ...prefs, chatQuickReplies: "collapsed" })}
          >
            Collapsed by default
          </button>
          <button
            type="button"
            className={prefs.chatQuickReplies === "expanded" ? "" : "secondary"}
            aria-pressed={prefs.chatQuickReplies === "expanded"}
            onClick={() => save({ ...prefs, chatQuickReplies: "expanded" })}
          >
            Expanded by default
          </button>
        </div>
        <p className="small muted">
          Controls whether &ldquo;Quick replies &amp; suggestions&rdquo; starts collapsed or expanded in conversations (both centered and docked). You can always toggle it inside any chat.
        </p>
      </section>
      <section>
        <h3>Confirmations &amp; Inbox</h3>
        <label className="check">
          <input type="checkbox" checked={prefs.confirmMove} onChange={(e) => save({ ...prefs, confirmMove: e.target.checked })} />
          Ask before going to another place
        </label>
        <label className="check">
          <input type="checkbox" checked={prefs.confirmWalkOut} onChange={(e) => save({ ...prefs, confirmWalkOut: e.target.checked })} />
          Warn before walking out of a conversation face to face or a meeting (it upsets the people there)
        </label>
        {inboxReminders !== null && (
          <label className="check">
            <input
              type="checkbox"
              checked={inboxReminders}
              onChange={(e) => {
                const next = e.target.checked;
                setInboxReminders(next);
                agendaApi
                  .setInboxReminders(next)
                  .then((v) => {
                    setInboxReminders(Boolean(v.inbox_reminders));
                    if (typeof window !== "undefined") {
                      window.dispatchEvent(new CustomEvent("fsw-inbox-prefs-changed"));
                    }
                  })
                  .catch(() => setInboxReminders(!next));
              }}
            />
            Send routine meeting, training &amp; diary reminders to Inbox Deadlines (off by default; transfer, contract, board &amp; promise deadlines stay on)
          </label>
        )}
      </section>
      <section>
        <h3>Performance Dynamics, Schedule &amp; Developer</h3>
        <label className="check">
          <input
            type="checkbox"
            data-testid="toggle-npc-schedule"
            checked={prefs.showNpcSchedule}
            onChange={(e) => save({ ...prefs, showNpcSchedule: e.target.checked })}
          />
          Show player daily schedule on player profiles (behind the scenes by default; reveals club training, personal hours, and travel timing)
        </label>
        <label className="check">
          <input type="checkbox" checked={prefs.pdsNumbers} onChange={(e) => save({ ...prefs, pdsNumbers: e.target.checked })} />
          Show exact PDS percentage effects and midweek boosted attribute numbers (off by default: qualitative mood midweek, fixture readiness on matchday)
        </label>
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
