import { invoke } from "@tauri-apps/api/core";
import type { Author, Done, FeedTab, FeedView, OwnKind, PostView, ProfileView, Say, Settings, Suggestions } from "./types";

export const kickfeedApi = {
  feed: (tab: FeedTab, before?: number, query?: string | null) =>
    invoke<FeedView>("kickfeed_feed", { tab, before: before ?? null, query: query ?? null }),
  post: (id: number) => invoke<PostView>("kickfeed_post", { id }),
  profile: (author: Author) => invoke<ProfileView>("kickfeed_profile", { author }),
  like: (id: number) => invoke<Done>("kickfeed_like", { id }),
  likeComment: (post: number, comment: number) => invoke<Done>("kickfeed_like_comment", { post, comment }),
  comment: (id: number, text: string, say: Say | null, replyTo: number | null = null) =>
    invoke<Done>("kickfeed_comment", { id, text, say, replyTo }),
  publish: (kind: OwnKind | null, text: string, tags: Author[], photo: boolean, customImage?: string | null) =>
    invoke<Done>("kickfeed_publish", { kind, text, tags, photo, customImage: customImage ?? null }),
  quote: (id: number, text: string, say: Say | null) => invoke<Done>("kickfeed_quote", { id, text, say }),
  vote: (id: number, option: number) => invoke<Done>("kickfeed_vote", { id, option }),
  managePost: (id: number, action: "warn" | "fine" | "delete_request") => invoke<Done>("kickfeed_manage_post", { id, action }),
  approve: (id: number, text?: string) => invoke<Done>("kickfeed_approve", { id, text: text ?? null }),
  remove: (id: number) => invoke<void>("kickfeed_delete", { id }),
  ask: (id: number) => invoke<Done>("kickfeed_ask", { id }),
  settings: (settings: Settings) => invoke<FeedView>("kickfeed_settings", { settings }),
  readNotes: () => invoke<void>("kickfeed_read_notes"),
  words: (max?: number) => invoke<{ done: number; note: string | null }>("kickfeed_words", { max: max ?? null }),
  queue: () => invoke<number[]>("kickfeed_queue"),
  photo: (id: number) => invoke<string | null>("kickfeed_photo", { id }),
  /** The picture you uploaded for a post (a data URL), kept outside the save. */
  upload: (id: number) => invoke<string | null>("kickfeed_upload", { id }),
  draw: (id: number, auto = false) => invoke<string | null>("kickfeed_draw", { id, auto }),
  /** Why a post's photo may not look like the person (null: it should). */
  likeness: (id: number) => invoke<string | null>("kickfeed_likeness", { id }),
  follow: (author: Author, on: boolean) => invoke<boolean>("kickfeed_follow", { author, on }),
  suggestions: () => invoke<Suggestions>("kickfeed_suggestions"),
};

/** Whether the AI reads what the player writes (set when the feed loads). */
let aiLed = false;
export const setAiLed = (on: boolean) => {
  aiLed = on;
};
export const isAiLed = () => aiLed;
