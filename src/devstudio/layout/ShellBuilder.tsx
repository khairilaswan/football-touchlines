import { useState } from "react";
import { DEFAULT_SHELL } from "../../layout/defaults";
import { updateLayout } from "../../layout/store";
import type { LayoutConfig, ShellConfig } from "../../layout/types";
import {
  LAYOUTS,
  THEMES,
  V2_COLORS,
  V2_LAYOUTS,
  V3_ACCENTS,
  V3_HEADER_STYLES,
  V3_LAYOUTS,
  V3_SCALINGS,
  V4_COLORS,
  V4_HEADER_STYLES,
  V4_LAYOUTS,
  builtinThemeDefaults,
  loadDevThemeDefaults,
  resetThemeToDevDefaults,
  saveDevThemeDefaults,
  type DevThemeDefaults,
  type V2ColorId,
  type V2LayoutId,
  type V3AccentId,
  type V3HeaderStyle,
  type V3LayoutId,
  type V3ScalingMode,
  type V4ColorId,
  type V4LayoutId,
} from "../../ui/prefs";

export default function ShellBuilder({ layout }: { layout: LayoutConfig }) {
  const s = layout.shell;
  const [themeDef, setThemeDef] = useState<DevThemeDefaults>(() => loadDevThemeDefaults());
  const [themeSavedMsg, setThemeSavedMsg] = useState<string | null>(null);

  const setShell = <K extends keyof ShellConfig>(key: K, value: ShellConfig[K]) => {
    updateLayout((draft) => {
      draft.shell[key] = value;
    });
  };

  const resetShell = () => {
    updateLayout((draft) => {
      draft.shell = { ...DEFAULT_SHELL };
    });
  };

  const updateThemeDef = <K extends keyof DevThemeDefaults>(key: K, value: DevThemeDefaults[K]) => {
    setThemeDef((prev) => ({ ...prev, [key]: value }));
    setThemeSavedMsg(null);
  };

  const saveThemeDefault = (applyNow: boolean) => {
    saveDevThemeDefaults(themeDef);
    if (applyNow) {
      resetThemeToDevDefaults();
      setThemeSavedMsg("Saved as default and applied immediately.");
    } else {
      setThemeSavedMsg("Saved as default for new sessions and Options resets.");
    }
  };

  const factoryResetThemeDefault = () => {
    const base = builtinThemeDefaults();
    setThemeDef(base);
    saveDevThemeDefaults(base);
    setThemeSavedMsg("Restored built-in defaults (Theme V2 · Floodlight Telemetry · Floodlight Mint).");
  };

  const previewMode = s.layoutMode === "inherit" ? "classic" : s.layoutMode;

  return (
    <div className="ls-shell-builder">
      {/* DEFAULT THEME & UI VERSION (V1 / V2 / V3) */}
      <section className="ds-card">
        <div className="spread">
          <div>
            <h3 className="ds-card-title">Default Theme &amp; UI Version (V1 / V2 / V3)</h3>
            <p className="muted small">
              Configure which theme version, layout, and colour palette the game defaults to. Players can still override these in Options.
            </p>
          </div>
          <div className="row tight">
            <button type="button" className="secondary small" onClick={factoryResetThemeDefault}>
              Factory reset
            </button>
            <button type="button" className="secondary small" onClick={() => saveThemeDefault(false)}>
              Save as default
            </button>
            <button type="button" className="small" onClick={() => saveThemeDefault(true)}>
              Save &amp; apply now
            </button>
          </div>
        </div>

        <div className="ls-shell-grid" style={{ marginTop: 12 }}>
          <div className="lp-mod-form">
            <div className="lp-field">
              <span className="lp-field-label">Default UI version</span>
              <div className="ds-segment">
                <button
                  type="button"
                  className={themeDef.uiVersion === "v4" ? "active" : ""}
                  onClick={() => updateThemeDef("uiVersion", "v4")}
                >
                  Theme V4 (Super Sunday)
                </button>
                <button
                  type="button"
                  className={themeDef.uiVersion === "v3" ? "active" : ""}
                  onClick={() => updateThemeDef("uiVersion", "v3")}
                >
                  Theme V3 (Modern Portal)
                </button>
                <button
                  type="button"
                  className={themeDef.uiVersion === "v2" ? "active" : ""}
                  onClick={() => updateThemeDef("uiVersion", "v2")}
                >
                  Theme V2 (Floodlight POV)
                </button>
                <button
                  type="button"
                  className={themeDef.uiVersion === "v1" ? "active" : ""}
                  onClick={() => updateThemeDef("uiVersion", "v1")}
                >
                  Theme V1 (Classic)
                </button>
              </div>
            </div>

            <label className="lp-field">
              <span className="lp-field-label">Default V4 broadcast layout</span>
              <select
                value={themeDef.v4Layout}
                onChange={(e) => updateThemeDef("v4Layout", e.target.value as V4LayoutId)}
              >
                {V4_LAYOUTS.map((l) => (
                  <option key={l.id} value={l.id}>
                    {l.name}
                  </option>
                ))}
              </select>
            </label>

            <label className="lp-field">
              <span className="lp-field-label">Default V4 studio colour pack</span>
              <select
                value={themeDef.v4Color}
                onChange={(e) => updateThemeDef("v4Color", e.target.value as V4ColorId)}
              >
                {V4_COLORS.map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.name}
                  </option>
                ))}
              </select>
            </label>

            <label className="lp-field">
              <span className="lp-field-label">Default V4 scaling mode</span>
              <select
                value={themeDef.v4Scaling}
                onChange={(e) => updateThemeDef("v4Scaling", e.target.value as V3ScalingMode)}
              >
                {V3_SCALINGS.map((sc) => (
                  <option key={sc.id} value={sc.id}>
                    {sc.name}
                  </option>
                ))}
              </select>
            </label>

            <label className="lp-field">
              <span className="lp-field-label">Default V4 header finish</span>
              <select
                value={themeDef.v4Header}
                onChange={(e) => updateThemeDef("v4Header", e.target.value as V3HeaderStyle)}
              >
                {V4_HEADER_STYLES.map((h) => (
                  <option key={h.id} value={h.id}>
                    {h.name}
                  </option>
                ))}
              </select>
            </label>

            <label className="lp-field">
              <span className="lp-field-label">Default V3 home layout</span>
              <select
                value={themeDef.v3Layout}
                onChange={(e) => updateThemeDef("v3Layout", e.target.value as V3LayoutId)}
              >
                {V3_LAYOUTS.map((l) => (
                  <option key={l.id} value={l.id}>
                    {l.name}
                  </option>
                ))}
              </select>
            </label>

            <label className="lp-field">
              <span className="lp-field-label">Default V3 scaling mode</span>
              <select
                value={themeDef.v3Scaling}
                onChange={(e) => updateThemeDef("v3Scaling", e.target.value as V3ScalingMode)}
              >
                {V3_SCALINGS.map((sc) => (
                  <option key={sc.id} value={sc.id}>
                    {sc.name}
                  </option>
                ))}
              </select>
            </label>

            <label className="lp-field">
              <span className="lp-field-label">Default V3 accent palette</span>
              <select
                value={themeDef.v3Accent}
                onChange={(e) => updateThemeDef("v3Accent", e.target.value as V3AccentId)}
              >
                {V3_ACCENTS.map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.name}
                  </option>
                ))}
              </select>
            </label>

            <label className="lp-field">
              <span className="lp-field-label">Default V3 header finish</span>
              <select
                value={themeDef.v3Header}
                onChange={(e) => updateThemeDef("v3Header", e.target.value as V3HeaderStyle)}
              >
                {V3_HEADER_STYLES.map((h) => (
                  <option key={h.id} value={h.id}>
                    {h.name}
                  </option>
                ))}
              </select>
            </label>
          </div>

          <div className="lp-mod-form">
            <label className="lp-field">
              <span className="lp-field-label">Default V2 layout</span>
              <select
                value={themeDef.v2Layout}
                onChange={(e) => updateThemeDef("v2Layout", e.target.value as V2LayoutId)}
              >
                {V2_LAYOUTS.map((l) => (
                  <option key={l.id} value={l.id}>
                    {l.name}
                  </option>
                ))}
              </select>
            </label>

            <label className="lp-field">
              <span className="lp-field-label">Default V2 colour palette</span>
              <select
                value={themeDef.v2Color}
                onChange={(e) => updateThemeDef("v2Color", e.target.value as V2ColorId)}
              >
                {V2_COLORS.map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.name}
                  </option>
                ))}
              </select>
            </label>

            <label className="lp-field">
              <span className="lp-field-label">Default V1 colour theme</span>
              <select
                value={themeDef.theme}
                onChange={(e) => updateThemeDef("theme", e.target.value)}
              >
                {THEMES.map((t) => (
                  <option key={t.id} value={t.id}>
                    {t.name}
                  </option>
                ))}
              </select>
            </label>

            <label className="lp-field">
              <span className="lp-field-label">Default V1 shell layout</span>
              <select
                value={themeDef.layout}
                onChange={(e) => updateThemeDef("layout", e.target.value)}
              >
                {LAYOUTS.map((l) => (
                  <option key={l.id} value={l.id}>
                    {l.name}
                  </option>
                ))}
              </select>
            </label>

            {themeSavedMsg && <p className="small muted" style={{ margin: "4px 0 0" }}>{themeSavedMsg}</p>}
          </div>
        </div>
      </section>

      {/* LIVE MINI SHELL WIREFRAME PREVIEW */}
      <section className="ds-card ls-wire-card">
        <div className="spread">
          <div>
            <h3 className="ds-card-title">Live Shell Preview</h3>
            <p className="muted small">Changes apply immediately to the real game shell.</p>
          </div>
          <button type="button" className="secondary small" onClick={resetShell}>
            Reset shell to defaults
          </button>
        </div>

        <div
          className={`ls-wireframe mode-${previewMode}`}
          style={
            {
              "--wf-accent": s.accentOverride || "var(--accent)",
              "--wf-side": s.sidebarBgOverride || "var(--side-bg, #18201b)",
              "--wf-radius": `${s.cardRadius}px`,
            } as React.CSSProperties
          }
        >
          <div className="ls-wf-side">
            {s.showClubBrand && <div className="ls-wf-brand" />}
            {s.showSearch && <div className="ls-wf-search" />}
            {s.showPins && <div className="ls-wf-pins" />}
            <div className="ls-wf-nav">
              {layout.menus
                .filter((m) => !m.hidden)
                .slice(0, 6)
                .map((m) => (
                  <span key={m.id} className="ls-wf-nav-item">
                    {m.label}
                  </span>
                ))}
            </div>
            {s.showSidebarStats && <div className="ls-wf-stats" />}
            {s.showSidebarTools && <div className="ls-wf-tools" />}
          </div>
          <div className="ls-wf-main">
            <div className="ls-wf-header">
              {s.showHeaderHistory && <span className="ls-wf-chip">‹ ›</span>}
              <div className="ls-wf-title">
                <span className="ls-wf-title-bar" />
                {s.showHeaderSubtitle && <span className="ls-wf-sub-bar" />}
              </div>
              <div className="ls-wf-hright">
                {s.showHeaderSave && <span className="ls-wf-chip">Save</span>}
                {s.showHeaderDate && <span className="ls-wf-chip">Date</span>}
                <span className="ls-wf-cta">Continue</span>
              </div>
            </div>
            {s.showLocationBar && <div className="ls-wf-subbar" />}
            <div className={`ls-wf-body density-${s.contentDensity}`}>
              <div className="ls-wf-card" />
              <div className="ls-wf-card" />
              <div className="ls-wf-card wide" />
            </div>
          </div>
        </div>
      </section>

      <div className="ls-shell-grid">
        {/* SIDEBAR CONTROLS */}
        <section className="ds-card">
          <h3 className="ds-card-title">Sidebar & Navigation</h3>
          <div className="lp-mod-form">
            <label className="lp-field">
              <span className="lp-field-label">Shell layout mode</span>
              <select
                value={s.layoutMode}
                onChange={(e) => setShell("layoutMode", e.target.value as ShellConfig["layoutMode"])}
              >
                <option value="inherit">Follow Options preference</option>
                <option value="classic">Manager (Left sidebar)</option>
                <option value="mirror">Mirror (Right sidebar)</option>
                <option value="topbar">Top bar (Horizontal menu)</option>
                <option value="compact">Compact (Icon rail)</option>
                <option value="comfort">Comfort (Spacious sidebar)</option>
              </select>
            </label>

            <label className="lp-field">
              <span className="lp-field-label">Sidebar width: <strong>{s.sidebarWidth}px</strong></span>
              <input
                type="range"
                min={170}
                max={320}
                step={4}
                value={s.sidebarWidth}
                onChange={(e) => setShell("sidebarWidth", Number(e.target.value))}
              />
            </label>

            <label className="lp-field">
              <span className="lp-field-label">Menu expand behavior</span>
              <select
                value={s.menuMode}
                onChange={(e) => setShell("menuMode", e.target.value as ShellConfig["menuMode"])}
              >
                <option value="inherit">Follow sidebar toggle</option>
                <option value="simple">Focused (one menu open at a time)</option>
                <option value="full">Expanded (all menus open)</option>
              </select>
            </label>

            <div className="ls-check-grid">
              <label className="check small">
                <input type="checkbox" checked={s.showClubBrand} onChange={(e) => setShell("showClubBrand", e.target.checked)} />
                Club crest & title banner
              </label>
              <label className="check small">
                <input type="checkbox" checked={s.showSearch} onChange={(e) => setShell("showSearch", e.target.checked)} />
                Go to… search button
              </label>
              <label className="check small">
                <input type="checkbox" checked={s.showPins} onChange={(e) => setShell("showPins", e.target.checked)} />
                Pinned screens section
              </label>
              <label className="check small">
                <input type="checkbox" checked={s.showSidebarStats} onChange={(e) => setShell("showSidebarStats", e.target.checked)} />
                Season / Balance stats strip
              </label>
              <label className="check small">
                <input type="checkbox" checked={s.showSidebarTools} onChange={(e) => setShell("showSidebarTools", e.target.checked)} />
                Bottom quick tools row
              </label>
              <label className="check small">
                <input type="checkbox" checked={s.showMenuModeSwitch} onChange={(e) => setShell("showMenuModeSwitch", e.target.checked)} />
                Focused / Expanded switcher
              </label>
            </div>
          </div>
        </section>

        {/* HEADER CONTROLS */}
        <section className="ds-card">
          <h3 className="ds-card-title">Top Game Header</h3>
          <div className="ls-check-grid">
            <label className="check small">
              <input type="checkbox" checked={s.showHeaderHistory} onChange={(e) => setShell("showHeaderHistory", e.target.checked)} />
              Back / Forward history buttons
            </label>
            <label className="check small">
              <input type="checkbox" checked={s.showHeaderSubtitle} onChange={(e) => setShell("showHeaderSubtitle", e.target.checked)} />
              Club & Competition subtitle
            </label>
            <label className="check small">
              <input type="checkbox" checked={s.showHeaderSave} onChange={(e) => setShell("showHeaderSave", e.target.checked)} />
              Quick Save button
            </label>
            <label className="check small">
              <input type="checkbox" checked={s.showHeaderDate} onChange={(e) => setShell("showHeaderDate", e.target.checked)} />
              Date & Next Match box
            </label>
            <label className="check small">
              <input type="checkbox" checked={s.showLocationBar} onChange={(e) => setShell("showLocationBar", e.target.checked)} />
              Location & Next Event strip
            </label>
          </div>
        </section>

        {/* CONTENT & VISUAL TOKENS */}
        <section className="ds-card">
          <h3 className="ds-card-title">Content & Visual Style</h3>
          <div className="lp-mod-form">
            <div className="lp-field">
              <span className="lp-field-label">Content density</span>
              <div className="ds-segment">
                {(["compact", "normal", "comfortable"] as const).map((d) => (
                  <button
                    key={d}
                    type="button"
                    className={s.contentDensity === d ? "active" : ""}
                    onClick={() => setShell("contentDensity", d)}
                  >
                    {d.charAt(0).toUpperCase() + d.slice(1)}
                  </button>
                ))}
              </div>
            </div>

            <label className="lp-field">
              <span className="lp-field-label">Content max width</span>
              <select
                value={s.contentMaxWidth === null ? "" : String(s.contentMaxWidth)}
                onChange={(e) => setShell("contentMaxWidth", e.target.value ? Number(e.target.value) : null)}
              >
                <option value="">Full width (100%)</option>
                <option value="1200">1200 px (Focused)</option>
                <option value="1440">1440 px (Wide desktop)</option>
                <option value="1680">1680 px (Ultrawide)</option>
              </select>
            </label>

            <label className="lp-field">
              <span className="lp-field-label">Card corner radius: <strong>{s.cardRadius}px</strong></span>
              <input
                type="range"
                min={0}
                max={16}
                step={1}
                value={s.cardRadius}
                onChange={(e) => setShell("cardRadius", Number(e.target.value))}
              />
            </label>

            <div className="ls-color-row">
              <label className="lp-field">
                <span className="lp-field-label">Accent color override</span>
                <div className="row tight">
                  <input
                    type="color"
                    value={s.accentOverride || "#1f7a4a"}
                    onChange={(e) => setShell("accentOverride", e.target.value)}
                  />
                  <span className="small muted">{s.accentOverride || "Theme default"}</span>
                  {s.accentOverride && (
                    <button type="button" className="link small" onClick={() => setShell("accentOverride", "")}>
                      Clear
                    </button>
                  )}
                </div>
              </label>

              <label className="lp-field">
                <span className="lp-field-label">Sidebar color override</span>
                <div className="row tight">
                  <input
                    type="color"
                    value={s.sidebarBgOverride || "#18201b"}
                    onChange={(e) => setShell("sidebarBgOverride", e.target.value)}
                  />
                  <span className="small muted">{s.sidebarBgOverride || "Theme default"}</span>
                  {s.sidebarBgOverride && (
                    <button type="button" className="link small" onClick={() => setShell("sidebarBgOverride", "")}>
                      Clear
                    </button>
                  )}
                </div>
              </label>
            </div>
          </div>
        </section>
      </div>
    </div>
  );
}
