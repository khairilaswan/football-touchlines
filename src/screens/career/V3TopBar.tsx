import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { niceDate } from "../../api";
import Crest from "../../components/Crest";
import type { CareerHeader } from "../../types";
import type { NavGroup, NavItem } from "./nav";
import { allNavScreens, firstLeafKey, itemOwnsTab } from "./nav";
import type { Tab } from "./CareerScreen";
import Icon from "../../ui/icons";
import { usePrefs } from "../../ui/prefs";
import { daysBetween, whenWord } from "./NextMatch";
import { MatchLink } from "../../ui/MatchLink";
import LocationBar from "../../agenda/LocationBar";
import ContinueSplitButton from "../../agenda/ContinueSplitButton";
import {
  DEFAULT_CONTINUE_PREFS,
  type ContinueMode,
  type ContinuePrefs,
} from "../../agenda/continueLogic";
import type { AgendaView, Ongoing } from "../../agenda/types";
import {
  TOPBAR_SAFETY_GAP,
  computeVisiblePillarCount,
  computeVisibleSubLinkCount,
  estimatePillarWidth,
  estimateSubLinkWidth,
  filterQuickBookmarks,
  shouldCompactUtilityTools,
} from "./v3TopBarLayout";

function groupBadgeCount(items: NavItem[]): number {
  let total = 0;
  for (const it of items) {
    total += Number(it.badge) || 0;
    if (it.children) total += groupBadgeCount(it.children);
  }
  return total;
}

interface V3TopBarProps {
  header: CareerHeader;
  groups: NavGroup[];
  tab: Tab;
  busy: string | null;
  over: boolean;
  saved: boolean;
  error: string | null;
  isDeadlineDay: boolean;
  canBack: boolean;
  canForward: boolean;
  showLocationBar: boolean;
  refresh: number;
  onBack: () => void;
  onForward: () => void;
  onGo: (t: Tab) => void;
  onResetCompPage: () => void;
  onProceed: (mode?: ContinueMode) => void;
  agendaView?: AgendaView | null;
  onAgendaViewUpdate?: (view: AgendaView) => void;
  continuePrefs?: ContinuePrefs;
  onContinuePrefsChange?: (next: ContinuePrefs) => void;
  onWaitMinutes?: (minutes: number) => void;
  onSave: () => void;
  onFind: () => void;
  onOptions: () => void;
  onSaves: () => void;
  onAi: () => void;
  onStudio: () => void;
  onExit: () => void;
  onDeadlineDay: () => void;
  onReload: () => void;
  onOngoing: (o: Ongoing) => void;
  onNotify?: (message: string) => void;
}

/**
 * Theme V3 Dual-Tier Navigation Chrome:
 *   Tier 1: Rich club-coloured (or obsidian) bar with history controls, club crest,
 *           uppercase pillar menus with dropdowns, quick tools, date/countdown & electric Continue CTA.
 *   Tier 2: Deep slate sub-navigation strip with active pillar sections + right-aligned quick bookmarks.
 */
export default function V3TopBar({
  header,
  groups,
  tab,
  busy,
  over,
  saved,
  error,
  isDeadlineDay,
  canBack,
  canForward,
  showLocationBar,
  refresh,
  onBack,
  onForward,
  onGo,
  onResetCompPage,
  onProceed,
  agendaView = null,
  onAgendaViewUpdate,
  continuePrefs = DEFAULT_CONTINUE_PREFS,
  onContinuePrefsChange = () => {},
  onWaitMinutes,
  onSave,
  onFind,
  onOptions,
  onSaves,
  onAi,
  onStudio,
  onExit,
  onDeadlineDay,
  onReload,
  onOngoing,
  onNotify,
}: V3TopBarProps) {
  const [prefs] = usePrefs();
  const [openMenu, setOpenMenu] = useState<string | null>(null);
  const [toolsOpen, setToolsOpen] = useState(false);
  const [subMoreOpen, setSubMoreOpen] = useState(false);
  const [compactTools, setCompactTools] = useState(false);
  const [visibleCount, setVisibleCount] = useState(groups.length);
  const [visibleSubCount, setVisibleSubCount] = useState<number>(99);
  const navRef = useRef<HTMLDivElement>(null);
  const topbarRef = useRef<HTMLDivElement>(null);
  const histRef = useRef<HTMLDivElement>(null);
  const crestRef = useRef<HTMLButtonElement>(null);
  const rightRef = useRef<HTMLDivElement>(null);
  const pillarElsRef = useRef<Map<string, HTMLDivElement>>(new Map());
  const widthCacheRef = useRef<Map<string, number>>(new Map());
  const subBarRef = useRef<HTMLDivElement>(null);
  const subPillarRef = useRef<HTMLSpanElement>(null);
  const subRightRef = useRef<HTMLDivElement>(null);
  const subLinkElsRef = useRef<Map<string, HTMLButtonElement>>(new Map());
  const subWidthCacheRef = useRef<Map<string, number>>(new Map());

  const groupBadgeSignature = useMemo(
    () => groups.map((g) => `${g.key}:${g.label}:${groupBadgeCount(g.items)}`).join("|"),
    [groups],
  );

  const recomputeOverflow = useCallback(() => {
    const bar = topbarRef.current;
    const right = rightRef.current;
    if (!bar || !right) return;

    const barWidth = bar.clientWidth;
    if (barWidth <= 0) return;

    const nextCompact = shouldCompactUtilityTools(barWidth);
    setCompactTools((prev) => (prev === nextCompact ? prev : nextCompact));

    const compactPillars = barWidth <= 1480;
    const styleBucket = compactPillars ? "c" : "f";

    // Measure every currently rendered pillar and cache by key + badge + style bucket.
    const widths: number[] = groups.map((g) => {
      const badge = groupBadgeCount(g.items);
      const cacheKey = `${g.key}:${badge}:${styleBucket}`;
      const el = pillarElsRef.current.get(g.key);
      if (el && el.offsetWidth > 0) {
        widthCacheRef.current.set(cacheKey, el.offsetWidth);
        return el.offsetWidth;
      }
      const cached = widthCacheRef.current.get(cacheKey);
      if (cached !== undefined) return cached;
      return estimatePillarWidth(g.label, badge, compactPillars);
    });

    const cs = window.getComputedStyle(bar);
    const padX = (parseFloat(cs.paddingLeft) || 0) + (parseFloat(cs.paddingRight) || 0);
    const barGap = parseFloat(cs.columnGap || cs.gap) || 10;
    const histW = histRef.current?.offsetWidth ?? 56;
    const crestW = crestRef.current?.offsetWidth ?? 32;
    const leftChrome = histW + crestW + 16; // two 8px gaps inside .v3-tb-left
    const rightW = right.offsetWidth;
    const available = Math.max(0, barWidth - padX - barGap - leftChrome - rightW - TOPBAR_SAFETY_GAP);

    const nextVisible = computeVisiblePillarCount(available, widths, {
      itemGap: 2,
      moreButtonWidth: compactPillars ? 78 : 88,
      minVisible: 1,
    });
    setVisibleCount((prev) => (prev === nextVisible ? prev : nextVisible));
  }, [groups]);

  useLayoutEffect(() => {
    recomputeOverflow();
  }, [recomputeOverflow, groupBadgeSignature, compactTools, error, isDeadlineDay, header.date, busy, prefs.uiZoom, prefs.v3Scaling, prefs.v4Scaling]);

  useEffect(() => {
    const bar = topbarRef.current;
    const right = rightRef.current;
    if (!bar) return;

    let rafId = 0;
    const schedule = () => {
      window.cancelAnimationFrame(rafId);
      rafId = window.requestAnimationFrame(() => recomputeOverflow());
    };

    const ro = typeof ResizeObserver !== "undefined" ? new ResizeObserver(schedule) : null;
    ro?.observe(bar);
    if (right) ro?.observe(right);
    window.addEventListener("resize", schedule);

    return () => {
      window.cancelAnimationFrame(rafId);
      ro?.disconnect();
      window.removeEventListener("resize", schedule);
    };
  }, [recomputeOverflow]);

  useEffect(() => {
    const close = (e: MouseEvent) => {
      if (navRef.current && !navRef.current.contains(e.target as Node)) {
        setOpenMenu(null);
        setToolsOpen(false);
        setSubMoreOpen(false);
      }
    };
    const esc = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setOpenMenu(null);
        setToolsOpen(false);
        setSubMoreOpen(false);
      }
    };
    document.addEventListener("mousedown", close);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("mousedown", close);
      document.removeEventListener("keydown", esc);
    };
  }, []);

  const activeGroup = useMemo(
    () => groups.find((g) => g.items.some((i) => itemOwnsTab(i, tab))) ?? groups[0] ?? null,
    [groups, tab],
  );

  const activePillarKeys = useMemo(() => {
    const keys = new Set<string>();
    const collect = (items: NavItem[]) => {
      for (const it of items) {
        keys.add(it.key);
        if (it.children) collect(it.children);
        if (it.subtabs) {
          for (const st of it.subtabs) keys.add(st.key);
        }
      }
    };
    if (activeGroup) collect(activeGroup.items);
    return keys;
  }, [activeGroup]);

  const flatScreens = useMemo(() => allNavScreens(groups), [groups]);

  // Quick-access icon bookmarks on the right of Tier 2 (hide whichever bookmark duplicates the active pillar).
  const bookmarks = useMemo(() => {
    const defaultKeys: { key: Tab; label: string; icon: string }[] = [
      { key: "inbox", label: "Messages", icon: "inbox" },
      { key: "squad", label: "First Team", icon: "squad" },
      { key: "tactics", label: "Tactics", icon: "tactics" },
      { key: "recruitment", label: "Transfers", icon: "transfers" },
      { key: "competitions", label: "Competitions", icon: "cups" },
    ];
    const byKey = new Map(flatScreens.map((s) => [s.key, s]));
    const pinned = prefs.pins
      .map((k) => byKey.get(k as Tab))
      .filter((s): s is NonNullable<typeof s> => !!s)
      .slice(0, 5)
      .map((s) => ({ key: s.key, label: s.label, icon: s.icon, badge: s.badge }));

    const base =
      pinned.length > 0
        ? pinned
        : defaultKeys
            .filter((d) => byKey.has(d.key))
            .map((d) => ({
              key: d.key,
              label: d.label,
              icon: d.icon,
              badge: byKey.get(d.key)?.badge,
            }));

    return filterQuickBookmarks(base, activePillarKeys);
  }, [flatScreens, prefs.pins, activePillarKeys]);

  const activeItem = useMemo(
    () => activeGroup?.items.find((i) => itemOwnsTab(i, tab)) ?? null,
    [activeGroup, tab],
  );

  // Flatten Tier-2 links (section items + active item's subtabs) for unified ResizeObserver overflow handling.
  type SubLinkEntry = {
    id: string;
    targetKey: Tab;
    label: string;
    badge?: number | string;
    tip?: string;
    active: boolean;
    isSubtab: boolean;
    sepBefore?: boolean;
  };

  const subLinkEntries = useMemo<SubLinkEntry[]>(() => {
    const out: SubLinkEntry[] = [];
    if (activeGroup) {
      for (const it of activeGroup.items) {
        out.push({
          id: `item:${it.id ?? it.key}`,
          targetKey: firstLeafKey(it),
          label: it.key === "home" ? "Overview" : it.label,
          badge: it.badge,
          tip: it.tip,
          active: itemOwnsTab(it, tab),
          isSubtab: false,
        });
      }
    }
    if (activeItem?.subtabs && activeItem.subtabs.length > 1) {
      activeItem.subtabs.forEach((st, idx) => {
        out.push({
          id: `sub:${st.key}`,
          targetKey: st.key,
          label: st.label,
          badge: st.badge,
          tip: st.tip,
          active: tab === st.key,
          isSubtab: true,
          sepBefore: idx === 0,
        });
      });
    }
    return out;
  }, [activeGroup, activeItem, tab]);

  const subEntriesSignature = useMemo(
    () => subLinkEntries.map((e) => `${e.id}:${e.label}:${e.badge ?? ""}`).join("|"),
    [subLinkEntries],
  );

  const recomputeSubOverflow = useCallback(() => {
    const subBar = subBarRef.current;
    const subRight = subRightRef.current;
    if (!subBar || !subRight) return;
    const barW = subBar.clientWidth;
    if (barW <= 0) return;

    const cs = window.getComputedStyle(subBar);
    const padX = (parseFloat(cs.paddingLeft) || 0) + (parseFloat(cs.paddingRight) || 0);
    const gap = parseFloat(cs.columnGap || cs.gap) || 12;
    const pillarW = subPillarRef.current ? subPillarRef.current.offsetWidth + 14 : 0;
    const rightW = subRight.offsetWidth;
    const available = Math.max(0, barW - padX - gap - pillarW - rightW - 10);

    const widths = subLinkEntries.map((entry) => {
      const cacheKey = `${entry.id}:${entry.badge ?? ""}`;
      const el = subLinkElsRef.current.get(entry.id);
      const sepExtra = entry.sepBefore ? 14 : 0;
      if (el && el.offsetWidth > 0) {
        const w = el.offsetWidth + sepExtra;
        subWidthCacheRef.current.set(cacheKey, w);
        return w;
      }
      const cached = subWidthCacheRef.current.get(cacheKey);
      if (cached !== undefined) return cached;
      return estimateSubLinkWidth(entry.label, Number(entry.badge) || 0) + sepExtra;
    });

    const nextVisible = computeVisibleSubLinkCount(available, widths, {
      itemGap: 2,
      moreButtonWidth: 74,
      minVisible: 2,
    });
    setVisibleSubCount((prev) => (prev === nextVisible ? prev : nextVisible));
  }, [subLinkEntries]);

  useLayoutEffect(() => {
    recomputeSubOverflow();
  }, [recomputeSubOverflow, subEntriesSignature, bookmarks.length, showLocationBar, prefs.uiZoom, prefs.v3Scaling, prefs.v4Scaling]);

  useEffect(() => {
    const subBar = subBarRef.current;
    const subRight = subRightRef.current;
    if (!subBar) return;
    let rafId = 0;
    const schedule = () => {
      window.cancelAnimationFrame(rafId);
      rafId = window.requestAnimationFrame(() => recomputeSubOverflow());
    };
    const ro = typeof ResizeObserver !== "undefined" ? new ResizeObserver(schedule) : null;
    ro?.observe(subBar);
    if (subRight) ro?.observe(subRight);
    window.addEventListener("resize", schedule);
    return () => {
      window.cancelAnimationFrame(rafId);
      ro?.disconnect();
      window.removeEventListener("resize", schedule);
    };
  }, [recomputeSubOverflow]);

  const next = header.next_fixture;
  const nextOpp = next ? (next.home_id === header.club_id ? next.away : next.home) : null;
  const nextDays = next ? daysBetween(header.date, next.date) : null;

  const navigate = (t: Tab) => {
    if (t === "competitions") onResetCompPage();
    setOpenMenu(null);
    setToolsOpen(false);
    onGo(t);
  };

  const clampedVisible = Math.max(1, Math.min(groups.length, visibleCount));
  const visibleGroups = groups.slice(0, clampedVisible);
  const overflowGroups = groups.slice(clampedVisible);
  const overflowHasActive = overflowGroups.some((g) => activeGroup?.key === g.key);
  const overflowBadge = overflowGroups.reduce((sum, g) => sum + groupBadgeCount(g.items), 0);

  return (
    <div className="v3-chrome" ref={navRef}>
      {/* ==================== TIER 1: PRIMARY CLUB BAR ==================== */}
      <div className={`v3-topbar-primary ${compactTools ? "is-compact-tools" : ""}`} ref={topbarRef}>
        <div className="v3-tb-left">
          <div className="v3-hist-group" ref={histRef}>
            <button
              type="button"
              className="v3-hist-btn"
              onClick={onBack}
              disabled={!canBack}
              aria-label="Back"
              data-tip="Back (Alt+←)"
            >
              ‹
            </button>
            <button
              type="button"
              className="v3-hist-btn"
              onClick={onForward}
              disabled={!canForward}
              aria-label="Forward"
              data-tip="Forward (Alt+→)"
            >
              ›
            </button>
          </div>

          <button
            type="button"
            className="v3-club-crest-btn"
            ref={crestRef}
            onClick={() => navigate("home")}
            data-tip={`${header.club} — Open Portal Overview`}
            aria-label={`${header.club} Portal`}
          >
            <Crest
              club={header.club_id}
              seed={header.kit.crest}
              primary={header.kit.primary}
              secondary={header.kit.secondary}
              code={header.kit.code}
              size={28}
            />
          </button>

          <nav className="v3-primary-nav" aria-label="Primary navigation">
            {visibleGroups.map((g) => {
              const isCurrent = activeGroup?.key === g.key;
              const isOpen = openMenu === g.key;
              const badge = groupBadgeCount(g.items);
              return (
                <div
                  key={g.key}
                  className={`v3-pillar-wrap ${isOpen ? "open" : ""}`}
                  ref={(el) => {
                    if (el) pillarElsRef.current.set(g.key, el);
                    else pillarElsRef.current.delete(g.key);
                  }}
                >
                  <button
                    type="button"
                    className={`v3-pillar-btn ${isCurrent ? "active" : ""}`}
                    aria-expanded={isOpen}
                    onClick={() => {
                      setToolsOpen(false);
                      if (isCurrent) {
                        setOpenMenu(isOpen ? null : g.key);
                      } else if (g.items[0]) {
                        navigate(firstLeafKey(g.items[0]));
                      }
                    }}
                    onContextMenu={(e) => {
                      e.preventDefault();
                      setToolsOpen(false);
                      setOpenMenu(isOpen ? null : g.key);
                    }}
                    data-tip={g.tip}
                  >
                    <span>{g.label}</span>
                    {badge > 0 && <span className="v3-pillar-badge">{Math.min(badge, 99)}</span>}
                    <span
                      className="v3-pillar-caret"
                      aria-hidden="true"
                      onClick={(e) => {
                        e.stopPropagation();
                        setToolsOpen(false);
                        setOpenMenu(isOpen ? null : g.key);
                      }}
                    >
                      ▾
                    </span>
                  </button>

                  {isOpen && (
                    <div className="v3-pillar-dropdown" role="menu">
                      {g.items.map((it) => {
                        const owned = itemOwnsTab(it, tab);
                        if (it.children && it.children.length > 0) {
                          return (
                            <div key={it.id ?? it.key} className="v3-dd-section">
                              <div className="v3-dd-heading">{it.label}</div>
                              {it.children.map((child) => (
                                <button
                                  key={child.key}
                                  type="button"
                                  role="menuitem"
                                  className={`v3-dd-item ${tab === child.key ? "active" : ""}`}
                                  onClick={() => navigate(child.key)}
                                >
                                  <Icon name={child.icon ?? child.key} size={14} />
                                  <span>{child.label}</span>
                                  {child.badge && <span className="v3-dd-badge">{child.badge}</span>}
                                </button>
                              ))}
                            </div>
                          );
                        }
                        return (
                          <div key={it.id ?? it.key} className="v3-dd-group">
                            <button
                              type="button"
                              role="menuitem"
                              className={`v3-dd-item ${owned ? "active" : ""}`}
                              onClick={() => navigate(it.key)}
                            >
                              <Icon name={it.icon ?? it.key} size={14} />
                              <span>{it.key === "home" ? "Overview" : it.label}</span>
                              {it.badge && <span className="v3-dd-badge">{it.badge}</span>}
                            </button>
                            {it.subtabs && it.subtabs.length > 1 && (
                              <div className="v3-dd-subtabs">
                                {it.subtabs.map((st) => (
                                  <button
                                    key={st.key}
                                    type="button"
                                    className={`v3-dd-sub ${tab === st.key ? "active" : ""}`}
                                    onClick={() => navigate(st.key)}
                                  >
                                    {st.label}
                                  </button>
                                ))}
                              </div>
                            )}
                          </div>
                        );
                      })}
                    </div>
                  )}
                </div>
              );
            })}

            {overflowGroups.length > 0 && (
              <div className={`v3-pillar-wrap v3-more-wrap ${openMenu === "__more__" ? "open" : ""}`}>
                <button
                  type="button"
                  className={`v3-pillar-btn ${overflowHasActive ? "active" : ""}`}
                  aria-expanded={openMenu === "__more__"}
                  aria-haspopup="menu"
                  aria-label={`More sections (${overflowGroups.length})`}
                  onClick={() => {
                    setToolsOpen(false);
                    setOpenMenu(openMenu === "__more__" ? null : "__more__");
                  }}
                  data-tip={`More sections: ${overflowGroups.map((g) => g.label).join(", ")}`}
                >
                  <span>More</span>
                  {overflowBadge > 0 && <span className="v3-pillar-badge">{Math.min(overflowBadge, 99)}</span>}
                  <span className="v3-pillar-caret" aria-hidden="true">
                    ▾
                  </span>
                </button>

                {openMenu === "__more__" && (
                  <div className="v3-pillar-dropdown v3-more-dropdown" role="menu" aria-label="More navigation sections">
                    {overflowGroups.map((g) => {
                      const isCurrent = activeGroup?.key === g.key;
                      const gBadge = groupBadgeCount(g.items);
                      return (
                        <div key={g.key} className="v3-dd-section v3-more-section">
                          <button
                            type="button"
                            role="menuitem"
                            className={`v3-more-pillar-head ${isCurrent ? "active" : ""}`}
                            onClick={() => {
                              if (g.items[0]) navigate(firstLeafKey(g.items[0]));
                            }}
                          >
                            <span>{g.label}</span>
                            {gBadge > 0 && <span className="v3-dd-badge">{Math.min(gBadge, 99)}</span>}
                          </button>
                          {g.items.map((it) => {
                            const owned = itemOwnsTab(it, tab);
                            if (it.children && it.children.length > 0) {
                              return (
                                <div key={it.id ?? it.key} className="v3-more-sub-group">
                                  <div className="v3-dd-heading">{it.label}</div>
                                  {it.children.map((child) => (
                                    <button
                                      key={child.key}
                                      type="button"
                                      role="menuitem"
                                      className={`v3-dd-item ${tab === child.key ? "active" : ""}`}
                                      onClick={() => navigate(child.key)}
                                    >
                                      <Icon name={child.icon ?? child.key} size={14} />
                                      <span>{child.label}</span>
                                      {child.badge && <span className="v3-dd-badge">{child.badge}</span>}
                                    </button>
                                  ))}
                                </div>
                              );
                            }
                            return (
                              <button
                                key={it.id ?? it.key}
                                type="button"
                                role="menuitem"
                                className={`v3-dd-item ${owned ? "active" : ""}`}
                                onClick={() => navigate(it.key)}
                              >
                                <Icon name={it.icon ?? it.key} size={14} />
                                <span>{it.key === "home" ? "Overview" : it.label}</span>
                                {it.badge && <span className="v3-dd-badge">{it.badge}</span>}
                              </button>
                            );
                          })}
                        </div>
                      );
                    })}
                  </div>
                )}
              </div>
            )}
          </nav>
        </div>

        <div className="v3-tb-right" ref={rightRef}>
          {error && <span className="v3-tb-error">{error}</span>}
          {isDeadlineDay && !over && (
            <button
              type="button"
              className="v3-tb-pill deadline"
              onClick={onDeadlineDay}
              data-tip="Enter live hour-by-hour Transfer Deadline Day"
            >
              Deadline Day
            </button>
          )}

          <button
            type="button"
            className="v3-tb-search"
            onClick={onFind}
            data-tip="Search any screen, player or club (Ctrl+K)"
            aria-label="Search (Ctrl+K)"
          >
            <Icon name="tool:search" size={14} />
            <span>Search</span>
          </button>

          <div className="v3-tb-tools">
            <button
              type="button"
              className={`v3-icon-btn ${saved ? "is-saved" : ""}`}
              onClick={onSave}
              disabled={busy !== null || over}
              data-tip="Save career (Ctrl+S)"
              aria-label="Save career"
            >
              <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                {saved ? (
                  <path d="M5 13l4 4L19 7" />
                ) : (
                  <>
                    <path d="M5 4h11l3 3v13H5z" />
                    <path d="M8 4v5h7V4M8 20v-6h8v6" />
                  </>
                )}
              </svg>
            </button>
            {compactTools ? (
              <div className={`v3-pillar-wrap v3-tools-menu-wrap ${toolsOpen ? "open" : ""}`}>
                <button
                  type="button"
                  className={`v3-icon-btn ${toolsOpen ? "active" : ""}`}
                  aria-expanded={toolsOpen}
                  aria-haspopup="menu"
                  aria-label="More tools"
                  data-tip="Saved games, Image studio & AI settings"
                  onClick={() => {
                    setOpenMenu(null);
                    setToolsOpen((v) => !v);
                  }}
                >
                  <svg width="15" height="15" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
                    <circle cx="5" cy="12" r="2" />
                    <circle cx="12" cy="12" r="2" />
                    <circle cx="19" cy="12" r="2" />
                  </svg>
                </button>
                {toolsOpen && (
                  <div className="v3-pillar-dropdown v3-tools-dropdown" role="menu" aria-label="More tools">
                    <button
                      type="button"
                      role="menuitem"
                      className="v3-dd-item"
                      onClick={() => {
                        setToolsOpen(false);
                        onSaves();
                      }}
                    >
                      <Icon name="tool:saves" size={14} />
                      <span>Saved games</span>
                    </button>
                    <button
                      type="button"
                      role="menuitem"
                      className="v3-dd-item"
                      onClick={() => {
                        setToolsOpen(false);
                        onStudio();
                      }}
                    >
                      <Icon name="tool:portraits" size={14} />
                      <span>Image studio</span>
                    </button>
                    <button
                      type="button"
                      role="menuitem"
                      className="v3-dd-item"
                      onClick={() => {
                        setToolsOpen(false);
                        onAi();
                      }}
                    >
                      <Icon name="tool:ai" size={14} />
                      <span>AI settings</span>
                    </button>
                  </div>
                )}
              </div>
            ) : (
              <>
                <button type="button" className="v3-icon-btn" onClick={onSaves} data-tip="Saved games (Ctrl+Shift+S)" aria-label="Saved games">
                  <Icon name="tool:saves" size={15} />
                </button>
                <button type="button" className="v3-icon-btn" onClick={onStudio} data-tip="Image studio" aria-label="Image studio">
                  <Icon name="tool:portraits" size={15} />
                </button>
                <button type="button" className="v3-icon-btn" onClick={onAi} data-tip="AI settings" aria-label="AI settings">
                  <Icon name="tool:ai" size={15} />
                </button>
              </>
            )}
            <button type="button" className="v3-icon-btn" onClick={onOptions} data-tip="Options & Theme settings (Ctrl+,)" aria-label="Options">
              <Icon name="tool:options" size={15} />
            </button>
            <button type="button" className="v3-icon-btn" onClick={onExit} disabled={busy !== null} data-tip="Save and exit to start screen" aria-label="Exit">
              <Icon name="tool:exit" size={15} />
            </button>
          </div>

          <div className="v3-date-box">
            <div className="v3-date-meta">
              <strong className="v3-date-main">{niceDate(header.date)}</strong>
              {next && nextOpp && nextDays !== null ? (
                <MatchLink fixture={next.id} played={false} className="v3-date-sub">
                  <span className="v3-date-opp">{nextOpp}</span>
                  <span className={`v3-when ${nextDays <= 0 ? "today" : ""}`}>{whenWord(nextDays)}</span>
                </MatchLink>
              ) : (
                <span className="v3-date-sub muted">No fixture scheduled</span>
              )}
            </div>
            <span className="v3-season-tag" title={`Season ${header.season}/${String((header.season + 1) % 100).padStart(2, "0")}`}>
              S{String(header.season).slice(-2)}
            </span>
          </div>

          <ContinueSplitButton
            view={agendaView}
            header={header}
            busy={busy}
            disabled={over}
            prefs={continuePrefs}
            onPrefsChange={onContinuePrefsChange}
            onAdvance={onProceed}
            onWait={onWaitMinutes}
          />
        </div>
      </div>

      {/* ==================== TIER 2: SUB-NAV & BOOKMARKS ==================== */}
      <div className="v3-topbar-sub" ref={subBarRef}>
        <div className="v3-sub-left">
          {activeGroup && (
            <span className="v3-sub-pillar" ref={subPillarRef}>
              {activeGroup.label}
            </span>
          )}
          <div className="v3-sub-links" role="tablist" aria-label="Section navigation">
            {subLinkEntries.slice(0, visibleSubCount).map((entry) => (
              <span key={entry.id} className="v3-sub-entry-wrap">
                {entry.sepBefore && (
                  <span className="v3-sub-sep" aria-hidden="true">
                    |
                  </span>
                )}
                <button
                  ref={(el) => {
                    if (el) subLinkElsRef.current.set(entry.id, el);
                    else subLinkElsRef.current.delete(entry.id);
                  }}
                  type="button"
                  role="tab"
                  aria-selected={entry.active}
                  className={`v3-sub-link ${entry.isSubtab ? "is-subtab" : ""} ${entry.active ? "active" : ""}`}
                  onClick={() => {
                    setSubMoreOpen(false);
                    navigate(entry.targetKey);
                  }}
                  data-tip={entry.tip}
                >
                  <span>{entry.label}</span>
                  {entry.badge && <span className="v3-sub-badge">{entry.badge}</span>}
                </button>
              </span>
            ))}

            {subLinkEntries.length > visibleSubCount && (() => {
              const hiddenEntries = subLinkEntries.slice(visibleSubCount);
              const anyHiddenActive = hiddenEntries.some((e) => e.active);
              const hiddenBadges = hiddenEntries.reduce((sum, e) => sum + (Number(e.badge) || 0), 0);
              return (
                <div className={`v3-sub-more-wrap ${subMoreOpen ? "open" : ""}`}>
                  <button
                    type="button"
                    className={`v3-sub-link v3-sub-more-btn ${anyHiddenActive ? "active" : ""}`}
                    aria-expanded={subMoreOpen}
                    aria-haspopup="menu"
                    onClick={() => {
                      setOpenMenu(null);
                      setToolsOpen(false);
                      setSubMoreOpen((v) => !v);
                    }}
                  >
                    <span>More</span>
                    {hiddenBadges > 0 && <span className="v3-sub-badge">{hiddenBadges}</span>}
                    <span className="v3-sub-more-caret" aria-hidden="true">▾</span>
                  </button>
                  {subMoreOpen && (
                    <div className="v3-sub-more-dropdown" role="menu" aria-label="More section tabs">
                      {hiddenEntries.map((entry) => (
                        <button
                          key={entry.id}
                          type="button"
                          role="menuitem"
                          className={`v3-dd-item ${entry.active ? "active" : ""}`}
                          onClick={() => {
                            setSubMoreOpen(false);
                            navigate(entry.targetKey);
                          }}
                        >
                          <span>{entry.label}</span>
                          {entry.badge && <span className="v3-dd-badge">{entry.badge}</span>}
                        </button>
                      ))}
                    </div>
                  )}
                </div>
              );
            })()}
          </div>
        </div>

        <div className="v3-sub-right" ref={subRightRef}>
          <div className="v3-bookmarks" aria-label="Quick bookmarks">
            {bookmarks.map((bm) => (
              <button
                key={bm.key}
                type="button"
                className={`v3-bm-icon ${tab === bm.key ? "active" : ""}`}
                onClick={() => navigate(bm.key)}
                aria-label={bm.badge ? `${bm.label} (${bm.badge})` : bm.label}
                data-tip={bm.label}
              >
                <Icon name={bm.icon} size={14} />
                {bm.badge && <span className="v3-bm-dot-badge">{bm.badge}</span>}
              </button>
            ))}
          </div>
          {showLocationBar && (
            <div className="v3-loc-slot">
              <LocationBar
                refresh={refresh}
                onChange={onReload}
                onOpen={() => navigate("location")}
                onOngoing={onOngoing}
                onGoToMatch={() => onProceed("matchday")}
                onNotify={onNotify}
                externalView={agendaView}
                onViewUpdate={onAgendaViewUpdate}
                compact
              />
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
