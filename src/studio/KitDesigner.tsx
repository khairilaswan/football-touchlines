import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import Kit, { type KitPattern } from "../components/Kit";
import "./studio.css";
import Modal from "../ui/Modal";

export interface KitFull {
  primary: string;
  secondary: string;
  pattern: KitPattern;
  shorts: string;
  socks: string;
  designed: boolean;
}

export interface KitSet {
  home: KitFull;
  away: KitFull;
  third: KitFull;
  keeper: KitFull;
}

const WHICH: [keyof KitSet, string][] = [
  ["home", "Home"],
  ["away", "Away"],
  ["third", "Third"],
  ["keeper", "Goalkeeper"],
];

const PATTERNS: [KitPattern, string][] = [
  ["plain", "Plain"],
  ["stripes", "Stripes"],
  ["pinstripes", "Pinstripes"],
  ["hoops", "Hoops"],
  ["halves", "Halves"],
  ["sash", "Sash"],
  ["chevron", "Chevron"],
  ["contrast_sleeves", "Contrast sleeves"],
];

/** A whole kit: shirt, shorts and socks. */
export function FullKit({ kit, size = 120 }: { kit: KitFull; size?: number }) {
  return (
    <div className="full-kit" style={{ width: size }}>
      <Kit primary={kit.primary} secondary={kit.secondary} pattern={kit.pattern} size={size} />
      <svg width={size} height={size * 0.62} viewBox="0 0 100 62" aria-hidden>
        <path d="M24 0 H76 L80 30 H54 L50 14 L46 30 H20 Z" fill={kit.shorts} stroke="#0006" strokeWidth="1.5" strokeLinejoin="round" />
        <rect x="27" y="36" width="14" height="24" rx="3" fill={kit.socks} stroke="#0006" strokeWidth="1.5" />
        <rect x="59" y="36" width="14" height="24" rx="3" fill={kit.socks} stroke="#0006" strokeWidth="1.5" />
        <rect x="27" y="40" width="14" height="3" fill={kit.secondary} opacity="0.85" />
        <rect x="59" y="40" width="14" height="3" fill={kit.secondary} opacity="0.85" />
      </svg>
    </div>
  );
}

/**
 * Club info > Kit designer: colours and pattern of the home, away, third
 * and goalkeeper kits (shirt, shorts and socks). The home and away kits are
 * what the 2D match, the crest and the drawn kits use; the image studio
 * builds its kit pictures from all four.
 */
export default function KitDesigner({ onClose, onSaved }: { onClose: () => void; onSaved?: () => void }) {
  const [set, setSet] = useState<KitSet | null>(null);
  const [which, setWhich] = useState<keyof KitSet>("home");
  const [note, setNote] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    invoke<KitSet>("kits_view")
      .then(setSet)
      .catch((e) => setError(String(e)));
  }, []);

  if (!set) {
    return (
      <Modal onClose={onClose} size="wide">
        <h2>Kit designer</h2>
        {error ? <p className="negative">{error}</p> : <p className="muted">Loading…</p>}
      </Modal>
    );
  }
  const k = set[which];
  const edit = (patch: Partial<KitFull>) => setSet({ ...set, [which]: { ...k, ...patch, designed: true } });
  const colour = (label: string, field: "primary" | "secondary" | "shorts" | "socks", tip: string) => (
    <label className="field kit-colour" data-tip={tip}>
      <span>{label}</span>
      <span className="row tight">
        <input type="color" value={k[field]} onChange={(e) => edit({ [field]: e.target.value })} />
        <code className="small muted">{k[field]}</code>
      </span>
    </label>
  );
  const save = () => {
    setBusy(true);
    setError(null);
    invoke<string>("kits_save", { kits: set })
      .then((m) => {
        setNote(m);
        onSaved?.();
      })
      .catch((e) => setError(String(e)))
      .finally(() => setBusy(false));
  };

  return (
    <Modal onClose={onClose} size="wide" className="kit-designer">
      <h2>Kit designer</h2>
      <p className="muted small">
        Design each kit: the shirt's main and second colour and its pattern, then the shorts and socks. The home and away kits are worn in matches and
        coloured into the crest; the Image Studio paints your kit pictures from these, with your crest and sponsors' logos on them.
      </p>
      <div className="tabs">
        {WHICH.map(([w, label]) => (
          <button key={w} className={which === w ? "active" : ""} onClick={() => setWhich(w)}>
            {label}
            {!set[w].designed && <span className="muted small"> (not designed)</span>}
          </button>
        ))}
      </div>
      <div className="kit-designer-body">
        <div className="kit-designer-preview">
          <FullKit kit={k} size={150} />
        </div>
        <div className="kit-designer-controls">
          {colour("Shirt", "primary", "The shirt's main colour")}
          {colour("Shirt detail", "secondary", "The pattern, collar and trim colour")}
          <label className="field">
            <span>Pattern</span>
            <select value={k.pattern} onChange={(e) => edit({ pattern: e.target.value as KitPattern })}>
              {PATTERNS.map(([p, n]) => (
                <option key={p} value={p}>
                  {n}
                </option>
              ))}
            </select>
          </label>
          {colour("Shorts", "shorts", "Shorts colour")}
          {colour("Socks", "socks", "Socks colour (the band is the shirt detail colour)")}
          <div className="kit-designer-all">
            {WHICH.map(([w, label]) => (
              <button key={w} className={`kit-mini ${which === w ? "on" : ""}`} onClick={() => setWhich(w)} data-tip={label}>
                <FullKit kit={set[w]} size={44} />
              </button>
            ))}
          </div>
        </div>
      </div>
      {error && <p className="negative">{error}</p>}
      {note && <p className="positive small">{note}</p>}
      <div className="row end">
        <button onClick={save} disabled={busy}>
          {busy ? "Saving…" : "Save kits"}
        </button>
        <button className="secondary" onClick={onClose}>
          Close
        </button>
      </div>
    </Modal>
  );
}
