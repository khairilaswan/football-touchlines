// Types for communication, @mentions and contract talks (fsw-core talk::{comms, mentions, negotiate, actions}).
import type { Id, TalkKind, TalkView, Who } from "../types";

export type Place = "office" | "training_ground" | "stadium" | "town" | "away";
export type Method =
  | "face_to_face"
  | "phone"
  | "kick_chat"
  | "team_meeting"
  | "intermediary"
  | "social_media"
  | "media";
export type Subject =
  | "general"
  | "tactics"
  | "performance"
  | "training"
  | "contract"
  | "transfer"
  | "scouting"
  | "discipline"
  | "leave"
  | "celebration"
  | "welfare";
export type Tone =
  | "praise"
  | "encourage"
  | "wishes"
  | "support"
  | "criticise"
  | "demand";
export type Role = "star" | "key" | "regular" | "rotation" | "backup" | "prospect";

export type MentionKind =
  | "player"
  | "club"
  | "nation"
  | "agent"
  | "staff"
  | "owner"
  | "journalist"
  | "referee"
  | "competition";

export interface Mention {
  kind: MentionKind;
  id: Id;
  code: string | null;
  label: string;
  detail: string;
}

export interface LogEntry {
  kind: "promise" | "action" | "info" | "warning";
  text: string;
}

export type Action =
  | { kind: "negotiate" }
  | { kind: "grant_leave"; days: number }
  | { kind: "promise_contract" }
  | { kind: "promise_no_sale" }
  | { kind: "transfer_list" }
  | { kind: "remove_from_list" }
  | { kind: "scout_player"; player: Id }
  | { kind: "scout_club"; club: Id }
  | { kind: "extra_training" }
  | { kind: "request_kickfeed_post" }
  | { kind: "shortlist_player"; player: Id }
  | { kind: "promise_staff_raise" }
  | { kind: "promise_bid" }
  | { kind: "promise_hold_offer" }
  | { kind: "summon" };

export interface ActionDef {
  action: Action;
  label: string;
  hint: string;
  popup: "contract" | "leave" | null;
  enabled: boolean;
  why_not: string | null;
}

export interface Opening {
  method: Method;
  subject: Subject;
  urgent: boolean;
  initiated_by_them?: boolean;
  incoming_reason?: string | null;
}

export interface ActionDone {
  conversation: TalkView;
  negotiation: number | null;
}

export interface Fit {
  factor: number;
  grade: "good" | "fair" | "poor";
  reasons: string[];
}

export interface MethodInfo {
  method: Method;
  label: string;
  pros: string;
  cons: string;
  one_way: boolean;
  public: boolean;
}

export interface Request {
  id: number;
  from: Who;
  from_name: string;
  subject: Subject;
  reason: string;
  date: string;
  expires: string;
  urgent: boolean;
  method: Method;
  /** They came to the office door: talk to them there, face to face. */
  walk_in?: boolean;
  /** Times they have asked again after being ignored. */
  pressed?: number;
}

export interface Occasion {
  who: Who;
  name: string;
  subject: Subject;
  text: string;
  method: Method;
}

export interface Commitment {
  id: number;
  who: Who;
  who_name: string;
  kind: "promise" | "action";
  text: string;
  made: string;
  due: string | null;
  status: "open" | "kept" | "broken" | "done";
  conv: number | null;
}

export interface Post {
  id: number;
  date: string;
  method: Method;
  about_name: string | null;
  text: string;
  likes: number;
  replies: string[];
}

export interface Contact {
  who: Who;
  name: string;
  role: string;
  group: "squad" | "staff" | "board" | "agents";
  kind: TalkKind | null;
  mood: number | null;
  trust: number;
  on_leave: boolean;
  injured: boolean;
  wants_talk: boolean;
  talks_this_week: number;
}

export interface Package {
  wage_weekly: number;
  years: number;
  signing_bonus: number;
  release_clause: number | null;
  role: Role;
  appearance_fee: number;
  goal_bonus: number;
  yearly_rise_pct: number;
  loyalty_bonus: number;
  assist_bonus: number;
  clean_sheet_bonus: number;
  /** Paid once to the player's agent when the contract is signed. */
  agent_fee: number;
  /** Share of his image-rights value the player keeps, percent. */
  image_rights_pct: number;
  promotion_rise_pct: number;
  relegation_cut_pct: number;
  release_foreign: number | null;
  release_higher: number | null;
  club_option_years: number;
  player_option_years: number;
  /** A release fee any club may pay once the club is relegated. */
  relegation_release: number | null;
}

export type NegStatus =
  | "draft"
  | "countered"
  | "agreed"
  | "signed"
  | "collapsed"
  | "expired"
  | "withdrawn";

export interface Round {
  date: string;
  club: boolean;
  package: Package;
  note: string;
}

export interface Negotiation {
  id: number;
  player: Id;
  player_name: string;
  rep: Who;
  rep_name: string;
  about: { kind: "renewal" } | { kind: "transfer"; deal: number };
  status: NegStatus;
  draft: Package;
  ask: Package;
  rounds: Round[];
  deadline: string;
  opened: string;
  conv: number | null;
  note: string;
  current: Package | null;
  gap: number;
  days_left: number;
  wage_room: number;
  roles: [Role, string][];
  /** What the saved draft costs the club over the whole contract. */
  draft_cost: number;
  ask_cost: number;
  /** What the player's image is worth a week. */
  image_weekly: number;
  has_agent: boolean;
  priorities: string[];
  transfer_budget: number;
  renewal_upfront_limit?: number;
  transfer_wage_limit?: number;
  transfer_upfront_limit?: number;
}

export interface NegResult {
  view: Negotiation;
  message: string | null;
}

export interface CommsView {
  place: Place;
  methods: MethodInfo[];
  subjects: [Subject, string][];
  tones: [Tone, string][];
  requests: Request[];
  occasions: Occasion[];
  commitments: Commitment[];
  posts: Post[];
  negotiations: Negotiation[];
  contacts: Contact[];
  can_meet_team: boolean;
}

export interface Preview {
  fit: Fit;
  in_person: string | null;
  patience: number;
  go_betweens: [Who, string][];
  talks_this_week: number;
}

export interface Message {
  to: Who;
  method: Method;
  subject: Subject;
  tone: Tone;
  text: string;
  via: Who | null;
}

export interface Sent {
  notes: string[];
  reply: string | null;
  post: Post | null;
  fit: Fit;
}

export const LIVE: NegStatus[] = ["draft", "countered", "agreed"];

/** What the player knows about one person: the hover card and full profile. */
export interface NpcCard {
  who: Who;
  name: string;
  role: string;
  club: string;
  trust: number;
  respect: number;
  mood: number | null;
  injured: boolean;
  sheet: import("../attributes/AttributeSheet").SheetGroup[];
}
