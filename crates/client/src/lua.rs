//! SteamTools / LuaTools integration.
//!
//! Scripts live in `<config dir>/lua/*.lua` (e.g. `1091500.lua` or
//! `stt_1091500.lua`), and their manifests in `<config dir>/lua/*.manifest`
//! (also `<config dir>/lua/manifests/`). `RU_STEAM_LUA_DIR` and
//! `RU_STEAM_MANIFEST_DIR` override the folders.
//!
//! - [`merge`] adds the Lua apps to the account library (PICS app info via
//!   the `addtoken` access token, `setmanifestid` overrides applied).
//! - [`depot_key`] hands the depot AES key from `addappid(depot, t, "key")`
//!   to the download flow when Steam refuses the license.
//! - [`manifest_bytes`] serves a `.manifest` from disk when the CDN answers
//!   401 (no manifest request code for an unowned app).

use lua_rules::AppRules;
use model::OwnedApp;
use net::Connection;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};
use std::time::{Duration, Instant};

/// What one source or request-code provider answered the last time it was
/// asked (in this run).
#[derive(Debug, Clone, Default)]
pub struct Health {
    pub ok: bool,
    pub ms: u64,
    /// Unix seconds of the attempt.
    pub at: u64,
    /// Short reason: "HTTP 404", "3 manifest(s)", "code 123456".
    pub detail: String,
}

/// One source's try for a game, in order.
#[derive(Debug, Clone)]
pub struct Attempt {
    pub source: &'static str,
    pub ok: bool,
    pub ms: u64,
    pub detail: String,
}

/// What changed on disk compared to what was there before.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Change {
    pub lua_changed: bool,
    pub added: usize,
    pub updated: usize,
    /// Manifests already on disk for this game's depots that the package
    /// didn't bring (they stay on disk).
    pub obsolete: usize,
}

fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn source_health_map() -> &'static RwLock<HashMap<&'static str, Health>> {
    static M: OnceLock<RwLock<HashMap<&'static str, Health>>> = OnceLock::new();
    M.get_or_init(|| RwLock::new(HashMap::new()))
}

fn code_health_map() -> &'static RwLock<HashMap<&'static str, Health>> {
    static M: OnceLock<RwLock<HashMap<&'static str, Health>>> = OnceLock::new();
    M.get_or_init(|| RwLock::new(HashMap::new()))
}

fn record_health(map: &'static RwLock<HashMap<&'static str, Health>>, name: &'static str, ok: bool, ms: u64, detail: impl Into<String>) {
    if let Ok(mut m) = map.write() {
        m.insert(name, Health { ok, ms, at: unix_now(), detail: detail.into() });
    }
}

static RULES: OnceLock<RwLock<AppRules>> = OnceLock::new();

fn rules() -> &'static RwLock<AppRules> {
    RULES.get_or_init(|| RwLock::new(AppRules::new()))
}

fn lua_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("RU_STEAM_LUA_DIR") {
        return PathBuf::from(dir);
    }
    crate::store::config_dir().join("lua")
}

fn manifest_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("RU_STEAM_MANIFEST_DIR") {
        return PathBuf::from(dir);
    }
    lua_dir()
}

fn ensure_loaded() {
    static LOADED: OnceLock<()> = OnceLock::new();
    LOADED.get_or_init(|| {
        let dir = lua_dir();
        let report = rules().write().map(|mut r| r.load_dir(&dir)).unwrap_or_default();
        if report.files > 0 {
            tracing::info!("LuaTools: {} rule file(s) from {}", report.files, dir.display());
        }
        for err in report.errors {
            tracing::warn!("LuaTools: {err}");
        }
    });
}

/// Re-read the Lua folder into the rules (drops the old ones first).
pub fn reload() -> lua_rules::LoadReport {
    let dir = lua_dir();
    let mut fresh = AppRules::new();
    let report = fresh.load_dir(&dir);
    if let Ok(mut r) = rules().write() {
        *r = fresh;
    }
    report
}

/// A copy of the loaded rules (mainly for tests / diagnostics).
pub fn snapshot() -> AppRules {
    ensure_loaded();
    rules().read().map(|r| r.clone()).unwrap_or_default()
}

/// The 32-byte AES key of `depot` declared by `addappid(depot, t, "<64 hex>")`.
pub fn depot_key(depot: u32) -> Option<[u8; 32]> {
    ensure_loaded();
    rules().read().ok().and_then(|r| r.depot_key_bytes(depot))
}

/// A manifest on disk for `(depot, gid)`, used when the CDN refuses the
/// manifest (401 without a request code for an app the account doesn't own).
pub fn manifest_bytes(depot: u32, gid: u64) -> Option<Vec<u8>> {
    lua_rules::find_manifest(&manifest_dir(), depot, gid)
}

/// Add the Lua apps to the library Steam just returned.
///
/// Apps already in `apps` (really owned) are kept as Steam sent them. Each
/// Lua app is fetched from PICS with its `addtoken` access token, then
/// `setappdepots` / `setmanifestid` are applied to its depot list.
pub async fn merge(conn: &Connection, mut apps: Vec<OwnedApp>) -> Vec<OwnedApp> {
    ensure_loaded();
    let rules = match rules().read() {
        Ok(r) => r.clone(),
        Err(_) => return apps,
    };
    let have: HashSet<u32> = apps.iter().map(|a| a.app_id).collect();
    let ids: Vec<u32> = rules.apps().filter(|id| !have.contains(id)).collect();
    if ids.is_empty() {
        return apps;
    }
    let tokens: HashMap<u32, u64> = ids.iter().filter_map(|&id| rules.access_token(id).map(|t| (id, t))).collect();
    let mut fake = match crate::pics::app_info(conn, &ids, &tokens).await {
        Ok(fake) => fake,
        Err(e) => {
            tracing::warn!("LuaTools: PICS app info failed for {} Lua app(s): {e}", ids.len());
            return apps;
        }
    };
    for a in &mut fake {
        a.master_sub = 0;
        a.everyone = false;
        a.added = 0;
        if a.kind.is_empty() {
            a.kind = "game".into();
        }
        if let Some(depots) = rules.app_depots(a.app_id) {
            a.depots.retain(|d| depots.contains(&d.id));
        }
        for d in &mut a.depots {
            if let Some(m) = rules.manifest(d.id) {
                let old_size = d.manifest("public").map(|(_, size)| size).unwrap_or(0);
                // The size in the `.lua` is the manifest blob size (a few KB), not
                // the install size: read the real one from the manifest on disk
                // (GameNative-LuaTools `manifestSizesFor`), else keep PICS's.
                let disk_size = manifest_bytes(d.id, m.gid).and_then(|b| read_manifest(&b)).map(|m| m.original_size).unwrap_or(0);
                let size = if disk_size > 0 { disk_size } else { old_size };
                match d.manifests.iter_mut().find(|m| m.0 == "public") {
                    Some(entry) => {
                        entry.1 = m.gid;
                        entry.2 = size;
                    }
                    None => d.manifests.push(("public".into(), m.gid, size)),
                }
            }
        }
        tracing::info!("LuaTools: added {} ({}) to the library", a.name, a.app_id);
        apps.push(a.clone());
    }
    apps
}

/// What a LuaTools-added game looks like on disk (for the manager page).
#[derive(Debug, Clone)]
pub struct Entry {
    pub app_id: u32,
    pub depots: usize,
    pub manifests: usize,
    pub has_token: bool,
    /// Manifests fixed by `setmanifestid` whose file isn't on disk.
    pub missing_pinned: Vec<(u32, u64)>,
    /// When the `.lua` file was last changed (unix seconds, 0 if unknown).
    pub modified: u64,
}

/// One entry per `<appid>.lua` in the Lua folder (main apps only).
pub fn entries() -> Vec<Entry> {
    ensure_loaded();
    let dir = lua_dir();
    let mut out = Vec::new();
    let Ok(read) = std::fs::read_dir(&dir) else {
        return out;
    };
    for e in read.flatten() {
        let path = e.path();
        if !path.extension().is_some_and(|x| x.eq_ignore_ascii_case("lua")) {
            continue;
        }
        let Some(app_id) = path.file_name().and_then(|n| n.to_str()).and_then(lua_rules::app_from_file_name) else { continue };
        let Ok(src) = std::fs::read_to_string(&path) else { continue };
        let mut rules = AppRules::new();
        if rules.parse_named(Some(app_id), &src).is_err() {
            continue;
        }
        let depots = rules.depot_ids();
        let mut manifests = 0usize;
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for f in rd.flatten() {
                let name = f.file_name().to_string_lossy().to_string();
                if !name.ends_with(".manifest") {
                    continue;
                }
                if let Some((dep, _)) = name.split_once('_') {
                    if dep.parse::<u32>().is_ok_and(|d| depots.contains(&d)) {
                        manifests += 1;
                    }
                }
            }
        }
        let missing_pinned: Vec<(u32, u64)> = rules.manifest_ids().into_iter().filter(|(d, g)| lua_rules::find_manifest(&dir, *d, *g).is_none()).collect();
        let modified = std::fs::metadata(&path).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
        out.push(Entry { app_id, depots: depots.len(), manifests, has_token: rules.access_token(app_id).is_some(), missing_pinned, modified });
    }
    out.sort_by_key(|e| e.app_id);
    out
}

/// Remove a LuaTools-added app: delete its `<appid>.lua` and the manifests of
/// the depots it declared, then reload the rules. Returns every app id the
/// lua declared (main app + DLCs) so the caller can drop them from the library.
pub fn remove(app_id: u32) -> Result<Vec<u32>, String> {
    let dir = lua_dir();
    let path = dir.join(format!("{app_id}.lua"));
    let src = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut rules = AppRules::new();
    rules.parse_named(Some(app_id), &src)?;
    let apps: Vec<u32> = rules.apps().collect();
    let depots = rules.depot_ids();
    std::fs::remove_file(&path).map_err(|e| e.to_string())?;
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for f in rd.flatten() {
            let name = f.file_name().to_string_lossy().to_string();
            if !name.ends_with(".manifest") {
                continue;
            }
            if let Some((dep, _)) = name.split_once('_') {
                if dep.parse::<u32>().is_ok_and(|d| depots.contains(&d)) {
                    let _ = std::fs::remove_file(f.path());
                }
            }
        }
    }
    let _ = reload();
    Ok(apps)
}

/// Parse a `.manifest`: plain Steam depotcache bytes, or the zipped CDN form.
pub(crate) fn read_manifest(bytes: &[u8]) -> Option<depot::Manifest> {
    if let Ok(m) = depot::Manifest::parse(bytes) {
        return Some(m);
    }
    let unzipped = depot::Manifest::unzip_cdn(bytes).ok()?;
    depot::Manifest::parse(&unzipped).ok()
}

/// One LuaTools manifest source (mirrors GameNative-LuaTools `ManifestSources`).
pub struct Source {
    pub name: &'static str,
    /// URL template: `<appid>` and key placeholders (`<moapikey>`, `<mhkey>`).
    pub url: &'static str,
    /// Key placeholder the source needs, if any.
    pub key: Option<&'static str>,
    /// Tried without being enabled through a saved key.
    pub default_on: bool,
}

/// Default sources, in the order LuaTools tries them. `Hubcap` is the one that
/// ships the `.manifest` binaries the downloader needs (free key, 25/day).
pub const SOURCES: &[Source] = &[
    // Open registry, no account and no key; usually only metadata, no blobs.
    Source { name: "ManiLuaHub", url: "https://maniluahub.com/api/files/<appid>/zip", key: None, default_on: true },
    // Keys + gids + the .manifest binaries.
    Source { name: "Hubcap", url: "https://hubcapmanifest.com/api/v1/manifest/<appid>?api_key=<moapikey>", key: Some("moapikey"), default_on: true },
    // Free key valid 24h.
    Source { name: "ManifestHub", url: "https://api.manifesthub2.filegear-sg.me/zip?apikey=<mhkey>&appid=<appid>", key: Some("mhkey"), default_on: false },
    // .lua + key.vdf only (no manifests), off by default like in LuaTools.
    Source { name: "Steamtools.games", url: "https://steamtools.games/api/files/<appid>/zip", key: None, default_on: false },
    Source { name: "Ryuu", url: "https://generator.ryuu.lol/api/download/<appid>?auth_key=<moapikey>", key: Some("moapikey"), default_on: false },
];

/// API keys for the sources: `<lua dir>/keys.json` (`{"moapikey":"..."}`), or
/// the `RU_STEAM_LUA_KEY_<PLACEHOLDER>` environment variable.
fn load_keys() -> HashMap<String, String> {
    let mut keys = HashMap::new();
    if let Ok(text) = std::fs::read_to_string(lua_dir().join("keys.json")) {
        if let Ok(map) = serde_json::from_str::<HashMap<String, String>>(&text) {
            keys.extend(map.into_iter().filter(|(_, v)| !v.trim().is_empty()));
        }
    }
    for src in SOURCES {
        if let Some(ph) = src.key {
            let env = format!("RU_STEAM_LUA_KEY_{}", ph.to_ascii_uppercase());
            if let Ok(v) = std::env::var(&env) {
                if !v.trim().is_empty() {
                    keys.insert(ph.to_string(), v.trim().to_string());
                }
            }
        }
    }
    keys
}

/// Fill `<appid>` and the key placeholders of a source URL. `None` when a
/// required key is missing.
fn build_source_url(template: &str, app_id: u32, keys: &HashMap<String, String>) -> Option<String> {
    let mut out = String::with_capacity(template.len() + 16);
    let mut rest = template;
    while let Some(start) = rest.find('<') {
        let end = rest[start + 1..].find('>')? + start + 1;
        out.push_str(&rest[..start]);
        let ph = &rest[start + 1..end];
        let value = if ph == "appid" { app_id.to_string() } else { keys.get(ph)?.clone() };
        out.push_str(&value);
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    Some(out)
}

fn is_zip(bytes: &[u8]) -> bool {
    bytes.len() >= 4 && bytes[0] == b'P' && bytes[1] == b'K' && matches!(bytes[2], 0x03 | 0x05 | 0x07)
}

/// What a LuaTools source zip carries (`<appid>[_public].lua` + manifests).
struct Fetched {
    source: &'static str,
    lua: String,
    /// `(file name, bytes)`: `<depot>_<gid>.manifest`.
    manifests: Vec<(String, Vec<u8>)>,
}

fn lua_entry_matches(base: &str) -> bool {
    let Some(stem) = base.strip_suffix(".lua").or_else(|| base.strip_suffix(".LUA")) else {
        return false;
    };
    let mut parts = stem.split('_');
    let Some(digits) = parts.next().filter(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())) else {
        return false;
    };
    let _ = digits;
    match parts.next() {
        None => parts.next().is_none(),
        Some(tag) => !tag.is_empty() && tag.bytes().all(|b| b.is_ascii_alphanumeric()) && parts.next().is_none(),
    }
}

fn parse_zip(app_id: u32, source: &'static str, bytes: &[u8]) -> Result<Fetched, String> {
    use std::io::Read;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let mut lua: Option<String> = None;
    let mut lua_name = String::new();
    let mut manifests: Vec<(String, Vec<u8>)> = Vec::new();
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).map_err(|e| e.to_string())?;
        if file.is_dir() {
            continue;
        }
        let full = file.name().to_string();
        let base = full.rsplit(['/', '\\']).next().unwrap_or(&full).to_string();
        if lua_entry_matches(&base) {
            let mut data = String::new();
            file.read_to_string(&mut data).map_err(|e| e.to_string())?;
            let better = base.starts_with(&app_id.to_string()) || lua.is_none();
            if better {
                lua = Some(data);
                lua_name = base;
            }
        } else if base.to_ascii_lowercase().ends_with(".manifest") {
            let mut data = Vec::new();
            file.read_to_end(&mut data).map_err(|e| e.to_string())?;
            if !data.is_empty() {
                manifests.push((base, data));
            }
        }
    }
    let lua = lua.ok_or_else(|| format!("no <appid>.lua inside the zip ({} entries)", archive.len()))?;
    tracing::debug!("LuaTools: {source} zip Lua entry {lua_name}, {} manifest(s)", manifests.len());
    Ok(Fetched { source, lua, manifests })
}

/// Public manifest request code providers, in fallback order (same list the
/// SteamTools/OpenSteamTool ecosystem uses). A non-zero code is what the CDN
/// wants on `.../manifest/<gid>/5/<code>`; Steam itself returns 0 for an app
/// the account doesn't own.
const CODE_PROVIDERS: &[(&str, &str, Option<&str>)] = &[
    ("20770407", "https://20770407.xyz/manifest/{depot}/{gid}", None),
    ("manifestdex", "https://manifest.manifestdex.com/{gid}", Some("ManifestDeX/1.0")),
    ("wudrm", "http://gmrc.wudrm.com/manifest/{gid}", None),
    ("steamrun", "https://manifest.steam.run/api/manifest/{gid}", None),
    ("opensteamtool", "https://manifest.opensteamtool.com/{gid}", None),
];

/// Manifest request code for `(depot, gid)` from the public providers, and the
/// provider that answered. `None` when every provider fails.
pub async fn request_code(depot: u32, gid: u64) -> Option<(u64, &'static str)> {
    let http = reqwest::Client::builder().connect_timeout(Duration::from_secs(4)).timeout(Duration::from_secs(6)).build().ok()?;
    let ms = |s: Instant| s.elapsed().as_millis() as u64;
    for (name, template, user_agent) in CODE_PROVIDERS {
        let started = Instant::now();
        let url = template.replace("{depot}", &depot.to_string()).replace("{gid}", &gid.to_string());
        let req = http.get(&url).header("User-Agent", user_agent.unwrap_or("RuSteamTools/0.1"));
        let resp = match req.send().await {
            Ok(r) => r,
            Err(e) => {
                record_health(code_health_map(), name, false, ms(started), format!("network: {e}"));
                continue;
            }
        };
        let status = resp.status();
        if !status.is_success() {
            record_health(code_health_map(), name, false, ms(started), format!("HTTP {}", status.as_u16()));
            continue;
        }
        let Ok(text) = resp.text().await else {
            record_health(code_health_map(), name, false, ms(started), "unreadable answer");
            continue;
        };
        let t = text.trim();
        let code = serde_json::from_str::<serde_json::Value>(t)
            .ok()
            .and_then(|v| v.get("content").and_then(|c| c.as_str()).and_then(|s| s.trim().parse::<u64>().ok()))
            .or_else(|| t.parse::<u64>().ok());
        match code.filter(|c| *c != 0) {
            Some(code) => {
                record_health(code_health_map(), name, true, ms(started), format!("code {code}"));
                tracing::info!("LuaTools: manifest request code for depot {depot} gid {gid} from {name}");
                return Some((code, *name));
            }
            None => record_health(code_health_map(), name, false, ms(started), "no code"),
        }
    }
    None
}

#[derive(Debug, Clone)]
pub struct AddReport {
    pub source: &'static str,
    pub depots: usize,
    pub manifests: usize,
    pub has_token: bool,
    pub change: Change,
    pub attempts: Vec<Attempt>,
}

fn lua_http() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent("discord(dot)gg/luatools")
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())
}

fn source_enabled(src: &Source, keys: &HashMap<String, String>) -> bool {
    src.default_on || src.key.is_some_and(|k| keys.contains_key(k))
}

/// A source as the manager page shows it: whether it runs with the keys saved
/// now, and what it answered last time.
#[derive(Debug, Clone)]
pub struct SourceInfo {
    pub name: &'static str,
    pub enabled: bool,
    /// The key it needs, when it needs one.
    pub needs_key: Option<&'static str>,
    pub has_key: bool,
    pub health: Option<Health>,
}

/// The LuaTools sources in the order they are tried, with their state.
pub fn sources_info() -> Vec<SourceInfo> {
    let keys = load_keys();
    let map = source_health_map().read().ok();
    SOURCES
        .iter()
        .map(|s| {
            let has_key = s.key.is_none_or(|k| keys.contains_key(k));
            SourceInfo {
                name: s.name,
                enabled: s.default_on || (s.key.is_some() && has_key),
                needs_key: s.key,
                has_key,
                health: map.as_ref().and_then(|m| m.get(s.name).cloned()),
            }
        })
        .collect()
}

/// One request code provider and what it answered last time.
#[derive(Debug, Clone)]
pub struct ProviderInfo {
    pub name: &'static str,
    pub health: Option<Health>,
}

/// The request code providers in the order they are tried, with their state.
pub fn providers_info() -> Vec<ProviderInfo> {
    let map = code_health_map().read().ok();
    CODE_PROVIDERS.iter().map(|(name, _, _)| ProviderInfo { name, health: map.as_ref().and_then(|m| m.get(name).cloned()) }).collect()
}

/// Try every enabled source for `app_id` without saving anything: what each
/// answered and how long it took. Records the health the manager page shows.
pub async fn probe_sources(app_id: u32) -> Vec<Attempt> {
    let keys = load_keys();
    let Ok(http) = lua_http() else { return Vec::new() };
    let ms = |s: Instant| s.elapsed().as_millis() as u64;
    let mut out = Vec::new();
    for src in SOURCES {
        if !source_enabled(src, &keys) {
            continue;
        }
        let Some(url) = build_source_url(src.url, app_id, &keys) else { continue };
        let started = Instant::now();
        let outcome: Result<String, String> = async {
            let resp = http.get(&url).send().await.map_err(|e| format!("network: {e}"))?;
            if !resp.status().is_success() {
                return Err(format!("HTTP {}", resp.status().as_u16()));
            }
            let bytes = resp.bytes().await.map_err(|e| format!("network: {e}"))?;
            if !is_zip(&bytes) {
                return Err("not a zip".to_string());
            }
            let fetched = parse_zip(app_id, src.name, &bytes)?;
            let mut probe = AppRules::new();
            probe.parse_named(Some(app_id), &fetched.lua)?;
            if !probe.has_real_depot_key() {
                return Err("no real depot key".to_string());
            }
            Ok(format!("{} manifest(s)", fetched.manifests.len()))
        }
        .await;
        let elapsed = ms(started);
        let (ok, detail) = match outcome {
            Ok(d) => (true, d),
            Err(e) => (false, e),
        };
        record_health(source_health_map(), src.name, ok, elapsed, detail.clone());
        out.push(Attempt { source: src.name, ok, ms: elapsed, detail });
    }
    out
}

/// Fetch a game's LuaTools package (lua + manifests) from the first source that
/// has it, write it to the Lua folder (with backup and rollback on failure)
/// and reload the rules.
///
/// The files land as `<lua dir>/<appid>.lua` and `<lua dir>/<depot>_<gid>.manifest`,
/// the exact layout [`merge`] / [`depot_key`] / [`manifest_bytes`] read.
pub async fn fetch_and_save(app_id: u32) -> Result<AddReport, String> {
    let keys = load_keys();
    let http = lua_http()?;
    let _ = std::fs::create_dir_all(lua_dir());
    let ms = |s: Instant| s.elapsed().as_millis() as u64;
    let mut fallback: Option<Fetched> = None;
    let mut attempts: Vec<Attempt> = Vec::new();
    for src in SOURCES {
        if !source_enabled(src, &keys) {
            continue;
        }
        let Some(url) = build_source_url(src.url, app_id, &keys) else { continue };
        let started = Instant::now();
        let outcome: Result<Fetched, String> = async {
            let resp = http.get(&url).send().await.map_err(|e| format!("network: {e}"))?;
            if !resp.status().is_success() {
                return Err(format!("HTTP {}", resp.status().as_u16()));
            }
            let bytes = resp.bytes().await.map_err(|e| format!("network: {e}"))?;
            if !is_zip(&bytes) {
                return Err("not a zip".to_string());
            }
            let fetched = parse_zip(app_id, src.name, &bytes)?;
            // Check the package is real: parse it and require a depot key that
            // isn't all zeros (all-zero = placeholder for "no manifest here").
            let mut probe = AppRules::new();
            probe.parse_named(Some(app_id), &fetched.lua)?;
            if !probe.has_real_depot_key() {
                // Keys can also come from a key.vdf (Steamtools.games), not ported yet.
                return Err("no real depot key".to_string());
            }
            Ok(fetched)
        }
        .await;
        let elapsed = ms(started);
        match outcome {
            Ok(fetched) if fetched.manifests.is_empty() => {
                let detail = "keys only (no manifests)".to_string();
                record_health(source_health_map(), src.name, true, elapsed, detail.clone());
                attempts.push(Attempt { source: src.name, ok: true, ms: elapsed, detail });
                tracing::info!("LuaTools: '{}' has keys but no .manifest blobs; keeping as fallback", src.name);
                if fallback.is_none() {
                    fallback = Some(fetched);
                }
            }
            Ok(fetched) => {
                let detail = format!("{} manifest(s)", fetched.manifests.len());
                record_health(source_health_map(), src.name, true, elapsed, detail.clone());
                attempts.push(Attempt { source: src.name, ok: true, ms: elapsed, detail });
                return save_fetched(app_id, fetched, attempts);
            }
            Err(e) => {
                record_health(source_health_map(), src.name, false, elapsed, e.clone());
                attempts.push(Attempt { source: src.name, ok: false, ms: elapsed, detail: e });
            }
        }
    }
    if let Some(fetched) = fallback {
        let mut probe = AppRules::new();
        if probe.parse_named(Some(app_id), &fetched.lua).is_ok() {
            return save_fetched(app_id, fetched, attempts);
        }
    }
    let tried: Vec<&str> = attempts.iter().map(|a| a.source).collect();
    let last = attempts.last().map(|a| format!("{}: {}", a.source, a.detail)).unwrap_or_default();
    Err(format!(
        "no LuaTools source returned a manifest for {app_id} (tried: {}). {}",
        if tried.is_empty() { "none enabled".to_string() } else { tried.join(", ") },
        last
    ))
}

/// Compare the package with what is on disk now, before writing.
fn classify_change(dir: &Path, app_id: u32, lua: &str, manifests: &[(String, Vec<u8>)], depots: &BTreeSet<u32>) -> Change {
    let mut c = Change::default();
    c.lua_changed = std::fs::read(dir.join(format!("{app_id}.lua"))).map(|old| old != lua.as_bytes()).unwrap_or(true);
    for (name, data) in manifests {
        match std::fs::read(dir.join(name)) {
            Ok(old) if old == *data => {}
            Ok(_) => c.updated += 1,
            Err(_) => c.added += 1,
        }
    }
    if let Ok(rd) = std::fs::read_dir(dir) {
        for f in rd.flatten() {
            let name = f.file_name().to_string_lossy().to_string();
            if !name.ends_with(".manifest") || manifests.iter().any(|(n, _)| *n == name) {
                continue;
            }
            if let Some((dep, _)) = name.split_once('_') {
                if dep.parse::<u32>().is_ok_and(|d| depots.contains(&d)) {
                    c.obsolete += 1;
                }
            }
        }
    }
    c
}

/// Write `files` (`name`, bytes) into `dir` (temp file then rename), remembering
/// what was there before so [`restore_files`] can undo it. On a write error,
/// undoes what it already did.
fn write_files(dir: &Path, files: &[(String, Vec<u8>)]) -> Result<Vec<(String, Option<Vec<u8>>)>, String> {
    let mut originals: Vec<(String, Option<Vec<u8>>)> = Vec::with_capacity(files.len());
    for (name, data) in files {
        let path = dir.join(name);
        let old = std::fs::read(&path).ok();
        let tmp = dir.join(format!("{name}.tmp"));
        let res = std::fs::write(&tmp, data).and_then(|_| std::fs::rename(&tmp, &path));
        if let Err(e) = res {
            let _ = std::fs::remove_file(&tmp);
            let _ = restore_files(dir, &originals);
            return Err(format!("{}: {e}", path.display()));
        }
        originals.push((name.clone(), old));
    }
    Ok(originals)
}

/// Put back (or remove, when there was nothing) the files [`write_files`] touched.
fn restore_files(dir: &Path, originals: &[(String, Option<Vec<u8>>)]) -> Result<(), String> {
    for (name, old) in originals {
        let path = dir.join(name);
        match old {
            Some(bytes) => std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?,
            None => {
                let _ = std::fs::remove_file(&path);
            }
        }
    }
    Ok(())
}

/// Keep a copy of the files a repair is about to replace: `lua/.backup/<appid>/`.
fn keep_backup(dir: &Path, app_id: u32, names: &[String]) {
    let backup = dir.join(".backup").join(app_id.to_string());
    let _ = std::fs::remove_dir_all(&backup);
    for name in names {
        if let Ok(bytes) = std::fs::read(dir.join(name)) {
            if std::fs::create_dir_all(&backup).is_ok() {
                let _ = std::fs::write(backup.join(name), bytes);
            }
        }
    }
}

fn save_fetched(app_id: u32, fetched: Fetched, attempts: Vec<Attempt>) -> Result<AddReport, String> {
    let dir = lua_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut probe = AppRules::new();
    probe.parse_named(Some(app_id), &fetched.lua)?;
    let depots = probe.depot_ids();
    let lua_name = format!("{app_id}.lua");
    let change = classify_change(&dir, app_id, &fetched.lua, &fetched.manifests, &depots);
    let mut files: Vec<(String, Vec<u8>)> = vec![(lua_name.clone(), fetched.lua.clone().into_bytes())];
    let mut backed: Vec<String> = vec![lua_name.clone()];
    for (name, data) in &fetched.manifests {
        if !name.ends_with(".manifest") || name.contains(['/', '\\', ':']) {
            continue;
        }
        files.push((name.clone(), data.clone()));
        backed.push(name.clone());
    }
    // A copy of what is about to be replaced stays in `.backup/<appid>/`.
    keep_backup(&dir, app_id, &backed);
    let originals = write_files(&dir, &files)?;
    let report = reload();
    if report.errors.iter().any(|e| e.contains(&lua_name)) || (report.files == 0 && !report.errors.is_empty()) {
        // The new files didn't load: put the old ones back and reload them.
        let _ = restore_files(&dir, &originals);
        let _ = reload();
        let why = if report.errors.is_empty() { "the package didn't load".to_string() } else { report.errors.join("; ") };
        return Err(format!("the new LuaTools files didn't load; the old ones were restored: {why}"));
    }
    let depots_count = probe.depot_count();
    let has_token = probe.access_token(app_id).is_some();
    let manifests = backed.len().saturating_sub(1);
    tracing::info!(
        "LuaTools: {app_id} from '{}': {depots_count} depot(s), {manifests} manifest(s), token={has_token}, lua_changed={}, +{} ~{}",
        fetched.source,
        change.lua_changed,
        change.added,
        change.updated
    );
    Ok(AddReport { source: fetched.source, depots: depots_count, manifests, has_token, change, attempts })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rusteamtools-lua-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn change_says_what_is_new_and_updated() {
        let dir = tmp("change");
        std::fs::write(dir.join("100.lua"), b"addappid(100)").unwrap();
        std::fs::write(dir.join("200_1.manifest"), b"old").unwrap();
        std::fs::write(dir.join("200_9.manifest"), b"stale").unwrap();
        let manifests = vec![("200_2.manifest".to_string(), b"new".to_vec()), ("200_1.manifest".to_string(), b"newer".to_vec())];
        let depots: BTreeSet<u32> = [200, 201].into_iter().collect();
        let c = classify_change(&dir, 100, "addappid(100) addtoken(100, \"1\")", &manifests, &depots);
        assert!(c.lua_changed);
        assert_eq!((c.added, c.updated, c.obsolete), (1, 1, 1));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn restore_puts_the_old_files_back() {
        let dir = tmp("restore");
        std::fs::write(dir.join("100.lua"), b"old lua").unwrap();
        let files = vec![("100.lua".to_string(), b"new lua".to_vec()), ("200_2.manifest".to_string(), b"manifest".to_vec())];
        let originals = write_files(&dir, &files).unwrap();
        assert_eq!(std::fs::read(dir.join("100.lua")).unwrap(), b"new lua".to_vec());
        assert_eq!(std::fs::read(dir.join("200_2.manifest")).unwrap(), b"manifest".to_vec());
        restore_files(&dir, &originals).unwrap();
        assert_eq!(std::fs::read(dir.join("100.lua")).unwrap(), b"old lua".to_vec());
        assert!(!dir.join("200_2.manifest").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failed_write_leaves_the_old_files_alone() {
        let dir = tmp("failed");
        std::fs::write(dir.join("100.lua"), b"old lua").unwrap();
        // A directory where a manifest file should go makes the second write fail.
        std::fs::create_dir_all(dir.join("200_2.manifest")).unwrap();
        let files = vec![("100.lua".to_string(), b"new lua".to_vec()), ("200_2.manifest".to_string(), b"manifest".to_vec())];
        assert!(write_files(&dir, &files).is_err());
        assert_eq!(std::fs::read(dir.join("100.lua")).unwrap(), b"old lua".to_vec());
        assert!(!dir.join("100.lua.tmp").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
