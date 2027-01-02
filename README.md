<p align="center">
  <img src="docs/media/en/banner.png" alt="RuSteamTools" width="100%">
</p>

<p align="center">
  <a href="#download"><b>Download</b></a> |
  <a href="#luatools"><b>LuaTools</b></a> |
  <a href="#capturas-de-tela"><b>Capturas de tela</b></a> |
  <a href="#desempenho"><b>Benchmarks</b></a> |
  <a href="#compilar-do-codigo-fonte"><b>Build</b></a> |
  <a href="docs/parity.md"><b>Paridade</b></a> |
  <a href="#english"><b>English</b></a>
</p>

<p align="center">
  <a href="https://github.com/DuduSync/RuSteamTools/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/DuduSync/RuSteamTools?style=flat-square&color=4F8CFF"></a>
  <a href="https://github.com/DuduSync/RuSteamTools/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/DuduSync/RuSteamTools/ci.yml?branch=main&style=flat-square&label=CI"></a>
  <img alt="Platform" src="https://img.shields.io/badge/Windows%2010%2F11%20(64--bit)-4F8CFF?style=flat-square">
  <img alt="License: GPL-3.0-or-later" src="https://img.shields.io/badge/license-GPL--3.0--or--later-2FB36B?style=flat-square">
</p>

<p align="center">
  <img alt="Downloads" src="https://img.shields.io/github/downloads/DuduSync/RuSteamTools/total?style=flat-square&label=downloads&color=2FB36B">
  <img alt="Latest release downloads" src="https://img.shields.io/github/downloads/DuduSync/RuSteamTools/latest/total?style=flat-square&label=latest%20downloads&color=2FB36B">
  <img alt="Views" src="https://visitor-badge.laobi.icu/badge?page_id=DuduSync.RuSteamTools&left_color=4F8CFF&right_color=2FB36B">
  <img alt="Stars" src="https://img.shields.io/github/stars/DuduSync/RuSteamTools?style=flat-square&color=4F8CFF">
  <img alt="Forks" src="https://img.shields.io/github/forks/DuduSync/RuSteamTools?style=flat-square&color=4F8CFF">
</p>
<p align="center">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-000000?style=flat-square&logo=rust&logoColor=white">
  <img alt="Steam" src="https://img.shields.io/badge/Steam-1B2838?style=flat-square&logo=steam&logoColor=white">
  <img alt="LuaTools" src="https://img.shields.io/badge/LuaTools-2FB36B?style=flat-square">
  <img alt="egui" src="https://img.shields.io/badge/egui-4F8CFF?style=flat-square">
  <img alt="Windows" src="https://img.shields.io/badge/Windows-0078D6?style=flat-square&logo=windows&logoColor=white">
  <img alt="GPL-3.0-or-later" src="https://img.shields.io/badge/license-GPL--3.0--or--later-2FB36B?style=flat-square">
</p>

<p align="center">
  <img src="docs/media/pt/store.png" alt="Pagina de loja do RuSteamTools com o botao Adicionar via Lua" width="100%">
</p>

# RuSteamTools

Um cliente desktop da Steam nativo e nao oficial, escrito em Rust com [egui](https://github.com/emilk/egui) e fork do [SteamInRust](https://github.com/madonchik123/SteamInRust), com o pipeline **LuaTools** embutido: adicione jogos que voce nao possui a sua biblioteca direto de qualquer pagina da loja e instale e jogue como qualquer outro jogo.

Sem Chromium, sem enxame de `steamwebhelper.exe`: um processo renderizado na GPU que fala direto com os servidores da Steam.

Este e meu fork pessoal. Quer o cliente original, sem a parte do LuaTools? Pegue em [madonchik123/SteamInRust](https://github.com/madonchik123/SteamInRust).

## O que tem aqui

- **Um processo, leve**: ~104 MB de memoria parado contra ~1 GB do Steam, ~2,5 s para abrir.
- **Cliente desktop completo**: Loja, Biblioteca, Downloads, saves na nuvem, Amigos e chat, Grupos, Inventario, Mercado, Comunidade, Perfis, Capturas de tela, Transmissoes e Suporte.
- **Home da Loja com scroll infinito**: no layout estilo Steam, a home da Loja continua carregando prateleiras (Mais vendidos, Ofertas, Lancamentos, generos e mais) conforme voce rola, cada uma com "Ver mais" para a busca completa; Mais vendidos, Ofertas, Lancamentos e Em breve abrem a lista completa de produtos com filtros.
- **LuaTools embutido**: botao **Adicionar via Lua** em toda pagina da loja, o gerenciador em **Configuracoes > LuaTools** (Reparar e Remover), parser de Lua em sandbox, fontes de pacotes da comunidade, provedores publicos de manifest request code e chaves de depot tiradas do Lua. Detalhes em [LuaTools](#luatools).
- **Overlay Shift+Tab nativo**: desenhado dentro de jogos D3D11/D3D12 no Windows; janela flutuante nos outros renderers.
- **Modo Big Picture**: interface de TV para controle, com rolagem no analogico direito e arrastao, atalhos do Guide/Xbox, menu de energia e protetor de tela.
- **Farm de horas**: acumule horas em varios jogos sem abrir, com limite e pausa ao abrir um jogo.
- **Amigo do anti-cheat**: jogos com VAC, EAC ou BattlEye abrem pelo Steam oficial. Jogos adicionados via Lua com anti-cheat nao rodam assim.
- **Extensivel**: temas em [docs/themes.md](docs/themes.md) e plugins Rhai em [docs/plugin-api.md](docs/plugin-api.md).
- **Relatos de bug embutidos**: toasts de erro, falhas ao abrir e crashes guardam logs limpos (`steamclient.log` incluso) para rascunho de issue no GitHub em um clique.
- **8 idiomas**: ingles, russo, chines simplificado, espanhol, portugues do Brasil, alemao, frances e turco.

---

## LuaTools

Qualquer pagina de jogo na Loja que nao esteja na sua biblioteca ganha o botao **Adicionar via Lua** ao lado do preco. Um clique baixa o pacote LuaTools do jogo (o script `.lua` e os `.manifest`) e adiciona o app, seus DLCs e shared depots a sua biblioteca. Daí ele instala pelo fluxo normal de download e abre pelo `steamclient` do proprio RuSteamTools.

**Configuracoes > LuaTools** (tambem no menu do avatar, abaixo de Configuracoes) lista cada jogo adicionado via Lua com as contagens de depots e manifests, e duas acoes:

- **Reparar**: baixa o pacote de novo das fontes, mostra o que mudou (lua, manifests novos/atualizados) e faz merge de volta na biblioteca; se os arquivos novos nao carregarem, restaura os antigos (backup em `lua\.backup\<appid>`). Em **Fontes** da mesma tela da pra ver o estado de cada fonte/provedor e testar todas.
- **Remover**: apaga o `.lua` e os manifests do jogo e tira ele da biblioteca. Os arquivos instalados no disco ficam onde estao.

Como o pipeline funciona:

1. `addappid(app)` declara o app; `addappid(depot, 1, "<64 hex>")` um depot com a chave AES; `addtoken(app, "token")` o access token do PICS; `setmanifestid(depot, "gid", size)` fixa um manifest.
2. O pacote e baixado das fontes abaixo, salvo em `config\lua\<appid>.lua` mais `config\lua\<depot>_<gid>.manifest`, e faz merge na biblioteca.
3. A instalacao usa as chaves de depot do Lua. Quando o CDN recusa um manifest (a conta nao possui o app), um manifest request code e pedido aos provedores publicos, ou o `.manifest` que ja esta em disco e usado.

Fontes de pacote, em ordem:

| Fonte | Chave | Observacoes |
| --- | --- | --- |
| ManiLuaHub | nenhuma | lua + chaves; normalmente sem `.manifest` |
| Hubcap | `moapikey` | lua + chaves + `.manifest` (chave gratis, 25 por dia) |
| ManifestHub | `mhkey` | lua + `.manifest` |
| Steamtools.games | nenhuma | normalmente sem `.manifest` |
| Ryuu | `moapikey` | lua + chaves + `.manifest` |

Provedores de manifest request code, em ordem: 20770407, ManifestDeX, wudrm, SteamRun, OpenSteamTool.

Os arquivos ficam em `%APPDATA%\RuSteamTools\RuSteamTools\config\lua\`:

| Arquivo | Para que serve |
| --- | --- |
| `<appid>.lua` (ou `stt_<appid>.lua`) | o script LuaTools de um jogo |
| `<depot>_<gid>.manifest` | arquivos de manifest dos depots (opcional quando um provedor da o request code) |
| `keys.json` | chaves de API das fontes, ex.: `{"moapikey":"<chave do hubcap>"}` |

Tambem da pra jogar um `.lua` (e os manifests) na pasta na mao e reiniciar o cliente.

O que jogo via Lua nao faz:

- **Anti-cheat** (VAC, EAC, BattlEye, Vanguard): nao. Jogo com anti-cheat so roda com licenca de verdade pelo Steam oficial.
- **Denuvo, tickets e Steam DRM**: nao tratados nessa versao.
- Online so com fixes da comunidade (estilo online-fix), quando funcionam.

---

## Download

Binarios em [GitHub Releases](https://github.com/DuduSync/RuSteamTools/releases/latest):

| Arquivo | Plataforma |
| --- | --- |
| `RuSteamTools-Setup-<versao>.exe` | **Windows 10/11 (64-bit)**: instalador por usuario com atualizacoes automaticas |
| `RuSteamTools-<versao>-portable.zip` | **Windows 10/11 (64-bit)**: zip portatil (sem atualizacao automatica) |
| `SHA256SUMS.txt` | checksums SHA-256 para verificar |

> **Binarios sem assinatura:** no Windows SmartScreen, clique em **Mais informacoes** e depois em **Executar assim mesmo**.

As atualizacoes automaticas funcionam so na copia instalada: **menu RuSteamTools, Procurar atualizacoes** le o ultimo release deste repositorio, baixa o `RuSteamTools-Setup-<versao>.exe`, confere contra o `SHA256SUMS.txt` e instala na proxima abertura. Builds de debug e o zip portatil nunca sao substituidos.

**Linux ainda nao tem suporte** (o SteamInRust base e so Windows e macOS). O port esta planejado usando o [Aurora](https://github.com/mollie2999/Aurora) como referencia. Builds de macOS do upstream nao sao publicados aqui.

---

## Ajustes da biblioteca e downloads

- Em **Configuracoes > Armazenamento**, escolha a pasta da biblioteca e ordene os jogos instalados por tamanho ou por ultima vez jogado. Selecione jogos para ver o tamanho somado. **Mover selecionados** abre o dialogo de mover, onde da pra revisar o destino e o espaco livre antes de mexer nos arquivos.
- Na pagina **Jogos** de um amigo, combine **Jogos em comum** e **Instalados aqui** para ver quais jogos compartilhados estao neste PC. **Cooperativo online** e **Multijogador** usam os detalhes dos jogos que ja estao na sua biblioteca. Listas privadas continuam escondidas.
- Em **Downloads**, clique na engrenagem e defina um **Limite temporario de velocidade** em KB/s. Escolha 15 minutos, 30 minutos ou 1 hora. O limite salvo volta a valer quando o tempo acaba, quando voce clica em **Restaurar agora** ou quando reinicia o cliente.
- Pesquise em **Configuracoes** por um controle pelo nome. Por exemplo, digite `FPS`, `cache` ou `banda` e selecione um resultado pra ir direto nele.

---

## Capturas de tela

<table>
  <tr>
    <td width="50%">
      <img src="docs/media/pt/library.png" alt="Biblioteca">
      <p align="center"><sub><b>Biblioteca</b>: novidades, jogos recentes, colecao</sub></p>
    </td>
    <td width="50%">
      <img src="docs/media/pt/community.png" alt="Comunidade">
      <p align="center"><sub><b>Comunidade</b>: feed de atividades, capturas, analises</sub></p>
    </td>
  </tr>
  <tr>
    <td width="50%">
      <img src="docs/media/pt/profile.png" alt="Perfis">
      <p align="center"><sub><b>Perfis</b>: fundos animados, insignias, vitrines</sub></p>
    </td>
    <td width="50%">
      <img src="docs/media/pt/inventory.png" alt="Inventario">
      <p align="center"><sub><b>Inventario</b>: precos do Mercado ao vivo e historico de ordens</sub></p>
    </td>
  </tr>
  <tr>
    <td width="50%">
      <img src="docs/media/pt/bigpicture.png" alt="Big Picture">
      <p align="center"><sub><b>Big Picture</b>: interface de TV para controle</sub></p>
    </td>
    <td width="50%">
      <p align="center"><sub>Todas as capturas acima sao do RuSteamTools com dados de exemplo (<code>--demo</code>), no tema estilo Steam.</sub></p>
    </td>
  </tr>
</table>

---

## Desempenho

Medido no upstream com Ryzen 5 5600, 16 GB de RAM, Windows 11 (mediana de 3 rodadas, os dois clientes abrindo na biblioteca):

| Metrica | Steam | RuSteamTools | Diferenca |
| --- | ---: | ---: | ---: |
| Abertura fria ate a primeira janela | 6,3 s | **2,5 s** | **2,5x mais rapido** |
| Abertura fria ate a janela principal | 11,4 s | **2,4 s** | **4,8x mais rapido** |
| Abertura fria ate a biblioteca desenhada | 19,1 s | **9,6 s** | **2x mais rapido** |
| Memoria parada (private bytes) | 1.016 MB | **104 MB** | **9,8x menos** |
| CPU parada | 7,7 % | **0,08 a 0,31 %** | **25x a 96x menos** |
| Processos | 8 | **1** | **7 a menos** |
| Tamanho do binario | 1.084 MB | **42,3 MB** | **25x menor** |
| Abrir a Loja | 1,84 s | **0,81 s** | **2,3x mais rapido** |
| Abrir pagina de jogo | 0,75 s | **0,03 s** | **25x mais rapido** |
| Abrir Amigos e chat | 1,21 s | **0,05 s** | **24x mais rapido** |

Metodologia completa, numeros a quente e historico: [docs/benchmarks.md](docs/benchmarks.md).

---

## Seguranca e privacidade

- As credenciais ficam no **Gerenciador de Credenciais do Windows**.
- Conecta direto nos servidores oficiais da Steam, sem backend de terceiros e sem telemetria.
- Relatos de bug ficam locais ate voce revisar e clicar em **Abrir issue no GitHub**; SteamIDs, tokens e caminhos da sua pasta sao removidos automaticamente.
- Jogos com anti-cheat (VAC, EAC, BattlEye) sempre abrem pelo cliente oficial da Steam.

---

## Compilar do codigo-fonte

So Windows por enquanto. Requer:

- Rust stable com a toolchain GNU (`rust-toolchain.toml` escolhe `stable-x86_64-pc-windows-gnu`)
- MSYS2 MinGW64: `gcc`, `binutils`, `cmake`, `ninja` (o `voice` compila o Opus com CMake)
- MSYS2 MinGW32: `gcc`, `binutils`, para o `steamclient32.dll` de 32 bits

```powershell
$env:RUSTUP_TOOLCHAIN = "stable-x86_64-pc-windows-gnu"
$env:PATH = "C:\Users\<voce>\.cargo\bin;C:\msys64\mingw64\bin;C:\msys64\mingw32\bin;" + $env:PATH

# App de debug (target\debug\rusteamtools.exe)
cargo build -p rusteamtools

# steamclient de 32 bits para jogos 32 bits
$env:SIR_MINGW32 = "C:\msys64\mingw32\bin"
cargo xtask steamclient32

# Pacote de release: instalador, zip portatil e SHA256SUMS.txt (target\package\dist)
cargo xtask package
```

Testes:

```powershell
cargo test -p lua-rules
cargo test -p i18n
cargo test -p rusteamtools
```

Ajudante de linha de comando para desenvolvimento:

```powershell
# Baixa e salva o pacote Lua de um jogo das fontes (ex.: Celeste)
cargo run -p client --example lua_add -- 504230
```

### Variaveis de ambiente

| Variavel | O que faz |
| --- | --- |
| `RU_STEAM_LUA_DIR` | Troca a pasta de Lua (padrao `<config>\lua`) |
| `RU_STEAM_LUA_KEY_MOAPIKEY` | Chave de API do Hubcap, em vez do `keys.json` |
| `STEAMINRUST_PROXY` | Proxy HTTP da conexao com a Steam (`http://host:port`) |
| `STEAMINRUST_LOG_FILE` | Caminho do arquivo de log |

---

## Documentacao

| Doc | Conteudo |
| --- | --- |
| [docs/parity.md](docs/parity.md) | Cobertura de recursos contra o Steam oficial |
| [docs/steam-compatibility.md](docs/steam-compatibility.md) | DLL do `steamclient`, anti-cheat, Steam Play no macOS |
| [docs/benchmarks.md](docs/benchmarks.md) | Metodologia dos benchmarks, faixas e historico |
| [docs/plugin-api.md](docs/plugin-api.md) | Guia de plugins Rhai |
| [docs/themes.md](docs/themes.md) | Formato e tokens de tema |
| [CHANGELOG.md](CHANGELOG.md) | Historico de versoes |

---

## Creditos

- [SteamInRust](https://github.com/madonchik123/SteamInRust) do madonchik123: o cliente no qual este fork se baseia.
- [SteamTools](https://github.com/SteamToolsProject/SteamTools) e [OpenSteamTool](https://github.com/OpenSteam001/OpenSteamTool): o DSL de Lua, o fluxo de depot/manifest e os provedores publicos de manifest request code.
- [GameNative-LuaTools](https://github.com/DuduSync/GameNative-LuaTools): o pipeline LuaTools em Kotlin/Rust que este port segue.
- ManiLuaHub, Hubcap e as outras fontes de manifest da comunidade.

## Licenca

GPL-3.0-or-later: veja [LICENSE](LICENSE). Versoes do upstream lancadas antes da relicenca continuam sob a licenca MIT ([LICENSE-MIT-HISTORICAL](LICENSE-MIT-HISTORICAL)). O RuSteamTools e um projeto open-source nao oficial e nao e afiliado, endossado ou patrocinado pela Valve Corporation. Steam e marca registrada da Valve Corporation.

---
---

# English

<p align="center">
  <a href="#download"><b>Download</b></a> |
  <a href="#luatools-1"><b>LuaTools</b></a> |
  <a href="#screenshots"><b>Screenshots</b></a> |
  <a href="#performance"><b>Benchmarks</b></a> |
  <a href="#build-from-source"><b>Build</b></a> |
  <a href="docs/parity.md"><b>Parity</b></a>
</p>

<p align="center">
  <img alt="Downloads" src="https://img.shields.io/github/downloads/DuduSync/RuSteamTools/total?style=flat-square&label=downloads&color=2FB36B">
  <img alt="Latest release downloads" src="https://img.shields.io/github/downloads/DuduSync/RuSteamTools/latest/total?style=flat-square&label=latest%20downloads&color=2FB36B">
  <img alt="Views" src="https://visitor-badge.laobi.icu/badge?page_id=DuduSync.RuSteamTools&left_color=4F8CFF&right_color=2FB36B">
  <img alt="Stars" src="https://img.shields.io/github/stars/DuduSync/RuSteamTools?style=flat-square&color=4F8CFF">
  <img alt="Forks" src="https://img.shields.io/github/forks/DuduSync/RuSteamTools?style=flat-square&color=4F8CFF">
</p>
<p align="center">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-000000?style=flat-square&logo=rust&logoColor=white">
  <img alt="Steam" src="https://img.shields.io/badge/Steam-1B2838?style=flat-square&logo=steam&logoColor=white">
  <img alt="LuaTools" src="https://img.shields.io/badge/LuaTools-2FB36B?style=flat-square">
  <img alt="egui" src="https://img.shields.io/badge/egui-4F8CFF?style=flat-square">
  <img alt="Windows" src="https://img.shields.io/badge/Windows-0078D6?style=flat-square&logo=windows&logoColor=white">
  <img alt="GPL-3.0-or-later" src="https://img.shields.io/badge/license-GPL--3.0--or--later-2FB36B?style=flat-square">
</p>

A native, unofficial Steam desktop client written in Rust with [egui](https://github.com/emilk/egui), forked from [SteamInRust](https://github.com/madonchik123/SteamInRust) and with the **LuaTools** pipeline built in: add games you don't own to your library from any store page, then install and play them like any other game.

No Chromium, no `steamwebhelper.exe` swarm: one GPU-rendered process that talks directly to Steam's servers.

This is my personal fork. If you want the original client without the LuaTools part, get it from [madonchik123/SteamInRust](https://github.com/madonchik123/SteamInRust).

## What's in the box

- **Single process, low footprint**: ~104 MB idle private memory vs ~1 GB for Steam, ~2.5 s cold start.
- **Full desktop client**: Store, Library, Downloads, Cloud saves, Friends & Chat, Groups, Inventory, Market, Community, Profiles, Screenshots, Broadcasts, and Support.
- **Infinite Store home**: in the Steam-like layout, the Store front page keeps loading shelves (Top Sellers, Specials, New Releases, genres and more) as you scroll, each with "See more" to its full search; Top Sellers, Specials, New Releases and Coming Soon open the full filtered All Products list.
- **LuaTools built in**: an **Add via Lua** button on every store page, the **Settings > LuaTools** manager (Repair and Remove), a sandboxed Lua script parser, community manifest sources, public manifest request code providers and depot keys from the Lua script. Details in [LuaTools](#luatools-1).
- **Native Shift+Tab overlay**: drawn directly inside D3D11/D3D12 games on Windows; floating window overlay on other renderers.
- **Big Picture mode**: controller-driven TV UI with right-stick and drag scrolling, Guide/Xbox mouse chords, power menu, and screensaver.
- **Idle farming**: accumulate playtime on multiple games without launching them, with stop-after timers and pause-on-launch.
- **Anti-cheat safe**: games using VAC, EAC, or BattlEye launch through the official Steam client. Lua-added games with anti-cheat don't run this way.
- **Extensible**: custom themes ([docs/themes.md](docs/themes.md)) and sandboxed Rhai plugins ([docs/plugin-api.md](docs/plugin-api.md)).
- **Built-in bug reports**: error toasts, failed launches, and crashes capture scrubbed logs (`steamclient.log` included) for one-click GitHub issue drafts.
- **8 languages**: English, Russian, Simplified Chinese, Spanish, Brazilian Portuguese, German, French, and Turkish.

---

## LuaTools

Any game page in the Store that isn't in your library gets the **Add via Lua** button next to its price. One click fetches the game's LuaTools package (the `.lua` script plus its `.manifest` files) and adds the app, its DLCs and shared depots to your library. From there it installs through the normal download flow and starts through RuSteamTools' own `steamclient`.

**Settings > LuaTools** (also in the avatar menu, below Settings) lists every game added via Lua with its depot and manifest counts, and two actions:

- **Repair**: fetches the package again from the sources, shows what changed (lua, new and updated manifests) and merges it back into the library; if the new files fail to load, the old ones are restored (backup in `lua\.backup\<appid>`). The **Sources** block on the same screen shows each source and provider state and can test them all.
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
| `RuSteamTools-Setup-<version>.exe` | **Windows 10/11 (64-bit)**, user-level installer with auto-updates |
| `RuSteamTools-<version>-portable.zip` | **Windows 10/11 (64-bit)**, portable archive (no auto-update) |
| `SHA256SUMS.txt` | SHA-256 checksums for verification |

> **Unsigned binaries:** on Windows SmartScreen, click **More info**, then **Run anyway**.

Auto-updates work on the installed copy only: **RuSteamTools menu, Check for updates** reads this repository's latest release, downloads `RuSteamTools-Setup-<version>.exe`, checks it against `SHA256SUMS.txt` and installs it on the next start. Debug builds and the portable zip are never replaced.

**Linux is not supported yet** (upstream SteamInRust is Windows and macOS only). A port is planned with [Aurora](https://github.com/mollie2999/Aurora) as reference. macOS builds from upstream are not shipped here.

---

## Screenshots

<table>
  <tr>
    <td width="50%">
      <img src="docs/media/en/library.png" alt="Library">
      <p align="center"><sub><b>Library</b>: what's new, recent games, collection</sub></p>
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
      <img src="docs/media/en/bigpicture.png" alt="Big Picture">
      <p align="center"><sub><b>Big Picture</b>: controller-first TV interface</sub></p>
    </td>
    <td width="50%">
      <p align="center"><sub>All screenshots above are from RuSteamTools with <code>--demo</code> sample data, in the Steam-like theme.</sub></p>
    </td>
  </tr>
</table>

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
