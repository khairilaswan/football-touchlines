import type { CareerHeader } from "../types";
import type { Tab } from "../screens/career/CareerScreen";
import { allNavScreens, rawScreens, type FlatScreen, type NavGroup, type NavItem, type NavSubTab } from "../screens/career/nav";
import type { CustomPageConfig, LayoutConfig, MenuEntryConfig, MenuItemConfig } from "./types";

function sumBadges(badges: (string | undefined)[]): string | undefined {
  const total = badges.reduce((sum, b) => sum + (Number(b) || 0), 0);
  return total > 0 ? String(Math.min(total, 99)) : undefined;
}

interface ResolvedTarget {
  key: Tab;
  label: string;
  tip: string;
  icon: string;
  badge?: string;
}

/**
 * Compiles a developer `LayoutConfig` against the current career seat/role rules
 * into live `NavGroup[]` for SideMenu + full reachable screen list for Ctrl+K,
 * Inbox links, shortcuts, and the AI assistant.
 */
export function resolveLayoutNav(
  layout: LayoutConfig,
  header: CareerHeader,
  devStudioEnabled: boolean,
): { groups: NavGroup[]; reachable: FlatScreen[] } {
  const raw = rawScreens(header);
  const rawMap = new Map<string, ResolvedTarget>();
  for (const r of raw) {
    rawMap.set(r.item.key, {
      key: r.item.key,
      label: r.item.label,
      tip: r.item.tip,
      icon: r.item.icon ?? r.item.key,
      badge: r.item.badge,
    });
  }

  // Register every custom page (`custom:<id>`) as a valid target.
  const pageMap = new Map<string, CustomPageConfig>();
  for (const [id, page] of Object.entries(layout.pages ?? {})) {
    if (id === "home") continue;
    pageMap.set(`custom:${id}`, page);
  }

  const resolveTarget = (target: string): ResolvedTarget | null => {
    if (target === "devstudio" && !devStudioEnabled) return null;
    const builtIn = rawMap.get(target);
    if (builtIn) {
      if (target === "home" && layout.customizeHome && layout.pages.home) {
        return {
          ...builtIn,
          label: layout.pages.home.title || builtIn.label,
          icon: layout.pages.home.icon || builtIn.icon,
          tip: layout.pages.home.tip || builtIn.tip,
        };
      }
      return builtIn;
    }
    const custom = pageMap.get(target);
    if (custom) {
      return {
        key: target as Tab,
        label: custom.title || custom.id,
        tip: custom.tip || custom.subtitle || `Custom page: ${custom.title}`,
        icon: custom.icon || "grid",
      };
    }
    return null;
  };

  let devStudioPlaced = false;
  const markSeen = (key: string) => {
    if (key === "devstudio") devStudioPlaced = true;
  };

  const resolveItem = (cfg: MenuItemConfig): NavItem | null => {
    if (cfg.hidden) return null;

    if (cfg.subtabs && cfg.subtabs.length > 0) {
      const available: NavSubTab[] = [];
      const seenTabs = new Set<string>();
      for (const st of cfg.subtabs) {
        if (st.hidden || seenTabs.has(st.target)) continue;
        const t = resolveTarget(st.target);
        if (!t) continue;
        seenTabs.add(t.key);
        markSeen(t.key);
        available.push({
          key: t.key,
          label: st.label?.trim() || t.label,
          tip: t.tip,
          badge: t.badge,
        });
      }
      if (available.length === 0) {
        // Fall back to primary target if all subtabs were filtered out by seat rules.
        const primaryOnly = resolveTarget(cfg.target);
        if (!primaryOnly) return null;
        markSeen(primaryOnly.key);
        return {
          id: cfg.id,
          key: primaryOnly.key,
          label: cfg.label?.trim() || primaryOnly.label,
          icon: cfg.icon || primaryOnly.icon,
          tip: cfg.tip?.trim() || primaryOnly.tip,
          badge: primaryOnly.badge,
        };
      }
      const primary = available[0];
      const isSingle = available.length === 1;
      return {
        id: cfg.id,
        key: primary.key,
        label: cfg.label?.trim() || primary.label,
        icon: cfg.icon || primary.key,
        tip: cfg.tip?.trim() || primary.tip,
        badge: sumBadges(available.map((s) => s.badge)),
        subtabs: isSingle ? undefined : available,
      };
    }

    const t = resolveTarget(cfg.target);
    if (!t) return null;
    markSeen(t.key);
    return {
      id: cfg.id,
      key: t.key,
      label: cfg.label?.trim() || t.label,
      icon: cfg.icon || t.icon,
      tip: cfg.tip?.trim() || t.tip,
      badge: t.badge,
    };
  };

  const resolveEntry = (entry: MenuEntryConfig): NavItem | null => {
    if (entry.hidden) return null;
    if (entry.kind === "submenu") {
      const children = entry.items.map(resolveItem).filter((x): x is NavItem => !!x);
      if (children.length === 0) return null;
      return {
        id: entry.id,
        key: children[0].key,
        label: entry.label || "Sub-menu",
        icon: entry.icon || "folder",
        tip: entry.tip || entry.label,
        badge: sumBadges(children.map((c) => c.badge)),
        children,
        defaultOpen: entry.defaultOpen,
      };
    }
    return resolveItem(entry);
  };

  const groups: NavGroup[] = [];
  for (const g of layout.menus) {
    if (g.hidden) continue;
    const items = g.items.map(resolveEntry).filter((x): x is NavItem => !!x);
    if (items.length === 0) continue;
    groups.push({
      key: g.id,
      label: g.label,
      icon: g.icon || "grid",
      tip: g.tip || g.label,
      items,
    });
  }

  // Anti-lockout safety: never allow developer to accidentally lose access to Dev Studio.
  if (devStudioEnabled && !devStudioPlaced) {
    const devItem: NavItem = {
      id: "__safety_devstudio",
      key: "devstudio",
      label: "Developer Studio",
      icon: "devstudio",
      tip: "Safety link: Developer Studio is always kept accessible while enabled",
    };
    if (groups.length > 0) {
      groups[groups.length - 1].items.push(devItem);
    } else {
      groups.push({
        key: "developer",
        label: "Developer",
        icon: "devstudio",
        tip: "Developer tools",
        items: [devItem],
      });
    }
  }

  // Build reachable list: everything in menus PLUS any hidden/unplaced built-in screens
  // and custom pages so Ctrl+K, Inbox links, Assistant, and shortcuts always work.
  const reachable = allNavScreens(groups);
  const seenKeys = new Set<string>(reachable.map((s) => s.key));

  for (const r of raw) {
    if (seenKeys.has(r.item.key)) continue;
    seenKeys.add(r.item.key);
    reachable.push({
      key: r.item.key,
      label: r.item.label,
      where: "Unlisted",
      tip: r.item.tip,
      icon: r.item.icon ?? r.item.key,
      badge: r.item.badge,
    });
  }
  for (const [key, page] of pageMap.entries()) {
    if (seenKeys.has(key)) continue;
    seenKeys.add(key);
    reachable.push({
      key: key as Tab,
      label: page.title || page.id,
      where: "Custom Pages",
      tip: page.tip || page.subtitle || `Custom page: ${page.title}`,
      icon: page.icon || "grid",
    });
  }

  return { groups, reachable };
}
