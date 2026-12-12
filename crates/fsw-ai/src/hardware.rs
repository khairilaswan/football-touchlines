//! A quick look at the PC: memory, graphics card and its memory, so the
//! wizard can suggest a model that will run well.

use std::process::Command;

use serde::Serialize;

use crate::catalogue::{Catalogue, LocalModel};

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Hardware {
    pub os: String,
    pub arch: String,
    pub ram_gb: f64,
    pub gpu: Option<String>,
    /// Dedicated graphics memory, or the share of memory an Apple chip can
    /// give the GPU.
    pub vram_gb: Option<f64>,
    /// Apple silicon: the GPU shares system memory.
    pub unified: bool,
}

impl Hardware {
    /// "os-arch" as used in the catalogue's llama.cpp assets.
    pub fn platform(&self) -> String {
        format!("{}-{}", self.os, self.arch)
    }
}

pub fn detect() -> Hardware {
    let ram_gb = match sysinfo::System::new() {
        Ok(mut sys) => {
            sys.refresh_memory();
            sys.total_memory() as f64 / 1024f64.powi(3)
        }
        Err(_) => 0.0,
    };
    let os = std::env::consts::OS.to_string();
    let arch = std::env::consts::ARCH.to_string();
    let unified = os == "macos" && arch == "aarch64";
    let (gpu, vram_gb) = if unified {
        (Some("Apple silicon GPU".to_string()), Some((ram_gb * 0.7).floor()))
    } else {
        nvidia().or_else(windows_gpu).or_else(linux_amd).map(|(n, v)| (Some(n), Some(v))).unwrap_or((None, None))
    };
    Hardware { os, arch, ram_gb: (ram_gb * 10.0).round() / 10.0, gpu, vram_gb, unified }
}

fn run(cmd: &str, args: &[&str]) -> Option<String> {
    let mut c = Command::new(cmd);
    c.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // no console window
    }
    let out = c.output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).to_string())
}

fn nvidia() -> Option<(String, f64)> {
    let out = run("nvidia-smi", &["--query-gpu=name,memory.total", "--format=csv,noheader,nounits"])?;
    out.lines()
        .filter_map(|l| {
            let (name, mib) = l.rsplit_once(',')?;
            Some((name.trim().to_string(), mib.trim().parse::<f64>().ok()? / 1024.0))
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(n, v)| (n, (v * 10.0).round() / 10.0))
}

/// Windows keeps each display adapter's memory size (64-bit) in the registry.
fn windows_gpu() -> Option<(String, f64)> {
    if !cfg!(windows) {
        return None;
    }
    let key = r"HKLM\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
    let out = run("reg", &["query", key, "/s"])?;
    let mut best: Option<(String, f64)> = None;
    let mut name = String::new();
    for line in out.lines() {
        let l = line.trim();
        if l.starts_with("HKEY_") {
            name.clear();
        } else if l.starts_with("DriverDesc") {
            name = l.split("REG_SZ").nth(1).unwrap_or("").trim().to_string();
        } else if l.starts_with("HardwareInformation.qwMemorySize") {
            let hex = l.split_whitespace().last().unwrap_or("0").trim_start_matches("0x");
            if let Ok(bytes) = u64::from_str_radix(hex, 16) {
                let gb = bytes as f64 / 1024f64.powi(3);
                if best.as_ref().is_none_or(|b| gb > b.1) {
                    best = Some((if name.is_empty() { "Graphics card".into() } else { name.clone() }, (gb * 10.0).round() / 10.0));
                }
            }
        }
    }
    best
}

fn linux_amd() -> Option<(String, f64)> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let dir = std::fs::read_dir("/sys/class/drm").ok()?;
    dir.filter_map(|e| e.ok())
        .filter_map(|e| {
            let bytes: u64 = std::fs::read_to_string(e.path().join("device/mem_info_vram_total")).ok()?.trim().parse().ok()?;
            Some(("AMD graphics".to_string(), bytes as f64 / 1024f64.powi(3)))
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
}

/// The largest model that runs well: fully on the GPU, or on the CPU if the
/// model is small enough for that.
pub fn recommend<'a>(hw: &Hardware, cat: &'a Catalogue) -> Option<&'a LocalModel> {
    let fits = |m: &&LocalModel| match hw.vram_gb {
        Some(v) if v >= m.min_vram_gb => true,
        _ => m.cpu_ram_gb.is_some_and(|r| hw.ram_gb >= r),
    };
    cat.models.iter().filter(fits).max_by(|a, b| a.params_b.total_cmp(&b.params_b).then(a.size_gb.total_cmp(&b.size_gb)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hw(ram: f64, vram: Option<f64>) -> Hardware {
        Hardware { os: "windows".into(), arch: "x86_64".into(), ram_gb: ram, gpu: vram.map(|_| "GPU".into()), vram_gb: vram, unified: false }
    }

    #[test]
    fn recommendations_follow_the_hardware_guide() {
        let c = Catalogue::built_in();
        let pick = |ram, vram| recommend(&hw(ram, vram), &c).map(|m| m.id.clone());
        assert_eq!(pick(8.0, None).as_deref(), Some("qwen3-4b"));
        // A "16 GB" PC reports a little less than 16.
        assert_eq!(pick(15.7, None).as_deref(), Some("qwen3-8b"));
        assert_eq!(pick(7.7, None).as_deref(), Some("qwen3-4b"));
        assert_eq!(pick(16.0, None).as_deref(), Some("qwen3-8b"));
        assert_eq!(pick(16.0, Some(8.0)).as_deref(), Some("qwen3.5-9b"));
        assert_eq!(pick(16.0, Some(6.0)).as_deref(), Some("qwen3-8b"));
        assert_eq!(pick(64.0, Some(12.0)).as_deref(), Some("qwen3-14b"));
        // The development PC: 64 GB RAM, 16 GB VRAM.
        assert_eq!(pick(64.0, Some(16.0)).as_deref(), Some("qwen3.8-27b-q3"));
        assert_eq!(pick(64.0, Some(20.0)).as_deref(), Some("qwen3.8-27b-iq4"));
        assert_eq!(pick(64.0, Some(24.0)).as_deref(), Some("qwen3-32b"));
        assert_eq!(pick(4.0, None), None);
        let _ = detect();
    }
}

/// Available system RAM and free device memory in MiB. Missing driver
/// counters are unknown, never zero. The desktop calls this off-thread.
pub fn available(hw: &Hardware) -> (Option<u64>, Option<u64>) {
    let ram = sysinfo::System::new().ok().map(|mut s| {
        s.refresh_memory();
        s.available_memory() / (1024 * 1024)
    });
    let vram = hw.gpu.as_ref().and_then(|gpu| {
        if gpu.to_lowercase().contains("nvidia") {
            let out = run("nvidia-smi", &["--query-gpu=name,memory.free", "--format=csv,noheader,nounits"])?;
            return out.lines().find_map(|line| {
                let (id, value) = line.rsplit_once(',')?;
                if id.trim() == gpu { value.trim().parse().ok() } else { None }
            });
        }
        if hw.os == "linux" {
            let read = |i: usize, key: &str| {
                std::fs::read_to_string(format!("/sys/class/drm/card{i}/device/mem_info_vram_{key}")).ok()?.trim().parse::<u64>().ok()
            };
            return (0..16).filter_map(|i| Some((read(i, "total")?, read(i, "used")?))).max()
                .map(|(total, used)| total.saturating_sub(used) / (1024 * 1024));
        }
        None
    });
    (ram, vram)
}
