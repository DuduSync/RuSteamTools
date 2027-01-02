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
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{OnceLock, RwLock};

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
        for depot in &depots {
            let prefix = format!("{depot}_");
            if let Ok(rd) = std::fs::read_dir(&dir) {
                for f in rd.flatten() {
                    let name = f.file_name().to_string_lossy().to_string();
                    if name.starts_with(&prefix) && name.ends_with(".manifest") {
                        manifests += 1;
                    }
                }
            }
        }
        out.push(Entry { app_id, depots: depots.len(), manifests, has_token: rules.access_token(app_id).is_some() });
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

/// Manifest request code for `(depot, gid)` from the public providers. `None`
/// when every provider fails.
pub async fn request_code(depot: u32, gid: u64) -> Option<u64> {
    let http = reqwest::Client::builder().timeout(std::time::Duration::from_secs(12)).build().ok()?;
    for (name, template, user_agent) in CODE_PROVIDERS {
        let url = template.replace("{depot}", &depot.to_string()).replace("{gid}", &gid.to_string());
        let req = http.get(&url).header("User-Agent", user_agent.unwrap_or("RuSteamTools/0.1"));
        let Ok(resp) = req.send().await else { continue };
        if !resp.status().is_success() {
            continue;
        }
        let Ok(text) = resp.text().await else { continue };
        let t = text.trim();
        let code = serde_json::from_str::<serde_json::Value>(t)
            .ok()
            .and_then(|v| v.get("content").and_then(|c| c.as_str()).and_then(|s| s.trim().parse::<u64>().ok()))
            .or_else(|| t.parse::<u64>().ok());
        if let Some(code) = code.filter(|c| *c != 0) {
            tracing::info!("LuaTools: manifest request code for depot {depot} gid {gid} from {name}");
            return Some(code);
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
}

/// Fetch a game's LuaTools package (lua + manifests) from the first source that
/// has it, write it to the Lua folder and reload the rules.
///
/// The files land as `<lua dir>/<appid>.lua` and `<lua dir>/<depot>_<gid>.manifest`,
/// the exact layout [`merge`] / [`depot_key`] / [`manifest_bytes`] read.
pub async fn fetch_and_save(app_id: u32) -> Result<AddReport, String> {
    let keys = load_keys();
    let http = reqwest::Client::builder()
        .user_agent("discord(dot)gg/luatools")
        .timeout(std::time::Duration::from_secs(45))
        .build()
        .map_err(|e| e.to_string())?;
    let tmp = lua_dir();
    let _ = std::fs::create_dir_all(&tmp);
    let mut fallback: Option<Fetched> = None;
    let mut tried: Vec<&'static str> = Vec::new();
    let mut last_err: Option<String> = None;
    for src in SOURCES {
        if !(src.default_on || src.key.is_some_and(|k| keys.contains_key(k))) {
            continue;
        }
        let Some(url) = build_source_url(src.url, app_id, &keys) else { continue };
        tried.push(src.name);
        let resp = match http.get(&url).send().await {
            Ok(r) => r,
            Err(e) => {
                last_err = Some(format!("{}: {e}", src.name));
                continue;
            }
        };
        if !resp.status().is_success() {
            last_err = Some(format!("{}: HTTP {}", src.name, resp.status().as_u16()));
            continue;
        }
        let bytes = match resp.bytes().await {
            Ok(b) => b,
            Err(e) => {
                last_err = Some(format!("{}: {e}", src.name));
                continue;
            }
        };
        if !is_zip(&bytes) {
            last_err = Some(format!("{}: not a zip", src.name));
            continue;
        }
        let fetched = match parse_zip(app_id, src.name, &bytes) {
            Ok(f) => f,
            Err(e) => {
                last_err = Some(format!("{}: {e}", src.name));
                continue;
            }
        };
        // Check the package is real: parse it and require a depot key that
        // isn't all zeros (all-zero = placeholder for "no manifest here").
        let mut probe = AppRules::new();
        if let Err(e) = probe.parse_named(Some(app_id), &fetched.lua) {
            last_err = Some(format!("{}: {e}", src.name));
            continue;
        }
        if !probe.has_real_depot_key() {
            // Keys can also come from a key.vdf (Steamtools.games), not ported yet.
            last_err = Some(format!("{}: no real depot key", src.name));
            continue;
        }
        if fetched.manifests.is_empty() {
            tracing::info!("LuaTools: '{}' has keys but no .manifest blobs; keeping as fallback", src.name);
            if fallback.is_none() {
                fallback = Some(fetched);
            }
            continue;
        }
        return save_fetched(app_id, fetched, probe);
    }
    if let Some(fetched) = fallback {
        let mut probe = AppRules::new();
        if probe.parse_named(Some(app_id), &fetched.lua).is_ok() {
            return save_fetched(app_id, fetched, probe);
        }
    }
    Err(format!(
        "no LuaTools source returned a manifest for {app_id} (tried: {}). {}",
        if tried.is_empty() { "none enabled".to_string() } else { tried.join(", ") },
        last_err.unwrap_or_default()
    ))
}

fn save_fetched(app_id: u32, fetched: Fetched, rules: AppRules) -> Result<AddReport, String> {
    let dir = lua_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    std::fs::write(dir.join(format!("{app_id}.lua")), &fetched.lua).map_err(|e| e.to_string())?;
    let mut written = 0;
    for (name, data) in &fetched.manifests {
        if !name.ends_with(".manifest") || name.contains(['/', '\\', ':']) {
            continue;
        }
        if std::fs::write(dir.join(name), data).is_ok() {
            written += 1;
        }
    }
    let report = reload();
    if report.files == 0 && !report.errors.is_empty() {
        return Err(report.errors.join("; "));
    }
    let depots = rules.depot_count();
    let has_token = rules.access_token(app_id).is_some();
    tracing::info!("LuaTools: {app_id} from '{}': {depots} depot(s), {written} manifest(s), token={has_token}", fetched.source);
    Ok(AddReport { source: fetched.source, depots, manifests: written, has_token })
}


