import type { Id, KitView, Who } from "../types";

export type Author =
  | { kind: "user" }
  | { kind: "player"; id: Id }
  | { kind: "staff"; id: Id }
  | { kind: "owner"; id: Id }
  | { kind: "agent"; id: Id }
  | { kind: "journalist"; id: Id }
  | { kind: "club"; id: Id }
  | { kind: "fan"; id: number };

export type Tone = "neutral" | "happy" | "proud" | "sad" | "angry" | "cryptic" | "funny" | "critical";
export type PhotoState = "idle" | "queued" | "ready" | "failed";
export type Pictures = "off" | "click" | "auto";
export type Say = "praise" | "support" | "banter" | "criticise" | "neutral";
export type OwnKind = "status" | "praise" | "reply_critics" | "thanks" | "tease" | "criticise";
export type FeedTab = "for_you" | "following" | "club" | "fans" | "media" | "mine";

export interface Look {
  skin_tone: number;
  hair_style: string;
  hair_colour: string;
  build: string;
  face_seed: number;
}

export interface AuthorView {
  author: Author;
  key: string;
  name: string;
  handle: string;
  role: string;
  verified: boolean;
  club: Id | null;
  followers: number;
  who: Who | null;
  ours: boolean;
  kit: KitView | null;
  look: Look | null;
}

export interface CommentView {
  id: number;
  by: AuthorView;
  text: string;
  when: string;
  likes: number;
  liked: boolean;
  /** People (not fans) who liked it. */
  liked_by: string[];
  reply_to: number | null;
  own: boolean;
  ai: boolean;
}

export interface Card {
  fixture: number;
  competition_id?: Id;
  home: Id;
  away: Id;
  home_name: string;
  away_name: string;
  home_goals: number | null;
  away_goals: number | null;
  competition: string;
  when: string;
  scorers: [string[], string[]];
  home_kit: KitView;
  away_kit: KitView;
}

export interface PhotoView {
  of: Author;
  preset: string;
  scene: string;
  state: PhotoState;
  file: string | null;
}

export interface QuotePreview {
  id: number;
  by_name: string;
  by_handle: string;
  text: string;
  when: string;
}

export interface PollOption {
  label: string;
  votes: number;
}

export interface Poll {
  question: string;
  options: PollOption[];
  user_vote?: number | null;
}

export interface PostView {
  id: number;
  by: AuthorView;
  when: string;
  minute: number;
  kind: string;
  kind_label: string;
  tone: Tone;
  text: string;
  tags: AuthorView[];
  photo: PhotoView | null;
  /** Only old saves: the uploaded picture kept inline. */
  custom_image?: string | null;
  /** You uploaded a picture for this post: fetch it with kickfeedApi.upload. */
  upload?: boolean;
  card: Card | null;
  quote?: QuotePreview | null;
  poll?: Poll | null;
  likes: number;
  liked: boolean;
  liked_by: string[];
  /** The comments sent (a collapsed card sends only the top two). */
  comments: CommentView[];
  /** How many comments the post really has. */
  comment_count?: number;
  importance: number;
  can_ask: boolean;
  asked: boolean;
  can_manage?: boolean;
  managed_action?: string | null;
  own: boolean;
  draft: boolean;
  ai: boolean;
}

export interface Trend {
  tag: string;
  posts: number;
}

export interface NoteView {
  post: number;
  text: string;
  when: string;
  read: boolean;
}

export interface Settings {
  off: boolean;
  ai_words: boolean;
  pictures: Pictures;
  picture_cap: number | null;
  other_clubs: boolean;
}

export interface FeedView {
  tab: FeedTab;
  posts: PostView[];
  more: boolean;
  me: AuthorView;
  my_posts: number;
  trending: Trend[];
  fan_mood: number;
  fan_word: string;
  unread: number;
  notes: NoteView[];
  drafts: PostView[];
  settings: Settings;
  pictures_today: number;
  words_today: number;
  club: Id;
  people: AuthorView[];
  /** The AI reads what you write and decides how people react. */
  ai_led: boolean;
}

export interface ProfileView {
  by: AuthorView;
  bio: string;
  posts: PostView[];
  post_count: number;
  following: number;
  notes: string[];
  followed: boolean;
  can_follow: boolean;
}

export interface Suggestion {
  author: AuthorView;
  reason: string;
  following: boolean;
}

export interface Suggestions {
  following: AuthorView[];
  groups: [string, Suggestion[]][];
}

export interface Done {
  said: string | null;
  post: PostView | null;
}
