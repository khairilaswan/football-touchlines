import { ReactNode, useState } from "react";
import { useStudioArt } from "./art";
import { StudioIcon } from "./icons";
import StudioDialog from "./StudioDialog";
import type { Target } from "./types";
import { useStudioSettings } from "./settingsBus";

/**
 * A profile picture with the studio one hover away: Create, Edit and
 * Upload buttons slide up over it, and clicking opens the person's studio.
 * Shows the studio's chosen picture, or `fallback` (the drawn face).
 */
export default function PortraitFrame({
  target,
  fallback,
  width = 120,
  height,
  className,
  label,
}: {
  target: Target;
  fallback: ReactNode;
  width?: number;
  height?: number;
  className?: string;
  /** Who it is, for screen readers. */
  label?: string;
}) {
  const art = useStudioArt(target, target.kind === "club" ? "crest" : "face");
  const [open, setOpen] = useState<null | { mode: "create" | "edit" | "upload" }>(null);
  const openSettings = useStudioSettings();
  const h = height ?? Math.round((width * 120) / 100);
  return (
    <>
      <div className={`studio-frame ${className ?? ""}`} style={{ width, height: h }}>
        <button className="studio-frame-pic" onClick={() => setOpen({ mode: "create" })} aria-label={`Open the image studio${label ? ` for ${label}` : ""}`}>
          {art ? <img src={art.url} alt={label ?? ""} style={{ objectPosition: `${art.focus[0]}% ${art.focus[1]}%` }} /> : fallback}
        </button>
        <div className="studio-frame-bar">
          <button onClick={() => setOpen({ mode: "create" })} data-tip="Create a picture with AI">
            <StudioIcon name="sparkle" size={14} />
          </button>
          <button onClick={() => setOpen({ mode: "edit" })} data-tip="Edit: club kit, stadium, trophy…">
            <StudioIcon name="wand" size={14} />
          </button>
          <button onClick={() => setOpen({ mode: "upload" })} data-tip="Upload your own picture">
            <StudioIcon name="upload" size={14} />
          </button>
        </div>
      </div>
      {open && (
        <StudioDialog
          target={target}
          initialMode={open.mode}
          onClose={() => setOpen(null)}
          onSettings={() => {
            setOpen(null);
            openSettings();
          }}
        />
      )}
    </>
  );
}
