import { useEffect, useState } from "react";
import { api, label, money } from "../api";
import type { Id, PlayerDetail } from "../types";
import Face from "./Face";
import Background from "./Background";
import { formatAttr, usePrefs, type AttrScale } from "../ui/prefs";

const GROUPS: [string, string[]][] = [
  [
    "Technical",
    [
      "corners",
      "crossing",
      "dribbling",
      "finishing",
      "first_touch",
      "free_kick_taking",
      "heading",
      "long_shots",
      "long_throws",
      "marking",
      "passing",
      "penalty_taking",
      "tackling",
      "technique",
    ],
  ],
  [
    "Physical",
    [
      "acceleration",
      "agility",
      "balance",
      "jumping",
      "natural_fitness",
      "pace",
      "stamina",
      "strength",
    ],
  ],
  [
    "Mental",
    [
      "aggression",
      "anticipation",
      "bravery",
      "composure",
      "concentration",
      "decisions",
      "determination",
      "flair",
      "leadership",
      "off_ball",
      "positioning",
      "teamwork",
      "vision",
      "work_rate",
    ],
  ],
  [
    "Goalkeeping",
    [
      "aerial_reach",
      "command_of_area",
      "communication",
      "eccentricity",
      "handling",
      "kicking",
      "one_on_ones",
      "gk_positioning",
      "reflexes",
      "rushing_out",
      "tendency_to_punch",
      "throwing",
    ],
  ],
];

function Bar({ name, value, scale }: { name: string; value: number; scale: AttrScale }) {
  const tone = value >= 75 ? "high" : value >= 50 ? "mid" : "low";
  return (
    <div className="bar">
      <span>{label(name)}</span>
      <span className="track">
        <span className={`fill ${tone}`} style={{ width: `${value}%` }} />
      </span>
      <span className="num">{formatAttr(value, scale)}</span>
    </div>
  );
}

export default function PlayerDrawer({
  playerId,
  onClose,
}: {
  playerId: Id;
  onClose: () => void;
}) {
  const [prefs] = usePrefs();
  const [expanded, setExpanded] = useState(false);
  const [d, setD] = useState<PlayerDetail | null>(null);

  const [portrait, setPortrait] = useState<string | null>(null);
  useEffect(() => {
    setD(null);
    setPortrait(null);
    api.playerDetail(playerId).then(setD);
    api
      .portraitGet({ kind: "player", id: playerId })
      .then(setPortrait)
      .catch(() => setPortrait(null));
  }, [playerId]);

  useEffect(() => {
    const key = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [onClose]);

  return (
    <div className="drawer-backdrop" onClick={onClose}>
      <aside
        className={`drawer ${expanded ? "expanded" : ""}`}
        onClick={(e) => e.stopPropagation()}
        aria-label="Player details"
      >
        <div className="modal-win-actions">
          <button
            type="button"
            className="modal-win-btn"
            onClick={() => setExpanded((v) => !v)}
            aria-label={expanded ? "Restore drawer width" : "Expand drawer"}
            title={expanded ? "Restore drawer width" : "Expand drawer"}
          >
            {expanded ? (
              <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                <polyline points="6 2 6 6 2 6" />
                <line x1="2" y1="2" x2="6" y2="6" />
                <polyline points="10 14 10 10 14 10" />
                <line x1="14" y1="14" x2="10" y2="10" />
                <polyline points="10 2 10 6 14 6" />
                <line x1="14" y1="2" x2="10" y2="6" />
                <polyline points="6 14 6 10 2 10" />
                <line x1="2" y1="14" x2="6" y2="10" />
              </svg>
            ) : (
              <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                <polyline points="10 2 14 2 14 6" />
                <line x1="9.5" y1="6.5" x2="14" y2="2" />
                <polyline points="6 14 2 14 2 10" />
                <line x1="6.5" y1="9.5" x2="2" y2="14" />
                <polyline points="2 6 2 2 6 2" />
                <line x1="6.5" y1="6.5" x2="2" y2="2" />
                <polyline points="14 10 14 14 10 14" />
                <line x1="9.5" y1="9.5" x2="14" y2="14" />
              </svg>
            )}
          </button>
          <button
            type="button"
            className="modal-win-btn modal-win-close"
            onClick={onClose}
            aria-label="Close"
            title="Close"
          >
            <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" aria-hidden="true">
              <line x1="3.5" y1="3.5" x2="12.5" y2="12.5" />
              <line x1="12.5" y1="3.5" x2="3.5" y2="12.5" />
            </svg>
          </button>
        </div>
        {!d ? (
          <p className="muted">Loading player…</p>
        ) : (
          <>
            <div className="row tight drawer-head">
              <Face
                look={d.player.appearance}
                shirt={d.kit?.[0]}
                collar={d.kit?.[1]}
                size={72}
                portrait={portrait}
                title={`${d.player.person.first_name} ${d.player.person.last_name}`}
              />
              <h2>
                {d.player.person.first_name} {d.player.person.last_name}
              </h2>
            </div>
            <p className="muted">
              {d.player.position}
              {d.player.other_positions.length > 0 &&
                ` (${d.player.other_positions.join(", ")})`}{" "}
              · age {d.age} · {d.player.person.nationality} ·{" "}
              {label(d.player.foot)} foot · {d.club ? d.club[1] : "Free agent"}
            </p>
            <dl className="facts">
              <dt>Ability</dt>
              <dd>{d.player.ability}</dd>
              <dt>Value</dt>
              <dd>{money(d.player.value)}</dd>
              <dt>Contract</dt>
              <dd>
                {d.player.contract
                  ? `${money(d.player.contract.wage_weekly)} / wk until ${d.player.contract.expires}`
                  : "None"}
              </dd>
              <dt>Agent</dt>
              <dd>{d.agent ?? "None"}</dd>
              <dt>Build</dt>
              <dd>
                {d.player.appearance.height_cm} cm,{" "}
                {d.player.appearance.weight_kg} kg,{" "}
                {label(d.player.appearance.build)}
              </dd>
              <dt>Hair</dt>
              <dd>
                {d.player.appearance.hair_colour},{" "}
                {d.player.appearance.hair_style.toLowerCase()}
              </dd>
            </dl>
            {GROUPS.filter(
              ([g]) => g !== "Goalkeeping" || d.player.position === "GK",
            ).map(([group, names]) => (
              <section key={group}>
                <h3>{group}</h3>
                {names.map((n) => (
                  <Bar key={n} name={n} value={d.player.attributes[n]} scale={prefs.attrScale} />
                ))}
              </section>
            ))}
            <Background
              facts={d.background}
              groups={["Identity", "Life", "Football", "Plans", "Contract", "Looks", "Style"]}
            />
            <section>
              <h3>Hidden traits</h3>
              <p className="muted small">
                Shown here for the world browser. In a career these are revealed
                through scouting.
              </p>
              {Object.entries(d.player.hidden).map(([k, v]) => (
                <Bar key={k} name={k} value={v} scale={prefs.attrScale} />
              ))}
            </section>
          </>
        )}
      </aside>
    </div>
  );
}
