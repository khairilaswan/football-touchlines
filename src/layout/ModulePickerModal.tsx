import { useMemo, useState } from "react";
import Modal from "../ui/Modal";
import Icon from "../ui/icons";
import { ALL_MODULES, type ModuleCategory, type ModuleDef } from "./catalog";

const CATEGORIES: { id: "all" | ModuleCategory; label: string }[] = [
  { id: "widgets", label: "Dashboard Widgets" },
  { id: "analytics", label: "Analytics" },
  { id: "core-pages", label: "Core Pages" },
  { id: "screens", label: "Full Screens" },
  { id: "all", label: "All" },
];

export default function ModulePickerModal({
  onPick,
  onClose,
  existingLargeCount = 0,
}: {
  onPick: (mod: ModuleDef) => void;
  onClose: () => void;
  existingLargeCount?: number;
}) {
  const [cat, setCat] = useState<"all" | ModuleCategory>("widgets");
  const [q, setQ] = useState("");

  const filtered = useMemo(() => {
    const query = q.trim().toLowerCase();
    return ALL_MODULES.filter((m) => {
      if (cat !== "all" && m.category !== cat) return false;
      if (!query) return true;
      return (
        m.label.toLowerCase().includes(query) ||
        m.tip.toLowerCase().includes(query) ||
        m.group.toLowerCase().includes(query) ||
        m.key.toLowerCase().includes(query)
      );
    });
  }, [cat, q]);

  return (
    <Modal title="Add module to page" onClose={onClose} size="wide">
      <div className="lp-picker">
        <div className="lp-picker-top">
          <div className="ds-segment" role="tablist" aria-label="Module category">
            {CATEGORIES.map((c) => (
              <button
                key={c.id}
                type="button"
                className={cat === c.id ? "active" : ""}
                onClick={() => setCat(c.id)}
              >
                {c.label}
              </button>
            ))}
          </div>
          <input
            className="lp-picker-search"
            value={q}
            onChange={(e) => setQ(e.target.value)}
            placeholder="Search widgets, analytics, screens…"
            autoFocus
          />
        </div>

        {cat === "screens" && existingLargeCount >= 1 && (
          <p className="ds-note">
            This tab already has {existingLargeCount} large full-screen module{existingLargeCount === 1 ? "" : "s"}. Putting multiple full screens on one tab works, though separating large screens into page tabs keeps things cleanest.
          </p>
        )}

        {filtered.length === 0 ? (
          <div className="ds-empty">
            <p className="muted">No modules match "{q}".</p>
          </div>
        ) : (
          <div className="lp-picker-grid">
            {filtered.map((m) => (
              <button
                key={m.key}
                type="button"
                className="lp-picker-card"
                onClick={() => onPick(m)}
              >
                <div className="lp-picker-card-head">
                  <Icon name={m.icon} size={17} />
                  <strong>{m.label}</strong>
                  <span className="ds-chip">{m.group}</span>
                  {m.large && <span className="ds-tag">Full screen</span>}
                </div>
                <p className="muted small">{m.tip}</p>
              </button>
            ))}
          </div>
        )}
      </div>
    </Modal>
  );
}
