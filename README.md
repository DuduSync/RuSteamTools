<p align="center">
  <img src="docs/media/en/banner.png" alt="RuSteamTools" width="100%">
</p>

<p align="center">
  <a href="#download"><b>Download</b></a> |
  <a href="#luatools"><b>LuaTools</b></a> |
  <a href="#screenshots"><b>Screenshots</b></a> |
  <a href="#build-from-source"><b>Build</b></a> |
  <a href="docs/parity.md"><b>Parity</b></a>
</p>

<p align="center">
  <a href="https://github.com/DuduSync/RuSteamTools/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/DuduSync/RuSteamTools?style=flat-square&color=4F8CFF"></a>
  <a href="https://github.com/DuduSync/RuSteamTools/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/DuduSync/RuSteamTools/ci.yml?branch=main&style=flat-square&label=CI"></a>
  <img alt="Platform" src="https://img.shields.io/badge/Windows%2010%2F11%20(64--bit)-4F8CFF?style=flat-square">
  <img alt="License: GPL-3.0-or-later" src="https://img.shields.io/badge/license-GPL--3.0--or--later-2FB36B?style=flat-square">
</p>

# RuSteamTools

A native Steam desktop client written in Rust with [egui](https://github.com/emilk/egui), forked from [SteamInRust](https://github.com/madonchik123/SteamInRust), with the **LuaTools** pipeline built in: add games you don't own to your library from any store page, then install and play them like any other game.

No Chromium, no `steamwebhelper.exe` swarm: one GPU-rendered process that talks directly to Steam's servers.

This is my personal fork. If you want the original client without the LuaTools part, get it from [madonchik123/SteamInRust](https://github.com/madonchik123/SteamInRust).

## What is different from SteamInRust

- **"Add via Lua" button on every store page**: any game that is not in your library gets the button next to its price. One click fetches the LuaTools package for it and adds the game (plus its DLCs) to your library.
- **LuaTools manager (Settings, LuaTools)**: lists every game added via Lua, with **Repair** (fetch the package again, e.g. to update manifests and depot keys) and **Remove** (delete the `.lua` and its manifests, drop the game from the library).
- **Lua script parser** (`crates/lua-rules`): a sandboxed Lua 5.4 parser for `addappid`, `setmanifestid`, `addtoken`, `setappdepots`, `setappticket`, `seteticket` and friends.
- **Package sources**: ManiLuaHub (no key needed), Hubcap (free API key, more manifests), ManifestHub, Steamtools.games and Ryuu. The Hubcap key lives in `keys.json` inside your Lua folder (never committed).
- **Manifest request codes from public providers**: when Steam refuses a manifest for a game you don't own, the code is asked from 20770407, ManifestDeX, wudrm, SteamRun and OpenSteamTool, in that order.
- **Depot keys from the Lua script**: when Steam denies a depot key, the 32 byte AES key written in the `.lua` is used instead, and manifests already on disk are used when the CDN answers 401.
- **Everything else from SteamInRust**: Store, Library, Downloads, Cloud saves, Friends & Chat, Groups, Inventory, Market, Community, Profiles, Screenshots, Broadcasts, Support, the Shift+Tab overlay, Big Picture, idle farming, plugins and themes.

## LuaTools

Games added via Lua appear in the library, install through the normal download flow and start through RuSteamTools' own `steamclient` (games **without** anti-cheat; titles with VAC, EAC or BattlEye still go through the official Steam client and won't run with a Lua license).

How it works under the hood:

1. `addappid(app)` declares the app, `addappid(depot, 1, "<64 hex>")` a depot with its AES key, `addtoken(app, "token")` the PICS access token, `setmanifestid(depot, "gid", size)` pins a manifest.
2. The package is fetched from the sources above, saved as `config\lua\<appid>.lua` plus `config\lua\<depot>_<gid>.manifest`, and merged into the library.
3. Installing uses the depot keys from the Lua and, when the CDN refuses a manifest, a manifest request code from the public providers or the `.manifest` file on disk.

Files live in `%APPDATA%\RuSteamTools\RuSteamTools\config\lua\`:

| File | Purpose |
| --- | --- |
| `<appid>.lua` (or `stt_<appid>.lua`) | the LuaTools script for a game |
| `<depot>_<gid>.manifest` | manifest files for the depots (optional when a provider gives the request code) |
| `keys.json` | source API keys, e.g. `{"moapikey":"<hubcap key>"}` |

You can also drop a `.lua` file (and its manifests) there by hand and restart the client.

What Lua games can't do:

- **Anti-cheat** (VAC, EAC, BattlEye, Vanguard): no.
- **Denuvo / tickets and Steam DRM**: not handled in this version.
- Online play only through community fixes (online-fix style), when they work.

## Download

Binaries come from [GitHub Releases](https://github.com/DuduSync/RuSteamTools/releases/latest):

| File | Platform |
| --- | --- |
| `RuSteamTools-Setup-<version>.exe` | **Windows 10/11 (64-bit)**, user-level installer with auto-updates |
| `RuSteamTools-<version>-portable.zip` | **Windows 10/11 (64-bit)**, portable archive (no auto-update) |
| `SHA256SUMS.txt` | SHA-256 checksums |

> The binaries are unsigned. On Windows SmartScreen, click **More info**, then **Run anyway**.

The installed copy updates itself: **RuSteamTools menu, Check for updates** looks at this repository's latest release, downloads `RuSteamTools-Setup-<version>.exe`, checks it against `SHA256SUMS.txt` and installs it on the next start. Debug builds and the portable zip are never replaced.

Linux is **not supported yet**: SteamInRust is Windows plus macOS only. A Linux port (AppImage, overlay, Steam host) is planned by taking [Aurora](https://github.com/mollie2999/Aurora) as reference. macOS builds from upstream are no longer shipped here.

## Screenshots

<table>
  <tr>
    <td width="50%">
      <img src="docs/media/en/library.png" alt="Library">
      <p align="center"><sub><b>Library</b>: recent games, collections, dynamic filters</sub></p>
    </td>
    <td width="50%">
      <img src="docs/media/en/store.png" alt="Store">
      <p align="center"><sub><b>Store</b>: with the Add via Lua button on game pages</sub></p>
    </td>
  </tr>
</table>

<sub>From the upstream SteamInRust capture set (default theme, based on <a href="https://www.figma.com/community/file/1302616100790619521/steam-redesign">Steam Redesign</a> by Juxtopposed).</sub>

## Build from Source

Windows (the only supported platform right now). Requires:

- Rust stable with the GNU toolchain: `rustup toolchain install stable-x86_64-pc-windows-gnu stable-x86_64-pc-windows-gnu --profile minimal` (the repo's `rust-toolchain.toml` picks it)
- MSYS2 MinGW64: `gcc`, `binutils`, `cmake`, `ninja` (`voice` builds Opus with CMake)
- MSYS2 MinGW32: `gcc`, `binutils`, for the 32-bit `steamclient32.dll`

```powershell
$env:RUSTUP_TOOLCHAIN = "stable-x86_64-pc-windows-gnu"
$env:PATH = "C:\Users\<you>\.cargo\bin;C:\msys64\mingw64\bin;C:\msys64\mingw32\bin;" + $env:PATH

cargo build -p rusteamtools            # debug app (target\debug\rusteamtools.exe)

# 32-bit steamclient for 32-bit games (Celeste and friends)
$env:SIR_MINGW32 = "C:\msys64\mingw32\bin"
cargo xtask steamclient32

# Release package: installer, portable zip, SHA256SUMS.txt
cargo xtask package
```

Tests:

```powershell
cargo test -p lua-rules
cargo test -p i18n
cargo test -p rusteamtools
```

Useful CLI helpers while developing:

```powershell
cargo run -p client --example lua_add -- 504230    # fetch + save a game's Lua package from the sources
```

### Environment variables

| Variable | What it does |
| --- | --- |
| `RU_STEAM_LUA_DIR` | Overrides the Lua folder (default `<config>\lua`) |
| `RU_STEAM_LUA_KEY_MOAPIKEY` | Hubcap API key, instead of `keys.json` |
| `STEAMINRUST_PROXY` | HTTP proxy for the Steam connection |
| `STEAMINRUST_LOG_FILE` | Log file path |

## Credits

- [SteamInRust](https://github.com/madonchik123/SteamInRust) by madonchik123: the client this fork is based on.
- [SteamTools](https://github.com/SteamToolsProject/SteamTools) and [OpenSteamTool](https://github.com/OpenSteam001/OpenSteamTool): the Lua DSL, depot/manifest flow and the public manifest request code providers.
- [GameNative-LuaTools](https://github.com/DuduSync/GameNative-LuaTools): the LuaTools pipeline in Kotlin/Rust that this port follows.
- ManiLuaHub, Hubcap and the other community manifest sources.

## License

GPL-3.0-or-later: see [LICENSE](LICENSE). Versions from upstream released before the relicensing remain under the MIT License ([LICENSE-MIT-HISTORICAL](LICENSE-MIT-HISTORICAL)). RuSteamTools is an unofficial open-source project and is not affiliated with, endorsed, or sponsored by Valve Corporation. Steam is a trademark of Valve Corporation.
