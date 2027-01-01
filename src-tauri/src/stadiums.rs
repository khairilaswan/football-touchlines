//! 3D stadium bundle & mod-pack discovery, precedence resolution, and zero-IPC
//! `studio://` protocol serving (`fsw.stadium.v1` / `fsw.stadium-pack.v1`).
//!
//! Precedence order (highest -> lowest):
//! 1. Save / World Studio override: `<app_data_dir>/studio/<seed>/stadium-<id>/`
//! 2. Installed user stadium packs: `<app_data_dir>/stadium-packs/<pack_id>/stadiums/<slug>/`
//! 3. Loose user drops: `<app_data_dir>/stadiums/<slug>/`
//! 4. Bundled / dev assets: `<resource_dir>/assets/stadiums/<slug>/` (dev: `assets/stadiums/<slug>/`)
//! 5. Procedural fallback (`buildStands()` in the frontend).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use tauri::{Manager, State};

use super::studio::media_origin;
use super::AppState;

const STADIUM_SCHEMA: &str = "fsw.stadium.v1";
const PACK_SCHEMA: &str = "fsw.stadium-pack.v1";

#[derive(Debug, Clone, Default, Deserialize)]
pub struct StadiumLookup {
    #[serde(default)]
    pub stadium_id: Option<u32>,
    #[serde(default)]
    pub stadium_name: String,
    #[serde(default)]
    pub stadium_asset: Option<String>,
    #[serde(default)]
    pub stadium_source_ids: BTreeMap<String, String>,
    #[serde(default)]
    pub stadium_town: Option<String>,
    #[serde(default)]
    pub world_seed: Option<u64>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ResolvedStadium {
    /// `"studio"` | `"pack"` | `"user"` | `"builtin"`.
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pack_id: Option<String>,
    pub slug: String,
    /// Base URL without trailing slash (e.g. `studio://localhost/stadium/builtin/default/old-trafford`).
    pub base_url: String,
    /// Cache-busting version token (`<meta.version>-<mtime>`).
    pub version: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct StadiumPackInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub priority: i32,
    pub enabled: bool,
    /// `"pack"` | `"user"` | `"builtin"`.
    pub source: String,
    pub stadium_count: usize,
    pub slugs: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct BundleMetaHead {
    #[serde(default)]
    schema: String,
    #[serde(default)]
    slug: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    aliases: Vec<String>,
    /// Where the ground stands, for a name that several grounds share. Empty: anywhere.
    #[serde(default)]
    towns: Vec<String>,
    #[serde(default)]
    source_ids: BTreeMap<String, String>,
}

impl BundleMetaHead {
    /// False only if both towns are known and differ.
    fn stands_in(&self, town: Option<&str>) -> bool {
        let town = normalize_name(town.unwrap_or_default());
        town.is_empty() || self.towns.is_empty() || self.towns.iter().any(|t| normalize_name(t) == town)
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
struct PackMappings {
    #[serde(default)]
    by_source_id: BTreeMap<String, String>,
    #[serde(default)]
    by_name: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Deserialize)]
struct PackManifest {
    #[serde(default)]
    schema: String,
    #[serde(default)]
    #[allow(dead_code)]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    priority: i32,
    #[serde(default = "default_true")]
    enabled: bool,
    #[serde(default)]
    mappings: PackMappings,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone)]
pub(crate) struct StadiumRoots {
    pub app_data_dir: PathBuf,
    pub builtin_dir: Option<PathBuf>,
}

impl StadiumRoots {
    fn from_app(app: &tauri::AppHandle) -> Self {
        let app_data_dir = app.path().app_data_dir().unwrap_or_else(|_| PathBuf::from("."));
        let builtin_dir = find_builtin_dir(app);
        Self { app_data_dir, builtin_dir }
    }
}

fn find_builtin_dir(app: &tauri::AppHandle) -> Option<PathBuf> {
    if let Ok(res) = app.path().resource_dir() {
        for rel in ["assets/stadiums", "stadiums"] {
            let candidate = res.join(rel);
            if candidate.is_dir() {
                return Some(candidate);
            }
        }
    }
    // Development workspace fallbacks (`src-tauri/../assets/stadiums` or `./assets/stadiums`).
    let manifest_candidate = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("assets").join("stadiums");
    if manifest_candidate.is_dir() {
        return Some(manifest_candidate);
    }
    let cwd_candidate = PathBuf::from("assets/stadiums");
    if cwd_candidate.is_dir() {
        return Some(cwd_candidate);
    }
    None
}

/// Validates a URL-safe stadium bundle slug (`^[a-z0-9][a-z0-9-]{1,62}$`).
pub(crate) fn safe_slug(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.len() >= 2
        && bytes.len() <= 63
        && bytes[0].is_ascii_alphanumeric()
        && !bytes[0].is_ascii_uppercase()
        && bytes.iter().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
}

/// Validates a pack id or scope segment (`^[a-z0-9][a-z0-9_-]{0,62}$`).
pub(crate) fn safe_scope(s: &str) -> bool {
    let bytes = s.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 63
        && (bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit())
        && bytes.iter().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-' || *b == b'_')
}

/// Validates a per-save studio stadium override folder name (`stadium-<digits>`).
pub(crate) fn safe_studio_stadium_key(s: &str) -> bool {
    let Some(id) = s.strip_prefix("stadium-") else { return false };
    !id.is_empty() && id.len() <= 20 && id.bytes().all(|b| b.is_ascii_digit())
}

/// Strict allowlist for files served inside a stadium bundle over `studio://`.
pub(crate) fn allowed_bundle_file(file: &str) -> Option<&'static str> {
    match file {
        "meta.json" => Some("application/json"),
        "model.glb" | "lod_low.glb" => Some("model/gltf-binary"),
        "seats.bin" => Some("application/octet-stream"),
        "preview.webp" => Some("image/webp"),
        _ => None,
    }
}

/// ASCII-folds and normalizes a stadium name for case/punctuation-insensitive matching.
pub(crate) fn normalize_name(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut last_space = true;
    for ch in s.trim().chars() {
        let folded = match ch {
            'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | 'Á' | 'À' | 'Â' | 'Ä' | 'Ã' | 'Å' => 'a',
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ø' | 'Ó' | 'Ò' | 'Ô' | 'Ö' | 'Õ' | 'Ø' => 'o',
            'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => 'u',
            'ñ' | 'Ñ' => 'n',
            'ç' | 'Ç' => 'c',
            'ß' => 's',
            c => c.to_ascii_lowercase(),
        };
        if folded.is_ascii_alphanumeric() {
            out.push(folded);
            last_space = false;
        } else if !last_space {
            out.push(' ');
            last_space = true;
        }
    }
    out.trim_end().to_string()
}

pub(crate) fn slugify_name(s: &str) -> String {
    normalize_name(s).replace(' ', "-")
}

fn read_bundle_head(bundle_dir: &Path) -> Option<(BundleMetaHead, u64)> {
    let meta_path = bundle_dir.join("meta.json");
    let model_path = bundle_dir.join("model.glb");
    if !meta_path.is_file() || !model_path.is_file() {
        return None;
    }
    let raw = std::fs::read_to_string(&meta_path).ok()?;
    let head: BundleMetaHead = serde_json::from_str(&raw).ok()?;
    if head.schema != STADIUM_SCHEMA {
        return None;
    }
    let mtime = [meta_path, model_path]
        .iter()
        .filter_map(|p| std::fs::metadata(p).ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .max()
        .unwrap_or(0);
    Some((head, mtime))
}

fn version_token(head: &BundleMetaHead, mtime: u64) -> String {
    let ver = if head.version.is_empty() { "1" } else { head.version.as_str() };
    format!("{ver}-{mtime}")
}

fn scan_bundles_in_dir(dir: &Path) -> Vec<(String, BundleMetaHead, u64)> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut found = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(name) = entry.file_name().to_str().map(|s| s.to_string()) else { continue };
        if !safe_slug(&name) {
            continue;
        }
        if let Some((head, mtime)) = read_bundle_head(&path) {
            found.push((name, head, mtime));
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found
}

/// Match a venue lookup against bundles in a single directory (+ optional pack.json mappings).
/// Lookup order: (1) explicit `stadium_asset`, (2) `stadium_source_ids`, (3) normalized name / aliases / slug,
/// for a bundle that lists its towns only in one of those.
fn match_in_directory(
    dir: &Path,
    query: &StadiumLookup,
    mappings: Option<&PackMappings>,
) -> Option<(String, BundleMetaHead, u64)> {
    // 1. Explicit asset slug
    if let Some(asset) = query.stadium_asset.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let slug = slugify_name(asset);
        if safe_slug(&slug) {
            if let Some((head, mtime)) = read_bundle_head(&dir.join(&slug)) {
                return Some((slug, head, mtime));
            }
        }
    }

    // 2. Pack-level source_ids mapping
    if let Some(map) = mappings {
        for (src, ext_id) in &query.stadium_source_ids {
            let composite = format!("{src}:{ext_id}");
            for key in [composite.as_str(), ext_id.as_str()] {
                if let Some(target_slug) = map.by_source_id.get(key) {
                    if safe_slug(target_slug) {
                        if let Some((head, mtime)) = read_bundle_head(&dir.join(target_slug)) {
                            return Some((target_slug.clone(), head, mtime));
                        }
                    }
                }
            }
        }
    }

    // 3. Direct slug hit from stadium name (fast path without scanning directory)
    let norm_query = normalize_name(&query.stadium_name);
    let name_slug = norm_query.replace(' ', "-");

    // Check pack-level normalized name mapping before directory scan
    if let Some(map) = mappings {
        if !norm_query.is_empty() {
            for (k, target_slug) in &map.by_name {
                if normalize_name(k) == norm_query && safe_slug(target_slug) {
                    if let Some((head, mtime)) = read_bundle_head(&dir.join(target_slug)) {
                        return Some((target_slug.clone(), head, mtime));
                    }
                }
            }
        }
    }

    // Scan bundles for source_ids match first, then exact slug/name/alias match
    let bundles = scan_bundles_in_dir(dir);
    if !query.stadium_source_ids.is_empty() {
        for (slug, head, mtime) in &bundles {
            for (src, ext_id) in &query.stadium_source_ids {
                if head.source_ids.get(src).is_some_and(|v| v == ext_id) {
                    return Some((slug.clone(), head.clone(), *mtime));
                }
            }
        }
    }

    if !norm_query.is_empty() {
        for (slug, head, mtime) in &bundles {
            let named = *slug == name_slug || normalize_name(&head.name) == norm_query || head.aliases.iter().any(|a| normalize_name(a) == norm_query);
            if named && head.stands_in(query.stadium_town.as_deref()) {
                return Some((slug.clone(), head.clone(), *mtime));
            }
        }
    }

    None
}

struct DiscoveredPack {
    id: String,
    manifest: PackManifest,
    stadiums_dir: PathBuf,
}

fn discover_user_packs(app_data_dir: &Path) -> Vec<DiscoveredPack> {
    let packs_root = app_data_dir.join("stadium-packs");
    let Ok(entries) = std::fs::read_dir(&packs_root) else { return Vec::new() };
    let mut packs = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(folder_id) = entry.file_name().to_str().map(|s| s.to_string()) else { continue };
        if !safe_scope(&folder_id) {
            continue;
        }
        let stadiums_dir = path.join("stadiums");
        if !stadiums_dir.is_dir() {
            continue;
        }
        let manifest_path = path.join("pack.json");
        let manifest = if manifest_path.is_file() {
            match std::fs::read_to_string(&manifest_path)
                .ok()
                .and_then(|s| serde_json::from_str::<PackManifest>(&s).ok())
            {
                Some(m) if m.schema.is_empty() || m.schema == PACK_SCHEMA => m,
                _ => continue,
            }
        } else {
            PackManifest {
                schema: PACK_SCHEMA.to_string(),
                id: folder_id.clone(),
                name: folder_id.clone(),
                version: "1.0.0".to_string(),
                priority: 0,
                enabled: true,
                mappings: PackMappings::default(),
            }
        };
        packs.push(DiscoveredPack { id: folder_id, manifest, stadiums_dir });
    }
    // Higher priority wins; tie-break alphabetically by pack folder id for determinism.
    packs.sort_by(|a, b| b.manifest.priority.cmp(&a.manifest.priority).then_with(|| a.id.cmp(&b.id)));
    packs
}

pub(crate) fn resolve_in_roots(roots: &StadiumRoots, query: &StadiumLookup, origin: &str) -> Option<ResolvedStadium> {
    // 1. Save / World Studio override: `<app_data_dir>/studio/<seed>/stadium-<id>/`
    if let (Some(seed), Some(stadium_id)) = (query.world_seed, query.stadium_id) {
        let key = format!("stadium-{stadium_id}");
        let dir = roots.app_data_dir.join("studio").join(seed.to_string()).join(&key);
        if let Some((head, mtime)) = read_bundle_head(&dir) {
            let slug = if safe_slug(&head.slug) { head.slug.clone() } else { key.clone() };
            return Some(ResolvedStadium {
                source: "studio".to_string(),
                pack_id: None,
                slug,
                base_url: format!("{origin}/stadium/studio/{seed}/{key}"),
                version: version_token(&head, mtime),
            });
        }
    }

    // 2. Installed user stadium packs (sorted by priority descending)
    for pack in discover_user_packs(&roots.app_data_dir) {
        if !pack.manifest.enabled {
            continue;
        }
        if let Some((slug, head, mtime)) = match_in_directory(&pack.stadiums_dir, query, Some(&pack.manifest.mappings)) {
            return Some(ResolvedStadium {
                source: "pack".to_string(),
                pack_id: Some(pack.id.clone()),
                slug: slug.clone(),
                base_url: format!("{origin}/stadium/pack/{}/{slug}", pack.id),
                version: version_token(&head, mtime),
            });
        }
    }

    // 3. Loose user drops: `<app_data_dir>/stadiums/<slug>/`
    let user_dir = roots.app_data_dir.join("stadiums");
    if user_dir.is_dir() {
        if let Some((slug, head, mtime)) = match_in_directory(&user_dir, query, None) {
            return Some(ResolvedStadium {
                source: "user".to_string(),
                pack_id: None,
                slug: slug.clone(),
                base_url: format!("{origin}/stadium/user/default/{slug}"),
                version: version_token(&head, mtime),
            });
        }
    }

    // 4. Bundled / dev assets: `<resource_dir>/assets/stadiums/<slug>/`
    if let Some(builtin_dir) = roots.builtin_dir.as_deref() {
        if let Some((slug, head, mtime)) = match_in_directory(builtin_dir, query, None) {
            return Some(ResolvedStadium {
                source: "builtin".to_string(),
                pack_id: None,
                slug: slug.clone(),
                base_url: format!("{origin}/stadium/builtin/default/{slug}"),
                version: version_token(&head, mtime),
            });
        }
    }

    None
}

pub(crate) fn list_packs_in_roots(roots: &StadiumRoots) -> Vec<StadiumPackInfo> {
    let mut list = Vec::new();
    for pack in discover_user_packs(&roots.app_data_dir) {
        let slugs: Vec<String> = scan_bundles_in_dir(&pack.stadiums_dir).into_iter().map(|(s, _, _)| s).collect();
        list.push(StadiumPackInfo {
            id: pack.id,
            name: if pack.manifest.name.is_empty() { "Stadium Pack".to_string() } else { pack.manifest.name },
            version: if pack.manifest.version.is_empty() { "1.0.0".to_string() } else { pack.manifest.version },
            priority: pack.manifest.priority,
            enabled: pack.manifest.enabled,
            source: "pack".to_string(),
            stadium_count: slugs.len(),
            slugs,
        });
    }

    let user_dir = roots.app_data_dir.join("stadiums");
    if user_dir.is_dir() {
        let slugs: Vec<String> = scan_bundles_in_dir(&user_dir).into_iter().map(|(s, _, _)| s).collect();
        if !slugs.is_empty() {
            list.push(StadiumPackInfo {
                id: "user-stadiums".to_string(),
                name: "User Stadiums".to_string(),
                version: "local".to_string(),
                priority: -10,
                enabled: true,
                source: "user".to_string(),
                stadium_count: slugs.len(),
                slugs,
            });
        }
    }

    if let Some(builtin_dir) = roots.builtin_dir.as_deref() {
        let slugs: Vec<String> = scan_bundles_in_dir(builtin_dir).into_iter().map(|(s, _, _)| s).collect();
        if !slugs.is_empty() {
            list.push(StadiumPackInfo {
                id: "builtin".to_string(),
                name: "Built-in 3D Stadiums".to_string(),
                version: env!("CARGO_PKG_VERSION").to_string(),
                priority: -100,
                enabled: true,
                source: "builtin".to_string(),
                stadium_count: slugs.len(),
                slugs,
            });
        }
    }

    list
}

/// Resolves a `studio://localhost/stadium/<source>/<scope>/<slug>/<file>` request
/// to an allowlisted file on disk and its exact MIME type.
pub(crate) fn resolve_protocol_file(
    roots: &StadiumRoots,
    uri_path: &str,
) -> Result<(PathBuf, &'static str, bool), (u16, &'static str)> {
    let clean = uri_path.split('?').next().unwrap_or(uri_path).trim_start_matches('/');
    let parts: Vec<&str> = clean.split('/').collect();
    let ["stadium", source, scope, slug, file] = parts.as_slice() else {
        return Err((404, "Not found"));
    };
    let Some(content_type) = allowed_bundle_file(file) else {
        return Err((403, "Disallowed stadium bundle file"));
    };

    let base_dir = match *source {
        "studio" => {
            let seed = scope.parse::<u64>().map_err(|_| (400, "Invalid studio seed"))?;
            if !safe_studio_stadium_key(slug) {
                return Err((400, "Invalid studio stadium key"));
            }
            roots.app_data_dir.join("studio").join(seed.to_string()).join(slug)
        }
        "pack" => {
            if !safe_scope(scope) || !safe_slug(slug) {
                return Err((400, "Invalid stadium pack path"));
            }
            roots.app_data_dir.join("stadium-packs").join(scope).join("stadiums").join(slug)
        }
        "user" => {
            if *scope != "default" || !safe_slug(slug) {
                return Err((400, "Invalid user stadium path"));
            }
            roots.app_data_dir.join("stadiums").join(slug)
        }
        "builtin" => {
            if *scope != "default" || !safe_slug(slug) {
                return Err((400, "Invalid built-in stadium path"));
            }
            let builtin = roots.builtin_dir.as_ref().ok_or((404, "No built-in stadiums available"))?;
            builtin.join(slug)
        }
        _ => return Err((404, "Unknown stadium source")),
    };

    let path = base_dir.join(file);
    if !path.is_file() {
        return Err((404, "Not found"));
    }
    // Immutable caching for binary assets (URL carries `?v=<version>`); revalidate `meta.json`.
    let immutable = *file != "meta.json";
    Ok((path, content_type, immutable))
}

/// Serves `/stadium/<source>/<scope>/<slug>/<file>` directly over `studio://`.
pub(crate) fn handle_protocol(app: &tauri::AppHandle, uri_path: &str) -> tauri::http::Response<Vec<u8>> {
    let roots = StadiumRoots::from_app(app);
    let (path, content_type, immutable) = match resolve_protocol_file(&roots, uri_path) {
        Ok(found) => found,
        Err((status, why)) => return protocol_response(status, "text/plain", why.as_bytes().to_vec(), false),
    };
    match std::fs::read(&path) {
        Ok(bytes) => protocol_response(200, content_type, bytes, immutable),
        Err(_) => protocol_response(404, "text/plain", b"Not found".to_vec(), false),
    }
}

fn protocol_response(status: u16, content_type: &str, body: Vec<u8>, immutable: bool) -> tauri::http::Response<Vec<u8>> {
    let mut b = tauri::http::Response::builder()
        .status(status)
        .header("Content-Type", content_type)
        .header("Access-Control-Allow-Origin", "*");
    if immutable {
        b = b.header("Cache-Control", "public, max-age=31536000, immutable");
    } else {
        b = b.header("Cache-Control", "no-cache");
    }
    b.body(body).unwrap_or_else(|_| tauri::http::Response::new(Vec::new()))
}

#[tauri::command]
pub fn resolve_stadium_asset(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    mut query: StadiumLookup,
) -> Option<ResolvedStadium> {
    if query.world_seed.is_none() {
        if let Ok(guard) = state.world.read() {
            if let Some(world) = guard.as_ref() {
                query.world_seed = Some(world.meta.seed);
            }
        }
    }
    let roots = StadiumRoots::from_app(&app);
    resolve_in_roots(&roots, &query, media_origin())
}

#[tauri::command]
pub fn list_stadium_packs(app: tauri::AppHandle) -> Vec<StadiumPackInfo> {
    let roots = StadiumRoots::from_app(&app);
    list_packs_in_roots(&roots)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn tmp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("fsw_stadiums_test_{label}_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_bundle(dir: &Path, slug: &str, name: &str, aliases: &[&str], source_id: Option<(&str, &str)>) {
        fs::create_dir_all(dir).unwrap();
        let src_json = match source_id {
            Some((k, v)) => format!(r#"{{"{k}": "{v}"}}"#),
            None => "{}".to_string(),
        };
        let aliases_json = aliases.iter().map(|a| format!(r#""{a}""#)).collect::<Vec<_>>().join(", ");
        let meta = format!(
            r#"{{
              "schema": "fsw.stadium.v1",
              "slug": "{slug}",
              "version": "1.0.0",
              "name": "{name}",
              "aliases": [{aliases_json}],
              "source_ids": {src_json}
            }}"#
        );
        fs::write(dir.join("meta.json"), meta).unwrap();
        fs::write(dir.join("model.glb"), b"glTF\x02\x00\x00\x00").unwrap();
    }

    #[test]
    fn resolves_full_precedence_hierarchy() {
        let root = tmp_dir("precedence");
        let app_data = root.join("app_data");
        let builtin = root.join("builtin");

        // Builtin bundle
        write_bundle(&builtin.join("old-trafford"), "old-trafford", "Old Trafford", &["Theatre of Dreams"], Some(("main_db", "stadium:old-trafford")));

        let roots = StadiumRoots { app_data_dir: app_data.clone(), builtin_dir: Some(builtin.clone()) };
        let base_query = StadiumLookup {
            stadium_id: Some(42),
            stadium_name: "Theatre of Dreams".to_string(),
            stadium_asset: None,
            stadium_source_ids: BTreeMap::new(),
            stadium_town: None,
            world_seed: Some(777),
        };

        // 4. Builtin alias hit
        let r = resolve_in_roots(&roots, &base_query, "studio://localhost").expect("builtin match");
        assert_eq!(r.source, "builtin");
        assert_eq!(r.slug, "old-trafford");
        assert_eq!(r.base_url, "studio://localhost/stadium/builtin/default/old-trafford");

        // 3. Loose user drop overrides builtin
        write_bundle(&app_data.join("stadiums/old-trafford"), "old-trafford", "Old Trafford", &["Theatre of Dreams"], None);
        let r = resolve_in_roots(&roots, &base_query, "studio://localhost").expect("user match");
        assert_eq!(r.source, "user");
        assert_eq!(r.base_url, "studio://localhost/stadium/user/default/old-trafford");

        // 2. Installed user pack overrides loose user drop, honoring priority & enabled flag
        let low_pack = app_data.join("stadium-packs/pack-low");
        write_bundle(&low_pack.join("stadiums/old-trafford"), "old-trafford", "Old Trafford", &[], None);
        fs::write(
            low_pack.join("pack.json"),
            r#"{"schema":"fsw.stadium-pack.v1","id":"pack-low","name":"Low","version":"1.0","priority":10,"enabled":true,"mappings":{"by_name":{"theatre of dreams":"old-trafford"}}}"#,
        ).unwrap();
        let high_pack_disabled = app_data.join("stadium-packs/pack-disabled");
        write_bundle(&high_pack_disabled.join("stadiums/old-trafford"), "old-trafford", "Old Trafford", &[], None);
        fs::write(
            high_pack_disabled.join("pack.json"),
            r#"{"schema":"fsw.stadium-pack.v1","id":"pack-disabled","name":"Off","version":"1.0","priority":999,"enabled":false}"#,
        ).unwrap();
        let r = resolve_in_roots(&roots, &base_query, "studio://localhost").expect("pack match");
        assert_eq!(r.source, "pack");
        assert_eq!(r.pack_id.as_deref(), Some("pack-low"));

        // 1. Studio save override beats everything
        write_bundle(&app_data.join("studio/777/stadium-42"), "custom-ot", "Custom OT", &[], None);
        let r = resolve_in_roots(&roots, &base_query, "studio://localhost").expect("studio match");
        assert_eq!(r.source, "studio");
        assert_eq!(r.base_url, "studio://localhost/stadium/studio/777/stadium-42");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn resolves_by_source_id_even_when_renamed() {
        let root = tmp_dir("source_id");
        let app_data = root.join("app_data");
        let builtin = root.join("builtin");
        write_bundle(&builtin.join("stamford-bridge"), "stamford-bridge", "Stamford Bridge", &[], Some(("main_db", "stadium:stamford-bridge")));
        let roots = StadiumRoots { app_data_dir: app_data, builtin_dir: Some(builtin) };

        let mut sids = BTreeMap::new();
        sids.insert("main_db".to_string(), "stadium:stamford-bridge".to_string());
        let query = StadiumLookup {
            stadium_id: None,
            stadium_name: "New Chelsea Arena".to_string(),
            stadium_asset: None,
            stadium_source_ids: sids,
            stadium_town: None,
            world_seed: None,
        };
        let r = resolve_in_roots(&roots, &query, "studio://localhost").expect("source_id match");
        assert_eq!(r.slug, "stamford-bridge");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_shared_name_goes_to_the_ground_in_the_right_town() {
        let builtin = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../assets/stadiums");
        let root = tmp_dir("towns");
        let roots = StadiumRoots { app_data_dir: root.join("app_data"), builtin_dir: Some(builtin) };
        let find = |name: &str, town: Option<&str>| {
            let query = StadiumLookup { stadium_name: name.to_string(), stadium_town: town.map(str::to_string), ..Default::default() };
            resolve_in_roots(&roots, &query, "studio://localhost").map(|r| r.slug)
        };

        assert_eq!(find("Allianz Stadium", Some("Turin")).as_deref(), Some("allianz-stadium"));
        assert_eq!(find("Allianz Stadium", Some("Sydney")), None);
        // Older replays don't say where they were played.
        assert_eq!(find("Allianz Stadium", None).as_deref(), Some("allianz-stadium"));
        for other in ["Allianz Riviera", "Allianz Field", "Allianz Stadion (Vienna)"] {
            assert_eq!(find(other, None), None, "{other}");
        }
        assert_eq!(find("Allianz Arena", Some("Munich")).as_deref(), Some("allianz-arena"));
        assert_eq!(find("Signal Iduna Park", Some("Dortmund")).as_deref(), Some("signal-iduna-park"));
        assert_eq!(find("Parc des Princes", Some("Paris")).as_deref(), Some("parc-des-princes"));
        assert_eq!(find("Metropolitano", Some("Madrid")).as_deref(), Some("metropolitano"));
        assert_eq!(find("Estadio Metropolitano", Some("Barranquilla")), None);
        for other in ["Estadio Metropolitano de Techo", "Estadio Metropolitano Roberto Meléndez"] {
            assert_eq!(find(other, None), None, "{other}");
        }
        assert_eq!(find("Tottenham Hotspur Stadium", Some("London")).as_deref(), Some("tottenham-hotspur-stadium"));
        // Exeter and Brackley play at a St James Park too, without the apostrophe.
        assert_eq!(find("St James' Park", Some("Newcastle upon Tyne")).as_deref(), Some("st-james-park"));
        for town in ["Exeter", "Brackley"] {
            assert_eq!(find("St James Park", Some(town)), None, "{town}");
        }
        assert_eq!(find("Elland Road", Some("Leeds")).as_deref(), Some("elland-road"));
        assert_eq!(find("Hill Dickinson Stadium", Some("Liverpool")).as_deref(), Some("hill-dickinson-stadium"));
        assert_eq!(find("Bramley-Moore Dock Stadium", None).as_deref(), Some("hill-dickinson-stadium"));
        // Both clubs of Milan play here, each with a ground of its own in the database.
        assert_eq!(find("Stadio Giuseppe Meazza", Some("Milan")).as_deref(), Some("san-siro"));
        // A bundle that lists no towns fits anywhere.
        assert_eq!(find("Anfield", Some("Liverpool")).as_deref(), Some("anfield"));

        // A bundle for the other town is still found by the same name.
        let theirs = root.join("app_data/stadiums/sydney-football-stadium");
        write_bundle(&theirs, "sydney-football-stadium", "Allianz Stadium", &[], None);
        let meta = fs::read_to_string(theirs.join("meta.json")).unwrap().replace(r#""aliases""#, r#""towns": ["Sydney"], "aliases""#);
        fs::write(theirs.join("meta.json"), meta).unwrap();
        assert_eq!(find("Allianz Stadium", Some("Sydney")).as_deref(), Some("sydney-football-stadium"));
        assert_eq!(find("Allianz Stadium", Some("Turin")).as_deref(), Some("allianz-stadium"));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn protocol_enforces_strict_allowlist_and_blocks_traversal() {
        let root = tmp_dir("proto");
        let app_data = root.join("app_data");
        let builtin = root.join("builtin");
        write_bundle(&builtin.join("emirates-stadium"), "emirates-stadium", "Emirates Stadium", &[], None);
        fs::write(builtin.join("emirates-stadium/secret.txt"), b"nope").unwrap();

        let roots = StadiumRoots { app_data_dir: app_data, builtin_dir: Some(builtin) };

        let (p, mime, imm) = resolve_protocol_file(&roots, "/stadium/builtin/default/emirates-stadium/model.glb?v=1").unwrap();
        assert!(p.ends_with("model.glb"));
        assert_eq!(mime, "model/gltf-binary");
        assert!(imm);

        let (_, mime_meta, imm_meta) = resolve_protocol_file(&roots, "/stadium/builtin/default/emirates-stadium/meta.json").unwrap();
        assert_eq!(mime_meta, "application/json");
        assert!(!imm_meta);

        // Non-allowlisted file rejected with 403
        assert_eq!(
            resolve_protocol_file(&roots, "/stadium/builtin/default/emirates-stadium/secret.txt").unwrap_err().0,
            403
        );
        // Traversal rejected with 400/404
        assert!(resolve_protocol_file(&roots, "/stadium/builtin/default/../meta.json").is_err());
        assert!(resolve_protocol_file(&roots, "/stadium/pack/../../etc/passwd/meta.json").is_err());
        assert!(resolve_protocol_file(&roots, "/stadium/studio/not-a-seed/stadium-1/meta.json").is_err());

        let _ = fs::remove_dir_all(&root);
    }
}
