//! SteamTools / LuaTools Lua rules.
//!
//! Community scripts declare apps and depots the account doesn't own:
//!
//! ```lua
//! addappid(1091500)                          -- app (shows in the library)
//! addappid(1091501, 1, "<64 hex>")           -- depot + AES key
//! addtoken(1091500, "123456789")             -- PICS access token
//! setManifestid(1091501, "987654321", 1234)  -- manifest GID override
//! ```
//!
//! Only the data half lives here: scripts are parsed in a sandboxed Lua 5.4
//! (no `io`, `os`, `package`...) into [`AppRules`]. The client decides what to
//! do with the rules (library merge, depot keys, manifest fallback).
//!
//! Adapted from SteamTools' `stt-config::lua_dsl` (GPL-3.0) and the
//! GameNative-LuaTools `LuaManifestParser`.

use mlua::{Lua, LuaOptions, StdLib, Value, Variadic};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::rc::Rc;

pub type AppId = u32;
pub type DepotId = u32;

/// A manifest snapshot chosen by `setManifestid`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ManifestOverride {
    /// Manifest GID (Steam's content generation id).
    pub gid: u64,
    /// Size in bytes, when the script gives one.
    pub size: Option<u64>,
}

/// Everything the Lua scripts declared.
#[derive(Debug, Clone, Default)]
pub struct AppRules {
    /// IDs that stand for apps (they go to the library).
    apps: BTreeSet<AppId>,
    /// Explicit depot lists from `setappdepots`.
    app_depots: HashMap<AppId, Vec<DepotId>>,
    /// Depot AES keys (`addappid(depot, t, "64 hex")`), lowercase hex.
    depot_keys: HashMap<DepotId, String>,
    /// PICS access tokens from `addtoken(app, "token")`.
    access_tokens: HashMap<AppId, u64>,
    /// Manifest overrides from `setmanifestid(depot, gid [, size])`.
    manifests: HashMap<DepotId, ManifestOverride>,
    /// `setappticket(app, "hex")`.
    app_tickets: HashMap<AppId, String>,
    /// `seteticket(app, "hex")`.
    etickets: HashMap<AppId, String>,
}

fn is_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn id_of(v: &Value) -> Option<u32> {
    match v {
        Value::Integer(i) if *i >= 0 && *i <= i64::from(u32::MAX) => Some(*i as u32),
        Value::Number(n) if *n >= 0.0 && *n <= f64::from(u32::MAX) => Some(*n as u32),
        _ => None,
    }
}

fn u64_of(v: &Value) -> Option<u64> {
    match v {
        Value::Integer(i) => u64::try_from(*i).ok(),
        Value::Number(n) if *n >= 0.0 => Some(*n as u64),
        Value::String(s) => s.to_str().ok()?.trim().parse().ok(),
        _ => None,
    }
}

impl AppRules {
    pub fn new() -> Self {
        Self::default()
    }

    /// App IDs (not depots) declared so far.
    pub fn apps(&self) -> impl Iterator<Item = AppId> + '_ {
        self.apps.iter().copied()
    }

    pub fn is_app(&self, app: AppId) -> bool {
        self.apps.contains(&app)
    }

    pub fn depot_key(&self, depot: DepotId) -> Option<&str> {
        self.depot_keys.get(&depot).map(String::as_str)
    }

    /// The 32-byte AES key of a depot, decoded from the 64-char hex.
    pub fn depot_key_bytes(&self, depot: DepotId) -> Option<[u8; 32]> {
        let hex = self.depot_key(depot)?;
        if hex.len() != 64 {
            return None;
        }
        let mut out = [0u8; 32];
        for (i, b) in out.iter_mut().enumerate() {
            *b = u8::from_str_radix(hex.get(i * 2..i * 2 + 2)?, 16).ok()?;
        }
        Some(out)
    }

    pub fn access_token(&self, app: AppId) -> Option<u64> {
        self.access_tokens.get(&app).copied()
    }

    pub fn manifest(&self, depot: DepotId) -> Option<ManifestOverride> {
        self.manifests.get(&depot).copied()
    }

    /// Every manifest fixed by `setmanifestid(depot, gid [, size])`, sorted by
    /// depot: `(depot, gid)`.
    pub fn manifest_ids(&self) -> Vec<(DepotId, u64)> {
        let mut out: Vec<(DepotId, u64)> = self.manifests.iter().map(|(depot, m)| (*depot, m.gid)).collect();
        out.sort_unstable();
        out
    }

    pub fn app_depots(&self, app: AppId) -> Option<&[DepotId]> {
        self.app_depots.get(&app).map(Vec::as_slice)
    }

    pub fn app_ticket(&self, app: AppId) -> Option<&str> {
        self.app_tickets.get(&app).map(String::as_str)
    }

    pub fn eticket(&self, app: AppId) -> Option<&str> {
        self.etickets.get(&app).map(String::as_str)
    }

    pub fn is_empty(&self) -> bool {
        self.apps.is_empty() && self.depot_keys.is_empty()
    }

    /// Number of depots with a key (`addappid(depot, t, "<64 hex>")`).
    pub fn depot_count(&self) -> usize {
        self.depot_keys.len()
    }

    /// Every depot these rules mention: keys, manifest overrides and app depots.
    pub fn depot_ids(&self) -> BTreeSet<DepotId> {
        let mut out: BTreeSet<DepotId> = self.depot_keys.keys().copied().collect();
        out.extend(self.manifests.keys().copied());
        for depots in self.app_depots.values() {
            out.extend(depots.iter().copied());
        }
        out
    }

    /// True when at least one key isn't all zeros (all-zero = placeholder for
    /// "this source doesn't have the game").
    pub fn has_real_depot_key(&self) -> bool {
        self.depot_keys.values().any(|k| k.bytes().any(|b| b != b'0'))
    }

    /// Force `app` to be listed as an app (used for the `<appid>.lua` file name).
    pub fn add_app(&mut self, app: AppId) {
        self.apps.insert(app);
    }

    /// Run one Lua script into these rules. Sandboxed: only Lua's safe stdlib.
    pub fn parse(&mut self, source: &str) -> Result<(), String> {
        self.parse_named(None, source)
    }

    /// Like [`parse`](Self::parse), but `app_hint` (from the file name) is
    /// always listed as an app.
    pub fn parse_named(&mut self, app_hint: Option<AppId>, source: &str) -> Result<(), String> {
        let lua = Lua::new_with(StdLib::ALL_SAFE, LuaOptions::default()).map_err(|e| e.to_string())?;
        let g = lua.globals();
        let st: Rc<RefCell<AppRules>> = Rc::new(RefCell::new(AppRules::default()));
        if let Some(app) = app_hint {
            st.borrow_mut().add_app(app);
        }

        // addappid(id [, purchase_time, key]): key (3rd arg, 64 hex) = depot;
        // without a key it is an app (the main app or a DLC).
        {
            let st = st.clone();
            let f = lua
                .create_function(move |_, args: Variadic<Value>| {
                    let id = args.first().and_then(id_of).ok_or_else(|| mlua::Error::external("addappid: missing id"))?;
                    let key = args.get(2).and_then(|v| match v {
                        Value::String(s) => s.to_str().ok().map(|s| s.trim().to_ascii_lowercase()),
                        _ => None,
                    });
                    let mut r = st.borrow_mut();
                    match key.filter(|k| is_hex64(k)) {
                        Some(k) => {
                            r.depot_keys.insert(id, k);
                        }
                        None => {
                            r.apps.insert(id);
                        }
                    }
                    Ok(())
                })
                .map_err(|e| e.to_string())?;
            for name in ["addappid", "AddAppId", "AddAppID", "addAppId"] {
                g.set(name, f.clone()).map_err(|e| e.to_string())?;
            }
        }

        // setappdepots(app, { depot, depot, ... })
        {
            let st = st.clone();
            let f = lua
                .create_function(move |_, (app, list): (Value, Value)| {
                    let app = id_of(&app).ok_or_else(|| mlua::Error::external("setappdepots: bad app id"))?;
                    let mut depots = Vec::new();
                    if let Value::Table(t) = list {
                        for v in t.sequence_values::<Value>() {
                            if let Some(d) = v.ok().as_ref().and_then(id_of) {
                                if d != 0 && !depots.contains(&d) {
                                    depots.push(d);
                                }
                            }
                        }
                    }
                    let mut r = st.borrow_mut();
                    r.apps.insert(app);
                    r.app_depots.insert(app, depots);
                    Ok(())
                })
                .map_err(|e| e.to_string())?;
            for name in ["setappdepots", "setAppDepots", "SetAppDepots"] {
                g.set(name, f.clone()).map_err(|e| e.to_string())?;
            }
        }

        // addtoken(app, "token")
        {
            let st = st.clone();
            let f = lua
                .create_function(move |_, (app, token): (Value, Value)| {
                    let app = id_of(&app).ok_or_else(|| mlua::Error::external("addtoken: bad app id"))?;
                    let token = u64_of(&token).ok_or_else(|| mlua::Error::external("addtoken: bad token"))?;
                    st.borrow_mut().access_tokens.insert(app, token);
                    Ok(())
                })
                .map_err(|e| e.to_string())?;
            for name in ["addtoken", "AddToken", "addToken"] {
                g.set(name, f.clone()).map_err(|e| e.to_string())?;
            }
        }

        // setmanifestid(depot, "gid" [, size])
        {
            let st = st.clone();
            let f = lua
                .create_function(move |_, args: Variadic<Value>| {
                    let depot = args.first().and_then(id_of).ok_or_else(|| mlua::Error::external("setmanifestid: bad depot"))?;
                    let gid = args
                        .get(1)
                        .and_then(u64_of)
                        .ok_or_else(|| mlua::Error::external("setmanifestid: bad gid"))?;
                    let size = args.get(2).and_then(u64_of);
                    st.borrow_mut().manifests.insert(depot, ManifestOverride { gid, size });
                    Ok(())
                })
                .map_err(|e| e.to_string())?;
            for name in ["setmanifestid", "setManifestid", "SetManifestid", "SetManifestId", "setManifestId"] {
                g.set(name, f.clone()).map_err(|e| e.to_string())?;
            }
        }

        // setappticket(app, "hex") / seteticket(app, "hex")
        for (names, is_eticket) in [(vec!["setappticket", "setAppTicket", "setAppticket"], false), (vec!["seteticket", "setETicket", "setEticket"], true)] {
            let st = st.clone();
            let f = lua
                .create_function(move |_, (app, hex): (Value, Value)| {
                    let app = id_of(&app).ok_or_else(|| mlua::Error::external("bad app id"))?;
                    let hex = match &hex {
                        Value::String(s) => s.to_str().ok().map(|s| s.trim().to_string()),
                        _ => None,
                    };
                    if let Some(hex) = hex {
                        let mut r = st.borrow_mut();
                        if is_eticket {
                            r.etickets.insert(app, hex);
                        } else {
                            r.app_tickets.insert(app, hex);
                        }
                    }
                    Ok(())
                })
                .map_err(|e| e.to_string())?;
            for name in names {
                g.set(name, f.clone()).map_err(|e| e.to_string())?;
            }
        }

        // Accepted and ignored for now (no ticket/stat/legacy-key support yet).
        for name in ["setstat", "setStat", "setlegacycdkey", "setLegacyCdKey", "forcedenuvo"] {
            let noop = lua.create_function(|_, _: Variadic<Value>| Ok(())).map_err(|e| e.to_string())?;
            g.set(name, noop).map_err(|e| e.to_string())?;
        }

        lua.load(source).exec().map_err(|e| e.to_string())?;

        let parsed = st.borrow().clone();
        self.apps.extend(parsed.apps);
        for (k, v) in parsed.app_depots {
            self.app_depots.insert(k, v);
        }
        for (k, v) in parsed.depot_keys {
            self.depot_keys.insert(k, v);
        }
        for (k, v) in parsed.access_tokens {
            self.access_tokens.insert(k, v);
        }
        for (k, v) in parsed.manifests {
            self.manifests.insert(k, v);
        }
        for (k, v) in parsed.app_tickets {
            self.app_tickets.insert(k, v);
        }
        for (k, v) in parsed.etickets {
            self.etickets.insert(k, v);
        }
        Ok(())
    }
}

/// Result of loading a directory of `.lua` files.
#[derive(Debug, Default, Clone)]
pub struct LoadReport {
    /// Files parsed.
    pub files: usize,
    /// Per-file error messages (the other files still load).
    pub errors: Vec<String>,
}

/// App id from a Lua file name: `1091500.lua`, `stt_1091500.lua`.
pub fn app_from_file_name(name: &str) -> Option<AppId> {
    let stem = Path::new(name).file_stem()?.to_str()?;
    let digits = stem.strip_prefix("stt_").unwrap_or(stem);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

impl AppRules {
    /// Parse every `.lua` file in `dir` (non-recursive). Errors are collected
    /// per file; the remaining files still load.
    pub fn load_dir(&mut self, dir: &Path) -> LoadReport {
        let mut report = LoadReport::default();
        let Ok(entries) = std::fs::read_dir(dir) else {
            return report;
        };
        let mut paths: Vec<_> = entries.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lua"))).collect();
        paths.sort();
        for path in paths {
            let Some(source) = std::fs::read_to_string(&path).ok() else {
                report.errors.push(format!("{}: could not read", path.display()));
                continue;
            };
            let hint = path.file_name().and_then(|n| n.to_str()).and_then(app_from_file_name);
            match self.parse_named(hint, &source) {
                Ok(()) => report.files += 1,
                Err(e) => report.errors.push(format!("{}: {e}", path.display())),
            }
        }
        report
    }
}

/// Read a manifest placed on disk: `<dir>/<depot>_<gid>.manifest` or
/// `<dir>/manifests/<depot>_<gid>.manifest`.
pub fn find_manifest(dir: &Path, depot: DepotId, gid: u64) -> Option<Vec<u8>> {
    let name = format!("{depot}_{gid}.manifest");
    for candidate in [dir.join(&name), dir.join("manifests").join(&name)] {
        if let Ok(bytes) = std::fs::read(&candidate) {
            if !bytes.is_empty() {
                return Some(bytes);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn lists_pinned_manifests() {
        let mut r = AppRules::new();
        r.parse("setmanifestid(1091501, \"987654321012345678\") setManifestId(1091502, 42)").unwrap();
        assert_eq!(r.manifest_ids(), vec![(1091501, 987654321012345678u64), (1091502, 42)]);
    }

    #[test]
    fn parses_the_usual_dsl() {
        let src = format!(
            r#"
            addappid(1091500)
            addappid(1091501, 1, "{KEY}")
            addappid(1091502, 1, "{KEY}")
            addtoken(1091500, "5550123")
            setManifestid(1091501, "987654321012345678", 123456)
            setManifestId(1091502, 42)
            setappdepots(1091500, {{1091501, 1091502}})
            "#
        );
        let mut r = AppRules::new();
        r.parse(&src).unwrap();
        assert!(r.is_app(1091500));
        assert!(!r.is_app(1091501));
        assert_eq!(r.depot_key(1091501), Some(KEY));
        assert_eq!(r.depot_key_bytes(1091501).unwrap()[0], 0x01);
        assert_eq!(r.access_token(1091500), Some(5550123));
        assert_eq!(r.manifest(1091501), Some(ManifestOverride { gid: 987654321012345678, size: Some(123456) }));
        assert_eq!(r.manifest(1091502), Some(ManifestOverride { gid: 42, size: None }));
        assert_eq!(r.app_depots(1091500), Some(&[1091501u32, 1091502][..]));
    }

    #[test]
    fn file_name_names_the_app() {
        let mut r = AppRules::new();
        r.parse_named(app_from_file_name("stt_570.lua"), &format!("addappid(571, 1, \"{KEY}\")")).unwrap();
        assert!(r.is_app(570));
        assert!(!r.is_app(571));
        assert_eq!(r.depot_key(571), Some(KEY));
        r.parse_named(Some(10), "addappid(10)").unwrap();
        assert!(r.is_app(10));
    }

    #[test]
    fn bad_script_does_not_wipe_previous_rules() {
        let mut r = AppRules::new();
        r.add_app(1);
        assert!(r.parse("this is not lua ((").is_err());
        assert!(r.is_app(1));
    }

    #[test]
    fn manifest_files_are_found_in_both_places() {
        let dir = std::env::temp_dir().join(format!("lua-rules-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("manifests")).unwrap();
        std::fs::write(dir.join("571_42.manifest"), b"abc").unwrap();
        std::fs::write(dir.join("manifests").join("571_43.manifest"), b"def").unwrap();
        assert_eq!(find_manifest(&dir, 571, 42).unwrap(), b"abc");
        assert_eq!(find_manifest(&dir, 571, 43).unwrap(), b"def");
        assert!(find_manifest(&dir, 571, 44).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
