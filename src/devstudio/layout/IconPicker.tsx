import { useMemo, useState } from "react";
import Icon, { ICON_NAMES } from "../../ui/icons";

/** Compact clickable icon picker with instant filter popover. */
export default function IconPicker({
  value,
  onChange,
  label = "Icon",
}: {
  value: string;
  onChange: (icon: string) => void;
  label?: string;
}) {
  const [open, setOpen] = useState(false);
  const [q, setQ] = useState("");

  const icons = useMemo(() => {
    const query = q.trim().toLowerCase();
    if (!query) return ICON_NAMES;
    return ICON_NAMES.filter((name) => name.toLowerCase().includes(query));
  }, [q]);

  return (
    <div className="lp-icon-picker">
      <button
        type="button"
        className="secondary small lp-icon-trigger"
        onClick={() => setOpen((o) => !o)}
        aria-expanded={open}
        title={`Choose ${label.toLowerCase()}`}
      >
        <Icon name={value} size={15} />
        <span>{value}</span>
        <span className="muted">▾</span>
      </button>

      {open && (
        <div className="lp-icon-pop" role="dialog" aria-label="Choose icon">
          <div className="lp-icon-pop-head">
            <input
              value={q}
              onChange={(e) => setQ(e.target.value)}
              placeholder="Filter icons…"
              autoFocus
            />
            <button type="button" className="link small" onClick={() => setOpen(false)}>
              Close
            </button>
          </div>
          <div className="lp-icon-grid">
            {icons.map((name) => (
              <button
                key={name}
                type="button"
                className={`lp-icon-cell ${value === name ? "active" : ""}`}
                title={name}
                onClick={() => {
                  onChange(name);
                  setOpen(false);
                }}
              >
                <Icon name={name} size={16} />
              </button>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}
