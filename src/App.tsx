import { Suspense, lazy, useEffect, useState } from "react";
import { api, inDesktop } from "./api";
import { refreshLayoutState, setLiveEdit } from "./layout/store";
import { loadCareerScreenModule, preloadCareerScreen } from "./screens/career/preload";
import type { CareerBootstrap, CareerHeader, Loaded, WorldSummary } from "./types";
import { usePrefs } from "./ui/prefs";
import { installGlobalTableSort } from "./ui/tableSort";

const StartScreen = lazy(() => import("./screens/StartScreen"));
const WorldScreen = lazy(() => import("./screens/WorldScreen"));
const CareerScreen = lazy(loadCareerScreenModule);
const TopBarStabilityPreview = lazy(() => import("./themelab/TopBarStabilityPreview"));
const SceneLab = lazy(() => import("./scenelab/SceneLab"));
const ThemeLab = lazy(() => import("./themelab/ThemeLab"));
const V4GamePreview = lazy(() => import("./screens/career/V4GamePreview"));
const Match3DPreview = lazy(() => import("./screens/career/live/Match3DPreview"));
const MatchLabPreview = lazy(() => import("./devstudio/lab/MatchLabPreview"));
const LiveHighlightPreview = lazy(() => import("./screens/career/live/LiveHighlightPreview"));
const FullTimePreview = lazy(() => import("./screens/career/live/FullTimePreview"));

const careerLoadingFallback = (
  <main className="stage-screen" style={{ display: "grid", placeItems: "center", minHeight: "100vh" }}>
    <p className="muted">Loading game…</p>
  </main>
);

export default function App() {
  const [world, setWorld] = useState<WorldSummary | null>(null);
  const [career, setCareer] = useState<CareerHeader | null>(null);
  const [bootstrap, setBootstrap] = useState<CareerBootstrap | null>(null);
  /** Changes when a different save is loaded, so the career screen starts fresh. */
  const [loads, setLoads] = useState(0);
  /** Show the first-day tour when the career opens. */
  const [tour, setTour] = useState(false);
  const [prefs] = usePrefs();
  const initialLab: "theme" | "scene" | "v4" | "hud" =
    typeof window !== "undefined" && new URLSearchParams(window.location.search).get("scene-lab") === "1"
      ? "scene"
      : typeof window !== "undefined" && new URLSearchParams(window.location.search).get("theme-lab") === "1"
        ? "theme"
        : typeof window !== "undefined" && new URLSearchParams(window.location.search).get("v4-preview") === "1"
          ? "v4"
          : "hud";
  const [browserLab, setBrowserLab] = useState<"theme" | "scene" | "v4" | "hud">(initialLab);
  const forceSceneLab =
    typeof window !== "undefined" && new URLSearchParams(window.location.search).get("scene-lab") === "1";
  const forceThemeLab =
    typeof window !== "undefined" && new URLSearchParams(window.location.search).get("theme-lab") === "1";
  const forceV4Preview =
    typeof window !== "undefined" && new URLSearchParams(window.location.search).get("v4-preview") === "1";
  const forceMatch3D =
    typeof window !== "undefined" && new URLSearchParams(window.location.search).get("match3d") === "1";
  const forceMatchLab =
    typeof window !== "undefined" && new URLSearchParams(window.location.search).get("match-lab") === "1";
  const forceLivePreview =
    typeof window !== "undefined" && new URLSearchParams(window.location.search).get("live-preview") === "1";
  const forceFullTimePreview =
    typeof window !== "undefined" && new URLSearchParams(window.location.search).get("fulltime-preview") === "1";

  useEffect(() => {
    if (!inDesktop) return;
    void refreshLayoutState();
  }, [loads, career === null]);

  // After the window is reloaded (for example from the error screen), pick up
  // the game the core is still holding instead of going back to the start.
  useEffect(() => {
    if (!inDesktop) return;
    let gone = false;
    (async () => {
      const summary = await api.worldSummary().catch(() => null);
      if (gone || !summary) return;
      const header = await api.careerHeader().catch(() => null);
      if (gone) return;
      let boot: CareerBootstrap | null = null;
      if (header) {
        [, boot] = await Promise.all([
          preloadCareerScreen(),
          api.careerBootstrap().catch(() => null),
        ]);
      }
      if (gone) return;
      setWorld(summary);
      setBootstrap(boot);
      setCareer(boot?.header ?? header);
    })();
    return () => {
      gone = true;
    };
  }, []);

  useEffect(() => {
    if (!prefs.devStudio) setLiveEdit(false);
  }, [prefs.devStudio]);

  useEffect(() => {
    const blockBrowserMenu = (e: MouseEvent) => {
      const target = e.target as HTMLElement | null;
      if (target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.isContentEditable)) return;
      e.preventDefault();
    };
    window.addEventListener("contextmenu", blockBrowserMenu);
    return () => window.removeEventListener("contextmenu", blockBrowserMenu);
  }, []);

  useEffect(() => installGlobalTableSort(), []);

  if (forceMatch3D) {
    return (
      <Suspense fallback={null}>
        <Match3DPreview />
      </Suspense>
    );
  }
  if (forceMatchLab) {
    return (
      <Suspense fallback={null}>
        <MatchLabPreview />
      </Suspense>
    );
  }
  if (forceLivePreview) {
    return (
      <Suspense fallback={null}>
        <LiveHighlightPreview />
      </Suspense>
    );
  }
  if (forceFullTimePreview) {
    return (
      <Suspense fallback={null}>
        <FullTimePreview />
      </Suspense>
    );
  }

  if (!inDesktop || forceSceneLab || forceThemeLab || forceV4Preview) {
    if (browserLab === "hud") {
      return (
        <Suspense fallback={<div style={{ padding: 24, color: "#cbd5e1" }}>Loading Preview…</div>}>
          <TopBarStabilityPreview
            onOpenV4Preview={() => setBrowserLab("v4")}
            onOpenThemeLab={() => setBrowserLab("theme")}
          />
        </Suspense>
      );
    }
    if (browserLab === "scene") {
      return (
        <Suspense fallback={<div style={{ padding: 24, color: "#cbd5e1" }}>Loading Scene Lab…</div>}>
          <SceneLab standaloneBrowser={!inDesktop} onBack={() => setBrowserLab("theme")} />
        </Suspense>
      );
    }
    if (browserLab === "v4") {
      return (
        <Suspense fallback={<div style={{ padding: 24, color: "#cbd5e1" }}>Loading V4 Preview…</div>}>
          <V4GamePreview onBackToThemeLab={() => setBrowserLab("theme")} />
        </Suspense>
      );
    }
    return (
      <Suspense fallback={<div style={{ padding: 24, color: "#cbd5e1" }}>Loading Theme Lab…</div>}>
        <ThemeLab
          onOpenSceneLab={() => setBrowserLab("scene")}
          onOpenV4Preview={() => setBrowserLab("v4")}
        />
      </Suspense>
    );
  }
  const exit = () => {
    setLiveEdit(false);
    setBootstrap(null);
    setCareer(null);
    setWorld(null);
  };
  if (career)
    return (
      <Suspense fallback={careerLoadingFallback}>
        <CareerScreen
          key={loads}
          initial={career}
          bootstrap={bootstrap}
          tour={tour}
          onTourDone={() => setTour(false)}
          onExit={exit}
          onLoaded={(l: Loaded, b?: CareerBootstrap | null) => {
            setWorld(l.summary);
            setBootstrap(b ?? null);
            setCareer(b?.header ?? l.career);
            setLoads((n) => n + 1);
          }}
        />
      </Suspense>
    );
  if (!world)
    return (
      <Suspense fallback={careerLoadingFallback}>
        <StartScreen
          onReady={(l: Loaded, b?: CareerBootstrap | null) => {
            setWorld(l.summary);
            setBootstrap(b ?? null);
            setCareer(b?.header ?? l.career);
          }}
          onStarted={(h, summary, showTour, b) => {
            setWorld(summary);
            setTour(showTour);
            setBootstrap(b ?? null);
            setCareer(b?.header ?? h);
          }}
        />
      </Suspense>
    );
  return (
    <Suspense fallback={careerLoadingFallback}>
      <WorldScreen
        summary={world}
        onExit={exit}
        onCareer={async (h) => {
          const [, boot] = await Promise.all([
            preloadCareerScreen(),
            api.careerBootstrap().catch(() => null),
          ]);
          setBootstrap(boot);
          setCareer(boot?.header ?? h);
        }}
      />
    </Suspense>
  );
}
