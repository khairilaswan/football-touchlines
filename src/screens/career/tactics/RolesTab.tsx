import { useEffect, useMemo, useState } from "react";
import type {
  Catalogue,
  FitCandidate,
  Id,
  PersonalizedPlan,
  Position,
  RoleEntry,
  SlotPlan,
  SquadRow,
  Tactic,
  TacticView,
  TacticalRole,
} from "../../../types";
import Face, { lookFromSeed } from "../../../components/Face";
import PortraitFrame from "../../../studio/PortraitFrame";
import { formatAttr, usePrefs } from "../../../ui/prefs";
import { Familiarity, FitDots, fitWord } from "./controls";
import { StarMeter } from "./TacticsV3Popovers";
import { defaultPlayerInstructions, getPlayerInstructionItems } from "./instructionConflicts";
import PlayerInstructionsModal from "./PlayerInstructionsModal";
import {
  dutyLabel,
  getActiveIpDuty,
  getActiveOopDuty,
  getAllowedIpDuties,
  getAllowedOopDuties,
  getDefaultIpDuty,
  getDefaultOopDuty,
  getDutyDescription,
  getDutyDisplay,
} from "./roleDuties";
import "./roles-fm.css";

type Sub = "player" | "fit" | "guide";

/** The groups the role guide lists roles under, in pitch order. */
const LINES: [string, Position[]][] = [
  ["Goalkeepers", ["GK"]],
  ["Centre-backs", ["CB"]],
  ["Full-backs and wing-backs", ["LB", "RB"]],
  ["Defensive midfield", ["DM"]],
  ["Central midfield", ["CM"]],
  ["Attacking midfield", ["AM"]],
  ["Wide players", ["LW", "RW"]],
  ["Forwards", ["ST"]],
];

const PHASE: Record<string, string> = {
  both: "With and without the ball",
  in_possession: "With the ball",
  out_of_possession: "Without the ball",
};

const POS_FULL: Record<Position, string> = {
  GK: "Goalkeeper",
  LB: "Full-Back (Left)",
  CB: "Defender (Center)",
  RB: "Full-Back (Right)",
  DM: "Defensive Midfielder",
  CM: "Midfielder (Center)",
  AM: "Attacking Midfielder (Center)",
  LW: "Attacking Midfielder (Left)",
  RW: "Attacking Midfielder (Right)",
  ST: "Striker (Center)",
};

const TECH_ATTRS: [string, string][] = [
  ["corners", "Corners"],
  ["crossing", "Crossing"],
  ["dribbling", "Dribbling"],
  ["finishing", "Finishing"],
  ["first_touch", "First Touch"],
  ["free_kick_taking", "Free Kick Taking"],
  ["heading", "Heading"],
  ["long_shots", "Long Shots"],
  ["long_throws", "Long Throws"],
  ["marking", "Marking"],
  ["passing", "Passing"],
  ["penalty_taking", "Penalty Taking"],
  ["tackling", "Tackling"],
  ["technique", "Technique"],
];

const GK_ATTRS: [string, string][] = [
  ["aerial_reach", "Aerial Reach"],
  ["command_of_area", "Command of Area"],
  ["communication", "Communication"],
  ["eccentricity", "Eccentricity"],
  ["first_touch", "First Touch"],
  ["handling", "Handling"],
  ["kicking", "Kicking"],
  ["one_on_ones", "One on Ones"],
  ["passing", "Passing"],
  ["gk_positioning", "GK Positioning"],
  ["reflexes", "Reflexes"],
  ["rushing_out", "Rushing Out"],
  ["tendency_to_punch", "Punching"],
  ["throwing", "Throwing"],
];

const MENTAL_ATTRS: [string, string][] = [
  ["aggression", "Aggression"],
  ["anticipation", "Anticipation"],
  ["bravery", "Bravery"],
  ["composure", "Composure"],
  ["concentration", "Concentration"],
  ["decisions", "Decisions"],
  ["determination", "Determination"],
  ["flair", "Flair"],
  ["leadership", "Leadership"],
  ["off_ball", "Off The Ball"],
  ["positioning", "Positioning"],
  ["teamwork", "Teamwork"],
  ["vision", "Vision"],
  ["work_rate", "Work Rate"],
];

const PHYS_ATTRS: [string, string][] = [
  ["acceleration", "Acceleration"],
  ["agility", "Agility"],
  ["balance", "Balance"],
  ["jumping", "Jumping Reach"],
  ["natural_fitness", "Natural Fitness"],
  ["pace", "Pace"],
  ["stamina", "Stamina"],
  ["strength", "Strength"],
];

const attrLabel = (k: string) => k.replace(/_/g, " ").replace("gk ", "");

function attrTier(v: number): string {
  return v >= 85 ? "t5" : v >= 70 ? "t4" : v >= 55 ? "t3" : v >= 40 ? "t2" : "t1";
}

function footLabel(foot: "left" | "right" | "both"): string {
  return foot === "left" ? "Left" : foot === "right" ? "Right" : "Either";
}

/**
 * Roles and fit: FM-style Player Roles & Instructions workspace (default),
 * plus the Squad Fit check matrix and the searchable Role Guide.
 */
export default function RolesTab({
  view,
  catalogue,
  squad,
  lineup,
  bench,
  disabled,
  editable,
  initialSlot = 0,
  onPlayer,
  onCommit,
  onLoadSaved,
  onSelectSlot,
}: {
  view: TacticView;
  catalogue: Catalogue;
  squad: SquadRow[];
  lineup: (Id | null)[];
  bench: Id[];
  disabled?: boolean;
  editable?: boolean;
  initialSlot?: number;
  onPlayer?: (id: Id) => void;
  onCommit: (next: Tactic) => void;
  onLoadSaved?: (name: string) => void;
  /** Open a spot on the shape board. */
  onSelectSlot: (k: number) => void;
}) {
  const [prefs] = usePrefs();
  const [sub, setSub] = useState<Sub>("player");
  const [slotIdx, setSlotIdx] = useState<number>(Math.max(0, Math.min(initialSlot, view.slots.length - 1)));
  const [pitchPhase, setPitchPhase] = useState<"ip" | "oop">("ip");
  /** null = editing Position default; number = editing Personalized plan for that player ID. */
  const [targetPlayerId, setTargetPlayerId] = useState<Id | null>(() => {
    const starter = lineup[Math.max(0, Math.min(initialSlot, view.slots.length - 1))] ?? null;
    const pos = view.slots[Math.max(0, Math.min(initialSlot, view.slots.length - 1))]?.position;
    if (starter !== null && pos && view.tactic.personalized?.some((p) => p.player === starter && p.position === pos)) {
      return starter;
    }
    return null;
  });
  const [editModalOpen, setEditModalOpen] = useState(false);
  const [addPlayerOpen, setAddPlayerOpen] = useState(false);

  // Role guide search/filter
  const [query, setQuery] = useState("");
  const [line, setLine] = useState<string>("all");
  const [open, setOpen] = useState<string | null>(null);

  const byId = useMemo(() => new Map(squad.map((p) => [p.id, p])), [squad]);
  const roleName = (r: string) => catalogue.roles.find((x) => x.role === r)?.name ?? r;

  // Keep slotIdx in bounds when formation changes
  const safeSlotIdx = Math.max(0, Math.min(slotIdx, view.slots.length - 1));
  const slot = view.slots[safeSlotIdx];
  const oopSlot = view.oop_slots[safeSlotIdx] ?? slot;
  const slotPos = slot?.position ?? "ST";
  const oopPos = oopSlot?.position ?? slotPos;
  const starterId = lineup[safeSlotIdx] ?? null;

  // All personalized overrides for this slot's position (FM-style: Position + Player)
  const personalizedList = view.tactic.personalized ?? [];
  const personalizedForPos = useMemo(
    () => personalizedList.filter((p) => p.position === slotPos),
    [personalizedList, slotPos],
  );

  // Sync targetPlayerId when switching slots
  const selectSlot = (idx: number) => {
    setSlotIdx(idx);
    setAddPlayerOpen(false);
    const pos = view.slots[idx]?.position;
    const st = lineup[idx] ?? null;
    if (st !== null && pos && personalizedList.some((p) => p.player === st && p.position === pos)) {
      setTargetPlayerId(st);
    } else {
      setTargetPlayerId(null);
    }
  };

  // If the targeted player's personalized plan was removed externally, fall back safely
  useEffect(() => {
    if (targetPlayerId !== null && !byId.has(targetPlayerId)) {
      setTargetPlayerId(null);
    }
  }, [targetPlayerId, byId]);

  const activePersonalized =
    targetPlayerId !== null
      ? personalizedForPos.find((p) => p.player === targetPlayerId)
      : undefined;
  const isPersonalizedMode = activePersonalized !== undefined;

  // Displayed player in header & right attributes panel:
  // If in Personalized mode -> that player; if in Position mode -> current starter in this slot (if any)
  const inspectedPlayerId: Id | null = targetPlayerId ?? starterId;
  const inspectedPlayer = inspectedPlayerId !== null ? byId.get(inspectedPlayerId) : undefined;
  const inspectedProfile = inspectedPlayerId !== null ? view.player_profiles?.[inspectedPlayerId] : undefined;

  // Base slot plan vs active plan (personalized if in personalized mode, else slot default)
  const defaultRoleForPos = catalogue.defaults.find(([p]) => p === slotPos)?.[1] ?? "striker";
  const slotPositionPlan: SlotPlan = view.tactic.plans[safeSlotIdx] ?? {
    role: defaultRoleForPos,
    oop_role: null,
    instructions: defaultPlayerInstructions(),
  };
  const activePlan: SlotPlan = activePersonalized?.plan ?? slotPositionPlan;

  const ipRoles = useMemo(
    () => catalogue.roles.filter((r) => r.positions.includes(slotPos) && r.phase !== "out_of_possession"),
    [catalogue.roles, slotPos],
  );
  const oopRoles = useMemo(
    () => catalogue.roles.filter((r) => r.positions.includes(oopPos) && r.phase !== "in_possession"),
    [catalogue.roles, oopPos],
  );

  const ipEntry = catalogue.roles.find((r) => r.role === activePlan.role);
  const effectiveOopRole =
    activePlan.oop_role ??
    (ipEntry && ipEntry.phase === "both" && ipEntry.positions.includes(oopPos)
      ? activePlan.role
      : (catalogue.defaults.find(([p]) => p === oopPos)?.[1] ?? activePlan.role));
  const oopEntry = catalogue.roles.find((r) => r.role === effectiveOopRole);

  const inspectedRatings = inspectedPlayerId !== null ? view.role_ratings[inspectedPlayerId] : undefined;
  const currentFit = inspectedRatings?.[activePlan.role];
  const inspectedLikes = inspectedPlayerId !== null ? view.likes[inspectedPlayerId] : undefined;
  const inspectedDislikes = inspectedPlayerId !== null ? view.dislikes[inspectedPlayerId] : undefined;
  const slotFam = view.role_familiarity[safeSlotIdx];

  // Key attributes for highlighting (top 2 = primary green, rest = secondary blue)
  const primaryKeys = useMemo(() => new Set((ipEntry?.key ?? []).slice(0, 2)), [ipEntry]);
  const secondaryKeys = useMemo(
    () =>
      new Set([
        ...(ipEntry?.key ?? []).slice(2),
        ...(oopEntry && oopEntry.role !== ipEntry?.role ? oopEntry.key : []),
      ]),
    [ipEntry, oopEntry],
  );

  // Assistant's advice: highest-fit IP role (and OOP role) for inspected player that isn't disliked
  const advice = useMemo(() => {
    if (!inspectedRatings || ipRoles.length === 0) return null;
    const score = (r: RoleEntry) => {
      const base = inspectedRatings[r.role] ?? 0;
      const penalty = inspectedDislikes?.includes(r.role) ? 14 : 0;
      const bonus = inspectedLikes?.includes(r.role) ? 3 : 0;
      return base + bonus - penalty;
    };
    const bestIp = [...ipRoles].sort((a, b) => score(b) - score(a))[0];
    const bestOop = oopRoles.length ? [...oopRoles].sort((a, b) => score(b) - score(a))[0] : undefined;
    return {
      ip: bestIp,
      oop: bestOop && bestOop.role !== bestIp.role ? bestOop : undefined,
      fit: inspectedRatings[bestIp.role] ?? 0,
    };
  }, [inspectedRatings, ipRoles, oopRoles, inspectedLikes, inspectedDislikes]);

  // Save handler that writes to either personalized (player + position) or slot position default
  const savePlan = (nextPlan: SlotPlan, forcePersonalizedFor?: Id | null) => {
    const persId = forcePersonalizedFor !== undefined ? forcePersonalizedFor : isPersonalizedMode ? targetPlayerId : null;
    if (persId !== null) {
      const rest = personalizedList.filter((p) => !(p.player === persId && p.position === slotPos));
      const nextPersonalized: PersonalizedPlan[] = [...rest, { player: persId, position: slotPos, plan: nextPlan }];
      onCommit({ ...view.tactic, personalized: nextPersonalized, style: null });
    } else {
      const plans = view.slots.map((s, k) => {
        if (k === safeSlotIdx) return nextPlan;
        return (
          view.tactic.plans[k] ?? {
            role: catalogue.defaults.find(([p]) => p === s.position)?.[1] ?? "striker",
            oop_role: null,
            instructions: defaultPlayerInstructions(),
          }
        );
      });
      onCommit({ ...view.tactic, plans, style: null });
    }
  };

  const enablePersonalizedFor = (pid: Id) => {
    const existing = personalizedForPos.find((p) => p.player === pid);
    setTargetPlayerId(pid);
    setAddPlayerOpen(false);
    if (!existing && editable && !disabled) {
      // Seed personalized plan from current position default so player can tweak smoothly
      savePlan({ ...slotPositionPlan, instructions: { ...slotPositionPlan.instructions } }, pid);
    }
  };

  const removePersonalized = (pid: Id) => {
    if (!editable || disabled) return;
    const nextPersonalized = personalizedList.filter((p) => !(p.player === pid && p.position === slotPos));
    if (targetPlayerId === pid) setTargetPlayerId(null);
    onCommit({ ...view.tactic, personalized: nextPersonalized });
  };

  // Active instructions list (Selected vs Part of Role)
  const opponentName = (id: Id) => view.opponent?.players.find((o) => o.id === id)?.name ?? `#${id}`;
  const instrItems = useMemo(
    () => getPlayerInstructionItems(activePlan, ipEntry, oopEntry, opponentName, view.tactic.instructions.mentality),
    [activePlan, ipEntry, oopEntry, view.opponent, view.tactic.instructions.mentality],
  );

  const allowedIpDuties = useMemo(() => getAllowedIpDuties(ipEntry ?? activePlan.role), [ipEntry, activePlan.role]);
  const activeIpDuty = useMemo(
    () => getActiveIpDuty(activePlan, ipEntry ?? activePlan.role, slotPos),
    [activePlan, ipEntry, slotPos],
  );
  const allowedOopDuties = useMemo(() => getAllowedOopDuties(oopEntry ?? effectiveOopRole), [oopEntry, effectiveOopRole]);
  const activeOopDuty = useMemo(
    () => getActiveOopDuty(activePlan, oopEntry ?? effectiveOopRole),
    [activePlan, oopEntry, effectiveOopRole],
  );
  const ipDutyBlurb = useMemo(
    () => getDutyDescription(activePlan.role, "ip", activeIpDuty, view.tactic.instructions.mentality),
    [activePlan.role, activeIpDuty, view.tactic.instructions.mentality],
  );
  const oopDutyBlurb = useMemo(
    () =>
      activeOopDuty
        ? getDutyDescription(effectiveOopRole, "oop", activeOopDuty, view.tactic.instructions.mentality)
        : "",
    [effectiveOopRole, activeOopDuty, view.tactic.instructions.mentality],
  );

  // Objections & chemistry links for the selected slot
  const slotObjections = useMemo(
    () => view.objections.filter((o) => o.slot === safeSlotIdx || (inspectedPlayerId !== null && o.player === inspectedPlayerId)),
    [view.objections, safeSlotIdx, inspectedPlayerId],
  );
  const slotLinks = useMemo(
    () => view.chemistry.filter((l) => l.a === safeSlotIdx || l.b === safeSlotIdx),
    [view.chemistry, safeSlotIdx],
  );

  // Selection status text for the inspected player
  const statusBadge = useMemo(() => {
    if (!inspectedPlayer) {
      return { text: `Position default for ${POS_FULL[slotPos]}`, tone: "muted" };
    }
    if (starterId === inspectedPlayer.id) {
      return { text: "Currently picked in the starting eleven for this position", tone: "good" };
    }
    const otherStartIdx = lineup.indexOf(inspectedPlayer.id);
    if (otherStartIdx >= 0) {
      const otherPos = view.slots[otherStartIdx]?.position ?? "";
      return { text: `Currently starting at ${otherPos} (slot #${otherStartIdx + 1})`, tone: "info" };
    }
    if (bench.includes(inspectedPlayer.id)) {
      return { text: "Currently picked on the substitutes bench", tone: "warn" };
    }
    return { text: "Not currently picked in the matchday squad", tone: "muted" };
  }, [inspectedPlayer, starterId, slotPos, lineup, bench, view.slots]);

  // Eligible players for "+ Add Player(s)" dropdown (sorted by fit for current role)
  const addablePlayers = useMemo(() => {
    const existingIds = new Set(personalizedForPos.map((p) => p.player));
    return squad
      .filter((p) => !p.loaned_to && !existingIds.has(p.id) && (slotPos === "GK" ? p.position === "GK" : p.position !== "GK"))
      .sort((a, b) => (view.role_ratings[b.id]?.[activePlan.role] ?? 0) - (view.role_ratings[a.id]?.[activePlan.role] ?? 0));
  }, [squad, personalizedForPos, slotPos, view.role_ratings, activePlan.role]);

  // Sidebar players list: personalized players for this position, plus current starter if not yet in list
  const sidebarPlayers = useMemo(() => {
    const list: { id: Id; hasPersonalized: boolean; isStarter: boolean }[] = [];
    const seen = new Set<Id>();
    if (starterId !== null && byId.has(starterId)) {
      seen.add(starterId);
      list.push({
        id: starterId,
        hasPersonalized: personalizedForPos.some((p) => p.player === starterId),
        isStarter: true,
      });
    }
    for (const p of personalizedForPos) {
      if (!seen.has(p.player) && byId.has(p.player)) {
        seen.add(p.player);
        list.push({ id: p.player, hasPersonalized: true, isStarter: false });
      }
    }
    return list;
  }, [starterId, personalizedForPos, byId]);

  // Teammate list for Protect Teammate & Copy from Slot inside modal
  const teammates = useMemo(
    () =>
      view.slots.map((s, k) => {
        const pid = lineup[k];
        const pname = pid !== null ? byId.get(pid)?.name : undefined;
        return {
          slot: k,
          label: `#${k + 1} ${s.position}${pname ? ` — ${pname.split(" ").slice(-1)[0]}` : ""}`,
          plan: view.tactic.plans[k],
        };
      }),
    [view.slots, view.tactic.plans, lineup, byId],
  );

  // Squad fit summary stats (for the Squad Fit sub-tab)
  const weak = view.fit.filter((f) => f.warning);
  const avg = view.fit.length ? Math.round(view.fit.reduce((s, f) => s + (f.current?.fit ?? 0), 0) / view.fit.length) : 0;
  const goodLinks = view.chemistry.filter((l) => l.good).length;
  const badLinks = view.chemistry.length - goodLinks;

  const chip = (c: FitCandidate, current: boolean) => (
    <button
      key={c.id}
      className={`fit-chip ${current ? "current" : ""} ${c.available ? "" : "unavailable"}`}
      onClick={() => onPlayer?.(c.id)}
      data-tip={`${c.name}: role fit ${c.fit} (${fitWord(c.fit)}), knows the role ${Math.round(c.familiarity * 100)}%${c.likes ? "\nLikes this role" : ""}${c.dislikes ? "\nDislikes this role" : ""}${c.available ? "" : "\nUnavailable"}`}
    >
      <span className="fit-num" data-band={c.fit >= 75 ? "a" : c.fit >= 65 ? "b" : c.fit >= 55 ? "c" : "d"}>
        {c.fit}
      </span>
      <span className="fit-name">{c.name.split(" ").slice(-1)[0]}</span>
      {c.likes && (
        <span className="pref like" aria-label="Likes this role">
          ♥
        </span>
      )}
      {c.dislikes && (
        <span className="pref dislike" aria-label="Dislikes this role">
          ✕
        </span>
      )}
    </button>
  );

  const roles = catalogue.roles.filter((r) => {
    const q = query.trim().toLowerCase();
    const inLine = line === "all" || LINES.find(([n]) => n === line)?.[1].some((p) => r.positions.includes(p));
    return inLine && (!q || r.name.toLowerCase().includes(q) || r.description.toLowerCase().includes(q) || r.movement.toLowerCase().includes(q));
  });
  const grouped = LINES.map(
    ([n, ps]) =>
      [
        n,
        roles.filter(
          (r) =>
            ps.some((p) => r.positions.includes(p)) &&
            LINES.find(([, q]) => q.some((p) => r.positions.includes(p)))?.[0] === n,
        ),
      ] as [string, RoleEntry[]],
  ).filter(([, rs]) => rs.length);
  const best = (r: RoleEntry) =>
    squad
      .filter((p) => !p.loaned_to && (r.positions.includes("GK") ? p.position === "GK" : p.position !== "GK"))
      .map((p) => ({ p, fit: view.role_ratings[p.id]?.[r.role] ?? 0 }))
      .sort((a, b) => b.fit - a.fit)
      .slice(0, 3);

  const pitchSlots = pitchPhase === "oop" ? view.oop_slots : view.slots;

  return (
    <div className="roles-tab">
      <div className="row tight spread roles-tab-head">
        <span className="seg">
          <button
            className={sub === "player" ? "on" : ""}
            onClick={() => setSub("player")}
            data-tip="FM-style role, personalized player instructions, attributes and stats"
          >
            Player roles &amp; instructions
          </button>
          <button
            className={sub === "fit" ? "on" : ""}
            onClick={() => setSub("fit")}
            data-tip="Who suits each spot in this tactic, and where it is weak"
          >
            Squad fit{weak.length ? ` (${weak.length})` : ""}
          </button>
          <button
            className={sub === "guide" ? "on" : ""}
            onClick={() => setSub("guide")}
            data-tip="Every role, what it does on the pitch and who in the squad suits it"
          >
            Role guide
          </button>
        </span>
        {sub === "guide" && (
          <span className="row tight">
            <select aria-label="Position group" value={line} onChange={(e) => setLine(e.target.value)}>
              <option value="all">All positions</option>
              {LINES.map(([n]) => (
                <option key={n}>{n}</option>
              ))}
            </select>
            <input
              type="search"
              placeholder="Search roles"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              aria-label="Search roles"
            />
          </span>
        )}
      </div>

      {/* ==================== PIC 1: FM-STYLE PLAYER ROLES & INSTRUCTIONS ==================== */}
      {sub === "player" && slot && (
        <div className="rf-shell">
          {/* LEFT SIDEBAR: Tactic Switcher + Mini Pitch + Instructions For */}
          <aside className="rf-sidebar">
            <div className="rf-tactic-bar">
              <span className="rf-tactic-kicker">TACTIC</span>
              {view.saved.length > 0 && onLoadSaved && editable ? (
                <select
                  aria-label="Switch tactic"
                  disabled={disabled}
                  value=""
                  onChange={(e) => {
                    if (e.target.value) onLoadSaved(e.target.value);
                  }}
                >
                  <option value="">
                    {view.tactic.formation} {view.tactic.style ? `· ${view.tactic.style}` : ""}
                  </option>
                  {view.saved.map((name) => (
                    <option key={name} value={name}>
                      Load: {name}
                    </option>
                  ))}
                </select>
              ) : (
                <strong className="rf-tactic-name">
                  {view.tactic.formation}
                  {view.tactic.style ? ` · ${view.tactic.style}` : ""}
                </strong>
              )}
            </div>

            {/* Interactive Mini Pitch (clickable 11 numbered tokens) */}
            <div className="rf-mini-pitch-wrap">
              <div className="rf-mini-pitch-toggle">
                <button
                  type="button"
                  className={pitchPhase === "ip" ? "active" : ""}
                  onClick={() => setPitchPhase("ip")}
                >
                  In Poss.
                </button>
                <button
                  type="button"
                  className={pitchPhase === "oop" ? "active" : ""}
                  onClick={() => setPitchPhase("oop")}
                >
                  Out of Poss.
                </button>
              </div>

              <svg viewBox="0 0 120 176" className="rf-mini-pitch" role="group" aria-label="Formation positions">
                <rect x="4" y="4" width="112" height="168" rx="4" fill="#0d2e24" stroke="rgba(255,255,255,0.34)" strokeWidth="1.2" />
                <line x1="4" y1="88" x2="116" y2="88" stroke="rgba(255,255,255,0.24)" strokeWidth="1" />
                <circle cx="60" cy="88" r="15" fill="none" stroke="rgba(255,255,255,0.24)" strokeWidth="1" />
                <rect x="28" y="4" width="64" height="22" fill="none" stroke="rgba(255,255,255,0.26)" strokeWidth="1" />
                <rect x="42" y="4" width="36" height="8" fill="none" stroke="rgba(255,255,255,0.2)" strokeWidth="0.9" />
                <rect x="28" y="150" width="64" height="22" fill="none" stroke="rgba(255,255,255,0.26)" strokeWidth="1" />
                <rect x="42" y="164" width="36" height="8" fill="none" stroke="rgba(255,255,255,0.2)" strokeWidth="0.9" />

                {pitchSlots.map((s, idx) => {
                  const cx = 12 + s.y * 96;
                  const cy = 162 - s.x * 165;
                  const clampedY = Math.max(15, Math.min(162, cy));
                  const isSel = idx === safeSlotIdx;
                  const pid = lineup[idx];
                  const p = pid !== null ? byId.get(pid) : undefined;
                  const hasPers =
                    pid !== null && personalizedList.some((pp) => pp.player === pid && pp.position === view.slots[idx]?.position);
                  const num = p?.number ?? idx + 1;
                  return (
                    <g
                      key={idx}
                      className={`rf-pitch-node ${isSel ? "is-selected" : ""}`}
                      onClick={() => selectSlot(idx)}
                      style={{ cursor: "pointer" }}
                    >
                      <title>
                        #{num} {p ? p.name : s.position} ({s.position})
                        {hasPers ? " · Personalized instructions active" : ""}
                      </title>
                      {isSel && <circle cx={cx} cy={clampedY} r="11.5" fill="none" stroke="#22c55e" strokeWidth="1.8" />}
                      <circle
                        cx={cx}
                        cy={clampedY}
                        r="8.5"
                        fill={s.position === "GK" ? "#2563eb" : "#b91c1c"}
                        stroke={isSel ? "#ffffff" : hasPers ? "#4ade80" : "rgba(255,255,255,0.65)"}
                        strokeWidth={isSel || hasPers ? "1.6" : "1"}
                      />
                      <text
                        x={cx}
                        y={clampedY + 3.2}
                        textAnchor="middle"
                        fill="#ffffff"
                        fontSize="8.2"
                        fontWeight="700"
                      >
                        {num}
                      </text>
                    </g>
                  );
                })}
              </svg>
            </div>

            {/* INSTRUCTIONS FOR: Position + Personalized Players */}
            <div className="rf-for-section">
              <div className="rf-for-head">INSTRUCTIONS FOR:</div>
              <div className="rf-for-list">
                <button
                  type="button"
                  className={`rf-for-row ${!isPersonalizedMode ? "active" : ""}`}
                  onClick={() => setTargetPlayerId(null)}
                >
                  <span className={`rf-radio ${!isPersonalizedMode ? "on" : ""}`} />
                  <span className="rf-for-name">Position ({slotPos})</span>
                </button>

                {sidebarPlayers.map(({ id, hasPersonalized, isStarter }) => {
                  const p = byId.get(id);
                  if (!p) return null;
                  const active = isPersonalizedMode && targetPlayerId === id;
                  return (
                    <div key={id} className={`rf-for-row ${active ? "active" : ""}`}>
                      <button
                        type="button"
                        className="rf-for-pick"
                        onClick={() => enablePersonalizedFor(id)}
                        data-tip={
                          hasPersonalized
                            ? `Edit personalized ${slotPos} instructions for ${p.name}`
                            : `Create personalized ${slotPos} instructions for ${p.name}`
                        }
                      >
                        <span className={`rf-radio ${active ? "on" : ""}`} />
                        <span className={`rf-player-dot ${hasPersonalized ? "pers" : isStarter ? "starter" : ""}`}>●</span>
                        <span className="rf-for-name">{p.name}</span>
                      </button>
                      {hasPersonalized && editable && (
                        <button
                          type="button"
                          className="rf-remove-btn"
                          disabled={disabled}
                          onClick={() => removePersonalized(id)}
                          aria-label={`Remove personalized instructions for ${p.name}`}
                          data-tip="Remove personalized override (revert to Position default)"
                        >
                          −
                        </button>
                      )}
                    </div>
                  );
                })}
              </div>

              {editable && (
                <div className="rf-add-wrap">
                  <button
                    type="button"
                    className="rf-add-btn"
                    disabled={disabled || addablePlayers.length === 0}
                    onClick={() => setAddPlayerOpen((v) => !v)}
                  >
                    + Add Player(s) ▾
                  </button>
                  {addPlayerOpen && (
                    <div className="rf-add-menu">
                      {addablePlayers.slice(0, 14).map((p) => {
                        const fit = view.role_ratings[p.id]?.[activePlan.role] ?? 0;
                        return (
                          <button
                            key={p.id}
                            type="button"
                            onClick={() => enablePersonalizedFor(p.id)}
                          >
                            <span className={`pos pos-${p.position}`}>{p.position}</span>
                            <span className="rf-add-name">{p.name}</span>
                            <span className="rf-add-fit">{fit}</span>
                          </button>
                        );
                      })}
                    </div>
                  )}
                </div>
              )}
            </div>
          </aside>

          {/* RIGHT MAIN WORKSPACE (Header + 2 Columns) */}
          <div className="rf-main">
            {/* Top Player/Position Header */}
            <header className="rf-header">
              <div className="rf-header-id">
                {inspectedPlayer ? (
                  <PortraitFrame
                    target={{ kind: "player", id: inspectedPlayer.id }}
                    width={46}
                    height={52}
                    label={inspectedPlayer.name}
                    fallback={
                      <Face
                        look={inspectedProfile?.appearance ?? lookFromSeed(inspectedPlayer.id)}
                        size={46}
                      />
                    }
                  />
                ) : (
                  <div className="rf-pos-avatar">
                    <span className={`pos pos-${slotPos}`}>{slotPos}</span>
                  </div>
                )}

                <div className="rf-header-titles">
                  <div className="rf-header-pos">
                    <span className={`pos pos-${slotPos}`}>{slotPos}</span>
                    <span>{POS_FULL[slotPos]}</span>
                  </div>
                  {inspectedPlayer ? (
                    <button
                      type="button"
                      className="rf-header-name link-button"
                      onClick={() => onPlayer?.(inspectedPlayer.id)}
                      data-tip="Open player profile"
                    >
                      {inspectedPlayer.name}
                    </button>
                  ) : (
                    <strong className="rf-header-name">Unassigned Slot #{safeSlotIdx + 1}</strong>
                  )}
                </div>
              </div>

              <div className={`rf-status-pill tone-${statusBadge.tone}`}>
                <span>{statusBadge.text}</span>
                <i className="rf-status-bar" />
              </div>
            </header>

            {/* Two-column body: Center (Role + Instructions + Advice) | Right (Attributes + Traits + Stats) */}
            <div className="rf-body-grid">
              {/* CENTER COLUMN */}
              <section className="rf-center-card">
                {/* Position | Personalized Segmented Switch */}
                <div className="rf-mode-wrap">
                  <div className="rf-mode-seg" role="tablist">
                    <button
                      type="button"
                      role="tab"
                      aria-selected={!isPersonalizedMode}
                      className={!isPersonalizedMode ? "active" : ""}
                      onClick={() => setTargetPlayerId(null)}
                    >
                      Position
                    </button>
                    <button
                      type="button"
                      role="tab"
                      aria-selected={isPersonalizedMode}
                      className={isPersonalizedMode ? "active" : ""}
                      disabled={!inspectedPlayer}
                      onClick={() => {
                        if (inspectedPlayer) enablePersonalizedFor(inspectedPlayer.id);
                      }}
                    >
                      Personalized
                    </button>
                  </div>
                  <p className="rf-mode-note">
                    {isPersonalizedMode && inspectedPlayer
                      ? `${inspectedPlayer.name} will use personalized instructions whenever playing as a ${POS_FULL[slotPos]}.`
                      : `Any player selected at ${POS_FULL[slotPos]} (without personalized instructions) will use this role and instruction set.`}
                  </p>
                </div>

                {/* ROLE Picker(s) */}
                <div className="rf-role-block">
                  <div className="rf-sec-kicker">ROLE</div>
                  <div className="rf-role-select-box">
                    <div className="rf-role-stars">
                      <StarMeter rating={currentFit ?? 65} size={13} />
                      <span className="rf-pos-code">{slotPos}</span>
                    </div>
                    <select
                      aria-label="In-Possession Role"
                      disabled={disabled || !editable}
                      value={activePlan.role}
                      onChange={(e) => {
                        const nextRole = e.target.value as TacticalRole;
                        const nextEntry = catalogue.roles.find((r) => r.role === nextRole);
                        const nextAllowed = getAllowedIpDuties(nextEntry ?? nextRole);
                        const nextIpDuty =
                          activePlan.ip_duty && nextAllowed.includes(activePlan.ip_duty)
                            ? activePlan.ip_duty
                            : getDefaultIpDuty(nextEntry ?? nextRole, slotPos);
                        const nextOopAllowed = getAllowedOopDuties(
                          activePlan.oop_role
                            ? (catalogue.roles.find((r) => r.role === activePlan.oop_role) ?? activePlan.oop_role)
                            : (nextEntry ?? nextRole),
                        );
                        const nextOopDuty =
                          activePlan.oop_duty && nextOopAllowed.includes(activePlan.oop_duty)
                            ? activePlan.oop_duty
                            : undefined;
                        savePlan({
                          ...activePlan,
                          role: nextRole,
                          ip_duty: nextIpDuty,
                          oop_duty: nextOopDuty,
                        });
                      }}
                    >
                      {ipRoles.map((r) => {
                        const fit = inspectedRatings?.[r.role];
                        const like = inspectedLikes?.includes(r.role) ? " ♥" : "";
                        const dis = inspectedDislikes?.includes(r.role) ? " ✕" : "";
                        return (
                          <option key={r.role} value={r.role}>
                            {r.name}
                            {fit !== undefined ? ` — Fit ${fit}` : ""}
                            {like}
                            {dis}
                          </option>
                        );
                      })}
                    </select>
                  </div>

                  {allowedIpDuties.length > 0 && (
                    <div className="rf-duty-row" data-testid="rf-ip-duty-row">
                      <span className="rf-duty-lbl">In-Possession Duty:</span>
                      <div className="rf-duty-pills" role="group" aria-label="In-Possession Duty">
                        {allowedIpDuties.map((d) => {
                          const disp = getDutyDisplay(d, view.tactic.instructions.mentality);
                          const isActive = activeIpDuty === d;
                          return (
                            <button
                              key={d}
                              type="button"
                              disabled={disabled || !editable}
                              aria-pressed={isActive}
                              className={`rf-duty-pill tone-${disp.tone} ${isActive ? "active" : ""}`}
                              title={disp.full}
                              onClick={() => savePlan({ ...activePlan, ip_duty: d })}
                            >
                              {dutyLabel(d)}
                            </button>
                          );
                        })}
                      </div>
                    </div>
                  )}
                  {ipDutyBlurb && <p className="rf-duty-blurb">{ipDutyBlurb}</p>}

                  {oopRoles.length > 0 && (
                    <div className="rf-oop-row">
                      <span className="rf-oop-lbl">Without ball ({oopPos}):</span>
                      <select
                        aria-label="Out-of-Possession Role"
                        disabled={disabled || !editable}
                        value={effectiveOopRole}
                        onChange={(e) => {
                          const nextOopRole = e.target.value as TacticalRole;
                          const nextEntry = catalogue.roles.find((r) => r.role === nextOopRole);
                          const nextAllowed = getAllowedOopDuties(nextEntry ?? nextOopRole);
                          const nextOopDuty =
                            nextAllowed.length > 0
                              ? (activePlan.oop_duty && nextAllowed.includes(activePlan.oop_duty)
                                  ? activePlan.oop_duty
                                  : (getDefaultOopDuty(nextEntry ?? nextOopRole) ?? nextAllowed[0]))
                              : undefined;
                          savePlan({
                            ...activePlan,
                            oop_role: nextOopRole,
                            oop_duty: nextOopDuty,
                          });
                        }}
                      >
                        {oopRoles.map((r) => {
                          const fit = inspectedRatings?.[r.role];
                          return (
                            <option key={r.role} value={r.role}>
                              {r.name}
                              {fit !== undefined ? ` (${fit})` : ""}
                            </option>
                          );
                        })}
                      </select>
                    </div>
                  )}

                  {allowedOopDuties.length > 0 && (
                    <div className="rf-duty-row is-oop" data-testid="rf-oop-duty-row">
                      <span className="rf-duty-lbl">
                        {slotPos === "CB" ? "Defensive Posture:" : "Sweeper Duty:"}
                      </span>
                      <div className="rf-duty-pills" role="group" aria-label="Out-of-Possession Duty">
                        {allowedOopDuties.map((d) => {
                          const disp = getDutyDisplay(d, view.tactic.instructions.mentality);
                          const isActive = activeOopDuty === d;
                          return (
                            <button
                              key={d}
                              type="button"
                              disabled={disabled || !editable}
                              aria-pressed={isActive}
                              className={`rf-duty-pill tone-${disp.tone} ${isActive ? "active" : ""}`}
                              title={disp.full}
                              onClick={() =>
                                savePlan({
                                  ...activePlan,
                                  oop_role: activePlan.oop_role ?? effectiveOopRole,
                                  oop_duty: d,
                                })
                              }
                            >
                              {dutyLabel(d)}
                            </button>
                          );
                        })}
                      </div>
                    </div>
                  )}
                  {oopDutyBlurb && <p className="rf-duty-blurb is-oop">{oopDutyBlurb}</p>}

                  <div className="rf-role-meta-row">
                    {currentFit !== undefined && (
                      <span className="rf-fit-pill">
                        Fit <strong>{currentFit}</strong> ({fitWord(currentFit)})
                      </span>
                    )}
                    {slotFam && starterId === inspectedPlayerId && (
                      <Familiarity value={slotFam[0]} label="Role familiarity" />
                    )}
                    {inspectedLikes?.includes(activePlan.role) && (
                      <span className="rf-pref-tag like">♥ Likes role</span>
                    )}
                    {inspectedDislikes?.includes(activePlan.role) && (
                      <span className="rf-pref-tag dislike">✕ Dislikes role</span>
                    )}
                  </div>
                </div>

                {/* INSTRUCTIONS List + Orange Edit Button (Pic 1 -> Pic 2) */}
                <div className="rf-instr-block">
                  <div className="rf-instr-head">
                    <span className="rf-sec-kicker">INSTRUCTIONS</span>
                    <button
                      type="button"
                      className="rf-edit-btn"
                      onClick={() => setEditModalOpen(true)}
                      data-tip="Open the full Player Instructions editor"
                    >
                      ✎ Edit
                    </button>
                  </div>

                  <div className="rf-instr-list">
                    {instrItems.length === 0 ? (
                      <p className="muted small">Using default role instructions. Click Edit to customize.</p>
                    ) : (
                      instrItems.map((item) => (
                        <div key={item.id} className={`rf-instr-row kind-${item.kind}`}>
                          <span className="rf-instr-label">{item.label}</span>
                          {item.kind === "selected" && editable && (
                            <span className="rf-instr-actions">
                              <button
                                type="button"
                                className="rf-gear-btn"
                                onClick={() => setEditModalOpen(true)}
                                title="Edit in Player Instructions"
                                aria-label={`Edit ${item.label}`}
                              >
                                ⚙
                              </button>
                              <button
                                type="button"
                                className="rf-clear-one-btn"
                                disabled={disabled}
                                onClick={() => {
                                  if (!item.resetPatch) return;
                                  savePlan({
                                    ...activePlan,
                                    instructions: { ...activePlan.instructions, ...item.resetPatch },
                                  });
                                }}
                                title={`Remove ${item.label}`}
                                aria-label={`Remove ${item.label}`}
                              >
                                −
                              </button>
                            </span>
                          )}
                        </div>
                      ))
                    )}
                  </div>

                  {slotObjections.length > 0 && (
                    <div className="rf-objections">
                      {slotObjections.map((o, idx) => (
                        <div key={idx} className={`rf-obj-row ${o.follows ? "grumble" : "refuses"}`}>
                          <strong>{o.follows ? "Reluctant:" : "Ignores instruction:"}</strong> {o.instruction} — {o.why}
                        </div>
                      ))}
                    </div>
                  )}

                  <div className="rf-instr-legend">
                    <span><i className="rf-dot selected" /> Selected</span>
                    <span><i className="rf-dot role" /> Part Of Role</span>
                  </div>
                </div>

                {/* Role Chemistry Links for this slot */}
                {slotLinks.length > 0 && (
                  <div className="rf-links-box">
                    <span className="rf-sec-kicker">ROLE CHEMISTRY</span>
                    {slotLinks.map((l, idx) => (
                      <div key={idx} className={`rf-link-item ${l.good ? "good" : "bad"}`}>
                        <span>{l.good ? "✓" : "!"}</span> {l.text}
                      </div>
                    ))}
                  </div>
                )}

                {/* Assistant's Advice */}
                {advice && (
                  <div className="rf-advice-box">
                    <span className="rf-sec-kicker">ASSISTANT&apos;S ADVICE:</span>
                    <button
                      type="button"
                      className="rf-advice-btn"
                      disabled={disabled || !editable}
                      onClick={() =>
                        savePlan({
                          ...activePlan,
                          role: advice.ip.role,
                          oop_role: advice.oop?.role ?? activePlan.oop_role,
                        })
                      }
                      data-tip={`Apply recommended role (${advice.ip.name}, fit ${advice.fit})`}
                    >
                      <strong>{advice.ip.name}</strong>
                      {advice.oop && <span> / {advice.oop.name} (OOP)</span>}
                      <small>Fit {advice.fit}</small>
                    </button>
                  </div>
                )}
              </section>

              {/* RIGHT COLUMN: Important Attributes + Player Traits + Statistics */}
              <div className="rf-right-col">
                <section className="rf-card">
                  <div className="rf-card-head">
                    <span className="rf-sec-kicker">IMPORTANT ATTRIBUTES</span>
                    <span className="rf-attr-legend">
                      <i className="rf-key-swatch primary" /> Key
                      <i className="rf-key-swatch secondary" /> Preferable
                    </span>
                  </div>

                  {inspectedProfile ? (
                    <div className="rf-attr-grid">
                      {/* Col 1: Technical or Goalkeeping */}
                      <div className="rf-attr-col">
                        {(slotPos === "GK" ? GK_ATTRS : TECH_ATTRS).map(([k, lbl]) => {
                          const v = inspectedProfile.attributes[k] ?? 0;
                          const hl = primaryKeys.has(k) ? "hl-primary" : secondaryKeys.has(k) ? "hl-secondary" : "";
                          return (
                            <div key={k} className={`rf-attr-row ${hl}`}>
                              <span className="rf-attr-name">{lbl}</span>
                              <span className={`rf-attr-val ${attrTier(v)}`}>{formatAttr(v, prefs.attrScale)}</span>
                            </div>
                          );
                        })}
                      </div>

                      {/* Col 2: Mental */}
                      <div className="rf-attr-col">
                        {MENTAL_ATTRS.map(([k, lbl]) => {
                          const v = inspectedProfile.attributes[k] ?? 0;
                          const hl = primaryKeys.has(k) ? "hl-primary" : secondaryKeys.has(k) ? "hl-secondary" : "";
                          return (
                            <div key={k} className={`rf-attr-row ${hl}`}>
                              <span className="rf-attr-name">{lbl}</span>
                              <span className={`rf-attr-val ${attrTier(v)}`}>{formatAttr(v, prefs.attrScale)}</span>
                            </div>
                          );
                        })}
                      </div>

                      {/* Col 3: Physical + Preferred Foot */}
                      <div className="rf-attr-col">
                        {PHYS_ATTRS.map(([k, lbl]) => {
                          const v = inspectedProfile.attributes[k] ?? 0;
                          const hl = primaryKeys.has(k) ? "hl-primary" : secondaryKeys.has(k) ? "hl-secondary" : "";
                          return (
                            <div key={k} className={`rf-attr-row ${hl}`}>
                              <span className="rf-attr-name">{lbl}</span>
                              <span className={`rf-attr-val ${attrTier(v)}`}>{formatAttr(v, prefs.attrScale)}</span>
                            </div>
                          );
                        })}
                        <div className="rf-foot-box">
                          <span className="rf-sec-kicker">PREFERRED FOOT</span>
                          <strong>{footLabel(inspectedProfile.foot)}</strong>
                          {(inspectedProfile.left_foot > 0 || inspectedProfile.right_foot > 0) && (
                            <small className="muted">
                              L {formatAttr(inspectedProfile.left_foot, prefs.attrScale)} · R {formatAttr(inspectedProfile.right_foot, prefs.attrScale)}
                            </small>
                          )}
                        </div>
                      </div>
                    </div>
                  ) : (
                    <p className="muted small">Assign a player to this slot or select a player to inspect attributes.</p>
                  )}
                </section>

                <section className="rf-card">
                  <span className="rf-sec-kicker">PLAYER TRAITS</span>
                  {inspectedProfile && inspectedProfile.traits.length > 0 ? (
                    <div className="rf-trait-chips">
                      {inspectedProfile.traits.map((tr) => (
                        <span key={tr} className="rf-trait-chip">
                          {tr}
                        </span>
                      ))}
                    </div>
                  ) : (
                    <p className="muted small" style={{ margin: "6px 0 0" }}>
                      None
                    </p>
                  )}
                </section>

                <section className="rf-card">
                  <span className="rf-sec-kicker">
                    STATISTICS — {POS_FULL[slotPos].toUpperCase()} — SEASON BY ROLE
                  </span>
                  {inspectedProfile && inspectedProfile.role_stats.length > 0 ? (
                    <table className="rf-stats-table">
                      <thead>
                        <tr>
                          <th>ROLE</th>
                          <th className="num">APPS</th>
                          <th className="num">GLS</th>
                          <th className="num">ASTS</th>
                          <th className="num">AV RAT</th>
                        </tr>
                      </thead>
                      <tbody>
                        {inspectedProfile.role_stats.map((st) => (
                          <tr key={st.role}>
                            <td>{roleName(st.role)}</td>
                            <td className="num">{st.apps}</td>
                            <td className="num">{st.goals || "—"}</td>
                            <td className="num">{st.assists || "—"}</td>
                            <td className="num">{st.avg_rating.toFixed(2)}</td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  ) : inspectedPlayer && inspectedPlayer.apps > 0 ? (
                    <table className="rf-stats-table">
                      <thead>
                        <tr>
                          <th>ROLE</th>
                          <th className="num">APPS</th>
                          <th className="num">GLS</th>
                          <th className="num">ASTS</th>
                          <th className="num">AV RAT</th>
                        </tr>
                      </thead>
                      <tbody>
                        <tr>
                          <td>All roles (season)</td>
                          <td className="num">{inspectedPlayer.apps}</td>
                          <td className="num">{inspectedPlayer.goals || "—"}</td>
                          <td className="num">{inspectedPlayer.assists || "—"}</td>
                          <td className="num">
                            {inspectedPlayer.average_rating != null ? inspectedPlayer.average_rating.toFixed(2) : "—"}
                          </td>
                        </tr>
                      </tbody>
                    </table>
                  ) : (
                    <p className="muted small" style={{ margin: "6px 0 0" }}>
                      No match appearances recorded yet this season.
                    </p>
                  )}
                </section>
              </div>
            </div>
          </div>

          {/* PIC 2: PLAYER INSTRUCTIONS MODAL */}
          {editModalOpen && (
            <PlayerInstructionsModal
              plan={activePlan}
              slotIndex={safeSlotIdx}
              slot={slot}
              oopSlot={oopSlot}
              targetLabel={
                isPersonalizedMode && inspectedPlayer
                  ? `${inspectedPlayer.name} (${slotPos})`
                  : `Position (${POS_FULL[slotPos]})`
              }
              catalogue={catalogue}
              teamInstructions={view.tactic.instructions}
              ratings={inspectedRatings}
              likes={inspectedLikes}
              dislikes={inspectedDislikes}
              opponents={view.opponent?.players}
              teammates={teammates}
              disabled={disabled || !editable}
              onSave={(next) => savePlan(next)}
              onClose={() => setEditModalOpen(false)}
            />
          )}
        </div>
      )}

      {/* ==================== SQUAD FIT TABLE SUB-TAB ==================== */}
      {sub === "fit" && (
        <>
          <div className="fit-summary">
            <div className="fit-stat" data-tip="Average role fit of the eleven in this tactic">
              <small>Average fit</small>
              <strong>{avg}</strong>
              <span className="muted small">{fitWord(avg)}</span>
            </div>
            <div className={`fit-stat ${weak.length ? "warn" : "ok"}`}>
              <small>Spots to look at</small>
              <strong>{weak.length}</strong>
              <span className="muted small">{weak.length ? "see the notes below" : "all covered"}</span>
            </div>
            <div className="fit-stat" data-tip="Role pairs that work well together, and pairs that clash">
              <small>Role chemistry</small>
              <strong>
                <span className="good-text">{goodLinks}</span> / <span className="bad-text">{badLinks}</span>
              </strong>
              <span className="muted small">good pairs / clashes</span>
            </div>
            <div className="fit-stat" data-tip="Instructions some players will not follow, because of who they are">
              <small>Instructions ignored</small>
              <strong>{view.objections.filter((o) => !o.follows).length}</strong>
              <span className="muted small">{view.objections.some((o) => !o.follows) ? "on the board's notes" : "none"}</span>
            </div>
          </div>
          <section className="card">
            <table className="fit-table">
              <thead>
                <tr>
                  <th>Spot</th>
                  <th>Roles</th>
                  <th>In the team</th>
                  <th>Best fits in the squad</th>
                  <th>Note</th>
                </tr>
              </thead>
              <tbody>
                {view.fit.map((f) => {
                  const pos = view.slots[f.slot]?.position;
                  return (
                    <tr key={f.slot} className={f.warning ? "weak" : ""}>
                      <td>
                        <button
                          className="link-button"
                          onClick={() => {
                            selectSlot(f.slot);
                            setSub("player");
                          }}
                          data-tip="Edit this spot's role and player instructions"
                        >
                          <span className={`pos pos-${pos}`}>{pos}</span>
                        </button>
                      </td>
                      <td>
                        <strong>{roleName(f.role)}</strong>
                        {f.oop_role !== f.role && <div className="muted small">{roleName(f.oop_role)} without the ball</div>}
                      </td>
                      <td>
                        {f.current ? (
                          <div className="fit-current">
                            {chip(f.current, true)}
                            <FitDots rating={f.current.fit} />
                            <Familiarity value={f.current.familiarity} label="Knows the roles" />
                          </div>
                        ) : (
                          <span className="muted">Nobody</span>
                        )}
                      </td>
                      <td>
                        <div className="fit-chips">{f.best.map((c) => chip(c, c.id === f.current?.id))}</div>
                      </td>
                      <td className="small">
                        {f.warning ? <span className="fit-warning">{f.warning}</span> : <span className="good-text">Good</span>}
                        {" · "}
                        <button className="link-button small" onClick={() => onSelectSlot(f.slot)}>
                          Board
                        </button>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
            <p className="muted small">
              Fit is how well a player&apos;s attributes suit the roles, from 1 to 100. ♥ marks a role the player likes and ✕ one he dislikes: playing him in a role he dislikes costs happiness. Players learn a new role by playing it, faster when they
              are bright.
            </p>
          </section>
        </>
      )}

      {/* ==================== ROLE GUIDE SUB-TAB ==================== */}
      {sub === "guide" && (
        <div className="role-guide">
          {grouped.length === 0 && <p className="muted">No role matches the search.</p>}
          {grouped.map(([n, rs]) => (
            <section key={n} className="card">
              <h3>{n}</h3>
              <div className="role-cards">
                {rs.map((r) => {
                  const top = best(r);
                  const isOpen = open === r.role;
                  return (
                    <article key={r.role} className={`role-card ${isOpen ? "open" : ""}`}>
                      <button className="role-card-head" onClick={() => setOpen(isOpen ? null : r.role)} aria-expanded={isOpen}>
                        <span className="role-card-title">
                          <strong>{r.name}</strong>
                          <span className={`phase-tag ${r.phase}`}>{PHASE[r.phase]}</span>
                        </span>
                        <span className="role-card-desc">{r.description}</span>
                      </button>
                      {isOpen && (
                        <div className="role-card-body">
                          <p>
                            <strong>On the pitch:</strong> {r.movement}
                          </p>
                          <p className="muted small">
                            Plays at:{" "}
                            {r.positions.map((p) => (
                              <span key={p} className={`pos pos-${p}`}>
                                {p}
                              </span>
                            ))}
                          </p>
                          <div className="key-attrs">
                            {r.key.map((k, i) => (
                              <span key={k} className={`key-attr ${i < 2 ? "main" : ""}`}>
                                {attrLabel(k)}
                              </span>
                            ))}
                          </div>
                          <div className="role-best">
                            <small className="muted">Best in your squad</small>
                            {top.map(({ p, fit }) => (
                              <button key={p.id} className="fit-chip" onClick={() => onPlayer?.(p.id)}>
                                <span className="fit-num" data-band={fit >= 75 ? "a" : fit >= 65 ? "b" : fit >= 55 ? "c" : "d"}>
                                  {fit}
                                </span>
                                <span className="fit-name">{byId.get(p.id)?.name ?? p.name}</span>
                                {view.likes[p.id]?.includes(r.role) && <span className="pref like">♥</span>}
                                {view.dislikes[p.id]?.includes(r.role) && <span className="pref dislike">✕</span>}
                              </button>
                            ))}
                          </div>
                        </div>
                      )}
                    </article>
                  );
                })}
              </div>
            </section>
          ))}
        </div>
      )}
    </div>
  );
}
