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
    launch: Option<(u32, u32, u32, Option<u32>, bool)>,
    ready: bool,
}

impl Local {
    pub fn new(dir: &Path) -> Local {
        Local { dir: dir.join("ai"), child: None, port: None, model: None, launch: None, ready: false }
    }

    fn server_dir(&self) -> PathBuf {
        self.dir.join("llama")
    }

    pub fn log_path(&self) -> PathBuf {
        self.dir.join("server-log.txt")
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
            running: running && self.ready,
            port: if running && self.ready { self.port } else { None },
            model: if running && self.ready { self.model.clone() } else { None },
        }
    }

    pub fn running(&mut self) -> bool {
        match self.child.as_mut().map(|c| c.try_wait()) {
            Some(Ok(None)) => true,
            Some(_) => {
                self.child = None;
                self.ready = false;
                false
            }
            None => false,
        }
    }

    pub fn pid(&self) -> Option<u32> {
        self.child.as_ref().and_then(|c| c.id())
    }

    pub fn port(&mut self) -> Option<u16> {
        if self.running() && self.ready {
            self.port
        } else {
            None
        }
    }

    /// Downloads and unpacks llama.cpp's server for this platform.
    /// Falls back to a CPU-only asset when no Vulkan runtime is detected.
    pub async fn install_server(&self, http: &reqwest::Client, cat: &Catalogue, platform: &str, progress: Progress<'_>) -> Result<PathBuf, String> {
        if let Some(p) = self.server_path() {
            return Ok(p);
        }
        let use_cpu = !has_vulkan() && cat.llama_cpp.cpu_assets.contains_key(platform);
        let suffix = if use_cpu {
            cat.llama_cpp.cpu_assets.get(platform)
        } else {
            cat.llama_cpp.assets.get(platform)
        }
        .ok_or_else(|| format!("No built-in engine for {platform}. Use Ollama or LM Studio instead."))?;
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
        #[cfg(target_os = "macos")]
        {
            let _ = std::process::Command::new("xattr").args(["-dr", "com.apple.quarantine"]).arg(self.server_dir()).output();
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
        self.matches_with(id, layers, context, slots, threads, true)
    }

    pub fn matches_with(&mut self, id: &str, layers: u32, context: u32, slots: u32, threads: Option<u32>, kv_quant: bool) -> bool {
        self.running() && self.ready && self.model.as_deref() == Some(id) && self.launch == Some((layers, context, slots, threads, kv_quant))
    }

    /// Starts the server with optional CPU thread count (`-t`), enabling KV quantization by default.
    pub async fn start_with_threads(&mut self, m: &LocalModel, gpu_layers: u32, context: u32, slots: u32, threads: Option<u32>) -> Result<u16, String> {
        self.start_with_options(m, gpu_layers, context, slots, threads, true).await
    }

    /// Starts the server with optional CPU thread count (`-t`) and KV-cache quantization (`-fa on -ctk q8_0 -ctv q8_0`).
    pub async fn start_with_options(
        &mut self,
        m: &LocalModel,
        gpu_layers: u32,
        context: u32,
        slots: u32,
        threads: Option<u32>,
        kv_quant: bool,
    ) -> Result<u16, String> {
        let slots = slots.clamp(1, 16);
        let key = (gpu_layers, context, slots, threads, kv_quant);
        if self.matches_with(&m.id, gpu_layers, context, slots, threads, kv_quant) {
            return Ok(self.port.unwrap());
        }
        // If a previous cold-start future was cancelled mid-load (e.g. a short
        // sideline timeout) with the exact same launch config, keep waiting on
        // the already-loading process instead of killing and restarting it.
        let resuming = self.running() && !self.ready && self.model.as_deref() == Some(m.id.as_str()) && self.launch == Some(key) && self.port.is_some();
        let port = if resuming {
            self.port.unwrap()
        } else {
            self.stop().await;
            let exe = self.server_path().ok_or("The AI engine is not installed yet.")?;
            let model = self.model_path(m);
            if !model.exists() {
                return Err(format!("{} is not downloaded yet.", m.name));
            }
            let port = free_port().ok_or("No free port for the AI engine.")?;
            let _ = std::fs::create_dir_all(&self.dir);
            let stderr = std::fs::File::create(self.log_path()).map(std::process::Stdio::from).unwrap_or_else(|_| std::process::Stdio::null());
            let mut cmd = Command::new(&exe);
            cmd.arg("-m")
                .arg(&model)
                .args([
                    "--host",
                    "127.0.0.1",
                    "--port",
                    &port.to_string(),
                    "-c",
                    &(context * slots).to_string(),
                    "-ngl",
                    &gpu_layers.to_string(),
                    "--jinja",
                ])
                .args(["-np", &slots.to_string()]);
            if kv_quant {
                cmd.args(["-fa", "on", "-ctk", "q8_0", "-ctv", "q8_0"]);
            }
            if let Some(t) = threads.filter(|&t| t > 0) {
                cmd.args(["-t", &t.to_string()]);
            }
            cmd.current_dir(exe.parent().unwrap_or(Path::new(".")))
                .stdout(std::process::Stdio::null())
                .stderr(stderr)
                .kill_on_drop(true);
            #[cfg(windows)]
            {
                cmd.creation_flags(0x0800_0000);
            }
            let child = cmd.spawn().map_err(|e| format!("Could not start the AI engine: {e}"))?;
            self.child = Some(child);
            self.port = Some(port);
            self.model = Some(m.id.clone());
            self.launch = Some(key);
            self.ready = false;
            port
        };
        self.wait_ready(port).await
    }

    async fn wait_ready(&mut self, port: u16) -> Result<u16, String> {
        let http = reqwest::Client::new();
        for _ in 0..240 {
            if !self.running() {
                return Err(server_error_hint(&self.log_path()));
            }
            if let Ok(r) = http.get(format!("http://127.0.0.1:{port}/health")).send().await {
                if r.status().is_success() {
                    self.ready = true;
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
        self.ready = false;
    }

    /// Ends engines left running by an earlier run of the game (one that
    /// closed without stopping its engine). They hold the graphics card's
    /// memory, so pictures could not be drawn.
    pub fn kill_strays(&self) -> usize {
        let keep: Vec<u32> = self.pid().into_iter().collect();
        self.kill_strays_except(&keep)
    }

    /// Ends stray `llama-server` processes matching our binary, excluding any
    /// PIDs in `keep_pids` (so a sibling main/small engine is never killed).
    pub fn kill_strays_except(&self, keep_pids: &[u32]) -> usize {
        let Some(exe) = self.server_path() else { return 0 };
        let Ok(mut sys) = sysinfo::System::new() else { return 0 };
        sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        let canon = std::fs::canonicalize(&exe).ok();
        let same = |p: &Path| p == exe || (canon.is_some() && std::fs::canonicalize(p).ok() == canon);
        sys.processes()
            .iter()
            .filter(|(pid, p)| !keep_pids.contains(&pid.as_u32()) && p.exe().is_some_and(same))
            .filter(|(_, p)| p.kill())
            .count()
    }
}

/// Best-effort check for a Vulkan loader library so machines without Vulkan
/// can download a CPU-only llama.cpp build instead of crashing at launch.
fn has_vulkan() -> bool {
    #[cfg(windows)]
    {
        let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        root.join("System32").join("vulkan-1.dll").exists()
    }
    #[cfg(target_os = "linux")]
    {
        let standard = [
            "/usr/lib/x86_64-linux-gnu/libvulkan.so.1",
            "/usr/lib/aarch64-linux-gnu/libvulkan.so.1",
            "/usr/lib64/libvulkan.so.1",
            "/usr/lib/libvulkan.so.1",
            "/lib/x86_64-linux-gnu/libvulkan.so.1",
        ];
        if standard.iter().any(|p| Path::new(p).exists()) {
            return true;
        }
        std::env::var_os("LD_LIBRARY_PATH")
            .is_some_and(|paths| std::env::split_paths(&paths).any(|d| d.join("libvulkan.so.1").exists()))
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        true
    }
}

/// Extracts a concise diagnostic from `llama-server`'s stderr log when it exits early.
fn server_error_hint(log_path: &Path) -> String {
    let text = std::fs::read_to_string(log_path).unwrap_or_default();
    let low = text.to_ascii_lowercase();
    if low.contains("vulkan") && (low.contains("not found") || low.contains("failed") || low.contains("no vulkan") || low.contains("cannot open shared object")) {
        return format!("The AI engine could not initialize Vulkan graphics. Try updating GPU drivers or switching to CPU mode. See {}.", log_path.display());
    }
    if low.contains("out of memory") || low.contains("failed to allocate") || low.contains("cuda_error_out_of_memory") || low.contains("vk::outofdevicememory") {
        return format!("The AI engine ran out of memory while loading. Lower the context size or pick a smaller model. See {}.", log_path.display());
    }
    if low.contains("unknown model architecture") || low.contains("unsupported") || low.contains("invalid gguf") {
        return format!("The AI engine could not load this model format. Reinstall the AI engine or model. See {}.", log_path.display());
    }
    if let Some(last) = text.lines().rev().map(str::trim).find(|l| !l.is_empty() && (l.to_ascii_lowercase().contains("error") || l.to_ascii_lowercase().contains("failed"))) {
        let brief: String = last.chars().take(160).collect();
        return format!("The AI engine stopped while loading ({brief}). See {}.", log_path.display());
    }
    format!("The AI engine stopped while loading. The model may be too big for this PC. See {}.", log_path.display())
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
/// download picks up where it stopped (a byte range) next time; a stale
/// `.part` that triggers HTTP 416 is discarded and retried from byte 0; a
/// download that ends short of its announced size, or that is a web page
/// rather than a file, is an error, not a finished file.
pub(crate) async fn download(http: &reqwest::Client, url: &str, dest: &Path, label: &str, progress: Progress<'_>) -> Result<(), String> {
    let part = dest.with_extension("part");
    let mut have = tokio::fs::metadata(&part).await.map(|m| m.len()).unwrap_or(0);
    let mut req = http.get(url).header("User-Agent", "football-simworld");
    if have > 0 {
        req = req.header("Range", format!("bytes={have}-"));
    }
    let mut resp = req.send().await.map_err(|e| format!("Download failed: {e}"))?;
    if have > 0 && resp.status() == reqwest::StatusCode::RANGE_NOT_SATISFIABLE {
        // Stale or oversized .part file (e.g. upstream asset replaced): restart cleanly.
        let _ = tokio::fs::remove_file(&part).await;
        have = 0;
        resp = http.get(url).header("User-Agent", "football-simworld").send().await.map_err(|e| format!("Download failed: {e}"))?;
    }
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
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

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

    #[test]
    fn classifies_server_stderr_errors() {
        let dir = std::env::temp_dir().join(format!("fsw-ai-log-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let p = dir.join("server-log.txt");
        std::fs::write(&p, "ggml_vulkan: no vulkan devices found\n").unwrap();
        assert!(server_error_hint(&p).contains("Vulkan"));
        std::fs::write(&p, "llama_kv_cache_init: failed to allocate buffer (out of memory)\n").unwrap();
        assert!(server_error_hint(&p).contains("out of memory"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn download_restarts_from_zero_on_http_416() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in listener.incoming().take(2) {
                let Ok(mut s) = stream else { continue };
                let mut reader = BufReader::new(s.try_clone().unwrap());
                let mut has_range = false;
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                        break;
                    }
                    if line.to_ascii_lowercase().starts_with("range:") {
                        has_range = true;
                    }
                }
                if has_range {
                    let _ = write!(s, "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                } else {
                    let body = b"GGUFhello-fresh-model";
                    let _ = write!(
                        s,
                        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = s.write_all(body);
                }
            }
        });
        let dir = std::env::temp_dir().join(format!("fsw-ai-416-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let dest = dir.join("model.gguf");
        std::fs::write(dest.with_extension("part"), b"stale-oversized-part-file-from-earlier-version").unwrap();
        let http = reqwest::Client::new();
        download(&http, &format!("http://127.0.0.1:{port}/model.gguf"), &dest, "test", &|_, _, _| {}).await.unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), b"GGUFhello-fresh-model");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn unready_server_does_not_match_until_health_succeeds() {
        let mut local = Local::new(&std::env::temp_dir());
        let child = Command::new(if cfg!(windows) { "cmd" } else { "sleep" })
            .args(if cfg!(windows) { &["/C", "timeout", "/T", "5"][..] } else { &["5"][..] })
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        local.child = Some(child);
        local.port = Some(12345);
        local.model = Some("qwen3-4b".into());
        local.launch = Some((99, 4096, 1, None, true));
        local.ready = false;
        assert!(!local.matches_with("qwen3-4b", 99, 4096, 1, None, true));
        assert_eq!(local.port(), None);
        local.ready = true;
        assert!(local.matches_with("qwen3-4b", 99, 4096, 1, None, true));
        assert_eq!(local.port(), Some(12345));
        local.stop().await;
    }
}
