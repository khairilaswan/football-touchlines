import type { ReactNode } from "react";
import type { BroadcastKpiTone } from "../v4BroadcastHelpers";
import type { Tab } from "../CareerScreen";
import "./overview.css";

export interface OverviewKpiItem {
  id: string;
  label: string;
  value: string;
  sub: string;
  tone: BroadcastKpiTone;
  targetTab?: Tab;
  onClick?: () => void;
  meterPct?: number;
}

export interface OverviewShortcutItem {
  label: string;
  sub: string;
  targetTab?: Tab;
  onClick?: () => void;
}

export function OverviewKpiStrip({
  items,
  onTab,
  ariaLabel = "Overview telemetry KPIs",
}: {
  items: OverviewKpiItem[];
  onTab: (t: Tab) => void;
  ariaLabel?: string;
}) {
  return (
    <section className="v4-kpi-grid" aria-label={ariaLabel}>
      {items.map((kpi) => {
        const clickable = Boolean(kpi.onClick || kpi.targetTab);
        const content = (
          <>
            <span className="v4-kpi-label">{kpi.label}</span>
            <strong className="v4-kpi-val">{kpi.value}</strong>
            {typeof kpi.meterPct === "number" && (
              <div className="v4-meter-bar" aria-hidden="true">
                <span style={{ width: `${Math.max(0, Math.min(100, kpi.meterPct))}%` }} />
              </div>
            )}
            <span className="v4-kpi-sub">{kpi.sub}</span>
          </>
        );
        if (clickable) {
          return (
            <button
              key={kpi.id}
              type="button"
              className={`v4-kpi-card tone-${kpi.tone}`}
              onClick={() => (kpi.onClick ? kpi.onClick() : kpi.targetTab && onTab(kpi.targetTab))}
            >
              {content}
            </button>
          );
        }
        return (
          <div key={kpi.id} className={`v4-kpi-card tone-${kpi.tone}`}>
            {content}
          </div>
        );
      })}
    </section>
  );
}

export function OverviewHero({
  kicker,
  title,
  subtitle,
  ribbon,
  ribbonLive = false,
  leading,
  rightExtra,
  actions,
  children,
  className = "",
  ariaLabel,
}: {
  kicker: string;
  title: string;
  subtitle?: string;
  ribbon?: string;
  ribbonLive?: boolean;
  leading?: ReactNode;
  rightExtra?: ReactNode;
  actions?: ReactNode;
  children?: ReactNode;
  className?: string;
  ariaLabel: string;
}) {
  return (
    <section className={`v4-screen-hero ${className}`} aria-label={ariaLabel}>
      <div className="v4-hero-top">
        <div className="v4-ov-hero-head">
          {leading}
          <div style={{ minWidth: 0 }}>
            <span className="v4-hero-kicker">{kicker}</span>
            <h1 className="v4-hero-title">{title}</h1>
            {subtitle && <p className="v4-ov-hero-sub">{subtitle}</p>}
          </div>
        </div>
        <div className="v4-ov-hero-right">
          {rightExtra}
          {ribbon && (
            <span className={`v4-hero-ribbon ${ribbonLive ? "is-live" : ""}`}>
              <span>{ribbon}</span>
            </span>
          )}
        </div>
      </div>
      {children}
      {actions && <div className="v4-ov-hero-actions">{actions}</div>}
    </section>
  );
}

export function OverviewShortcuts({
  title,
  actionLabel,
  actionTab,
  items,
  onTab,
}: {
  title: string;
  actionLabel?: string;
  actionTab?: Tab;
  items: OverviewShortcutItem[];
  onTab: (t: Tab) => void;
}) {
  return (
    <section className="v4-glass-panel v4-mini-panel">
      <header className="v4-panel-head">
        <h3>{title}</h3>
        {actionLabel && actionTab && (
          <button type="button" className="link small" onClick={() => onTab(actionTab)}>
            {actionLabel} →
          </button>
        )}
      </header>
      <div className="v4-shortcut-grid">
        {items.map((item) => (
          <button
            key={item.label}
            type="button"
            className="v4-shortcut-btn"
            onClick={() => (item.onClick ? item.onClick() : item.targetTab && onTab(item.targetTab))}
          >
            <span>{item.label}</span>
            <small>{item.sub}</small>
          </button>
        ))}
      </div>
    </section>
  );
}

export function OverviewBar({
  label,
  pct,
  valueText,
  tone = "default",
}: {
  label: string;
  pct: number;
  valueText?: string;
  tone?: "default" | "gold" | "crimson";
}) {
  const clamped = Math.max(0, Math.min(100, Math.round(pct)));
  return (
    <div className="v4-ov-bar-row">
      <span title={label}>{label}</span>
      <span className="v4-ov-bar-track">
        <i className={tone !== "default" ? `tone-${tone}` : ""} style={{ width: `${clamped}%` }} />
      </span>
      <span className="v4-ov-bar-val">{valueText ?? `${clamped}%`}</span>
    </div>
  );
}
