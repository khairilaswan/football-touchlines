//! AI portraits: one interface for image models on this PC (the built-in
//! stable-diffusion.cpp engine), a local server the player runs
//! (Automatic1111 or Forge), or an online provider. Every renderer returns
//! PNG bytes; the caller caches them on disk with the seed, model and prompt.

use std::path::{Path, PathBuf};
use std::time::Duration;

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::local::{download, find, unzip, Progress};

const BUILT_IN: &str = include_str!("../data/image-catalogue.json");

/// Licences that allow a public, commercial game to download the model.
pub const COMMERCIAL_LICENCES: [&str; 4] = ["Apache-2.0", "MIT", "CreativeML-OpenRAIL-M", "CreativeML-OpenRAIL++-M"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ImageCatalogue {
    pub version: u32,
    #[serde(default)]
    pub note: String,
    pub sd_cpp: SdCpp,
    pub models: Vec<ImageModel>,
    pub online: Vec<OnlineImages>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SdCpp {
    pub repo: String,
    /// Words the release asset's name must contain, by "os-arch".
    pub keywords: std::collections::BTreeMap<String, Vec<String>>,
    pub licence: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ModelFile {
    /// "model" for a single-file checkpoint, or diffusion, vae, clip_l, t5xxl.
    pub role: String,
    pub file: String,
    pub url: String,
}

/// A "Lightning" LoRA: distilled so the model draws in a few steps without
/// guidance (cfg 1), several times faster for a little less detail.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Lightning {
    pub file: ModelFile,
    pub licence: String,
    pub size_gb: f64,
    /// Steps for Draft and Standard; High doubles them.
    pub steps: u32,
    pub cfg: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ImageModel {
    pub id: String,
    pub name: String,
    pub licence: String,
    pub min_vram_gb: f64,
    pub size_gb: f64,
    pub width: u32,
    pub height: u32,
    pub steps: u32,
    pub cfg: f32,
    pub files: Vec<ModelFile>,
    /// An edit model: it takes reference pictures (`-r`) and an instruction.
    #[serde(default)]
    pub edit: bool,
    /// The model family, such as "qwen-image-edit-2511", shared by its quantised builds.
    #[serde(default)]
    pub family: String,
    /// The quantisation, such as "Q4_K_M", shown beside the name.
    #[serde(default)]
    pub quant: String,
    #[serde(default)]
    pub flow_shift: Option<f32>,
    /// Passed as `--model-args`.
    #[serde(default)]
    pub model_args: Option<String>,
    /// Keep weights in RAM and move them to the card as needed (big models on 16 GB cards).
    #[serde(default)]
    pub offload: bool,
    /// An optional fast mode: a distilled LoRA that draws in a few steps.
    #[serde(default)]
    pub lightning: Option<Lightning>,
    /// One line on what the build is good for.
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OnlineImages {
    pub id: String,
    pub name: String,
    pub base_url: String,
    pub signup_url: String,
    pub model: String,
    pub price_per_image: f64,
}

impl ImageCatalogue {
    pub fn built_in() -> ImageCatalogue {
        serde_json::from_str(BUILT_IN).expect("built-in image catalogue is valid")
    }

    pub fn load(dir: &Path) -> ImageCatalogue {
        std::fs::read_to_string(dir.join("image-catalogue.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(ImageCatalogue::built_in)
    }

    pub fn model(&self, id: &str) -> Option<&ImageModel> {
        self.models.iter().find(|m| m.id == id)
    }

    pub fn online(&self, id: &str) -> Option<&OnlineImages> {
        self.online.iter().find(|o| o.id == id)
    }

    /// The biggest model that fits the graphics card, if any.
    pub fn recommend(&self, vram_gb: Option<f64>) -> Option<&ImageModel> {
        let v = vram_gb?;
        self.models.iter().filter(|m| fits(m, v)).max_by(|a, b| a.min_vram_gb.total_cmp(&b.min_vram_gb))
    }

    /// The best edit model (one that can put a person in the club kit) for
    /// the card: the largest quantised build that fits, if any.
    pub fn recommend_edit(&self, vram_gb: Option<f64>) -> Option<&ImageModel> {
        let v = vram_gb?;
        self.models.iter().filter(|m| m.edit && fits(m, v)).max_by(|a, b| a.min_vram_gb.total_cmp(&b.min_vram_gb))
    }

    /// The model the built-in engine draws with: the one the player chose,
    /// else a downloaded one (the edit model that fits best first), else
    /// the recommended one. So choosing is never needed just to start.
    pub fn active<'a>(&'a self, chosen: Option<&str>, vram_gb: Option<f64>, installed: impl Fn(&ImageModel) -> bool) -> Option<&'a ImageModel> {
        if let Some(m) = chosen.and_then(|id| self.model(id)) {
            return Some(m);
        }
        let rank = |m: &&ImageModel| (m.edit, vram_gb.is_none_or(|v| fits(m, v)), (m.min_vram_gb * 10.0) as i64);
        self.models.iter().filter(|m| installed(m)).max_by_key(rank).or_else(|| self.recommend_edit(vram_gb)).or_else(|| self.recommend(vram_gb))
    }
}

/// Whether a model fits a card. Cards report a little under their size (a
/// 16 GB card shows about 15.9 GB), so allow for that.
pub fn fits(m: &ImageModel, vram_gb: f64) -> bool {
    m.min_vram_gb <= vram_gb + 0.75
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ImageMode {
    /// Classic art: procedural crests, kits and layered faces only.
    #[default]
    Off,
    /// The built-in stable-diffusion.cpp engine.
    Local,
    /// Automatic1111 or Forge running on the player's PC.
    External,
    /// An online provider (key in the keychain).
    Online,
    /// ComfyUI that the player installs and runs separately, reached over
    /// its local API. Never bundled (it is GPL-3.0).
    Comfy,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum PortraitScope {
    #[default]
    OwnClub,
    League,
    World,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ImageConfig {
    pub mode: ImageMode,
    pub local_model: Option<String>,
    pub external_url: String,
    pub online_provider: String,
    pub scope: PortraitScope,
    /// The studio's default art style key.
    pub style: String,
    pub comfy: ComfyConfig,
    /// How long and how big each picture is drawn.
    pub quality: Quality,
    /// The player's own engine settings, used when switched on.
    pub advanced: Advanced,
    /// Draw with the model's Lightning LoRA when it is downloaded.
    #[serde(default)]
    pub lightning: bool,
    /// Keep the built-in engine (`sd-server`) warm in memory between pictures for faster batches.
    #[serde(default = "default_keep_warm")]
    pub keep_warm: bool,
}

fn default_keep_warm() -> bool {
    true
}

/// How hard the engine works on a picture: smaller and fewer steps is much
/// faster (time grows with pixels times steps).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Quality {
    Draft,
    #[default]
    Standard,
    High,
}

impl Quality {
    /// How much each side of the picture kind's own size is scaled.
    pub fn size_scale(self) -> f32 {
        match self {
            Quality::Draft => 0.625,
            Quality::Standard => 1.0,
            Quality::High => 1.2,
        }
    }

    pub fn step_scale(self) -> f32 {
        match self {
            Quality::Draft => 0.6,
            Quality::Standard => 1.0,
            Quality::High => 1.5,
        }
    }
}

/// Engine settings for players who want to tune things themselves. Each
/// `None` keeps what the quality level and the model choose.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Advanced {
    pub on: bool,
    /// Picture size as a percentage of the picture kind's standard size.
    pub size_pct: Option<u32>,
    pub steps: Option<u32>,
    /// How closely the picture follows the words (CFG scale).
    pub cfg: Option<f32>,
    /// One of `SAMPLERS`.
    pub sampler: Option<String>,
    /// One of `SCHEDULERS`.
    pub scheduler: Option<String>,
    pub flow_shift: Option<f32>,
    /// A fixed seed instead of a new one each picture.
    pub seed: Option<u32>,
    /// Keep model parts in system memory and move them in as needed (slower,
    /// needs less graphics memory).
    pub offload: Option<bool>,
    pub flash_attention: Option<bool>,
    /// Decode in tiles: less graphics memory for big pictures.
    pub vae_tiling: bool,
    pub threads: Option<u32>,
    /// A LoRA file for the built-in engine (such as a fast "Lightning" one)
    /// and its strength.
    pub lora: String,
    pub lora_strength: f32,
    /// Added to what the picture should avoid.
    pub negative: String,
}

impl Default for Advanced {
    fn default() -> Self {
        Advanced {
            on: false,
            size_pct: None,
            steps: None,
            cfg: None,
            sampler: None,
            scheduler: None,
            flow_shift: None,
            seed: None,
            offload: None,
            flash_attention: None,
            vae_tiling: false,
            threads: None,
            lora: String::new(),
            lora_strength: 1.0,
            negative: String::new(),
        }
    }
}

/// The built-in engine's sampling methods and schedulers (stable-diffusion.cpp).
pub const SAMPLERS: &[&str] =
    &["euler", "euler_a", "heun", "dpm2", "dpm++2s_a", "dpm++2m", "dpm++2mv2", "ipndm", "ipndm_v", "lcm", "ddim_trailing", "tcd", "res_multistep"];
pub const SCHEDULERS: &[&str] = &["discrete", "karras", "exponential", "ays", "gits", "sgm_uniform", "simple", "smoothstep", "lcm"];

/// Engine knobs for one picture, worked out from the quality level and the
/// advanced settings. Each backend applies what it understands.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Tune {
    /// Multiplies the backend's usual step count unless `steps` is set.
    pub step_scale: f32,
    pub steps: Option<u32>,
    pub cfg: Option<f32>,
    pub sampler: Option<String>,
    pub scheduler: Option<String>,
    pub flow_shift: Option<f32>,
    pub offload: Option<bool>,
    pub flash_attention: Option<bool>,
    pub vae_tiling: bool,
    pub threads: Option<u32>,
    pub lora: Option<(PathBuf, f32)>,
    /// Use the model's Lightning LoRA (built-in engine) when it is there.
    #[serde(default)]
    pub lightning: bool,
}

impl Default for Tune {
    fn default() -> Self {
        Tune {
            step_scale: 1.0,
            steps: None,
            cfg: None,
            sampler: None,
            scheduler: None,
            flow_shift: None,
            offload: None,
            flash_attention: None,
            vae_tiling: false,
            threads: None,
            lora: None,
            lightning: false,
        }
    }
}

impl Tune {
    /// Already set up to save graphics memory (nothing left to retry with).
    pub fn frugal(&self) -> bool {
        self.vae_tiling && self.offload == Some(true) && self.flash_attention == Some(true)
    }

    /// The step count to use where the backend would use `base`.
    pub fn steps_for(&self, base: u32) -> u32 {
        self.steps.unwrap_or_else(|| ((base as f32 * self.step_scale).round() as u32).max(4)).clamp(1, 150)
    }
}

/// How to reach the player's own ComfyUI and which model files it has.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ComfyConfig {
    pub url: String,
    /// The diffusion model file in ComfyUI's models folder (a .gguf needs the ComfyUI-GGUF nodes).
    pub unet: String,
    pub clip: String,
    pub vae: String,
    pub steps: u32,
    pub cfg: f32,
    /// A workflow saved in ComfyUI's API format with {{prompt}}, {{negative}},
    /// {{seed}}, {{width}}, {{height}} and {{image1}}..{{image3}} in it. Empty
    /// uses the built-in Qwen-Image-Edit graph.
    pub workflow: String,
}

impl Default for ComfyConfig {
    fn default() -> Self {
        ComfyConfig {
            url: "http://127.0.0.1:8188".into(),
            unet: "qwen-image-edit-2511-Q4_K_M.gguf".into(),
            clip: "qwen_2.5_vl_7b_fp8_scaled.safetensors".into(),
            vae: "qwen_image_vae.safetensors".into(),
            steps: 20,
            cfg: 2.5,
            workflow: String::new(),
        }
    }
}

impl Default for ImageConfig {
    fn default() -> Self {
        ImageConfig {
            mode: ImageMode::Off,
            local_model: None,
            external_url: "http://127.0.0.1:7860".into(),
            online_provider: "openai".into(),
            scope: PortraitScope::OwnClub,
            style: "photo".into(),
            comfy: ComfyConfig::default(),
            quality: Quality::Standard,
            advanced: Advanced::default(),
            lightning: false,
            keep_warm: true,
        }
    }
}

impl ImageConfig {
    /// The size scale (of a picture kind's own size) and the engine knobs
    /// for `quality`, with the advanced settings on top when switched on.
    pub fn tune(&self, quality: Quality) -> (f32, Tune) {
        let mut scale = quality.size_scale();
        let mut t = Tune { step_scale: quality.step_scale(), lightning: self.lightning, ..Tune::default() };
        let a = &self.advanced;
        if a.on {
            if let Some(p) = a.size_pct {
                scale = p.clamp(25, 200) as f32 / 100.0;
            }
            t.steps = a.steps;
            t.cfg = a.cfg;
            t.sampler = a.sampler.clone().filter(|x| SAMPLERS.contains(&x.as_str()));
            t.scheduler = a.scheduler.clone().filter(|x| SCHEDULERS.contains(&x.as_str()));
            t.flow_shift = a.flow_shift;
            t.offload = a.offload;
            t.flash_attention = a.flash_attention;
            t.vae_tiling = a.vae_tiling;
            t.threads = a.threads;
            let lora = a.lora.trim();
            if !lora.is_empty() {
                t.lora = Some((PathBuf::from(lora), a.lora_strength));
            }
        }
        (scale, t)
    }

    pub fn load(dir: &Path) -> ImageConfig {
        std::fs::read_to_string(dir.join("images.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        std::fs::write(dir.join("images.json"), serde_json::to_string_pretty(self).unwrap_or_default())
    }

    /// What goes in the image's sidecar as "model".
    pub fn model_label(&self, cat: &ImageCatalogue) -> String {
        match self.mode {
            ImageMode::Off => "none".into(),
            ImageMode::Local => format!("sd.cpp/{}", self.local_model.clone().unwrap_or_default()),
            ImageMode::External => format!("a1111@{}", self.external_url),
            ImageMode::Online => format!("{}/{}", self.online_provider, cat.online(&self.online_provider).map(|o| o.model.as_str()).unwrap_or("")),
            ImageMode::Comfy => format!("comfyui/{}", self.comfy.unet),
        }
    }

    /// Whether the chosen way of drawing can edit a picture with reference
    /// pictures (such as dressing a person in the club kit).
    pub fn can_edit(&self, cat: &ImageCatalogue) -> bool {
        match self.mode {
            ImageMode::Off => false,
            ImageMode::Local => self.local_model.as_deref().and_then(|m| cat.model(m)).is_some_and(|m| m.edit),
            // Img2img works everywhere else; ComfyUI and online also take several pictures.
            ImageMode::External | ImageMode::Online | ImageMode::Comfy => true,
        }
    }
}

/// One picture to draw.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ImageJob {
    pub prompt: String,
    pub negative: String,
    pub seed: u32,
    /// Frame size; `None` uses the model's own.
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    /// Reference pictures (PNG bytes): the picture to edit first, then any
    /// others it should use (a kit, a crest).
    #[serde(default)]
    pub refs: Vec<Vec<u8>>,
    /// Steps, guidance and the rest, from the quality and advanced settings.
    #[serde(default)]
    pub tune: Tune,
}

/// The built-in engine's files under the app's data folder.
pub struct LocalImages {
    dir: PathBuf,
}

impl LocalImages {
    pub fn new(dir: &Path) -> LocalImages {
        LocalImages { dir: dir.join("ai").join("images") }
    }

    fn engine_dir(&self) -> PathBuf {
        self.dir.join("sd")
    }

    pub fn file_path(&self, f: &ModelFile) -> PathBuf {
        self.dir.join("models").join(&f.file)
    }

    pub fn engine_path(&self) -> Option<PathBuf> {
        let names: &[&str] = if cfg!(windows) { &["sd-cli.exe", "sd.exe"] } else { &["sd-cli", "sd"] };
        names.iter().find_map(|n| find(&self.engine_dir(), n, 4))
    }

    /// Optional persistent `sd-server` binary shipped alongside `sd-cli` in newer stable-diffusion.cpp releases.
    pub fn server_path(&self) -> Option<PathBuf> {
        let names: &[&str] = if cfg!(windows) { &["sd-server.exe"] } else { &["sd-server"] };
        names.iter().find_map(|n| find(&self.engine_dir(), n, 4))
    }

    /// The engine is there and has every file it needs to start. A CUDA
    /// build on Windows needs cublasLt64_12.dll next to cublas64_12.dll;
    /// without it Windows stops the program before it says a word.
    pub fn engine_ready(&self) -> bool {
        self.engine_path().is_some() && self.missing_runtime().is_none()
    }

    /// A runtime file the engine needs that is not there, if any.
    pub fn missing_runtime(&self) -> Option<&'static str> {
        let exe = self.engine_path()?;
        let dir = exe.parent()?;
        let has = |n: &str| dir.join(n).exists() || find(&self.engine_dir(), n, 4).is_some();
        let cuda = has("ggml-cuda.dll") || has("cublas64_12.dll") || has("cudart64_12.dll");
        if cfg!(windows) && cuda {
            for f in ["cudart64_12.dll", "cublas64_12.dll", "cublasLt64_12.dll"] {
                if !has(f) {
                    return Some(f);
                }
            }
        }
        None
    }

    /// Runs the engine once with `--help` to see that it starts at all.
    async fn engine_starts(&self) -> Result<(), String> {
        let exe = self.engine_path().ok_or("The download did not contain the sd program.")?;
        let mut cmd = tokio::process::Command::new(&exe);
        cmd.arg("--help")
            .current_dir(exe.parent().unwrap_or(&self.dir))
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true);
        #[cfg(windows)]
        {
            cmd.creation_flags(0x0800_0000);
        }
        let status = tokio::time::timeout(Duration::from_secs(30), cmd.status())
            .await
            .map_err(|_| "The image engine did not answer.".to_string())?
            .map_err(|e| format!("The image engine could not start: {e}"))?;
        // sd prints its help and may exit 0 or 1; only a failure to load
        // (Windows: 0xC0000135 missing DLL, 0xC000007B wrong build) counts.
        match status.code() {
            Some(c) if c == MISSING_DLL || c == BAD_IMAGE => Err(format!("The image engine could not start ({}).", start_failure(c))),
            None => Err("The image engine stopped at once.".into()),
            _ => Ok(()),
        }
    }

    /// The model's Lightning LoRA is downloaded.
    pub fn lightning_ready(&self, m: &ImageModel) -> bool {
        m.lightning.as_ref().is_some_and(|l| self.file_path(&l.file).exists())
    }

    /// Downloads the model's Lightning LoRA.
    pub async fn install_lightning(&self, http: &reqwest::Client, m: &ImageModel, progress: Progress<'_>) -> Result<(), String> {
        let l = m.lightning.as_ref().ok_or("This model has no fast mode.")?;
        if !COMMERCIAL_LICENCES.contains(&l.licence.as_str()) {
            return Err(format!("The fast mode has a licence ({}) that does not allow it in a public game.", l.licence));
        }
        tokio::fs::create_dir_all(self.dir.join("models")).await.map_err(|e| e.to_string())?;
        let path = self.file_path(&l.file);
        if !path.exists() {
            download(http, &l.file.url, &path, "Fast mode (Lightning)", progress).await?;
        }
        Ok(())
    }

    /// The job as the built-in engine runs it: with fast mode on and the
    /// LoRA downloaded, the Lightning LoRA, its few steps and no guidance.
    /// The player's own LoRA, steps or guidance in Advanced settings win.
    fn with_lightning(&self, m: &ImageModel, job: &ImageJob) -> ImageJob {
        let mut job = job.clone();
        let Some(l) = m.lightning.as_ref().filter(|_| job.tune.lightning && job.tune.lora.is_none()) else { return job };
        let path = self.file_path(&l.file);
        if !path.exists() {
            return job;
        }
        job.tune.lora = Some((path, 1.0));
        if job.tune.steps.is_none() {
            job.tune.steps = Some(if job.tune.step_scale > 1.0 { l.steps * 2 } else { l.steps });
        }
        job.tune.cfg.get_or_insert(l.cfg);
        job
    }

    pub fn installed(&self, m: &ImageModel) -> bool {
        m.files.iter().all(|f| self.file_path(f).exists())
    }

    /// Some of the model's files are on disk (a whole or a part download).
    pub fn has_files(&self, m: &ImageModel) -> bool {
        m.files.iter().any(|f| self.file_path(f).exists() || self.file_path(f).with_extension("part").exists())
    }

    /// Deletes a downloaded model and returns the bytes freed. Files that
    /// another downloaded model also uses (the shared text encoder and VAE
    /// of the Qwen builds) stay.
    pub fn remove(&self, cat: &ImageCatalogue, m: &ImageModel) -> std::io::Result<u64> {
        // A sibling still needs the shared files once any file of its own
        // (one this model doesn't use) is on disk, whole or part-downloaded:
        // a build that is still downloading counts, not only a finished one.
        // Shared files alone don't count: they are what is being cleared.
        let mine: std::collections::HashSet<&str> = m.files.iter().map(|f| f.file.as_str()).collect();
        let keeps = |o: &ImageModel| {
            o.id != m.id
                && o.files.iter().filter(|f| !mine.contains(f.file.as_str())).any(|f| {
                    let path = self.file_path(f);
                    path.exists() || path.with_extension("part").exists()
                })
        };
        let shared: std::collections::HashSet<&str> = cat.models.iter().filter(|o| keeps(o)).flat_map(|o| o.files.iter().map(|f| f.file.as_str())).collect();
        let mut freed = 0;
        let others_fast: std::collections::HashSet<&str> =
            cat.models.iter().filter(|o| keeps(o)).filter_map(|o| o.lightning.as_ref().map(|l| l.file.file.as_str())).collect();
        let fast = m.lightning.iter().map(|l| &l.file).filter(|f| !others_fast.contains(f.file.as_str()));
        for f in m.files.iter().filter(|f| !shared.contains(f.file.as_str())).chain(fast) {
            let path = self.file_path(f);
            for p in [path.clone(), path.with_extension("part")] {
                if let Ok(meta) = std::fs::metadata(&p) {
                    std::fs::remove_file(&p)?;
                    freed += meta.len();
                }
            }
        }
        Ok(freed)
    }

    /// Downloads the engine (newest release for this platform) and the
    /// model's files, with progress.
    /// `nvidia` picks the CUDA build where the release has one.
    pub async fn install(
        &self,
        http: &reqwest::Client,
        cat: &ImageCatalogue,
        m: &ImageModel,
        platform: &str,
        nvidia: bool,
        progress: Progress<'_>,
    ) -> Result<(), String> {
        if !COMMERCIAL_LICENCES.contains(&m.licence.as_str()) {
            return Err(format!("{} has a licence ({}) that does not allow it in a public game.", m.name, m.licence));
        }
        // An engine that cannot start (a runtime file missing) is replaced.
        if self.engine_path().is_some() && (self.missing_runtime().is_some() || self.engine_starts().await.is_err()) {
            let _ = tokio::fs::remove_dir_all(self.engine_dir()).await;
        }
        if self.engine_path().is_none() {
            let words =
                cat.sd_cpp.keywords.get(platform).ok_or_else(|| format!("No built-in image engine for {platform}. Use Automatic1111 or Forge instead."))?;
            let mut result = self.fetch_engine(http, &cat.sd_cpp.repo, words, nvidia, progress).await;
            // The CUDA build is fastest but needs its whole runtime; if it
            // will not start here, the Vulkan build works on any card.
            if nvidia && result.is_err() {
                let _ = tokio::fs::remove_dir_all(self.engine_dir()).await;
                result = self.fetch_engine(http, &cat.sd_cpp.repo, words, false, progress).await;
            }
            result?;
        }
        tokio::fs::create_dir_all(self.dir.join("models")).await.map_err(|e| e.to_string())?;
        for f in &m.files {
            let path = self.file_path(f);
            if !path.exists() {
                download(http, &f.url, &path, &f.file, progress).await?;
            }
        }
        Ok(())
    }

    /// Downloads and unpacks one engine build, then checks it starts.
    async fn fetch_engine(&self, http: &reqwest::Client, repo: &str, words: &[String], nvidia: bool, progress: Progress<'_>) -> Result<(), String> {
        let pick = release_asset(http, repo, words, nvidia).await?;
        tokio::fs::create_dir_all(&self.dir).await.map_err(|e| e.to_string())?;
        let parts = std::iter::once(("Image engine", pick.url)).chain(pick.runtime.map(|u| ("Graphics card runtime", u)));
        for (i, (label, url)) in parts.enumerate() {
            let zip_path = self.dir.join(format!("sd-{i}.zip"));
            download(http, &url, &zip_path, label, progress).await?;
            let dest = self.engine_dir();
            let zp = zip_path.clone();
            tokio::task::spawn_blocking(move || unzip(&zp, &dest)).await.map_err(|e| e.to_string())??;
            let _ = tokio::fs::remove_file(&zip_path).await;
        }
        let exe = self.engine_path().ok_or("The download did not contain the sd program.")?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755));
            if let Some(srv) = self.server_path() {
                let _ = std::fs::set_permissions(&srv, std::fs::Permissions::from_mode(0o755));
            }
        }
        #[cfg(not(unix))]
        let _ = exe;
        if let Some(f) = self.missing_runtime() {
            return Err(format!("The graphics card runtime is missing {f}."));
        }
        self.engine_starts().await
    }

    /// Draws one picture with the sd program, reporting its progress to
    /// `on_step` as it goes.
    pub async fn render(&self, m: &ImageModel, job: &ImageJob, on_step: &(dyn Fn(Step) + Send + Sync)) -> Result<Vec<u8>, String> {
        let mut job = job.clone();
        loop {
            match self.render_once(m, &job, on_step).await {
                // Out of graphics memory: try the frugal way first (decode in
                // tiles, weights in normal memory), then a smaller picture,
                // before giving up. Reference pictures (a face, a kit) make
                // the drawing need more memory, so these can tip over.
                Err(e) if e.memory => match lean(m, &job) {
                    Some(next) => job = next,
                    None => return Err(e.text),
                },
                r => return r.map_err(|e| e.text),
            }
        }
    }

    /// Where the last failed run's full output is kept.
    pub fn log_path(&self) -> PathBuf {
        self.dir.join("engine-log.txt")
    }

    async fn render_once(&self, m: &ImageModel, job: &ImageJob, on_step: &(dyn Fn(Step) + Send + Sync)) -> Result<Vec<u8>, EngineError> {
        use std::sync::atomic::{AtomicU64, Ordering};
        use tokio::io::AsyncReadExt;

        static NEXT_RUN: AtomicU64 = AtomicU64::new(1);

        struct TempFiles(Vec<PathBuf>);
        impl Drop for TempFiles {
            fn drop(&mut self) {
                for f in &self.0 {
                    let _ = std::fs::remove_file(f);
                }
            }
        }

        let exe = self.engine_path().ok_or_else(|| EngineError::plain("The image engine is not installed."))?;
        if let Some(f) = self.missing_runtime() {
            return Err(EngineError::plain(format!("{REPAIR} (It is missing {f}.)")));
        }
        if !self.installed(m) {
            return Err(EngineError::plain("The image model is not downloaded."));
        }
        let job = &self.with_lightning(m, job);
        let run_id = NEXT_RUN.fetch_add(1, Ordering::Relaxed);
        let out = self.dir.join(format!("render-{}-{run_id}.png", job.seed));
        let mut cleanup = TempFiles(vec![out.clone()]);
        let mut ref_files = Vec::new();
        for (i, bytes) in job.refs.iter().enumerate() {
            let path = self.dir.join(format!("ref-{}-{run_id}-{i}.png", job.seed));
            tokio::fs::write(&path, bytes).await.map_err(|e| EngineError::plain(format!("Could not save a reference picture: {e}")))?;
            cleanup.0.push(path.clone());
            ref_files.push(path);
        }
        let args = sd_args(m, job, |f| self.file_path(f), &ref_files, &out);
        let mut cmd = tokio::process::Command::new(exe);
        cmd.args(&args);
        cmd.kill_on_drop(true).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
        #[cfg(windows)]
        {
            // No console window flashing up while the game draws.
            cmd.creation_flags(0x0800_0000);
        }
        let mut child = cmd.spawn().map_err(|e| EngineError::plain(format!("Could not start the image engine: {e}")))?;
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        on_step(Step { phase: Phase::Loading, done: 0, total: 0, eta_secs: None });
        // The engine redraws one progress line with \r on stdout or stderr depending on build.
        let expected_steps = job.tune.steps_for(m.steps);
        let read_stream = |stream: Option<tokio::process::ChildStdout>| async move {
            let Some(mut s) = stream else { return Vec::new() };
            let mut tracker = StepReader::new(expected_steps);
            let mut kept: Vec<String> = Vec::new();
            let mut buf = [0u8; 4096];
            let mut line = Vec::new();
            let flush = |line: &mut Vec<u8>, tracker: &mut StepReader, kept: &mut Vec<String>| {
                if line.is_empty() {
                    return;
                }
                let text = String::from_utf8_lossy(line);
                if let Some(step) = tracker.line(&text) {
                    on_step(step);
                } else if !text.trim().is_empty() && kept.len() < 400 {
                    kept.push(text.into_owned());
                }
                line.clear();
            };
            while let Ok(n) = s.read(&mut buf).await {
                if n == 0 {
                    break;
                }
                for &b in &buf[..n] {
                    if b == b'\r' || b == b'\n' {
                        flush(&mut line, &mut tracker, &mut kept);
                    } else {
                        line.push(b);
                    }
                }
            }
            flush(&mut line, &mut tracker, &mut kept);
            kept
        };
        let read_err = |stream: Option<tokio::process::ChildStderr>| async move {
            let Some(mut s) = stream else { return String::new() };
            let mut tracker = StepReader::new(expected_steps);
            let mut all: Vec<String> = Vec::new();
            let mut buf = [0u8; 4096];
            let mut line = Vec::new();
            let flush = |line: &mut Vec<u8>, tracker: &mut StepReader, all: &mut Vec<String>| {
                if line.is_empty() {
                    return;
                }
                let text = String::from_utf8_lossy(line);
                if let Some(step) = tracker.line(&text) {
                    on_step(step);
                } else if !text.trim().is_empty() && all.len() < 800 {
                    all.push(text.into_owned());
                }
                line.clear();
            };
            while let Ok(n) = s.read(&mut buf).await {
                if n == 0 {
                    break;
                }
                for &b in &buf[..n] {
                    if b == b'\r' || b == b'\n' {
                        flush(&mut line, &mut tracker, &mut all);
                    } else {
                        line.push(b);
                    }
                }
            }
            flush(&mut line, &mut tracker, &mut all);
            all.join("\n")
        };
        // Big edit models on a 16 GB card move weights in and out of memory, so give them longer.
        let limit = if m.offload { 1800 } else { 600 };
        let result = tokio::time::timeout(Duration::from_secs(limit), async {
            tokio::join!(read_stream(stdout), read_err(stderr), child.wait())
        })
        .await;
        let (kept, err, status) = result.map_err(|_| EngineError::plain("The image engine took too long."))?;
        let status = status.map_err(|e| EngineError::plain(e.to_string()))?;
        if !status.success() {
            // Keep everything it said, for anyone who wants the details.
            let shown: Vec<String> = args.iter().map(|a| a.to_string_lossy().into_owned()).collect();
            let log = format!("sd {}\n\n--- output ---\n{}\n\n--- errors ---\n{}\n", shown.join(" "), kept.join("\n"), err);
            let code = status.code();
            let log = match code {
                Some(c) => format!("{log}\n--- exit code ---\n{c} (0x{:08X})\n", c as u32),
                None => log,
            };
            let _ = tokio::fs::write(self.log_path(), log).await;
            if let Some(c) = code.filter(|c| *c == MISSING_DLL || *c == BAD_IMAGE) {
                return Err(EngineError::plain(format!("{REPAIR} (Windows stopped it: {}.)", start_failure(c))));
            }
            return Err(engine_error(&err, &kept.join("\n"), &self.log_path(), code));
        }
        let bytes = tokio::fs::read(&out).await.map_err(|e| EngineError::plain(format!("No picture came out: {e}")))?;
        drop(cleanup);
        Ok(bytes)
    }
}

/// Why the engine stopped, and whether it ran out of graphics memory.
#[derive(Debug)]
struct EngineError {
    text: String,
    memory: bool,
}

impl EngineError {
    fn plain(text: impl Into<String>) -> EngineError {
        EngineError { text: text.into(), memory: false }
    }
}

/// The engine's own words, trimmed of colour codes and its "[E]" tags.
fn clean(line: &str) -> String {
    let mut out = String::new();
    let mut esc = false;
    for c in line.chars() {
        match (esc, c) {
            (false, '\u{1b}') => esc = true,
            (true, c) if c.is_ascii_alphabetic() => esc = false,
            (true, _) => {}
            (false, c) => out.push(c),
        }
    }
    let t = out.trim();
    let t = t.strip_prefix("[E]").or_else(|| t.strip_prefix("[ERROR]")).unwrap_or(t).trim();
    // "message --- main.cpp:1021" -> "message"
    if let Some((msg, at)) = t.rsplit_once(" --- ") {
        if at.contains(".cpp:") || at.contains(".h:") || at.contains(".hpp:") {
            return msg.trim().to_string();
        }
    }
    // "src/foo.cpp:123  - message" -> "message"
    match t.split_once(" - ") {
        Some((at, msg)) if at.contains(".cpp:") || at.contains(".h:") || at.contains(".hpp:") => msg.trim().to_string(),
        _ => t.trim_end_matches(|c: char| c == '-' || c.is_whitespace()).to_string(),
    }
}

/// What a Windows crash code means, for codes that say the engine crashed
/// rather than reported an error.
fn crash(code: i32) -> Option<String> {
    let c = code as u32;
    let why = match c {
        0xC000_0005 => "it read memory it should not (0xC0000005)",
        0xC000_0409 => "it stopped itself after an internal check failed (0xC0000409)",
        0xC000_00FD => "it ran out of stack (0xC00000FD)",
        0xC000_0374 => "its memory got corrupted (0xC0000374)",
        0xC000_001D => "this processor lacks an instruction the engine uses (0xC000001D)",
        0xC000_0017 | 0xC000_012D => "Windows ran out of memory (RAM or page file)",
        c if c >= 0xC000_0000 => return Some(format!("code 0x{c:08X}")),
        _ => return None,
    };
    Some(why.to_string())
}

/// The next, leaner try after running out of graphics memory: the
/// memory-saving settings first, then three quarters of the size (at least
/// 512 on the short side). None when there is nothing left to save.
fn lean(m: &ImageModel, job: &ImageJob) -> Option<ImageJob> {
    let mut next = job.clone();
    if !job.tune.frugal() {
        next.tune.vae_tiling = true;
        next.tune.offload = Some(true);
        next.tune.flash_attention = Some(true);
        return Some(next);
    }
    let (w, h) = (job.width.unwrap_or(m.width), job.height.unwrap_or(m.height));
    if w.min(h) <= 512 {
        return None;
    }
    let shrink = |v: u32| ((v as f32 * 0.75 / 64.0).round() as u32).max(8) * 64;
    next.width = Some(shrink(w));
    next.height = Some(shrink(h));
    Some(next)
}

/// Turns sd.cpp's error output into something a player can act on. The
/// last line is always the generic "generate failed"; the cause comes
/// earlier.
fn engine_error(stderr: &str, stdout: &str, log: &Path, code: Option<i32>) -> EngineError {
    let lines: Vec<String> = stderr.lines().map(clean).filter(|l| !l.is_empty()).collect();
    // Only lines the engine marks as errors can be the cause; the rest of
    // stderr is its normal chatter ("ggml_cuda_init: found 1 CUDA devices").
    let errors: Vec<String> = stderr
        .lines()
        .filter(|l| {
            let low = l.to_lowercase();
            l.contains("[E]") || l.contains("[ERROR]") || low.contains("error") || low.contains("failed") || low.contains("abort")
        })
        .map(clean)
        .filter(|l| !l.is_empty())
        .collect();
    let generic = |l: &str| {
        let l = l.to_lowercase();
        l.contains("generate failed") || l.contains("no latent images generated") || l.contains("no decoded images")
    };
    // Warnings about memory can land in the normal output too.
    let all = format!("{} {}", lines.join(" "), stdout).to_lowercase();
    let memory = [
        "out of memory",
        "cudamalloc",
        "failed to allocate",
        "allocation failed",
        "alloc params backend buffer failed",
        "alloc compute",
        "vk::outofdevicememory",
        "erroroutofdevicememory",
        "not enough memory",
        "too less memory",
        "enough memory available",
        "workspace capacity",
    ]
    .iter()
    .any(|k| all.contains(k));
    let cause = errors.iter().find(|l| !generic(l)).cloned();
    let where_log = format!("The engine's full report is in {}.", log.display());
    let text = if memory {
        format!(
            "The graphics card ran out of memory while drawing. Try Draft quality, or in Studio settings > Advanced settings turn on VAE tiling and Offload to RAM, or choose a smaller model. {where_log}"
        )
    } else if all.contains("lora") {
        format!("The engine could not use the add-on (LoRA) file. Check the path in Studio settings > Advanced settings, or clear it. {where_log}")
    } else if all.contains("load") && (all.contains("model") || all.contains("tensor") || all.contains("gguf")) && !all.contains("sampling") {
        format!(
            "The engine could not load the model files. A download may be incomplete: delete the model in Studio settings and download it again. ({}) {where_log}",
            cause.unwrap_or_default()
        )
    } else {
        match (cause, code.and_then(crash)) {
            (Some(c), _) => format!("The image engine failed: {c}. {where_log}"),
            (None, Some(why)) => format!(
                "The image engine crashed without an error message (Windows: {why}). Try again; if it keeps happening, try Draft quality or the Vulkan engine, and send the report. {where_log}"
            ),
            (None, None) => match code.filter(|c| *c != 1) {
                Some(c) => format!("The image engine stopped without saying why (exit code {c}). {where_log}"),
                None => format!("The image engine failed without saying why. {where_log}"),
            },
        }
    };
    EngineError { text, memory }
}

/// Where a picture is: loading the model, drawing it step by step, or
/// decoding and saving it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Loading,
    Drawing,
    Finishing,
}

/// One progress report: `done` of `total` in this phase, and the engine's
/// own estimate of the time left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Step {
    pub phase: Phase,
    pub done: u32,
    pub total: u32,
    pub eta_secs: Option<u32>,
}

/// Reads the sd program's progress lines, such as
/// `|=====>      |  5/20 - 3.20s/it - ETA 00:48`. The same bar is used for
/// loading weights, the sampling steps and the decoder's tiles; the run
/// with the sampling step count is the drawing, and anything after it is
/// finishing off.
pub struct StepReader {
    steps: u32,
    drawn: bool,
}

impl StepReader {
    pub fn new(steps: u32) -> StepReader {
        StepReader { steps, drawn: false }
    }

    pub fn line(&mut self, raw: &str) -> Option<Step> {
        // Drop colour and erase codes.
        let mut clean = String::with_capacity(raw.len());
        let mut esc = false;
        for ch in raw.chars() {
            match (esc, ch) {
                (false, '\u{1b}') => esc = true,
                (true, c) if c.is_ascii_alphabetic() => esc = false,
                (true, _) => {}
                (false, c) => clean.push(c),
            }
        }
        let after_bar = clean.rsplit('|').next()?.trim();
        let (count, rest) = after_bar.split_once(' ').unwrap_or((after_bar, ""));
        let (done, total) = count.split_once('/')?;
        let (done, total): (u32, u32) = (done.trim().parse().ok()?, total.trim().parse().ok()?);
        if total == 0 || done > total {
            return None;
        }
        let eta_secs = rest.split("ETA ").nth(1).and_then(|t| {
            let parts: Vec<u32> = t.split_whitespace().next()?.split(':').map(|x| x.parse().ok()).collect::<Option<_>>()?;
            Some(parts.iter().fold(0, |acc, v| acc * 60 + v))
        });
        let phase = if total == self.steps && !self.drawn {
            if done == total {
                self.drawn = true;
            }
            Phase::Drawing
        } else if self.drawn {
            Phase::Finishing
        } else {
            Phase::Loading
        };
        Some(Step { phase, done, total, eta_secs })
    }
}

/// The sd program's arguments for one job. Edit models get each reference
/// picture with `-r`; other models use the first one as a starting picture.
pub fn sd_args(m: &ImageModel, job: &ImageJob, file: impl Fn(&ModelFile) -> PathBuf, refs: &[PathBuf], out: &Path) -> Vec<std::ffi::OsString> {
    let mut a: Vec<std::ffi::OsString> = Vec::new();
    for f in &m.files {
        let flag = match f.role.as_str() {
            "model" => "-m",
            "diffusion" => "--diffusion-model",
            "vae" => "--vae",
            "clip_l" => "--clip_l",
            "t5xxl" => "--t5xxl",
            "llm" => "--llm",
            "llm_vision" => "--llm_vision",
            _ => continue,
        };
        a.push(std::ffi::OsString::from(flag));
        a.push(file(f).into_os_string());
    }
    let t = &job.tune;
    let mut prompt = job.prompt.clone();
    if let Some((path, strength)) = &t.lora {
        // sd.cpp takes LoRAs from a folder and a <lora:name:strength> tag.
        if let (Some(dir), Some(stem)) = (path.parent(), path.file_stem()) {
            a.push("--lora-model-dir".into());
            a.push(dir.into());
            prompt.push_str(&format!(" <lora:{}:{strength}>", stem.to_string_lossy()));
        }
    }
    a.push(std::ffi::OsString::from("-p"));
    a.push(std::ffi::OsString::from(prompt));
    let cfg = t.cfg.unwrap_or(m.cfg);
    if cfg > 1.0 && !job.negative.is_empty() {
        a.push(std::ffi::OsString::from("-n"));
        a.push(std::ffi::OsString::from(&job.negative));
    }
    let (w, h) = (job.width.unwrap_or(m.width), job.height.unwrap_or(m.height));
    for (k, v) in [
        ("--seed", job.seed.to_string()),
        ("-W", w.to_string()),
        ("-H", h.to_string()),
        ("--steps", t.steps_for(m.steps).to_string()),
        ("--cfg-scale", cfg.to_string()),
    ] {
        a.push(std::ffi::OsString::from(k));
        a.push(std::ffi::OsString::from(v));
    }
    a.push(std::ffi::OsString::from("--sampling-method"));
    a.push(std::ffi::OsString::from(t.sampler.as_deref().unwrap_or("euler")));
    if let Some(x) = &t.scheduler {
        a.push("--scheduler".into());
        a.push(x.into());
    }
    if let Some(n) = t.threads {
        a.push("--threads".into());
        a.push(n.to_string().into());
    }
    if t.vae_tiling {
        a.push("--vae-tiling".into());
    }
    if let Some(s) = t.flow_shift.or(m.flow_shift) {
        a.push(std::ffi::OsString::from("--flow-shift"));
        a.push(std::ffi::OsString::from(s.to_string()));
    }
    if let Some(x) = &m.model_args {
        a.push(std::ffi::OsString::from("--model-args"));
        a.push(std::ffi::OsString::from(x));
    }
    if t.offload.unwrap_or(m.offload) {
        a.push(std::ffi::OsString::from("--offload-to-cpu"));
    }
    if t.flash_attention.unwrap_or(m.offload) {
        a.push(std::ffi::OsString::from("--diffusion-fa"));
    }
    if m.edit {
        for r in refs {
            a.push("-r".into());
            a.push(r.into());
        }
    } else if let Some(first) = refs.first() {
        a.push("-i".into());
        a.push(first.into());
        a.push("--strength".into());
        a.push("0.6".into());
    }
    a.push("-o".into());
    a.push(out.into());
    a
}

/// The newest release asset whose name has every keyword (any case).
/// The engine downloads to fetch: the program, plus the CUDA runtime when
/// the program is a CUDA build.
#[derive(Debug, Clone, PartialEq)]
pub struct EnginePick {
    pub url: String,
    pub runtime: Option<String>,
}

/// Windows exit codes for a program that could not load: a DLL is missing,
/// or one is the wrong build.
const MISSING_DLL: i32 = 0xC000_0135_u32 as i32;
const BAD_IMAGE: i32 = 0xC000_007B_u32 as i32;

const REPAIR: &str = "The image engine could not start because a file it needs is missing. Open the image studio settings and press Download to repair it.";

fn start_failure(code: i32) -> &'static str {
    if code == MISSING_DLL {
        "a DLL it needs was not found"
    } else {
        "a DLL it loaded is the wrong build"
    }
}

/// Picks this platform's engine from one release's assets (name, url).
///
/// Names look like `sd-master-1a2b3c4-bin-win-vulkan-x64.zip` or
/// `sd-master-1a2b3c4-bin-Linux-Ubuntu-24.04-x86_64-vulkan.zip`. Every
/// keyword must be a whole part of the name, so "win" does not match
/// "Darwin". A CUDA build is taken only for an NVIDIA card and only with its
/// runtime zip; otherwise Vulkan (any card), then a plain CPU build. ROCm
/// builds need AMD's own runtime installed, so they are skipped.
pub fn pick_engine(assets: &[(String, String)], words: &[String], nvidia: bool) -> Option<EnginePick> {
    let parts = |n: &str| n.to_lowercase().trim_end_matches(".zip").split(['-', '_', '.']).map(str::to_string).collect::<Vec<_>>();
    let has = |n: &str, w: &str| {
        let w = w.to_lowercase();
        let p = parts(n);
        // "x86_64" is one keyword but splits into two parts.
        w.split(['-', '_', '.']).all(|piece| p.iter().any(|x| x == piece))
    };
    let zips: Vec<&(String, String)> = assets.iter().filter(|(n, _)| n.to_lowercase().ends_with(".zip")).collect();
    let runtime = zips.iter().find(|(n, _)| n.to_lowercase().starts_with("cudart") && words.iter().all(|w| has(n, w))).map(|(_, u)| u.clone());
    let fits: Vec<&&(String, String)> = zips
        .iter()
        .filter(|(n, _)| {
            let l = n.to_lowercase();
            !l.starts_with("cudart") && !l.contains("rocm") && !l.contains("hip") && words.iter().all(|w| has(n, w))
        })
        .collect();
    let find = |kind: &str| fits.iter().find(|(n, _)| parts(n).iter().any(|p| p.starts_with(kind))).map(|(_, u)| u.clone());
    if nvidia {
        if let (Some(url), Some(rt)) = (find("cuda"), runtime) {
            return Some(EnginePick { url, runtime: Some(rt) });
        }
    }
    if let Some(url) = find("vulkan").or_else(|| find("metal")) {
        return Some(EnginePick { url, runtime: None });
    }
    // A plain build: no GPU word in the name (or "cpu").
    fits.iter().find(|(n, _)| !parts(n).iter().any(|p| p.starts_with("cuda") || p == "vulkan")).map(|(_, u)| EnginePick { url: u.clone(), runtime: None })
}

/// Looks through the newest few releases (the newest can still be uploading
/// its files) for this platform's engine.
async fn release_asset(http: &reqwest::Client, repo: &str, words: &[String], nvidia: bool) -> Result<EnginePick, String> {
    let resp = http
        .get(format!("https://api.github.com/repos/{repo}/releases?per_page=5"))
        .header("User-Agent", "football-simworld")
        .header("Accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .map_err(|e| format!("Could not reach GitHub to fetch the image engine ({e}). Check the internet connection, or use Automatic1111 or Forge."))?;
    let status = resp.status();
    if status.as_u16() == 403 || status.as_u16() == 429 {
        return Err("GitHub is limiting downloads from this connection for now. Try again in an hour, or use Automatic1111 or Forge.".into());
    }
    if !status.is_success() {
        return Err(format!("GitHub answered {status} when looking for the image engine. Try again later, or use Automatic1111 or Forge."));
    }
    let releases: serde_json::Value = resp.json().await.map_err(|e| format!("Could not read GitHub's answer: {e}"))?;
    for r in releases.as_array().into_iter().flatten() {
        if r["draft"].as_bool() == Some(true) || r["prerelease"].as_bool() == Some(true) {
            continue;
        }
        let assets: Vec<(String, String)> = r["assets"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|a| Some((a["name"].as_str()?.to_string(), a["browser_download_url"].as_str()?.to_string())))
            .collect();
        if let Some(p) = pick_engine(&assets, words, nvidia) {
            return Ok(p);
        }
    }
    Err(format!("The image engine releases on GitHub have no download for this PC ({}). Use Automatic1111 or Forge instead.", words.join(" ")))
}

/// Persistent `sd-server` process that keeps diffusion/LLM/VAE weights warm in
/// memory across multiple pictures (dramatically accelerating batches and
/// variations). Transparently falls back to `sd-cli` when `sd-server` is not
/// bundled or refuses to start.
#[derive(Default)]
pub struct SdServer {
    child: Option<tokio::process::Child>,
    port: Option<u16>,
    fingerprint: Option<String>,
    model_id: Option<String>,
    /// A drawing was sent and its answer never read: the render was
    /// cancelled (its future dropped) while the server kept drawing. The
    /// server is restarted before it is used again, so a new job doesn't
    /// queue behind the cancelled one or fight it for graphics memory.
    abandoned: bool,
}

impl SdServer {
    pub fn running(&mut self) -> bool {
        match self.child.as_mut().map(|c| c.try_wait()) {
            Some(Ok(None)) => true,
            Some(_) => {
                self.child = None;
                self.port = None;
                self.fingerprint = None;
                self.model_id = None;
                false
            }
            None => false,
        }
    }

    pub fn active_model(&mut self) -> Option<String> {
        if self.running() {
            self.model_id.clone()
        } else {
            None
        }
    }

    pub async fn stop(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill().await;
            let _ = c.wait().await;
        }
        self.port = None;
        self.fingerprint = None;
        self.model_id = None;
        self.abandoned = false;
    }

    /// Stops the server if a cancelled drawing may still be running on it
    /// (frees the graphics memory now). True when it was stopped.
    pub async fn stop_if_abandoned(&mut self) -> bool {
        if self.abandoned {
            self.stop().await;
            true
        } else {
            false
        }
    }

    /// Tries to draw using a warm `sd-server` instance.
    /// - `Ok(bytes)` on success
    /// - `Err(None)` when `sd-server` is unavailable or unsupported (caller should fall back to `sd-cli`)
    /// - `Err(Some(err))` when `sd-server` was running and returned a concrete generation error
    pub async fn render(
        &mut self,
        local: &LocalImages,
        http: &reqwest::Client,
        m: &ImageModel,
        job: &ImageJob,
        on_step: &(dyn Fn(Step) + Send + Sync),
    ) -> Result<Vec<u8>, Option<String>> {
        let srv = local.server_path().ok_or(None)?;
        if local.missing_runtime().is_some() || !local.installed(m) {
            return Err(None);
        }
        let job = local.with_lightning(m, job);
        let lora_dir = job.tune.lora.as_ref().and_then(|(p, _)| p.parent()).map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
        let offload = job.tune.offload.unwrap_or(m.offload);
        let fa = job.tune.flash_attention.unwrap_or(m.offload);
        let shift = job.tune.flow_shift.or(m.flow_shift);
        let fp = format!(
            "{}|off={offload}|fa={fa}|vt={}|sh={:?}|ld={lora_dir}|th={:?}",
            m.id, job.tune.vae_tiling, shift, job.tune.threads
        );

        self.stop_if_abandoned().await;
        let port = if self.running() && self.fingerprint.as_deref() == Some(fp.as_str()) {
            self.port.unwrap()
        } else {
            self.stop().await;
            on_step(Step { phase: Phase::Loading, done: 0, total: 1, eta_secs: None });
            let port = crate::local::free_port().ok_or(None)?;
            let mut cmd = tokio::process::Command::new(&srv);
            cmd.args(["--listen-ip", "127.0.0.1", "--listen-port", &port.to_string()]);
            for f in &m.files {
                let flag = match f.role.as_str() {
                    "model" => "-m",
                    "diffusion" => "--diffusion-model",
                    "vae" => "--vae",
                    "clip_l" => "--clip_l",
                    "t5xxl" => "--t5xxl",
                    "llm" => "--llm",
                    "llm_vision" => "--llm_vision",
                    _ => continue,
                };
                cmd.arg(flag).arg(local.file_path(f));
            }
            if !lora_dir.is_empty() {
                cmd.arg("--lora-model-dir").arg(&lora_dir);
            }
            if let Some(s) = shift {
                cmd.arg("--flow-shift").arg(s.to_string());
            }
            if let Some(x) = &m.model_args {
                cmd.arg("--model-args").arg(x);
            }
            if offload {
                cmd.arg("--offload-to-cpu");
            }
            if fa {
                cmd.arg("--diffusion-fa");
            }
            if job.tune.vae_tiling {
                cmd.arg("--vae-tiling");
            }
            if let Some(n) = job.tune.threads {
                cmd.arg("--threads").arg(n.to_string());
            }
            cmd.current_dir(srv.parent().unwrap_or(&local.dir))
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .kill_on_drop(true);
            #[cfg(windows)]
            {
                cmd.creation_flags(0x0800_0000);
            }
            let child = cmd.spawn().map_err(|_| None)?;
            self.child = Some(child);
            self.port = Some(port);
            self.fingerprint = Some(fp);
            self.model_id = Some(m.id.clone());

            let base = format!("http://127.0.0.1:{port}");
            let mut ready = false;
            for _ in 0..240 {
                if !self.running() {
                    break;
                }
                if let Ok(r) = http.get(format!("{base}/v1/models")).timeout(Duration::from_secs(2)).send().await {
                    if r.status().is_success() {
                        ready = true;
                        break;
                    }
                }
                tokio::time::sleep(Duration::from_millis(500)).await;
            }
            if !ready {
                self.stop().await;
                return Err(None);
            }
            port
        };

        let mut prompt = job.prompt.clone();
        if let Some((path, strength)) = &job.tune.lora {
            if let Some(stem) = path.file_stem() {
                prompt.push_str(&format!(" <lora:{}:{strength}>", stem.to_string_lossy()));
            }
        }
        let (w, h) = (job.width.unwrap_or(m.width), job.height.unwrap_or(m.height));
        let steps = job.tune.steps_for(m.steps);
        let cfg = job.tune.cfg.unwrap_or(m.cfg);
        let sampler = job.tune.sampler.as_deref().unwrap_or("euler");
        let base = format!("http://127.0.0.1:{port}");
        let limit = if m.offload { 1800 } else { 600 };

        on_step(Step { phase: Phase::Drawing, done: 0, total: steps, eta_secs: None });

        let mut extra = json!({
            "seed": job.seed,
            "steps": steps,
            "cfg_scale": cfg,
            "sampling_method": sampler,
        });
        if cfg > 1.0 && !job.negative.is_empty() {
            extra["negative_prompt"] = json!(job.negative);
        }
        if let Some(sched) = &job.tune.scheduler {
            extra["scheduler"] = json!(sched);
        }
        let size = format!("{w}x{h}");

        // Cleared once the answer is in: still set means the render was dropped.
        self.abandoned = true;
        let resp = if job.refs.is_empty() {
            let mut body = json!({
                "prompt": prompt,
                "n": 1,
                "size": size,
                "response_format": "b64_json",
                "seed": job.seed,
                "steps": steps,
                "cfg_scale": cfg,
                "sampling_method": sampler,
            });
            if cfg > 1.0 && !job.negative.is_empty() {
                body["negative_prompt"] = json!(job.negative);
            }
            if let Some(sched) = &job.tune.scheduler {
                body["scheduler"] = json!(sched);
            }
            http.post(format!("{base}/v1/images/generations")).json(&body).timeout(Duration::from_secs(limit)).send().await
        } else {
            let mut form = reqwest::multipart::Form::new()
                .text("prompt", prompt)
                .text("size", size)
                .text("response_format", "b64_json")
                .text("extra_args", extra.to_string());
            for (i, bytes) in job.refs.iter().enumerate() {
                let part = reqwest::multipart::Part::bytes(bytes.clone())
                    .file_name(format!("ref{i}.png"))
                    .mime_str("image/png")
                    .map_err(|e| Some(e.to_string()))?;
                form = form.part("image[]", part);
            }
            http.post(format!("{base}/v1/images/edits")).multipart(form).timeout(Duration::from_secs(limit)).send().await
        };

        let resp = match resp {
            Ok(r) => r,
            Err(_) => {
                // Server crashed or dropped connection: clean up and fall back to sd-cli.
                self.stop().await;
                return Err(None);
            }
        };
        // The server has answered: nothing is left running on it.
        self.abandoned = false;
        let status = resp.status();
        if status.as_u16() == 404 || status.as_u16() == 405 || status.as_u16() == 501 {
            // Older sd-server without this endpoint: stop it so it doesn't
            // hold graphics memory while sd-cli draws, then fall back.
            self.stop().await;
            return Err(None);
        }
        let v: serde_json::Value = resp.json().await.map_err(|_| None)?;
        if !status.is_success() {
            let msg = v["error"]["message"].as_str().or_else(|| v["error"].as_str()).unwrap_or("server error");
            if msg.to_lowercase().contains("out of memory") || msg.to_lowercase().contains("alloc") {
                self.stop().await;
                return Err(None); // Let sd-cli OOM lean-retry handle frugal fallback.
            }
            return Err(Some(format!("The warm image server failed ({status}): {msg}")));
        }
        on_step(Step { phase: Phase::Finishing, done: 1, total: 1, eta_secs: None });
        let b64 = v["data"][0]["b64_json"].as_str().ok_or(None)?;
        base64::engine::general_purpose::STANDARD.decode(b64).map_err(|e| Some(e.to_string()))
    }
}

/// Maps sd.cpp sampler names to Automatic1111/Forge API sampler names.
fn a1111_sampler(s: &str) -> &'static str {
    match s {
        "euler" => "Euler",
        "euler_a" => "Euler a",
        "heun" => "Heun",
        "dpm2" => "DPM2",
        "dpm++2s_a" => "DPM++ 2S a",
        "dpm++2m" => "DPM++ 2M",
        "dpm++2mv2" => "DPM++ 2M SDE",
        "lcm" => "LCM",
        "ddim_trailing" => "DDIM",
        _ => "Euler a",
    }
}

/// Automatic1111 or Forge: the txt2img API on the player's own server.
pub async fn render_a1111(http: &reqwest::Client, base: &str, job: &ImageJob) -> Result<Vec<u8>, String> {
    // SD 1.5/XL servers like about 0.6 of the studio's frame size (832 x 1024
    // becomes 512 x 640); the quality setting has already scaled the frame.
    let fit = |v: u32| ((((v as f32) * 0.62) / 64.0).round() as u32).clamp(6, 16) * 64;
    let (w, h) = match (job.width, job.height) {
        (Some(w), Some(h)) => (fit(w), fit(h)),
        _ => (512, 640),
    };
    let sampler = job.tune.sampler.as_deref().map(a1111_sampler).unwrap_or("Euler a");
    let mut body = json!({
        "prompt": job.prompt,
        "negative_prompt": job.negative,
        "seed": job.seed,
        "steps": job.tune.steps_for(24),
        "width": w,
        "height": h,
        "cfg_scale": job.tune.cfg.unwrap_or(7.0),
        "sampler_name": sampler,
    });
    if let Some(sched) = &job.tune.scheduler {
        body["scheduler"] = json!(sched);
    }
    let endpoint = if let Some(first) = job.refs.first() {
        body["init_images"] = json!([base64::engine::general_purpose::STANDARD.encode(first)]);
        body["denoising_strength"] = json!(0.55);
        "img2img"
    } else {
        "txt2img"
    };
    let url = format!("{}/sdapi/v1/{endpoint}", base.trim_end_matches('/'));
    let resp = http.post(&url).json(&body).timeout(Duration::from_secs(300)).send().await.map_err(|e| format!("Could not reach {base}: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("The image server answered {}. Is it started with --api?", resp.status()));
    }
    let v: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    let b64 = v["images"][0].as_str().ok_or("The image server sent no picture.")?;
    base64::engine::general_purpose::STANDARD.decode(b64).map_err(|e| e.to_string())
}

/// An online provider (OpenAI's images API).
pub async fn render_online(http: &reqwest::Client, p: &OnlineImages, key: &str, job: &ImageJob) -> Result<Vec<u8>, String> {
    let size = match (job.width, job.height) {
        (Some(w), Some(h)) if w > h => "1536x1024",
        (Some(w), Some(h)) if h > w => "1024x1536",
        _ => "1024x1024",
    };
    let prompt = format!("{} Avoid: {}.", job.prompt, job.negative);
    // Draft and High map onto the provider's own levels (cheaper and faster, or finer).
    let quality = match job.tune.step_scale {
        s if s < 0.8 => "low",
        s if s > 1.2 => "high",
        _ => "medium",
    };
    let base = p.base_url.trim_end_matches('/');
    let req = if job.refs.is_empty() {
        let body = json!({ "model": p.model, "prompt": prompt, "size": size, "quality": quality, "n": 1 });
        http.post(format!("{base}/images/generations")).json(&body)
    } else {
        // The edits endpoint takes several pictures: the person first, then the kit and crest.
        let mut form = reqwest::multipart::Form::new().text("model", p.model.clone()).text("prompt", prompt).text("size", size).text("quality", quality);
        for (i, bytes) in job.refs.iter().enumerate() {
            let part = reqwest::multipart::Part::bytes(bytes.clone()).file_name(format!("ref{i}.png")).mime_str("image/png").map_err(|e| e.to_string())?;
            form = form.part("image[]", part);
        }
        http.post(format!("{base}/images/edits")).multipart(form)
    };
    let resp = req.bearer_auth(key).timeout(Duration::from_secs(180)).send().await.map_err(|e| format!("Could not reach {}: {e}", p.name))?;
    let status = resp.status();
    let v: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        let msg = v["error"]["message"].as_str().unwrap_or("no message");
        return Err(format!("{} refused the picture ({status}): {msg}", p.name));
    }
    let b64 = v["data"][0]["b64_json"].as_str().ok_or("No picture came back.")?;
    base64::engine::general_purpose::STANDARD.decode(b64).map_err(|e| e.to_string())
}

/// The built-in ComfyUI graph for Qwen-Image-Edit (2509 or 2511): up to
/// three reference pictures, already uploaded under `images`. With none it
/// draws from the prompt alone.
pub fn comfy_graph(c: &ComfyConfig, job: &ImageJob, images: &[String]) -> serde_json::Value {
    let (w, h) = (job.width.unwrap_or(1024), job.height.unwrap_or(1024));
    let loader = if c.unet.to_lowercase().ends_with(".gguf") {
        json!({ "class_type": "UnetLoaderGGUF", "inputs": { "unet_name": c.unet } })
    } else {
        json!({ "class_type": "UNETLoader", "inputs": { "unet_name": c.unet, "weight_dtype": "default" } })
    };
    let mut g = json!({
        "1": loader,
        "2": { "class_type": "CLIPLoader", "inputs": { "clip_name": c.clip, "type": "qwen_image" } },
        "3": { "class_type": "VAELoader", "inputs": { "vae_name": c.vae } },
        "4": { "class_type": "ModelSamplingAuraFlow", "inputs": { "model": ["1", 0], "shift": 3.0 } },
        "20": { "class_type": "TextEncodeQwenImageEditPlus", "inputs": { "clip": ["2", 0], "vae": ["3", 0], "prompt": job.prompt } },
        "21": { "class_type": "TextEncodeQwenImageEditPlus", "inputs": { "clip": ["2", 0], "vae": ["3", 0], "prompt": "" } },
        "30": { "class_type": "EmptySD3LatentImage", "inputs": { "width": w, "height": h, "batch_size": 1 } },
        "40": { "class_type": "KSampler", "inputs": {
            "model": ["4", 0], "seed": job.seed, "steps": job.tune.steps_for(c.steps), "cfg": job.tune.cfg.unwrap_or(c.cfg), "sampler_name": job.tune.sampler.as_deref().unwrap_or("euler"), "scheduler": job.tune.scheduler.as_deref().unwrap_or("simple"),
            "positive": ["20", 0], "negative": ["21", 0], "latent_image": ["30", 0], "denoise": 1.0 } },
        "50": { "class_type": "VAEDecode", "inputs": { "samples": ["40", 0], "vae": ["3", 0] } },
        "60": { "class_type": "SaveImage", "inputs": { "images": ["50", 0], "filename_prefix": "fsw-studio" } },
    });
    for (i, name) in images.iter().take(3).enumerate() {
        let node = format!("{}", 10 + i);
        g[&node] = json!({ "class_type": "LoadImage", "inputs": { "image": name } });
        for enc in ["20", "21"] {
            g[enc]["inputs"][format!("image{}", i + 1)] = json!([node, 0]);
        }
    }
    g
}

/// Fills a saved API-format workflow's placeholders.
pub fn comfy_fill(workflow: &str, job: &ImageJob, images: &[String]) -> Result<serde_json::Value, String> {
    // A JSON string without its outer quotes, so it can sit inside the workflow's own string.
    let esc = |s: &str| {
        let j = serde_json::to_string(s).unwrap_or_default();
        j[1..j.len() - 1].to_string()
    };
    let mut t = workflow
        .replace("\"{{seed}}\"", &job.seed.to_string())
        .replace("\"{{width}}\"", &job.width.unwrap_or(1024).to_string())
        .replace("\"{{height}}\"", &job.height.unwrap_or(1024).to_string())
        .replace("{{prompt}}", &esc(&job.prompt))
        .replace("{{negative}}", &esc(&job.negative));
    for i in 0..3 {
        let name = images.get(i).or(images.first()).cloned().unwrap_or_default();
        t = t.replace(&format!("{{{{image{}}}}}", i + 1), &esc(&name));
    }
    serde_json::from_str(&t).map_err(|e| format!("The ComfyUI workflow is not valid JSON: {e}"))
}

/// ComfyUI running on the player's PC: uploads the pictures, queues the
/// graph and waits for the first picture it saves.
pub async fn render_comfy(http: &reqwest::Client, c: &ComfyConfig, job: &ImageJob) -> Result<Vec<u8>, String> {
    render_comfy_with_progress(http, c, job, &|_| {}).await
}

/// Like [`render_comfy`], reporting queue/running phases to `on_step`.
pub async fn render_comfy_with_progress(
    http: &reqwest::Client,
    c: &ComfyConfig,
    job: &ImageJob,
    on_step: &(dyn Fn(Step) + Send + Sync),
) -> Result<Vec<u8>, String> {
    let base = c.url.trim_end_matches('/');
    let mut names = Vec::new();
    on_step(Step { phase: Phase::Loading, done: 0, total: job.refs.len().max(1) as u32, eta_secs: None });
    for (i, bytes) in job.refs.iter().enumerate() {
        let part = reqwest::multipart::Part::bytes(bytes.clone())
            .file_name(format!("fsw-ref-{}-{i}.png", job.seed))
            .mime_str("image/png")
            .map_err(|e| e.to_string())?;
        let form = reqwest::multipart::Form::new().part("image", part).text("overwrite", "true");
        let r = http.post(format!("{base}/upload/image")).multipart(form).send().await.map_err(|e| format!("Could not reach ComfyUI at {base}: {e}"))?;
        let v: serde_json::Value = r.json().await.map_err(|e| e.to_string())?;
        names.push(v["name"].as_str().ok_or("ComfyUI did not take the picture.")?.to_string());
    }
    let graph = if c.workflow.trim().is_empty() {
        comfy_graph(c, job, &names)
    } else {
        let text = std::fs::read_to_string(&c.workflow).map_err(|e| format!("Could not read the workflow {}: {e}", c.workflow))?;
        comfy_fill(&text, job, &names)?
    };
    let r = http
        .post(format!("{base}/prompt"))
        .json(&json!({ "prompt": graph, "client_id": "football-simworld" }))
        .send()
        .await
        .map_err(|e| format!("Could not reach ComfyUI at {base}: {e}"))?;
    let status = r.status();
    let v: serde_json::Value = r.json().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        let msg = v["error"]["message"].as_str().unwrap_or("no message");
        return Err(format!("ComfyUI refused the job ({status}): {msg}. Check the model file names in the studio settings."));
    }
    let id = v["prompt_id"].as_str().ok_or("ComfyUI sent no job id.")?.to_string();
    let started = std::time::Instant::now();
    let total_steps = job.tune.steps_for(c.steps);
    let mut marked_running = false;
    loop {
        if started.elapsed() > Duration::from_secs(1800) {
            return Err("ComfyUI took too long.".into());
        }
        tokio::time::sleep(Duration::from_millis(1000)).await;
        if !marked_running {
            if let Ok(qr) = http.get(format!("{base}/queue")).timeout(Duration::from_secs(2)).send().await {
                if let Ok(qv) = qr.json::<serde_json::Value>().await {
                    let is_running = qv["queue_running"]
                        .as_array()
                        .is_some_and(|arr| arr.iter().any(|item| item.get(1).and_then(|x| x.as_str()) == Some(id.as_str())));
                    if is_running {
                        marked_running = true;
                        on_step(Step { phase: Phase::Drawing, done: 0, total: total_steps, eta_secs: None });
                    }
                }
            }
        }
        let Ok(r) = http.get(format!("{base}/history/{id}")).send().await else { continue };
        let Ok(h) = r.json::<serde_json::Value>().await else { continue };
        let Some(entry) = h.get(&id) else { continue };
        if entry["status"]["status_str"].as_str() == Some("error") {
            return Err("ComfyUI stopped with an error; its own window says why.".into());
        }
        let Some(outputs) = entry["outputs"].as_object() else { continue };
        let img = outputs.values().find_map(|o| o["images"].as_array().and_then(|a| a.first()).cloned());
        let Some(img) = img else { continue };
        on_step(Step { phase: Phase::Finishing, done: 1, total: 1, eta_secs: None });
        let q = [
            ("filename", img["filename"].as_str().unwrap_or("")),
            ("subfolder", img["subfolder"].as_str().unwrap_or("")),
            ("type", img["type"].as_str().unwrap_or("output")),
        ];
        let url = reqwest::Url::parse_with_params(&format!("{base}/view"), q).map_err(|e| e.to_string())?;
        let bytes = http.get(url).send().await.map_err(|e| e.to_string())?.bytes().await.map_err(|e| e.to_string())?;
        return Ok(bytes.to_vec());
    }
}

/// Verifies connectivity to the currently selected image backend.
pub async fn test_connection(
    http: &reqwest::Client,
    local: &LocalImages,
    cat: &ImageCatalogue,
    config: &ImageConfig,
    api_key: Option<&str>,
) -> Result<String, String> {
    match config.mode {
        ImageMode::Off => Ok("Classic art mode is active (no AI engine needed).".into()),
        ImageMode::Local => {
            if !local.engine_ready() {
                if let Some(rt) = local.missing_runtime() {
                    return Err(format!("Built-in engine is missing runtime file {rt}."));
                }
                return Err("Built-in image engine is not installed yet.".into());
            }
            let m = config.local_model.as_deref().and_then(|id| cat.model(id)).ok_or("No local model selected.")?;
            if !local.installed(m) {
                return Err(format!("{} is not downloaded yet.", m.name));
            }
            let warm = if local.server_path().is_some() { " (warm sd-server available)" } else { " (sd-cli mode)" };
            Ok(format!("Built-in engine ready with {}{warm}.", m.name))
        }
        ImageMode::External => {
            let base = config.external_url.trim_end_matches('/');
            let r = http
                .get(format!("{base}/sdapi/v1/sd-models"))
                .timeout(Duration::from_secs(5))
                .send()
                .await
                .map_err(|e| format!("Could not reach {base}: {e}"))?;
            if !r.status().is_success() {
                return Err(format!("Server at {base} answered {}. Make sure it was started with --api.", r.status()));
            }
            let count = r.json::<serde_json::Value>().await.ok().and_then(|v| v.as_array().map(|a| a.len())).unwrap_or(0);
            Ok(format!("Connected to Automatic1111/Forge at {base} ({count} checkpoint{} found).", if count == 1 { "" } else { "s" }))
        }
        ImageMode::Comfy => {
            let base = config.comfy.url.trim_end_matches('/');
            let r = http
                .get(format!("{base}/system_stats"))
                .timeout(Duration::from_secs(5))
                .send()
                .await
                .map_err(|e| format!("Could not reach ComfyUI at {base}: {e}"))?;
            if !r.status().is_success() {
                return Err(format!("ComfyUI at {base} answered {}.", r.status()));
            }
            let v: serde_json::Value = r.json().await.unwrap_or_default();
            let dev = v["devices"][0]["name"].as_str().unwrap_or("GPU");
            Ok(format!("Connected to ComfyUI at {base} ({dev})."))
        }
        ImageMode::Online => {
            let o = cat.online(&config.online_provider).ok_or("Unknown online provider.")?;
            let key = api_key.filter(|k| !k.trim().is_empty()).ok_or("No API key saved for this provider.")?;
            let base = o.base_url.trim_end_matches('/');
            let r = http
                .get(format!("{base}/models"))
                .bearer_auth(key)
                .timeout(Duration::from_secs(8))
                .send()
                .await
                .map_err(|e| format!("Could not reach {}: {e}", o.name))?;
            if !r.status().is_success() {
                return Err(format!("{} rejected the key ({}).", o.name, r.status()));
            }
            Ok(format!("Connected to {} ({}).", o.name, o.model))
        }
    }
}

/// True when the bytes are a PNG (a cheap check that a renderer sent a picture).
pub fn is_png(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0x89, b'P', b'N', b'G'])
}

#[cfg(test)]
mod tests {
    #[test]
    fn quality_and_advanced_settings_reach_the_engine() {
        let c = ImageCatalogue::built_in();
        let m = c.model("qwen-edit-2511-q3km").unwrap();
        let args = |cfg: &ImageConfig, q: Quality| {
            let (_, tune) = cfg.tune(q);
            let job = ImageJob { prompt: "kit".into(), seed: 1, width: Some(512), height: Some(640), tune, ..Default::default() };
            sd_args(m, &job, |f| PathBuf::from(&f.file), &[], Path::new("o.png"))
                .into_iter()
                .map(|a| a.to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join(" ")
        };
        let mut cfg = ImageConfig::default();
        assert!(args(&cfg, Quality::Draft).contains(&format!("--steps {}", (m.steps as f32 * 0.6).round() as u32)));
        assert!(args(&cfg, Quality::High).contains(&format!("--steps {}", (m.steps as f32 * 1.5).round() as u32)));
        assert_eq!(cfg.tune(Quality::Draft).0, 0.625);
        // Advanced settings win once switched on, and a LoRA is passed by folder and tag.
        cfg.advanced = Advanced {
            on: true,
            size_pct: Some(50),
            steps: Some(8),
            cfg: Some(1.0),
            sampler: Some("dpm++2m".into()),
            offload: Some(false),
            vae_tiling: true,
            lora: "/loras/qwen-edit-lightning-8step.safetensors".into(),
            ..Advanced::default()
        };
        let a = args(&cfg, Quality::High);
        assert!(a.contains("--steps 8") && a.contains("--cfg-scale 1") && a.contains("--sampling-method dpm++2m") && a.contains("--vae-tiling"), "{a}");
        assert!(!a.contains("--offload-to-cpu"), "{a}");
        assert!(a.contains("--lora-model-dir /loras") && a.contains("<lora:qwen-edit-lightning-8step:1>"), "{a}");
        assert_eq!(cfg.tune(Quality::High).0, 0.5);
        // A sampler the engine does not know is ignored.
        cfg.advanced.sampler = Some("magic".into());
        assert!(args(&cfg, Quality::Standard).contains("--sampling-method euler"));
    }

    #[test]
    fn reads_the_engines_progress_lines() {
        let mut p = StepReader::new(20);
        assert_eq!(p.line("loading tensors"), None);
        let load = p.line("|=========>                  | 812/2400 - 85.12it/s\u{1b}[K").unwrap();
        assert_eq!((load.phase, load.done, load.total), (Phase::Loading, 812, 2400));
        let draw = p.line("|=====>                       |  5/20 - 3.20s/it - ETA 00:48\u{1b}[K").unwrap();
        assert_eq!(draw, Step { phase: Phase::Drawing, done: 5, total: 20, eta_secs: Some(48) });
        let long = p.line("|==>  |  2/20 - 61.00s/it - ETA 1:02:05").unwrap();
        assert_eq!(long.eta_secs, Some(3725));
        assert_eq!(p.line("|=============| 20/20 - 3.10s/it").unwrap().phase, Phase::Drawing);
        assert_eq!(p.line("|=====>  | 3/16 - 0.40s/it").unwrap().phase, Phase::Finishing);
    }

    #[test]
    fn a_16_gb_card_fits_the_16_gb_build_and_a_downloaded_model_is_used() {
        let cat = ImageCatalogue::built_in();
        // nvidia-smi reports a 16 GB card as about 15.9 GB.
        assert_eq!(cat.recommend_edit(Some(15.93)).map(|m| m.id.as_str()), Some("qwen-edit-2511-q4km"));
        assert!(!fits(cat.model("qwen-edit-2511-q5km").unwrap(), 15.93));
        // Nothing chosen, Q3_K_M downloaded: that one, not the bigger recommendation.
        let m = cat.active(None, Some(15.93), |m| m.id == "qwen-edit-2511-q3km").unwrap();
        assert_eq!(m.id, "qwen-edit-2511-q3km");
        // Nothing downloaded: the recommendation.
        assert_eq!(cat.active(None, Some(15.93), |_| false).unwrap().id, "qwen-edit-2511-q4km");
        // A choice always wins.
        assert_eq!(cat.active(Some("qwen-edit-2511-q2k"), Some(15.93), |_| true).unwrap().id, "qwen-edit-2511-q2k");
    }

    #[test]
    fn picks_the_engine_from_current_release_names() {
        let names = [
            "sd-master-1a2b3c4-bin-win-cpu-x64.zip",
            "sd-master-1a2b3c4-bin-win-cuda12-x64.zip",
            "sd-master-1a2b3c4-bin-win-vulkan-x64.zip",
            "sd-master-1a2b3c4-bin-win-rocm-6.4.2-x64.zip",
            "cudart-sd-bin-win-cu12-x64.zip",
            "sd-master-1a2b3c4-bin-Darwin-macOS-15.7-arm64.zip",
            "sd-master-1a2b3c4-bin-Linux-Ubuntu-24.04-x86_64.zip",
            "sd-master-1a2b3c4-bin-Linux-Ubuntu-24.04-x86_64-vulkan.zip",
            "sd-master-1a2b3c4-bin-Linux-Ubuntu-24.04-x86_64-rocm-6.4.zip",
        ];
        let assets: Vec<(String, String)> = names.iter().map(|n| (n.to_string(), format!("https://x/{n}"))).collect();
        let cat: ImageCatalogue = serde_json::from_str(BUILT_IN).unwrap();
        let words = |p: &str| cat.sd_cpp.keywords[p].clone();
        let url = |p: Option<EnginePick>| p.map(|p| (p.url.rsplit('/').next().unwrap().to_string(), p.runtime.is_some()));

        assert_eq!(url(pick_engine(&assets, &words("windows-x86_64"), true)), Some(("sd-master-1a2b3c4-bin-win-cuda12-x64.zip".into(), true)));
        assert_eq!(url(pick_engine(&assets, &words("windows-x86_64"), false)), Some(("sd-master-1a2b3c4-bin-win-vulkan-x64.zip".into(), false)));
        assert_eq!(url(pick_engine(&assets, &words("macos-aarch64"), false)), Some(("sd-master-1a2b3c4-bin-Darwin-macOS-15.7-arm64.zip".into(), false)));
        assert_eq!(url(pick_engine(&assets, &words("linux-x86_64"), true)), Some(("sd-master-1a2b3c4-bin-Linux-Ubuntu-24.04-x86_64-vulkan.zip".into(), false)));
        assert_eq!(pick_engine(&assets, &words("windows-aarch64"), false), None);
        // Without a Vulkan build, a CPU-only list still gives the plain build.
        let cpu: Vec<_> = assets.iter().filter(|(n, _)| n.contains("win-cpu")).cloned().collect();
        assert!(pick_engine(&cpu, &words("windows-x86_64"), true).is_some());
    }

    use super::*;

    #[test]
    fn built_in_image_models_allow_commercial_use() {
        let c = ImageCatalogue::built_in();
        assert!(c.models.len() >= 3);
        for m in &c.models {
            assert!(COMMERCIAL_LICENCES.contains(&m.licence.as_str()), "{} has licence {}", m.id, m.licence);
            for f in &m.files {
                assert!(f.url.ends_with(&f.file), "{}", f.url);
            }
        }
        assert_eq!(c.recommend_edit(Some(16.0)).unwrap().id, "qwen-edit-2511-q4km");
        assert_eq!(c.recommend_edit(Some(12.0)).unwrap().id, "qwen-edit-2511-q3km");
        assert_eq!(c.recommend_edit(Some(24.0)).unwrap().id, "qwen-edit-2511-q5km");
        assert!(c.recommend_edit(Some(6.0)).is_none());
        assert_eq!(c.recommend(Some(6.0)).unwrap().id, "sd15");
        assert!(c.recommend(Some(2.0)).is_none());
        assert!(c.online("openai").is_some());
    }

    #[test]
    fn qwen_edit_gets_reference_pictures_and_its_flags() {
        let c = ImageCatalogue::built_in();
        let m = c.model("qwen-edit-2511-q4km").unwrap();
        assert!(m.edit && m.offload && m.licence == "Apache-2.0");
        let job =
            ImageJob { prompt: "put him in the kit".into(), seed: 5, width: Some(832), height: Some(1024), refs: vec![vec![1], vec![2]], ..Default::default() };
        let refs = [PathBuf::from("a.png"), PathBuf::from("b.png")];
        let args: Vec<String> =
            sd_args(m, &job, |f| PathBuf::from(&f.file), &refs, Path::new("out.png")).into_iter().map(|a| a.to_string_lossy().into_owned()).collect();
        let joined = args.join(" ");
        assert!(joined.contains("--diffusion-model qwen-image-edit-2511-Q4_K_M.gguf"), "{joined}");
        assert!(joined.contains("--llm ") && joined.contains("--vae qwen_image_vae.safetensors"));
        assert!(joined.contains("--model-args qwen_image_zero_cond_t=true") && joined.contains("--flow-shift 3"));
        assert!(joined.contains("-r a.png -r b.png") && joined.contains("-W 832 -H 1024"));
        // A plain model uses the first picture as a starting point instead.
        let sd = c.model("sd15").unwrap();
        let args: Vec<String> =
            sd_args(sd, &job, |f| PathBuf::from(&f.file), &refs, Path::new("o.png")).into_iter().map(|a| a.to_string_lossy().into_owned()).collect();
        assert!(args.join(" ").contains("-i a.png --strength 0.6") && !args.contains(&"-r".to_string()));
    }

    #[test]
    fn comfy_graph_wires_each_reference_picture() {
        let cfg = ComfyConfig::default();
        let job = ImageJob { prompt: "kit".into(), seed: 9, width: Some(832), height: Some(1024), ..Default::default() };
        let g = comfy_graph(&cfg, &job, &["a.png".into(), "b.png".into()]);
        assert_eq!(g["1"]["class_type"], "UnetLoaderGGUF");
        assert_eq!(g["20"]["inputs"]["image2"], json!(["11", 0]));
        assert!(g["20"]["inputs"].get("image3").is_none());
        assert_eq!(g["30"]["inputs"]["width"], 832);
        let wf = r#"{"1":{"inputs":{"seed":"{{seed}}","text":"{{prompt}}","image":"{{image2}}","w":"{{width}}"}}}"#;
        let filled = comfy_fill(wf, &ImageJob { prompt: "say \"hi\"".into(), seed: 3, ..job }, &["x.png".into(), "y.png".into()]).unwrap();
        assert_eq!(filled["1"]["inputs"]["seed"], 3);
        assert_eq!(filled["1"]["inputs"]["text"], "say \"hi\"");
        assert_eq!(filled["1"]["inputs"]["image"], "y.png");
        assert_eq!(filled["1"]["inputs"]["w"], 832);
    }

    #[test]
    fn fast_mode_uses_the_lightning_lora_when_downloaded() {
        let root = std::env::temp_dir().join(format!("fsw-fast-{}", std::process::id()));
        let local = LocalImages::new(&root);
        let cat = ImageCatalogue::built_in();
        let m = cat.models.iter().find(|m| m.lightning.is_some()).expect("a model with fast mode").clone();
        let l = m.lightning.clone().unwrap();
        assert_eq!(l.licence, "Apache-2.0");
        let on = |q: Quality| {
            let c = ImageConfig { lightning: true, ..ImageConfig::default() };
            ImageJob { prompt: "p".into(), tune: c.tune(q).1, ..Default::default() }
        };
        // Not downloaded: the job is unchanged.
        assert_eq!(local.with_lightning(&m, &on(Quality::Standard)).tune.lora, None);
        std::fs::create_dir_all(root.join("ai/images/models")).unwrap();
        std::fs::write(local.file_path(&l.file), b"x").unwrap();
        let j = local.with_lightning(&m, &on(Quality::Standard));
        assert_eq!(j.tune.lora.as_ref().map(|x| x.0.clone()), Some(local.file_path(&l.file)));
        assert_eq!((j.tune.steps, j.tune.cfg), (Some(4), Some(1.0)));
        assert_eq!(local.with_lightning(&m, &on(Quality::High)).tune.steps, Some(8));
        let a = sd_args(&m, &j, |f| local.file_path(f), &[], Path::new("o.png")).iter().map(|x| x.to_string_lossy().into_owned()).collect::<Vec<_>>().join(" ");
        assert!(a.contains("<lora:Qwen-Image-Edit-2511-Lightning-4steps-V1.0-bf16:1>") && a.contains("--steps 4") && a.contains("--cfg-scale 1"), "{a}");
        // Off: unchanged.
        let off = ImageJob { tune: ImageConfig::default().tune(Quality::Standard).1, ..Default::default() };
        assert_eq!(local.with_lightning(&m, &off).tune.lora, None);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn explains_the_engines_errors() {
        let log = Path::new("engine-log.txt");
        // Out of graphics memory: the cause comes before the generic last line.
        let oom = "[E] ggml_backend_cuda_buffer_type_alloc_buffer: allocating 2048.00 MiB on device 0: cudaMalloc failed: out of memory --- ggml-cuda.cu:700\n\
                   [E] diffusion graph allocation failed --- ggml_runner.h:325\n[E] generate failed --- main.cpp:1021\n";
        let e = engine_error(oom, "", log, Some(1));
        assert!(e.memory && e.text.contains("ran out of memory"), "{}", e.text);
        // Colour codes and file names go; the real cause is shown.
        let other = "\u{1b}[31;1m[E]\u{1b}[0m failed to encode reference image 0 --- image.cpp:432\n[E] generate failed --- main.cpp:1021\n";
        let e = engine_error(other, "[I] loading model", log, Some(1));
        assert!(!e.memory && e.text.contains("failed to encode reference image 0") && !e.text.contains("main.cpp"), "{}", e.text);
        // Only the generic line: say so, and where the full report is.
        let e = engine_error("[E] generate failed --- main.cpp:1021\n", "", log, Some(1));
        assert!(e.text.contains("without saying why") && e.text.contains("engine-log.txt"), "{}", e.text);
        // A crash: its normal chatter is not the cause; the crash is named.
        let chatter = "ggml_cuda_init: found 1 CUDA devices (Total VRAM: 16283 MiB):\n  Device 0: NVIDIA GeForce RTX 5060 Ti\n";
        let e = engine_error(chatter, "", log, Some(0xC000_0005_u32 as i32));
        assert!(!e.text.contains("ggml_cuda_init") && e.text.contains("crashed") && e.text.contains("0xC0000005"), "{}", e.text);
        // Khai's card on 2026-11-15: the memory warning is in the normal output.
        let ws = "ggml_cuda_init: found 1 CUDA devices (Total VRAM: 16283 MiB):\n[E] qwen_image segment 1/1 (graph) failed during workspace capacity check --- execution_engine.cpp:596\n[E] diffusion model compute failed --- diffusion_engine.cpp:2708\n[E] generate failed --- main.cpp:1021\n";
        let e = engine_error(ws, "[W] execution engine cannot make enough memory available on CUDA0: need 2244.24 MB device", log, Some(1));
        assert!(e.memory && e.text.contains("ran out of memory"), "{}", e.text);
        // The leaner tries: frugal settings, then smaller, then give up.
        let m = ImageModel {
            id: "t".into(),
            name: "t".into(),
            licence: String::new(),
            min_vram_gb: 0.0,
            size_gb: 0.0,
            width: 832,
            height: 1024,
            steps: 4,
            cfg: 1.0,
            files: Vec::new(),
            edit: true,
            family: String::new(),
            quant: String::new(),
            flow_shift: None,
            model_args: None,
            offload: true,
            lightning: None,
            note: Default::default(),
        };
        let j1 = lean(&m, &ImageJob::default()).unwrap();
        assert!(j1.tune.frugal() && j1.width.is_none());
        let j2 = lean(&m, &j1).unwrap();
        assert_eq!((j2.width, j2.height), (Some(640), Some(768)));
        let j3 = lean(&m, &j2).unwrap();
        assert_eq!((j3.width, j3.height), (Some(512), Some(576)));
        assert!(lean(&m, &j3).is_none());
        let e = engine_error(chatter, "", log, Some(3));
        assert!(!e.text.contains("ggml_cuda_init") && e.text.contains("exit code 3"), "{}", e.text);
        assert!(Tune { vae_tiling: true, offload: Some(true), flash_attention: Some(true), ..Tune::default() }.frugal());
    }

    /// A card that runs out of memory gets one more go with the
    /// memory-saving settings, and the full report is kept.
    #[cfg(unix)]
    #[tokio::test]
    async fn retries_the_frugal_way_after_running_out_of_memory() {
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join(format!("fsw-oom-{}", std::process::id()));
        let local = LocalImages::new(&root);
        let sd = root.join("ai/images/sd");
        std::fs::create_dir_all(&sd).unwrap();
        std::fs::create_dir_all(root.join("ai/images/models")).unwrap();
        std::fs::write(root.join("ai/images/models/m.gguf"), b"x").unwrap();
        // Fails for lack of memory unless asked to tile the decode.
        let script = "#!/bin/sh\ncase \"$*\" in *--vae-tiling*) ;; *) echo '[E] cudaMalloc failed: out of memory --- ggml-cuda.cu:1' >&2; echo '[E] generate failed --- main.cpp:1021' >&2; exit 1;; esac\n\
while [ $# -gt 0 ]; do [ \"$1\" = -o ] && printf png > \"$2\"; shift; done\n";
        std::fs::write(sd.join("sd-cli"), script).unwrap();
        std::fs::set_permissions(sd.join("sd-cli"), std::fs::Permissions::from_mode(0o755)).unwrap();
        let m = ImageModel {
            id: "t".into(),
            name: "t".into(),
            licence: "Apache-2.0".into(),
            min_vram_gb: 0.0,
            size_gb: 0.0,
            width: 512,
            height: 512,
            steps: 4,
            cfg: 1.0,
            files: vec![ModelFile { role: "model".into(), file: "m.gguf".into(), url: String::new() }],
            edit: false,
            family: String::new(),
            quant: String::new(),
            flow_shift: None,
            model_args: None,
            offload: false,
            lightning: None,
            note: Default::default(),
        };
        let job = ImageJob { prompt: "p".into(), seed: 1, ..Default::default() };
        let bytes = local.render(&m, &job, &|_| {}).await.unwrap();
        assert_eq!(bytes, b"png");
        assert!(std::fs::read_to_string(local.log_path()).unwrap().contains("out of memory"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn deleting_a_model_keeps_files_another_model_uses() {
        let root = std::env::temp_dir().join(format!("fsw-del-{}", std::process::id()));
        let local = LocalImages::new(&root);
        let cat = ImageCatalogue::built_in();
        let (a, b) = (cat.model("qwen-edit-2511-q3km").unwrap(), cat.model("qwen-edit-2511-q4km").unwrap());
        std::fs::create_dir_all(root.join("ai/images/models")).unwrap();
        for f in a.files.iter().chain(b.files.iter()) {
            std::fs::write(local.file_path(f), b"x").unwrap();
        }
        assert!(local.installed(a) && local.installed(b));
        local.remove(&cat, a).unwrap();
        assert!(!local.installed(a) && local.installed(b), "the shared encoder and VAE stay for the other build");
        local.remove(&cat, b).unwrap();
        assert!(!local.has_files(a) && !local.has_files(b));
        // A build still downloading keeps the shared files it already has.
        for f in a.files.iter().chain(b.files.iter()) {
            std::fs::write(local.file_path(f), b"x").unwrap();
        }
        let only_b: Vec<&ModelFile> = b.files.iter().filter(|f| !a.files.iter().any(|x| x.file == f.file)).collect();
        assert!(!only_b.is_empty());
        for f in &only_b {
            let path = local.file_path(f);
            std::fs::rename(&path, path.with_extension("part")).unwrap();
        }
        assert!(!local.installed(b) && local.has_files(b));
        local.remove(&cat, a).unwrap();
        let shared: Vec<&ModelFile> = a.files.iter().filter(|f| b.files.iter().any(|x| x.file == f.file)).collect();
        assert!(!shared.is_empty() && shared.iter().all(|f| local.file_path(f).exists()), "b's download still needs the shared files");
        let _ = std::fs::remove_dir_all(&root);
    }
}
