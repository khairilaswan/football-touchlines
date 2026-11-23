//! The image studio: galleries of pictures for every person and club, made
//! by generating, editing or uploading. Pictures live under the app's data
//! folder at `studio/<world seed>/<target>/`, with a `library.json` holding
//! the gallery (see `fsw_core::studio::Library`), the full picture as
//! `<id>.png` and a small `<id>.thumb.png` for lists and faces.

use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use fsw_ai::images::{ImageConfig, ImageJob, ImageMode, Phase, Quality, Step};
use fsw_core::model::crest_seed32;
use fsw_core::portrait::Subject;
use fsw_core::studio::{self, Library, Picture, Preset, Recipe, Source, Style, Target};
use serde::Serialize;
use tauri::{Emitter, Manager, State};

use super::portraits::{self, PortraitState};

pub mod brand;
pub mod browse;
use super::AppState;

/// Biggest side of a stored picture, and of a thumbnail.
const MAX_SIDE: u32 = 2048;
const THUMB_SIDE: u32 = 384;
/// Most bytes an upload may have.
const MAX_UPLOAD: usize = 25 * 1024 * 1024;
/// Biggest stored picture, after compression.
pub(crate) const MAX_STORED: usize = 1024 * 1024;

#[derive(Default)]
pub struct StudioState {
    busy: AtomicBool,
    /// The picture being drawn, so the game can show its progress anywhere
    /// and the studio can pick it up again when reopened.
    job: std::sync::Mutex<Option<StudioJob>>,
    /// Set by Cancel; the running picture stops at once.
    cancel: AtomicBool,
    wake: tokio::sync::Notify,
}

const CANCELLED: &str = "Cancelled.";

/// A picture being drawn or edited in the background.
#[derive(Clone, Serialize)]
pub struct StudioJob {
    target: Target,
    /// Whose picture: "Josh Winterbottom", "Camden United".
    name: String,
    /// What is being made: "Home kit", "Club home kit (edit)".
    what: String,
    /// Which of several variations (1-based) and how many.
    picture: u32,
    pictures: u32,
    phase: Phase,
    done: u32,
    total: u32,
    eta_secs: Option<u32>,
    /// Unix seconds when it started.
    started: u64,
}

/// Sent when a job ends, so the game can say so wherever the player is.
#[derive(Clone, Serialize)]
struct StudioDone {
    target: Target,
    name: String,
    what: String,
    ok: bool,
    /// The player stopped it: nothing to report.
    cancelled: bool,
    error: Option<String>,
    /// The new picture, to show and open.
    picture: Option<String>,
}

impl StudioState {
    fn set(&self, handle: &tauri::AppHandle, job: Option<StudioJob>) {
        if let Some(j) = &job {
            let _ = handle.emit("studio-progress", j.clone());
        }
        if let Ok(mut g) = self.job.lock() {
            *g = job;
        }
    }

    /// Updates the current job's progress; sends an event only when the
    /// shown percentage or phase changes.
    fn step(&self, handle: &tauri::AppHandle, st: Step) {
        let Ok(mut g) = self.job.lock() else { return };
        let Some(j) = g.as_mut() else { return };
        let pct = |d: u32, t: u32| (d * 100).checked_div(t).unwrap_or(0);
        if j.phase == st.phase && pct(j.done, j.total) == pct(st.done, st.total) {
            return;
        }
        j.phase = st.phase;
        j.done = st.done;
        j.total = st.total;
        j.eta_secs = st.eta_secs;
        let _ = handle.emit("studio-progress", j.clone());
    }

    fn finish(&self, handle: &tauri::AppHandle, result: &Result<Option<String>, String>) {
        let job = self.job.lock().ok().and_then(|mut g| g.take());
        if let Some(j) = job {
            let _ = handle.emit(
                "studio-done",
                StudioDone {
                    target: j.target,
                    name: j.name,
                    what: j.what,
                    ok: result.is_ok(),
                    cancelled: result.as_ref().err().is_some_and(|e| e == CANCELLED),
                    error: result.as_ref().err().cloned(),
                    picture: result.as_ref().ok().cloned().flatten(),
                },
            );
        }
    }
}

/// The picture being drawn right now, if any.
#[tauri::command(async)]
pub fn studio_job(s: State<StudioState>) -> Option<StudioJob> {
    s.job.lock().ok().and_then(|g| g.clone())
}

fn now() -> (u64, u128) {
    let d = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    (d.as_secs(), d.as_millis())
}

fn dir_for(p: &PortraitState, seed: u64, target: Target) -> PathBuf {
    p.dir.join("studio").join(seed.to_string()).join(target.key())
}

fn load(dir: &Path) -> Library {
    std::fs::read_to_string(dir.join("library.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn store(dir: &Path, lib: &Library) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("library.json"), serde_json::to_string_pretty(lib).unwrap_or_default()).map_err(|e| format!("Could not save the gallery: {e}"))
}

fn data_url(bytes: &[u8]) -> String {
    format!("data:{};base64,{}", mime(bytes), base64::engine::general_purpose::STANDARD.encode(bytes))
}

/// Stored pictures are PNG, or JPEG once compressed to fit.
fn mime(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        "image/jpeg"
    } else {
        "image/png"
    }
}

/// A picture made to fit in [`MAX_STORED`]: kept as PNG when it already
/// fits or has see-through parts (crests, logos), which only get smaller;
/// otherwise saved as a good JPEG, smaller if it must be. Returns the
/// bytes and the size.
fn fit(img: image::DynamicImage) -> Result<(Vec<u8>, u32, u32), String> {
    let png = |img: &image::DynamicImage| -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        img.write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png).map_err(|e| e.to_string())?;
        Ok(out)
    };
    let see_through = img.color().has_alpha() && img.to_rgba8().pixels().any(|p| p.0[3] < 255);
    let mut img = img;
    loop {
        let first = png(&img)?;
        if first.len() <= MAX_STORED {
            return Ok((first, img.width(), img.height()));
        }
        if !see_through {
            let rgb = image::DynamicImage::ImageRgb8(img.to_rgb8());
            for q in [92u8, 88, 84, 80, 75] {
                let mut out = Vec::new();
                image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, q).encode_image(&rgb).map_err(|e| e.to_string())?;
                if out.len() <= MAX_STORED {
                    return Ok((out, img.width(), img.height()));
                }
            }
        }
        if img.width() <= 256 || img.height() <= 256 {
            return Ok((first, img.width(), img.height()));
        }
        img = img.resize((img.width() * 4) / 5, (img.height() * 4) / 5, image::imageops::FilterType::Lanczos3);
    }
}

fn decode_data_url(s: &str) -> Result<Vec<u8>, String> {
    let b64 = s.split_once(',').map(|(_, b)| b).unwrap_or(s);
    base64::engine::general_purpose::STANDARD.decode(b64.trim()).map_err(|_| "That file could not be read.".to_string())
}

/// Any PNG, JPEG or WebP to a PNG no bigger than `side`, with its size.
fn to_png(bytes: &[u8], side: u32) -> Result<(Vec<u8>, u32, u32), String> {
    let img = image::load_from_memory(bytes).map_err(|_| "That is not a picture the studio can read. Use PNG, JPEG or WebP.".to_string())?;
    let img = if img.width() > side || img.height() > side { img.resize(side, side, image::imageops::FilterType::Lanczos3) } else { img };
    let mut out = Vec::new();
    img.write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok((out, img.width(), img.height()))
}

/// Saves the picture and its thumbnail, adds it to the gallery and deletes
/// whatever the gallery dropped to stay small.
fn keep(dir: &Path, target: Target, bytes: &[u8], mut pic: Picture) -> Result<Picture, String> {
    let img = image::load_from_memory(bytes).map_err(|_| "That is not a picture the studio can read. Use PNG, JPEG or WebP.".to_string())?;
    let img = if img.width() > MAX_SIDE || img.height() > MAX_SIDE { img.resize(MAX_SIDE, MAX_SIDE, image::imageops::FilterType::Lanczos3) } else { img };
    let (thumb, _, _) = to_png(bytes, THUMB_SIDE)?;
    let (png, w, h) = fit(img)?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(format!("{}.png", pic.id)), &png).map_err(|e| format!("Could not save the picture: {e}"))?;
    std::fs::write(dir.join(format!("{}.thumb.png", pic.id)), &thumb).map_err(|e| e.to_string())?;
    pic.width = w;
    pic.height = h;
    let mut lib = load(dir);
    for gone in lib.add(target, pic.clone()) {
        remove_files(dir, &gone);
    }
    store(dir, &lib)?;
    Ok(pic)
}

fn remove_files(dir: &Path, id: &str) {
    let _ = std::fs::remove_file(dir.join(format!("{id}.png")));
    let _ = std::fs::remove_file(dir.join(format!("{id}.thumb.png")));
}

fn thumb(dir: &Path, id: &str) -> Option<String> {
    std::fs::read(dir.join(format!("{id}.thumb.png"))).ok().map(|b| data_url(&b))
}

/// The studio's own profile picture for someone, for faces across the game.
pub(crate) fn chosen_face(p: &PortraitState, seed: u64, subject: Subject) -> Option<String> {
    let target = match subject {
        Subject::Player(i) => Target::Player(i),
        Subject::Staff(i) => Target::Staff(i),
        Subject::Owner(i) => Target::Owner(i),
    };
    let dir = dir_for(p, seed, target);
    let lib = load(&dir);
    let pic = lib.chosen("face")?;
    thumb(&dir, &pic.id)
}

// ------------------------------------------------------------ the view

#[derive(Serialize)]
pub struct PictureView {
    #[serde(flatten)]
    pic: Picture,
    thumb: Option<String>,
}

#[derive(Serialize)]
pub struct EngineView {
    mode: ImageMode,
    /// Such as "Qwen-Image-Edit-2511 Q4_K_M on this PC".
    label: String,
    ready: bool,
    can_edit: bool,
    /// What to do when it is not ready.
    hint: Option<String>,
}

#[derive(Serialize)]
pub struct KitView {
    primary: String,
    secondary: String,
    pattern: fsw_core::model::KitPattern,
}

#[derive(Serialize)]
pub struct ClubLook {
    id: u32,
    name: String,
    code: String,
    crest: u32,
    home: KitView,
    away: KitView,
    sponsor: Option<String>,
}

#[derive(Serialize)]
pub struct FaceLook {
    skin_tone: u8,
    hair_style: String,
    hair_colour: String,
    build: fsw_core::model::Build,
    face_seed: u64,
}

#[derive(Serialize)]
pub struct StudioView {
    target: Target,
    name: String,
    role: String,
    presets: Vec<Preset>,
    styles: Vec<Style>,
    recipes: Vec<Recipe>,
    slots: Vec<(String, String)>,
    pictures: Vec<PictureView>,
    chosen: std::collections::BTreeMap<String, String>,
    engine: EngineView,
    style: String,
    quality: Quality,
    /// The player's own engine settings are on (the quality buttons then
    /// only set the starting point).
    custom: bool,
    /// The club whose kit and crest edits use.
    club: Option<ClubLook>,
    /// The drawn face's look, for "bring the 2D face to life".
    look: Option<FaceLook>,
    /// A club's brand steps, in order: crest, then each sponsor's logo.
    brand: Vec<BrandStep>,
}

/// One step of a club's brand: whose picture, and whether it is made.
#[derive(Serialize)]
pub struct BrandStep {
    label: String,
    /// The club (crest) or company (logo); None when the slot has no sponsor.
    target: Option<Target>,
    slot: String,
    name: String,
    done: bool,
}

fn engine(p: &PortraitState) -> EngineView {
    let c = p.config();
    let (label, ready, hint) = match c.mode {
        ImageMode::Off => {
            ("AI pictures are off".to_string(), false, Some("Turn on AI pictures in the studio settings, or upload your own pictures.".to_string()))
        }
        ImageMode::Local => match c.local_model.as_deref().and_then(|m| p.catalogue.model(m)) {
            Some(m) => {
                let ok = p.local.engine_path().is_some() && p.local.installed(m);
                let name = if m.quant.is_empty() { m.name.clone() } else { format!("Qwen-Image-Edit-2511 {}", m.quant) };
                (format!("{name} on this PC"), ok, (!ok).then(|| format!("Download {} in the studio settings first ({} GB).", m.name, m.size_gb)))
            }
            None => ("This PC".into(), false, Some("Choose a model for this PC in the studio settings.".into())),
        },
        ImageMode::External => (format!("Image server at {}", c.external_url), true, None),
        ImageMode::Comfy => (format!("ComfyUI at {} ({})", c.comfy.url, c.comfy.unet), true, None),
        ImageMode::Online => {
            let o = p.catalogue.online(&c.online_provider);
            let has_key = fsw_ai::keys::masked(&format!("images-{}", c.online_provider)).is_some();
            (
                o.map(|o| format!("{} {}", o.name, o.model)).unwrap_or_else(|| "Online".into()),
                has_key,
                (!has_key).then(|| "Add your key in the studio settings.".to_string()),
            )
        }
    };
    EngineView { mode: c.mode, label, ready, can_edit: c.can_edit(&p.catalogue), hint }
}

fn kit(k: &fsw_core::model::Kit) -> KitView {
    KitView { primary: k.primary.clone(), secondary: k.secondary.clone(), pattern: k.pattern }
}

struct Ctx {
    seed: u64,
    name: String,
    role: String,
    club: Option<ClubLook>,
    look: Option<FaceLook>,
}

fn context(app: &AppState, target: Target) -> Result<Ctx, String> {
    let w = app.world.lock().map_err(|e| e.to_string())?;
    let world = w.as_ref().ok_or("No world is loaded")?;
    let c = app.career.lock().map_err(|e| e.to_string())?;
    let career = c.as_ref();
    let look_of = |a: &fsw_core::model::Appearance| FaceLook {
        skin_tone: a.skin_tone,
        hair_style: a.hair_style.clone(),
        hair_colour: a.hair_colour.clone(),
        build: a.build,
        face_seed: a.face_seed,
    };
    let (name, role, club, look) = match target {
        Target::User => ("You".to_string(), "Your own portrait".to_string(), career.map(|c| c.club_id), None),
        Target::Player(i) => {
            let p = world.player(i).ok_or("No such player")?;
            (p.person.full_name(), "Player".into(), p.club_id, Some(look_of(&p.appearance)))
        }
        Target::Staff(i) => {
            let s = world.staff.iter().find(|s| s.id == i).ok_or("No such staff member")?;
            (s.person.full_name(), s.role.title().to_string(), s.club_id, Some(look_of(&s.appearance)))
        }
        Target::Owner(i) => {
            let o = world.owner(i).ok_or("No such owner")?;
            (o.person.full_name(), "Owner".into(), world.clubs.iter().find(|c| c.owner_id == i).map(|c| c.id), Some(look_of(&o.appearance)))
        }
        Target::Agent(i) => (world.agents.iter().find(|a| a.id == i).ok_or("No such agent")?.person.full_name(), "Agent".into(), None, None),
        Target::Journalist(i) => {
            (world.journalists.iter().find(|j| j.id == i).ok_or("No such journalist")?.person.full_name(), "Journalist".into(), None, None)
        }
        Target::Referee(i) => (world.referees.iter().find(|r| r.id == i).ok_or("No such referee")?.person.full_name(), "Referee".into(), None, None),
        Target::Club(i) => (world.club(i).ok_or("No such club")?.name.clone(), "Club".into(), Some(i), None),
        Target::Sponsor(i) => {
            let s = career.and_then(|c| c.commercial.sponsor(i)).ok_or("No such company")?;
            (s.name.clone(), format!("{} company", s.industry), None, None)
        }
    };
    // Agents, reporters and referees wear the career club's kit in edits.
    let club = club.or(career.map(|c| c.club_id)).and_then(|id| world.club(id)).map(|c| ClubLook {
        id: c.id,
        name: c.name.clone(),
        code: c.code.clone(),
        crest: crest_seed32(c.crest_seed),
        home: kit(&c.home_kit),
        away: kit(&c.away_kit),
        sponsor: studio::shirt_sponsor(world, career, c.id),
    });
    Ok(Ctx { seed: world.meta.seed, name, role, club, look })
}

fn view(p: &PortraitState, app: &AppState, target: Target) -> Result<StudioView, String> {
    let ctx = context(app, target)?;
    let dir = dir_for(p, ctx.seed, target);
    let lib = load(&dir);
    let brand = match target {
        Target::Club(club) => {
            let w = app.world.lock().map_err(|e| e.to_string())?;
            let c = app.career.lock().map_err(|e| e.to_string())?;
            let world = w.as_ref().ok_or("No world is loaded")?;
            studio::brand_steps(world, c.as_ref(), club)
                .into_iter()
                .map(|(label, part)| match part {
                    Some(b) => BrandStep {
                        label: label.into(),
                        done: load(&dir_for(p, ctx.seed, b.target)).chosen(b.slot).is_some(),
                        target: Some(b.target),
                        slot: b.slot.into(),
                        name: b.name,
                    },
                    None => BrandStep { label: label.into(), target: None, slot: String::new(), name: "No sponsor yet".into(), done: false },
                })
                .collect()
        }
        _ => Vec::new(),
    };
    Ok(StudioView {
        brand,
        target,
        name: ctx.name,
        role: ctx.role,
        presets: studio::presets(target),
        styles: studio::STYLES.to_vec(),
        recipes: studio::recipes(target),
        slots: studio::slots(target),
        pictures: lib.pictures.iter().map(|pic| PictureView { thumb: thumb(&dir, &pic.id), pic: pic.clone() }).collect(),
        chosen: lib.chosen.clone(),
        engine: engine(p),
        style: p.config().style,
        quality: p.config().quality,
        custom: p.config().advanced.on,
        club: ctx.club,
        look: ctx.look,
    })
}

#[tauri::command(async)]
pub fn studio_open(p: State<PortraitState>, app: State<AppState>, target: Target) -> Result<StudioView, String> {
    view(&p, &app, target)
}

/// The full-size picture.
#[tauri::command(async)]
pub fn studio_image(p: State<PortraitState>, app: State<AppState>, target: Target, id: String) -> Result<String, String> {
    let seed = context(&app, target)?.seed;
    let bytes = std::fs::read(dir_for(&p, seed, target).join(format!("{id}.png"))).map_err(|_| "That picture is missing from the disk.".to_string())?;
    Ok(data_url(&bytes))
}

#[derive(Serialize)]
pub struct Art {
    url: String,
    focus: (u8, u8),
}

/// The picture in a slot as a thumbnail (crests, kits, faces around the
/// game), or the full picture for big places such as banners.
#[tauri::command(async)]
pub fn studio_art(p: State<PortraitState>, app: State<AppState>, target: Target, slot: String, full: Option<bool>) -> Result<Option<Art>, String> {
    let Ok(ctx) = context(&app, target) else { return Ok(None) };
    let dir = dir_for(&p, ctx.seed, target);
    let lib = load(&dir);
    let Some(pic) = lib.chosen(&slot) else { return Ok(None) };
    let url = if full.unwrap_or(false) { std::fs::read(dir.join(format!("{}.png", pic.id))).ok().map(|b| data_url(&b)) } else { thumb(&dir, &pic.id) };
    Ok(url.map(|url| Art { url, focus: pic.focus }))
}

/// Holds the studio's one-at-a-time lock and lets it go when dropped.
struct Busy<'a>(&'a AtomicBool);

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

impl StudioState {
    /// A picture is being drawn right now.
    pub(crate) fn drawing(&self) -> bool {
        self.busy.load(Ordering::SeqCst)
    }
}

fn claim(s: &StudioState) -> Result<Busy<'_>, String> {
    if s.busy.swap(true, Ordering::SeqCst) {
        return Err("The studio is already drawing a picture. It will be ready in a moment.".into());
    }
    s.cancel.store(false, Ordering::SeqCst);
    Ok(Busy(&s.busy))
}

/// Draws one picture, reporting progress, and stops at once on Cancel
/// (dropping the render kills the engine or drops the request).
async fn draw(p: &PortraitState, s: &StudioState, handle: &tauri::AppHandle, config: &ImageConfig, job: &ImageJob) -> Result<Vec<u8>, String> {
    let stop = s.wake.notified();
    tokio::pin!(stop);
    stop.as_mut().enable();
    if s.cancel.load(Ordering::SeqCst) {
        return Err(CANCELLED.into());
    }
    let on_step = |st| s.step(handle, st);
    let ai = handle.state::<crate::ai::AiState>();
    let voice = handle.state::<crate::voice::VoiceState>();
    tokio::select! {
        r = portraits::render(p, &ai, &voice, config, job, &on_step) => r,
        _ = &mut stop => Err(CANCELLED.into()),
    }
}

/// A side scaled for the quality, in the multiples of 64 the models like.
fn scaled(v: u32, scale: f32) -> u32 {
    (((v as f32 * scale) / 64.0).round() as u32).clamp(4, 32) * 64
}

/// The job for a prompt at a quality: its size, steps and the player's
/// own settings.
fn job_for(config: &ImageConfig, quality: Quality, prompt: String, negative: &str, seed: u32, size: (u32, u32), refs: Vec<Vec<u8>>) -> ImageJob {
    let (scale, tune) = config.tune(quality);
    let a = &config.advanced;
    let seed = if a.on { a.seed.unwrap_or(seed) } else { seed };
    let negative = if a.on && !a.negative.trim().is_empty() { format!("{negative}, {}", a.negative.trim()) } else { negative.to_string() };
    ImageJob { prompt, negative, seed, width: Some(scaled(size.0, scale)), height: Some(scaled(size.1, scale)), refs, tune }
}

/// Stops the picture being drawn.
#[tauri::command(async)]
pub async fn studio_cancel(p: State<'_, PortraitState>, s: State<'_, StudioState>) -> Result<(), String> {
    s.cancel.store(true, Ordering::SeqCst);
    s.wake.notify_waiters();
    // Servers keep going after the request is dropped: ask them to stop too.
    let c = p.config();
    let url = match c.mode {
        ImageMode::External => Some(format!("{}/sdapi/v1/interrupt", c.external_url.trim_end_matches('/'))),
        ImageMode::Comfy => Some(format!("{}/interrupt", c.comfy.url.trim_end_matches('/'))),
        _ => None,
    };
    if let Some(u) = url {
        let _ = p.http.post(u).timeout(std::time::Duration::from_secs(5)).send().await;
    }
    Ok(())
}

/// Remembers the studio's quality and style choices.
#[tauri::command(async)]
pub fn studio_prefs(p: State<PortraitState>, quality: Option<Quality>, style: Option<String>) -> Result<(), String> {
    p.update_config(|c| {
        if let Some(q) = quality {
            c.quality = q;
        }
        if let Some(st) = style {
            c.style = st;
        }
    })
}

fn model_label(p: &PortraitState) -> String {
    p.config().model_label(&p.catalogue)
}

/// Draws `count` new pictures of a kind.
#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
pub async fn studio_generate(
    handle: tauri::AppHandle,
    p: State<'_, PortraitState>,
    app: State<'_, AppState>,
    s: State<'_, StudioState>,
    target: Target,
    kind: String,
    style: String,
    extra: String,
    count: u32,
    quality: Option<Quality>,
) -> Result<StudioView, String> {
    let _busy = claim(&s)?;
    let ctx = context(&app, target)?;
    let seed = ctx.seed;
    let base = {
        let w = app.world.lock().map_err(|e| e.to_string())?;
        let c = app.career.lock().map_err(|e| e.to_string())?;
        let world = w.as_ref().ok_or("No world is loaded")?;
        // A fresh variation each time: count what is already in the gallery.
        let have = load(&dir_for(&p, seed, target)).pictures.iter().filter(|x| x.kind == kind).count() as u32;
        (0..count.clamp(1, 4))
            .map(|n| studio::prompt(world, c.as_ref(), target, &kind, &style, &extra, have + n).ok_or("That kind of picture is not available here."))
            .collect::<Result<Vec<_>, _>>()?
    };
    let what = studio::presets(target).into_iter().find(|x| x.key == kind).map(|x| x.label.to_string()).unwrap_or_else(|| "Picture".into());
    let config = p.config();
    let quality = quality.unwrap_or(config.quality);
    let total = base.len() as u32;
    let mut last_err = None;
    let mut made = None;
    let face = face_ref(&p, &config, seed, target);
    // Club kits are drawn by the game with the real crest and logos; scenes
    // get the logos as reference pictures when the engine takes them.
    let brand = brand_for(&p, &app, &config, seed, target, &kind)?;
    for (i, pr) in base.into_iter().enumerate() {
        if s.cancel.load(Ordering::SeqCst) {
            break;
        }
        let one = One { target, name: &ctx.name, what: &what, kind: &kind, picture: i as u32 + 1, pictures: total };
        let result = match &brand {
            Some(Brand::Kit { png, refs: false, .. }) => keep_drawn(&p, seed, &one, png, &pr),
            Some(Brand::Kit { png, prompt, refs: true }) => {
                make_picture_with(&handle, &p, &s, &config, quality, &one, pr.clone(), prompt.clone(), vec![png.clone()]).await
            }
            Some(Brand::Scene { logos, words }) => {
                let prompt = format!("{}{words}", pr.prompt);
                make_picture_with(&handle, &p, &s, &config, quality, &one, pr.clone(), prompt, logos.clone()).await
            }
            None => make_picture(&handle, &p, &s, &config, quality, &one, pr, face.as_deref()).await,
        };
        match result {
            Ok(id) => made = Some(id),
            Err(e) => {
                let stop = e == CANCELLED;
                last_err = Some(e);
                if stop {
                    break;
                }
            }
        }
    }
    let outcome = match (&made, &last_err) {
        (None, Some(e)) => Err(e.clone()),
        _ => Ok(made.clone()),
    };
    s.finish(&handle, &outcome);
    let _ = handle.emit("studio-changed", target);
    let v = view(&p, &app, target)?;
    match last_err {
        Some(e) if v.pictures.is_empty() || total == 1 => Err(e),
        _ => Ok(v),
    }
}

/// One picture in a run: whose, what kind, and its place in the run.
struct One<'a> {
    target: Target,
    name: &'a str,
    what: &'a str,
    kind: &'a str,
    picture: u32,
    pictures: u32,
}

/// Words that ask an edit model to keep the person in the reference photo.
const KEEP_FACE: &str = "Use the person in the reference photo: keep their face, hair, skin tone and build exactly as they are. ";
/// The same for a group photo: reference photo 1 is the main person.
const KEEP_FACES: &str = "Use the people in the reference photos: the main person is the one in reference photo 1, and each other person named \
below by a reference photo number is the person in that photo. Keep every face, hair, skin tone and build exactly as they are. ";

/// Whether the engine draws from reference pictures: an edit model on this
/// PC, ComfyUI or an online service.
fn takes_refs(p: &PortraitState, config: &ImageConfig) -> bool {
    match config.mode {
        ImageMode::Local => config.can_edit(&p.catalogue),
        ImageMode::Comfy | ImageMode::Online => true,
        ImageMode::External | ImageMode::Off => false,
    }
}

/// How a club picture carries the club's brand.
enum Brand {
    /// A kit: the game's flat drawing with the logos on it; the engine only
    /// makes it a photo (or, when it cannot take references, the drawing is the picture).
    Kit { png: Vec<u8>, prompt: String, refs: bool },
    /// A scene with logos the engine should put in (reference pictures).
    Scene { logos: Vec<Vec<u8>>, words: String },
}

fn brand_for(p: &PortraitState, app: &AppState, config: &ImageConfig, seed: u64, target: Target, kind: &str) -> Result<Option<Brand>, String> {
    let Target::Club(club) = target else { return Ok(None) };
    let (plan, scene) = {
        let w = app.world.lock().map_err(|e| e.to_string())?;
        let c = app.career.lock().map_err(|e| e.to_string())?;
        let world = w.as_ref().ok_or("No world is loaded")?;
        (studio::kit_plan(world, c.as_ref(), club, kind), studio::scene_logos(world, c.as_ref(), club, kind))
    };
    let refs = takes_refs(p, config);
    if let Some((kit, parts)) = plan {
        let (png, missing) = brand::flat_kit(p, seed, &kit, &parts)?;
        return Ok(Some(Brand::Kit { png, prompt: studio::kit_photo_prompt(kind, &missing), refs }));
    }
    if !refs || scene.is_empty() {
        return Ok(None);
    }
    let mut logos = Vec::new();
    let mut have = Vec::new();
    for part in &scene {
        if let Some(b) = brand::picture(p, seed, part.target, part.slot).and_then(|b| to_png(&b, 768).ok()) {
            logos.push(b.0);
            have.push(part);
        }
    }
    if logos.is_empty() {
        return Ok(None);
    }
    Ok(Some(Brand::Scene { words: studio::scene_logo_words(&have, 1, kind), logos }))
}

/// The person's own profile picture (the chosen face, else their newest
/// portrait) as a reference, so new pictures look like them. Only for
/// engines that draw from reference pictures: an edit model on this PC,
/// ComfyUI or an online service.
fn face_ref(p: &PortraitState, config: &ImageConfig, seed: u64, target: Target) -> Option<Vec<u8>> {
    if target.is_club() {
        return None;
    }
    if !takes_refs(p, config) {
        return None;
    }
    let bytes = profile_face(p, seed, target)?;
    to_png(&bytes, 1024).ok().map(|x| x.0)
}

/// The face the game shows for someone, in the same order as `portrait_get`:
/// the studio's profile picture (drawn or uploaded), then the portrait from
/// the older portrait queue, then the newest studio portrait. None means
/// the game only has drawn art or nothing, so pictures follow the description.
fn profile_face(p: &PortraitState, seed: u64, target: Target) -> Option<Vec<u8>> {
    let dir = dir_for(p, seed, target);
    let lib = load(&dir);
    let read = |id: &str| std::fs::read(dir.join(format!("{id}.png"))).ok();
    if let Some(bytes) = lib.chosen("face").and_then(|pic| read(&pic.id)) {
        return Some(bytes);
    }
    let subject = match target {
        Target::Player(i) => Some(Subject::Player(i)),
        Target::Staff(i) => Some(Subject::Staff(i)),
        Target::Owner(i) => Some(Subject::Owner(i)),
        _ => None,
    };
    if let Some(bytes) = subject.and_then(|s| std::fs::read(p.cache_dir(seed).join(format!("{}.png", s.key()))).ok()) {
        return Some(bytes);
    }
    lib.pictures.iter().find(|x| x.kind == "portrait").and_then(|pic| read(&pic.id))
}

/// Draws one picture and keeps it in the gallery; returns its id. With a
/// face reference the engine keeps the person's likeness.
#[allow(clippy::too_many_arguments)]
async fn make_picture(
    handle: &tauri::AppHandle,
    p: &PortraitState,
    s: &StudioState,
    config: &ImageConfig,
    quality: Quality,
    one: &One<'_>,
    pr: studio::Prompt,
    face: Option<&[u8]>,
) -> Result<String, String> {
    let (prompt, refs) = match face {
        Some(f) => (format!("{KEEP_FACE}{}", pr.prompt), vec![f.to_vec()]),
        None => (pr.prompt.clone(), vec![]),
    };
    make_picture_with(handle, p, s, config, quality, one, pr, prompt, refs).await
}

/// [`make_picture`] with the final words and reference pictures given.
#[allow(clippy::too_many_arguments)]
async fn make_picture_with(
    handle: &tauri::AppHandle,
    p: &PortraitState,
    s: &StudioState,
    config: &ImageConfig,
    quality: Quality,
    one: &One<'_>,
    pr: studio::Prompt,
    prompt: String,
    refs: Vec<Vec<u8>>,
) -> Result<String, String> {
    s.set(
        handle,
        Some(StudioJob {
            target: one.target,
            name: one.name.to_string(),
            what: one.what.to_string(),
            picture: one.picture,
            pictures: one.pictures,
            phase: Phase::Loading,
            done: 0,
            total: 0,
            eta_secs: None,
            started: now().0,
        }),
    );
    let job = job_for(config, quality, prompt.clone(), &pr.negative, pr.seed, (pr.width, pr.height), refs);
    let bytes = draw(p, s, handle, config, &job).await?;
    let (secs, ms) = now();
    let seed = p_seed(handle)?;
    let pic = Picture {
        id: studio::new_id(ms, &format!("{}{}", pr.seed, one.picture)),
        kind: one.kind.to_string(),
        source: Source::Generated,
        prompt,
        model: model_label(p),
        seed: job.seed,
        width: job.width.unwrap_or(pr.width),
        height: job.height.unwrap_or(pr.height),
        created: secs,
        parent: None,
        focus: (50, 35),
        favourite: false,
    };
    let id = pic.id.clone();
    keep(&dir_for(p, seed, one.target), one.target, &bytes, pic)?;
    Ok(id)
}

/// Keeps the game's own flat kit drawing as the picture (no engine that
/// takes references, so this is the most faithful kit there is).
fn keep_drawn(p: &PortraitState, seed: u64, one: &One<'_>, png: &[u8], pr: &studio::Prompt) -> Result<String, String> {
    let (secs, ms) = now();
    let pic = Picture {
        id: studio::new_id(ms, &format!("{}{}drawn", pr.seed, one.picture)),
        kind: one.kind.to_string(),
        source: Source::Generated,
        prompt: "Drawn by the game from the kit designer, with the crest and sponsors' logos.".into(),
        model: "The game's kit drawing".into(),
        seed: pr.seed,
        width: 1024,
        height: 1024,
        created: secs,
        parent: None,
        focus: (50, 45),
        favourite: false,
    };
    let id = pic.id.clone();
    keep(&dir_for(p, seed, one.target), one.target, png, pic)?;
    Ok(id)
}

/// The loaded world's seed (where its pictures live).
fn p_seed(handle: &tauri::AppHandle) -> Result<u64, String> {
    let app = handle.state::<AppState>();
    let w = app.world.lock().map_err(|e| e.to_string())?;
    Ok(w.as_ref().ok_or("No world is loaded")?.meta.seed)
}

/// Draws a Kickfeed photo with the studio's engine, one at a time like
/// every studio picture, and shows on the studio's progress card. Returns
/// the PNG, capped at 1280 px.
pub(crate) async fn feed_picture(
    handle: &tauri::AppHandle,
    p: &PortraitState,
    app: &AppState,
    s: &StudioState,
    target: Target,
    preset: &str,
    scene: &str,
    with: &[Target],
    variation: u32,
) -> Result<Vec<u8>, String> {
    let _busy = claim(s)?;
    let ctx = context(app, target)?;
    let config = p.config();
    // Kickfeed photos of people start from their profile pictures: the
    // author's first, then each person with them who has one.
    let face = face_ref(p, &config, ctx.seed, target);
    let mut refs: Vec<Vec<u8>> = face.into_iter().collect();
    let mut drawn: Vec<Target> = Vec::new();
    let mut described: Vec<Target> = Vec::new();
    for t in with {
        match face_ref(p, &config, ctx.seed, *t) {
            Some(f) if !refs.is_empty() => {
                refs.push(f);
                drawn.push(*t);
            }
            _ => described.push(*t),
        }
    }
    let pr = {
        let w = app.world.lock().map_err(|e| e.to_string())?;
        let c = app.career.lock().map_err(|e| e.to_string())?;
        let world = w.as_ref().ok_or("No world is loaded")?;
        let kind = if studio::presets(target).iter().any(|x| x.key == preset) {
            preset.to_string()
        } else {
            studio::presets(target).first().map(|x| x.key.to_string()).ok_or("Nothing to draw for this post.")?
        };
        let mut pr = studio::prompt(world, c.as_ref(), target, &kind, "photo", scene, variation).ok_or("Nothing to draw for this post.")?;
        // The others: those with a face reference by number, the rest in words.
        let others = format!("{}{}", studio::companions(world, c.as_ref(), &drawn, Some(2)), studio::companions(world, c.as_ref(), &described, None));
        if !others.is_empty() {
            pr.prompt = format!("{}{others}", pr.prompt);
        }
        pr
    };
    s.set(
        handle,
        Some(StudioJob {
            target,
            name: ctx.name.clone(),
            what: "Kickfeed photo".into(),
            picture: 1,
            pictures: 1,
            phase: Phase::Loading,
            done: 0,
            total: 0,
            eta_secs: None,
            started: now().0,
        }),
    );
    let prompt = match refs.len() {
        0 => pr.prompt.clone(),
        1 => format!("{KEEP_FACE}{}", pr.prompt),
        _ => format!("{KEEP_FACES}{}", pr.prompt),
    };
    let job = job_for(&config, config.quality, prompt, &pr.negative, pr.seed, (pr.width, pr.height), refs);
    let out = draw(p, s, handle, &config, &job).await.and_then(|bytes| to_png(&bytes, 1280).map(|x| x.0));
    s.finish(handle, &out.as_ref().map(|_| None).map_err(|e| e.clone()));
    out
}

/// A Kickfeed photo also goes into the gallery of everyone in it (kind
/// "kickfeed"), so it shows in the image studio and can be picked as a
/// profile picture. Only people get one: club accounts keep theirs in the feed.
pub(crate) fn keep_feed_photo(p: &PortraitState, seed: u64, people: &[Target], png: &[u8], scene: &str, post: u32) {
    let (secs, ms) = now();
    for (i, t) in people.iter().enumerate() {
        if matches!(t, Target::Club(_)) {
            continue;
        }
        let pic = Picture {
            id: studio::new_id(ms + i as u128, &format!("kf{post}")),
            kind: "kickfeed".to_string(),
            source: Source::Generated,
            prompt: format!("Kickfeed post {post}: {scene}"),
            model: model_label(p),
            seed: post,
            width: 0,
            height: 0,
            created: secs,
            parent: None,
            focus: (50, 35),
            favourite: false,
        };
        let _ = keep(&dir_for(p, seed, *t), *t, png, pic);
    }
}

/// Why a Kickfeed photo of someone may not look like them: None when the
/// image setup uses their profile picture as the reference.
pub(crate) fn likeness_note(p: &PortraitState, seed: u64, target: Target) -> Option<String> {
    let config = p.config();
    let takes_refs = match config.mode {
        ImageMode::Local => config.can_edit(&p.catalogue),
        ImageMode::Comfy | ImageMode::Online => true,
        ImageMode::External | ImageMode::Off => false,
    };
    if !takes_refs {
        return Some(
            "Your image setup draws from words only, so photos follow the written description, not the profile picture. For a close likeness, pick a model that can edit pictures (such as Qwen-Image-Edit), ComfyUI or online in the image studio settings."
                .into(),
        );
    }
    if matches!(target, Target::Club(_)) {
        return None;
    }
    if profile_face(p, seed, target).is_none() {
        return Some(
            "No profile picture yet, so this photo follows the written description. Make one in the image studio and later photos keep that face.".into(),
        );
    }
    if config.quality == Quality::Draft || config.lightning {
        return Some("Draft quality and fast mode keep less of the face. Standard or High quality keeps the likeness better.".into());
    }
    None
}

/// Where Kickfeed photos are kept for a world.
pub(crate) fn feed_dir(p: &PortraitState, seed: u64) -> PathBuf {
    p.dir.join("kickfeed").join(seed.to_string())
}

/// A stored PNG as a data URL.
pub(crate) fn png_url(bytes: &[u8]) -> String {
    data_url(bytes)
}

/// Draws a created picture again at high quality: the same words and seed,
/// bigger and with more steps. The new picture keeps the old one as its
/// parent, so the studio can compare them.
#[tauri::command(async)]
pub async fn studio_improve(
    handle: tauri::AppHandle,
    p: State<'_, PortraitState>,
    app: State<'_, AppState>,
    s: State<'_, StudioState>,
    target: Target,
    id: String,
) -> Result<StudioView, String> {
    let _busy = claim(&s)?;
    let ctx = context(&app, target)?;
    let dir = dir_for(&p, ctx.seed, target);
    let src = load(&dir).get(&id).cloned().ok_or("That picture is no longer in the gallery.")?;
    if src.source != Source::Generated {
        return Err("Only created pictures can be redrawn. Edit this one instead.".into());
    }
    let preset = studio::presets(target).into_iter().find(|x| x.key == src.kind);
    let size = preset.as_ref().map(|x| (x.width, x.height)).unwrap_or((832, 1024));
    let what = format!("{} (high quality)", preset.as_ref().map(|x| x.label.to_string()).unwrap_or_else(|| "Picture".into()));
    let config = p.config();
    let (secs, _) = now();
    s.set(
        &handle,
        Some(StudioJob {
            target,
            name: ctx.name.clone(),
            what,
            picture: 1,
            pictures: 1,
            phase: Phase::Loading,
            done: 0,
            total: 0,
            eta_secs: None,
            started: secs,
        }),
    );
    let job = job_for(&config, Quality::High, src.prompt.clone(), studio::NEGATIVE, src.seed, size, vec![]);
    let bytes = match draw(&p, &s, &handle, &config, &job).await {
        Ok(b) => b,
        Err(e) => {
            s.finish(&handle, &Err(e.clone()));
            return Err(e);
        }
    };
    let (secs, ms) = now();
    let pic = Picture {
        id: studio::new_id(ms, &format!("{}hq", src.id)),
        kind: src.kind.clone(),
        source: Source::Generated,
        prompt: src.prompt.clone(),
        model: model_label(&p),
        seed: job.seed,
        width: job.width.unwrap_or(size.0),
        height: job.height.unwrap_or(size.1),
        created: secs,
        parent: Some(src.id.clone()),
        focus: src.focus,
        favourite: false,
    };
    let new_id = pic.id.clone();
    let kept = keep(&dir, target, &bytes, pic);
    s.finish(&handle, &kept.as_ref().map(|_| Some(new_id)).map_err(|e| e.clone()));
    kept?;
    let _ = handle.emit("studio-changed", target);
    view(&p, &app, target)
}

/// Edits a picture with a recipe. `source` is a gallery picture's id, or
/// `source_data` a picture sent by the UI (such as the drawn face). `refs`
/// are the recipe's extra pictures (kit, crest) as data URLs.
#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
pub async fn studio_edit(
    handle: tauri::AppHandle,
    p: State<'_, PortraitState>,
    app: State<'_, AppState>,
    s: State<'_, StudioState>,
    target: Target,
    source: Option<String>,
    source_data: Option<String>,
    recipe: String,
    extra: String,
    refs: Vec<String>,
    kind: Option<String>,
    quality: Option<Quality>,
) -> Result<StudioView, String> {
    let _busy = claim(&s)?;
    let config = p.config();
    if !config.can_edit(&p.catalogue) {
        return Err("Editing needs an edit model. Pick Qwen-Image-Edit-2511 (or ComfyUI, an image server or an online service) in the studio settings.".into());
    }
    let seed = context(&app, target)?.seed;
    let dir = dir_for(&p, seed, target);
    let lib = load(&dir);
    let (src_bytes, parent, src_pic) = match (&source, &source_data) {
        (Some(id), _) => {
            let pic = lib.get(id).cloned().ok_or("That picture is no longer in the gallery.")?;
            (std::fs::read(dir.join(format!("{id}.png"))).map_err(|e| e.to_string())?, Some(id.clone()), Some(pic))
        }
        (None, Some(d)) => (to_png(&decode_data_url(d)?, 1024)?.0, None, None),
        _ => return Err("Pick a picture to edit first.".into()),
    };
    let instruction = {
        let w = app.world.lock().map_err(|e| e.to_string())?;
        let c = app.career.lock().map_err(|e| e.to_string())?;
        studio::edit_prompt(w.as_ref().ok_or("No world is loaded")?, c.as_ref(), target, &recipe, &extra).ok_or("Say what to change first.")?
    };
    let mut pics = vec![to_png(&src_bytes, 1024)?.0];
    for r in &refs {
        pics.push(to_png(&decode_data_url(r)?, 1024)?.0);
    }
    let (w, h) = src_pic.as_ref().map(|x| (x.width, x.height)).unwrap_or((832, 1024));
    // Keep the shape, at about a megapixel before the quality scales it.
    let scale = ((1024.0 * 1024.0) / (w.max(1) as f64 * h.max(1) as f64)).sqrt();
    let base = ((w as f64 * scale) as u32, (h as f64 * scale) as u32);
    let quality = quality.unwrap_or(config.quality);
    let (secs, ms) = now();
    let job_seed = (ms as u32) ^ 0x5eed;
    let recipe_label = studio::recipes(target).into_iter().find(|x| x.key == recipe).map(|x| x.label.to_string()).unwrap_or_else(|| "Edit".into());
    let name = context(&app, target)?.name;
    s.set(
        &handle,
        Some(StudioJob {
            target,
            name,
            what: format!("{recipe_label} (edit)"),
            picture: 1,
            pictures: 1,
            phase: Phase::Loading,
            done: 0,
            total: 0,
            eta_secs: None,
            started: secs,
        }),
    );
    let job = job_for(&config, quality, instruction.clone(), studio::NEGATIVE, job_seed, base, pics);
    let bytes = match draw(&p, &s, &handle, &config, &job).await {
        Ok(b) => b,
        Err(e) => {
            s.finish(&handle, &Err(e.clone()));
            return Err(e);
        }
    };
    let pic = Picture {
        id: studio::new_id(ms, &instruction),
        kind: kind.or(src_pic.map(|x| x.kind)).unwrap_or_else(|| "edit".into()),
        source: Source::Edited,
        prompt: instruction,
        model: model_label(&p),
        seed: job.seed,
        width: job.width.unwrap_or(0),
        height: job.height.unwrap_or(0),
        created: secs,
        parent,
        focus: (50, 35),
        favourite: false,
    };
    let id = pic.id.clone();
    let kept = keep(&dir, target, &bytes, pic);
    s.finish(&handle, &kept.as_ref().map(|_| Some(id)).map_err(|e| e.clone()));
    kept?;
    let _ = handle.emit("studio-changed", target);
    view(&p, &app, target)
}

/// Adds the player's own picture. `kind` says what it is ("portrait",
/// "crest", "kit_home"...); a first picture of a kind fills its slot.
#[tauri::command(async)]
pub fn studio_upload(
    p: State<PortraitState>,
    app: State<AppState>,
    target: Target,
    kind: String,
    data: String,
    compress: Option<bool>,
) -> Result<StudioView, String> {
    let bytes = decode_data_url(&data)?;
    if bytes.len() > MAX_UPLOAD {
        return Err("That picture is too big to read (25 MB at most).".into());
    }
    // Pictures are kept at 1 MB at most; a bigger one is shrunk only when
    // the player said yes.
    if bytes.len() > MAX_STORED && compress != Some(true) {
        return Err(format!("That picture is {:.1} MB; pictures can be 1 MB at most.", bytes.len() as f64 / 1_048_576.0));
    }
    let seed = context(&app, target)?.seed;
    let (secs, ms) = now();
    let pic = Picture {
        id: studio::new_id(ms, &format!("upload{}", bytes.len())),
        kind,
        source: Source::Uploaded,
        prompt: String::new(),
        model: "upload".into(),
        seed: 0,
        width: 0,
        height: 0,
        created: secs,
        parent: None,
        focus: (50, 35),
        favourite: false,
    };
    keep(&dir_for(&p, seed, target), target, &bytes, pic)?;
    view(&p, &app, target)
}

/// Puts a picture in a slot (profile picture, crest, home kit...), or clears it.
#[tauri::command(async)]
pub fn studio_choose(
    handle: tauri::AppHandle,
    p: State<PortraitState>,
    app: State<AppState>,
    target: Target,
    slot: String,
    id: Option<String>,
) -> Result<StudioView, String> {
    let seed = context(&app, target)?.seed;
    let dir = dir_for(&p, seed, target);
    let mut lib = load(&dir);
    lib.choose(&slot, id.as_deref())?;
    store(&dir, &lib)?;
    let _ = handle.emit("studio-changed", target);
    view(&p, &app, target)
}

#[tauri::command(async)]
pub fn studio_delete(handle: tauri::AppHandle, p: State<PortraitState>, app: State<AppState>, target: Target, id: String) -> Result<StudioView, String> {
    let seed = context(&app, target)?.seed;
    let dir = dir_for(&p, seed, target);
    let mut lib = load(&dir);
    if lib.remove(&id) {
        remove_files(&dir, &id);
        store(&dir, &lib)?;
        let _ = handle.emit("studio-changed", target);
    }
    view(&p, &app, target)
}

/// Stars a picture (kept forever) or moves where it is centred when cropped.
#[tauri::command(async)]
pub fn studio_update(
    handle: tauri::AppHandle,
    p: State<PortraitState>,
    app: State<AppState>,
    target: Target,
    id: String,
    favourite: Option<bool>,
    focus: Option<(u8, u8)>,
) -> Result<StudioView, String> {
    let seed = context(&app, target)?.seed;
    let dir = dir_for(&p, seed, target);
    let mut lib = load(&dir);
    let pic = lib.get_mut(&id).ok_or("That picture is no longer in the gallery.")?;
    if let Some(f) = favourite {
        pic.favourite = f;
    }
    if let Some((x, y)) = focus {
        pic.focus = (x.min(100), y.min(100));
    }
    store(&dir, &lib)?;
    let _ = handle.emit("studio-changed", target);
    view(&p, &app, target)
}

/// Saves a copy of a picture where the player chooses. Returns the path, or
/// `None` when they cancel.
#[tauri::command(async)]
pub async fn studio_export(
    app_handle: tauri::AppHandle,
    p: State<'_, PortraitState>,
    app: State<'_, AppState>,
    target: Target,
    id: String,
) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let ctx = context(&app, target)?;
    let src = dir_for(&p, ctx.seed, target).join(format!("{id}.png"));
    let name: String = ctx.name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let head = std::fs::read(&src).map(|b| b.into_iter().take(4).collect::<Vec<u8>>()).unwrap_or_default();
    let (ext, label) = if mime(&head) == "image/jpeg" { ("jpg", "JPEG") } else { ("png", "PNG") };
    let Some(path) = app_handle.dialog().file().set_file_name(format!("{name}-{id}.{ext}")).add_filter(label, &[ext]).blocking_save_file() else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|e| e.to_string())?;
    std::fs::copy(&src, &path).map_err(|e| format!("Could not save the copy: {e}"))?;
    Ok(Some(path.display().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny_jpeg() -> Vec<u8> {
        let img = image::RgbImage::from_fn(3000, 1500, |x, _| image::Rgb([(x % 255) as u8, 40, 90]));
        let mut out = Vec::new();
        image::DynamicImage::ImageRgb8(img).write_to(&mut Cursor::new(&mut out), image::ImageFormat::Jpeg).unwrap();
        out
    }

    #[test]
    fn the_profile_picture_the_game_shows_is_the_likeness() {
        let root = std::env::temp_dir().join(format!("fsw-face-{}", now().1));
        let p = PortraitState::new(root.clone());
        let (seed, target) = (7, Target::Player(3));
        // Nothing yet: pictures follow the description.
        assert!(profile_face(&p, seed, target).is_none());
        // A face from the older portrait queue counts.
        let cache = p.cache_dir(seed);
        std::fs::create_dir_all(&cache).unwrap();
        std::fs::write(cache.join(format!("{}.png", Subject::Player(3).key())), b"old").unwrap();
        assert_eq!(profile_face(&p, seed, target).as_deref(), Some(&b"old"[..]));
        // The studio's profile picture (drawn or uploaded) comes first.
        let dir = dir_for(&p, seed, target);
        let pic = Picture {
            id: "up".into(),
            kind: "upload".into(),
            source: Source::Uploaded,
            prompt: String::new(),
            model: String::new(),
            seed: 0,
            width: 0,
            height: 0,
            created: 0,
            parent: None,
            focus: (50, 35),
            favourite: false,
        };
        let mut lib = Library::default();
        lib.add(target, pic);
        lib.choose("face", Some("up")).unwrap();
        store(&dir, &lib).unwrap();
        std::fs::write(dir.join("up.png"), b"mine").unwrap();
        assert_eq!(profile_face(&p, seed, target).as_deref(), Some(&b"mine"[..]));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn uploads_become_capped_pngs_with_thumbnails() {
        let dir = std::env::temp_dir().join(format!("fsw-studio-{}", now().1));
        let target = Target::Club(4);
        let pic = Picture {
            id: "abc".into(),
            kind: "crest".into(),
            source: Source::Uploaded,
            prompt: String::new(),
            model: String::new(),
            seed: 0,
            width: 0,
            height: 0,
            created: 0,
            parent: None,
            focus: (50, 35),
            favourite: false,
        };
        let data = format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(tiny_jpeg()));
        let kept = keep(&dir, target, &decode_data_url(&data).unwrap(), pic).unwrap();
        assert_eq!((kept.width, kept.height), (MAX_SIDE, MAX_SIDE / 2));
        assert!(fsw_ai::images::is_png(&std::fs::read(dir.join("abc.png")).unwrap()));
        let t = image::load_from_memory(&std::fs::read(dir.join("abc.thumb.png")).unwrap()).unwrap();
        assert_eq!(t.width(), THUMB_SIDE);
        assert_eq!(load(&dir).chosen("crest").unwrap().id, "abc", "a first crest becomes the crest");
        assert!(to_png(b"not a picture", 10).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn big_pictures_are_kept_under_a_megabyte() {
        // Noisy photo: too big as PNG, so it becomes a JPEG under 1 MB.
        let mut n = 7u32;
        let photo = image::RgbImage::from_fn(1800, 1800, |_, _| {
            n = n.wrapping_mul(1_103_515_245).wrapping_add(12345);
            image::Rgb([(n >> 16) as u8, (n >> 8) as u8, n as u8])
        });
        let (bytes, w, _) = fit(image::DynamicImage::ImageRgb8(photo)).unwrap();
        assert!(bytes.len() <= MAX_STORED, "{} bytes", bytes.len());
        assert_eq!(mime(&bytes), "image/jpeg");
        assert!(w >= 256);
        // A crest with see-through parts stays a PNG.
        let crest = image::RgbaImage::from_fn(600, 600, |x, y| image::Rgba([x as u8, y as u8, 90, if x < 100 { 0 } else { 255 }]));
        let (bytes, _, _) = fit(image::DynamicImage::ImageRgba8(crest)).unwrap();
        assert_eq!(mime(&bytes), "image/png");
        assert!(bytes.len() <= MAX_STORED);
    }
}
