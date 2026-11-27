import { DEFAULT_SHELL } from "../../layout/defaults";
import { updateLayout } from "../../layout/store";
import type { LayoutConfig, ShellConfig } from "../../layout/types";

export default function ShellBuilder({ layout }: { layout: LayoutConfig }) {
  const s = layout.shell;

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

  const previewMode = s.layoutMode === "inherit" ? "classic" : s.layoutMode;

  return (
    <div className="ls-shell-builder">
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
