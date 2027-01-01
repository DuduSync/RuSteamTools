<p align="center">
  <img src="docs/media/en/banner.png" alt="RuSteamTools" width="100%">
</p>

<p align="center">
  <a href="#download"><b>Download</b></a> |
  <a href="#luatools"><b>LuaTools</b></a> |
  <a href="#screenshots"><b>Screenshots</b></a> |
  <a href="#performance"><b>Benchmarks</b></a> |
  <a href="#build-from-source"><b>Build</b></a> |
  <a href="docs/parity.md"><b>Parity</b></a>
</p>

<p align="center">
  <a href="https://github.com/DuduSync/RuSteamTools/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/DuduSync/RuSteamTools?style=flat-square&color=4F8CFF"></a>
  <a href="https://github.com/DuduSync/RuSteamTools/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/DuduSync/RuSteamTools/ci.yml?branch=main&style=flat-square&label=CI"></a>
  <img alt="Platform" src="https://img.shields.io/badge/Windows%2010%2F11%20(64--bit)-4F8CFF?style=flat-square">
  <img alt="License: GPL-3.0-or-later" src="https://img.shields.io/badge/license-GPL--3.0--or--later-2FB36B?style=flat-square">
</p>

<p align="center">
  <img src="docs/media/en/store.png" alt="RuSteamTools store page with the Add via Lua button" width="100%">
</p>

# RuSteamTools

A native, unofficial Steam desktop client written in Rust with [egui](https://github.com/emilk/egui), forked from [SteamInRust](https://github.com/madonchik123/SteamInRust) and with the **LuaTools** pipeline built in: add games you don't own to your library from any store page, then install and play them like any other game.

No Chromium, no `steamwebhelper.exe` swarm: one GPU-rendered process that talks directly to Steam's servers.

This is my personal fork. If you want the original client without the LuaTools part, get it from [madonchik123/SteamInRust](https://github.com/madonchik123/SteamInRust).

## What's in the box

- **Single process, low footprint**: ~104 MB idle private memory vs ~1 GB for Steam, ~2.5 s cold start.
- **Full desktop client**: Store, Library, Downloads, Cloud saves, Friends & Chat, Groups, Inventory, Market, Community, Profiles, Screenshots, Broadcasts, and Support.
- **LuaTools built in**: an **Add via Lua** button on every store page, the **Settings > LuaTools** manager (Repair and Remove), a sandboxed Lua script parser, community manifest sources, public manifest request code providers and depot keys from the Lua script. Details in [LuaTools](#luatools).
- **Native Shift+Tab overlay**: drawn directly inside D3D11/D3D12 games on Windows; floating window overlay on other renderers.
- **Big Picture mode**: controller-driven TV UI with right-stick and drag scrolling, Guide/Xbox mouse chords, power menu, and screensaver.
- **Idle farming**: accumulate playtime on multiple games without launching them, with stop-after timers and pause-on-launch.
- **Anti-cheat safe**: games using VAC, EAC, or BattlEye launch through the official Steam client. Lua-added games with anti-cheat don't run this way.
- **Extensible**: custom themes ([docs/themes.md](docs/themes.md)) and sandboxed Rhai plugins ([docs/plugin-api.md](docs/plugin-api.md)).
- **Built-in bug reports**: error toasts, failed launches, and crashes capture scrubbed logs (`steamclient.log` included) for one-click GitHub issue drafts.
- **7 languages**: English, Russian, Simplified Chinese, Spanish, Brazilian Portuguese, German, and French.

---

## LuaTools

Any game page in the Store that isn't in your library gets the **Add via Lua** button next to its price. One click fetches the game's LuaTools package (the `.lua` script plus its `.manifest` files) and adds the app, its DLCs and shared depots to your library. From there it installs through the normal download flow and starts through RuSteamTools' own `steamclient`.

**Settings > LuaTools** (also in the avatar menu, below Settings) lists every game added via Lua with its depot and manifest counts, and two actions:

- **Repair**: fetches the package again from the sources and merges it back into the library.
- **Remove**: deletes the game's `.lua` and manifest files and drops it from the library. Installed files on disk stay where they are.

How the pipeline works:

1. `addappid(app)` declares the app, `addappid(depot, 1, "<64 hex>")` a depot with its AES key, `addtoken(app, "token")` the PICS access token, `setmanifestid(depot, "gid", size)` pins a manifest.
2. The package is fetched from the sources below, saved as `config\lua\<appid>.lua` plus `config\lua\<depot>_<gid>.manifest`, and merged into the library.
3. Installing uses the depot keys from the Lua. When the CDN refuses a manifest (the account doesn't own the app), a manifest request code is asked from the public providers, or the `.manifest` file already on disk is used.

Package sources, in order:

| Source | Key | Notes |
| --- | --- | --- |
| ManiLuaHub | none | lua + keys; usually no `.manifest` blobs |
| Hubcap | `moapikey` | lua + keys + `.manifest` files (free key, 25 per day) |
| ManifestHub | `mhkey` | lua + `.manifest` files |
| Steamtools.games | none | usually no `.manifest` blobs |
| Ryuu | `moapikey` | lua + keys + `.manifest` files |

Manifest request code providers, in order: 20770407, ManifestDeX, wudrm, SteamRun, OpenSteamTool.

Files live in `%APPDATA%\RuSteamTools\RuSteamTools\config\lua\`:

| File | Purpose |
| --- | --- |
| `<appid>.lua` (or `stt_<appid>.lua`) | the LuaTools script for a game |
| `<depot>_<gid>.manifest` | manifest files for the depots (optional when a provider gives the request code) |
| `keys.json` | source API keys, e.g. `{"moapikey":"<hubcap key>"}` |

You can also drop a `.lua` file (and its manifests) there by hand and restart the client.

What Lua games can't do:

- **Anti-cheat** (VAC, EAC, BattlEye, Vanguard): no. Titles with anti-cheat only run with a real license through the official Steam client.
- **Denuvo, tickets and Steam DRM**: not handled in this version.
- Online play only through community fixes (online-fix style), when they work.

---

## Download

Grab binaries from [GitHub Releases](https://github.com/DuduSync/RuSteamTools/releases/latest):

| File | Platform |
| --- | --- |
| `RuSteamTools-Setup-<version>.exe` | **Windows 10/11 (64-bit)**: user-level installer with auto-updates |
| `RuSteamTools-<version>-portable.zip` | **Windows 10/11 (64-bit)**: portable archive (no auto-update) |
| `SHA256SUMS.txt` | SHA-256 checksums for verification |

> **Unsigned binaries:** on Windows SmartScreen, click **More info**, then **Run anyway**.

Auto-updates work on the installed copy only: **RuSteamTools menu, Check for updates** reads this repository's latest release, downloads `RuSteamTools-Setup-<version>.exe`, checks it against `SHA256SUMS.txt` and installs it on the next start. Debug builds and the portable zip are never replaced.

**Linux is not supported yet** (upstream SteamInRust is Windows and macOS only). A port is planned with [Aurora](https://github.com/mollie2999/Aurora) as reference. macOS builds from upstream are not shipped here.

---

## Library and download settings

- In **Settings > Storage**, choose a library folder and sort installed games by size or last played. Select games to see their combined size. **Move selected** opens the move dialog, where you can review the destination and available space before moving any files.
- On a friend's **Games** page, combine **Games in common** and **Installed here** to see which shared games are on this computer. **Online co-op** and **Multiplayer** use the game details already in your library. Private game lists stay hidden.
- In **Downloads**, select the gear icon and set a **Temporary speed limit** in KB/s. Choose 15 minutes, 30 minutes, or 1 hour. The saved limit resumes when the timer ends, when you select **Restore now**, or when you restart the client.
- Search **Settings** for a control by name. For example, enter `FPS`, `cache`, or `bandwidth` and select a result to go directly to it.

---

## Screenshots

<table>
  <tr>
    <td width="50%">
      <img src="docs/media/en/library.png" alt="Library">
      <p align="center"><sub><b>Library</b>: recent games, collections, dynamic filters</sub></p>
    </td>
    <td width="50%">
      <img src="docs/media/en/community.png" alt="Community">
      <p align="center"><sub><b>Community</b>: activity feed, screenshots, reviews</sub></p>
    </td>
  </tr>
  <tr>
    <td width="50%">
      <img src="docs/media/en/profile.png" alt="Profiles">
      <p align="center"><sub><b>Profiles</b>: animated backgrounds, badges, showcases</sub></p>
    </td>
    <td width="50%">
      <img src="docs/media/en/inventory.png" alt="Inventory">
      <p align="center"><sub><b>Inventory</b>: live Market prices and order history</sub></p>
    </td>
  </tr>
  <tr>
    <td width="50%">
      <img src="docs/media/en/startup-race.gif" alt="Start-up race">
      <p align="center"><sub><b>Start-up</b>: RuSteamTools vs Steam side by side</sub></p>
    </td>
    <td width="50%">
      <img src="docs/media/en/bigpicture.gif" alt="Big Picture">
      <p align="center"><sub><b>Big Picture</b>: controller-first TV interface</sub></p>
    </td>
  </tr>
</table>

<sub>Captured from the upstream SteamInRust with <code>--demo</code> sample data in the default theme (based on <a href="https://www.figma.com/community/file/1302616100790619521/steam-redesign">Steam Redesign</a> by Juxtopposed).</sub>

---

## Performance

Measured upstream on Ryzen 5 5600, 16 GB RAM, Windows 11 (median of 3 runs, both clients opening on the library):

| Metric | Steam | RuSteamTools | Delta |
| --- | ---: | ---: | ---: |
| Cold start to first window | 6.3 s | **2.5 s** | **2.5x faster** |
| Cold start to main window | 11.4 s | **2.4 s** | **4.8x faster** |
| Cold start to library drawn | 19.1 s | **9.6 s** | **2x faster** |
| Idle memory (private bytes) | 1,016 MB | **104 MB** | **9.8x less** |
| Idle CPU | 7.7 % | **0.08 to 0.31 %** | **25x to 96x less** |
| Processes | 8 | **1** | **7 fewer** |
| Binary size | 1,084 MB | **42.3 MB** | **25x smaller** |
| Open Store | 1.84 s | **0.81 s** | **2.3x faster** |
| Open game page | 0.75 s | **0.03 s** | **25x faster** |
| Open Friends & Chat | 1.21 s | **0.05 s** | **24x faster** |

Full methodology, warm starts, and version history: [docs/benchmarks.md](docs/benchmarks.md).

---

## Safety & Privacy

- Credentials are stored in the **Windows Credential Manager**.
- Connects directly to Steam's official servers, no third-party backend or telemetry.
- Bug reports stay local until you review and click **Open GitHub issue**; SteamIDs, tokens, and home paths are scrubbed automatically.
- Anti-cheat games (VAC, EAC, BattlEye) always launch through the official Steam client.

---

## Build from Source

Windows (the only supported platform right now). Requires:

- Rust stable with the GNU toolchain (`rust-toolchain.toml` picks `stable-x86_64-pc-windows-gnu`)
- MSYS2 MinGW64: `gcc`, `binutils`, `cmake`, `ninja` (`voice` builds Opus with CMake)
- MSYS2 MinGW32: `gcc`, `binutils`, for the 32-bit `steamclient32.dll`

```powershell
$env:RUSTUP_TOOLCHAIN = "stable-x86_64-pc-windows-gnu"
$env:PATH = "C:\Users\<you>\.cargo\bin;C:\msys64\mingw64\bin;C:\msys64\mingw32\bin;" + $env:PATH

# Debug app (target\debug\rusteamtools.exe)
cargo build -p rusteamtools

# 32-bit steamclient for 32-bit games
$env:SIR_MINGW32 = "C:\msys64\mingw32\bin"
cargo xtask steamclient32

# Release package: installer, portable zip, SHA256SUMS.txt (target\package\dist)
cargo xtask package
```

Tests:

```powershell
cargo test -p lua-rules
cargo test -p i18n
cargo test -p rusteamtools
```

Useful CLI helper while developing:

```powershell
# Fetch and save a game's Lua package from the sources (e.g. Celeste)
cargo run -p client --example lua_add -- 504230
```

### Environment variables

| Variable | What it does |
| --- | --- |
| `RU_STEAM_LUA_DIR` | Overrides the Lua folder (default `<config>\lua`) |
| `RU_STEAM_LUA_KEY_MOAPIKEY` | Hubcap API key, instead of `keys.json` |
| `STEAMINRUST_PROXY` | HTTP proxy for the Steam connection (`http://host:port`) |
| `STEAMINRUST_LOG_FILE` | Log file path |

---

## Documentation

| Doc | Contents |
| --- | --- |
| [docs/parity.md](docs/parity.md) | Area-by-area feature coverage vs official Steam |
| [docs/steam-compatibility.md](docs/steam-compatibility.md) | `steamclient` DLL, anti-cheat handling, macOS Steam Play |
| [docs/benchmarks.md](docs/benchmarks.md) | Benchmark methodology, ranges, and history |
| [docs/plugin-api.md](docs/plugin-api.md) | Rhai plugin authoring guide |
| [docs/themes.md](docs/themes.md) | Custom theme format and tokens |
| [CHANGELOG.md](CHANGELOG.md) | Release history |

---

## Credits

- [SteamInRust](https://github.com/madonchik123/SteamInRust) by madonchik123: the client this fork is based on.
- [SteamTools](https://github.com/SteamToolsProject/SteamTools) and [OpenSteamTool](https://github.com/OpenSteam001/OpenSteamTool): the Lua DSL, the depot/manifest flow and the public manifest request code providers.
- [GameNative-LuaTools](https://github.com/DuduSync/GameNative-LuaTools): the LuaTools pipeline in Kotlin/Rust that this port follows.
- ManiLuaHub, Hubcap and the other community manifest sources.

## License

GPL-3.0-or-later: see [LICENSE](LICENSE). Versions from upstream released before the relicensing remain under the MIT License ([LICENSE-MIT-HISTORICAL](LICENSE-MIT-HISTORICAL)). RuSteamTools is an unofficial open-source project and is not affiliated with, endorsed, or sponsored by Valve Corporation. Steam is a trademark of Valve Corporation.
