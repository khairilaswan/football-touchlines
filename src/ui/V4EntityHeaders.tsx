import { useState, type ReactNode } from "react";
import type { ClubDetail, CompetitionDetail, Id, LeagueStats, PlayerProfile } from "../types";
import type { ClubPage } from "../recruitment/types";
import Crest from "../components/Crest";
import Face from "../components/Face";
import Kit from "../components/Kit";
import Flag from "../intl/Flag";
import { NationLink } from "../intl/NationLink";
import EuroBadge from "./EuroBadge";
import { ClubLink, CompetitionLink, PlayerLink } from "./GameNav";
import { EntityLink } from "./EntityCard";
import PortraitFrame from "../studio/PortraitFrame";
import BroadcastEntityHeader, {
  BroadcastTrophySvg,
  LeagueEmblemSvg,
  type BroadcastStatColumn,
} from "./BroadcastEntityHeader";
import {
  buildClubHeaderData,
  buildClubViewHeaderData,
  buildCompetitionHeaderData,
  buildPlayerHeaderData,
  formatShortDate,
  type CompetitionLeaderMode,
} from "./broadcastEntityAdapters";

/**
 * Live Theme V4 — Club Broadcast Header (used in ClubPage & ClubPanel).
 * Lower-third dock: Manager & Captain | Reputation | Transfer Budget | Wage Budget | Predicted Finish
 */
export function V4ClubBroadcastHeader({
  page,
  preferredCaptainId,
  actions,
  compact = false,
  modalBleed = false,
  testId,
}: {
  page: ClubPage;
  preferredCaptainId?: Id | null;
  actions?: ReactNode;
  compact?: boolean;
  modalBleed?: boolean;
  testId?: string;
}) {
  const { club, stadium, location } = page;
  const computed = buildClubHeaderData(page, preferredCaptainId);

  const stats: BroadcastStatColumn[] = [
    {
      id: "leadership",
      label: "Manager & Captain",
      pairs: [
        {
          role: "MGR",
          value: page.manager ? (
            <EntityLink kind="staff" id={page.manager[0]}>
              {computed.managerName}
            </EntityLink>
          ) : (
            computed.managerName
          ),
          tone: "primary",
        },
        {
          role: "CPT",
          value: computed.captainId ? (
            <PlayerLink id={computed.captainId} name={computed.captainName} />
          ) : (
            computed.captainName
          ),
          tone: "secondary",
        },
      ],
    },
    {
      id: "reputation",
      label: "Reputation",
      value: computed.reputationWord,
      stars: {
        solid: computed.reputationStars,
        label: `${computed.reputationWord} reputation`,
      },
    },
    {
      id: "transfer",
      label: "Transfer Budget",
      value: computed.transferBudgetText,
      valueAccent: true,
      subtext: computed.transferSubtext,
    },
    {
      id: "wage",
      label: "Wage Budget",
      value: computed.wageBudgetText,
      subtext: computed.wageSubtext,
    },
    {
      id: "finish",
      label: "Predicted Finish",
      value: computed.predictedFinishText,
      subtext: computed.predictedSubtext,
    },
  ];

  return (
    <BroadcastEntityHeader
      kind="club"
      compact={compact}
      modalBleed={modalBleed}
      plateLabel="CLUB"
      plateTone="accent"
      kickerItems={computed.kickerItems}
      title={club.name}
      titleAside={
        computed.formPips.length > 0 ? (
          <span className="beh-form-strip" aria-label={`Recent form ${computed.formPips.join(" ")}`}>
            {computed.formPips.map((r, i) => (
              <span key={i} className={`beh-form-pip is-${r}`}>
                {r}
              </span>
            ))}
          </span>
        ) : undefined
      }
      metaItems={[
        <span key="comp" className="beh-inline-item">
          <LeagueEmblemSvg
            code={computed.compCode}
            primary={page.kit.primary}
            secondary={page.kit.secondary}
            size={18}
          />
          <CompetitionLink id={page.competition_id} name={page.competition} />
        </span>,
        <span key="nat" className="beh-inline-item">
          <Flag code={club.nation} size={15} title={location.country} />
          <span>{location.country}</span>
        </span>,
        stadium ? (
          <span key="stad">
            {stadium.name} · {stadium.capacity.toLocaleString()}
          </span>
        ) : (
          <span key="town">
            {club.town}, {location.region}
          </span>
        ),
      ]}
      emblem={
        <Crest
          club={club.id}
          seed={page.kit.crest}
          primary={page.kit.primary}
          secondary={page.kit.secondary}
          code={page.kit.code}
          size={compact ? 64 : 76}
          title={`${club.name} crest`}
        />
      }
      backdropImage="/v2/stadium.jpg"
      tintHex={page.kit.primary}
      secondaryHex={page.kit.secondary}
      actions={actions}
      showcase={
        <>
          <div className="beh-kits-stage" aria-label="Club kits">
            <div className="beh-kit-item">
              <Kit
                primary={club.home_kit.primary}
                secondary={club.home_kit.secondary}
                pattern={club.home_kit.pattern}
                details={club.home_kit.details}
                size={compact ? 50 : 62}
              />
              <span className="beh-kit-tag">Home</span>
            </div>
            <div className="beh-kit-item">
              <Kit
                primary={club.away_kit.primary}
                secondary={club.away_kit.secondary}
                pattern={club.away_kit.pattern}
                details={club.away_kit.details}
                size={compact ? 50 : 62}
              />
              <span className="beh-kit-tag">Away</span>
            </div>
          </div>
          <div className="beh-seal-pair">
            <LeagueEmblemSvg
              code={computed.compCode}
              primary={page.kit.primary}
              secondary={page.kit.secondary}
              size={38}
              title={page.competition}
            />
            <span className="beh-fed-seal" title={`${location.country} Federation`}>
              {computed.fedCode}
            </span>
          </div>
        </>
      }
      stats={stats}
      testId={testId ?? "v4-club-header"}
    />
  );
}

/**
 * Live Theme V4 — Club Broadcast Header for WorldScreen ClubView (ClubDetail).
 */
export function V4ClubViewBroadcastHeader({
  detail,
  actions,
}: {
  detail: ClubDetail;
  actions?: ReactNode;
}) {
  const { club, stadium } = detail;
  const computed = buildClubViewHeaderData(detail);

  const stats: BroadcastStatColumn[] = [
    {
      id: "leadership",
      label: "Manager & Captain",
      pairs: [
        { role: "MGR", value: computed.managerName, tone: "primary" },
        { role: "CPT", value: computed.captainName, tone: "secondary" },
      ],
    },
    {
      id: "reputation",
      label: "Reputation",
      value: computed.reputationWord,
      stars: { solid: computed.reputationStars },
    },
    {
      id: "transfer",
      label: "Transfer Budget",
      value: computed.transferBudgetText,
      valueAccent: true,
      subtext: computed.transferSubtext,
    },
    {
      id: "wage",
      label: "Wage Budget",
      value: computed.wageBudgetText,
      subtext: computed.wageSubtext,
    },
    {
      id: "division",
      label: "Division",
      value: computed.predictedFinishText,
      subtext: computed.predictedSubtext,
    },
  ];

  return (
    <div className="beh-page-wrap">
      <BroadcastEntityHeader
        kind="club"
        plateLabel="CLUB"
        plateTone="accent"
        kickerItems={computed.kickerItems}
        title={club.name}
        metaItems={[
          <span key="comp" className="beh-inline-item">
            <LeagueEmblemSvg
              code={computed.compCode}
              primary={club.home_kit.primary}
              secondary={club.home_kit.secondary}
              size={18}
            />
            <span>{detail.competition}</span>
          </span>,
          <span key="nat" className="beh-inline-item">
            <Flag code={club.nation} size={15} title={detail.nation_name} />
            <span>{detail.nation_name}</span>
          </span>,
          stadium ? (
            <span key="stad">
              {stadium.name} · {stadium.capacity.toLocaleString()}
            </span>
          ) : (
            <span key="town">{club.town}</span>
          ),
        ]}
        emblem={
          <Crest
            seed={detail.crest}
            primary={club.home_kit.primary}
            secondary={club.home_kit.secondary}
            code={club.code}
            size={74}
            title={`${club.name} crest`}
          />
        }
        backdropImage="/v2/stadium.jpg"
        tintHex={club.home_kit.primary}
        secondaryHex={club.home_kit.secondary}
        actions={actions}
        showcase={
          <>
            <div className="beh-kits-stage" aria-label="Club kits">
              <div className="beh-kit-item">
                <Kit
                  primary={club.home_kit.primary}
                  secondary={club.home_kit.secondary}
                  pattern={club.home_kit.pattern}
                  details={club.home_kit.details}
                  size={60}
                />
                <span className="beh-kit-tag">Home</span>
              </div>
              <div className="beh-kit-item">
                <Kit
                  primary={club.away_kit.primary}
                  secondary={club.away_kit.secondary}
                  pattern={club.away_kit.pattern}
                  details={club.away_kit.details}
                  size={60}
                />
                <span className="beh-kit-tag">Away</span>
              </div>
            </div>
            <div className="beh-seal-pair">
              <span className="beh-fed-seal">{computed.fedCode}</span>
            </div>
          </>
        }
        stats={stats}
        testId="v4-club-view-header"
      />
    </div>
  );
}

/**
 * Live Theme V4 — League / Competition Broadcast Header (used in CompetitionPage,
 * CompetitionDetailDialog, and TablesPanel).
 * Lower-third 6-column dock:
 * Best Goalkeeper | Best Defender | Best Midfielder | Best Striker | Best Team | Reputation
 */
export function V4CompetitionBroadcastHeader({
  detail,
  leagueStats,
  actions,
  compact = false,
  modalBleed = false,
  testId,
}: {
  detail: CompetitionDetail;
  leagueStats?: LeagueStats | null;
  actions?: ReactNode;
  compact?: boolean;
  modalBleed?: boolean;
  testId?: string;
}) {
  const [leaderMode, setLeaderMode] = useState<CompetitionLeaderMode>("ovr");
  const computed = buildCompetitionHeaderData(detail, leagueStats, leaderMode);

  const renderLeader = (slot: { name: string; playerId: Id | null }) =>
    slot.playerId != null ? <PlayerLink id={slot.playerId} name={slot.name} /> : slot.name;

  const stats: BroadcastStatColumn[] = [
    {
      id: "best-gk",
      label: "Best Goalkeeper",
      value: renderLeader(computed.bestGk),
      subtext: computed.bestGk.subtext,
    },
    {
      id: "best-def",
      label: "Best Defender",
      value: renderLeader(computed.bestDef),
      subtext: computed.bestDef.subtext,
    },
    {
      id: "best-mid",
      label: "Best Midfielder",
      value: renderLeader(computed.bestMid),
      subtext: computed.bestMid.subtext,
    },
    {
      id: "best-fwd",
      label: "Best Striker",
      value: renderLeader(computed.bestFwd),
      valueAccent: true,
      subtext: computed.bestFwd.subtext,
    },
    {
      id: "best-team",
      label: "Best Team",
      value: (
        <span className="beh-stat-entity">
          {computed.bestTeam.nationCode && (
            <Flag code={computed.bestTeam.nationCode} size={15} title={computed.bestTeam.name} />
          )}
          <span>
            {computed.bestTeam.clubId != null ? (
              <ClubLink id={computed.bestTeam.clubId} name={computed.bestTeam.name} />
            ) : (
              computed.bestTeam.name
            )}
          </span>
        </span>
      ),
      subtext: computed.bestTeam.subtext,
    },
    {
      id: "comp-rep",
      label: "Reputation",
      value: String(computed.reputationScore),
      stars: { solid: computed.reputationStars },
    },
  ];

  const primaryTint =
    detail.kind === "continental"
      ? "#1d4ed8"
      : detail.kind === "international"
        ? "#0f766e"
        : detail.kind === "cup"
          ? "#be123c"
          : "#1e3a8a";
  const secondaryTint =
    detail.kind === "continental" ? "#00e5ff" : detail.kind === "cup" ? "#facc15" : "#d4ff00";

  const metaItems: ReactNode[] = [];
  if (detail.nation && detail.nation !== "EUR" && detail.nation !== "INT") {
    metaItems.push(
      <span key="nat" className="beh-inline-item">
        <Flag code={detail.nation} size={15} title={detail.nation_name || detail.nation} />
        <span>{detail.nation_name || detail.nation}</span>
      </span>,
    );
  } else if (detail.nation_name) {
    metaItems.push(
      <span key="nat" className="beh-inline-item">
        {detail.cup && detail.cup.level > 0 && <EuroBadge level={detail.cup.level} size={18} />}
        <span>{detail.nation_name}</span>
      </span>,
    );
  }
  if (computed.teamsText) {
    metaItems.push(<span key="teams">{computed.teamsText}</span>);
  }

  return (
    <BroadcastEntityHeader
      kind="competition"
      compact={compact}
      modalBleed={modalBleed}
      plateLabel={computed.plateLabel}
      plateTone={computed.plateTone}
      kickerItems={computed.kickerItems}
      title={detail.title}
      metaItems={metaItems}
      emblem={
        detail.cup && detail.cup.level > 0 ? (
          <EuroBadge level={detail.cup.level} size={compact ? 64 : 78} />
        ) : (
          <LeagueEmblemSvg
            code={computed.code}
            primary={primaryTint}
            secondary={secondaryTint}
            size={compact ? 64 : 78}
            title={detail.title}
          />
        )
      }
      backdropImage="/v2/stadium.jpg"
      backdropOverlay={<BroadcastTrophySvg variant={computed.trophyVariant} size={220} />}
      tintHex={primaryTint}
      secondaryHex={secondaryTint}
      actions={
        <>
          <div className="beh-mode-seg" role="group" aria-label="Best player ranking mode">
            <button
              type="button"
              className={leaderMode === "ovr" ? "is-active" : ""}
              aria-pressed={leaderMode === "ovr"}
              onClick={() => setLeaderMode("ovr")}
              data-tip="Show highest-OVR players in this competition"
            >
              OVR
            </button>
            <button
              type="button"
              className={leaderMode === "form" ? "is-active" : ""}
              aria-pressed={leaderMode === "form"}
              onClick={() => setLeaderMode("form")}
              data-tip="Show top season form & rating leaders"
            >
              Form
            </button>
          </div>
          {actions}
        </>
      }
      showcase={
        <div className="beh-seal-pair" style={{ borderLeft: "none", paddingLeft: 0 }}>
          <BroadcastTrophySvg variant={computed.trophyVariant} size={compact ? 56 : 68} />
          <span className="beh-fed-seal" title={computed.fedCode}>
            {computed.fedCode}
          </span>
        </div>
      }
      stats={stats}
      testId={testId ?? "v4-competition-header"}
    />
  );
}

/**
 * Live Theme V4 — Player Broadcast Header (used in PlayerProfile).
 * Lower-third 5-column dock:
 * | Appearance | Goal & Assist | Est. Cost | Contract | Reputation |
 */
export function V4PlayerBroadcastHeader({
  playerId,
  profile,
  portrait,
  bannerUrl,
  actions,
  compact = true,
  modalBleed = true,
  testId,
}: {
  playerId: Id;
  profile: PlayerProfile;
  portrait: string | null;
  bannerUrl?: string | null;
  actions?: ReactNode;
  compact?: boolean;
  modalBleed?: boolean;
  testId?: string;
}) {
  const d = profile.detail;
  const pl = d.player;
  const computed = buildPlayerHeaderData(profile);
  const shirt = d.kit?.[0] ?? "#1e3a8a";
  const collar = d.kit?.[1] ?? "#d4ff00";

  const clubCode = d.club
    ? d.club[1]
        .split(/\s+/)
        .map((w) => w[0])
        .join("")
        .slice(0, 3)
        .toUpperCase()
    : "FA";

  const stats: BroadcastStatColumn[] = [
    {
      id: "appearance",
      label: "Appearance",
      value: computed.appearanceValue,
      subtext: computed.appearanceSubtext,
    },
    {
      id: "goal-assist",
      label: "Goal & Assist",
      value: computed.goalAssistValue,
      valueAccent: true,
      subtext: computed.goalAssistSubtext,
    },
    {
      id: "cost",
      label: "Est. Cost",
      value: computed.estCostValue,
      subtext: computed.estCostSubtext,
    },
    {
      id: "contract",
      label: "Contract",
      value: computed.contractValue,
      subtext: computed.contractSubtext,
    },
    {
      id: "reputation",
      label: "Reputation",
      value: computed.reputationLabelText,
      stars: {
        solid: computed.reputationStars,
        label: `${computed.reputationLabelText} reputation`,
      },
    },
  ];

  return (
    <BroadcastEntityHeader
      kind="player"
      compact={compact}
      modalBleed={modalBleed}
      plateLabel={computed.plateLabel}
      plateTone={computed.plateTone}
      kickerItems={computed.kickerItems}
      title={computed.fullName}
      titleAside={
        computed.statusTag ? (
          <span className="beh-status-tag">
            <span>{computed.statusTag}</span>
          </span>
        ) : undefined
      }
      metaItems={[
        <span key="club" className="beh-inline-item">
          {d.club ? (
            <>
              <Crest
                club={d.club[0]}
                seed={d.club[0]}
                primary={shirt}
                secondary={collar}
                code={clubCode}
                size={17}
              />
              <ClubLink id={d.club[0]} name={d.club[1]} />
            </>
          ) : (
            <span>Free agent</span>
          )}
        </span>,
        <span key="nat" className="beh-inline-item">
          <NationLink code={pl.person.nationality} name={pl.person.nationality} />
        </span>,
        <span key="age">
          Age {d.age} · born {formatShortDate(pl.person.birth_date)}
        </span>,
        <span key="ht">{pl.appearance.height_cm} cm</span>,
      ]}
      emblem={
        <>
          <div className="beh-portrait-clip">
            <PortraitFrame
              target={{ kind: "player", id: playerId }}
              width={compact ? 94 : 112}
              label={computed.fullName}
              fallback={
                <Face
                  look={pl.appearance}
                  shirt={shirt}
                  collar={collar}
                  size={compact ? 94 : 112}
                  portrait={portrait}
                  title={computed.fullName}
                />
              }
            />
          </div>
          {computed.shirtNumber != null && (
            <span className="beh-portrait-num" aria-label={`Squad number ${computed.shirtNumber}`}>
              <span>#{computed.shirtNumber}</span>
            </span>
          )}
        </>
      }
      backdropImage={bannerUrl ?? "/v2/stadium.jpg"}
      backdropOverlay={
        !bannerUrl ? (
          <div className="beh-portrait-echo">
            <Face
              look={pl.appearance}
              shirt={shirt}
              collar={collar}
              size={250}
              portrait={portrait}
            />
          </div>
        ) : undefined
      }
      tintHex={shirt}
      secondaryHex={collar}
      actions={actions}
      showcase={
        <div className="beh-seal-pair" style={{ borderLeft: "none", paddingLeft: 0 }}>
          {d.club && (
            <Crest
              club={d.club[0]}
              seed={d.club[0]}
              primary={shirt}
              secondary={collar}
              code={clubCode}
              size={compact ? 42 : 50}
              title={d.club[1]}
            />
          )}
          <Flag code={pl.person.nationality} size={compact ? 32 : 38} title={pl.person.nationality} />
        </div>
      }
      stats={stats}
      testId={testId ?? "v4-player-header"}
    />
  );
}
