import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./styles.css";
import "./ui/motion.css";
import "./layout/layout.css";
import "./ui/theme-v2.css";
import "./ui/theme-v3.css";
import "./ui/theme-v4.css";
import { applyPrefs, loadPrefs } from "./ui/prefs";
import Tooltips from "./ui/Tooltips";
import DownloadsCard from "./ui/DownloadsCard";

applyPrefs(loadPrefs());

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
    <Tooltips />
    <DownloadsCard />
  </React.StrictMode>,
);
