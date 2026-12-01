/**
 * Core schema for Developer Studio's customizable UI layout system.
 *
 * A single `LayoutConfig` JSON blueprint describes:
 *  1. The navigation hierarchy (Menus -> Sub-menus -> Items -> Hub Sub-tabs)
 *  2. Custom pages (plus optional override of the Home desk), each with
 *     1..N tabs and a 12-column responsive grid of widgets / modules
 *  3. Shell & visual overrides (sidebar placement/width, header items,
 *     density, card radius, optional color overrides)
 */

export const LAYOUT_SCHEMA_VERSION = 2;

export type LayoutScope = "global" | "career";

export type ColSpan = 3 | 4 | 6 | 8 | 9 | 12;

export interface MenuSubTabConfig {
  /** Target screen key (e.g. "squad", "page:medical", "an:match", or "custom:my-page"). */
  target: string;
  /** Optional label override for the horizontal hub tab. */
  label?: string;
  hidden?: boolean;
}

export interface MenuItemConfig {
  kind: "item";
  id: string;
  /** Primary target screen or custom page key (`custom:<id>`). */
  target: string;
  /** Optional display label override. */
  label?: string;
  /** Icon name from ui/icons.tsx. */
  icon?: string;
  /** Hover tooltip override. */
  tip?: string;
  hidden?: boolean;
  /** Optional horizontal sub-tabs grouped under this hub item. */
  subtabs?: MenuSubTabConfig[];
}

export interface MenuSubMenuConfig {
  kind: "submenu";
  id: string;
  label: string;
  icon: string;
  tip?: string;
  hidden?: boolean;
  /** Whether the sub-menu starts expanded in the sidebar. */
  defaultOpen?: boolean;
  items: MenuItemConfig[];
}

export type MenuEntryConfig = MenuItemConfig | MenuSubMenuConfig;

export interface MenuGroupConfig {
  id: string;
  label: string;
  icon: string;
  tip: string;
  hidden?: boolean;
  items: MenuEntryConfig[];
}

export interface PageModuleConfig {
  id: string;
  /**
   * Module identifier from catalog.ts:
   * - `widget:<id>` (compact dashboard widget)
   * - `analytics:<id>` (live analytics module)
   * - `page:<key>` (Rust core page embedded in card)
   * - `screen:<tab>` (full React screen embedded in card)
   */
  moduleKey: string;
  /** Width out of 12 grid columns (3=1/4, 4=1/3, 6=1/2, 8=2/3, 9=3/4, 12=Full). */
  colSpan: ColSpan;
  /** Optional custom title shown in the module card header. */
  title?: string;
  /** Hide the outer card title bar (useful for widgets that draw their own header). */
  hideHeader?: boolean;
  /** Tighter spacing inside this module card. */
  compact?: boolean;
  /** Optional max height in pixels (scrolls internally when set). */
  maxHeight?: number | null;
  /** Module-specific configuration (row limits, quick links, notes text, etc.). */
  opts?: Record<string, unknown>;
}

export interface CustomPageTabConfig {
  id: string;
  label: string;
  modules: PageModuleConfig[];
}

export interface CustomPageConfig {
  /** Page identifier. Navigation key is `custom:<id>` (except `"home"` overrides Home). */
  id: string;
  title: string;
  subtitle?: string;
  icon: string;
  tip?: string;
  gap?: "sm" | "md" | "lg";
  tabs: CustomPageTabConfig[];
}

export interface ShellConfig {
  layoutMode: "inherit" | "classic" | "topbar" | "compact" | "mirror" | "comfort";
  sidebarWidth: number;
  menuMode: "inherit" | "simple" | "full";
  showClubBrand: boolean;
  showSearch: boolean;
  showPins: boolean;
  showSidebarStats: boolean;
  showSidebarTools: boolean;
  showMenuModeSwitch: boolean;
  showHeaderHistory: boolean;
  showHeaderSubtitle: boolean;
  showHeaderSave: boolean;
  showHeaderDate: boolean;
  showLocationBar: boolean;
  contentDensity: "compact" | "normal" | "comfortable";
  contentMaxWidth: number | null;
  cardRadius: number;
  /** Empty string uses the active theme's default accent color. */
  accentOverride: string;
  /** Empty string uses the active theme's default sidebar background. */
  sidebarBgOverride: string;
}

export interface LayoutConfig {
  version: number;
  name?: string;
  menus: MenuGroupConfig[];
  pages: Record<string, CustomPageConfig>;
  /** When true, the built-in Home screen renders `pages["home"]` instead of stock HomePanel. */
  customizeHome: boolean;
  shell: ShellConfig;
}

export interface LayoutPreset {
  format: 1;
  name: string;
  description: string;
  author: string;
  tags: string[];
  saved: string;
  builtin?: boolean;
  layout: LayoutConfig;
}

export interface LayoutPresetSummary {
  name: string;
  description: string;
  author: string;
  tags: string[];
  saved: string;
  menu_count: number;
  page_count: number;
  builtin?: boolean;
}

export interface LayoutBootstrap {
  global: LayoutConfig | null;
  global_preset: string | null;
  career_id: string | null;
  career_override: LayoutConfig | null;
  career_preset: string | null;
  folder: string;
}
