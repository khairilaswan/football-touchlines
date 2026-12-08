import Crest from "../../components/Crest";
import type { Id } from "../../types";
import "./processing-calendar.css";

export interface CalendarSessionBlock {
  label: string;
  tone: string;
}

export interface CalendarMatchTile {
  opponent: string;
  competition: string;
  venue: string;
  opp_id: Id;
  opp_primary: string;
  opp_secondary: string;
  opp_crest: number;
  opp_code: string;
}

export interface CalendarNewsCard {
  headline: string;
  tag: string;
}

export interface CalendarDayView {
  date: string;
  day_num: number;
  weekday: string;
  month_year: string;
  is_today: boolean;
  is_past: boolean;
  sessions: CalendarSessionBlock[];
  first_team_match: CalendarMatchTile | null;
  notes: string[];
  world_news: CalendarNewsCard | null;
}

export interface CalendarNextMatch {
  when_label: string;
  competition: string;
  home_id: Id;
  away_id: Id;
  home_name: string;
  away_name: string;
  home_primary: string;
  home_secondary: string;
  home_crest: number;
  home_code: string;
  away_primary: string;
  away_secondary: string;
  away_crest: number;
  away_code: string;
}

export interface ProcessingCalendarView {
  today: string;
  next_match: CalendarNextMatch | null;
  days: CalendarDayView[];
  stat_fact: string;
  hint: string;
}

export default function ProcessingCalendarOverlay({
  data,
  label,
  onBrowse,
}: {
  data: ProcessingCalendarView | null;
  label: string;
  onBrowse: () => void;
}) {
  return (
    <div className="pcal-backdrop" role="status" aria-live="polite" aria-label={label}>
      <div className="pcal-shell">
        {/* TOP HEADER: NEXT MATCH BANNER (FM SLIDE 10) */}
        <header className="pcal-head">
          {data?.next_match ? (
            <div className="pcal-next-match">
              <span className="pcal-when">{data.next_match.when_label}</span>
              <div className="pcal-crests">
                <Crest
                  club={data.next_match.home_id}
                  seed={data.next_match.home_crest}
                  primary={data.next_match.home_primary}
                  secondary={data.next_match.home_secondary}
                  code={data.next_match.home_code}
                  size={34}
                />
                <span className="muted small">vs</span>
                <Crest
                  club={data.next_match.away_id}
                  seed={data.next_match.away_crest}
                  primary={data.next_match.away_primary}
                  secondary={data.next_match.away_secondary}
                  code={data.next_match.away_code}
                  size={34}
                />
              </div>
              <div className="pcal-match-titles">
                <strong>
                  {data.next_match.home_name} v {data.next_match.away_name}
                </strong>
                <span className="muted small">{data.next_match.competition}</span>
              </div>
            </div>
          ) : (
            <div className="pcal-next-match">
              <span className="pcal-when">{label}</span>
            </div>
          )}
          <div className="pcal-status-pill">
            <span className="pcal-spinner" aria-hidden />
            <span>{label}</span>
          </div>
        </header>

        {/* MIDDLE: 7-DAY HORIZONTAL CALENDAR STRIP */}
        <div className="pcal-grid">
          {(data?.days ?? []).map((day) => (
            <div
              key={day.date}
              className={`pcal-col ${day.is_today ? "is-today" : ""} ${day.is_past ? "is-past" : ""}`}
            >
              <div className="pcal-col-head">
                <div>
                  <div className="pcal-day-num">{day.day_num}</div>
                  <div className="pcal-weekday">{day.weekday}</div>
                </div>
                {day.is_today && (
                  <div className="pcal-today-meta">
                    <span className="pcal-month">{day.month_year}</span>
                    <span className="pcal-spinner small" aria-hidden />
                  </div>
                )}
              </div>

              <div className="pcal-col-body">
                {day.first_team_match ? (
                  <div className="pcal-match-card">
                    <div className="pcal-match-comp">{day.first_team_match.competition}</div>
                    <Crest
                      club={day.first_team_match.opp_id}
                      seed={day.first_team_match.opp_crest}
                      primary={day.first_team_match.opp_primary}
                      secondary={day.first_team_match.opp_secondary}
                      code={day.first_team_match.opp_code}
                      size={32}
                    />
                    <strong>{day.first_team_match.opponent}</strong>
                    <span className="small">{day.first_team_match.venue}</span>
                  </div>
                ) : (
                  <div className="pcal-sessions">
                    {day.sessions.map((s, idx) => (
                      <div key={idx} className={`pcal-sess tone-${s.tone}`}>
                        {s.label}
                      </div>
                    ))}
                  </div>
                )}

                {day.notes.map((n, i) => (
                  <div key={i} className="pcal-note">
                    {n}
                  </div>
                ))}

                {day.world_news && (
                  <div className="pcal-news-card">
                    <div className="pcal-news-tag">{day.world_news.tag}</div>
                    <div className="pcal-news-text">{day.world_news.headline}</div>
                  </div>
                )}
              </div>
            </div>
          ))}
        </div>

        {/* BOTTOM BAR: STATISTICS + HINTS & TIPS + BROWSE BUTTON */}
        <footer className="pcal-foot">
          <div className="pcal-foot-row">
            <span className="pcal-foot-kicker">STATISTICS</span>
            <span className="pcal-foot-val">{data?.stat_fact ?? "Simulating matches and club updates…"}</span>
          </div>
          <div className="pcal-foot-row">
            <span className="pcal-foot-kicker">HINTS AND TIPS</span>
            <span className="pcal-foot-val">{data?.hint ?? ""}</span>
            <button type="button" className="pcal-browse-btn" onClick={onBrowse}>
              Browse
            </button>
          </div>
        </footer>
      </div>
    </div>
  );
}
