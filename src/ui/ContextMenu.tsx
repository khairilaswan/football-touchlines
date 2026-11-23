import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { api } from "../api";
import type { Id } from "../types";
import { useGameNav } from "./GameNav";
import { openPage } from "../intl/NationLink";
import { isFollowed, toggleFollow } from "./FollowStore";

interface MenuItem {
  label: string;
  action: () => void;
  danger?: boolean;
}

interface MenuState {
  x: number;
  y: number;
  title: string;
  items: MenuItem[];
}

/**
 * Disables the native WebView right-click menu (preventing accidental page
 * refresh/restarts) while keeping native copy/paste inside text inputs, and
 * shows a viewport-clamped in-game context menu tailored to whatever player,
 * club, competition, nation, or screen area was right-clicked.
 */
export default function ContextMenu({ onNavigate }: { onNavigate?: (tab: string) => void }) {
  const nav = useGameNav();
  const [menu, setMenu] = useState<MenuState | null>(null);
  const [pos, setPos] = useState<{ x: number; y: number } | null>(null);
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const onContext = (e: MouseEvent) => {
      const target = e.target as HTMLElement | null;
      // Preserve native copy/paste inside editable inputs and textareas.
      if (target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.isContentEditable)) {
        return;
      }
      e.preventDefault();

      const items: MenuItem[] = [];
      let title = "Quick Actions";

      const playerEl = target?.closest<HTMLElement>("[data-ctx-player]");
      const clubEl = target?.closest<HTMLElement>("[data-ctx-club]");
      const compEl = target?.closest<HTMLElement>("[data-ctx-comp], [data-ctx-intl-comp]");
      const nationEl = target?.closest<HTMLElement>("[data-ctx-nation]");

      if (playerEl && nav) {
        const pid = Number(playerEl.dataset.ctxPlayer) as Id;
        const label = playerEl.dataset.ctxLabel || "Player";
        title = label;
        items.push({ label: "View Player Profile", action: () => nav.openPlayer(pid) });
        if (nav.openCompare) {
          items.push({ label: "Compare Player…", action: () => nav.openCompare?.(pid) });
        }
        if (nav.openChat) {
          items.push({ label: "Talk / Chat with Player", action: () => nav.openChat?.({ kind: "player", id: pid }) });
        }
        if (nav.openApproach) {
          items.push({ label: "Approach / Contract Offer", action: () => nav.openApproach?.(pid) });
        }
        items.push({
          label: "Toggle Shortlist",
          action: () => {
            void api.toggleShortlist(pid).catch(() => {});
          },
        });
        items.push({
          label: isFollowed("player", pid) ? "★ Unfollow Player" : "☆ Follow Player",
          action: () => toggleFollow("player", pid, label),
        });
      } else if (clubEl && nav) {
        const cid = Number(clubEl.dataset.ctxClub) as Id;
        const label = clubEl.dataset.ctxLabel || "Club";
        title = label;
        items.push({ label: "View Club Page", action: () => nav.openClub(cid) });
        items.push({
          label: isFollowed("club", cid) ? "★ Unfollow Club" : "☆ Follow Club",
          action: () => toggleFollow("club", cid, label),
        });
        if (onNavigate) {
          items.push({ label: "League Tables", action: () => onNavigate("tables") });
          items.push({ label: "Fixtures", action: () => onNavigate("fixtures") });
        }
      } else if (compEl && nav?.openCompetition) {
        const cid = compEl.dataset.ctxComp ? (Number(compEl.dataset.ctxComp) as Id) : null;
        const ik = compEl.dataset.ctxIntlComp || null;
        const label = compEl.dataset.ctxLabel || "Competition";
        title = label;
        items.push({ label: "Open Competition Details", action: () => nav.openCompetition?.(cid, ik) });
        if (cid) {
          items.push({
            label: isFollowed("competition", cid) ? "★ Unfollow Competition" : "☆ Follow Competition",
            action: () => toggleFollow("competition", cid, label),
          });
        }
        if (onNavigate) {
          items.push({ label: "Cups & European Comps", action: () => onNavigate("cups") });
        }
      } else if (nationEl) {
        const code = nationEl.dataset.ctxNation!;
        const label = nationEl.dataset.ctxLabel || code;
        title = label;
        items.push({ label: "Open National Team Page", action: () => openPage("international", { nation: code }) });
        items.push({ label: "World Ranking", action: () => openPage("international", {}) });
      }

      if (onNavigate) {
        if (items.length === 0) {
          items.push(
            { label: "Home", action: () => onNavigate("home") },
            { label: "Inbox", action: () => onNavigate("inbox") },
            { label: "Squad", action: () => onNavigate("squad") },
            { label: "Tactics", action: () => onNavigate("tactics") },
            { label: "Fixtures", action: () => onNavigate("fixtures") },
            { label: "Cups & Europe", action: () => onNavigate("cups") },
          );
          if (nav?.openHoliday) {
            items.push({ label: "Go on Vacation…", action: () => nav.openHoliday?.() });
          }
        }
      }

      if (items.length > 0) {
        setMenu({ x: e.clientX, y: e.clientY, title, items });
        setPos({ x: e.clientX, y: e.clientY });
      }
    };

    const close = () => {
      setMenu(null);
      setPos(null);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") close();
    };

    window.addEventListener("contextmenu", onContext);
    window.addEventListener("click", close);
    window.addEventListener("scroll", close, true);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("contextmenu", onContext);
      window.removeEventListener("click", close);
      window.removeEventListener("scroll", close, true);
      window.removeEventListener("keydown", onKey);
    };
  }, [nav, onNavigate]);

  useLayoutEffect(() => {
    if (!menu || !ref.current) return;
    const r = ref.current.getBoundingClientRect();
    const pad = 8;
    const x = Math.max(pad, Math.min(window.innerWidth - r.width - pad, menu.x));
    const y = Math.max(pad, Math.min(window.innerHeight - r.height - pad, menu.y));
    setPos({ x, y });
  }, [menu]);

  if (!menu || !pos) return null;

  return createPortal(
    <div
      ref={ref}
      className="ctx-menu"
      style={{ left: pos.x, top: pos.y }}
      role="menu"
      onClick={(e) => e.stopPropagation()}
      onContextMenu={(e) => e.preventDefault()}
    >
      <div className="ctx-menu-head">{menu.title}</div>
      {menu.items.map((item, i) => (
        <button
          key={i}
          type="button"
          className={`ctx-menu-item ${item.danger ? "danger" : ""}`}
          role="menuitem"
          onClick={() => {
            setMenu(null);
            item.action();
          }}
        >
          {item.label}
        </button>
      ))}
    </div>,
    document.body,
  );
}
