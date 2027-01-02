import { useEffect, useState } from "react";
import Crest from "../components/Crest";
import Kit from "../components/Kit";
import ClubIdentity from "../studio/ClubIdentity";
import KitEditor from "../studio/kits/KitEditor";
import { useStudioArt } from "../studio/art";
import { ClubLink, PlayerLink } from "../ui/GameNav";
import { EntityLink } from "../ui/EntityCard";
import type { Tab } from "../screens/career/CareerScreen";
import { facilitiesApi } from "./api";
import type { ClubInfo } from "./types";
import "./facilities.css";

const SURFACE: Record<string, string> = { grass: "Grass", hybrid: "Hybrid grass", artificial: "Artificial" };

function Fact({ label, children, tip }: { label: string; children: React.ReactNode; tip?: string }) {
  return (
    <div className="fac-fact" data-tip={tip}>
      <span className="muted small">{label}</span>
      <span>{children}</span>
    </div>
  );
}

const n = (v: number) => v.toLocaleString("en-GB");

/** Club > Info: the club's fact sheet. */
export default function InfoPanel({ refresh, onTab }: { refresh: number; onTab: (t: Tab) => void }) {
  const [info, setInfo] = useState<ClubInfo | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [designing, setDesigning] = useState(false);
  const [tick, setTick] = useState(0);
  const stadiumArt = useStudioArt(info ? { kind: "club", id: info.id } : null, "stadium", true);

  useEffect(() => {
    facilitiesApi
      .info()
      .then(setInfo)
      .catch((e) => setError(String(e)));
  }, [refresh, tick]);

  if (error) return <p className="error">{error}</p>;
  if (!info) return <p className="muted">Loading…</p>;
  const s = info.stadium;

  return (
    <div className="fac-info">
      <section
        className={`card fac-info-head ${stadiumArt ? "profile-head with-banner" : ""}`}
        style={stadiumArt ? { backgroundImage: `linear-gradient(90deg, rgba(8,12,20,0.9) 35%, rgba(8,12,20,0.25)), url(${stadiumArt.url})`, backgroundPosition: `${stadiumArt.focus[0]}% ${stadiumArt.focus[1]}%` } : undefined}
      >
        <Crest club={info.id} seed={info.kit.crest} primary={info.kit.primary} secondary={info.kit.secondary} code={info.kit.code} size={72} title={`${info.name} crest`} />
        <div>
          <h2>{info.name}</h2>
          <p className="muted">
            “{info.nickname}” · {info.short_name} ({info.code}) · founded {info.founded}, {info.age_years} years ago
          </p>
          <p className="muted small">
            {info.competition} (tier {info.tier}) · {info.town}, {info.region}, {info.country}
          </p>
        </div>
        <div className="fac-kits">
          <span data-tip="Home kit">
            <Kit primary={info.kit.primary} secondary={info.kit.secondary} pattern={info.kit.pattern} details={info.kit.details} size={40} />
          </span>
          <span data-tip="Away kit">
            <Kit primary={info.away_kit.primary} secondary={info.away_kit.secondary} pattern={info.away_kit.pattern} details={info.away_kit.details} size={40} />
          </span>
          <button className="secondary small" onClick={() => setDesigning(true)} data-tip="Design the home, away, third and goalkeeper kits on a player in 3D">
            Kit editor
          </button>
        </div>
        {designing && <KitEditor onClose={() => setDesigning(false)} onSaved={() => setTick((t) => t + 1)} />}
      </section>

      <ClubIdentity clubId={info.id} />

      <div className="fac-info-grid">
        <section className="card">
          <h3>The club</h3>
          <Fact label="Full name">{info.name}</Fact>
          <Fact label="Nickname">{info.nickname}</Fact>
          <Fact label="Founded">{info.founded}</Fact>
          <Fact label="Colours">
            <span className="fac-colours">
              {info.colours.map((c) => (
                <i key={c} style={{ background: c }} data-tip={c} />
              ))}
            </span>
          </Fact>
          <Fact label="League">{info.competition}</Fact>
          <Fact label="Reputation" tip="0 to 100">
            {info.reputation}
          </Fact>
          <Fact label="Fan base" tip="People who follow the club">
            {n(info.fan_base)}
          </Fact>
          <Fact label="Seasons in this career">{info.seasons_in_career}</Fact>
          <Fact label="Trophies in this career">{info.trophies}</Fact>
        </section>

        <section className="card">
          <h3>Location</h3>
          <Fact label="Town">{info.town}</Fact>
          <Fact label="Region">{info.region}</Fact>
          <Fact label="Country">{info.country}</Fact>
          {info.population_k !== null && <Fact label="Town population">{n(info.population_k * 1000)}</Fact>}
          <Fact label="Training ground">{info.training_ground}</Fact>
          {info.rivals.length > 0 && (
            <Fact label="Rivals">
              {info.rivals.map(([id, name], i) => (
                <span key={id}>
                  {i > 0 && ", "}
                  <ClubLink id={id} name={name} />
                </span>
              ))}
            </Fact>
          )}
        </section>

        <section className="card">
          <h3>Stadium</h3>
          {s ? (
            <>
              <Fact label="Name">{s.name}</Fact>
              <Fact label="Capacity">{n(s.capacity)}</Fact>
              <Fact label="Opened">{s.opened}</Fact>
              <Fact label="Pitch">
                {s.pitch_length_m} × {s.pitch_width_m} m, {SURFACE[s.surface] ?? s.surface}
              </Fact>
              <Fact label="Covered seats">{s.covered_pct}%</Fact>
              <Fact label="Home crowds this season" tip="League and cup home games played so far">
                {info.attendance.home_games === 0
                  ? "No home games yet"
                  : `${n(info.attendance.average)} average (${info.attendance.fill_pct}% full), best ${n(info.attendance.best)}`}
              </Fact>
            </>
          ) : (
            <p className="muted">No stadium on record.</p>
          )}
        </section>

        <section className="card">
          <h3>Key people</h3>
          {info.people.map((p) => (
            <Fact key={`${p.role}-${p.id}`} label={p.role}>
              {p.link === "player" ? (
                <PlayerLink id={p.id} name={p.name} />
              ) : p.link === "staff" || (p.link === "owner" && !p.name.endsWith("(you)")) ? (
                <EntityLink kind={p.link} id={p.id}>
                  {p.name}
                </EntityLink>
              ) : (
                p.name
              )}
            </Fact>
          ))}
        </section>

        {["Club", "Heritage", "Rivalries", "Supporters", "Operations", "Money owed", "Finance history", "Stadium", "Records", "Hall of fame"].map((g) => {
          const rows = (info.details ?? []).filter((f) => f.group === g);
          if (rows.length === 0) return null;
          return (
            <section className="card" key={g}>
              <h3>{g === "Stadium" ? "Stadium details" : g}</h3>
              {rows.map((f) => (
                <Fact key={f.label} label={f.label}>
                  {f.value}
                </Fact>
              ))}
            </section>
          );
        })}

        <section className="card fac-info-wide">
          <div className="row between">
            <h3>Facilities</h3>
            <button className="link small" onClick={() => onTab("facilities")}>
              Open Facilities
            </button>
          </div>
          <div className="fac-chips">
            {info.facilities.map(([name, level, cond]) => (
              <span key={name} className="fac-chip" data-tip={`${level}, ${cond.toLowerCase()} condition`}>
                <strong>{name}</strong> <span className="muted small">{level}</span>
              </span>
            ))}
          </div>
        </section>
      </div>
    </div>
  );
}
