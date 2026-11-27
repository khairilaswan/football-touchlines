import { useEffect, useState } from "react";
import { inDesktop } from "./api";
import { refreshLayoutState, setLiveEdit } from "./layout/store";
import type { CareerHeader, Loaded, WorldSummary } from "./types";
import { usePrefs } from "./ui/prefs";
import StartScreen from "./screens/StartScreen";
import WorldScreen from "./screens/WorldScreen";
import CareerScreen from "./screens/career/CareerScreen";

export default function App() {
  const [world, setWorld] = useState<WorldSummary | null>(null);
  const [career, setCareer] = useState<CareerHeader | null>(null);
  /** Changes when a different save is loaded, so the career screen starts fresh. */
  const [loads, setLoads] = useState(0);
  /** Show the first-day tour when the career opens. */
  const [tour, setTour] = useState(false);
  const [prefs] = usePrefs();

  useEffect(() => {
    void refreshLayoutState();
  }, [loads, career === null]);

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

  if (!inDesktop) {
    return (
      <main className="center">
        <h1>Football Simworld</h1>
        <p className="muted">Open this page through the desktop app: run <code>pnpm tauri dev</code>.</p>
      </main>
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
