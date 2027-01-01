//! Adds a game from the LuaTools sources into the RuSteamTools Lua folder.
//!
//! ```text
//! cargo run -p client --example lua_add -- 504230
//! ```
//!
//! Fetches `<appid>.lua` + `<depot>_<gid>.manifest` from the first source that
//! has them (ManiLuaHub, Hubcap with a key...) and saves them under
//! `%APPDATA%/RuSteamTools/RuSteamTools/config/lua/`.

#[tokio::main]
async fn main() {
    let id: u32 = match std::env::args().nth(1).and_then(|a| a.trim().parse().ok()) {
        Some(id) if id > 0 => id,
        _ => {
            eprintln!("uso: cargo run -p client --example lua_add -- <appid>");
            std::process::exit(2);
        }
    };
    match client::lua::fetch_and_save(id).await {
        Ok(r) => println!(
            "ok: {id} -> {} depot(s), {} manifest(s), token={} (source: {})",
            r.depots, r.manifests, r.has_token, r.source
        ),
        Err(e) => {
            eprintln!("erro: {e}");
            std::process::exit(1);
        }
    }
}
