import type { Presser, SuggestedReply, SuggestedTactic, Who } from "../types";
import type { FaceAttire } from "../components/Face";

/**
 * Replaces leaked internal snake_case keys (e.g. "track_back", "Track_back",
 * "playing_time", "pass_to:Leo") with human-readable labels for UI display.
 */
export function humanizeSnakeTokens(text: string): string {
  if (!text || !text.includes("_")) return text;
  return text.replace(/\b[A-Za-z][A-Za-z0-9]*(?:_[A-Za-z0-9]+)+\b/g, (tok) =>
    tok
      .split("_")
      .filter(Boolean)
      .join(" "),
  );
}

/** Summarizes a staff-suggested tactical tweak for clickable chat cards. */
export function describeSuggestedTactic(t: SuggestedTactic): string {
  const bits: string[] = [];
  if (t.formation) bits.push(t.formation);
  if (t.style) bits.push(t.style);
  if (typeof t.pressing === "number") bits.push(`Pressing ${t.pressing}`);
  if (typeof t.mentality === "number") bits.push(`Mentality ${t.mentality}`);
  if (typeof t.line_height === "number") bits.push(`Line ${t.line_height}`);
  return bits.join(" · ") || "Tactical adjustment";
}

/**
 * Compute the visible label and accessible name for a user avatar chip.
 * Uses manager initials when a full name is known, otherwise falls back to "You".
 */
export function userAvatarLabel(userName?: string | null): { text: string; isInitials: boolean; title: string } {
  const trimmed = (userName ?? "").trim();
  if (!trimmed || trimmed.toLowerCase() === "you") {
    return { text: "You", isInitials: false, title: "You" };
  }
  const parts = trimmed
    .replace(/[^\p{L}\p{N} ]/gu, " ")
    .trim()
    .split(/\s+/)
    .filter(Boolean);
  if (parts.length === 0) {
    return { text: "You", isInitials: false, title: "You" };
  }
  const abbr = ((parts[0]?.[0] ?? "") + (parts.length > 1 ? parts[parts.length - 1][0] : "")).toUpperCase();
  return { text: abbr || "You", isInitials: abbr.length > 0 && abbr.length <= 2, title: trimmed };
}

/**
 * Resolve which visual source a portrait avatar should render:
 * 1. Image Studio generated/edited/uploaded picture (highest priority)
 * 2. Procedural SVG portrait (<Face />) for any identified person (including the manager)
 * 3. Initials fallback only when no person identity is available (e.g., "The room")
 */
export function resolveAvatarSource(opts: {
  studioUrl?: string | null;
  who: Who | null;
}): "studio" | "face" | "initials" {
  if (opts.studioUrl && opts.studioUrl.trim().length > 0) return "studio";
  if (opts.who) return "face";
  return "initials";
}

/** Default procedural attire matched to the person's role in football. */
export function defaultAttireForWho(who: Who | null): FaceAttire {
  if (!who) return "knit";
  switch (who.kind) {
    case "owner":
    case "agent":
    case "journalist":
      return "suit";
    case "staff":
      return "knit";
    case "player":
    case "user":
    case "referee":
    case "guardian":
    default:
      return "tracksuit";
  }
}

export interface TurnSpeakerInput {
  user: boolean;
  speaker?: string | null;
  tone?: string | null;
}

/** Resolve the full speaker display name for a conversation turn (1-on-1, meeting, or manager). */
export function resolveTurnSpeakerName(
  turn: TurnSpeakerInput,
  ctx: { withName: string; userName?: string | null },
): string {
  if (turn.user) {
    const trimmed = (ctx.userName ?? "").trim();
    return trimmed && trimmed.toLowerCase() !== "you" ? trimmed : "You";
  }
  const explicit = (turn.speaker ?? "").trim();
  if (explicit) return explicit;
  return ctx.withName.trim() || "The room";
}

/**
 * Show the speaker name header on the first turn, after stage notes, or whenever
 * the speaker changes from the previous bubble.
 */
export function shouldShowSpeakerLabel(
  turns: TurnSpeakerInput[],
  index: number,
  ctx: { withName: string; userName?: string | null },
): boolean {
  const cur = turns[index];
  if (!cur) return false;
  if (cur.tone === "room" && !cur.speaker) return false;
  if (index === 0) return true;
  const prev = turns[index - 1];
  if (!prev || (prev.tone === "room" && !prev.speaker)) return true;
  if (prev.user !== cur.user) return true;
  return resolveTurnSpeakerName(prev, ctx) !== resolveTurnSpeakerName(cur, ctx);
}

/**
 * Build context-aware press conference quick replies when the server did not
 * tailor suggestions to the active question angle & occasion (e.g. legacy saves).
 */
export function pressSuggestionsFor(presser: Presser | null | undefined, serverSuggestions?: SuggestedReply[]): SuggestedReply[] {
  if (!presser) return serverSuggestions ?? [];
  const occ = (presser.occasion ?? "").toLowerCase();
  const isPostMatch = occ.includes("post");
  const isPreMatch = occ.includes("pre");
  const angle = presser.current?.angle ?? "";

  // Detect stale generic post-match suggestions showing up in pre-match or tactical questions.
  const looksGenericLegacy =
    !!serverSuggestions &&
    serverSuggestions.some(
      (s) =>
        s.text.includes("proud of the lads' effort and the fans were brilliant") ||
        s.text.includes("We showed real fight out there"),
    );

  if (serverSuggestions && serverSuggestions.length > 0 && (!looksGenericLegacy || isPostMatch)) {
    return serverSuggestions;
  }

  switch (angle) {
    case "tactics":
      return [
        { tone: "calm", text: "We've been refining our shape on the training pitch and we'll adapt where needed." },
        { tone: "assertive", text: "We have a clear tactical plan and we're sticking to our principles." },
        { tone: "cautious", text: "I won't give away our tactical adjustments before kick-off, but we have options." },
        { tone: "encouraging", text: "The squad understands what we want on the ball and out of possession." },
      ];
    case "transfers":
      return [
        { tone: "calm", text: "Our scouting team is always working, and we'll act if the right player is available." },
        { tone: "cautious", text: "I don't discuss individual transfer targets in public out of respect to other clubs." },
        { tone: "assertive", text: "If we bring anyone in, they have to improve the starting XI straight away." },
        { tone: "encouraging", text: "Right now my main focus is getting the very best out of the players we have here." },
      ];
    case "player":
    case "dressing_room":
    case "discipline":
      return [
        { tone: "encouraging", text: "He's working hard in training and knows he has my full backing." },
        { tone: "calm", text: "Selection and standards are always decided on what we see on the training pitch." },
        { tone: "assertive", text: "Every player here knows the level required to earn and keep their shirt." },
        { tone: "cautious", text: "Conversations about individual players stay inside the dressing room." },
      ];
    case "injuries":
      return [
        { tone: "calm", text: "The medical team is managing recovery carefully and we won't rush anyone back." },
        { tone: "encouraging", text: "It's an opportunity for other members of the squad to step up and show their quality." },
        { tone: "cautious", text: "We'll make a late call after the final training session." },
      ];
    case "fixture":
    case "rivalry":
      return [
        { tone: "calm", text: "We respect the opposition, but our focus is on executing our own game plan." },
        { tone: "assertive", text: "We're preparing to go out there, impose our tempo, and win the match." },
        { tone: "encouraging", text: "The lads have looked sharp in preparation and we're looking forward to it." },
        { tone: "cautious", text: "Every fixture is a test, so we won't take anything for granted." },
      ];
    case "human":
      return [
        { tone: "encouraging", text: "I'm settling in well — the staff, players, and supporters have made me feel welcome." },
        { tone: "calm", text: "It's been busy getting to know everyone, and I'm focused on building good habits." },
        { tone: "assertive", text: "There's plenty of work to do, and I'm here to push this club forward." },
      ];
    case "board":
    case "future":
    case "table":
      return [
        { tone: "calm", text: "We're aligned on our targets and taking things step by step across the season." },
        { tone: "assertive", text: "Expectations here should always be high, and we embrace that challenge." },
        { tone: "cautious", text: "My conversations with the board remain private, as they should be." },
      ];
    default:
      if (isPreMatch) {
        return [
          { tone: "calm", text: "Preparation has been focused and we're clear on what we want to do on matchday." },
          { tone: "encouraging", text: "The squad is in good spirits and everyone is competing for a place." },
          { tone: "cautious", text: "We'll keep our focus internal and do our talking on the pitch." },
          { tone: "assertive", text: "We know the standards expected here and we're ready to deliver." },
        ];
      }
      return serverSuggestions ?? [
        { tone: "calm", text: "We take it one game at a time and stay focused on our own preparation." },
        { tone: "encouraging", text: "The players put in a real shift and the supporters were right behind us." },
        { tone: "cautious", text: "I'll review the match closely before drawing any big conclusions." },
      ];
  }
}

/** The same person, or the same kind when that has no number. */
export function sameWho(a: Who | null | undefined, b: Who | null | undefined): boolean {
  if (!a || !b) return false;
  return a.kind === b.kind && ("id" in a ? a.id : 0) === ("id" in b ? b.id : 0);
}

const plainLetters = (s: string) =>
  s
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .toLowerCase();

/** Everybody whose name or job has these letters. Nothing typed is everybody. */
export function matchingPeople<P extends { name: string; role: string }>(people: P[], typed: string): P[] {
  const words = plainLetters(typed).split(/\s+/).filter(Boolean);
  return people.filter((p) => words.every((w) => plainLetters(`${p.name} ${p.role}`).includes(w)));
}
