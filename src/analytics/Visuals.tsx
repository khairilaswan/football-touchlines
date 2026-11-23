// Charts on the game's ordinary screens (player profile, match details,
// squad, finances, league tables), drawn with the Analytics chart kit. The
// core builds them from game data: career/statlab/hub/visuals.rs.
import { useEffect, useState } from "react";
import { anApi } from "./api";
import { PanelCard } from "./AnalyticsScreen";
import type { Panel } from "./types";
import "./analytics.css";

export type VisualPage = "player" | "match" | "squad" | "finances" | "league";

export default function Visuals({
  page,
  args,
  refresh,
  onPlayer,
  only,
  title,
}: {
  page: VisualPage;
  args?: Record<string, unknown>;
  refresh?: unknown;
  onPlayer?: (id: number) => void;
  /** Show only these panels, in this order. */
  only?: string[];
  title?: string;
}) {
  const [panels, setPanels] = useState<Panel[] | null>(null);
  const [error, setError] = useState("");
  const key = JSON.stringify(args ?? {});
  useEffect(() => {
    let live = true;
    setError("");
    anApi
      .visuals(page, args ?? {})
      .then((p) => live && setPanels(p))
      .catch((e) => live && setError(String(e)));
    return () => {
      live = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [page, key, refresh]);
  if (error) return <p className="muted small">{error}</p>;
  if (!panels) return <p className="muted small">Drawing the charts…</p>;
  const shown = only ? only.map((k) => panels.find((p) => p.key === k)).filter((p): p is Panel => !!p) : panels;
  return (
    <div className="an an-embed">
      {title && <h3 className="an-h3">{title}</h3>}
      <div className="an-grid">
        {shown.map((p) => (
          <PanelCard key={p.key} p={p} onPlayer={onPlayer} />
        ))}
      </div>
    </div>
  );
}
