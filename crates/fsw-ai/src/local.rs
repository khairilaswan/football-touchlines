//! The built-in local engine: downloads llama.cpp's server and a model file
//! into the app's data folder, runs the server on 127.0.0.1 and stops it
//! with the app. Nothing leaves the PC once the files are downloaded.

use std::path::{Path, PathBuf};
use std::time::Duration;

use futures_util::StreamExt;
use serde::Serialize;
use tokio::io::AsyncWriteExt;
use tokio::process::{Child, Command};

use crate::catalogue::{Catalogue, LocalModel};

/// Bytes done and total (if known) for a download.
pub type Progress<'a> = &'a (dyn Fn(&str, u64, Option<u64>) + Send + Sync);

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct LocalStatus {
    pub server_installed: bool,
    pub models: Vec<(String, bool)>,
    pub running: bool,
    pub port: Option<u16>,
    pub model: Option<String>,
}

pub struct Local {
    dir: PathBuf,
    child: Option<Child>,
    port: Option<u16>,
    model: Option<String>,
    launch: Option<(u32, u32, u32, Option<u32>)>,
}

impl Local {
    pub fn new(dir: &Path) -> Local {
        Local { dir: dir.join("ai"), child: None, port: None, model: None, launch: None }
    }

    fn server_dir(&self) -> PathBuf {
        self.dir.join("llama")
    }

    pub fn model_path(&self, m: &LocalModel) -> PathBuf {
        self.dir.join("models").join(&m.file)
    }

    /// llama-server inside the unpacked release, wherever the zip put it.
    pub fn server_path(&self) -> Option<PathBuf> {
        let exe = if cfg!(windows) { "llama-server.exe" } else { "llama-server" };
        find(&self.server_dir(), exe, 4)
    }

    pub fn status(&mut self, cat: &Catalogue) -> LocalStatus {
        let running = self.running();
        LocalStatus {
            server_installed: self.server_path().is_some(),
            models: cat.models.iter().map(|m| (m.id.clone(), self.model_path(m).exists())).collect(),
            running,
            port: if running { self.port } else { None },
            model: if running { self.model.clone() } else { None },
        }
    }

    pub fn running(&mut self) -> bool {
        match self.child.as_mut().map(|c| c.try_wait()) {
            Some(Ok(None)) => true,
            Some(_) => {
                self.child = None;
                false
            }
            None => false,
        }
    }

    pub fn port(&mut self) -> Option<u16> {
        if self.running() {
            self.port
        } else {
            None
        }
    }

    /// Downloads and unpacks llama.cpp's server for this platform.
    pub async fn install_server(&self, http: &reqwest::Client, cat: &Catalogue, platform: &str, progress: Progress<'_>) -> Result<PathBuf, String> {
        if let Some(p) = self.server_path() {
            return Ok(p);
        }
        let suffix = cat.llama_cpp.assets.get(platform).ok_or_else(|| format!("No built-in engine for {platform}. Use Ollama or LM Studio instead."))?;
        tokio::fs::create_dir_all(&self.dir).await.map_err(|e| e.to_string())?;
        let zip_path = self.dir.join(if suffix.ends_with(".tar.gz") { "llama.tar.gz" } else { "llama.zip" });
        // The engine build the game was tested with (the catalogue's pinned
        // tag); the newest release only if that one is no longer there.
        let tag = &cat.llama_cpp.fallback_tag;
        let pinned = format!("https://github.com/{}/releases/download/{tag}/llama-{tag}-{suffix}", cat.llama_cpp.repo);
        if let Err(pinned_err) = download(http, &pinned, &zip_path, "AI engine", progress).await {
            let url = latest_asset(http, &cat.llama_cpp.repo, suffix).await.ok_or(pinned_err)?;
            download(http, &url, &zip_path, "AI engine", progress).await?;
        }
        let dest = self.server_dir();
        let zp = zip_path.clone();
        tokio::task::spawn_blocking(move || unpack(&zp, &dest)).await.map_err(|e| e.to_string())??;
        let _ = tokio::fs::remove_file(&zip_path).await;
        let exe = self.server_path().ok_or("The download did not contain llama-server.")?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if let Some(dir) = exe.parent() {
                for e in std::fs::read_dir(dir).map_err(|e| e.to_string())?.flatten() {
                    let _ = std::fs::set_permissions(e.path(), std::fs::Permissions::from_mode(0o755));
                }
            }
        }
        Ok(exe)
    }

    pub async fn download_model(&self, http: &reqwest::Client, m: &LocalModel, progress: Progress<'_>) -> Result<PathBuf, String> {
        let path = self.model_path(m);
        if path.exists() {
            if model_file_ok(&path, m) {
                return Ok(path);
            }
            // A broken or cut-off file (an error page saved as the model,
            // say) is not kept for ever: it is fetched again.
            let _ = tokio::fs::remove_file(&path).await;
        }
        tokio::fs::create_dir_all(path.parent().unwrap()).await.map_err(|e| e.to_string())?;
        download(http, &m.url, &path, &m.name, progress).await?;
        if !model_file_ok(&path, m) {
            let _ = tokio::fs::remove_file(&path).await;
            return Err(format!("The download of {} is not a model file. Try again later.", m.name));
        }
        Ok(path)
    }

    /// Starts the server with a downloaded model and waits until it answers.
    pub async fn start(&mut self, m: &LocalModel, gpu_layers: u32, context: u32) -> Result<u16, String> {
        self.start_with(m, gpu_layers, context, 1).await
    }

    /// Starts the server with `slots` requests answered at once (one batch).
    /// Each slot gets the full `context`.
    pub async fn start_with(&mut self, m: &LocalModel, gpu_layers: u32, context: u32, slots: u32) -> Result<u16, String> {
        self.start_with_threads(m, gpu_layers, context, slots, None).await
    }

    pub fn matches(&mut self, id: &str, layers: u32, context: u32, slots: u32, threads: Option<u32>) -> bool {
        self.running() && self.model.as_deref() == Some(id) && self.launch == Some((layers, context, slots, threads))
    }

    /// Starts the server with optional CPU thread count (`-t`).
    pub async fn start_with_threads(&mut self, m: &LocalModel, gpu_layers: u32, context: u32, slots: u32, threads: Option<u32>) -> Result<u16, String> {
        let slots = slots.clamp(1, 16);
        if self.matches(&m.id, gpu_layers, context, slots, threads) {
            return Ok(self.port.unwrap());
        }
        self.stop().await;
        let exe = self.server_path().ok_or("The AI engine is not installed yet.")?;
        let model = self.model_path(m);
        if !model.exists() {
            return Err(format!("{} is not downloaded yet.", m.name));
        }
        let port = free_port().ok_or("No free port for the AI engine.")?;
        let mut cmd = Command::new(&exe);
        cmd.arg("-m")
            .arg(&model)
            .args(["--host", "127.0.0.1", "--port", &port.to_string(), "-c", &(context * slots).to_string(), "-ngl", &gpu_layers.to_string(), "--jinja"])
            .args(["-np", &slots.to_string()]);
        if let Some(t) = threads.filter(|&t| t > 0) {
            cmd.args(["-t", &t.to_string()]);
        }
        cmd.current_dir(exe.parent().unwrap_or(Path::new(".")))
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true);
        #[cfg(windows)]
        {
            cmd.creation_flags(0x0800_0000);
        }
        let child = cmd.spawn().map_err(|e| format!("Could not start the AI engine: {e}"))?;
        self.child = Some(child);
        self.port = Some(port);
        self.model = Some(m.id.clone());
        self.launch = Some((gpu_layers, context, slots, threads));
        let http = reqwest::Client::new();
        for _ in 0..240 {
            if !self.running() {
                return Err("The AI engine stopped while loading. The model may be too big for this PC.".into());
            }
            if let Ok(r) = http.get(format!("http://127.0.0.1:{port}/health")).send().await {
                if r.status().is_success() {
                    return Ok(port);
                }
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        self.stop().await;
        Err("The AI engine took too long to load the model.".into())
    }

    pub async fn stop(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill().await;
        }
        self.port = None;
        self.model = None;
        // A normal stop owns exactly one child. The optional second
        // background process shares this executable and must be left alone.
        self.launch = None;
    }

    /// Ends engines left running by an earlier run of the game (one that
    /// closed without stopping its engine). They hold the graphics card's
    /// memory, so pictures could not be drawn.
    pub fn kill_strays(&self) -> usize {
        let Some(exe) = self.server_path() else { return 0 };
        let Ok(mut sys) = sysinfo::System::new() else { return 0 };
        sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        let mine = self.child.as_ref().and_then(|c| c.id());
        let same = |p: &Path| p == exe || std::fs::canonicalize(p).ok() == std::fs::canonicalize(&exe).ok();
        sys.processes().iter().filter(|(pid, p)| Some(pid.as_u32()) != mine && p.exe().is_some_and(same)).filter(|(_, p)| p.kill()).count()
    }
}

pub(crate) fn find(dir: &Path, name: &str, depth: u8) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut subdirs = Vec::new();
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            subdirs.push(p);
        } else if p.file_name().is_some_and(|n| n == name) {
            return Some(p);
        }
    }
    if depth == 0 {
        return None;
    }
    subdirs.into_iter().find_map(|d| find(&d, name, depth - 1))
}

pub(crate) fn free_port() -> Option<u16> {
    std::net::TcpListener::bind("127.0.0.1:0").ok()?.local_addr().ok().map(|a| a.port())
}

/// The download URL of the newest release asset ending in `suffix`. Looks
/// through the latest few releases, newest first: llama.cpp now publishes
/// its builds as pre-releases, and its "latest" release has no files.
pub(crate) async fn latest_asset(http: &reqwest::Client, repo: &str, suffix: &str) -> Option<String> {
    let r = http.get(format!("https://api.github.com/repos/{repo}/releases?per_page=10")).header("User-Agent", "football-simworld").send().await.ok()?;
    let v: serde_json::Value = r.json().await.ok()?;
    asset_in(&v, suffix)
}

/// The first asset ending in `suffix` in a GitHub releases list (or one release).
fn asset_in(v: &serde_json::Value, suffix: &str) -> Option<String> {
    let releases: Vec<&serde_json::Value> = match v.as_array() {
        Some(list) => list.iter().filter(|r| !r["draft"].as_bool().unwrap_or(false)).collect(),
        None => vec![v],
    };
    releases.into_iter().find_map(|r| {
        r["assets"]
            .as_array()?
            .iter()
            .find(|a| a["name"].as_str().is_some_and(|n| n.ends_with(suffix)))
            .and_then(|a| a["browser_download_url"].as_str())
            .map(String::from)
    })
}

/// Unpacks a .zip or a .tar.gz download.
pub(crate) fn unpack(path: &Path, dest: &Path) -> Result<(), String> {
    if path.to_string_lossy().ends_with(".tar.gz") {
        let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(dest).map_err(|e| e.to_string())?;
        tar::Archive::new(flate2::read::GzDecoder::new(f)).unpack(dest).map_err(|e| format!("Could not unpack the AI engine: {e}"))
    } else {
        unzip(path, dest)
    }
}

/// A model file is a GGUF file (it starts with "GGUF") at least most of the
/// size the catalogue gives.
fn model_file_ok(path: &Path, m: &LocalModel) -> bool {
    use std::io::Read;
    let Ok(meta) = std::fs::metadata(path) else { return false };
    let mut magic = [0u8; 4];
    let magic_ok = std::fs::File::open(path).and_then(|mut f| f.read_exact(&mut magic)).is_ok() && &magic == b"GGUF";
    let big_enough = m.size_gb <= 0.0 || meta.len() as f64 >= m.size_gb * 1e9 * 0.8;
    magic_ok && big_enough
}

/// Seconds without a byte before a download counts as stalled.
const STALL_SECS: u64 = 60;

/// Downloads `url` to `dest` through a `.part` file. An interrupted
/// download picks up where it stopped (a byte range) next time; a download
/// that ends short of its announced size, or that is a web page rather than
/// a file, is an error, not a finished file.
pub(crate) async fn download(http: &reqwest::Client, url: &str, dest: &Path, label: &str, progress: Progress<'_>) -> Result<(), String> {
    let part = dest.with_extension("part");
    let have = tokio::fs::metadata(&part).await.map(|m| m.len()).unwrap_or(0);
    let mut req = http.get(url).header("User-Agent", "football-simworld");
    if have > 0 {
        req = req.header("Range", format!("bytes={have}-"));
    }
    let resp = req.send().await.map_err(|e| format!("Download failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Download failed ({}) from {url}", resp.status()));
    }
    if resp.headers().get(reqwest::header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).is_some_and(|t| t.starts_with("text/html")) {
        return Err(format!("Download failed: {url} sent a web page instead of the file."));
    }
    let resumed = have > 0 && resp.status() == reqwest::StatusCode::PARTIAL_CONTENT;
    let offset = if resumed { have } else { 0 };
    let total = resp.content_length().map(|n| n + offset);
    let mut file = if resumed {
        tokio::fs::OpenOptions::new().append(true).open(&part).await.map_err(|e| e.to_string())?
    } else {
        tokio::fs::File::create(&part).await.map_err(|e| e.to_string())?
    };
    let mut done = offset;
    let mut last = offset;
    let mut stream = resp.bytes_stream();
    // A connection that goes quiet is an error, not an endless wait; what
    // came so far stays in the .part file and carries on next time.
    loop {
        let next = tokio::time::timeout(std::time::Duration::from_secs(STALL_SECS), stream.next())
            .await
            .map_err(|_| format!("Download of {label} stalled (nothing for {STALL_SECS} seconds). It will carry on from there next time."))?;
        let Some(chunk) = next else { break };
        let chunk = chunk.map_err(|e| format!("Download interrupted: {e}"))?;
        file.write_all(&chunk).await.map_err(|e| e.to_string())?;
        done += chunk.len() as u64;
        if done - last > 4 * 1024 * 1024 {
            last = done;
            progress(label, done, total);
        }
    }
    file.flush().await.map_err(|e| e.to_string())?;
    drop(file);
    progress(label, done, total);
    if let Some(t) = total.filter(|&t| done != t) {
        return Err(format!("Download of {label} stopped at {done} of {t} bytes. It will carry on from there next time."));
    }
    tokio::fs::rename(&part, dest).await.map_err(|e| e.to_string())
}

pub(crate) fn unzip(zip_path: &Path, dest: &Path) -> Result<(), String> {
    let f = std::fs::File::open(zip_path).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| format!("Bad download: {e}"))?;
    std::fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    z.extract(dest).map_err(|e| format!("Could not unpack the AI engine: {e}"))
}

#[cfg(test)]
mod release_tests {
    use super::asset_in;

    #[test]
    fn finds_builds_in_pre_releases_when_latest_has_none() {
        let v = serde_json::json!([
            {"tag_name": "v1.0.0", "draft": false, "assets": [{"name": "nightly-tag.txt", "browser_download_url": "x"}]},
            {"tag_name": "b12549", "draft": false, "prerelease": true, "assets": [
                {"name": "llama-b12549-bin-win-vulkan-x64.zip", "browser_download_url": "https://e/win.zip"},
                {"name": "llama-b12549-bin-ubuntu-vulkan-x64.tar.gz", "browser_download_url": "https://e/linux.tar.gz"}
            ]}
        ]);
        assert_eq!(asset_in(&v, "bin-win-vulkan-x64.zip").as_deref(), Some("https://e/win.zip"));
        assert_eq!(asset_in(&v, "bin-ubuntu-vulkan-x64.tar.gz").as_deref(), Some("https://e/linux.tar.gz"));
        assert_eq!(asset_in(&v, "bin-macos-arm64.tar.gz"), None);
    }
}
