import { useEffect, useMemo, useState } from "react";
import PortraitFrame from "../../studio/PortraitFrame";
import { useStudioArt } from "../../studio/art";
import "../../recruitment/recruitment.css";
import { NationLink } from "../../intl/NationLink";
import { ClubLink, CompetitionLink, useGameNav } from "../../ui/GameNav";
import { useFollows } from "../../ui/FollowStore";
import { api, label, money, niceDate } from "../../api";
import type {
  Catalogue,
  Id,
  PlayerProfile as Profile,
  Position,
  TalkKind,
} from "../../types";
import Face from "../../components/Face";
import Modal from "../../ui/Modal";
import { formatAttr, usePrefs } from "../../ui/prefs";
import "../../attributes/attributes.css";
import { clubVars } from "../../ui/clubColours";
import Tabs from "../../ui/Tabs";
import Background from "../../components/Background";
import { FitDots, fitWord } from "./tactics/controls";
import { pdsApi } from "../../pds/api";
import PdsPlayerBar from "../../pds/PdsPlayerBar";
import { boostClass } from "../../pds/StateChips";
import { iconOf } from "../../pds/icons";
import type { PlayerPds } from "../../pds/types";
import Visuals from "../../analytics/Visuals";
import { anApi } from "../../analytics/api";
import type { PlayerAnalysisView } from "../../analytics/types";
import { openPhone, phoneApi } from "../../phone/api";
import PlayerAnalysisPanel from "./analysis/PlayerAnalysisPanel";
import PlayerMatchLog from "./analysis/PlayerMatchLog";
import ReportDialog from "../../scouting/ReportDialog";
import PlayerProfileV3Overview from "./PlayerProfileV3";
import PlayerDayScheduleCard from "../../agenda/PlayerDayScheduleCard";
import { V4PlayerBroadcastHeader } from "../../ui/V4EntityHeaders";

export const COLUMNS: [string, string[]][] = [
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
];
export const KEEPING = [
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
];

export const TIPS: Record<string, string> = {
  passing: "Accuracy and range of passing",
  first_touch: "Control when receiving the ball",
  dribbling: "Carrying the ball past opponents",
  crossing: "Delivery from wide areas",
  finishing: "Converting chances inside the box",
  long_shots: "Shooting from distance",
  heading: "Winning and directing headers",
  tackling: "Winning the ball cleanly",
  marking: "Staying close to an opponent",
  corners: "Delivery from corners",
  free_kick_taking: "Shooting and delivering from free kicks",
  penalty_taking: "Scoring from the spot",
  long_throws: "Distance and accuracy of throw-ins",
  technique: "Quality of touch and execution on the ball",
  anticipation: "Reading what will happen next",
  determination: "Drive to succeed, on and off the pitch",
  flair: "Creativity and the unexpected",
  natural_fitness: "How fast they refill short-burst energy between sprints, recover fitness overnight, and how well they age",
  vision: "Seeing passes others miss",
  decisions: "Choosing the right option",
  composure: "Calm under pressure",
  positioning: "Reading the game without the ball (defending)",
  off_ball: "Movement into space (attacking)",
  work_rate: "Effort off the ball",
  aggression: "Willingness to get stuck in; more tackles and fouls",
  bravery: "Putting their body on the line",
  leadership: "Influence on teammates",
  concentration: "Avoiding lapses over 90 minutes",
  teamwork: "Following the team plan",
  pace: "Top speed",
  acceleration: "Speed off the mark",
  stamina: "How slowly short-burst energy and match fitness drain under intensity",
  strength: "Holding off opponents",
  agility: "Turning and changing direction",
  jumping: "Height reached in the air",
  balance: "Staying on their feet",
  handling: "Holding on to shots and crosses",
  reflexes: "Reaction saves",
  aerial_reach: "How high the keeper reaches for crosses",
  command_of_area: "Coming for crosses and ruling the box",
  communication: "Organising the defence",
  eccentricity: "Unpredictable things: dribbling, wandering, odd decisions",
  rushing_out: "Coming off the line to close down",
  tendency_to_punch: "Punching rather than catching",
  throwing: "Distribution by hand",
  one_on_ones: "Facing a striker alone",
  kicking: "Distance and accuracy of kicks",
  gk_positioning: "Where the keeper stands",
};

const POS_SPOTS: Record<Position, [number, number]> = {
  GK: [50, 92],
  LB: [14, 72],
  CB: [50, 76],
  RB: [86, 72],
  DM: [50, 60],
  CM: [50, 46],
  LW: [14, 32],
  AM: [50, 32],
  RW: [86, 32],
  ST: [50, 14],
};

function tier(v: number) {
  return v >= 85
    ? "t5"
    : v >= 70
      ? "t4"
      : v >= 55
        ? "t3"
        : v >= 40
          ? "t2"
          : "t1";
}

export default function PlayerProfile({
  playerId,
  onClose,
  onManage,
  onContact,
  fullPage = false,
  onOpenFullPage,
}: {
  playerId: Id;
  onClose: () => void;
  onManage?: (id: Id) => void;
  onContact?: (kind: TalkKind) => void;
  fullPage?: boolean;
  onOpenFullPage?: () => void;
}) {
  const [prefs] = usePrefs();
  const isV4 = prefs.uiVersion === "v4";
  const isV3 = prefs.uiVersion === "v3" || isV4;
  const [expanded, setExpanded] = useState(false);
  const showV4BroadcastHeader = isV4 && (expanded || fullPage);
  const [p, setP] = useState<Profile | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [reportOpen, setReportOpen] = useState(false);
  const [portrait, setPortrait] = useState<string | null>(null);
  const banner = useStudioArt({ kind: "player", id: playerId }, "banner", true);
  const [tab, setTab] = useState<
    "overview" | "analysis" | "matchlog" | "charts" | "background" | "stats" | "history" | "contract" | "states"
  >(
    "overview",
  );
  const [catalogue, setCatalogue] = useState<Catalogue | null>(null);
  const [focusRole, setFocusRole] = useState<string>("");
  const [pds, setPds] = useState<PlayerPds | null>(null);
  const [analysis, setAnalysis] = useState<PlayerAnalysisView | null>(null);
  const [analysisError, setAnalysisError] = useState<string | null>(null);
  const [mapFixture, setMapFixture] = useState<number | null>(null);
  const [hasPhoneContact, setHasPhoneContact] = useState<boolean>(false);

  const reload = () => {
    api
      .playerProfile(playerId)
      .then((x) => {
        setP(x);
        setFocusRole(x?.roles[0]?.role ?? "");
      })
      .catch((e) => setError(String(e)));
  };

  useEffect(() => {
    setP(null);
    setNotice(null);
    setAnalysis(null);
    setAnalysisError(null);
    setMapFixture(null);
    setHasPhoneContact(false);
    reload();
    setPds(null);
    pdsApi
      .player(playerId)
      .then(setPds)
      .catch(() => setPds(null));
    api
      .portraitGet({ kind: "player", id: playerId })
      .then(setPortrait)
      .catch(() => setPortrait(null));
    phoneApi
      .checkContact({ kind: "player", id: playerId }, playerId)
      .then((r) => setHasPhoneContact(r.has_contact))
      .catch(() => setHasPhoneContact(false));
  }, [playerId]);

  useEffect(() => {
    const needAnalysis = tab === "analysis" || tab === "matchlog" || (isV3 && tab === "overview");
    if (!needAnalysis || analysis !== null) return;
    let live = true;
    setAnalysisError(null);
    anApi
      .playerAnalysis(playerId)
      .then((res) => live && setAnalysis(res))
      .catch((e) => live && setAnalysisError(String(e)));
    return () => {
      live = false;
    };
  }, [isV3, tab, playerId, analysis]);

  useEffect(() => {
    api.tacticsCatalogue().then(setCatalogue);
  }, []);

  const keyAttrs = useMemo(
    () =>
      new Set(catalogue?.roles.find((r) => r.role === focusRole)?.key ?? []),
    [catalogue, focusRole],
  );

  if (!p) {
    if (fullPage) {
      return (
        <div className="entity-fullpage-shell">
          <div className="entity-fullpage-topbar">
            <button type="button" className="secondary small" onClick={onClose}>
              ← Back
            </button>
          </div>
          {error ?? <p className="muted">Loading player…</p>}
        </div>
      );
    }
    return (
      <Modal onClose={onClose} size="profile">
        {error ?? <p className="muted">Loading player…</p>}
      </Modal>
    );
  }
  const d = p.detail;
  const pl = d.player;
  const a = pl.attributes;
  const gk = pl.position === "GK";
  const fog = p.attribute_ranges;
  const columns: [string, string[]][] = gk
    ? [["Goalkeeping", KEEPING], COLUMNS[1], COLUMNS[2]]
    : COLUMNS;
  const totals = p.season.reduce(
    (t, l) => ({
      apps: t.apps + l.apps,
      goals: t.goals + l.goals,
      assists: t.assists + l.assists,
      sum: t.sum + (l.average_rating ?? 0) * l.apps,
    }),
    { apps: 0, goals: 0, assists: 0, sum: 0 },
  );
  const status =
    p.injury_days > 0
      ? `Injured, ${p.injury_days} days`
      : p.suspended > 0
        ? `Suspended, ${p.suspended} match${p.suspended > 1 ? "es" : ""}`
        : "Available";

  const v4PlayerActions = (
    <>
      {p.own && onContact && (
        <button
          type="button"
          className="secondary small"
          onClick={() => onContact({ kind: "player", player: playerId })}
          data-tip="Start a conversation with this player"
        >
          Contact
        </button>
      )}
      {p.own && (
        <button
          type="button"
          className="secondary small"
          onClick={async () => {
            try {
              const msg = await api.languageCourseStart({ kind: "player", id: playerId }, null, true);
              setError(null);
              setNotice(msg);
              reload();
            } catch (e) {
              setError(String(e));
            }
          }}
          data-tip="Enroll this player in club-funded classes for the local language (£600/wk)"
        >
          Language class
        </button>
      )}
      {!p.own && (
        <>
          {(p.has_scout_report || p.knowledge >= 100) && (
            <button
              type="button"
              className="secondary small"
              onClick={() => setReportOpen(true)}
              data-tip="Open the scouting report on this player"
            >
              Scout report
            </button>
          )}
          {p.scout_ready ? (
            <button
              type="button"
              className="secondary small"
              disabled
              data-tip={`A scout is currently watching this player. Report due ${niceDate(p.scout_ready, false)}.`}
            >
              Scouting ({niceDate(p.scout_ready, false)})
            </button>
          ) : p.knowledge < 100 ? (
            <button
              type="button"
              className="secondary small"
              onClick={async () => {
                try {
                  const due = await api.scoutPlayer(playerId);
                  setError(null);
                  setNotice(`Scouting started — report due ${niceDate(due, false)}`);
                  reload();
                } catch (e) {
                  setError(String(e));
                }
              }}
              data-tip="Send a scout to watch this player and build knowledge of their attributes & potential"
            >
              {p.has_scout_report ? "Scout further" : "Scout player"}
            </button>
          ) : null}
        </>
      )}
      {!p.own && (
        <button
          type="button"
          className={`secondary small${p.shortlisted ? " active" : ""}`}
          onClick={async () => {
            try {
              await api.toggleShortlist(playerId);
              setError(null);
              setNotice(p.shortlisted ? "Removed from shortlist" : "Added to shortlist");
              reload();
            } catch (e) {
              setError(String(e));
            }
          }}
          data-tip={p.shortlisted ? "Remove this player from your recruitment shortlist" : "Add this player to your recruitment shortlist"}
        >
          {p.shortlisted ? "★ Shortlisted" : "☆ Shortlist"}
        </button>
      )}
      {p.own && (
        <button
          type="button"
          className="secondary small"
          onClick={() => openPhone({ dmWho: { kind: "player", id: playerId }, findQuery: `${pl.person.first_name} ${pl.person.last_name}` })}
          data-tip="Send a quick KickChat message on your Phone"
        >
          💬 KickChat
        </button>
      )}
      {!p.own && (
        hasPhoneContact ? (
          <button
            type="button"
            className="secondary small"
            onClick={() => openPhone({ dmWho: { kind: "player", id: playerId }, findQuery: `${pl.person.first_name} ${pl.person.last_name}` })}
            data-tip="Message on KickChat (you have their contact saved)"
          >
            💬 KickChat
          </button>
        ) : (
          <button
            type="button"
            className="secondary small"
            onClick={() => openPhone({ findTarget: { who: { kind: "player", id: playerId }, name: `${pl.person.first_name} ${pl.person.last_name}`, playerId } })}
            data-tip="You don't have their contact yet — ask someone in your Phone network for their (or their agent/parent's) number"
          >
            🔍 Find contact
          </button>
        )
      )}
      {!p.own && onContact && hasPhoneContact && (
        <>
          <button
            type="button"
            className="secondary small"
            onClick={() => onContact({ kind: "player", player: playerId })}
            data-tip="Approach this player directly (legal for Bosman/free agents; risky tapping-up otherwise)"
          >
            Approach
          </button>
          {d.agent && (
            <button
              type="button"
              className="secondary small"
              onClick={() => onContact({ kind: "agent", player: playerId })}
              data-tip={`Sound out ${d.agent} on interest and wage expectations`}
            >
              Call agent
            </button>
          )}
        </>
      )}
      {d.age <= 19 && onContact && (p.own || hasPhoneContact) && (
        <button
          type="button"
          className="secondary small"
          onClick={() => onContact({ kind: "guardian", player: playerId })}
          data-tip="Speak with the player's parent/guardian about pathway and welfare"
        >
          Talk to parent
        </button>
      )}
      {onOpenFullPage && !fullPage && (
        <button
          type="button"
          className="secondary small"
          onClick={onOpenFullPage}
          data-tip="Open player profile in full-page view"
        >
          Open full page ↗
        </button>
      )}
      <CompareFollowButtons playerId={playerId} playerName={`${pl.person.first_name} ${pl.person.last_name}`} />
      {notice && <span className="tag good">{notice}</span>}
    </>
  );

  const profileBody = (
    <>
      {showV4BroadcastHeader ? (
        <V4PlayerBroadcastHeader
          playerId={playerId}
          profile={p}
          portrait={portrait}
          bannerUrl={banner?.url}
          compact={false}
          modalBleed={!fullPage}
          actions={v4PlayerActions}
        />
      ) : isV3 ? (
        <div
          className={`v3p-tophead ${banner ? "with-banner" : ""}`}
          style={
            banner
              ? {
                  backgroundImage: `linear-gradient(90deg, rgba(16,17,24,0.92) 32%, rgba(16,17,24,0.45)), url(${banner.url})`,
                  backgroundPosition: `${banner.focus[0]}% ${banner.focus[1]}%`,
                }
              : undefined
          }
        >
          <div className="v3p-tophead-title">
            <span className={`pos pos-${pl.position}`}>{pl.position}</span>
            <h2>
              {pl.contract?.squad_number != null && (
                <span className="v3p-tophead-num">#{pl.contract.squad_number} </span>
              )}
              {pl.person.first_name} {pl.person.last_name}
            </h2>
            {tab !== "overview" && (
              <span className="v3p-caps-line">
                {d.club ? d.club[1] : "Free agent"} · Age {d.age}
              </span>
            )}
          </div>
          <div className="v3p-tophead-actions">
            {p.own && onContact && (
              <button
                type="button"
                className="secondary small"
                onClick={() => onContact({ kind: "player", player: playerId })}
                data-tip="Start a conversation with this player"
              >
                Contact
              </button>
            )}
            {p.own && (
              <button
                type="button"
                className="secondary small"
                onClick={async () => {
                  try {
                    const msg = await api.languageCourseStart({ kind: "player", id: playerId }, null, true);
                    setError(null);
                    setNotice(msg);
                    reload();
                  } catch (e) {
                    setError(String(e));
                  }
                }}
                data-tip="Enroll this player in club-funded classes for the local language (£600/wk)"
              >
                Language class
              </button>
            )}
            {!p.own && (
              <>
                {(p.has_scout_report || p.knowledge >= 100) && (
                  <button
                    type="button"
                    className="secondary small"
                    onClick={() => setReportOpen(true)}
                    data-tip="Open the scouting report on this player"
                  >
                    Scout report
                  </button>
                )}
                {p.scout_ready ? (
                  <button
                    type="button"
                    className="secondary small"
                    disabled
                    data-tip={`A scout is currently watching this player. Report due ${niceDate(p.scout_ready, false)}.`}
                  >
                    Scouting ({niceDate(p.scout_ready, false)})
                  </button>
                ) : p.knowledge < 100 ? (
                  <button
                    type="button"
                    className="secondary small"
                    onClick={async () => {
                      try {
                        const due = await api.scoutPlayer(playerId);
                        setError(null);
                        setNotice(`Scouting started — report due ${niceDate(due, false)}`);
                        reload();
                      } catch (e) {
                        setError(String(e));
                      }
                    }}
                    data-tip="Send a scout to watch this player and build knowledge of their attributes & potential"
                  >
                    {p.has_scout_report ? "Scout further" : "Scout player"}
                  </button>
                ) : null}
              </>
            )}
            {!p.own && (
              <button
                type="button"
                className={`secondary small${p.shortlisted ? " active" : ""}`}
                onClick={async () => {
                  try {
                    await api.toggleShortlist(playerId);
                    setError(null);
                    setNotice(p.shortlisted ? "Removed from shortlist" : "Added to shortlist");
                    reload();
                  } catch (e) {
                    setError(String(e));
                  }
                }}
                data-tip={p.shortlisted ? "Remove this player from your recruitment shortlist" : "Add this player to your recruitment shortlist"}
              >
                {p.shortlisted ? "★ Shortlisted" : "☆ Shortlist"}
              </button>
            )}
            {p.own && (
              <button
                type="button"
                className="secondary small"
                onClick={() => openPhone({ dmWho: { kind: "player", id: playerId }, findQuery: `${pl.person.first_name} ${pl.person.last_name}` })}
                data-tip="Send a quick KickChat message on your Phone"
              >
                💬 KickChat
              </button>
            )}
            {!p.own && (
              hasPhoneContact ? (
                <button
                  type="button"
                  className="secondary small"
                  onClick={() => openPhone({ dmWho: { kind: "player", id: playerId }, findQuery: `${pl.person.first_name} ${pl.person.last_name}` })}
                  data-tip="Message on KickChat (you have their contact saved)"
                >
                  💬 KickChat
                </button>
              ) : (
                <button
                  type="button"
                  className="secondary small"
                  onClick={() => openPhone({ findTarget: { who: { kind: "player", id: playerId }, name: `${pl.person.first_name} ${pl.person.last_name}`, playerId } })}
                  data-tip="Ask someone in your Phone network for their (or their agent/parent's) contact"
                >
                  🔍 Find contact
                </button>
              )
            )}
            {!p.own && onContact && hasPhoneContact && (
              <>
                <button
                  type="button"
                  className="secondary small"
                  onClick={() => onContact({ kind: "player", player: playerId })}
                  data-tip="Approach this player directly (legal for Bosman/free agents; risky tapping-up otherwise)"
                >
                  Approach
                </button>
                {d.agent && (
                  <button
                    type="button"
                    className="secondary small"
                    onClick={() => onContact({ kind: "agent", player: playerId })}
                    data-tip={`Sound out ${d.agent} on interest and wage expectations`}
                  >
                    Call agent
                  </button>
                )}
              </>
            )}
            {d.age <= 19 && onContact && (p.own || hasPhoneContact) && (
              <button
                type="button"
                className="secondary small"
                onClick={() => onContact({ kind: "guardian", player: playerId })}
                data-tip="Speak with the player's parent/guardian about pathway and welfare"
              >
                Talk to parent
              </button>
            )}
            {onOpenFullPage && !fullPage && (
              <button
                type="button"
                className="secondary small"
                onClick={onOpenFullPage}
                data-tip="Open player profile in full-page view"
              >
                Open full page ↗
              </button>
            )}
            <CompareFollowButtons playerId={playerId} playerName={`${pl.person.first_name} ${pl.person.last_name}`} />
            {notice && <span className="tag good">{notice}</span>}
            {p.listed && <span className="tag warn">Transfer listed</span>}
            {p.loan_listed && <span className="tag">Loan listed</span>}
          </div>
        </div>
      ) : (
      <div className={`profile-head ${banner ? "with-banner" : ""}`} style={banner ? { backgroundImage: `linear-gradient(90deg, rgba(8,12,20,0.92) 30%, rgba(8,12,20,0.35)), url(${banner.url})`, backgroundPosition: `${banner.focus[0]}% ${banner.focus[1]}%` } : undefined}>
        <PortraitFrame
          target={{ kind: "player", id: playerId }}
          width={96}
          label={`${pl.person.first_name} ${pl.person.last_name}`}
          fallback={<Face look={pl.appearance} shirt={d.kit?.[0]} collar={d.kit?.[1]} size={96} portrait={portrait} title={`${pl.person.first_name} ${pl.person.last_name}`} />}
        />
        <div>
          <h2>
            {pl.contract?.squad_number != null && (
              <span className="muted">{pl.contract.squad_number}. </span>
            )}
            {pl.person.first_name} {pl.person.last_name}
          </h2>
          <div className="sub">
            <span>
              <span className={`pos pos-${pl.position}`}>{pl.position}</span>{" "}
              {pl.other_positions.join(" ")}
            </span>
            <span>
              {d.club ? (
                <ClubLink id={d.club[0]} name={d.club[1]} />
              ) : (
                "Free agent"
              )}
            </span>
            <span>Age {d.age}</span>
            <NationLink code={pl.person.nationality} name={pl.person.nationality} />
            <span
              data-tip={
                pl.left_foot
                  ? `Left foot ${pl.left_foot}, right foot ${pl.right_foot}`
                  : undefined
              }
            >
              {pl.left_foot
                ? `L ${pl.left_foot} · R ${pl.right_foot}`
                : `${label(pl.foot)} foot`}
            </span>
            {p.own && onContact && (
              <button
                className="secondary small"
                onClick={() => onContact({ kind: "player", player: playerId })}
                data-tip="Start a conversation with this player"
              >
                Contact
              </button>
            )}
            <span>
              {pl.appearance.height_cm} cm · {pl.appearance.weight_kg} kg
            </span>
          </div>
          <div className="sub">
            <span
              className={p.injury_days > 0 || p.suspended > 0 ? "negative" : ""}
            >
              {status}
            </span>
            <span data-tip="Match fitness: tired players perform worse and get injured more">
              Fitness {Math.round(p.condition * 100)}%
            </span>
            <span>Value {money(pl.value)}</span>
            {pl.contract && <span>{money(pl.contract.wage_weekly)} / wk</span>}
            {pl.reputation && pl.reputation.current > 0 && (
              <span
                data-tip={`Reputation at home ${pl.reputation.home}, now ${pl.reputation.current}, worldwide ${pl.reputation.world}`}
              >
                Reputation {pl.reputation.current}
              </span>
            )}
            {(pl.caps ?? 0) > 0 && (
              <span data-tip="Senior international appearances">
                {pl.caps} caps
              </span>
            )}
            {(p.youth_caps ?? 0) > 0 && (
              <span data-tip="Youth international appearances (U17/U19/Spring tournaments)">
                {p.youth_caps} youth caps
              </span>
            )}
            {(p.awards_won ?? 0) > 0 && (
              <span data-tip="Individual monthly & seasonal league awards won">
                🏆 {p.awards_won} {p.awards_won === 1 ? "award" : "awards"}
              </span>
            )}
            {pl.languages && pl.languages.length > 0 && (
              <span
                data-tip={pl.languages
                  .map(
                    (l) => `${l.name}: ${l.level === 100 ? "native" : `${l.level}%`}`,
                  )
                  .join("\n")}
              >
                Speaks {pl.languages.map((l) => `${l.name}${l.level < 100 ? ` (${l.level}%)` : ""}`).join(", ")}
              </span>
            )}
            {p.own && (
              <button
                type="button"
                className="secondary small"
                onClick={async () => {
                  try {
                    const msg = await api.languageCourseStart({ kind: "player", id: playerId }, null, true);
                    setError(null);
                    setNotice(msg);
                    reload();
                  } catch (e) {
                    setError(String(e));
                  }
                }}
                data-tip="Enroll this player in club-funded classes for the local language (£600/wk)"
              >
                Language class
              </button>
            )}
            {!p.own && (
              <>
                {(p.has_scout_report || p.knowledge >= 100) && (
                  <button
                    type="button"
                    className="secondary small"
                    onClick={() => setReportOpen(true)}
                    data-tip="Open the scouting report on this player"
                  >
                    Open scout report
                  </button>
                )}
                {p.scout_ready ? (
                  <button
                    type="button"
                    className="secondary small"
                    disabled
                    data-tip={`A scout is currently watching this player. Report due ${niceDate(p.scout_ready, false)}.`}
                  >
                    Scouting (due {niceDate(p.scout_ready, false)})
                  </button>
                ) : p.knowledge < 100 ? (
                  <button
                    type="button"
                    className="secondary small"
                    onClick={async () => {
                      try {
                        const due = await api.scoutPlayer(playerId);
                        setError(null);
                        setNotice(`Scouting started — report due ${niceDate(due, false)}`);
                        reload();
                      } catch (e) {
                        setError(String(e));
                      }
                    }}
                    data-tip="Send a scout to watch this player and build knowledge of their attributes & potential"
                  >
                    {p.has_scout_report ? "Scout further" : "Scout player"}
                  </button>
                ) : null}
              </>
            )}
            {!p.own && (
              <button
                type="button"
                className={`secondary small${p.shortlisted ? " active" : ""}`}
                onClick={async () => {
                  try {
                    await api.toggleShortlist(playerId);
                    setError(null);
                    setNotice(p.shortlisted ? "Removed from shortlist" : "Added to shortlist");
                    reload();
                  } catch (e) {
                    setError(String(e));
                  }
                }}
                data-tip={p.shortlisted ? "Remove this player from your recruitment shortlist" : "Add this player to your recruitment shortlist"}
              >
                {p.shortlisted ? "★ Shortlisted" : "☆ Shortlist"}
              </button>
            )}
            {p.own && (
              <button
                type="button"
                className="secondary small"
                onClick={() => openPhone({ dmWho: { kind: "player", id: playerId }, findQuery: `${pl.person.first_name} ${pl.person.last_name}` })}
                data-tip="Send a quick KickChat message on your Phone"
              >
                💬 KickChat
              </button>
            )}
            {!p.own && (
              hasPhoneContact ? (
                <button
                  type="button"
                  className="secondary small"
                  onClick={() => openPhone({ dmWho: { kind: "player", id: playerId }, findQuery: `${pl.person.first_name} ${pl.person.last_name}` })}
                  data-tip="Message on KickChat (you have their contact saved)"
                >
                  💬 KickChat
                </button>
              ) : (
                <button
                  type="button"
                  className="secondary small"
                  onClick={() => openPhone({ findTarget: { who: { kind: "player", id: playerId }, name: `${pl.person.first_name} ${pl.person.last_name}`, playerId } })}
                  data-tip="Ask someone in your Phone network for their (or their agent/parent's) contact"
                >
                  🔍 Find contact
                </button>
              )
            )}
            {!p.own && onContact && hasPhoneContact && (
              <>
                <button
                  type="button"
                  className="secondary small"
                  onClick={() => onContact({ kind: "player", player: playerId })}
                  data-tip="Approach this player directly (legal for Bosman/free agents; risky tapping-up otherwise)"
                >
                  Approach player
                </button>
                {d.agent && (
                  <button
                    type="button"
                    className="secondary small"
                    onClick={() => onContact({ kind: "agent", player: playerId })}
                    data-tip={`Sound out ${d.agent} on interest and wage expectations`}
                  >
                    Call agent
                  </button>
                )}
              </>
            )}
            {d.age <= 19 && onContact && (p.own || hasPhoneContact) && (
              <button
                type="button"
                className="secondary small"
                onClick={() => onContact({ kind: "guardian", player: playerId })}
                data-tip="Speak with the player's parent/guardian about pathway and welfare"
              >
                Talk to parent
              </button>
            )}
            <CompareFollowButtons playerId={playerId} playerName={`${pl.person.first_name} ${pl.person.last_name}`} />
            {notice && <span className="tag good">{notice}</span>}
            {p.listed && <span className="tag warn">Transfer listed</span>}
            {p.loan_listed && <span className="tag">Loan listed</span>}
          </div>
          {pds && (
            <div className="sub">
              <PdsPlayerBar
                playerId={playerId}
                pds={pds}
                onReload={() => {
                  reload();
                  pdsApi
                    .player(playerId)
                    .then(setPds)
                    .catch(() => setPds(null));
                }}
              />
            </div>
          )}
        </div>
        <div
          className="profile-ability"
          data-tip={
            p.ability_range
              ? `Your scouts put his ability between ${p.ability_range[0]} and ${p.ability_range[1]}.${p.potential_range ? `\nPotential ${p.potential_range[0]} to ${p.potential_range[1]}.` : ""}\nOutlook: ${p.potential_hint}`
              : `Current ability on the 1 to 100 scale.\nOutlook: ${p.potential_hint}`
          }
        >
          <strong>
            {p.ability_range
              ? `${p.ability_range[0]}–${p.ability_range[1]}`
              : pl.ability}
          </strong>
          <small className="muted">Ability</small>
          <small>{p.potential_hint}</small>
        </div>
      </div>
      )}

      <Tabs
        value={tab}
        onChange={setTab}
        tabs={[
          ["overview", "Profile"],
          ["analysis", "Analysis", undefined, "Pitch maps (xG, Chances, Touch, Heat, Pass, Position) and percentile radars"],
          ["matchlog", "Match log", analysis?.match_log.length || totals.apps || undefined, "Match-by-match stats log across all competitions"],
          ["charts", "Charts", undefined, "Attribute shape, form, heat map and value trend"],
          ["background", "Background"],
          ["stats", "This season", totals.apps || undefined],
          ["history", "Career", p.history.length || undefined],
          ["contract", "Contract"],
          ["states", "Form & states", pds?.states.length || undefined],
        ]}
      />

      {tab === "overview" && isV3 && (
        <>
          <PlayerProfileV3Overview
            playerId={playerId}
            p={p}
            portrait={portrait}
            pds={pds}
            analysis={analysis}
            catalogue={catalogue}
            focusRole={focusRole}
            setFocusRole={setFocusRole}
            attrScale={prefs.attrScale}
            onSelectTab={setTab}
            hideIdentityBar={showV4BroadcastHeader}
          />
          {prefs.showNpcSchedule && p.own && p.day_schedule && p.day_schedule.length > 0 && (
            <PlayerDayScheduleCard
              playerName={`${pl.person.first_name} ${pl.person.last_name}`}
              dateLabel={p.schedule_date}
              blocks={p.day_schedule}
              onResolveClash={
                p.schedule_date
                  ? (excuse) => {
                      void api
                        .trainingChange({
                          kind: "resolve_clash",
                          player: playerId,
                          date: p.schedule_date!,
                          excuse,
                        })
                        .then(() => reload())
                        .catch((e) => setError(String(e)));
                    }
                  : undefined
              }
            />
          )}
        </>
      )}

      {tab === "overview" && !isV3 && (
        <>
          {prefs.showNpcSchedule && p.own && p.day_schedule && p.day_schedule.length > 0 && (
            <PlayerDayScheduleCard
              playerName={`${pl.person.first_name} ${pl.person.last_name}`}
              dateLabel={p.schedule_date}
              blocks={p.day_schedule}
              onResolveClash={
                p.schedule_date
                  ? (excuse) => {
                      void api
                        .trainingChange({
                          kind: "resolve_clash",
                          player: playerId,
                          date: p.schedule_date!,
                          excuse,
                        })
                        .then(() => reload())
                        .catch((e) => setError(String(e)));
                    }
                  : undefined
              }
            />
          )}
          <div className="profile-grid">
          <div>
            <div className="row tight" style={{ marginBottom: 8 }}>
              <span className="muted small">
                Highlight the key attributes for
              </span>
              <select
                value={focusRole}
                onChange={(e) => setFocusRole(e.target.value)}
              >
                {catalogue?.roles
                  .filter(
                    (r) =>
                      r.positions.includes(pl.position) ||
                      pl.other_positions.some((o) => r.positions.includes(o)),
                  )
                  .map((r) => (
                    <option key={r.role} value={r.role}>
                      {r.name}
                    </option>
                  ))}
              </select>
            </div>
            {fog && (
              <p
                className="fog-note"
                data-tip="Scout the player to narrow the ranges. At 75% you see exact numbers."
              >
                <span className="knowledge">
                  <span style={{ width: `${p.knowledge}%` }} />
                </span>{" "}
                Known {p.knowledge}%. Attributes are your scouts' ranges, and
                positions and roles are estimates from them.
              </p>
            )}
            <div className={`attr-cols ${fog ? "fogged" : ""}`}>
              {columns.map(([group, names]) => (
                <div className="attr-col" key={group}>
                  <h3>{group}</h3>
                  {names.map((n) => (
                    <div
                      key={n}
                      className={`attr-row ${keyAttrs.has(n) ? "is-key" : ""}`}
                      data-tip={TIPS[n]}
                    >
                      <span>{label(n)}</span>
                      {fog?.[n] ? (
                        <span
                          className={`v range ${tier(a[n])}`}
                          data-tip={`Somewhere between ${formatAttr(fog[n][0], prefs.attrScale)} and ${formatAttr(fog[n][1], prefs.attrScale)}`}
                        >
                          {formatAttr(fog[n][0], prefs.attrScale)}–{formatAttr(fog[n][1], prefs.attrScale)}
                        </span>
                      ) : (
                        (() => {
                          const showPdsAttr = Boolean(pds && (pds.is_matchday || prefs.pdsNumbers));
                          const e = showPdsAttr ? pds?.effective?.[n] : undefined;
                          const pdsDelta = e !== undefined ? e - a[n] : 0;
                          const trainDelta = p.training_deltas?.[n] ?? 0;
                          const boosted = pdsDelta !== 0;
                          const combinedScore = pdsDelta + trainDelta * 3;
                          const arrow =
                            combinedScore >= 6
                              ? { sym: "▲", cls: "strong-up" }
                              : combinedScore > 0
                                ? { sym: "↗", cls: "up" }
                                : combinedScore <= -6
                                  ? { sym: "▼", cls: "strong-down" }
                                  : combinedScore < 0
                                    ? { sym: "↘", cls: "down" }
                                    : null;
                          const useEffNumber = boosted && prefs.pdsNumbers;
                          const shownVal = formatAttr(useEffNumber ? e! : a[n], prefs.attrScale);
                          const baseVal = formatAttr(a[n], prefs.attrScale);
                          const parts: string[] = [];
                          if (trainDelta !== 0) {
                            const tLabel =
                              trainDelta >= 2
                                ? "rising strongly"
                                : trainDelta > 0
                                  ? "rising"
                                  : trainDelta <= -2
                                    ? "declining sharply"
                                    : "dipping";
                            parts.push(`Training: ${tLabel}`);
                          }
                          if (boosted) {
                            if (prefs.pdsNumbers) {
                              const sign = pdsDelta > 0 ? "+" : "";
                              parts.push(`PDS: ${shownVal} now (base ${baseVal}, ${sign}${pdsDelta} raw) from ${pds!.states.map((s) => s.name).join(", ")}`);
                            } else {
                              parts.push(`Matchday ${pdsDelta > 0 ? "lift" : "dip"} from ${pds!.states.filter((s) => !s.passive).map((s) => s.name).join(", ") || "active state"}`);
                            }
                          }
                          return (
                            <span
                              className={`v ${tier(a[n])} ${boostClass(a[n], e)}`}
                              data-tip={parts.length > 0 ? parts.join(" · ") : undefined}
                            >
                              {arrow && (
                                <span className={`attr-arrow ${arrow.cls}`} aria-hidden="true">
                                  {arrow.sym}
                                </span>
                              )}
                              {shownVal}
                            </span>
                          );
                        })()
                      )}
                    </div>
                  ))}
                </div>
              ))}
            </div>
            <div className="two-col profile-sw" style={{ marginTop: 14 }}>
              <div>
                <h3>Strengths</h3>
                <ul className="trait-list">
                  {p.strengths.length ? (
                    p.strengths.map((s) => <li key={s}>{label(s)}</li>)
                  ) : (
                    <li className="muted">Nothing stands out</li>
                  )}
                </ul>
              </div>
              <div>
                <h3>Weaknesses</h3>
                <ul className="trait-list">
                  {p.weaknesses.length ? (
                    p.weaknesses.map((s) => <li key={s}>{label(s)}</li>)
                  ) : (
                    <li className="muted">No obvious weakness</li>
                  )}
                </ul>
              </div>
            </div>
            <div className="profile-expanded-extras">
              <div className="profile-extra-card">
                <h3>This season</h3>
                <table className="compact">
                  <thead>
                    <tr>
                      <th>Comp</th>
                      <th className="num">Apps</th>
                      <th className="num">Mins</th>
                      <th className="num">G</th>
                      <th className="num">A</th>
                      <th className="num">Avg</th>
                      <th className="num">CS</th>
                    </tr>
                  </thead>
                  <tbody>
                    {p.season.length === 0 ? (
                      <tr>
                        <td colSpan={7} className="muted small">
                          No appearances yet this season.
                        </td>
                      </tr>
                    ) : (
                      p.season.map((l) => (
                        <tr key={l.competition_id}>
                          <td>
                            <CompetitionLink id={l.competition_id} name={l.competition} />
                          </td>
                          <td className="num">
                            {l.apps}
                            <small className="muted">({l.starts})</small>
                          </td>
                          <td className="num">{l.minutes}</td>
                          <td className="num">{l.goals}</td>
                          <td className="num">{l.assists}</td>
                          <td className="num strong">{l.average_rating?.toFixed(2) ?? "–"}</td>
                          <td className="num">{l.clean_sheets}</td>
                        </tr>
                      ))
                    )}
                  </tbody>
                </table>
              </div>
              <div className="profile-extra-card profile-extra-chart">
                <h3>Form &amp; trend</h3>
                <Visuals page="player" args={{ player: playerId }} />
              </div>
            </div>
          </div>
          <div style={{ display: "grid", gap: 12 }}>
            <div>
              <h3>Positions</h3>
              <div className="pos-map">
                {p.positions.map(([pos, r]) => {
                  const [x, y] = POS_SPOTS[pos];
                  const fam = pos === pl.position ? 100 : pl.familiarity?.[pos];
                  const cls =
                    pos === pl.position
                      ? "natural"
                      : pl.other_positions.includes(pos)
                        ? "good"
                        : (fam ?? 0) >= 40 || r >= 55
                          ? "ok"
                          : "poor";
                  return (
                    <span
                      key={pos}
                      className={`pos-dot ${cls}`}
                      style={{ left: `${x}%`, top: `${y}%` }}
                      data-tip={`${pos}: suitability ${r}${fam ? `, familiarity ${fam}` : ", unfamiliar"}`}
                    >
                      {pos}
                    </span>
                  );
                })}
              </div>
            </div>
            <div>
              <h3>Best roles</h3>
              {p.roles.map((r) => (
                <div
                  className="role-fit"
                  key={r.role}
                  data-tip={
                    catalogue?.roles.find((x) => x.role === r.role)?.description
                  }
                >
                  <button className="link" onClick={() => setFocusRole(r.role)}>
                    {r.name}
                  </button>
                  <span>
                    <FitDots rating={r.rating} />{" "}
                    <small className="muted">{fitWord(r.rating)}</small>
                  </span>
                  <span className="num">{r.rating}</span>
                </div>
              ))}
            </div>
            {p.traits.length > 0 && (
              <div>
                <h3>Player traits</h3>
                <ul className="trait-list">
                  {p.traits.map(([k, l]) => (
                    <li key={k}>{l}</li>
                  ))}
                </ul>
              </div>
            )}
            <div>
              <h3>Personality</h3>
              <ul className="trait-list">
                {p.personality.map((x) => (
                  <li key={x}>{x}</li>
                ))}
              </ul>
            </div>
          </div>
        </div>
        </>
      )}

      {tab === "analysis" && (
        analysisError ? (
          <p className="error">{analysisError}</p>
        ) : analysis ? (
          <PlayerAnalysisPanel
            data={analysis}
            initialFixture={mapFixture}
            onClearInitialFixture={() => setMapFixture(null)}
          />
        ) : (
          <p className="muted small">Building player analysis…</p>
        )
      )}

      {tab === "matchlog" && (
        analysisError ? (
          <p className="error">{analysisError}</p>
        ) : analysis ? (
          <PlayerMatchLog
            data={analysis}
            onInspectMatch={(fixtureId) => {
              setMapFixture(fixtureId);
              setTab("analysis");
            }}
          />
        ) : (
          <p className="muted small">Loading match log…</p>
        )
      )}

      {tab === "charts" && <Visuals page="player" args={{ player: playerId }} />}

      {tab === "states" && (
        <div className="profile-grid">
          <div>
            <h3>Right now</h3>
            {pds && pds.states.length > 0 ? (
              pds.states.map((st, i) => (
                <div key={i} className="pds-row">
                  <span className="pds-who">
                    {iconOf(st.icon)} <strong className={st.good ? "pds-up" : "pds-down"}>{st.name}</strong>
                    {st.stacks > 1 && <sup> ×{st.stacks}</sup>}
                    {st.passive && <span className="muted small"> (context)</span>}
                  </span>
                  <span className="small">
                    {st.cause} <span className="muted">· {prefs.pdsNumbers ? st.effect : st.effect_qualitative} · {st.length}</span>
                  </span>
                </div>
              ))
            ) : (
              <p className="muted small">Nothing you know of is lifting or dragging him down.</p>
            )}
            {pds && (pds.clues.length > 0 || pds.actions.length > 0) && (
              <div style={{ marginTop: 10 }}>
                <PdsPlayerBar
                  playerId={playerId}
                  pds={{ ...pds, states: [] }}
                  onReload={() => {
                    reload();
                    pdsApi
                      .player(playerId)
                      .then(setPds)
                      .catch(() => setPds(null));
                  }}
                />
              </div>
            )}
            {pds?.sensitivity && (
              <p className="small" style={{ marginTop: 8 }} data-tip="How easily his mood and form are swept up by what happens around him. You know this because you are close to him.">
                Temperament: {pds.sensitivity}
              </p>
            )}
            <p className="muted small" style={{ marginTop: 8 }}>
              Midweek attributes show his base ability. On Matchday (or when &ldquo;Show exact PDS numbers&rdquo; is enabled in Options), fixture readiness shifts appear directly on his attributes.
            </p>
          </div>
          <div>
            <h3>Log</h3>
            {pds && pds.log.length > 0 ? (
              <ul className="pds-log">
                {pds.log.map((e, i) => (
                  <li key={i} className={e.on ? "" : "off"}>
                    <span className="date">{niceDate(e.date, false)}</span>
                    <span>{iconOf(e.icon)}</span>
                    <span>
                      {e.on ? "Gained" : "Lost"} <strong className={e.good ? "pds-up" : "pds-down"}>{e.name}</strong>: {e.cause}
                      {e.how && <span className="muted small"> (you heard {e.how})</span>}
                    </span>
                  </li>
                ))}
              </ul>
            ) : (
              <p className="muted small">Nothing logged yet.</p>
            )}
          </div>
        </div>
      )}

      {tab === "background" && (
        <Background
          facts={d.background}
          groups={["Identity", "Life", "Football", "Plans", "Contract", "Honours", "Development", "Medical history", "Discipline", "Looks", "Style"]}
        />
      )}

      {tab === "stats" && (
        <table>
          <thead>
            <tr>
              <th>Competition</th>
              <th className="num" data-tip="Appearances (starts)">
                Apps
              </th>
              <th className="num">Mins</th>
              <th className="num">Goals</th>
              <th className="num">Assists</th>
              <th className="num" data-tip="Average match rating">
                Avg
              </th>
              <th className="num" data-tip="Player of the match">
                PoM
              </th>
              <th
                className="num"
                data-tip="Matches without conceding, playing 60 minutes or more"
              >
                Clean sheets
              </th>
              <th className="num">Yellow</th>
              <th className="num">Red</th>
            </tr>
          </thead>
          <tbody>
            {p.season.length === 0 && (
              <tr>
                <td colSpan={10} className="muted">
                  No appearances yet this season.
                </td>
              </tr>
            )}
            {p.season.map((l) => (
              <tr key={l.competition_id}>
                <td>
                  <CompetitionLink id={l.competition_id} name={l.competition} />
                </td>
                <td className="num">
                  {l.apps} <small className="muted">({l.starts})</small>
                </td>
                <td className="num">{l.minutes}</td>
                <td className="num">{l.goals}</td>
                <td className="num">{l.assists}</td>
                <td className="num strong">
                  {l.average_rating?.toFixed(2) ?? "–"}
                </td>
                <td className="num">{l.best}</td>
                <td className="num">{l.clean_sheets}</td>
                <td className="num">{l.yellow}</td>
                <td className="num">{l.red}</td>
              </tr>
            ))}
            {p.season.length > 1 && (
              <tr className="total">
                <td>Total</td>
                <td className="num">{totals.apps}</td>
                <td />
                <td className="num">{totals.goals}</td>
                <td className="num">{totals.assists}</td>
                <td className="num">
                  {totals.apps ? (totals.sum / totals.apps).toFixed(2) : "–"}
                </td>
                <td colSpan={4} />
              </tr>
            )}
          </tbody>
        </table>
      )}

      {tab === "history" && (
        <table>
          <thead>
            <tr>
              <th>Season</th>
              <th>Club</th>
              <th className="num">Apps</th>
              <th className="num">Goals</th>
              <th className="num">Assists</th>
              <th className="num">Avg rating</th>
              <th
                className="num"
                data-tip="Ability at the end of the season (your own players)"
              >
                Ability
              </th>
            </tr>
          </thead>
          <tbody>
            {p.history.length === 0 && (
              <tr>
                <td colSpan={7} className="muted">
                  Seasons appear here once they finish.
                </td>
              </tr>
            )}
            {p.history.map((h, i) => (
              <tr key={i}>
                <td>
                  {h.year}/{String((h.year + 1) % 100).padStart(2, "0")}
                </td>
                <td>
                  <ClubLink id={h.club_id} name={h.club} />
                </td>
                <td className="num">{h.apps}</td>
                <td className="num">{h.goals}</td>
                <td className="num">{h.assists}</td>
                <td className="num">{h.average_rating?.toFixed(2) ?? "–"}</td>
                <td
                  className="num"
                  data-tip={
                    h.potential != null ? `Potential ${h.potential}` : undefined
                  }
                >
                  {h.ability ?? "–"}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}

      {tab === "contract" && (
        <div className="two-col">
          <dl className="facts">
            <dt>Club</dt>
            <dd>
              {d.club ? (
                <ClubLink id={d.club[0]} name={d.club[1]} />
              ) : (
                "Free agent"
              )}
            </dd>
            <dt>Wage</dt>
            <dd>
              {pl.contract
                ? `${money(pl.contract.wage_weekly)} per week`
                : "None"}
            </dd>
            <dt>Expires</dt>
            <dd>{pl.contract?.expires ?? "–"}</dd>
            <dt>Squad number</dt>
            <dd>{pl.contract?.squad_number ?? "–"}</dd>
            <dt>Value</dt>
            <dd>{money(pl.value)}</dd>
            <dt>Agent</dt>
            <dd>{d.agent ?? "None"}</dd>
            {pl.loan && (
              <>
                <dt>Loan</dt>
                <dd>On loan, returns {pl.loan.until}</dd>
              </>
            )}
            {(d.background ?? [])
              .filter((f) => f.group === "Contract")
              .map((f) => (
                <div key={f.label} style={{ display: "contents" }}>
                  <dt>{f.label}</dt>
                  <dd>{f.value}</dd>
                </div>
              ))}
          </dl>
          <div>
            {p.own && onManage ? (
              <>
                <p className="muted">
                  Renew the contract, list the player for transfer or loan, or
                  release them.
                </p>
                <button onClick={() => onManage(pl.id)}>
                  Contract and listing…
                </button>
              </>
            ) : (
              <p className="muted">
                {p.own
                  ? "The director of football or manager handles contracts."
                  : "Make an approach from the Transfers screen."}
              </p>
            )}
          </div>
        </div>
      )}
      {reportOpen && (
        <ReportDialog
          playerId={playerId}
          onClose={() => setReportOpen(false)}
          onTalks={onManage}
        />
      )}
    </>
  );

  if (fullPage) {
    return (
      <div
        className={`entity-fullpage-shell v3-profile-modal ${isV4 ? "v4-entity-fullpage" : ""}`}
        style={clubVars(d.kit?.[0] ?? "#2f3d36", d.kit?.[1])}
      >
        <div className="entity-fullpage-topbar">
          <button type="button" className="secondary small" onClick={onClose}>
            ← Back
          </button>
        </div>
        {profileBody}
      </div>
    );
  }

  return (
    <Modal
      onClose={onClose}
      size="profile"
      expanded={expanded}
      onExpandedChange={setExpanded}
      className={showV4BroadcastHeader ? "v3-profile-modal v4-entity-modal" : isV3 ? "v3-profile-modal" : undefined}
      style={clubVars(d.kit?.[0] ?? "#2f3d36", d.kit?.[1])}
    >
      {profileBody}
    </Modal>
  );
}

function CompareFollowButtons({ playerId, playerName }: { playerId: Id; playerName: string }) {
  const nav = useGameNav();
  const follows = useFollows();
  const following = follows.has("player", playerId);
  return (
    <>
      {nav?.openCompare && (
        <button
          type="button"
          className="secondary small"
          onClick={() => nav.openCompare?.(playerId)}
          data-tip="Compare attributes side-by-side with any other player"
        >
          Compare…
        </button>
      )}
      <button
        type="button"
        className={`secondary small ${following ? "active" : ""}`}
        onClick={() => follows.toggle("player", playerId, playerName)}
        data-tip="Follow this player to highlight their stories in News & Inbox"
      >
        {following ? "★ Following" : "☆ Follow"}
      </button>
    </>
  );
}
