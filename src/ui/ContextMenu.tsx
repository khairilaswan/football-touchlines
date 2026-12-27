import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { api, niceDate } from "../api";
import type { Id } from "../types";
import { useGameNav } from "./GameNav";
import { openPage } from "../intl/NationLink";
import { isFollowed, toggleFollow } from "./FollowStore";
import { isActivelyScouting } from "./PlayerHighlightStore";

type MenuEntry =
  | { kind: "item"; label: string; action: () => void; danger?: boolean }
  | { kind: "sep" };

interface MenuState {
  x: number;
  y: number;
  title: string;
  subtitle?: string;
  items: MenuEntry[];
}

/**
 * Rule #15: Universal Smart Right-Click Context Menu.
 * Disables the native WebView right-click menu (preventing accidental page
 * refresh/restarts) while keeping native copy/paste inside text inputs, and
 * shows a viewport-clamped in-game context menu anywhere in the game,
 * tailored to own players, external players, clubs, competitions, nations,
 * or screen areas.
 */
export default function ContextMenu({
  onNavigate,
  ownPlayerIds,
  onToast,
}: {
  onNavigate?: (tab: string) => void;
  ownPlayerIds?: Set<Id>;
  onToast?: (msg: string) => void;
}) {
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

      const items: MenuEntry[] = [];
      let title = "Quick Actions";
      let subtitle: string | undefined;

      const playerEl = target?.closest<HTMLElement>("[data-ctx-player]");
      const clubEl = target?.closest<HTMLElement>("[data-ctx-club]");
      const compEl = target?.closest<HTMLElement>("[data-ctx-comp], [data-ctx-intl-comp]");
      const nationEl = target?.closest<HTMLElement>("[data-ctx-nation]");

      if (playerEl && nav) {
        const pid = Number(playerEl.dataset.ctxPlayer) as Id;
        const label = playerEl.dataset.ctxLabel || "Player";
        const isOwn = playerEl.dataset.ctxOwn === "1" || !!ownPlayerIds?.has(pid);
        title = label;
        subtitle = isOwn ? "Your squad" : "External player";

        if (isOwn) {
          items.push({ kind: "item", label: "View Player Profile", action: () => nav.openPlayer(pid) });
          if (nav.openChat) {
            items.push({ kind: "item", label: "Talk / Chat with Player", action: () => nav.openChat?.({ kind: "player", id: pid }) });
          }
          if (nav.openApproach) {
            items.push({ kind: "item", label: "Contract & Transfer Status", action: () => nav.openApproach?.(pid) });
          }
          if (nav.openCompare) {
            items.push({ kind: "item", label: "Compare Player…", action: () => nav.openCompare?.(pid) });
          }
          items.push({ kind: "sep" });
          const moveSquad = (team: "senior" | "reserve" | "youth") => {
            void api
              .setPlayerSquad(pid, team)
              .then((msg) => {
                onToast?.(msg);
                window.dispatchEvent(new CustomEvent("fsw-squad-changed"));
              })
              .catch((err) => onToast?.(String(err)));
          };
          items.push({ kind: "item", label: "Move to First Team", action: () => moveSquad("senior") });
          items.push({ kind: "item", label: "Move to U21 / Reserves", action: () => moveSquad("reserve") });
          items.push({ kind: "item", label: "Move to U18 Squad", action: () => moveSquad("youth") });
          items.push({ kind: "sep" });
          if (nav.openKickfeed) {
            items.push({ kind: "item", label: "Show Kickfeed Account", action: () => nav.openKickfeed?.({ kind: "player", id: pid }) });
          }
          if (nav.openStudio) {
            items.push({ kind: "item", label: "Image Studio Gallery", action: () => nav.openStudio?.({ kind: "player", id: pid }) });
          }
          items.push({
            kind: "item",
            label: isFollowed("player", pid) ? "★ Unfollow Player" : "☆ Follow Player",
            action: () => {
              const now = toggleFollow("player", pid, label);
              onToast?.(now ? `Following ${label}.` : `Unfollowed ${label}.`);
            },
          });
        } else {
          items.push({ kind: "item", label: "View Player Profile", action: () => nav.openPlayer(pid) });
          if (nav.openApproach) {
            items.push({ kind: "item", label: "Make Transfer / Loan Offer", action: () => nav.openApproach?.(pid) });
          }
          if (isActivelyScouting(pid)) {
            items.push({
              kind: "item",
              label: "Scouting in Progress — View Scouting",
              action: () => {
                if (onNavigate) onNavigate("recruitment");
                else onToast?.(`Scouts are already watching ${label}. See Transfers → Scouting.`);
              },
            });
          } else {
            items.push({
              kind: "item",
              label: "Scout Player",
              action: () => {
                void api
                  .scoutPlayer(pid)
                  .then((due) =>
                    onToast?.(
                      due
                        ? `Scout assigned to watch ${label} — report due ${niceDate(due, false)} (see Transfers → Scouting).`
                        : `Scout assigned to watch ${label}.`,
                    ),
                  )
                  .catch((err) => onToast?.(String(err)));
              },
            });
          }
          items.push({
            kind: "item",
            label: "Add / Remove Shortlist",
            action: () => {
              void api
                .toggleShortlist(pid)
                .then(() => onToast?.(`Updated shortlist for ${label}.`))
                .catch((err) => onToast?.(String(err)));
            },
          });
          if (nav.openCompare) {
            items.push({ kind: "item", label: "Compare Player…", action: () => nav.openCompare?.(pid) });
          }
          items.push({ kind: "sep" });
          if (nav.openKickfeed) {
            items.push({ kind: "item", label: "Show Kickfeed Account", action: () => nav.openKickfeed?.({ kind: "player", id: pid }) });
          }
          if (nav.openStudio) {
            items.push({ kind: "item", label: "Image Studio Gallery", action: () => nav.openStudio?.({ kind: "player", id: pid }) });
          }
          items.push({
            kind: "item",
            label: isFollowed("player", pid) ? "★ Unfollow Player" : "☆ Follow Player",
            action: () => {
              const now = toggleFollow("player", pid, label);
              onToast?.(now ? `Following ${label}.` : `Unfollowed ${label}.`);
            },
          });
        }
      } else if (clubEl && nav) {
        const cid = Number(clubEl.dataset.ctxClub) as Id;
        const label = clubEl.dataset.ctxLabel || "Club";
        title = label;
        items.push({ kind: "item", label: "View Club Page", action: () => nav.openClub(cid) });
        if (nav.openKickfeed) {
          items.push({ kind: "item", label: "Show Kickfeed Account", action: () => nav.openKickfeed?.({ kind: "club", id: cid }) });
        }
        if (nav.openStudio) {
          items.push({ kind: "item", label: "Image Studio Gallery", action: () => nav.openStudio?.({ kind: "club", id: cid }) });
        }
        items.push({
          kind: "item",
          label: isFollowed("club", cid) ? "★ Unfollow Club" : "☆ Follow Club",
          action: () => {
            const now = toggleFollow("club", cid, label);
            onToast?.(now ? `Following ${label}.` : `Unfollowed ${label}.`);
          },
        });
        if (onNavigate) {
          items.push({ kind: "sep" });
          items.push({ kind: "item", label: "League Tables", action: () => onNavigate("tables") });
          items.push({ kind: "item", label: "Fixtures", action: () => onNavigate("fixtures") });
        }
      } else if (compEl && nav?.openCompetition) {
        const cid = compEl.dataset.ctxComp ? (Number(compEl.dataset.ctxComp) as Id) : null;
        const ik = compEl.dataset.ctxIntlComp || null;
        const label = compEl.dataset.ctxLabel || "Competition";
        title = label;
        items.push({ kind: "item", label: "Open Competition Details", action: () => nav.openCompetition?.(cid, ik) });
        if (cid) {
          items.push({
            kind: "item",
            label: isFollowed("competition", cid) ? "★ Unfollow Competition" : "☆ Follow Competition",
            action: () => {
              const now = toggleFollow("competition", cid, label);
              onToast?.(now ? `Following ${label}.` : `Unfollowed ${label}.`);
            },
          });
        }
        if (onNavigate) {
          items.push({ kind: "item", label: "All Competitions Hub", action: () => onNavigate("competitions") });
        }
      } else if (nationEl) {
        const code = nationEl.dataset.ctxNation!;
        const label = nationEl.dataset.ctxLabel || code;
        title = label;
        items.push({ kind: "item", label: "Open National Team Page", action: () => openPage("international", { nation: code }) });
        items.push({ kind: "item", label: "World Ranking", action: () => openPage("international", {}) });
      }

      if (onNavigate && items.length === 0) {
        items.push(
          { kind: "item", label: "Home", action: () => onNavigate("home") },
          { kind: "item", label: "Inbox", action: () => onNavigate("inbox") },
          { kind: "item", label: "Squad", action: () => onNavigate("squad") },
          { kind: "item", label: "Tactics", action: () => onNavigate("tactics") },
          { kind: "item", label: "Competitions", action: () => onNavigate("competitions") },
          { kind: "item", label: "Transfers", action: () => onNavigate("transfers") },
        );
        if (nav?.openHoliday) {
          items.push({ kind: "sep" });
          items.push({ kind: "item", label: "Go on Vacation…", action: () => nav.openHoliday?.() });
        }
      }

      if (items.length > 0) {
        setMenu({ x: e.clientX, y: e.clientY, title, subtitle, items });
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
  }, [nav, onNavigate, ownPlayerIds, onToast]);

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
      <div className="ctx-menu-head">
        <span>{menu.title}</span>
        {menu.subtitle && <small className="ctx-menu-sub">{menu.subtitle}</small>}
      </div>
      {menu.items.map((item, i) =>
        item.kind === "sep" ? (
          <div key={`sep-${i}`} className="ctx-menu-sep" role="separator" />
        ) : (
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
        ),
      )}
    </div>,
    document.body,
  );
}
