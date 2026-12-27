import { lazy, Suspense, useEffect, useRef } from "react";
const AcademyPanel = lazy(() => import("../academy/AcademyPanel"));
const YouthTeamHub = lazy(() => import("../screens/career/YouthTeamHub"));
import LocationPanel from "../agenda/LocationPanel";
import SchedulePanel from "../agenda/SchedulePanel";
import AnalyticsScreen from "../analytics/AnalyticsScreen";
import BoardPanel from "../board/BoardPanel";
import CommsPanel from "../comms/CommsPanel";
import ResponsibilitiesScreen from "../duties/ResponsibilitiesScreen";
import DynamicsPanel from "../dynamics/DynamicsPanel";
import FacilitiesPanel from "../facilities/FacilitiesPanel";
import InfoPanel from "../facilities/InfoPanel";
import InboxPanel from "../inbox/InboxPanel";
import PagePanel from "../pages/PagePanel";
import PdsPanel from "../pds/PdsPanel";
import MyProfilePanel from "../profile/MyProfilePanel";
import HolidayPanel from "../profile/HolidayPanel";
import CalendarPanel from "../screens/career/CalendarPanel";
import ClubPanel from "../screens/career/ClubPanel";
import CompaniesPanel from "../screens/career/CompaniesPanel";
import CupsPanel from "../screens/career/CupsPanel";
import FixturesPanel from "../screens/career/FixturesPanel";
import HistoryPanel from "../screens/career/HistoryPanel";
import HomePanel from "../screens/career/HomePanel";
import NewsPanel from "../screens/career/NewsPanel";
import PeoplePanel from "../screens/career/PeoplePanel";
import RecruitmentPanel from "../screens/career/RecruitmentPanel";
import RolePanel from "../screens/career/RolePanel";
import SavedMatchesPanel from "../screens/career/SavedMatchesPanel";
import SquadPanel from "../screens/career/SquadPanel";
import TablesPanel from "../screens/career/TablesPanel";
import TacticsPanel from "../screens/career/TacticsPanel";
import TrainingPanel from "../screens/career/TrainingPanel";
import TransfersPanel from "../screens/career/TransfersPanel";
import StaffPanel from "../staffing/StaffPanel";
import type { Tab } from "../screens/career/CareerScreen";
import { useCareerModule } from "./context";
import { perf } from "../speed/perf";

const EditorScreen = lazy(() => import("../screens/editor/EditorScreen"));
const StatFinderScreen = lazy(() => import("../statlab/StatFinderScreen"));
const DashboardScreen = lazy(() => import("../analytics/DashboardScreen"));
const DevStudio = lazy(() => import("../devstudio/DevStudio"));
const KickfeedPanel = lazy(() => import("../kickfeed/KickfeedPanel"));
const CompetitionsHub = lazy(() => import("../screens/career/CompetitionsHub"));
const CompetitionPage = lazy(() => import("../screens/career/CompetitionPage"));
const CompetitionAnalysisScreen = lazy(() => import("../screens/career/analysis/CompetitionAnalysisScreen"));
const TeamOverview = lazy(() => import("../screens/career/overviews/TeamOverview"));
const AcademyOverview = lazy(() => import("../screens/career/overviews/AcademyOverview"));
const CompetitionsOverview = lazy(() => import("../screens/career/overviews/CompetitionsOverview"));
const DataOverview = lazy(() => import("../screens/career/overviews/DataOverview"));
const TransfersOverview = lazy(() => import("../screens/career/overviews/TransfersOverview"));
const ClubOverview = lazy(() => import("../screens/career/overviews/ClubOverview"));
const SocialOverview = lazy(() => import("../screens/career/overviews/SocialOverview"));
const WorldOverview = lazy(() => import("../screens/career/overviews/WorldOverview"));

/**
 * Single source of truth for rendering any built-in career screen or Rust `page:*` screen.
 * Used both at the top level in CareerScreen and inside custom pages (as embedded modules).
 */
export default function ScreenRenderer({ screenKey }: { screenKey: Tab }) {
  const ctx = useCareerModule();
  const prevScreen = useRef<string | null>(null);
  const prevRefresh = useRef<number | null>(null);
  const currentRefresh = ctx?.refresh ?? null;

  useEffect(() => {
    if (currentRefresh === null) return;
    const isNav = prevScreen.current !== screenKey;
    const isRefresh = !isNav && prevRefresh.current !== null && prevRefresh.current !== currentRefresh;
    prevScreen.current = screenKey;
    prevRefresh.current = currentRefresh;
    if (isNav) {
      perf.beginPageLoad(screenKey, "nav");
    } else if (isRefresh) {
      perf.recordSpan("career.refresh", 0, screenKey);
      perf.beginPageLoad(screenKey, "refresh");
    }
  }, [screenKey, currentRefresh]);

  if (!ctx) {
    return (
      <section className="card">
        <h3>{screenKey}</h3>
        <p className="muted small">Load a career to render live data for this screen.</p>
      </section>
    );
  }

  const {
    header,
    refresh,
    busy,
    trades,
    screens,
    anLink,
    compPage,
    setCompPage,
    onTab,
    onChange,
    onPlayer,
    onManage,
    onResume,
    onContinue,
    onDeadlineDay,
    onOpenAnalytics,
    onWatchSaved,
    onWatchLast,
    onReadKickfeed,
    onHeaderSync,
    pendingInboxKey,
    onConsumeInboxKey,
  } = ctx;

  return (
    <Suspense fallback={<p className="muted">Loading…</p>}>
      {screenKey === "home" && <HomePanel header={header} refresh={refresh} onTab={onTab} onChange={onChange} onResume={onResume} />}
      {screenKey === "location" && <LocationPanel refresh={refresh} onChange={onChange} onPlayer={onPlayer} onGoToMatch={onContinue} />}
      {screenKey === "team_overview" && <TeamOverview header={header} refresh={refresh} onTab={onTab} onPlayer={onPlayer} />}
      {screenKey === "academy_overview" && <AcademyOverview header={header} refresh={refresh} onTab={onTab} onPlayer={onPlayer} />}
      {screenKey === "competitions_overview" && <CompetitionsOverview header={header} refresh={refresh} onTab={onTab} onPlayer={onPlayer} />}
      {screenKey === "data_overview" && (
        <DataOverview header={header} refresh={refresh} onTab={onTab} onPlayer={onPlayer} onOpenAnalytics={onOpenAnalytics} />
      )}
      {screenKey === "transfers_overview" && (
        <TransfersOverview header={header} refresh={refresh} onTab={onTab} onPlayer={onPlayer} onDeadlineDay={onDeadlineDay} />
      )}
      {screenKey === "club_overview" && <ClubOverview header={header} refresh={refresh} onTab={onTab} />}
      {screenKey === "social_overview" && <SocialOverview header={header} refresh={refresh} onTab={onTab} onChange={onChange} />}
      {screenKey === "world_overview" && <WorldOverview header={header} refresh={refresh} onTab={onTab} />}
      {screenKey === "schedule" && <SchedulePanel refresh={refresh} onChange={onChange} onPlayer={onPlayer} onGoToMatch={onContinue} />}
      {screenKey === "profile" && <MyProfilePanel refresh={refresh} header={header} onTab={onTab} />}
      {screenKey === "holiday" && <HolidayPanel header={header} onChange={onChange} />}
      {screenKey === "inbox" && (
        <InboxPanel
          refresh={refresh}
          onChange={onChange}
          onHeaderSync={onHeaderSync ?? onReadKickfeed}
          screens={screens}
          onOpen={(s) => onTab(s as Tab)}
          initialSelectedKey={pendingInboxKey}
          onConsumeInitialKey={onConsumeInboxKey}
        />
      )}
      {screenKey === "news" && <NewsPanel refresh={refresh} onChange={onHeaderSync ?? onReadKickfeed} onPlayer={onPlayer} />}
      {screenKey === "calendar" && <CalendarPanel refresh={refresh} onContinue={onContinue} busy={busy} />}
      {screenKey === "squad" && (
        <SquadPanel refresh={refresh} onPlayer={onPlayer} onManage={trades ? onManage : undefined} today={header.date} />
      )}
      {screenKey === "transfers" && (
        <TransfersPanel header={header} refresh={refresh} onPlayer={onPlayer} onChange={onChange} onDeadlineDay={onDeadlineDay} />
      )}
      {screenKey === "editor" && <EditorScreen inCareer onChange={onChange} />}
      {screenKey === "tactics" && <TacticsPanel refresh={refresh} onPlayer={onPlayer} />}
      {screenKey === "training" && <TrainingPanel refresh={refresh} onPlayer={onPlayer} />}
      {screenKey === "competitions" &&
        (compPage ? (
          <CompetitionPage competitionId={compPage.id} intlKey={compPage.intlKey} clubId={header.club_id} onBack={() => setCompPage(null)} />
        ) : (
          <CompetitionsHub refresh={refresh} onOpenCompetition={(id, intlKey) => setCompPage({ id, intlKey })} />
        ))}
      {screenKey === "comp_analysis" && <CompetitionAnalysisScreen refresh={refresh} header={header} />}
      {screenKey === "fixtures" && <FixturesPanel refresh={refresh} clubId={header.club_id} competitionId={header.competition_id} />}
      {screenKey === "tables" && <TablesPanel refresh={refresh} header={header} onPlayer={onPlayer} />}
      {screenKey === "cups" && <CupsPanel refresh={refresh} clubId={header.club_id} />}
      {screenKey === "companies" && (
        <CompaniesPanel
          refresh={refresh}
          onLogo={(c) => window.dispatchEvent(new CustomEvent("fsw-studio-open", { detail: { target: { kind: "sponsor", id: c.id } } }))}
        />
      )}
      {screenKey === "saved" && <SavedMatchesPanel refresh={refresh} onWatch={onWatchSaved} onWatchLast={onWatchLast} />}
      {screenKey === "club" && <ClubPanel refresh={refresh} header={header} onChange={onChange} />}
      {screenKey === "history" && <HistoryPanel refresh={refresh} />}
      {screenKey === "people" && <PeoplePanel refresh={refresh} />}
      {screenKey === "contacts" && <CommsPanel refresh={refresh} onChange={onChange} />}
      {screenKey === "job" && <RolePanel refresh={refresh} onChange={onChange} />}
      {screenKey === "recruitment" && <RecruitmentPanel header={header} refresh={refresh} onChange={onChange} />}
      {screenKey === "staff" && <StaffPanel refresh={refresh} onChange={onChange} header={header} />}
      {screenKey === "duties" && <ResponsibilitiesScreen refresh={refresh} onChange={onChange} />}
      {screenKey === "stats" && <StatFinderScreen refresh={refresh} onPlayer={onPlayer} />}
      {screenKey === "an:dash" && (
        <DashboardScreen
          refresh={refresh}
          onPlayer={onPlayer}
          ask={anLink?.section === "dash" ? anLink.ask : undefined}
          onOpen={onOpenAnalytics}
        />
      )}
      {screenKey.startsWith("an:") && screenKey !== "an:dash" && (
        <AnalyticsScreen
          section={screenKey.slice(3)}
          refresh={refresh}
          onPlayer={onPlayer}
          link={anLink?.section === screenKey.slice(3) ? anLink : null}
          onOpen={onOpenAnalytics}
        />
      )}
      {screenKey === "dynamics" && <DynamicsPanel refresh={refresh} onChange={onChange} />}
      {screenKey === "states" && <PdsPanel refresh={refresh} />}
      {screenKey === "devstudio" && <DevStudio inCareer today={header.date} />}
      {screenKey === "kickfeed" && <KickfeedPanel refresh={refresh} onRead={onReadKickfeed} />}
      {screenKey === "academy" && <AcademyPanel refresh={refresh} onPlayer={onPlayer} onChange={onChange} onTab={onTab} />}
      {screenKey === "board" && <BoardPanel refresh={refresh} onChange={onChange} />}
      {screenKey === "info" && <InfoPanel refresh={refresh} onTab={onTab} />}
      {screenKey === "facilities" && <FacilitiesPanel refresh={refresh} onChange={onChange} />}
      {screenKey === "page:u21" && (
        <YouthTeamHub team="reserve" refresh={refresh} onPlayer={onPlayer} onManage={trades ? onManage : undefined} onChange={onChange} today={header.date} />
      )}
      {screenKey === "page:u18" && (
        <YouthTeamHub team="youth" refresh={refresh} onPlayer={onPlayer} onManage={trades ? onManage : undefined} onChange={onChange} today={header.date} />
      )}
      {screenKey.startsWith("page:") && screenKey !== "page:u21" && screenKey !== "page:u18" && (
        <PagePanel pageKey={screenKey.slice(5)} refresh={refresh} onChange={onChange} />
      )}
    </Suspense>
  );
}
