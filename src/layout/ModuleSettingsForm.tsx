import { BUILTIN_SCREENS, MODULE_BY_KEY } from "./catalog";
import type { ColSpan, CustomPageConfig, PageModuleConfig } from "./types";

export const SPAN_OPTIONS: { value: ColSpan; label: string; title: string }[] = [
  { value: 3, label: "¼", title: "Quarter width (3 / 12 columns)" },
  { value: 4, label: "⅓", title: "One third width (4 / 12 columns)" },
  { value: 6, label: "½", title: "Half width (6 / 12 columns)" },
  { value: 8, label: "⅔", title: "Two thirds width (8 / 12 columns)" },
  { value: 9, label: "¾", title: "Three quarters width (9 / 12 columns)" },
  { value: 12, label: "Full", title: "Full width (12 / 12 columns)" },
];

export default function ModuleSettingsForm({
  mod,
  pages,
  onChange,
}: {
  mod: PageModuleConfig;
  pages: Record<string, CustomPageConfig>;
  onChange: (patch: Partial<PageModuleConfig>) => void;
}) {
  const def = MODULE_BY_KEY[mod.moduleKey];
  const opts = mod.opts ?? {};
  const setOpt = (k: string, v: unknown) => onChange({ opts: { ...opts, [k]: v } });

  const quickLinks = Array.isArray(opts.links)
    ? (opts.links as { target: string; label?: string }[])
    : [];

  const targetChoices: { key: string; label: string }[] = [
    ...Object.values(pages)
      .filter((p) => p.id !== "home")
      .map((p) => ({ key: `custom:${p.id}`, label: `Custom: ${p.title}` })),
    ...BUILTIN_SCREENS.filter((s) => s.key !== "devstudio").map((s) => ({ key: s.key, label: s.label })),
  ];

  return (
    <div className="lp-mod-form">
      <div className="lp-field">
        <span className="lp-field-label">Module type</span>
        <div className="row tight">
          <strong>{def?.label ?? mod.moduleKey}</strong>
          <span className="ds-chip">{mod.moduleKey}</span>
        </div>
      </div>

      <label className="lp-field">
        <span className="lp-field-label">Custom title (optional)</span>
        <input
          value={mod.title ?? ""}
          onChange={(e) => onChange({ title: e.target.value || undefined })}
          placeholder={def?.label ?? "Default title"}
        />
      </label>

      <div className="lp-field">
        <span className="lp-field-label">Column width</span>
        <div className="ds-segment">
          {SPAN_OPTIONS.map((sp) => (
            <button
              key={sp.value}
              type="button"
              className={mod.colSpan === sp.value ? "active" : ""}
              data-tip={sp.title}
              onClick={() => onChange({ colSpan: sp.value })}
            >
              {sp.label}
            </button>
          ))}
        </div>
      </div>

      <div className="lp-field-row">
        <label className="check small">
          <input
            type="checkbox"
            checked={!!mod.hideHeader}
            onChange={(e) => onChange({ hideHeader: e.target.checked })}
          />
          Hide outer card header
        </label>
        <label className="check small">
          <input
            type="checkbox"
            checked={!!mod.compact}
            onChange={(e) => onChange({ compact: e.target.checked })}
          />
          Compact padding
        </label>
      </div>

      <label className="lp-field">
        <span className="lp-field-label">Max height (px, blank = auto)</span>
        <input
          type="number"
          min={160}
          max={1800}
          step={20}
          value={mod.maxHeight ?? ""}
          placeholder="Auto"
          onChange={(e) => {
            const v = e.target.value.trim();
            onChange({ maxHeight: v === "" ? null : Math.max(160, Math.min(1800, Number(v) || 400)) });
          }}
        />
      </label>

      {/* Widget-specific options */}
      {(mod.moduleKey === "widget:inbox_priority" ||
        mod.moduleKey === "widget:diary_today" ||
        mod.moduleKey === "widget:recent_form") && (
        <label className="lp-field">
          <span className="lp-field-label">Items to show</span>
          <input
            type="number"
            min={1}
            max={15}
            value={Number(opts.limit) || 5}
            onChange={(e) => setOpt("limit", Math.max(1, Math.min(15, Number(e.target.value) || 5)))}
          />
        </label>
      )}

      {mod.moduleKey === "widget:league_mini" && (
        <>
          <label className="lp-field">
            <span className="lp-field-label">Rows to show</span>
            <input
              type="number"
              min={3}
              max={24}
              value={Number(opts.rows) || 6}
              onChange={(e) => setOpt("rows", Math.max(3, Math.min(24, Number(e.target.value) || 6)))}
            />
          </label>
          <label className="check small">
            <input
              type="checkbox"
              checked={opts.around !== false}
              onChange={(e) => setOpt("around", e.target.checked)}
            />
            Center around your club (uncheck for top of table)
          </label>
        </>
      )}

      {mod.moduleKey === "widget:notes" && (
        <>
          <label className="lp-field">
            <span className="lp-field-label">Card heading</span>
            <input
              value={typeof opts.heading === "string" ? opts.heading : ""}
              onChange={(e) => setOpt("heading", e.target.value)}
              placeholder="Manager Notes"
            />
          </label>
          <label className="lp-field">
            <span className="lp-field-label">Note content</span>
            <textarea
              rows={4}
              className="ds-paste"
              value={typeof opts.body === "string" ? opts.body : ""}
              onChange={(e) => setOpt("body", e.target.value)}
              placeholder="Write notes, reminders or section text…"
            />
          </label>
          <label className="lp-field">
            <span className="lp-field-label">Card accent tone</span>
            <select
              value={typeof opts.tone === "string" ? opts.tone : "default"}
              onChange={(e) => setOpt("tone", e.target.value)}
            >
              <option value="default">Default</option>
              <option value="accent">Accent highlight</option>
              <option value="subtle">Subtle muted</option>
            </select>
          </label>
        </>
      )}

      {mod.moduleKey === "widget:quick_links" && (
        <div className="lp-field">
          <div className="spread">
            <span className="lp-field-label">Shortcut buttons</span>
            <button
              type="button"
              className="secondary small"
              onClick={() => setOpt("links", [...quickLinks, { target: "squad", label: "Squad" }])}
            >
              + Add link
            </button>
          </div>
          <div className="lp-link-rows">
            {quickLinks.map((lnk, idx) => (
              <div key={idx} className="lp-link-row">
                <select
                  value={lnk.target}
                  onChange={(e) => {
                    const next = [...quickLinks];
                    const found = targetChoices.find((c) => c.key === e.target.value);
                    next[idx] = { target: e.target.value, label: found?.label.replace(/^Custom: /, "") ?? e.target.value };
                    setOpt("links", next);
                  }}
                >
                  {targetChoices.map((c) => (
                    <option key={c.key} value={c.key}>
                      {c.label}
                    </option>
                  ))}
                </select>
                <input
                  value={lnk.label ?? ""}
                  onChange={(e) => {
                    const next = [...quickLinks];
                    next[idx] = { ...next[idx], label: e.target.value };
                    setOpt("links", next);
                  }}
                  placeholder="Label"
                />
                <button
                  type="button"
                  className="ds-iconbtn"
                  aria-label="Remove shortcut"
                  onClick={() => setOpt("links", quickLinks.filter((_, i) => i !== idx))}
                >
                  ×
                </button>
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}
