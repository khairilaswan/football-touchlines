import { invoke } from "@tauri-apps/api/core";
import type { AcademyTeam } from "../facilities/types";
import type { CareerHeader, Id } from "../types";
import type { AgendaResult, AgendaView, Booking, Candidate, DayStart, Destination, Kind, Place, Preset, Report, Routine, ScoutMatch, Slot, Step, TimeOption, Topic, Who, Word } from "./types";

export const agendaApi = {
  view: () => invoke<AgendaView>("agenda_view"),
  hud: () => invoke<AgendaView>("agenda_hud"),
  go: async (place: Place) => {
    const res = await invoke<AgendaResult>("agenda_go", { place });
    if (typeof window !== "undefined") {
      window.dispatchEvent(new CustomEvent("fsw-place-changed", { detail: { place: res.view.now.place } }));
    }
    return res;
  },
  wait: (minutes: number | null) => invoke<AgendaResult>("agenda_wait", { minutes }),
  attend: () => invoke<AgendaResult>("agenda_attend"),
  word: (who: Who, word: Word) => invoke<AgendaResult>("agenda_word", { who, word }),
  candidates: (kind: Kind) => invoke<Candidate[]>("agenda_candidates", { kind }),
  suggest: (kind: Kind, urgent: boolean) => invoke<[string, Slot][]>("agenda_suggest", { kind, urgent }),
  check: (kind: Kind, date: string, slot: Slot, urgent: boolean) => invoke<string | null>("agenda_check", { kind, date, slot, urgent }),
  /** `team`: the academy team to watch, for a visit to the academy. */
  book: (booking: Booking, team?: AcademyTeam) => invoke<AgendaResult & { id: number }>("agenda_book", { booking, team: team ?? null }),
  times: (kind: Kind, date: string, urgent: boolean) => invoke<TimeOption[]>("agenda_times", { kind, date, urgent }),
  candidatesHere: (kind: Kind) => invoke<Candidate[]>("agenda_candidates_here", { kind }),
  /** Opens a meeting as a conversation; returns the conversation id. */
  openMeeting: (id: number) => invoke<{ conv: number; press: boolean; view: AgendaView }>("agenda_open_meeting", { id }),
  /** The trip home from another town. */
  tripHome: (choice: "now" | "later" | "stay") => invoke<AgendaResult>("agenda_trip_home", { choice }),
  cancel: (id: number) => invoke<AgendaResult>("agenda_cancel", { id }),
  setAuto: (id: number, auto: boolean) => invoke<AgendaView>("agenda_set_auto", { id, auto }),
  /** Legacy helper: sets only the start-of-day location (null restores first meaningful event). */
  setStartPlace: (place: Place | null) => invoke<AgendaView>("agenda_start_place", { place }),
  /** Sets how each morning starts: first meaningful event (default) or custom time & location. */
  setDayStart: (dayStart: DayStart) => invoke<AgendaView>("agenda_set_day_start", { dayStart }),
  /** Toggles routine diary/meeting reminders in Inbox Deadlines. */
  setInboxReminders: (on: boolean) => invoke<AgendaView>("agenda_set_inbox_reminders", { on }),
  hold: (id: number, topic: Topic) => invoke<{ text: string; open_press: boolean; view: AgendaView }>("agenda_hold", { id, topic }),
  routine: (index: number, routine: Routine) => invoke<AgendaView>("agenda_routine", { index, routine }),
  /** Changes the routine of one kind. */
  setRoutine: (routine: Routine) => invoke<AgendaView>("agenda_routine_set", { routine }),
  /** Sets every routine from a ready-made set. */
  preset: (preset: Preset) => invoke<AgendaView>("agenda_preset", { preset }),
  /** Lets someone else hold a meeting today; returns their report. */
  handOver: (id: number) => invoke<{ report: Report; view: AgendaView; header: CareerHeader }>("agenda_hand_over", { id }),
  /** Skips a meeting (or walks out of one under way). */
  skip: (id: number) => invoke<{ report: Report; view: AgendaView; header: CareerHeader }>("agenda_skip", { id }),
  visit: (club: Id) => invoke<AgendaResult>("agenda_visit", { club }),
  destinations: () => invoke<Destination[]>("agenda_destinations"),
  scoutMatches: () => invoke<ScoutMatch[]>("agenda_scout_matches"),
  summonCandidates: () => invoke<Candidate[]>("agenda_summon_candidates"),
  summon: (who: Who, place?: Place) => invoke<AgendaResult>("agenda_summon", { who, place: place ?? null }),
  /** Continue: smart auto-flow (Option A) with explicit target modes (Option B). */
  next: (opts?: { mode?: "smart" | "evening" | "next_day" | "matchday"; pauseEvening?: boolean; autoFlow?: boolean }) =>
    invoke<{ step: Step; header: CareerHeader; agenda: AgendaView }>("agenda_next", {
      mode: opts?.mode ?? "smart",
      pauseEvening: opts?.pauseEvening ?? true,
      autoFlow: opts?.autoFlow ?? true,
    }),
  /** Fast-forward directly to a chosen diary date & minute, optionally delegating intervening meetings. */
  fastForwardTo: (targetDate: string, targetMinute: number, delegateIntervening: boolean) =>
    invoke<{ step: Step; header: CareerHeader; agenda: AgendaView }>("agenda_fast_forward_to", {
      targetDate,
      targetMinute,
      delegateIntervening,
    }),
};
