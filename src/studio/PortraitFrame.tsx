import { ReactNode } from "react";
import { useStudioArt } from "./art";
import { StudioIcon } from "./icons";
import type { Target } from "./types";
import { openStudio } from "./settingsBus";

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
  const h = height ?? Math.round((width * 120) / 100);
  const compact = width <= 80;
  const open = (mode: "create" | "edit" | "upload") => openStudio({ target, mode });
  return (
    <div className={`studio-frame ${compact ? "compact" : ""} ${className ?? ""}`} style={{ width, height: h }}>
      <button className="studio-frame-pic" onClick={() => open("create")} aria-label={`Open the image studio${label ? ` for ${label}` : ""}`}>
        {art ? <img src={art.url} alt={label ?? ""} style={{ objectPosition: `${art.focus[0]}% ${art.focus[1]}%` }} /> : fallback}
      </button>
      <div className="studio-frame-bar">
        <button onClick={() => open("create")} data-tip="Create a picture with AI" aria-label="Create a picture with AI">
          <StudioIcon name="sparkle" size={compact ? 11 : 14} />
        </button>
        <button onClick={() => open("edit")} data-tip="Edit: club kit, stadium, trophy…" aria-label="Edit picture">
          <StudioIcon name="wand" size={compact ? 11 : 14} />
        </button>
        <button onClick={() => open("upload")} data-tip="Upload your own picture" aria-label="Upload picture">
          <StudioIcon name="upload" size={compact ? 11 : 14} />
        </button>
      </div>
    </div>
  );
}
