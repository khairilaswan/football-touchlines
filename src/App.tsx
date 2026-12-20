import { Suspense, lazy, useEffect, useState } from "react";
import { api, inDesktop } from "./api";
import { refreshLayoutState, setLiveEdit } from "./layout/store";
import type { CareerHeader, Loaded, WorldSummary } from "./types";
import { usePrefs } from "./ui/prefs";
import StartScreen from "./screens/StartScreen";
import WorldScreen from "./screens/WorldScreen";
import CareerScreen from "./screens/career/CareerScreen";
import SceneLab from "./scenelab/SceneLab";
import ThemeLab from "./themelab/ThemeLab";
import V4GamePreview from "./screens/career/V4GamePreview";
import { installGlobalTableSort } from "./ui/tableSort";

const Match3DPreview = lazy(() => import("./screens/career/live/Match3DPreview"));

export default function App() {
  const [world, setWorld] = useState<WorldSummary | null>(null);
  const [career, setCareer] = useState<CareerHeader | null>(null);
  /** Changes when a different save is loaded, so the career screen starts fresh. */
  const [loads, setLoads] = useState(0);
  /** Show the first-day tour when the career opens. */
  const [tour, setTour] = useState(false);
  const [prefs] = usePrefs();
  const initialLab: "theme" | "scene" | "v4" =
    typeof window !== "undefined" && new URLSearchParams(window.location.search).get("scene-lab") === "1"
      ? "scene"
      : typeof window !== "undefined" && new URLSearchParams(window.location.search).get("theme-lab") === "1"
        ? "theme"
        : "v4";
  const [browserLab, setBrowserLab] = useState<"theme" | "scene" | "v4">(initialLab);
  const forceSceneLab =
    typeof window !== "undefined" && new URLSearchParams(window.location.search).get("scene-lab") === "1";
  const forceThemeLab =
    typeof window !== "undefined" && new URLSearchParams(window.location.search).get("theme-lab") === "1";
  const forceV4Preview =
    typeof window !== "undefined" && new URLSearchParams(window.location.search).get("v4-preview") === "1";
  const forceMatch3D =
    typeof window !== "undefined" && new URLSearchParams(window.location.search).get("match3d") === "1";

  useEffect(() => {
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
      setWorld(summary);
      setCareer(header);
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

  if (!inDesktop || forceSceneLab || forceThemeLab || forceV4Preview) {
    if (browserLab === "scene") {
      return <SceneLab standaloneBrowser={!inDesktop} onBack={() => setBrowserLab("theme")} />;
    }
    if (browserLab === "v4") {
      return <V4GamePreview onBackToThemeLab={() => setBrowserLab("theme")} />;
    }
    return (
      <ThemeLab
        onOpenSceneLab={() => setBrowserLab("scene")}
        onOpenV4Preview={() => setBrowserLab("v4")}
      />
    );
  }
  const exit = () => {
    setLiveEdit(false);
    setCareer(null);
    setWorld(null);
  };
  if (career)
    return (
      <CareerScreen
        key={loads}
        initial={career}
        tour={tour}
        onTourDone={() => setTour(false)}
        onExit={exit}
        onLoaded={(l: Loaded) => {
          setWorld(l.summary);
          setCareer(l.career);
          setLoads((n) => n + 1);
        }}
      />
    );
  if (!world)
    return (
      <StartScreen
        onReady={(l: Loaded) => {
          setWorld(l.summary);
          setCareer(l.career);
        }}
        onStarted={(h, summary, showTour) => {
          setWorld(summary);
          setTour(showTour);
          setCareer(h);
        }}
      />
    );
  return <WorldScreen summary={world} onExit={exit} onCareer={setCareer} />;
}
