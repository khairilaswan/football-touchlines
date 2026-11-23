//! AI portraits: settings, the background render queue and the disk cache.
//! The prompt comes from `fsw_core::portrait` (database fields only, name
//! filtered); each picture is saved as `<who>.png` with a `<who>.json`
//! beside it holding the seed, model and prompt.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine as _;
use fsw_ai::hardware::{self, Hardware};
use fsw_ai::images::{self, ImageCatalogue, ImageConfig, ImageJob, ImageMode, LocalImages, PortraitScope};
use fsw_ai::keys;
use fsw_core::portrait::{self, PortraitSpec, Scope, Subject};
use serde::{Deserialize, Serialize};
use tauri::{Emitter, Manager, State};

use super::AppState;

pub struct PortraitState {
    pub(crate) dir: PathBuf,
    config: Mutex<ImageConfig>,
    pub(crate) catalogue: ImageCatalogue,
    hardware: Mutex<Option<Hardware>>,
    pub(crate) local: LocalImages,
    pub(crate) http: reqwest::Client,
    running: Arc<AtomicBool>,
    status: Arc<Mutex<QueueStatus>>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct QueueStatus {
    pub running: bool,
    pub done: usize,
    pub total: usize,
    pub failed: usize,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Sidecar {
    subject: Subject,
    seed: u32,
    model: String,
    prompt: String,
    negative: String,
    version: u64,
    created: u64,
}

impl PortraitState {
    pub fn new(dir: PathBuf) -> PortraitState {
        PortraitState {
            config: Mutex::new(ImageConfig::load(&dir)),
            catalogue: ImageCatalogue::load(&dir),
            hardware: Mutex::new(None),
            local: LocalImages::new(&dir),
            http: reqwest::Client::builder().connect_timeout(Duration::from_secs(5)).build().unwrap_or_default(),
            running: Arc::new(AtomicBool::new(false)),
            status: Arc::new(Mutex::new(QueueStatus::default())),
            dir,
        }
    }

    /// The saved settings, with the built-in model filled in when none was
    /// chosen yet (a downloaded one first), so every screen and the renderer
    /// agree on what "AI on my PC" draws with.
    pub(crate) fn config(&self) -> ImageConfig {
        let mut c = self.config.lock().map(|c| c.clone()).unwrap_or_default();
        if c.local_model.as_deref().and_then(|m| self.catalogue.model(m)).is_none() {
            let vram = self.hardware().vram_gb;
            c.local_model = self.catalogue.active(None, vram, |m| self.local.installed(m)).map(|m| m.id.clone());
        }
        c
    }

    /// Changes the saved settings (as chosen, without the filled-in model).
    pub(crate) fn update_config(&self, f: impl FnOnce(&mut ImageConfig)) -> Result<(), String> {
        let mut g = self.config.lock().map_err(|e| e.to_string())?;
        f(&mut g);
        g.save(&self.dir).map_err(|e| format!("Could not save the image settings: {e}"))
    }

    pub(crate) fn hardware(&self) -> Hardware {
        let mut h = self.hardware.lock().unwrap();
        h.get_or_insert_with(hardware::detect).clone()
    }

    pub(crate) fn cache_dir(&self, world_seed: u64) -> PathBuf {
        self.dir.join("portraits").join(world_seed.to_string())
    }
}

fn scope(s: PortraitScope) -> Scope {
    match s {
        PortraitScope::OwnClub => Scope::OwnClub,
        PortraitScope::League => Scope::League,
        PortraitScope::World => Scope::World,
    }
}

/// The specs to draw for the loaded world, own club first, and the world seed.
fn specs(state: &AppState, s: Scope) -> Result<(u64, Vec<PortraitSpec>), String> {
    let w = state.world.lock().map_err(|e| e.to_string())?;
    let world = w.as_ref().ok_or("No world is loaded")?;
    let club = state.career.lock().map_err(|e| e.to_string())?.as_ref().map(|c| c.club_id);
    let list = portrait::queue(world, club, s).into_iter().filter_map(|who| portrait::spec(world, who)).collect();
    Ok((world.meta.seed, list))
}

fn cached(dir: &std::path::Path, spec: &PortraitSpec) -> bool {
    let side = dir.join(format!("{}.json", spec.subject.key()));
    std::fs::read_to_string(side).ok().and_then(|t| serde_json::from_str::<Sidecar>(&t).ok()).is_some_and(|s| s.version == spec.version)
        && dir.join(format!("{}.png", spec.subject.key())).exists()
}

#[derive(Serialize)]
pub struct ImageSettings {
    config: ImageConfig,
    catalogue: ImageCatalogue,
    hardware: Hardware,
    recommended: Option<String>,
    /// The best Qwen-Image-Edit build for this card (for kits and edits).
    recommended_edit: Option<String>,
    can_edit: bool,
    engine_installed: bool,
    /// Models whose fast mode (Lightning LoRA) is downloaded.
    fast_ready: Vec<String>,
    models: Vec<(String, bool)>,
    /// Masked key for each online provider with one saved.
    keys: Vec<(String, String)>,
    /// People in the chosen scope still without a picture.
    to_draw: usize,
    /// Cost of drawing them online, in dollars.
    cost: Option<f64>,
    /// Cost of drawing the whole world online.
    world_cost: Option<f64>,
    queue: QueueStatus,
}

fn settings(p: &PortraitState, app: &AppState) -> ImageSettings {
    let config = p.config();
    let hardware = p.hardware();
    let recommended = p.catalogue.recommend(hardware.vram_gb).map(|m| m.id.clone());
    let recommended_edit = p.catalogue.recommend_edit(hardware.vram_gb).map(|m| m.id.clone());
    let price = p.catalogue.online(&config.online_provider).map(|o| o.price_per_image);
    let (to_draw, world_total) = match (specs(app, scope(config.scope)), specs(app, Scope::World)) {
        (Ok((seed, list)), Ok((_, all))) => {
            let dir = p.cache_dir(seed);
            (list.iter().filter(|s| !cached(&dir, s)).count(), all.len())
        }
        _ => (0, 0),
    };
    ImageSettings {
        recommended_edit,
        can_edit: config.can_edit(&p.catalogue),
        engine_installed: p.local.engine_ready(),
        fast_ready: p.catalogue.models.iter().filter(|m| p.local.lightning_ready(m)).map(|m| m.id.clone()).collect(),
        models: p.catalogue.models.iter().map(|m| (m.id.clone(), p.local.installed(m))).collect(),
        keys: p.catalogue.online.iter().filter_map(|o| keys::masked(&format!("images-{}", o.id)).map(|k| (o.id.clone(), k))).collect(),
        cost: price.map(|x| x * to_draw as f64),
        world_cost: price.map(|x| x * world_total as f64),
        to_draw,
        queue: p.status.lock().unwrap().clone(),
        catalogue: p.catalogue.clone(),
        config,
        hardware,
        recommended,
    }
}

#[tauri::command(async)]
pub fn image_settings(p: State<PortraitState>, app: State<AppState>) -> Result<ImageSettings, String> {
    Ok(settings(&p, &app))
}

#[tauri::command(async)]
pub fn image_save(p: State<PortraitState>, app: State<AppState>, config: ImageConfig) -> Result<ImageSettings, String> {
    config.save(&p.dir).map_err(|e| format!("Could not save the portrait settings: {e}"))?;
    if config.mode == ImageMode::Off {
        p.running.store(false, Ordering::SeqCst);
    }
    *p.config.lock().unwrap() = config;
    Ok(settings(&p, &app))
}

#[tauri::command(async)]
pub fn image_set_key(p: State<PortraitState>, app: State<AppState>, provider: String, key: String) -> Result<ImageSettings, String> {
    keys::set(&format!("images-{provider}"), &key)?;
    Ok(settings(&p, &app))
}

#[tauri::command(async)]
pub fn image_clear_key(p: State<PortraitState>, app: State<AppState>, provider: String) -> Result<ImageSettings, String> {
    keys::clear(&format!("images-{provider}"))?;
    Ok(settings(&p, &app))
}

#[derive(Clone, Serialize)]
struct Progress {
    label: String,
    done: u64,
    total: Option<u64>,
}

/// Downloads the built-in image engine and a model, with progress events.
#[tauri::command(async)]
pub async fn image_install(handle: tauri::AppHandle, p: State<'_, PortraitState>, model: String) -> Result<(), String> {
    let m = p.catalogue.model(&model).ok_or("unknown model")?.clone();
    let hw = p.hardware();
    let platform = hw.platform();
    let nvidia = hw.gpu.as_deref().is_some_and(|g| {
        let g = g.to_lowercase();
        g.contains("nvidia") || g.contains("geforce") || g.contains("rtx")
    });
    let report = move |label: &str, done: u64, total: Option<u64>| {
        let _ = handle.emit("ai-progress", Progress { label: label.to_string(), done, total });
    };
    p.local.install(&p.http, &p.catalogue, &m, &platform, nvidia, &report).await
}

/// Downloads a model's fast mode (its Lightning LoRA) and switches it on.
#[tauri::command(async)]
pub async fn image_fast_install(handle: tauri::AppHandle, p: State<'_, PortraitState>, model: String) -> Result<(), String> {
    let m = p.catalogue.model(&model).ok_or("unknown model")?.clone();
    let report = move |label: &str, done: u64, total: Option<u64>| {
        let _ = handle.emit("ai-progress", Progress { label: label.to_string(), done, total });
    };
    p.local.install_lightning(&p.http, &m, &report).await?;
    let mut c = p.config.lock().unwrap();
    c.lightning = true;
    c.save(&p.dir).map_err(|e| e.to_string())
}

/// Deletes a downloaded model to free disk space. Files shared with another
/// downloaded model stay; the studio then uses the next downloaded model.
#[tauri::command(async)]
pub fn image_delete(p: State<PortraitState>, app: State<AppState>, s: State<crate::studio::StudioState>, model: String) -> Result<ImageSettings, String> {
    let m = p.catalogue.model(&model).ok_or("unknown model")?.clone();
    if s.drawing() {
        return Err("A picture is drawing. Delete the model when it is done, or cancel it first.".into());
    }
    p.local.remove(&p.catalogue, &m).map_err(|e| format!("Could not delete {}: {e}", m.name))?;
    {
        let mut c = p.config.lock().unwrap();
        if c.local_model.as_deref() == Some(model.as_str()) {
            c.local_model = None;
            let _ = c.save(&p.dir);
        }
    }
    Ok(settings(&p, &app))
}

/// A cached portrait as a data URL, if one is drawn and still matches the person.
#[tauri::command(async)]
pub fn portrait_get(p: State<PortraitState>, app: State<AppState>, subject: Subject) -> Result<Option<String>, String> {
    let (seed, spec) = {
        let w = app.world.lock().map_err(|e| e.to_string())?;
        let world = w.as_ref().ok_or("No world is loaded")?;
        (world.meta.seed, portrait::spec(world, subject))
    };
    if let Some(url) = crate::studio::chosen_face(&p, seed, subject) {
        return Ok(Some(url));
    }
    let Some(spec) = spec else { return Ok(None) };
    let dir = p.cache_dir(seed);
    if !cached(&dir, &spec) {
        return Ok(None);
    }
    let bytes = std::fs::read(dir.join(format!("{}.png", subject.key()))).map_err(|e| e.to_string())?;
    Ok(Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))))
}

#[tauri::command(async)]
pub fn portraits_status(p: State<PortraitState>) -> QueueStatus {
    p.status.lock().unwrap().clone()
}

#[tauri::command(async)]
pub fn portraits_stop(p: State<PortraitState>) {
    p.running.store(false, Ordering::SeqCst);
}

/// Draws one picture the way the player chose in the settings.
pub(crate) async fn render(
    p: &PortraitState,
    ai: &crate::ai::AiState,
    voice: &crate::voice::VoiceState,
    config: &ImageConfig,
    job: &ImageJob,
    on_step: &(dyn Fn(images::Step) + Send + Sync),
) -> Result<Vec<u8>, String> {
    // Online services draw elsewhere; everything else uses this PC's card.
    let here = config.mode != ImageMode::Online;
    // The voice server steps aside too (it starts again afterwards).
    let _voice = match here {
        true => Some(voice.pause_for_picture().await),
        false => None,
    };
    let _resting = ai.drawing(here).await;
    match config.mode {
        ImageMode::Local => match config.local_model.as_deref().and_then(|m| p.catalogue.model(m)) {
            Some(m) => p.local.render(m, job, on_step).await,
            None => Err("Choose a model for this PC first.".into()),
        },
        ImageMode::External => images::render_a1111(&p.http, &config.external_url, job).await,
        ImageMode::Comfy => images::render_comfy(&p.http, &config.comfy, job).await,
        ImageMode::Online => match (p.catalogue.online(&config.online_provider), keys::get(&format!("images-{}", config.online_provider))) {
            (Some(o), Some(k)) => images::render_online(&p.http, o, &k, job).await,
            (Some(o), None) => Err(format!("Add your {} key first.", o.name)),
            _ => Err("Unknown online provider.".into()),
        },
        ImageMode::Off => Err("AI pictures are off. Choose a way to draw them in the studio settings.".into()),
    }
}

/// Starts drawing portraits in the background, own club first. Already
/// drawn people are skipped; one picture at a time, so the game stays smooth.
#[tauri::command(async)]
pub fn portraits_start(handle: tauri::AppHandle, p: State<PortraitState>, app: State<AppState>) -> Result<QueueStatus, String> {
    let config = p.config();
    if config.mode == ImageMode::Off {
        return Err("AI portraits are off. Choose a way to draw them first.".into());
    }
    if p.running.swap(true, Ordering::SeqCst) {
        return Ok(p.status.lock().unwrap().clone());
    }
    let (seed, list) = specs(&app, scope(config.scope)).inspect_err(|_| p.running.store(false, Ordering::SeqCst))?;
    let dir = p.cache_dir(seed);
    let todo: Vec<PortraitSpec> = list.into_iter().filter(|s| !cached(&dir, s)).collect();
    *p.status.lock().unwrap() = QueueStatus { running: true, done: 0, total: todo.len(), failed: 0, last_error: None };
    let running = p.running.clone();
    let status = p.status.clone();
    tauri::async_runtime::spawn(async move {
        let p = handle.state::<PortraitState>();
        let model = config.model_label(&p.catalogue);
        let _ = std::fs::create_dir_all(&dir);
        let mut failures_in_a_row = 0;
        for spec in todo {
            if !running.load(Ordering::SeqCst) {
                break;
            }
            let job = ImageJob { prompt: spec.prompt.clone(), negative: spec.negative.clone(), seed: spec.seed, ..Default::default() };
            if config.mode == ImageMode::Off {
                break;
            }
            let result = render(&p, &handle.state::<crate::ai::AiState>(), &handle.state::<crate::voice::VoiceState>(), &config, &job, &|_| {}).await;
            let ok = match result {
                Ok(bytes) if images::is_png(&bytes) => {
                    let key = spec.subject.key();
                    let created = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
                    let side = Sidecar {
                        subject: spec.subject,
                        seed: spec.seed,
                        model: model.clone(),
                        prompt: spec.prompt.clone(),
                        negative: spec.negative.clone(),
                        version: spec.version,
                        created,
                    };
                    std::fs::write(dir.join(format!("{key}.png")), &bytes).is_ok()
                        && std::fs::write(dir.join(format!("{key}.json")), serde_json::to_string_pretty(&side).unwrap_or_default()).is_ok()
                }
                Ok(_) => {
                    status.lock().unwrap().last_error = Some("The renderer sent something that is not a PNG picture.".into());
                    false
                }
                Err(e) => {
                    status.lock().unwrap().last_error = Some(e);
                    false
                }
            };
            {
                let mut s = status.lock().unwrap();
                s.done += 1;
                if !ok {
                    s.failed += 1;
                }
            }
            failures_in_a_row = if ok { 0 } else { failures_in_a_row + 1 };
            let _ = handle.emit("portrait-progress", status.lock().unwrap().clone());
            if failures_in_a_row >= 3 {
                // Something is wrong with the setup: stop rather than hammer it.
                break;
            }
            tokio::time::sleep(Duration::from_millis(150)).await;
        }
        running.store(false, Ordering::SeqCst);
        status.lock().unwrap().running = false;
        let _ = handle.emit("portrait-progress", status.lock().unwrap().clone());
    });
    Ok(p.status.lock().unwrap().clone())
}
