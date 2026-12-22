import { ResourceMonitor } from "../screens/career/live/ResourceMonitor";
import { useCallback, useEffect, useState } from "react";
import Tabs from "../ui/Tabs";
import { studioApi } from "./api";
import BenchView from "./BenchView";
import CompareView from "./CompareView";
import ExplainView from "./ExplainView";
import StudioIcon from "./icons";
import LayoutStudio from "./layout/LayoutStudio";
import MatchLab from "./lab/MatchLab";
import MatchSoundView from "./MatchSoundView";
import NumbersView from "./NumbersView";
import PresetsView from "./PresetsView";
import VoiceLab from "../voice/VoiceLab";
import PerfPanel from "../speed/PerfPanel";
import type { Studio } from "./types";
import "./devstudio.css";

type Section = "numbers" | "presets" | "bench" | "lab" | "compare" | "explain" | "voice" | "sound" | "layout" | "perf";

function consumeInitialSection(): Section {
  try {
    const raw = sessionStorage.getItem("fsw.devstudio.section");
    if (raw) {
      sessionStorage.removeItem("fsw.devstudio.section");
      if (["numbers", "presets", "bench", "lab", "compare", "explain", "voice", "sound", "layout", "perf"].includes(raw)) {
        return raw as Section;
      }
    }
  } catch {
    /* ignore */
  }
  return "numbers";
}

/**
 * The Developer Studio: every number the game plays by, live editing,
 * presets (the mod format), a match test bench, comparisons, an explainer,
 * voice lab, match sound studio, and the UI Layout Studio. Works in a career (header tabs) and
 * from the title screen.
 */
export default function DevStudio({ inCareer, onBack, today }: { inCareer: boolean; onBack?: () => void; today?: string }) {
  const [studio, setStudio] = useState<Studio | null>(null);
  const [section, setSection] = useState<Section>(consumeInitialSection);
  const [error, setError] = useState<string | null>(null);
  const [confirmReset, setConfirmReset] = useState(false);

  const load = useCallback(() => studioApi.catalogue().then(setStudio).catch((e) => setError(String(e))), []);
  useEffect(() => {
    load();
  }, [load]);

  useEffect(() => {
    const onSection = (e: Event) => {
      const next = (e as CustomEvent).detail as Section | undefined;
      if (next && ["numbers", "presets", "bench", "lab", "compare", "explain", "voice", "sound", "layout", "perf"].includes(next)) {
        setSection(next);
      }
    };
    window.addEventListener("fsw-devstudio-section", onSection);
    return () => window.removeEventListener("fsw-devstudio-section", onSection);
  }, []);

  // One number changed: patch it in place so the list does not jump.
  const onSet = useCallback(async (key: string, value: number) => {
    try {
      const k = await studioApi.set(key, value);
      setStudio((s) => {
        if (!s) return s;
        const knobs = s.knobs.map((x) => (x.key === key ? k : x));
        const changed = knobs.filter((x) => x.changed).length;
        const groups = s.groups.map((g) => (g.id === k.group ? { ...g, changed: knobs.filter((x) => x.group === g.id && x.changed).length } : g));
        return { ...s, knobs, groups, changed, preset: null };
      });
    } catch (e) {
      setError(String(e));
    }
  }, []);
  const onReset = useCallback(
    async (keys?: string[]) => {
      await studioApi.reset(keys);
      await load();
    },
    [load],
  );

  if (error && !studio) return <p className="error">{error}</p>;
  if (!studio) return <p className="muted">Loading the Developer Studio…</p>;

  const tabs = (
    <Tabs
      header={inCareer}
      value={section}
      onChange={setSection}
      tabs={[
        ["numbers", "Numbers", studio.changed || undefined, "Every gameplay number, by category"],
        ["presets", "Presets and mods", undefined, "Save, load, import and export whole sets of numbers"],
        ["bench", "Test bench", undefined, "Play the same matches with the defaults and with your numbers"],
        ["lab", "Match lab", undefined, "Any two sides, every setting and the engine's numbers: watch one match at any speed or run hundreds"],
        ["compare", "Compare", undefined, "What differs between two presets"],
        ["explain", "Explain", undefined, "What tiredness, home, talks and prices do, in numbers"],
        ["voice", "Voice", undefined, "Hear anyone at the club in any tone and room, and see how the game clamps it"],
        ["sound", "Match sound", undefined, "Upload or choose sounds for every match occasion and tune crowd & SFX mix"],
        ["layout", "Layout Studio", undefined, "Customize menus, sub-menus, custom pages, modules, shell chrome and save/load layouts"],
        ["perf", "Timing", undefined, "Measure page load times, IPC command timings, JS stalls and Rust lock/save overhead"],
      ]}
    />
  );

  return (
    <div className={`ds-page ${inCareer ? "" : "standalone"}`}>
      {!inCareer && (
        <header className="ds-top">
          <div className="ds-brand">
            <StudioIcon name="studio" size={22} />
            <div>
              <h1>Developer Studio</h1>
              <p className="muted small">Every number and UI layout Football Universe plays by.</p>
            </div>
          </div>
          {onBack && (
            <button className="secondary small" onClick={onBack}>
              Back to the title screen
            </button>
          )}
        </header>
      )}
      {!inCareer && tabs}
      {inCareer && tabs}
      {section !== "layout" && section !== "sound" && section !== "perf" && (
        <div className="ds-status" role="status">
          <span>
            <strong>{studio.total}</strong> numbers in {studio.groups.length} categories
          </span>
          <span className={studio.changed ? "ds-changed-text" : "muted"}>
            <strong>{studio.changed}</strong> changed
          </span>
          <span className="muted">{studio.preset ? <>Preset: <strong>{studio.preset}</strong></> : studio.changed ? "Custom numbers" : "Game defaults"}</span>
          <span className="ds-status-fill" />
          {error && <span className="error small">{error}</span>}
          {confirmReset ? (
            <>
              <span className="small">Put all {studio.changed} back to the defaults?</span>
              <button className="danger small" onClick={() => onReset().then(() => setConfirmReset(false))}>
                Reset all
              </button>
              <button className="link small" onClick={() => setConfirmReset(false)}>
                Cancel
              </button>
            </>
          ) : (
            <button className="secondary small" disabled={!studio.changed} onClick={() => setConfirmReset(true)}>
              <StudioIcon name="reset" size={13} /> Reset all
            </button>
          )}
        </div>
      )}
      {section === "numbers" && <NumbersView studio={studio} onSet={onSet} onReset={onReset} />}
      {section === "presets" && <PresetsView studio={studio} onChanged={load} today={today} />}
      {section === "bench" && <ResourceMonitor />}
      {section === "bench" && <BenchView studio={studio} inCareer={inCareer} />}
      {section === "lab" && <MatchLab studio={studio} onStudioChanged={load} today={today} />}
      {section === "compare" && <CompareView studio={studio} />}
      {section === "explain" && <ExplainView studio={studio} />}
      {section === "voice" && <VoiceLab />}
      {section === "sound" && <MatchSoundView />}
      {section === "layout" && <LayoutStudio inCareer={inCareer} today={today} />}
      {section === "perf" && <PerfPanel />}
    </div>
  );
}
