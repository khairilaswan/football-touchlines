import { useEffect, useMemo, useRef, useState } from "react";
import Crest from "../components/Crest";
import Face, {
  ATTIRES,
  BUILDS,
  FACIAL_HAIRS,
  HAIR_COLOURS,
  HAIR_STYLES,
  SKIN_TONES,
  type FaceAttire,
  type FaceFacialHair,
} from "../components/Face";
import type { ClubChoice } from "./types";
import {
  ADDRESS_SUGGESTIONS,
  ARCHETYPES,
  PEDIGREES,
  PILLAR_MAX,
  PILLAR_MIN,
  PILLARS_META,
  QUALIFICATIONS,
  adjustPillar,
  clampPillarsToBudget,
  deleteProfileRecord,
  distributePillars,
  listSavedProfiles,
  remainingPoints,
  renameProfileRecord,
  saveProfileRecord,
  suggestDnaForClub,
  totalPointBudget,
  type ArchetypeId,
  type ManagerAppearance,
  type ManagerGender,
  type ManagerialDna,
  type PedigreeId,
  type QualificationId,
  type SavedManagerProfile,
} from "./managerProfile";
import { EARLY_ACCESS_ROLES } from "./roleOptions";
import { calculateAge } from "./wizardLogic";

export type ManagerDraft = Omit<SavedManagerProfile, "id" | "label" | "updatedAt">;

const COUNTRIES = [
  "England", "Scotland", "Wales", "Northern Ireland", "Ireland", "France", "Germany", "Italy", "Spain", "Portugal",
  "Netherlands", "Belgium", "Denmark", "Norway", "Sweden", "Finland", "Poland", "Czechia", "Austria", "Switzerland",
  "Croatia", "Serbia", "Greece", "Turkey", "Ukraine", "United States", "Canada", "Mexico", "Brazil", "Argentina",
  "Uruguay", "Colombia", "Chile", "Nigeria", "Ghana", "Senegal", "Ivory Coast", "Cameroon", "Morocco", "Egypt",
  "South Africa", "Japan", "South Korea", "China", "India", "Malaysia", "Indonesia", "Australia", "New Zealand",
];

const UPCOMING_EXTRA_ROLES = [
  "Director of football",
  "First-team coach",
  "Chief scout",
  "Head physio",
  "Performance analyst",
  "Footballer",
  "Agent",
  "Journalist",
];

const HAIR_COLOUR_ENTRIES = Object.entries(HAIR_COLOURS);

function shuffleAppearance(prev: ManagerAppearance): ManagerAppearance {
  const hairKeys = Object.keys(HAIR_COLOURS);
  const facialKeys = FACIAL_HAIRS.map((f) => f.key);
  return {
    ...prev,
    skin_tone: 1 + Math.floor(Math.random() * 6),
    hair_style: HAIR_STYLES[Math.floor(Math.random() * HAIR_STYLES.length)],
    hair_colour: hairKeys[Math.floor(Math.random() * hairKeys.length)],
    build: BUILDS[Math.floor(Math.random() * BUILDS.length)],
    facial_hair: facialKeys[Math.floor(Math.random() * facialKeys.length)],
    face_seed: Math.floor(Math.random() * 1e9),
    photo_data_url: null,
  };
}

/** Downscale and center-crop an uploaded image to a compact portrait data URL for localStorage. */
function compressPortraitFile(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onerror = () => reject(new Error("Could not read image file."));
    reader.onload = () => {
      const img = new Image();
      img.onerror = () => reject(new Error("Unsupported image format."));
      img.onload = () => {
        const targetW = 240;
        const targetH = 288;
        const canvas = document.createElement("canvas");
        canvas.width = targetW;
        canvas.height = targetH;
        const ctx = canvas.getContext("2d");
        if (!ctx) {
          reject(new Error("Canvas unavailable."));
          return;
        }
        const srcRatio = img.width / img.height;
        const dstRatio = targetW / targetH;
        let sx = 0;
        let sy = 0;
        let sw = img.width;
        let sh = img.height;
        if (srcRatio > dstRatio) {
          sw = img.height * dstRatio;
          sx = (img.width - sw) / 2;
        } else {
          sh = img.width / dstRatio;
          sy = Math.max(0, (img.height - sh) * 0.25);
        }
        ctx.drawImage(img, sx, sy, sw, sh, 0, 0, targetW, targetH);
        resolve(canvas.toDataURL("image/jpeg", 0.82));
      };
      img.src = String(reader.result);
    };
    reader.readAsDataURL(file);
  });
}

export default function ProfileStep({
  draft,
  onChange,
  clubs,
  chosenClub,
  seasonStart,
}: {
  draft: ManagerDraft;
  onChange: (next: ManagerDraft) => void;
  clubs: ClubChoice[];
  chosenClub: ClubChoice | null;
  seasonStart: string | null;
}) {
  const [savedProfiles, setSavedProfiles] = useState<SavedManagerProfile[]>(() => listSavedProfiles());
  const [selectedProfileId, setSelectedProfileId] = useState<string>("");
  const [renaming, setRenaming] = useState(false);
  const [renameText, setRenameText] = useState("");
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [statusNote, setStatusNote] = useState<string | null>(null);

  const [photoTab, setPhotoTab] = useState<"avatar" | "photo">(() =>
    draft.appearance.photo_data_url ? "photo" : "avatar",
  );
  const [photoError, setPhotoError] = useState<string | null>(null);
  const [favQuery, setFavQuery] = useState("");
  const [matchClubDna, setMatchClubDna] = useState(false);
  const [rolesOpen, setRolesOpen] = useState(false);

  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const rolesWrapRef = useRef<HTMLDivElement | null>(null);

  // Close upcoming roles popover on click outside or Escape
  useEffect(() => {
    if (!rolesOpen) return;
    const onDocClick = (e: MouseEvent) => {
      if (rolesWrapRef.current && !rolesWrapRef.current.contains(e.target as Node)) {
        setRolesOpen(false);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setRolesOpen(false);
    };
    document.addEventListener("mousedown", onDocClick);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDocClick);
      document.removeEventListener("keydown", onKey);
    };
  }, [rolesOpen]);

  // Clear transient profile status message
  useEffect(() => {
    if (!statusNote) return;
    const t = window.setTimeout(() => setStatusNote(null), 2600);
    return () => window.clearTimeout(t);
  }, [statusNote]);

  const managerAge = calculateAge(draft.birth_date, seasonStart);
  const budget = totalPointBudget(draft.dna.qualification, draft.dna.pedigree);
  const left = remainingPoints(draft.dna);

  const favClub = useMemo(
    () => (draft.favourite_club_id !== null ? clubs.find((c) => c.id === draft.favourite_club_id) ?? null : null),
    [clubs, draft.favourite_club_id],
  );

  const filteredFavClubs = useMemo(() => {
    const q = favQuery.trim().toLowerCase();
    const list = q
      ? clubs.filter(
          (c) =>
            c.name.toLowerCase().includes(q) ||
            c.competition.toLowerCase().includes(q) ||
            c.nation_name.toLowerCase().includes(q),
        )
      : clubs;
    return [...list].sort((a, b) => a.name.localeCompare(b.name));
  }, [clubs, favQuery]);

  const addressChips = useMemo(() => {
    const base: string[] = [...ADDRESS_SUGGESTIONS];
    const last = draft.last_name.trim();
    if (last) {
      const honorific = draft.gender === "female" ? `Ms. ${last}` : `Mr. ${last}`;
      base.push(honorific);
    }
    return base;
  }, [draft.last_name, draft.gender]);

  const patchAppearance = (patch: Partial<ManagerAppearance>) =>
    onChange({ ...draft, appearance: { ...draft.appearance, ...patch } });

  const patchDna = (nextDna: ManagerialDna) => onChange({ ...draft, dna: nextDna });

  const updateTier = (qualification: QualificationId, pedigree: PedigreeId) => {
    const newBudget = totalPointBudget(qualification, pedigree);
    const nextPillars =
      draft.dna.archetype === "custom"
        ? clampPillarsToBudget(draft.dna.pillars, newBudget)
        : distributePillars(qualification, pedigree, draft.dna.archetype);
    patchDna({
      ...draft.dna,
      qualification,
      pedigree,
      pillars: nextPillars,
    });
  };

  const handleToggleMatchClub = (checked: boolean) => {
    setMatchClubDna(checked);
    if (checked && chosenClub) {
      const suggested = suggestDnaForClub(chosenClub.reputation);
      updateTier(suggested.qualification, suggested.pedigree);
    }
  };

  const applyArchetype = (archetype: Exclude<ArchetypeId, "custom">) => {
    patchDna({
      ...draft.dna,
      archetype,
      pillars: distributePillars(draft.dna.qualification, draft.dna.pedigree, archetype),
    });
  };

  /* ===== Saved Profile CRUD ===== */
  const handleLoadProfile = (id: string) => {
    setSelectedProfileId(id);
    setRenaming(false);
    setConfirmDelete(false);
    if (!id) return;
    const found = savedProfiles.find((p) => p.id === id);
    if (!found) return;
    const { id: _id, label: _label, updatedAt: _u, ...loaded } = found;
    onChange(loaded);
    setPhotoTab(loaded.appearance.photo_data_url ? "photo" : "avatar");
    setMatchClubDna(false);
    setStatusNote(`Loaded "${found.label}"`);
  };

  const handleSaveProfile = (asNew: boolean) => {
    const existing = !asNew && selectedProfileId ? savedProfiles.find((p) => p.id === selectedProfileId) : null;
    const fallbackLabel = `${draft.first_name} ${draft.last_name}`.trim() || "Manager Profile";
    const { saved, list } = saveProfileRecord({
      ...draft,
      id: existing ? existing.id : undefined,
      label: existing ? existing.label : fallbackLabel,
    });
    setSavedProfiles(list);
    setSelectedProfileId(saved.id);
    setRenaming(false);
    setConfirmDelete(false);
    setStatusNote(existing ? `Updated "${saved.label}"` : `Saved "${saved.label}"`);
  };

  const handleStartRename = () => {
    const current = savedProfiles.find((p) => p.id === selectedProfileId);
    if (!current) return;
    setRenameText(current.label);
    setRenaming(true);
    setConfirmDelete(false);
  };

  const handleCommitRename = () => {
    if (!selectedProfileId || !renameText.trim()) {
      setRenaming(false);
      return;
    }
    const next = renameProfileRecord(selectedProfileId, renameText.trim());
    setSavedProfiles(next);
    setRenaming(false);
    setStatusNote(`Renamed to "${renameText.trim()}"`);
  };

  const handleDeleteProfile = () => {
    if (!selectedProfileId) return;
    const target = savedProfiles.find((p) => p.id === selectedProfileId);
    const next = deleteProfileRecord(selectedProfileId);
    setSavedProfiles(next);
    setSelectedProfileId("");
    setConfirmDelete(false);
    setRenaming(false);
    setStatusNote(target ? `Deleted "${target.label}"` : "Profile deleted");
  };

  const handlePhotoUpload = async (file: File | undefined) => {
    if (!file) return;
    setPhotoError(null);
    try {
      const dataUrl = await compressPortraitFile(file);
      patchAppearance({ photo_data_url: dataUrl });
      setPhotoTab("photo");
    } catch (e) {
      setPhotoError(String(e));
    }
  };

  return (
    <div className="wizard-section profile-onepage">
      {/* Slim top utility bar: Saved Profiles CRUD + Compact Early Access Role popover */}
      <div className="profile-topbar">
        <div className="profile-saved-controls">
          <label className="sr-only" htmlFor="saved-profile-select">
            Saved manager profiles
          </label>
          <select
            id="saved-profile-select"
            className="saved-profile-select"
            value={selectedProfileId}
            onChange={(e) => handleLoadProfile(e.target.value)}
            aria-label="Saved manager profiles"
          >
            <option value="">
              {savedProfiles.length > 0 ? `Saved profiles (${savedProfiles.length})` : "No saved profiles yet"}
            </option>
            {savedProfiles.map((p) => (
              <option key={p.id} value={p.id}>
                {p.label}
              </option>
            ))}
          </select>

          {renaming ? (
            <div className="profile-inline-edit">
              <input
                type="text"
                maxLength={40}
                value={renameText}
                aria-label="Profile name"
                onChange={(e) => setRenameText(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") handleCommitRename();
                  if (e.key === "Escape") setRenaming(false);
                }}
              />
              <button type="button" className="small" onClick={handleCommitRename}>
                Apply
              </button>
              <button type="button" className="secondary small" onClick={() => setRenaming(false)}>
                Cancel
              </button>
            </div>
          ) : confirmDelete ? (
            <div className="profile-inline-edit">
              <span className="small muted">Delete profile?</span>
              <button type="button" className="small danger-btn" onClick={handleDeleteProfile}>
                Delete
              </button>
              <button type="button" className="secondary small" onClick={() => setConfirmDelete(false)}>
                Cancel
              </button>
            </div>
          ) : (
            <div className="profile-crud-btns">
              <button type="button" className="secondary small" onClick={() => handleSaveProfile(false)}>
                {selectedProfileId ? "Update" : "Save profile"}
              </button>
              {selectedProfileId && (
                <>
                  <button type="button" className="secondary small" onClick={() => handleSaveProfile(true)}>
                    Save new
                  </button>
                  <button type="button" className="secondary small" onClick={handleStartRename}>
                    Rename
                  </button>
                  <button type="button" className="secondary small" onClick={() => setConfirmDelete(true)}>
                    Delete
                  </button>
                </>
              )}
            </div>
          )}

          {statusNote && (
            <span className="profile-status-note small muted" role="status">
              {statusNote}
            </span>
          )}
        </div>

        <div className="profile-role-strip" ref={rolesWrapRef}>
          <span className="small muted">
            Role: <strong className="role-strip-strong">First-Team Manager</strong> · Early Access
          </span>
          <button
            type="button"
            className="secondary small"
            aria-expanded={rolesOpen}
            onClick={() => setRolesOpen((v) => !v)}
          >
            Upcoming roles
          </button>

          {rolesOpen && (
            <div className="roles-popover" role="dialog" aria-label="Club roles and Early Access availability">
              <div className="roles-popover-head">
                <strong>Club roles · Early Access</strong>
                <button type="button" className="secondary small" onClick={() => setRolesOpen(false)}>
                  Close
                </button>
              </div>
              <p className="small muted">
                Only First-Team Manager is playable during Early Access. Owner and additional roles unlock in future updates.
              </p>
              <div className="roles-popover-list">
                {EARLY_ACCESS_ROLES.map((r) => (
                  <div key={r.key} className={`roles-popover-item ${r.available ? "is-active" : "is-locked"}`}>
                    <div>
                      <strong>{r.title}</strong>
                      <span className="small muted">{r.body}</span>
                    </div>
                    <span className="roles-popover-status">{r.available ? "Selected" : "Coming soon"}</span>
                  </div>
                ))}
              </div>
              <div className="roles-popover-soon small muted">
                Also planned: {UPCOMING_EXTRA_ROLES.join(" · ")}
              </div>
            </div>
          )}
        </div>
      </div>

      {/* 3-Column Manager Accreditation Desk (Zero Scroll on Desktop) */}
      <div className="profile-deck">
        {/* Column 1: Appearance Studio */}
        <section className="profile-card appearance-col" aria-label="Manager appearance">
          <div className="profile-card-head">
            <h3>Appearance</h3>
            <div className="world-source-seg compact-seg" role="group" aria-label="Portrait mode">
              <button
                type="button"
                className={`seg-btn ${photoTab === "avatar" ? "is-active" : ""}`}
                aria-pressed={photoTab === "avatar"}
                onClick={() => setPhotoTab("avatar")}
              >
                Avatar
              </button>
              <button
                type="button"
                className={`seg-btn ${photoTab === "photo" ? "is-active" : ""}`}
                aria-pressed={photoTab === "photo"}
                onClick={() => setPhotoTab("photo")}
              >
                Photo
              </button>
            </div>
          </div>

          <div className="avatar-stage compact">
            <Face
              look={{
                skin_tone: draft.appearance.skin_tone,
                hair_style: draft.appearance.hair_style,
                hair_colour: draft.appearance.hair_colour,
                build: draft.appearance.build,
                facial_hair: draft.appearance.facial_hair,
                attire: draft.appearance.attire,
                glasses: draft.appearance.glasses,
                face_seed: draft.appearance.face_seed,
              }}
              portrait={photoTab === "photo" ? draft.appearance.photo_data_url : null}
              size={94}
              shirt={chosenClub?.kit.primary}
              collar={chosenClub?.kit.secondary}
              title="Manager portrait preview"
            />
          </div>

          {photoTab === "avatar" ? (
            <div className="appearance-controls">
              <div className="appearance-row-head">
                <span className="field-label">Skin tone</span>
                <button
                  type="button"
                  className="secondary small compact-btn"
                  onClick={() => onChange({ ...draft, appearance: shuffleAppearance(draft.appearance) })}
                >
                  Shuffle
                </button>
              </div>
              <div className="swatch-row" role="group" aria-label="Skin tone">
                {SKIN_TONES.map((hex, idx) => {
                  const tone = idx + 1;
                  const active = draft.appearance.skin_tone === tone;
                  return (
                    <button
                      key={hex}
                      type="button"
                      className={`swatch-btn ${active ? "is-active" : ""}`}
                      style={{ backgroundColor: hex }}
                      aria-label={`Skin tone ${tone}`}
                      aria-pressed={active}
                      onClick={() => patchAppearance({ skin_tone: tone, photo_data_url: null })}
                    />
                  );
                })}
              </div>

              <label className="field compact-field">
                <span>Hair style</span>
                <select
                  value={draft.appearance.hair_style}
                  onChange={(e) => patchAppearance({ hair_style: e.target.value, photo_data_url: null })}
                >
                  {HAIR_STYLES.map((h) => (
                    <option key={h} value={h}>
                      {h}
                    </option>
                  ))}
                </select>
              </label>

              <div className="field compact-field">
                <div className="appearance-row-head">
                  <span className="field-label">Hair colour</span>
                  <span className="small muted">{draft.appearance.hair_colour}</span>
                </div>
                <div className="swatch-row hair-swatches" role="group" aria-label="Hair colour">
                  {HAIR_COLOUR_ENTRIES.map(([name, hex]) => {
                    const active = draft.appearance.hair_colour === name;
                    return (
                      <button
                        key={name}
                        type="button"
                        className={`swatch-btn swatch-sm ${active ? "is-active" : ""}`}
                        style={{ backgroundColor: hex }}
                        title={name}
                        aria-label={name}
                        aria-pressed={active}
                        onClick={() => patchAppearance({ hair_colour: name, photo_data_url: null })}
                      />
                    );
                  })}
                </div>
              </div>

              <label className="field compact-field">
                <span>Facial hair</span>
                <select
                  value={draft.appearance.facial_hair}
                  onChange={(e) =>
                    patchAppearance({ facial_hair: e.target.value as FaceFacialHair, photo_data_url: null })
                  }
                >
                  {FACIAL_HAIRS.map((fh) => (
                    <option key={fh.key} value={fh.key}>
                      {fh.label}
                    </option>
                  ))}
                </select>
              </label>

              <div className="compact-two-col">
                <label className="field compact-field">
                  <span>Build</span>
                  <select
                    value={draft.appearance.build}
                    onChange={(e) => patchAppearance({ build: e.target.value, photo_data_url: null })}
                  >
                    {BUILDS.map((b) => (
                      <option key={b} value={b}>
                        {b[0].toUpperCase() + b.slice(1)}
                      </option>
                    ))}
                  </select>
                </label>

                <label className="field compact-field">
                  <span>Attire</span>
                  <select
                    value={draft.appearance.attire}
                    onChange={(e) => patchAppearance({ attire: e.target.value as FaceAttire, photo_data_url: null })}
                  >
                    {ATTIRES.map((a) => (
                      <option key={a.key} value={a.key}>
                        {a.label}
                      </option>
                    ))}
                  </select>
                </label>
              </div>

              <label className="check compact-check">
                <input
                  type="checkbox"
                  checked={draft.appearance.glasses}
                  onChange={(e) => patchAppearance({ glasses: e.target.checked, photo_data_url: null })}
                />
                <span className="small">Wear glasses</span>
              </label>
            </div>
          ) : (
            <div className="photo-upload-box">
              <input
                ref={fileInputRef}
                type="file"
                accept="image/png,image/jpeg,image/webp"
                hidden
                onChange={(e) => {
                  void handlePhotoUpload(e.target.files?.[0]);
                  e.target.value = "";
                }}
              />
              <p className="small muted">
                Upload a custom manager portrait from your computer. It is cropped cleanly and saved locally with your profile.
              </p>
              <button type="button" className="small" onClick={() => fileInputRef.current?.click()}>
                {draft.appearance.photo_data_url ? "Replace photo…" : "Upload photo…"}
              </button>
              {draft.appearance.photo_data_url && (
                <button
                  type="button"
                  className="secondary small"
                  onClick={() => {
                    patchAppearance({ photo_data_url: null });
                    setPhotoTab("avatar");
                  }}
                >
                  Remove photo &amp; use avatar
                </button>
              )}
              {photoError && <p className="error small">{photoError}</p>}
            </div>
          )}
        </section>

        {/* Column 2: Personal Identity */}
        <section className="profile-card identity-col" aria-label="Personal identity">
          <div className="profile-card-head">
            <h3>Personal Identity</h3>
            {managerAge !== null && <span className="small muted num">Age {managerAge} at kick-off</span>}
          </div>

          <div className="compact-two-col">
            <label className="field compact-field">
              <span>First name</span>
              <input
                autoFocus
                maxLength={40}
                placeholder="e.g. Alex"
                value={draft.first_name}
                onChange={(e) => onChange({ ...draft, first_name: e.target.value })}
              />
            </label>
            <label className="field compact-field">
              <span>Last name</span>
              <input
                maxLength={40}
                placeholder="e.g. Morgan"
                value={draft.last_name}
                onChange={(e) => onChange({ ...draft, last_name: e.target.value })}
              />
            </label>
          </div>

          <div className="field compact-field">
            <label htmlFor="manager-address-as">
              <span>Address me as</span>
            </label>
            <input
              id="manager-address-as"
              maxLength={30}
              placeholder="How players, staff and press address you (e.g. Boss, Gaffer)"
              value={draft.address_as}
              onChange={(e) => onChange({ ...draft, address_as: e.target.value })}
            />
            <div className="address-chips" role="group" aria-label="Suggested forms of address">
              {addressChips.map((chip) => (
                <button
                  key={chip}
                  type="button"
                  className={`address-chip ${draft.address_as === chip ? "is-active" : ""}`}
                  onClick={() => onChange({ ...draft, address_as: chip })}
                >
                  {chip}
                </button>
              ))}
            </div>
          </div>

          <div className="compact-two-col">
            <label className="field compact-field">
              <span>Date of birth</span>
              <input
                type="date"
                value={draft.birth_date}
                onChange={(e) => onChange({ ...draft, birth_date: e.target.value })}
              />
            </label>

            <div className="field compact-field">
              <span className="field-label">Gender</span>
              <div className="gender-toggle" role="group" aria-label="Gender">
                {(
                  [
                    ["male", "Male"],
                    ["female", "Female"],
                  ] as [ManagerGender, string][]
                ).map(([key, label]) => (
                  <button
                    key={key}
                    type="button"
                    className={`seg-btn ${draft.gender === key ? "is-active" : ""}`}
                    aria-pressed={draft.gender === key}
                    onClick={() => onChange({ ...draft, gender: key })}
                  >
                    {label}
                  </button>
                ))}
              </div>
            </div>
          </div>

          <div className="compact-two-col">
            <label className="field compact-field">
              <span>Birth city or town</span>
              <input
                maxLength={60}
                placeholder="e.g. Leeds"
                value={draft.birth_city}
                onChange={(e) => onChange({ ...draft, birth_city: e.target.value })}
              />
            </label>
            <label className="field compact-field">
              <span>Birth country</span>
              <input
                list="intro-countries"
                maxLength={60}
                value={draft.birth_country}
                onChange={(e) => onChange({ ...draft, birth_country: e.target.value })}
              />
            </label>
          </div>

          <label className="field compact-field">
            <span>Nationality</span>
            <input
              list="intro-countries"
              maxLength={60}
              placeholder={draft.birth_country || "Same as birth country"}
              value={draft.nationality}
              onChange={(e) => onChange({ ...draft, nationality: e.target.value })}
            />
          </label>

          <datalist id="intro-countries">
            {COUNTRIES.map((c) => (
              <option key={c} value={c} />
            ))}
          </datalist>

          <div className="fav-team-block">
            <div className="appearance-row-head">
              <span className="field-label">Favourite team</span>
              {favClub && (
                <span className="fav-club-preview small">
                  <Crest
                    seed={favClub.kit.crest}
                    primary={favClub.kit.primary}
                    secondary={favClub.kit.secondary}
                    code={favClub.kit.code}
                    size={18}
                  />
                  <strong>{favClub.name}</strong>
                </span>
              )}
            </div>
            <div className="fav-team-inputs">
              <input
                type="search"
                aria-label="Filter favourite teams"
                placeholder="Filter clubs…"
                value={favQuery}
                onChange={(e) => setFavQuery(e.target.value)}
              />
              <select
                aria-label="Select favourite team"
                value={draft.favourite_club_id ?? ""}
                onChange={(e) => {
                  const val = e.target.value;
                  if (!val) {
                    onChange({ ...draft, favourite_club_id: null, favourite_club_name: "" });
                  } else {
                    const id = Number(val);
                    const picked = clubs.find((c) => c.id === id);
                    onChange({
                      ...draft,
                      favourite_club_id: id,
                      favourite_club_name: picked?.name ?? "",
                    });
                  }
                }}
              >
                <option value="">None</option>
                {filteredFavClubs.map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.name} ({c.competition})
                  </option>
                ))}
              </select>
            </div>
          </div>
        </section>

        {/* Column 3: Managerial DNA (Original 6 Core Pillars + Qualification & Pedigree) */}
        <section className="profile-card dna-col" aria-label="Managerial DNA">
          <div className="profile-card-head">
            <h3>Managerial DNA</h3>
            {chosenClub && (
              <label className="check compact-check">
                <input
                  type="checkbox"
                  checked={matchClubDna}
                  onChange={(e) => handleToggleMatchClub(e.target.checked)}
                />
                <span className="small muted">Match {chosenClub.name}</span>
              </label>
            )}
          </div>

          <div className="compact-two-col">
            <label className="field compact-field">
              <span>Qualification</span>
              <select
                value={draft.dna.qualification}
                onChange={(e) => {
                  setMatchClubDna(false);
                  updateTier(e.target.value as QualificationId, draft.dna.pedigree);
                }}
              >
                {QUALIFICATIONS.map((q) => (
                  <option key={q.id} value={q.id}>
                    {q.label}
                  </option>
                ))}
              </select>
            </label>

            <label className="field compact-field">
              <span>Playing pedigree</span>
              <select
                value={draft.dna.pedigree}
                onChange={(e) => {
                  setMatchClubDna(false);
                  updateTier(draft.dna.qualification, e.target.value as PedigreeId);
                }}
              >
                {PEDIGREES.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.label}
                  </option>
                ))}
              </select>
            </label>
          </div>

          <div className="field compact-field">
            <div className="appearance-row-head">
              <span className="field-label">Style archetype</span>
              <span className="small muted">
                {draft.dna.archetype === "custom" ? "Custom balance" : "Quick preset"}
              </span>
            </div>
            <div className="archetype-grid" role="group" aria-label="Coaching archetype">
              {ARCHETYPES.map((a) => (
                <button
                  key={a.id}
                  type="button"
                  className={`archetype-btn ${draft.dna.archetype === a.id ? "is-active" : ""}`}
                  aria-pressed={draft.dna.archetype === a.id}
                  onClick={() => applyArchetype(a.id)}
                >
                  {a.label}
                </button>
              ))}
            </div>
          </div>

          <div className="pillars-list" role="group" aria-label="6 Core Managerial Pillars">
            {PILLARS_META.map((p) => {
              const val = draft.dna.pillars[p.key];
              const pct = (val / PILLAR_MAX) * 100;
              return (
                <div key={p.key} className="pillar-row" title={p.hint}>
                  <div className="pillar-head">
                    <span className="pillar-label">{p.label}</span>
                    <strong className="pillar-val num">{val}</strong>
                  </div>
                  <div className="pillar-controls">
                    <button
                      type="button"
                      className="pillar-step-btn"
                      aria-label={`Decrease ${p.label}`}
                      disabled={val <= PILLAR_MIN}
                      onClick={() => patchDna(adjustPillar(draft.dna, p.key, -1))}
                    >
                      −
                    </button>
                    <div className="pillar-track" aria-hidden="true">
                      <span
                        className={`pillar-fill is-${p.group}`}
                        style={{ width: `${pct}%` }}
                      />
                    </div>
                    <button
                      type="button"
                      className="pillar-step-btn"
                      aria-label={`Increase ${p.label}`}
                      disabled={val >= PILLAR_MAX || left <= 0}
                      onClick={() => patchDna(adjustPillar(draft.dna, p.key, 1))}
                    >
                      +
                    </button>
                  </div>
                </div>
              );
            })}
          </div>

          <div className="dna-footer">
            <span className="small muted num">
              Points remaining: <strong className={left > 0 ? "accent-text" : ""}>{left}</strong> / {budget}
            </span>
            <button
              type="button"
              className="secondary small compact-btn"
              onClick={() =>
                applyArchetype(draft.dna.archetype === "custom" ? "balanced" : draft.dna.archetype)
              }
            >
              Reset
            </button>
          </div>
        </section>
      </div>
    </div>
  );
}
