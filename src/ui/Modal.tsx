import { CSSProperties, ReactNode, useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";

/** A dialog over the screen; Escape or the backdrop closes it. */
export default function Modal({
  title,
  onClose,
  children,
  size,
  footer,
  style,
  className,
  expandable,
}: {
  style?: CSSProperties;
  title?: ReactNode;
  onClose: () => void;
  children: ReactNode;
  size?: "wide" | "huge" | "profile";
  footer?: ReactNode;
  /** Extra class on the dialog box. */
  className?: string;
  /** Show an expand/restore button (defaults to true for wide/huge/profile/chat modals). */
  expandable?: boolean;
}) {
  const backdrop = useRef<HTMLDivElement>(null);
  const [expanded, setExpanded] = useState(false);
  const canExpand =
    expandable ??
    (size === "profile" ||
      size === "wide" ||
      size === "huge" ||
      (className?.includes("chat") ?? false));
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented) return;
      const dialogs = document.querySelectorAll(".modal-backdrop");
      if (dialogs[dialogs.length - 1] === backdrop.current) onClose();
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [onClose]);
  return createPortal(
    <div ref={backdrop} className="modal-backdrop" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div
        className={`modal ${size ?? ""} ${className ?? ""} ${expanded ? "expanded" : ""}`}
        style={style}
        role="dialog"
        aria-label={typeof title === "string" ? title : undefined}
      >
        {title && <h2>{title}</h2>}
        {canExpand && (
          <button
            type="button"
            className="modal-expand"
            aria-label={expanded ? "Restore window size" : "Expand window"}
            title={expanded ? "Restore window size" : "Expand window"}
            onClick={() => setExpanded((v) => !v)}
          >
            {expanded ? "⤡" : "⤢"}
          </button>
        )}
        <button className="close" aria-label="Close" onClick={onClose}>
          ×
        </button>
        {children}
        {footer && <div className="row end">{footer}</div>}
      </div>
    </div>,
    document.body,
  );
}
