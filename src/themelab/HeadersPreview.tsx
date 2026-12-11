import { useState } from "react";
import Crest from "../components/Crest";
import Face, { type FaceLook } from "../components/Face";
import Kit, { type KitPattern } from "../components/Kit";
import Flag from "../intl/Flag";
import EuroBadge from "../ui/EuroBadge";
import BroadcastEntityHeader, {
  BroadcastTrophySvg,
  LeagueEmblemSvg,
  type BroadcastStatColumn,
} from "../ui/BroadcastEntityHeader";
import {
  formatAbilityReadout,
  positionGroupTone,
  reputationLabel,
  scoreToHalfStars,
  type RatingDisplayScale,
} from "../ui/broadcastHeaderHelpers";

interface ClubSample {
  id: string;
  seed: number;
  code: string;
  name: string;
  nickname: string;
  founded: number;
  competition: string;
  compCode: string;
  nationCode: string;
  nationName: string;
  fedCode: string;
  stadium: string;
  capacity: string;
  primary: string;
  secondary: string;
  homePrimary?: string;
  homeSecondary?: string;
  awayPrimary: string;
  awaySecondary: string;
  awayPattern: KitPattern;
  thirdPrimary: string;
  thirdSecondary: string;
  thirdPattern: KitPattern;
  homePattern: KitPattern;
  strengthNow: number;
  strengthPot: number;
  reputation: number;
  transferBudget: string;
  balance: string;
  wageBudget: string;
  avgAge: string;
  predictedFinish: string;
  ofTeams: number;
  form: ("W" | "D" | "L")[];
}

const CLUB_SAMPLES: ClubSample[] = [
  {
    id: "castilla",
    seed: 1902,
    code: "RMC",
    name: "Castilla Royal C.F.",
    nickname: "Los Blancos",
    founded: 1902,
    competition: "Spanish First Division",
    compCode: "ESP1",
    nationCode: "ESP",
    nationName: "Spain",
    fedCode: "RFEF",
    stadium: "Estadio Chamartín",
    capacity: "83,186",
    primary: "#1e40af",
    secondary: "#facc15",
    homePrimary: "#f8fafc",
    homeSecondary: "#d4af37",
    homePattern: "plain",
    awayPrimary: "#115e59",
    awaySecondary: "#d1fae5",
    awayPattern: "pinstripes",
    thirdPrimary: "#be123c",
    thirdSecondary: "#ffe4e6",
    thirdPattern: "sash",
    strengthNow: 92,
    strengthPot: 99,
    reputation: 98,
    transferBudget: "£43m",
    balance: "Balance £86m",
    wageBudget: "£2.4m / wk",
    avgAge: "Average age 26.8",
    predictedFinish: "1st",
    ofTeams: 20,
    form: ["W", "W", "D", "W", "W"],
  },
  {
    id: "north-london",
    seed: 1886,
    code: "NLD",
    name: "North London FC",
    nickname: "The Gunners",
    founded: 1886,
    competition: "Premier Division",
    compCode: "ENG1",
    nationCode: "ENG",
    nationName: "England",
    fedCode: "FA",
    stadium: "Ashburton Park",
    capacity: "60,704",
    primary: "#dc2626",
    secondary: "#ffffff",
    homePattern: "contrast_sleeves",
    awayPrimary: "#0f172a",
    awaySecondary: "#d4ff00",
    awayPattern: "chevron",
    thirdPrimary: "#0284c7",
    thirdSecondary: "#0c4a6e",
    thirdPattern: "hoops",
    strengthNow: 89,
    strengthPot: 95,
    reputation: 92,
    transferBudget: "£84.5m",
    balance: "Balance £142m",
    wageBudget: "£3.1m / wk",
    avgAge: "Average age 25.4",
    predictedFinish: "1st",
    ofTeams: 20,
    form: ["W", "W", "W", "D", "W"],
  },
  {
    id: "ruhr",
    seed: 1909,
    code: "BVB",
    name: "Ruhr Black-Yellow",
    nickname: "Die Borussen",
    founded: 1909,
    competition: "German First League",
    compCode: "GER1",
    nationCode: "GER",
    nationName: "Germany",
    fedCode: "DFB",
    stadium: "Westfalen Arena",
    capacity: "81,365",
    primary: "#facc15",
    secondary: "#111827",
    homePattern: "stripes",
    awayPrimary: "#18181b",
    awaySecondary: "#facc15",
    awayPattern: "sash",
    thirdPrimary: "#f8fafc",
    thirdSecondary: "#facc15",
    thirdPattern: "pinstripes",
    strengthNow: 84,
    strengthPot: 91,
    reputation: 84,
    transferBudget: "£38m",
    balance: "Balance £94m",
    wageBudget: "£1.9m / wk",
    avgAge: "Average age 24.9",
    predictedFinish: "2nd",
    ofTeams: 18,
    form: ["W", "L", "W", "W", "D"],
  },
];

interface CompetitionSample {
  id: string;
  plateLabel: string;
  plateTone: "accent" | "cyan" | "gold";
  kicker: string[];
  title: string;
  code: string;
  nationCode: string;
  nationName: string;
  fedCode: string;
  teamsText: string;
  trophyVariant: "league" | "continental" | "cup";
  euroLevel?: number;
  primary: string;
  secondary: string;
  // Database Summary metrics (like Example 2)
  strengthNow: number;
  strengthPot: number;
  reputationNum: number;
  reputationStars: number;
  avgBalance: string;
  avgBudget: string;
  avgAge: string;
  avgAttendance: string;
  strongestClub: { name: string; seed: number; primary: string; secondary: string; code: string; sub: string };
  // Live Season Telemetry metrics
  seasonProgressPct: number;
  goalsPerGame: string;
  goalsPct: number;
  holders: { name: string; sub: string };
  topScorer: { name: string; sub: string };
  topRated: { name: string; sub: string };
  currentLeader: { name: string; sub: string };
}

const COMPETITION_SAMPLES: CompetitionSample[] = [
  {
    id: "spanish-first",
    plateLabel: "LEAGUE",
    plateTone: "cyan",
    kicker: ["PLAYABLE", "CONTINENTAL RANK 3"],
    title: "Spanish First Division",
    code: "ESP1",
    nationCode: "ESP",
    nationName: "Spain",
    fedCode: "RFEF",
    teamsText: "20 teams",
    trophyVariant: "league",
    primary: "#1e3a8a",
    secondary: "#f43f5e",
    strengthNow: 78,
    strengthPot: 85,
    reputationNum: 180,
    reputationStars: 4.5,
    avgBalance: "£31m",
    avgBudget: "Budget £12m",
    avgAge: "27.48",
    avgAttendance: "Attendance 36,115",
    strongestClub: {
      name: "Castilla Royal C.F.",
      seed: 1902,
      primary: "#1e40af",
      secondary: "#facc15",
      code: "RMC",
      sub: "Average CA of best 16: 84",
    },
    seasonProgressPct: 74,
    goalsPerGame: "2.74",
    goalsPct: 78,
    holders: { name: "Castilla Royal C.F.", sub: "2024–25 Champions" },
    topScorer: { name: "K. Moreau", sub: "24 goals · Castilla Royal" },
    topRated: { name: "7.68", sub: "K. Moreau · 9 assists" },
    currentLeader: { name: "Castilla Royal", sub: "68 pts · +41 GD" },
  },
  {
    id: "supereuro",
    plateLabel: "CONTINENTAL",
    plateTone: "gold",
    kicker: ["ELITE TIER", "36 CLUBS · LEAGUE PHASE"],
    title: "Supereuro League",
    code: "SEL",
    nationCode: "EUR",
    nationName: "Europe",
    fedCode: "UEF",
    teamsText: "36 clubs",
    trophyVariant: "continental",
    euroLevel: 1,
    primary: "#1d4ed8",
    secondary: "#00e5ff",
    strengthNow: 91,
    strengthPot: 96,
    reputationNum: 198,
    reputationStars: 5,
    avgBalance: "£96m",
    avgBudget: "Prize Pool £85m",
    avgAge: "26.12",
    avgAttendance: "Attendance 54,820",
    strongestClub: {
      name: "North London FC",
      seed: 1886,
      primary: "#dc2626",
      secondary: "#ffffff",
      code: "NLD",
      sub: "Average CA of best 16: 88",
    },
    seasonProgressPct: 62,
    goalsPerGame: "3.12",
    goalsPct: 88,
    holders: { name: "Castilla Royal C.F.", sub: "15× European Winners" },
    topScorer: { name: "E. Lindqvist", sub: "11 goals · East Manchester" },
    topRated: { name: "7.84", sub: "B. Vance · 6 assists" },
    currentLeader: { name: "Quarter-Finals", sub: "8 clubs remaining" },
  },
  {
    id: "premier-div",
    plateLabel: "LEAGUE",
    plateTone: "accent",
    kicker: ["PLAYABLE", "CONTINENTAL RANK 1"],
    title: "Premier Division",
    code: "ENG1",
    nationCode: "ENG",
    nationName: "England",
    fedCode: "FA",
    teamsText: "20 teams",
    trophyVariant: "league",
    primary: "#4338ca",
    secondary: "#d4ff00",
    strengthNow: 86,
    strengthPot: 92,
    reputationNum: 195,
    reputationStars: 5,
    avgBalance: "£74m",
    avgBudget: "Budget £38m",
    avgAge: "26.35",
    avgAttendance: "Attendance 41,290",
    strongestClub: {
      name: "North London FC",
      seed: 1886,
      primary: "#dc2626",
      secondary: "#ffffff",
      code: "NLD",
      sub: "Average CA of best 16: 88",
    },
    seasonProgressPct: 76,
    goalsPerGame: "2.91",
    goalsPct: 83,
    holders: { name: "East Manchester", sub: "2024–25 Champions" },
    topScorer: { name: "B. Vance", sub: "19 goals · North London FC" },
    topRated: { name: "7.72", sub: "M. Odegaard · 14 assists" },
    currentLeader: { name: "North London FC", sub: "68 pts · +41 GD" },
  },
];

interface PlayerSample {
  id: string;
  name: string;
  position: string;
  otherPositions: string;
  shirt: number;
  foot: string;
  clubName: string;
  clubSeed: number;
  clubCode: string;
  clubPrimary: string;
  clubSecondary: string;
  nationCode: string;
  nationName: string;
  age: number;
  dob: string;
  heightCm: number;
  ca100: number;
  pa100: number;
  fogCaRange: [number, number];
  fogPaRange: [number, number];
  knowledgePct: number;
  estCost: string;
  wage: string;
  contractExpiry: string;
  contractNote: string;
  reputation: number;
  seasonForm: string;
  look: FaceLook;
}

const PLAYER_SAMPLES: PlayerSample[] = [
  {
    id: "moreau",
    name: "Kylian Moreau",
    position: "ST (C)",
    otherPositions: "AM L, ST",
    shirt: 10,
    foot: "RIGHT FOOTED",
    clubName: "Castilla Royal C.F.",
    clubSeed: 1902,
    clubCode: "RMC",
    clubPrimary: "#1e40af",
    clubSecondary: "#facc15",
    nationCode: "FRA",
    nationName: "France",
    age: 27,
    dob: "20 Dec 1998",
    heightCm: 178,
    ca100: 96,
    pa100: 98,
    fogCaRange: [88, 97],
    fogPaRange: [92, 99],
    knowledgePct: 68,
    estCost: "Not for sale",
    wage: "Wage £577k / wk",
    contractExpiry: "30 Jun 2029",
    contractNote: "Full Time · signed 1 Jul 2024",
    reputation: 97,
    seasonForm: "7.68 Avg · 24G 9A",
    look: {
      skin_tone: 4,
      hair_style: "Buzz cut",
      hair_colour: "Jet black",
      build: "athletic",
      face_seed: 101998,
      facial_hair: "stubble",
    },
  },
  {
    id: "vance",
    name: "Bukayo Vance",
    position: "RW",
    otherPositions: "RM, AM R",
    shirt: 7,
    foot: "LEFT FOOTED",
    clubName: "North London FC",
    clubSeed: 1886,
    clubCode: "NLD",
    clubPrimary: "#dc2626",
    clubSecondary: "#ffffff",
    nationCode: "ENG",
    nationName: "England",
    age: 24,
    dob: "5 Sep 2001",
    heightCm: 178,
    ca100: 91,
    pa100: 95,
    fogCaRange: [84, 93],
    fogPaRange: [88, 96],
    knowledgePct: 74,
    estCost: "£138m",
    wage: "Wage £295k / wk",
    contractExpiry: "30 Jun 2028",
    contractNote: "Star Player · Homegrown",
    reputation: 88,
    seasonForm: "7.72 Avg · 19G 12A",
    look: {
      skin_tone: 5,
      hair_style: "Fade",
      hair_colour: "Black",
      build: "athletic",
      face_seed: 702001,
      facial_hair: "none",
    },
  },
  {
    id: "almeida",
    name: "Lukas Almeida",
    position: "CM",
    otherPositions: "DM, AM C",
    shirt: 8,
    foot: "RIGHT FOOTED",
    clubName: "Ruhr Black-Yellow",
    clubSeed: 1909,
    clubCode: "BVB",
    clubPrimary: "#facc15",
    clubSecondary: "#111827",
    nationCode: "BRA",
    nationName: "Brazil",
    age: 19,
    dob: "14 Apr 2006",
    heightCm: 181,
    ca100: 78,
    pa100: 94,
    fogCaRange: [70, 82],
    fogPaRange: [85, 96],
    knowledgePct: 54,
    estCost: "£46m – £58m",
    wage: "Wage £64k / wk",
    contractExpiry: "30 Jun 2030",
    contractNote: "Wonderkid · Release £68m",
    reputation: 72,
    seasonForm: "7.31 Avg · 6G 11A",
    look: {
      skin_tone: 3,
      hair_style: "Curly top",
      hair_colour: "Dark brown",
      build: "lean",
      face_seed: 802006,
      facial_hair: "none",
    },
  },
];

export default function HeadersPreview({
  ratingScale,
}: {
  ratingScale: RatingDisplayScale;
}) {
  const [containerMode, setContainerMode] = useState<"full" | "modal">("full");
  const [clubIdx, setClubIdx] = useState(0);
  const [compIdx, setCompIdx] = useState(0);
  const [playerIdx, setPlayerIdx] = useState(0);

  const [compDockMode, setCompDockMode] = useState<"summary" | "live">("summary");
  const [playerFog, setPlayerFog] = useState(false);
  const [playerEcho, setPlayerEcho] = useState(true);

  const [followedClub, setFollowedClub] = useState(true);
  const [scoutedClub, setScoutedClub] = useState(false);
  const [followedComp, setFollowedComp] = useState(false);
  const [shortlistedPlayer, setShortlistedPlayer] = useState(true);

  const club = CLUB_SAMPLES[clubIdx];
  const comp = COMPETITION_SAMPLES[compIdx];
  const player = PLAYER_SAMPLES[playerIdx];

  const isCompact = containerMode === "modal";

  // 1. Club 5-Column Lower-Third Telemetry
  const clubStats: BroadcastStatColumn[] = [
    {
      id: "strength",
      label: "Squad Strength",
      meters: [
        {
          label: "NOW",
          valueText: `${club.strengthNow}%`,
          pct: club.strengthNow,
          tone: "primary",
        },
        {
          label: "POT",
          valueText: `${club.strengthPot}%`,
          pct: club.strengthPot,
          tone: "secondary",
        },
      ],
    },
    {
      id: "reputation",
      label: "Reputation",
      value: reputationLabel(club.reputation),
      stars: {
        solid: scoreToHalfStars(club.reputation, 100),
        label: `${reputationLabel(club.reputation)} reputation`,
      },
    },
    {
      id: "transfer",
      label: "Transfer Budget",
      value: club.transferBudget,
      valueAccent: true,
      subtext: club.balance,
    },
    {
      id: "wage",
      label: "Wage Budget",
      value: club.wageBudget,
      subtext: club.avgAge,
    },
    {
      id: "finish",
      label: "Predicted Finish",
      value: club.predictedFinish,
      subtext: `of ${club.ofTeams} clubs`,
    },
  ];

  // 2. Competition 5-Column Lower-Third Telemetry (Database Summary vs Live Season)
  const compStats: BroadcastStatColumn[] =
    compDockMode === "summary"
      ? [
          {
            id: "comp-strength",
            label: "Squad Strength",
            meters: [
              {
                label: "NOW",
                valueText: `${comp.strengthNow}%`,
                pct: comp.strengthNow,
                tone: "primary",
              },
              {
                label: "POT",
                valueText: `${comp.strengthPot}%`,
                pct: comp.strengthPot,
                tone: "secondary",
              },
            ],
          },
          {
            id: "comp-rep",
            label: "Reputation",
            value: String(comp.reputationNum),
            stars: { solid: comp.reputationStars },
          },
          {
            id: "comp-balance",
            label: "Average Balance",
            value: comp.avgBalance,
            subtext: comp.avgBudget,
          },
          {
            id: "comp-age",
            label: "Average Age",
            value: comp.avgAge,
            subtext: comp.avgAttendance,
          },
          {
            id: "comp-strongest",
            label: "Strongest Squad",
            value: (
              <span className="beh-stat-entity">
                <Crest
                  seed={comp.strongestClub.seed}
                  primary={comp.strongestClub.primary}
                  secondary={comp.strongestClub.secondary}
                  code={comp.strongestClub.code}
                  size={20}
                />
                <span>{comp.strongestClub.name}</span>
              </span>
            ),
            valueAccent: true,
            subtext: comp.strongestClub.sub,
          },
        ]
      : [
          {
            id: "comp-pace",
            label: "Season Telemetry",
            meters: [
              {
                label: "PLAY",
                valueText: `${comp.seasonProgressPct}%`,
                pct: comp.seasonProgressPct,
                tone: "primary",
              },
              {
                label: "GPG",
                valueText: comp.goalsPerGame,
                pct: comp.goalsPct,
                tone: "secondary",
              },
            ],
          },
          {
            id: "comp-holders",
            label: "Title Holders",
            value: comp.holders.name,
            subtext: comp.holders.sub,
          },
          {
            id: "comp-scorer",
            label: "Golden Boot",
            value: comp.topScorer.name,
            valueAccent: true,
            subtext: comp.topScorer.sub,
          },
          {
            id: "comp-rated",
            label: "Top Rated",
            value: comp.topRated.name,
            subtext: comp.topRated.sub,
          },
          {
            id: "comp-leader",
            label: "Current Leader",
            value: comp.currentLeader.name,
            subtext: comp.currentLeader.sub,
          },
        ];

  // 3. Player 5-Column Lower-Third Telemetry (Exact vs Fog-of-War)
  const caReadout = formatAbilityReadout(
    player.ca100,
    ratingScale,
    playerFog ? player.fogCaRange : null,
  );
  const paReadout = formatAbilityReadout(
    player.pa100,
    ratingScale,
    playerFog ? player.fogPaRange : null,
  );
  const caStars = scoreToHalfStars(player.ca100, 100);
  const paStars = scoreToHalfStars(player.pa100, 100);

  const playerStats: BroadcastStatColumn[] = [
    {
      id: "ability",
      label: playerFog ? `Ability · ${player.knowledgePct}% Scouted` : "Ability",
      meters: [
        {
          label: "CA",
          valueText: caReadout.label,
          pct: caReadout.pct,
          tone: "primary",
          rangePct:
            caReadout.rangeMinPct !== undefined && caReadout.rangeMaxPct !== undefined
              ? [caReadout.rangeMinPct, caReadout.rangeMaxPct]
              : undefined,
        },
        {
          label: "PA",
          valueText: paReadout.label,
          pct: paReadout.pct,
          tone: "secondary",
          rangePct:
            paReadout.rangeMinPct !== undefined && paReadout.rangeMaxPct !== undefined
              ? [paReadout.rangeMinPct, paReadout.rangeMaxPct]
              : undefined,
        },
      ],
    },
    {
      id: "rating",
      label: "Rating",
      stars: {
        solid: playerFog ? Math.max(0.5, caStars - 0.5) : caStars,
        ceiling: playerFog ? caStars : undefined,
        label: `Current ability ${caStars} stars`,
      },
      subStars: {
        prefix: "Potential",
        solid: playerFog ? Math.max(caStars, paStars - 1) : paStars,
        ceiling: paStars,
      },
    },
    {
      id: "cost",
      label: "Est. Cost",
      value: player.estCost,
      valueAccent: player.estCost !== "Not for sale",
      subtext: player.wage,
    },
    {
      id: "contract",
      label: "Contract",
      value: player.contractExpiry,
      subtext: player.contractNote,
    },
    {
      id: "rep",
      label: "Reputation",
      value: reputationLabel(player.reputation),
      stars: {
        solid: scoreToHalfStars(player.reputation, 100),
      },
    },
  ];

  return (
    <div
      className={`beh-preview-shell ${isCompact ? "is-modal-frame" : ""}`}
      data-testid="headers-preview"
    >
      {/* Top Preview Controls Bar */}
      <div className="beh-preview-bar">
        <div className="beh-preview-intro">
          <h1 className="beh-preview-heading">Super Sunday Broadcast — Entity Headers</h1>
          <p className="beh-preview-sub">
            Switch the 6 Studio Colour Packs above or test each header’s states below.
          </p>
        </div>

        <div className="beh-preview-controls">
          <div className="tl-seg" role="group" aria-label="Header width frame">
            <button
              type="button"
              className={containerMode === "full" ? "is-active" : ""}
              aria-pressed={containerMode === "full"}
              onClick={() => setContainerMode("full")}
            >
              Full Page
            </button>
            <button
              type="button"
              className={containerMode === "modal" ? "is-active" : ""}
              aria-pressed={containerMode === "modal"}
              onClick={() => setContainerMode("modal")}
            >
              Modal Width
            </button>
          </div>
        </div>
      </div>

      {/* 1. CLUB HEADER */}
      <div className="beh-preview-block">
        <div className="beh-block-head">
          <span className="beh-block-title">01. Club Profile Header</span>
          <div className="tl-seg" role="group" aria-label="Sample club">
            {CLUB_SAMPLES.map((c, idx) => (
              <button
                key={c.id}
                type="button"
                className={clubIdx === idx ? "is-active" : ""}
                aria-pressed={clubIdx === idx}
                onClick={() => setClubIdx(idx)}
              >
                {c.name}
              </button>
            ))}
          </div>
        </div>

        <BroadcastEntityHeader
          kind="club"
          compact={isCompact}
          plateLabel="CLUB"
          plateTone="accent"
          kickerItems={[club.nickname, `FOUNDED ${club.founded}`]}
          title={club.name}
          titleAside={
            <span className="beh-form-strip" aria-label={`Recent form ${club.form.join(" ")}`}>
              {club.form.map((r, i) => (
                <span key={i} className={`beh-form-pip is-${r}`}>
                  {r}
                </span>
              ))}
            </span>
          }
          metaItems={[
            <span key="comp" className="beh-inline-item">
              <LeagueEmblemSvg
                code={club.compCode}
                primary={club.primary}
                secondary={club.secondary}
                size={18}
              />
              <span>{club.competition}</span>
            </span>,
            <span key="nat" className="beh-inline-item">
              <Flag code={club.nationCode} size={15} title={club.nationName} />
              <span>{club.nationName}</span>
            </span>,
            <span key="stad">
              {club.stadium} · {club.capacity}
            </span>,
          ]}
          emblem={
            <Crest
              seed={club.seed}
              primary={club.primary}
              secondary={club.secondary}
              code={club.code}
              size={isCompact ? 64 : 78}
              title={`${club.name} crest`}
            />
          }
          backdropImage="/v2/stadium.jpg"
          tintHex={club.primary}
          secondaryHex={club.secondary}
          actions={
            <>
              <button
                type="button"
                className={`beh-action-btn ${followedClub ? "is-active" : ""}`}
                onClick={() => setFollowedClub((v) => !v)}
              >
                {followedClub ? "★ Following" : "☆ Follow"}
              </button>
              <button
                type="button"
                className={`beh-action-btn ${scoutedClub ? "is-active" : ""}`}
                onClick={() => setScoutedClub((v) => !v)}
              >
                {scoutedClub ? "Scout Assigned" : "Scout Club"}
              </button>
            </>
          }
          showcase={
            <>
              <div className="beh-kits-stage" aria-label="Club kits">
                <div className="beh-kit-item">
                  <Kit
                    primary={club.homePrimary ?? club.primary}
                    secondary={club.homeSecondary ?? club.secondary}
                    pattern={club.homePattern}
                    size={isCompact ? 54 : 66}
                  />
                  <span className="beh-kit-tag">Home</span>
                </div>
                <div className="beh-kit-item">
                  <Kit
                    primary={club.awayPrimary}
                    secondary={club.awaySecondary}
                    pattern={club.awayPattern}
                    size={isCompact ? 54 : 66}
                  />
                  <span className="beh-kit-tag">Away</span>
                </div>
                <div className="beh-kit-item">
                  <Kit
                    primary={club.thirdPrimary}
                    secondary={club.thirdSecondary}
                    pattern={club.thirdPattern}
                    size={isCompact ? 54 : 66}
                  />
                  <span className="beh-kit-tag">Third</span>
                </div>
              </div>
              <div className="beh-seal-pair">
                <LeagueEmblemSvg
                  code={club.compCode}
                  primary={club.primary}
                  secondary={club.secondary}
                  size={42}
                  title={club.competition}
                />
                <span className="beh-fed-seal" title={`${club.nationName} Federation`}>
                  {club.fedCode}
                </span>
              </div>
            </>
          }
          stats={clubStats}
          testId="preview-club-header"
        />
      </div>

      {/* 2. COMPETITION / LEAGUE HEADER */}
      <div className="beh-preview-block">
        <div className="beh-block-head">
          <span className="beh-block-title">02. League & Competition Header</span>
          <div className="beh-block-tools">
            <div className="tl-seg" role="group" aria-label="Sample competition">
              {COMPETITION_SAMPLES.map((c, idx) => (
                <button
                  key={c.id}
                  type="button"
                  className={compIdx === idx ? "is-active" : ""}
                  aria-pressed={compIdx === idx}
                  onClick={() => setCompIdx(idx)}
                >
                  {c.title}
                </button>
              ))}
            </div>
            <div className="tl-seg" role="group" aria-label="Competition telemetry mode">
              <button
                type="button"
                className={compDockMode === "summary" ? "is-active" : ""}
                aria-pressed={compDockMode === "summary"}
                onClick={() => setCompDockMode("summary")}
              >
                DB Summary
              </button>
              <button
                type="button"
                className={compDockMode === "live" ? "is-active" : ""}
                aria-pressed={compDockMode === "live"}
                onClick={() => setCompDockMode("live")}
              >
                Live Season
              </button>
            </div>
          </div>
        </div>

        <BroadcastEntityHeader
          kind="competition"
          compact={isCompact}
          plateLabel={comp.plateLabel}
          plateTone={comp.plateTone}
          kickerItems={comp.kicker}
          title={comp.title}
          metaItems={[
            <span key="nat" className="beh-inline-item">
              {comp.nationCode === "EUR" ? (
                <EuroBadge level={1} size={18} />
              ) : (
                <Flag code={comp.nationCode} size={15} title={comp.nationName} />
              )}
              <span>{comp.nationName}</span>
            </span>,
            <span key="teams">{comp.teamsText}</span>,
          ]}
          emblem={
            comp.euroLevel ? (
              <EuroBadge level={comp.euroLevel} size={isCompact ? 68 : 80} />
            ) : (
              <LeagueEmblemSvg
                code={comp.code}
                primary={comp.primary}
                secondary={comp.secondary}
                size={isCompact ? 68 : 82}
                title={comp.title}
              />
            )
          }
          backdropImage="/v2/stadium.jpg"
          backdropOverlay={
            <BroadcastTrophySvg variant={comp.trophyVariant} size={230} />
          }
          tintHex={comp.primary}
          secondaryHex={comp.secondary}
          actions={
            <button
              type="button"
              className={`beh-action-btn ${followedComp ? "is-active" : ""}`}
              onClick={() => setFollowedComp((v) => !v)}
            >
              {followedComp ? "★ Following" : "☆ Follow"}
            </button>
          }
          showcase={
            <div className="beh-seal-pair" style={{ borderLeft: "none", paddingLeft: 0 }}>
              <BroadcastTrophySvg variant={comp.trophyVariant} size={isCompact ? 60 : 72} />
              <span className="beh-fed-seal" title={comp.fedCode}>
                {comp.fedCode}
              </span>
            </div>
          }
          stats={compStats}
          testId="preview-competition-header"
        />
      </div>

      {/* 3. PLAYER HEADER */}
      <div className="beh-preview-block">
        <div className="beh-block-head">
          <span className="beh-block-title">03. Player Profile Header</span>
          <div className="beh-block-tools">
            <div className="tl-seg" role="group" aria-label="Sample player">
              {PLAYER_SAMPLES.map((p, idx) => (
                <button
                  key={p.id}
                  type="button"
                  className={playerIdx === idx ? "is-active" : ""}
                  aria-pressed={playerIdx === idx}
                  onClick={() => setPlayerIdx(idx)}
                >
                  {p.name}
                </button>
              ))}
            </div>
            <div className="tl-seg" role="group" aria-label="Scouting fog mode">
              <button
                type="button"
                className={!playerFog ? "is-active" : ""}
                aria-pressed={!playerFog}
                onClick={() => setPlayerFog(false)}
              >
                Scouted
              </button>
              <button
                type="button"
                className={playerFog ? "is-active" : ""}
                aria-pressed={playerFog}
                onClick={() => setPlayerFog(true)}
              >
                Fog of War
              </button>
            </div>
            <div className="tl-seg" role="group" aria-label="Player right backdrop style">
              <button
                type="button"
                className={playerEcho ? "is-active" : ""}
                aria-pressed={playerEcho}
                onClick={() => setPlayerEcho(true)}
              >
                Portrait Echo
              </button>
              <button
                type="button"
                className={!playerEcho ? "is-active" : ""}
                aria-pressed={!playerEcho}
                onClick={() => setPlayerEcho(false)}
              >
                Stadium Clean
              </button>
            </div>
          </div>
        </div>

        <BroadcastEntityHeader
          kind="player"
          compact={isCompact}
          plateLabel={player.position}
          plateTone={positionGroupTone(player.position)}
          kickerItems={[player.otherPositions, `#${player.shirt}`, player.foot]}
          title={player.name}
          metaItems={[
            <span key="club" className="beh-inline-item">
              <Crest
                seed={player.clubSeed}
                primary={player.clubPrimary}
                secondary={player.clubSecondary}
                code={player.clubCode}
                size={17}
              />
              <span>{player.clubName}</span>
            </span>,
            <span key="nat" className="beh-inline-item">
              <Flag code={player.nationCode} size={15} title={player.nationName} />
              <span>{player.nationName}</span>
            </span>,
            <span key="age">
              Age {player.age} · born {player.dob}
            </span>,
            <span key="ht">{player.heightCm} cm</span>,
          ]}
          emblem={
            <>
              <div className="beh-portrait-clip">
                <Face
                  look={player.look}
                  shirt={player.id === "moreau" ? "#f8fafc" : player.clubPrimary}
                  collar={player.id === "moreau" ? "#d4af37" : player.clubSecondary}
                  size={isCompact ? 96 : 116}
                />
              </div>
              <span className="beh-portrait-num" aria-label={`Squad number ${player.shirt}`}>
                <span>#{player.shirt}</span>
              </span>
            </>
          }
          backdropImage="/v2/stadium.jpg"
          backdropOverlay={
            playerEcho ? (
              <div className="beh-portrait-echo">
                <Face
                  look={player.look}
                  shirt={player.id === "moreau" ? "#f8fafc" : player.clubPrimary}
                  collar={player.id === "moreau" ? "#d4af37" : player.clubSecondary}
                  size={270}
                />
              </div>
            ) : undefined
          }
          tintHex={player.clubPrimary}
          secondaryHex={player.clubSecondary}
          actions={
            <>
              <button
                type="button"
                className={`beh-action-btn ${shortlistedPlayer ? "is-active" : ""}`}
                onClick={() => setShortlistedPlayer((v) => !v)}
              >
                {shortlistedPlayer ? "★ Shortlisted" : "☆ Shortlist"}
              </button>
              <button
                type="button"
                className="beh-action-btn"
                onClick={() => setPlayerFog((v) => !v)}
              >
                {playerFog ? "Reveal Report" : "Compare Fog"}
              </button>
            </>
          }
          showcase={
            <div className="beh-seal-pair" style={{ borderLeft: "none", paddingLeft: 0 }}>
              <Crest
                seed={player.clubSeed}
                primary={player.clubPrimary}
                secondary={player.clubSecondary}
                code={player.clubCode}
                size={isCompact ? 42 : 52}
                title={player.clubName}
              />
              <Flag code={player.nationCode} size={isCompact ? 34 : 40} title={player.nationName} />
            </div>
          }
          stats={playerStats}
          testId="preview-player-header"
        />
      </div>
    </div>
  );
}
