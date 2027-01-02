import { useEffect, useState } from "react";
import Crest from "../components/Crest";
import Kit from "../components/Kit";
import { studioApi } from "./api";
import { StudioIcon } from "./icons";
import { openStudio } from "./settingsBus";
import { targetKey, type StudioView, type Target } from "./types";
import { listen } from "@tauri-apps/api/event";

/**
 * Club > Info: every picture that makes the club look like itself (crest,
 * logo, kits, the ground and each facility) in one grid. Each tile shows
 * the studio picture, or the drawn one, and opens the studio on that slot.
 */
export default function ClubIdentity({ clubId }: { clubId: number }) {
  const target: Target = { kind: "club", id: clubId };
  const [v, setV] = useState<StudioView | null>(null);
  const [tick, setTick] = useState(0);
  const clubKey = targetKey(target);

  useEffect(() => {
    let alive = true;
    studioApi
      .open(target)
      .then((res) => alive && setV(res))
      .catch(() => alive && setV(null));
    return () => {
      alive = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [clubId, tick]);
  useEffect(() => {
    const un = listen<Target | null | undefined>("studio-changed", (e) => {
      const p = e.payload;
      if (!p || typeof p !== "object" || !("kind" in p) || targetKey(p) === clubKey || p.kind === "sponsor") {
        setTick((t) => t + 1);
      }
    });
    return () => {
      un.then((f) => f());
    };
  }, [clubKey]);

  if (!v || !v.club) return null;
  const club = v.club;
  const launch = (kind: string, mode: "create" | "upload", customTarget?: Target) =>
    openStudio({ target: customTarget ?? target, kind, mode });
  const thumbFor = (slot: string) => {
    const id = v.chosen[slot];
    return id ? v.pictures.find((p) => p.id === id)?.thumb ?? null : null;
  };
  const drawn = (slot: string) => {
    if (slot === "crest") return <Crest seed={club.crest} primary={club.home.primary} secondary={club.home.secondary} code={club.code} size={64} />;
    if (slot === "kit_home") return <Kit primary={club.home.primary} secondary={club.home.secondary} pattern={club.home.pattern} details={club.home.details} size={72} />;
    if (slot === "kit_away") return <Kit primary={club.away.primary} secondary={club.away.secondary} pattern={club.away.pattern} details={club.away.details} size={72} />;
    return <StudioIcon name={v.presets.find((p) => p.slot === slot)?.icon ?? "facility"} size={30} />;
  };
  const done = v.presets.filter((p) => v.chosen[p.slot]).length;
  const steps = v.brand ?? [];
  const next = steps.findIndex((s) => s.target && !s.done);

  return (
    <section className="card studio-identity">
      <div className="studio-identity-head">
        <div>
          <h3>Club identity</h3>
          <p className="muted small">
            Crest, logo, kits, the ground and every facility. Create each with AI or upload the club's own. {done} of {v.presets.length} set.
          </p>
        </div>
        <button className="studio-go small" onClick={() => launch("crest", "create")}>
          <StudioIcon name="sparkle" size={15} /> Open the studio
        </button>
      </div>
      {steps.length > 0 && (
        <div className="brand-steps">
          <p className="small">
            <strong>Brand first, then kits.</strong> Make the crest, then the kit supplier's, shirt sponsor's and sleeve sponsor's logos: the game puts them on
            every kit it draws (crest on the left chest, kit maker on the right, the sponsor across the front, the sleeve sponsor on the sleeve), and the
            other logos go on the stadium, the training top and the facilities.
          </p>
          <ol>
            {steps.map((st, i) => (
              <li key={st.label} className={`${st.done ? "done" : ""} ${i === next ? "next" : ""} ${st.target ? "" : "none"}`}>
                <span className="brand-step-n">{st.done ? "✓" : i + 1}</span>
                <span className="brand-step-text">
                  <span>{st.label}</span>
                  <span className="muted small">{st.name}</span>
                </span>
                {st.target && (
                  <span className="studio-tile-acts">
                    <button onClick={() => launch(st.slot, "create", st.target!)} data-tip="Create with AI" aria-label={`Create ${st.label}`}>
                      <StudioIcon name="sparkle" size={13} />
                    </button>
                    <button onClick={() => launch(st.slot, "upload", st.target!)} data-tip="Upload your own" aria-label={`Upload ${st.label}`}>
                      <StudioIcon name="upload" size={13} />
                    </button>
                  </span>
                )}
              </li>
            ))}
            <li className={next === -1 ? "next" : ""}>
              <span className="brand-step-n">{steps.length + 1}</span>
              <span className="brand-step-text">
                <span>Kits</span>
                <span className="muted small">Home, away, third, goalkeeper and training top, with the logos on</span>
              </span>
              <span className="studio-tile-acts">
                <button onClick={() => launch("kit_home", "create")} data-tip="Make the home kit" aria-label="Make the kits">
                  <StudioIcon name="sparkle" size={13} />
                </button>
              </span>
            </li>
          </ol>
        </div>
      )}
      <div className="studio-identity-grid">
        {v.presets.map((p) => {
          const t = thumbFor(p.slot);
          return (
            <div key={p.key} className={`studio-tile ${t ? "set" : ""} ${p.width > p.height ? "wide" : ""}`}>
              <button className="studio-tile-pic" onClick={() => launch(p.key, "create")} data-tip={p.hint}>
                {t ? <img src={t} alt={p.label} /> : <span className="studio-tile-drawn">{drawn(p.slot)}</span>}
              </button>
              <div className="studio-tile-foot">
                <span>{p.label}</span>
                <span className="studio-tile-acts">
                  <button onClick={() => launch(p.key, "create")} aria-label={`Create ${p.label}`} data-tip="Create with AI">
                    <StudioIcon name="sparkle" size={13} />
                  </button>
                  <button onClick={() => launch(p.key, "upload")} aria-label={`Upload ${p.label}`} data-tip="Upload your own">
                    <StudioIcon name="upload" size={13} />
                  </button>
                </span>
              </div>
            </div>
          );
        })}
      </div>
    </section>
  );
}
