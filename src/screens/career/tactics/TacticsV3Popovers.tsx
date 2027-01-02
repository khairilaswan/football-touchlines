import { useEffect, useMemo, useState } from "react";
import type {
  Catalogue,
  Id,
  Instructions,
  IpDuty,
  KitView,
  OopDuty,
  OpponentPlayer,
  Position,
  RoleEntry,
  Slot,
  SlotPlan,
  SquadRow,
  Tactic,
  TacticView,
  TacticalRole,
} from "../../../types";
import Kit from "../../../components/Kit";
import { spotLabel } from "../../../ui/pitchSpots";
import { roleShort } from "./controls";
import { getPlayerInstructionItems } from "./instructionConflicts";
import PlayerInstructionsModal from "./PlayerInstructionsModal";
import {
  type AnyDuty,
  dutyLabel,
  estimateDutyFit,
  getActiveIpDuty,
  getActiveOopDuty,
  getAllowedIpDuties,
  getAllowedOopDuties,
  getDefaultIpDuty,
  getDefaultOopDuty,
  getDutyArrows,
  getDutyDescription,
  getDutyDisplay,
  getDutyInstructions,
} from "./roleDuties";
import "./tactics-v3.css";

/** Convert 0-100 role rating to 0-5 half-star display count (rounded to 0.5). */
export function ratingToStars(rating: number | undefined): number {
  if (rating === undefined) return 0;
  return Math.max(0.5, Math.min(5, Math.round((rating / 20) * 2) / 2));
}

export function StarMeter({ rating, size = 12 }: { rating: number | undefined; size?: number }) {
  const stars = ratingToStars(rating);
  return (
    <span className="v3t-stars" title={rating !== undefined ? `Role Ability: ${rating}/100` : "No rating"} aria-label={`${stars} out of 5 stars`}>
      {[1, 2, 3, 4, 5].map((idx) => {
        const full = stars >= idx;
        const half = !full && stars >= idx - 0.5;
        return (
          <svg key={idx} width={size} height={size} viewBox="0 0 20 20" aria-hidden="true">
            <path
              d="M10 1.6l2.55 5.18 5.72.83-4.13 4.03.97 5.7L10 14.65 4.89 17.34l.97-5.7L1.73 7.61l5.72-.83z"
              fill={full ? "#facc15" : half ? "url(#v3HalfStar)" : "rgba(255,255,255,0.16)"}
            />
            {half && (
              <defs>
                <linearGradient id="v3HalfStar" x1="0" x2="1" y1="0" y2="0">
                  <stop offset="50%" stopColor="#facc15" />
                  <stop offset="50%" stopColor="rgba(255,255,255,0.16)" />
                </linearGradient>
              </defs>
            )}
          </svg>
        );
      })}
    </span>
  );
}

function parseHexRgb(hex: string): [number, number, number] | null {
  const m = /^#?([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(hex.trim());
  if (!m) return null;
  let h = m[1];
  if (h.length === 3) h = h.replace(/./g, (c) => c + c);
  const n = parseInt(h, 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

function isLightHex(hex: string): boolean {
  const rgb = parseHexRgb(hex);
  if (!rgb) return false;
  const lum = (0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]) / 255;
  return lum > 0.64;
}

function gkKitFor(kit?: Pick<KitView, "primary" | "secondary" | "pattern">): { primary: string; secondary: string } {
  const rgb = kit ? parseHexRgb(kit.primary) : null;
  // If club primary is already bluish, put GK in vibrant gold/amber so keeper stands out clearly.
  const isBlueish = rgb ? rgb[2] > 140 && rgb[2] > rgb[0] + 35 : false;
  return isBlueish
    ? { primary: "#facc15", secondary: "#1e293b" }
    : { primary: "#38bdf8", secondary: "#0c4a6e" };
}

const EMPTY_SHIRT_PATH =
  "M30 6 L12 14 L2 36 L16 42 L20 34 V94 H80 V34 L84 42 L98 36 L88 14 L70 6 C66 14 58 18 50 18 C42 18 34 14 30 6 Z";

/** Club-coloured jersey SVG icon with proportionally scaled shirt number. */
export function MiniJersey({
  gk,
  number,
  empty,
  kit,
  size = 22,
}: {
  gk?: boolean;
  number?: number | string | null;
  empty?: boolean;
  kit?: Pick<KitView, "primary" | "secondary" | "pattern" | "details">;
  size?: number;
}) {
  const gkColors = gkKitFor(kit);
  const primary = gk ? gkColors.primary : (kit?.primary ?? "#dc2626");
  const secondary = gk ? gkColors.secondary : (kit?.secondary ?? "#ffffff");
  const pattern = gk ? "plain" : (kit?.pattern ?? "plain");
  const lightBase = !empty && isLightHex(primary) && (pattern === "plain" || isLightHex(secondary));
  const numFont = Math.max(8.5, Math.round(size * 0.31));

  return (
    <span
      className={`v3t-jersey-icon ${empty ? "is-empty" : ""} ${size >= 36 ? "is-large" : ""}`}
      style={{ width: size, height: size }}
    >
      {empty ? (
        <svg viewBox="0 0 100 100" width={size} height={size} aria-hidden="true">
          <path
            d={EMPTY_SHIRT_PATH}
            fill="rgba(255,255,255,0.08)"
            stroke="rgba(255,255,255,0.52)"
            strokeWidth="4.5"
            strokeDasharray="8 5"
            strokeLinejoin="round"
          />
        </svg>
      ) : (
        <Kit primary={primary} secondary={secondary} pattern={pattern} details={gk ? undefined : kit?.details} size={size} />
      )}
      {!empty && number !== undefined && number !== null && (
        <span
          className={`v3t-jersey-num ${lightBase ? "on-light" : ""}`}
          style={{ fontSize: `${numFont}px` }}
        >
          {number}
        </span>
      )}
    </span>
  );
}

/** Green/amber/red condition heart icon matching the reference screenshots. */
export function ConditionHeart({ condition }: { condition: number }) {
  const pct = Math.round(condition * 100);
  const tone = pct >= 82 ? "good" : pct >= 65 ? "mid" : "low";
  return (
    <span className={`v3t-heart tone-${tone}`} title={`Condition: ${pct}%`}>
      <svg width="14" height="14" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
        <path d="M12 21.35l-1.45-1.32C5.4 15.36 2 12.28 2 8.5 2 5.42 4.42 3 7.5 3c1.74 0 3.41.81 4.5 2.09C13.09 3.81 14.76 3 16.5 3 19.58 3 22 5.42 22 8.5c0 3.78-3.4 6.86-8.55 11.54L12 21.35z" />
      </svg>
    </span>
  );
}

export function FreshnessBadge({ freshness }: { freshness: string }) {
  const f = freshness.toLowerCase();
  const tone = f.includes("fresh") || f.includes("sharp") ? "good" : f.includes("tired") || f.includes("jaded") ? "low" : "mid";
  const sym = tone === "good" ? "▲" : tone === "low" ? "▼" : "●";
  return (
    <span className={`v3t-shp tone-${tone}`} title={`Sharpness / Freshness: ${freshness}`}>
      {sym}
    </span>
  );
}

function positionFullTitle(pos: Position, spotCode: string): string {
  const map: Record<Position, string> = {
    GK: "GOALKEEPER",
    LB: "FULL-BACK (LEFT)",
    CB: "CENTRAL DEFENDER",
    RB: "FULL-BACK (RIGHT)",
    DM: "DEFENSIVE MIDFIELDER",
    CM: "CENTRAL MIDFIELDER",
    AM: "ATTACKING MIDFIELDER",
    LW: "ATTACKING MIDFIELDER (LEFT)",
    RW: "ATTACKING MIDFIELDER (RIGHT)",
    ST: "STRIKER (CENTRE)",
  };
  return `${map[pos] ?? pos} (${spotCode})`;
}

/** Summarise active custom/role/duty player instructions for the popover strip. */
function summarisePlayerInstructions(
  plan: SlotPlan,
  phase: "ip" | "oop",
  previewRoleId: TacticalRole | undefined,
  previewDuty: AnyDuty | null | undefined,
  mentality: number | undefined,
  ipEntry?: RoleEntry,
  oopEntry?: RoleEntry,
): { label: string; kind: "duty" | "custom" }[] {
  const dutyLabels = getDutyInstructions(previewRoleId, phase, previewDuty, mentality);
  const customItems = getPlayerInstructionItems(plan, ipEntry, oopEntry, undefined, mentality).filter(
    (i) => i.kind === "selected",
  );
  const seen = new Set<string>();
  const out: { label: string; kind: "duty" | "custom" }[] = [];
  for (const label of dutyLabels) {
    const key = label.toLowerCase();
    if (!seen.has(key)) {
      seen.add(key);
      out.push({ label, kind: "duty" });
    }
  }
  for (const item of customItems) {
    const key = item.label.toLowerCase();
    if (!seen.has(key)) {
      seen.add(key);
      out.push({ label: item.label, kind: "custom" });
    }
  }
  if (out.length === 0 && phase === "ip") {
    const roleItems = getPlayerInstructionItems(plan, ipEntry, oopEntry, undefined, mentality);
    for (const item of roleItems) {
      out.push({ label: item.label, kind: "duty" });
    }
  }
  return out;
}

/* =====================================================================
   POPOVER 1: ROLE, INLINE DUTIES & PERSONALIZED INSTRUCTIONS
   Opens when clicking on the player's role badge on the pitch board.
   Option A (Minimalist Hybrid):
     - In-Possession roles show curated inline duties (Defend / Support / Attack / Automatic)
     - Out-of-Possession roles stay clean EXCEPT CBs (Defend / Stopper / Cover) and Sweeper Keeper (Defend / Support / Attack)
   ===================================================================== */
export function RolePopoverV3({
  slotIndex,
  slot,
  oopSlot,
  player,
  plan,
  catalogue,
  view,
  teamInstructions,
  disabled,
  initialPhase = "ip",
  teammates,
  opponents,
  onChangePlan,
  onSwitchToSwap,
  onOpenProfile,
  onClose,
}: {
  slotIndex: number;
  slot: Slot;
  oopSlot: Slot;
  player: Pick<SquadRow, "id" | "name"> | undefined;
  plan: SlotPlan | undefined;
  catalogue: Catalogue;
  view?: TacticView;
  teamInstructions?: Instructions;
  disabled: boolean;
  initialPhase?: "ip" | "oop";
  teammates: { slot: number; label: string; plan?: SlotPlan }[];
  opponents?: OpponentPlayer[];
  onChangePlan: (next: SlotPlan) => void;
  onSwitchToSwap?: () => void;
  onOpenProfile?: (id: Id) => void;
  onClose: () => void;
}) {
  const [rolePhase, setRolePhase] = useState<"ip" | "oop">(initialPhase);
  const [editInstr, setEditInstr] = useState(false);
  const [hovered, setHovered] = useState<{ role: TacticalRole; duty?: AnyDuty } | null>(null);

  useEffect(() => {
    setRolePhase(initialPhase);
    setHovered(null);
  }, [slotIndex, initialPhase]);

  const activePos = rolePhase === "ip" ? slot.position : oopSlot.position;
  const spotCode = spotLabel(slot.x, slot.y, slot.position);
  const validRoles = useMemo(() => {
    const ph = rolePhase === "ip" ? "in_possession" : "out_of_possession";
    return catalogue.roles.filter((r) => r.positions.includes(activePos) && (r.phase === "both" || r.phase === ph));
  }, [catalogue.roles, activePos, rolePhase]);

  const currentRoleId = rolePhase === "ip" ? plan?.role : (plan?.oop_role ?? plan?.role);
  const ipEntry = catalogue.roles.find((r) => r.role === plan?.role);
  const oopEntry = catalogue.roles.find((r) => r.role === (plan?.oop_role ?? plan?.role));
  const famPair = view?.role_familiarity?.[slotIndex];
  const famPct = famPair ? Math.round((rolePhase === "ip" ? famPair[0] : famPair[1]) * 100) : null;
  const ratings = player && view ? view.role_ratings[player.id] : undefined;
  const resolvedTeamInstr = teamInstructions ?? view?.tactic.instructions;
  const mentality = resolvedTeamInstr?.mentality ?? 50;

  const activeIpDuty = getActiveIpDuty(plan, ipEntry ?? plan?.role, slot.position);
  const activeOopDuty = getActiveOopDuty(plan, oopEntry ?? (plan?.oop_role ?? plan?.role));
  const currentDuty: AnyDuty | null = rolePhase === "ip" ? activeIpDuty : activeOopDuty;

  const previewRoleId = hovered?.role ?? currentRoleId;
  const previewRoleEntry = catalogue.roles.find((r) => r.role === previewRoleId);
  const previewDuty: AnyDuty | null = useMemo(() => {
    if (hovered) {
      if (hovered.duty) return hovered.duty;
      if (hovered.role === currentRoleId) return currentDuty;
      return rolePhase === "ip"
        ? getDefaultIpDuty(previewRoleEntry ?? hovered.role, activePos)
        : getDefaultOopDuty(previewRoleEntry ?? hovered.role);
    }
    return currentDuty;
  }, [hovered, currentRoleId, currentDuty, rolePhase, previewRoleEntry, activePos]);

  const instrSummary = plan
    ? summarisePlayerInstructions(plan, rolePhase, previewRoleId, previewDuty, mentality, ipEntry, oopEntry)
    : [];
  const dutyBlurb = getDutyDescription(previewRoleId, rolePhase, previewDuty, mentality);
  const previewArrows = getDutyArrows(previewRoleEntry, rolePhase, previewDuty, mentality);

  const selectRole = (role: TacticalRole) => {
    if (!plan || disabled) return;
    const entry = catalogue.roles.find((r) => r.role === role);
    if (rolePhase === "ip") {
      const allowed = getAllowedIpDuties(entry ?? role);
      const nextDuty: IpDuty =
        plan.ip_duty && allowed.includes(plan.ip_duty)
          ? plan.ip_duty
          : getDefaultIpDuty(entry ?? role, slot.position);
      onChangePlan({ ...plan, role, ip_duty: nextDuty });
    } else {
      const allowed = getAllowedOopDuties(entry ?? role);
      const nextOopDuty: OopDuty | null =
        allowed.length === 0
          ? null
          : plan.oop_duty && allowed.includes(plan.oop_duty)
            ? plan.oop_duty
            : getDefaultOopDuty(entry ?? role);
      onChangePlan({ ...plan, oop_role: role, oop_duty: nextOopDuty });
    }
  };

  const selectRoleAndDuty = (role: TacticalRole, duty: AnyDuty) => {
    if (!plan || disabled) return;
    if (rolePhase === "ip") {
      onChangePlan({ ...plan, role, ip_duty: duty as IpDuty });
    } else {
      onChangePlan({ ...plan, oop_role: role, oop_duty: duty as OopDuty });
    }
  };

  return (
    <div className="v3t-pop-backdrop" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="v3t-pop v3t-pop-role" role="dialog" aria-label="Player role and duties">
        <header className="v3t-role-pop-head">
          <div className="v3t-role-pop-badges">
            <span className="v3t-pill-pos">Position</span>
            <span className="v3t-pill-pers">
              {player && view?.tactic.personalized?.some((p) => p.player === player.id && p.position === slot.position)
                ? `Personalized · ${player.name}`
                : player
                  ? `${player.name} · ${spotCode}`
                  : spotCode}
            </span>
          </div>
          <div className="v3t-role-pop-right">
            {famPct !== null && (
              <span className="v3t-fam-badge">
                {positionFullTitle(activePos, spotCode)} Familiarity:
                <i className={`v3t-fam-dot ${famPct >= 75 ? "good" : famPct >= 50 ? "mid" : "low"}`} />
                <strong>{famPct}%</strong>
              </span>
            )}
            {onSwitchToSwap && (
              <button type="button" className="v3t-pop-switch" onClick={onSwitchToSwap}>
                Swap Player
              </button>
            )}
            {player && onOpenProfile && (
              <button type="button" className="v3t-pop-switch" onClick={() => { onClose(); onOpenProfile(player.id); }}>
                Profile
              </button>
            )}
            <button type="button" className="v3t-pop-close" onClick={onClose} aria-label="Close">
              ×
            </button>
          </div>
        </header>

        <div className="v3t-role-pop-sub">
          <span className="muted small">
            {player
              ? `${player.name} will use this role and duty whenever playing at ${spotCode}.`
              : `Assign a tactical role and duty for ${spotCode}.`}
          </span>
          <div className="v3t-phase-toggle" role="tablist">
            <button
              type="button"
              role="tab"
              aria-selected={rolePhase === "ip"}
              className={rolePhase === "ip" ? "active" : ""}
              onClick={() => {
                setRolePhase("ip");
                setHovered(null);
              }}
            >
              In Possession Role
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={rolePhase === "oop"}
              className={rolePhase === "oop" ? "active" : ""}
              onClick={() => {
                setRolePhase("oop");
                setHovered(null);
              }}
            >
              Out of Possession Role
            </button>
          </div>
        </div>

        {/* Two-column body: compact role+duty rows on left, live Instructions + Description + Mini-Pitch on right */}
        <div className="v3t-role-body">
          <div className="v3t-role-list" onMouseLeave={() => setHovered(null)}>
            {validRoles.map((r) => {
              const selected = r.role === currentRoleId;
              const isHoveredRow = hovered?.role === r.role;
              const showDuties = selected || isHoveredRow;
              const rRating = ratings?.[r.role];
              const liked = player && view?.likes[player.id]?.includes(r.role);
              const disliked = player && view?.dislikes[player.id]?.includes(r.role);
              const duties: AnyDuty[] = rolePhase === "ip" ? getAllowedIpDuties(r) : getAllowedOopDuties(r);

              return (
                <div
                  key={r.role}
                  className={`v3t-role-item-row ${selected ? "selected" : ""} ${isHoveredRow ? "is-hovered" : ""}`}
                  onMouseEnter={() => setHovered({ role: r.role })}
                >
                  <button
                    type="button"
                    className={`v3t-role-pill-btn ${selected ? "selected" : ""}`}
                    disabled={disabled}
                    onClick={() => selectRole(r.role)}
                  >
                    <StarMeter rating={rRating ?? 65} size={10} />
                    <span className="v3t-role-pill-name">{r.name}</span>
                    {liked && <span className="v3t-role-tag like" title="Player prefers this role">♥</span>}
                    {disliked && <span className="v3t-role-tag dislike" title="Player dislikes this role">!</span>}
                  </button>

                  {showDuties && duties.length > 0 && (
                    <div className="v3t-duty-pills" role="group" aria-label={`${r.name} duties`}>
                      {duties.map((d) => {
                        const isDutySelected = selected && currentDuty === d;
                        const isDutyHovered = isHoveredRow && hovered?.duty === d;
                        const disp = getDutyDisplay(d, mentality);
                        const dFit = estimateDutyFit(rRating ?? 72, r, rolePhase, d);
                        return (
                          <button
                            key={d}
                            type="button"
                            disabled={disabled}
                            aria-pressed={isDutySelected}
                            aria-label={`${r.name} ${dutyLabel(d)} duty`}
                            title={disp.resolved ? `Automatic — resolves to ${disp.resolved} under current mentality` : `${r.name} (${disp.full})`}
                            className={`v3t-duty-pill tone-${disp.tone} ${isDutySelected ? "active" : ""} ${isDutyHovered ? "is-hovered" : ""}`}
                            onMouseEnter={(e) => {
                              e.stopPropagation();
                              setHovered({ role: r.role, duty: d });
                            }}
                            onClick={(e) => {
                              e.stopPropagation();
                              selectRoleAndDuty(r.role, d);
                            }}
                          >
                            <StarMeter rating={dFit} size={9} />
                            <span>{dutyLabel(d)}</span>
                          </button>
                        );
                      })}
                    </div>
                  )}

                  {selected && duties.length === 0 && (
                    <div className="v3t-duty-pills">
                      <span className="v3t-duty-pill-static">
                        <span>Out of Possession</span>
                      </span>
                      <span className="v3t-duty-meta">
                        {rRating !== undefined ? `Fit ${rRating}` : roleShort(r.name)}
                      </span>
                    </div>
                  )}
                </div>
              );
            })}
          </div>

          {/* Right Live Preview Pane: Instructions + Description + Mini Tactical Pitch */}
          <aside className="v3t-role-detail-pane">
            {previewRoleEntry && (
              <div className="v3t-detail-banner">
                <span className="v3t-preview-tag">
                  {previewDuty
                    ? `${previewRoleEntry.name} · ${getDutyDisplay(previewDuty, mentality).full}`
                    : `${previewRoleEntry.name} · Out of Possession`}
                </span>
              </div>
            )}

            <div className="v3t-role-section">
              <div className="v3t-role-sec-head">
                <button
                  type="button"
                  className="v3t-sec-link"
                  onClick={() => setEditInstr(true)}
                >
                  <span>INSTRUCTIONS</span>
                  <span>✎ Edit</span>
                </button>
              </div>
              <div className="v3t-instr-chips">
                {instrSummary.map((item) => (
                  <span key={`${item.kind}-${item.label}`} className={`v3t-instr-chip kind-${item.kind}`}>
                    {item.label}
                  </span>
                ))}
              </div>
            </div>

            {previewRoleEntry && (
              <div className="v3t-role-section v3t-role-desc-sec">
                <div className="v3t-role-sec-head">
                  <span className="v3t-sec-kicker">DESCRIPTION</span>
                </div>
                <div className="v3t-role-desc-stack">
                  <div className="v3t-role-desc-top">
                    <div className="v3t-role-mini-pitch" aria-hidden="true">
                      <svg viewBox="0 0 100 100" width="96" height="96">
                        <rect x="2" y="2" width="96" height="96" fill="#0d0a1a" stroke="rgba(255,255,255,0.22)" strokeWidth="1.5" />
                        <rect x="24" y="2" width="52" height="18" fill="none" stroke="rgba(255,255,255,0.28)" strokeWidth="1.2" />
                        <line x1="2" y1="50" x2="98" y2="50" stroke="rgba(255,255,255,0.18)" strokeWidth="1" />
                        <circle cx="50" cy="50" r="14" fill="none" stroke="rgba(255,255,255,0.18)" strokeWidth="1" />
                        {/* Player starting dot + duty-scaled movement arrows */}
                        <circle cx={15 + slot.y * 70} cy={88 - slot.x * 78} r="5" fill="#ffffff" stroke="#7c3aed" strokeWidth="2" />
                        {previewArrows.slice(0, 2).map(([fwd, out, kind], k) => {
                          const x1 = 15 + slot.y * 70;
                          const y1 = 88 - slot.x * 78;
                          const side = slot.y < 0.5 ? -1 : 1;
                          const x2 = Math.max(10, Math.min(90, x1 + out * side * 70));
                          const y2 = Math.max(10, Math.min(90, y1 - fwd * 78));
                          const strokeColor =
                            previewDuty === "stopper"
                              ? "#fb7185"
                              : previewDuty === "cover"
                                ? "#22d3ee"
                                : kind === "ball"
                                  ? "#22c55e"
                                  : "#a855f7";
                          return (
                            <g key={k}>
                              <line
                                x1={x1}
                                y1={y1}
                                x2={x2}
                                y2={y2}
                                stroke={strokeColor}
                                strokeWidth="2.4"
                                strokeDasharray={kind === "def" ? "3 2" : undefined}
                              />
                              <circle cx={x2} cy={y2} r="3.5" fill={strokeColor} />
                            </g>
                          );
                        })}
                      </svg>
                    </div>
                    <p className="v3t-role-base-desc">{previewRoleEntry.description}</p>
                  </div>
                  {dutyBlurb ? (
                    <p className="v3t-duty-blurb">{dutyBlurb}</p>
                  ) : (
                    previewRoleEntry.movement && <p className="v3t-duty-blurb">{previewRoleEntry.movement}</p>
                  )}
                </div>
              </div>
            )}
          </aside>
        </div>

        {editInstr && plan && resolvedTeamInstr && (
          <PlayerInstructionsModal
            plan={plan}
            slotIndex={slotIndex}
            slot={slot}
            oopSlot={oopSlot}
            targetLabel={player ? `${player.name} (${spotCode})` : `Position (${spotCode})`}
            catalogue={catalogue}
            teamInstructions={resolvedTeamInstr}
            ratings={ratings}
            likes={player ? view?.likes[player.id] : undefined}
            dislikes={player ? view?.dislikes[player.id] : undefined}
            opponents={opponents}
            teammates={teammates.map((t) => ({ ...t, plan: t.plan ?? view?.tactic.plans[t.slot] }))}
            disabled={disabled}
            onSave={onChangePlan}
            onClose={() => setEditInstr(false)}
          />
        )}
      </div>
    </div>
  );
}

/* =====================================================================
   POPOVER 2: SWAP / SELECT PLAYER FOR POSITION (image_5.png)
   Opens when clicking on the player's name on the left pitch board.
   ===================================================================== */
export function SwapPlayerPopoverV3({
  slotIndex,
  slot,
  currentPlayer,
  lineup,
  bench,
  squad,
  tactic,
  catalogue,
  view,
  kit,
  disabled,
  onPickPlayer,
  onSwitchToRole,
  onOpenProfile,
  onClose,
}: {
  slotIndex: number;
  slot: Slot;
  currentPlayer: SquadRow | undefined;
  lineup: (Id | null)[];
  bench: Id[];
  squad: SquadRow[];
  tactic: Tactic;
  catalogue: Catalogue;
  view: TacticView;
  kit?: KitView;
  disabled: boolean;
  onPickPlayer: (playerId: Id | null) => void;
  onSwitchToRole: () => void;
  onOpenProfile?: (id: Id) => void;
  onClose: () => void;
}) {
  const [filterMode, setFilterMode] = useState<"all" | "available" | "natural">("all");
  const spotCode = spotLabel(slot.x, slot.y, slot.position);
  const roleId = tactic.plans[slotIndex]?.role;
  const roleEntry = catalogue.roles.find((r) => r.role === roleId);
  const roleCode = roleEntry ? roleShort(roleEntry.name) : spotCode;

  const slotCodeForPlayer = (id: Id): { label: string; isXi: boolean; isSub: boolean } => {
    const xiIdx = lineup.indexOf(id);
    if (xiIdx >= 0) {
      const s = view.slots[xiIdx];
      return { label: s ? spotLabel(s.x, s.y, s.position) : `XI`, isXi: true, isSub: false };
    }
    const subIdx = bench.indexOf(id);
    if (subIdx >= 0) return { label: `S${subIdx + 1}`, isXi: false, isSub: true };
    return { label: "", isXi: false, isSub: false };
  };

  const candidates = useMemo(() => {
    const list = squad.filter((p) => !p.loaned_to);
    const filtered = list.filter((p) => {
      if (filterMode === "available") return p.injury_days === 0 && p.suspended === 0 && !p.on_leave_until;
      if (filterMode === "natural") return p.position === slot.position || p.other_positions.includes(slot.position);
      return true;
    });
    return [...filtered].sort((a, b) => {
      const ra = (roleId ? view.role_ratings[a.id]?.[roleId] : a.ability) ?? a.ability;
      const rb = (roleId ? view.role_ratings[b.id]?.[roleId] : b.ability) ?? b.ability;
      return rb - ra;
    });
  }, [squad, filterMode, slot.position, roleId, view.role_ratings]);

  const recommended = useMemo(
    () =>
      candidates.find(
        (p) => p.id !== currentPlayer?.id && p.injury_days === 0 && p.suspended === 0 && !p.on_leave_until,
      ) ?? null,
    [candidates, currentPlayer],
  );

  return (
    <div className="v3t-pop-backdrop" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="v3t-pop v3t-pop-swap" role="dialog" aria-label="Swap or select player">
        <header className="v3t-swap-head">
          <div className="v3t-swap-titles">
            <strong>{positionFullTitle(slot.position, spotCode)}</strong>
            <span className="v3t-swap-sub">
              {currentPlayer ? `SWAP ${currentPlayer.name.split(" ").slice(-1)[0].toUpperCase()} WITH…` : "PICK PLAYER FOR POSITION"}
            </span>
          </div>
          <div className="v3t-swap-head-actions">
            {currentPlayer && (
              <button
                type="button"
                className="v3t-remove-btn"
                disabled={disabled}
                onClick={() => {
                  onPickPlayer(null);
                  onClose();
                }}
              >
                Remove {currentPlayer.name.split(" ").slice(-1)[0]} from position
              </button>
            )}
            <button type="button" className="v3t-pop-switch" onClick={onSwitchToRole}>
              Role &amp; Instructions
            </button>
            {currentPlayer && onOpenProfile && (
              <button
                type="button"
                className="v3t-pop-switch"
                onClick={() => {
                  onClose();
                  onOpenProfile(currentPlayer.id);
                }}
              >
                Profile
              </button>
            )}
            <button type="button" className="v3t-pop-close" onClick={onClose} aria-label="Close">
              ×
            </button>
          </div>
        </header>

        <div className="v3t-swap-toolbar">
          <span className="muted small">
            Role: <strong style={{ color: "#fff" }}>{roleEntry?.name ?? roleCode}</strong>
          </span>
          <div className="v3t-phase-toggle">
            <button type="button" className={filterMode === "all" ? "active" : ""} onClick={() => setFilterMode("all")}>
              All Squad
            </button>
            <button type="button" className={filterMode === "available" ? "active" : ""} onClick={() => setFilterMode("available")}>
              Available
            </button>
            <button type="button" className={filterMode === "natural" ? "active" : ""} onClick={() => setFilterMode("natural")}>
              Natural Fit
            </button>
          </div>
        </div>

        <div className="v3t-swap-table-wrap">
          <table className="v3t-swap-table">
            <thead>
              <tr>
                <th style={{ width: 22 }} />
                <th>PKD</th>
                <th>INF</th>
                <th>PLAYER</th>
                <th>ROLE</th>
                <th>ROLE ABILITY</th>
                <th className="center-text">CON</th>
                <th className="center-text">SHP</th>
                <th>POSITION</th>
                <th className="num">APPS</th>
                <th className="num">GLS</th>
                <th className="num">AV RAT</th>
              </tr>
            </thead>
            <tbody>
              {candidates.map((p) => {
                const pkd = slotCodeForPlayer(p.id);
                const isCur = p.id === currentPlayer?.id;
                const isRec = recommended?.id === p.id;
                const unavail = p.injury_days > 0 || p.suspended > 0 || Boolean(p.on_leave_until);
                const rRating = roleId ? view.role_ratings[p.id]?.[roleId] : p.ability;
                const allPos = [p.position, ...p.other_positions].join(", ");
                const avg = p.average_rating;
                return (
                  <tr
                    key={p.id}
                    className={`v3t-swap-row ${isCur ? "is-current" : ""} ${unavail ? "is-unavail" : ""}`}
                    onClick={() => {
                      if (disabled || unavail || isCur) return;
                      onPickPlayer(p.id);
                      onClose();
                    }}
                  >
                    <td className="center-text">
                      {isCur ? (
                        <span className="v3t-check-mark" title="Currently picked">✓</span>
                      ) : isRec ? (
                        <span className="v3t-rec-mark" title="Recommended replacement">★</span>
                      ) : null}
                    </td>
                    <td>
                      {pkd.label && (
                        <span className={`v3t-pkd-pill ${pkd.isXi ? "xi" : "sub"}`}>{pkd.label}</span>
                      )}
                    </td>
                    <td>
                      {p.injury_days > 0 ? (
                        <span className="v3t-inf-tag inj">Inj</span>
                      ) : p.suspended > 0 ? (
                        <span className="v3t-inf-tag sus">Sus</span>
                      ) : p.on_leave_until ? (
                        <span className="v3t-inf-tag yel" title={`On leave until ${p.on_leave_until}`}>Lve</span>
                      ) : p.yellows >= 4 ? (
                        <span className="v3t-inf-tag yel">Yel</span>
                      ) : p.listed ? (
                        <span className="v3t-inf-tag wnt">Lst</span>
                      ) : p.youth ? (
                        <span className="v3t-inf-tag u21">Yth</span>
                      ) : null}
                    </td>
                    <td>
                      <span className="v3t-player-cell">
                        <MiniJersey gk={p.position === "GK"} number={p.number} kit={kit} size={20} />
                        <strong>{p.name}</strong>
                      </span>
                    </td>
                    <td className="muted small">{roleCode}</td>
                    <td>
                      <StarMeter rating={rRating ?? p.ability} size={11} />
                    </td>
                    <td className="center-text">
                      <ConditionHeart condition={p.condition} />
                    </td>
                    <td className="center-text">
                      <FreshnessBadge freshness={p.freshness} />
                    </td>
                    <td className="muted small">{allPos}</td>
                    <td className="num">{p.apps}</td>
                    <td className="num">{p.goals}</td>
                    <td className="num">
                      {avg !== null ? (
                        <span className={`v3t-avrat ${avg >= 7.0 ? "good" : avg >= 6.5 ? "mid" : "low"}`}>
                          {avg.toFixed(2)}
                        </span>
                      ) : (
                        <span className="muted">—</span>
                      )}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>

        {recommended && (
          <footer className="v3t-swap-foot">
            <span className="v3t-rec-mark">★</span>
            <span>
              Assistant&apos;s Recommended Replacement: <strong>{recommended.name}</strong>
            </span>
          </footer>
        )}
      </div>
    </div>
  );
}
