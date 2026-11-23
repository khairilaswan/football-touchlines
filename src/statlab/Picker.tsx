import { useEffect, useMemo, useRef, useState } from "react";

export interface PickItem {
  value: string;
  label: string;
  detail?: string;
  group?: string;
}

/**
 * A dropdown with a search box: for long lists such as players and
 * opponents. Groups keep their order; typing filters on label and detail.
 */
export default function Picker({
  items,
  value,
  onChange,
  placeholder = "Any",
  wide,
  label,
}: {
  items: PickItem[];
  value: string;
  onChange: (v: string) => void;
  placeholder?: string;
  wide?: boolean;
  label?: string;
}) {
  const [open, setOpen] = useState(false);
  const [text, setText] = useState("");
  const [hi, setHi] = useState(0);
  const box = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const current = items.find((i) => i.value === value);

  const shown = useMemo(() => {
    const t = text.trim().toLowerCase();
    if (!t) return items;
    return items.filter((i) => i.label.toLowerCase().includes(t) || (i.detail ?? "").toLowerCase().includes(t));
  }, [items, text]);

  useEffect(() => {
    if (!open) return;
    setHi(Math.max(0, shown.findIndex((i) => i.value === value)));
    input.current?.focus();
    const close = (e: MouseEvent) => {
      if (box.current && !box.current.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("mousedown", close);
    return () => document.removeEventListener("mousedown", close);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open]);

  const pick = (v: string) => {
    onChange(v);
    setOpen(false);
    setText("");
  };

  const onKey = (e: React.KeyboardEvent) => {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      setHi((h) => Math.min(shown.length - 1, h + 1));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setHi((h) => Math.max(0, h - 1));
    } else if (e.key === "Enter") {
      e.preventDefault();
      if (shown[hi]) pick(shown[hi].value);
    } else if (e.key === "Escape") {
      setOpen(false);
    }
  };

  let lastGroup: string | undefined;
  return (
    <div className={`sf-picker ${wide ? "wide" : ""} ${open ? "open" : ""}`} ref={box}>
      <button type="button" className="sf-picker-btn" onClick={() => setOpen(!open)} aria-label={label}>
        <span className={current ? "" : "muted"}>{current ? current.label : placeholder}</span>
        <span className="sf-caret">▾</span>
      </button>
      {open && (
        <div className="sf-picker-pop" onKeyDown={onKey}>
          <input
            ref={input}
            className="sf-picker-search"
            placeholder="Search…"
            value={text}
            onChange={(e) => {
              setText(e.target.value);
              setHi(0);
            }}
          />
          <div className="sf-picker-list" role="listbox">
            {shown.length === 0 && <div className="sf-picker-empty muted">Nothing matches “{text}”.</div>}
            {shown.map((i, n) => {
              const head = i.group && i.group !== lastGroup ? i.group : null;
              lastGroup = i.group;
              return (
                <div key={i.value}>
                  {head && <div className="sf-picker-group">{head}</div>}
                  <button
                    type="button"
                    role="option"
                    aria-selected={i.value === value}
                    className={`sf-picker-item ${n === hi ? "hi" : ""} ${i.value === value ? "on" : ""}`}
                    onMouseEnter={() => setHi(n)}
                    onClick={() => pick(i.value)}
                  >
                    <span>{i.label}</span>
                    {i.detail && <span className="muted small">{i.detail}</span>}
                  </button>
                </div>
              );
            })}
          </div>
        </div>
      )}
    </div>
  );
}
