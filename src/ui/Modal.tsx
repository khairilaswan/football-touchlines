import { CSSProperties, ReactNode, useEffect, useRef } from "react";

/** A dialog over the screen; Escape or the backdrop closes it. */
export default function Modal({
  title,
  onClose,
  children,
  size,
  footer,
  style,
  className,
}: {
  style?: CSSProperties;
  title?: ReactNode;
  onClose: () => void;
  children: ReactNode;
  size?: "wide" | "huge" | "profile";
  footer?: ReactNode;
  /** Extra class on the dialog box. */
  className?: string;
}) {
  const backdrop = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented) return;
      const dialogs = document.querySelectorAll(".modal-backdrop");
      if (dialogs[dialogs.length - 1] === backdrop.current) onClose();
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [onClose]);
  return (
    <div ref={backdrop} className="modal-backdrop" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className={`modal ${size ?? ""} ${className ?? ""}`} style={style} role="dialog" aria-label={typeof title === "string" ? title : undefined}>
        {title && <h2>{title}</h2>}
        <button className="close" aria-label="Close" onClick={onClose}>
          ×
        </button>
        {children}
        {footer && <div className="row end">{footer}</div>}
      </div>
    </div>
  );
}
