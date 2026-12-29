//! Kickfeed commands: the feed, profiles, likes, comments, the player's own
//! posts, the club's drafts, AI words for important posts and photos drawn
//! by the image studio. The rules live in `fsw_core::career::kickfeed`.

use fsw_ai::{Mode, Request};
use fsw_core::career::agenda;
use fsw_core::career::kickfeed::react::{self, OwnKind, Say};
use fsw_core::career::kickfeed::view::{self, FeedView, PostView, ProfileView};
use fsw_core::career::kickfeed::{follow, led, words, Author, PhotoState, Settings};
use serde::Serialize;
use tauri::{Emitter, State};

use super::ai::{self, AiState};
use super::portraits::PortraitState;
use super::studio::{self, StudioState};
use super::{with_career, AppState};

const PAGE: usize = 30;

fn level(ai: &AiState) -> u8 {
    match ai.config().intensity {
        fsw_ai::Intensity::Low => 0,
        fsw_ai::Intensity::Normal => 1,
        fsw_ai::Intensity::Rich => 2,
    }
}

/// Which career a Kickfeed picture belongs to (older saves without an id
/// use the career seed).
fn feed_key(c: &fsw_core::career::Career) -> u64 {
    if c.career_uid != 0 {
        c.career_uid
    } else {
        c.seed
    }
}

/// Saves a picture you uploaded for a post next to the Kickfeed photos (as a
/// PNG no bigger than 1600 pixels) and returns its file name: the save keeps
/// the name, not the picture.
fn store_upload(p: &PortraitState, seed: u64, career_seed: u64, post: u32, data_url: &str) -> Result<String, String> {
    let bytes = studio::decode_data_url(data_url)?;
    let (png, _, _) = studio::to_png(&bytes, 1600)?;
    let dir = studio::feed_dir(p, seed, career_seed);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = format!("upload-{post}.png");
    std::fs::write(dir.join(&file), &png).map_err(|e| format!("Could not save the picture: {e}"))?;
    Ok(file)
}

/// Older saves kept uploaded pictures inside the save: move them to files.
fn move_uploads_out(p: &PortraitState, w: &fsw_core::model::World, c: &mut fsw_core::career::Career) {
    let seed = w.meta.seed;
    let inline: Vec<(u32, String)> =
        c.kickfeed.posts.iter().filter_map(|x| x.custom_image.as_ref().filter(|i| i.starts_with("data:")).map(|i| (x.id, i.clone()))).collect();
    for (id, data) in inline {
        if let Ok(file) = store_upload(p, seed, feed_key(c), id, &data) {
            if let Some(x) = c.kickfeed.post_mut(id) {
                x.custom_image = Some(file);
            }
        }
    }
}

#[tauri::command(async)]
pub fn kickfeed_feed(
    state: State<AppState>,
    ai: State<AiState>,
    p: State<PortraitState>,
    tab: Option<String>,
    before: Option<u32>,
    query: Option<String>,
) -> Result<FeedView, String> {
    let on = led(&ai);
    with_career(&state, |w, c, _| {
        move_uploads_out(&p, w, c);
        let now = agenda::minute(c);
        let mut v = view::feed_filtered(w, c, tab.as_deref().unwrap_or("for_you"), before, PAGE, now, query.as_deref());
        v.ai_led = on;
        Ok(v)
    })
}

#[tauri::command(async)]
pub fn kickfeed_post(state: State<AppState>, id: u32) -> Result<PostView, String> {
    with_career(&state, |w, c, _| view::one(w, c, id, agenda::minute(c)).ok_or_else(|| "That post is gone.".to_string()))
}

#[tauri::command(async)]
pub fn kickfeed_profile(state: State<AppState>, author: Author) -> Result<ProfileView, String> {
    with_career(&state, |w, c, _| Ok(view::profile(w, c, author, agenda::minute(c))))
}

#[derive(Serialize)]
pub struct Done {
    /// What it did, for a short notice (None: nothing worth saying).
    said: Option<String>,
    post: Option<PostView>,
}

fn done(w: &fsw_core::model::World, c: &fsw_core::career::Career, id: u32, said: Option<String>) -> Done {
    Done { said, post: view::one(w, c, id, agenda::minute(c)) }
}

#[tauri::command(async)]
pub fn kickfeed_like(state: State<AppState>, id: u32) -> Result<Done, String> {
    with_career(&state, |w, c, _| {
        let said = react::like(w, c, id)?;
        Ok(done(w, c, id, said))
    })
}

#[tauri::command(async)]
pub fn kickfeed_like_comment(state: State<AppState>, post: u32, comment: u32) -> Result<Done, String> {
    with_career(&state, |w, c, _| {
        react::like_comment(c, post, comment)?;
        Ok(done(w, c, post, None))
    })
}

/// Whether the model decides how people react to the player's own words.
fn led(ai: &AiState) -> bool {
    ai.config().mode != Mode::Off && led::on()
}

/// Asks the model for a Kickfeed answer and keeps it inside the world: names
/// the save does not know are asked again, then stripped; lines that repeat
/// what the person said before are asked again, then dropped.
async fn answer(state: &State<'_, AppState>, ai: &AiState, req: &Request, earlier: &[String], background: bool) -> Result<led::Answer, String> {
    let first = if background { ai::ask_background(ai, req).await? } else { ai::ask(ai, req).await? };
    let ans = led::parse(&first.text).ok_or("The AI's answer could not be read.")?;
    let (mut ans, bad) = ai::grounded(state, ai, req, ans, |a: &led::Answer| a.text(), led::parse, earlier).await;
    ans.strip(&bad);
    ans.drop_repeats(earlier);
    Ok(ans)
}

/// The player comments. With the AI on, the person answering reads it and
/// decides how they take it (inside the Developer Studio caps); the tone
/// chip, if any, is only a hint. With the AI off or failing, the classic
/// rules use the chip.
#[tauri::command(async)]
pub async fn kickfeed_comment(
    state: State<'_, AppState>,
    ai: State<'_, AiState>,
    id: u32,
    text: String,
    say: Option<Say>,
    reply_to: Option<u32>,
) -> Result<Done, String> {
    let plan = if led(&ai) { with_career(&state, |w, c, _| led::comment_plan(w, c, id, &text, reply_to, say))? } else { None };
    let mut note = None;
    if let Some(plan) = plan {
        let req = Request { system: plan.system.clone(), history: vec![], user: plan.user.clone(), big: false, json_mode: true };
        match answer(&state, &ai, &req, &plan.earlier, false).await {
            Ok(ans) => {
                return with_career(&state, |w, c, _| {
                    let d = led::apply_comment(w, c, &plan, &text, say, &ans)?;
                    Ok(done(w, c, id, Some(d.said)))
                });
            }
            Err(e) => note = Some(format!("Classic reply used: {e}")),
        }
    }
    with_career(&state, |w, c, _| {
        let said = react::comment_on(w, c, id, &text, say.unwrap_or(Say::Neutral))?;
        let said = match &note {
            Some(n) => format!("{said} ({n})"),
            None => said,
        };
        Ok(done(w, c, id, Some(said)))
    })
}

/// The player posts. With the AI on, the model reads the post and decides
/// how the fans, the board and the people in it take it, and who comments;
/// the post-type chip, if any, is only a hint.
/// Saves an uploaded picture as a file and puts its name on the post.
fn attach_upload(p: &PortraitState, w: &fsw_core::model::World, c: &mut fsw_core::career::Career, post: u32, image: Option<&String>) -> Option<String> {
    let data = image.filter(|s| !s.trim().is_empty())?;
    match store_upload(p, w.meta.seed, feed_key(c), post, data) {
        Ok(file) => {
            react::set_custom_image(c, post, Some(file));
            None
        }
        Err(e) => Some(format!("The picture was not attached: {e}")),
    }
}

#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
pub async fn kickfeed_publish(
    state: State<'_, AppState>,
    ai: State<'_, AiState>,
    p: State<'_, PortraitState>,
    kind: Option<OwnKind>,
    text: String,
    tags: Vec<Author>,
    photo: bool,
    custom_image: Option<String>,
) -> Result<Done, String> {
    let mut note = None;
    if led(&ai) {
        let plan = with_career(&state, |w, c, _| led::post_plan(w, c, kind, &text, &tags, photo))?;
        let req = Request { system: plan.system.clone(), history: vec![], user: plan.user.clone(), big: false, json_mode: true };
        match answer(&state, &ai, &req, &plan.earlier, false).await {
            Ok(ans) => {
                return with_career(&state, |w, c, _| {
                    let (pid, d) = led::apply_post(w, c, &plan, kind, &text, tags.clone(), photo, &ans)?;
                    let said = match attach_upload(&p, w, c, pid, custom_image.as_ref()) {
                        Some(n) => format!("{} {n}", d.said),
                        None => d.said,
                    };
                    Ok(done(w, c, pid, Some(said)))
                });
            }
            Err(e) => note = Some(format!("Classic rules used: {e}")),
        }
    }
    with_career(&state, |w, c, _| {
        let (pid, said) = react::post(w, c, kind.unwrap_or(OwnKind::Status), &text, tags.clone(), photo)?;
        let said = match attach_upload(&p, w, c, pid, custom_image.as_ref()) {
            Some(n) => format!("{said} {n}"),
            None => said,
        };
        let said = match &note {
            Some(n) => format!("{said} ({n})"),
            None => said,
        };
        Ok(done(w, c, pid, Some(said)))
    })
}

#[tauri::command(async)]
pub fn kickfeed_quote(state: State<AppState>, id: u32, text: String, say: Option<Say>) -> Result<Done, String> {
    with_career(&state, |w, c, _| {
        let (pid, said) = react::quote_post(w, c, id, &text, say.unwrap_or(Say::Neutral))?;
        Ok(done(w, c, pid, Some(said)))
    })
}

#[tauri::command(async)]
pub fn kickfeed_vote(state: State<AppState>, id: u32, option: usize) -> Result<Done, String> {
    with_career(&state, |w, c, _| {
        let said = react::vote_poll(c, id, option)?;
        Ok(done(w, c, id, Some(said)))
    })
}

#[tauri::command(async)]
pub fn kickfeed_manage_post(state: State<AppState>, id: u32, action: String) -> Result<Done, String> {
    with_career(&state, |w, c, _| {
        let said = react::manage_player_post(w, c, id, &action)?;
        Ok(done(w, c, id, Some(said)))
    })
}

#[tauri::command(async)]
pub fn kickfeed_approve(state: State<AppState>, id: u32, text: Option<String>) -> Result<Done, String> {
    with_career(&state, |w, c, _| {
        if let Some(t) = text {
            react::edit_draft(c, id, &t)?;
        }
        let said = react::approve(w, c, id)?;
        Ok(done(w, c, id, Some(said)))
    })
}

#[tauri::command(async)]
pub fn kickfeed_delete(state: State<AppState>, id: u32) -> Result<(), String> {
    with_career(&state, |_, c, _| react::delete(c, id))
}

#[tauri::command(async)]
pub fn kickfeed_ask(state: State<AppState>, id: u32) -> Result<Done, String> {
    with_career(&state, |w, c, _| {
        let said = react::ask_staff(w, c, id)?;
        Ok(done(w, c, id, Some(said)))
    })
}

#[tauri::command(async)]
pub fn kickfeed_settings(state: State<AppState>, ai: State<AiState>, settings: Settings) -> Result<FeedView, String> {
    let on = led(&ai);
    with_career(&state, |w, c, _| {
        c.kickfeed.settings = settings;
        let mut v = view::feed(w, c, "for_you", None, PAGE, agenda::minute(c));
        v.ai_led = on;
        Ok(v)
    })
}

#[tauri::command(async)]
pub fn kickfeed_read_notes(state: State<AppState>) -> Result<(), String> {
    with_career(&state, |_, c, _| {
        for n in c.kickfeed.notes.iter_mut() {
            n.read = true;
        }
        Ok(())
    })
}

#[derive(Serialize)]
pub struct WordsDone {
    done: u32,
    /// Why nothing was worded, if so ("the AI is off", "resting").
    note: Option<String>,
}

static WORDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Holds the one wording round; lets the next start when dropped (also on
/// an early return or error).
struct WordingRound;

impl WordingRound {
    fn start() -> Option<WordingRound> {
        (!WORDING.swap(true, std::sync::atomic::Ordering::SeqCst)).then_some(WordingRound)
    }
}

impl Drop for WordingRound {
    fn drop(&mut self) {
        WORDING.store(false, std::sync::atomic::Ordering::SeqCst);
    }
}

/// Words the waiting important posts (and replies) with the AI, up to the
/// day's cap for the AI intensity. Posts keep their template words when the
/// AI is off, resting for a picture or fails.
#[tauri::command(async)]
pub async fn kickfeed_words(handle: tauri::AppHandle, state: State<'_, AppState>, ai: State<'_, AiState>, max: Option<u32>) -> Result<WordsDone, String> {
    let cfg = ai.config();
    if cfg.mode == Mode::Off {
        return Ok(WordsDone { done: 0, note: Some("The AI is off: posts keep their own words.".into()) });
    }
    // One round at a time: the day-change runner and the idle writer would
    // otherwise pick the same posts and word them twice.
    let Some(_round) = WordingRound::start() else {
        return Ok(WordsDone { done: 0, note: Some("Already wording posts.".into()) });
    };
    let jobs = with_career(&state, |w, c, _| {
        words::settle(c);
        Ok(words::jobs(w, c, level(&ai), max.unwrap_or(4) as usize))
    })?;
    let mut done = 0;
    let mut note = None;
    // Every post is sent at once: the engine answers them as one batch.
    let reqs: Vec<Request> = jobs.iter().map(|j| Request { system: j.system.clone(), history: vec![], user: j.user.clone(), big: false, json_mode: j.led }).collect();
    let replies = futures_util::future::join_all(reqs.iter().map(|r| ai::ask_background(&ai, r))).await;
    // Applied in the order the jobs came, whatever order the replies did.
    for ((j, req), reply) in jobs.iter().zip(&reqs).zip(replies) {
        match reply {
            Ok(r) if j.led => {
                // Written from the facts: checked for unknown names and repeats.
                let ans = match led::parse(&r.text) {
                    Some(a) => {
                        let (mut a, bad) = ai::grounded(&state, &ai, req, a, |a: &led::Answer| a.text(), led::parse, &j.earlier).await;
                        a.strip(&bad);
                        Some(a)
                    }
                    None => None,
                };
                with_career(&state, |w, c, _| {
                    led::apply_written(w, c, j.post, ans.as_ref());
                    Ok(())
                })?;
                done += 1;
            }
            Ok(r) => {
                let (text, bad) = ai::grounded(&state, &ai, req, r.text.clone(), |t: &String| t.clone(), |t| Some(t.to_string()), &j.earlier).await;
                let text = fsw_core::talk::grounding::strip(&text, &bad);
                with_career(&state, |_, c, _| {
                    words::apply(c, j.post, j.comment, Some(&text));
                    Ok(())
                })?;
                done += 1;
            }
            Err(e) => {
                // Resting, busy or failing: the written words stay, and the
                // post is tried again on the next round.
                note = Some(e);
            }
        }
    }
    // People answering each other under the day's big posts.
    let left = max.unwrap_or(4).saturating_sub(done) as usize;
    if left > 0 && note.is_none() {
        let threads = with_career(&state, |w, c, _| Ok(led::thread_jobs(w, c, level(&ai), left.min(2))))?;
        for t in threads {
            let req = Request { system: t.system.clone(), history: vec![], user: t.user.clone(), big: false, json_mode: true };
            match answer(&state, &ai, &req, &t.earlier, true).await {
                Ok(ans) => {
                    with_career(&state, |w, c, _| {
                        led::apply_thread(w, c, t.post, Some(&ans));
                        Ok(())
                    })?;
                    done += 1;
                }
                Err(e) if e.contains("could not be read") => {
                    with_career(&state, |w, c, _| {
                        led::apply_thread(w, c, t.post, None);
                        Ok(())
                    })?;
                }
                Err(e) => {
                    note = Some(e);
                    break;
                }
            }
        }
    }
    if done > 0 {
        let _ = handle.emit("kickfeed-changed", ());
    }
    Ok(WordsDone { done, note })
}

/// Posts waiting for an automatic picture today (within the cap).
#[tauri::command(async)]
pub fn kickfeed_queue(state: State<AppState>, ai: State<AiState>, p: State<PortraitState>) -> Result<Vec<u32>, String> {
    if p.config().mode == fsw_ai::images::ImageMode::Off {
        return Ok(vec![]);
    }
    with_career(&state, |_, c, _| Ok(words::picture_queue(c, level(&ai))))
}

/// The photo of a post, as a data URL, if it has been drawn.
#[tauri::command(async)]
pub fn kickfeed_photo(state: State<AppState>, p: State<PortraitState>, id: u32) -> Result<Option<String>, String> {
    let (seed, cseed, file) =
        with_career(&state, |w, c, _| Ok((w.meta.seed, feed_key(c), c.kickfeed.post(id).and_then(|x| x.photo.as_ref()).and_then(|ph| ph.file.clone()))))?;
    let Some(file) = file else { return Ok(None) };
    Ok(studio::read_feed_file(&p, seed, cseed, &file).map(|b| studio::png_url(&b)))
}

/// The picture you uploaded for a post, as a data URL.
#[tauri::command(async)]
pub fn kickfeed_upload(state: State<AppState>, p: State<PortraitState>, id: u32) -> Result<Option<String>, String> {
    let (seed, cseed, file) = with_career(&state, |w, c, _| Ok((w.meta.seed, feed_key(c), c.kickfeed.post(id).and_then(|x| x.custom_image.clone()))))?;
    let Some(file) = file else { return Ok(None) };
    if file.starts_with("data:") {
        return Ok(Some(file));
    }
    Ok(studio::read_feed_file(&p, seed, cseed, &file).map(|b| studio::png_url(&b)))
}

/// Why a post's photo may not look like the person (None: it should).
#[tauri::command(async)]
pub fn kickfeed_likeness(state: State<AppState>, p: State<PortraitState>, id: u32) -> Result<Option<String>, String> {
    let (seed, target) = with_career(&state, |w, c, _| {
        let (t, _, _, _) = words::picture(c, id).ok_or("This post has no photo.")?;
        Ok((w.meta.seed, t))
    })?;
    Ok(studio::likeness_note(&p, seed, target))
}

/// Follow or stop following someone outside your club.
#[tauri::command(async)]
pub fn kickfeed_follow(state: State<AppState>, author: Author, on: bool) -> Result<bool, String> {
    with_career(&state, |_, c, _| Ok(follow::set_follow(c, author, on)))
}

/// Who you follow, and people worth following.
#[tauri::command(async)]
pub fn kickfeed_suggestions(state: State<AppState>) -> Result<follow::Suggestions, String> {
    with_career(&state, |w, c, _| Ok(follow::suggestions(w, c)))
}

/// Draws a post's photo with the image studio. `auto` counts it against the
/// day's automatic picture cap.
#[tauri::command(async)]
pub async fn kickfeed_draw(
    handle: tauri::AppHandle,
    state: State<'_, AppState>,
    p: State<'_, PortraitState>,
    s: State<'_, StudioState>,
    id: u32,
    auto: Option<bool>,
) -> Result<Option<String>, String> {
    if p.config().mode == fsw_ai::images::ImageMode::Off {
        return Err("AI pictures are off. Choose a way to draw them in the image studio settings, then click the photo again.".into());
    }
    let (seed, cseed, target, preset, scene, with) = with_career(&state, |w, c, _| {
        let (t, preset, scene, with) = words::picture(c, id).ok_or("This post has no photo.")?;
        Ok((w.meta.seed, feed_key(c), t, preset, scene, with))
    })?;
    let r = studio::feed_picture(&handle, &p, &state, &s, target, &preset, &scene, &with, id).await;
    match r {
        Ok(png) => {
            let mut still_same_world = false;
            with_career(&state, |w, c, _| {
                // Another career may have been loaded while it drew.
                if w.meta.seed != seed || feed_key(c) != cseed {
                    return Ok(());
                }
                still_same_world = true;
                let dir = studio::feed_dir(&p, seed, cseed);
                std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                let file = format!("{id}.png");
                std::fs::write(dir.join(&file), &png).map_err(|e| format!("Could not save the photo: {e}"))?;
                // Into the gallery of each person in the photo, too.
                let people: Vec<_> = std::iter::once(target).chain(with.iter().copied()).collect();
                studio::keep_feed_photo(&p, seed, &people, &png, &scene, id);
                words::picture_done(c, id, Some(file));
                if auto.unwrap_or(false) {
                    words::count_picture(c);
                }
                Ok(())
            })?;
            if still_same_world {
                let _ = handle.emit("kickfeed-changed", ());
                Ok(Some(studio::png_url(&png)))
            } else {
                Ok(None)
            }
        }
        Err(e) => {
            // A busy studio is not a failure: the photo can be drawn later.
            let busy = e.contains("already drawing");
            if !busy {
                let _ = with_career(&state, |w, c, _| {
                    if w.meta.seed != seed || feed_key(c) != cseed {
                        return Ok(());
                    }
                    if let Some(ph) = c.kickfeed.post_mut(id).and_then(|x| x.photo.as_mut()) {
                        ph.state = if e == "Cancelled." { PhotoState::Idle } else { PhotoState::Failed };
                    }
                    Ok(())
                });
            }
            Err(e)
        }
    }
}

/// Writes ahead while the player reads a screen: the Kickfeed posts and
/// comments still in their written words get the AI's, a few at a time, in
/// the background lane (templates stay if the AI is busy). The screen calls
/// this after a few quiet seconds.
#[tauri::command(async)]
pub async fn ai_prewrite(handle: tauri::AppHandle, state: State<'_, AppState>, ai: State<'_, AiState>) -> Result<WordsDone, String> {
    if ai.config().mode == Mode::Off {
        return Ok(WordsDone { done: 0, note: None });
    }
    let max = ai_slots(&ai);
    kickfeed_words(handle, state, ai, Some(max)).await
}

fn ai_slots(ai: &AiState) -> u32 {
    ai.config().parallel.clamp(1, 8)
}
