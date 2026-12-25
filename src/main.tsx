import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./styles.css";
import "./ui/motion.css";
import "./layout/layout.css";
import "./ui/theme-v2.css";
import "./ui/theme-v3.css";
import "./ui/theme-v4.css";
import { applyPrefs, loadPrefs, savePrefs } from "./ui/prefs";
import { initDisplayController } from "./ui/displayController";
import Tooltips from "./ui/Tooltips";
import ErrorBoundary from "./ui/ErrorBoundary";
import DownloadsCard from "./ui/DownloadsCard";
import { initPerfInstrumentation } from "./speed/perf";
import { installUiErrorLog } from "./ui/diagnostics";
import "./ui/colour-vision.css";
import PerfOverlay from "./speed/PerfOverlay";

initPerfInstrumentation();
installUiErrorLog();

const initialPrefs = loadPrefs();
applyPrefs(initialPrefs);
initDisplayController(initialPrefs.uiZoom, initialPrefs.displayMode, (patch) => {
  const latest = loadPrefs();
  savePrefs({ ...latest, ...patch });
});

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <ErrorBoundary scope="app">
      <App />
    </ErrorBoundary>
    <Tooltips />
    <DownloadsCard />
    <PerfOverlay />
  </React.StrictMode>,
);
