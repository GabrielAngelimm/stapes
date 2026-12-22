<div align="center">

<img src="design/brand/svg/stapes-app-icon.svg" width="88" alt="">

# Stapes

**Turns down a game that is too loud, before its first blast.**

[![CI](https://github.com/GabrielAngelimm/stapes/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/GabrielAngelimm/stapes/actions/workflows/ci.yml)
[![Sound](https://github.com/GabrielAngelimm/stapes/actions/workflows/sound.yml/badge.svg?branch=main)](https://github.com/GabrielAngelimm/stapes/actions/workflows/sound.yml)

[Português](README.md)

</div>

Some games open at full volume, and the scare arrives before your hand reaches the keyboard. Stapes sits next to the Windows clock and turns those games down before their first sound. Games that already play at a good volume stay as they are.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/imagens/biblioteca-escuro.webp">
  <img src="docs/imagens/biblioteca-claro.webp" alt="The Stapes library. Rainbow Six Siege is open and was turned down from 59 to 47, the player's volume.">
</picture>

The app is in Brazilian Portuguese for now, and so are the documents linked below.

The stapes is the smallest bone in the body. Inside the ear, a muscle attached to it holds it back when a sound is too loud. The app does the same to a game.

## What it does

- **One volume for every game.** You choose it while listening to a game scene. A louder game is turned down to it, and a quieter one stays as it is.
- **Protects even a game it has never seen.** A new game opens quieter, is measured over about 20 seconds of sound and moves gradually to your volume.
- **Each game your way.** In the library, you can adjust a single game, measure it again or turn its protection off.
- **Gives back what is yours.** When a game closes, its volume goes back to where it was, even after a crash.
- **Stays out of the game.** Stapes only touches the Windows volume mixer, and hears a game the way a recording app does. It injects no code and never reads the game's memory.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/imagens/painel-medindo-escuro.webp">
    <img src="docs/imagens/painel-medindo-claro.webp" width="400" alt="The panel measures Split Fiction, which starts quiet: 15 of 20 seconds.">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/imagens/painel-protegendo-escuro.webp">
    <img src="docs/imagens/painel-protegendo-claro.webp" width="400" alt="The panel protects Split Fiction, turned down from 76 to 47.">
  </picture>
</p>
<p align="center">A new game starts quiet, is measured and moves to your volume.</p>

<details>
<summary>More screens</summary>
<br>

A game's page, with a volume of its own:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/imagens/jogo-escuro.webp">
  <img src="docs/imagens/jogo-claro.webp" alt="The page of FOR HONOR, turned down from 87 to 47.">
</picture>

"Seu volume" (your volume), which shows what happens to each game as you move the slider:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/imagens/seu-volume-escuro.webp">
  <img src="docs/imagens/seu-volume-claro.webp" alt="Your volume at 47, with a line that crosses the bar of every game.">
</picture>

The introduction, the first time Stapes opens:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/imagens/apresentacao-escuro.webp">
  <img src="docs/imagens/apresentacao-claro.webp" alt="The first screen of the introduction: with Stapes, a game plays at 50. Without it, at 87.">
</picture>

</details>

## Install

Stapes runs on Windows 11, the first home version of Windows where Microsoft guarantees that a game can be heard apart from the others ([why](docs/adr/0016-so-o-windows-11.md)).

1. Download the installer from the [latest release](https://github.com/GabrielAngelimm/stapes/releases/latest).
2. Open it and click **Instalar**. It does not ask for administrator rights.
3. Choose your volume.

The installer is not code-signed yet, so Windows may warn that it does not know the program. If it does, click **More info** and then **Run anyway**. The `SHA256SUMS.txt` on the same page lets you check the file, and `gh attestation verify <file> --repo GabrielAngelimm/stapes` confirms that GitHub built it from this code.

To remove it, go to **Settings > Apps**. Open games go back to the volume they had before.

## Privacy

Nothing leaves your computer. Stapes has no account and no telemetry, and does not use the internet. Only the installer does, when Windows is missing Microsoft's WebView2.

A game's sound is heard to measure and show its volume, and is never recorded. The volumes and your choices are kept in `%LOCALAPPDATA%\Stapes`, and the theme and the window's place in `%LOCALAPPDATA%\app.stapes.desktop`.

## What it does not do

- Recognize games from outside Steam, for now.
- Turn a quiet game up. It only turns games down.
- Turn down a game that plays in exclusive mode, because that sound does not go through the Windows mixer.
- Notice that you changed the volume inside the game. When you do, use **Medir de novo** (measure again).

## Inside

There are two programs. The **engine**, in Rust, sleeps until Windows says that a program opened an audio session. It decides on the notification's own thread, with what is already in memory. The **interface**, in Tauri 2 and Svelte 5, only exists while someone is looking at it.

Measured on GitHub, on a clean machine with the audio of Windows 11 ([details](docs/desempenho.md)):

| | Measured | Limit |
| --- | --- | --- |
| From the Windows notification to the volume turned down | 0.26 to 0.44 ms | 5 ms |
| Engine with no game open | 0.00% CPU and 2.4 MB | 0.1% and 10 MB |
| Engine protecting a game | 0.00% CPU and 5.6 MB | 0.2% and 10 MB |
| Engine measuring a game | 0.23% CPU and 6.0 MB | 1% and 15 MB |
| Interface with the panel open | 100 MB | 120 MB |
| Interface after 10 minutes unused | 0, because it closes | 0 |

The volume rules know nothing about Windows, so they are tested in milliseconds, without opening a game. On every change to `main` and every pull request, GitHub also runs the whole engine with pretend games. Then it runs it on the real mixer of Windows Server 2025, which has the audio of Windows 11, with a virtual sound card. The installer is tested on a clean machine before each release.

| Document (in Portuguese) | What is in it |
| --- | --- |
| [Architecture](docs/arquitetura.md) | The parts, what happens when a game opens, and the principles |
| [Decisions](docs/adr) | Why each thing is the way it is, and what was left out |
| [Research](docs/pesquisa/primeiro-som.md) | Whether there is time to turn a game down before its first sound |
| [Performance](docs/desempenho.md) | The limits, the measurements and how to measure |
| [Development](docs/desenvolvimento.md) | Setting up, running, testing and publishing |
| [Roadmap](docs/roteiro.md) | What is missing and what may come |
| [Changes](CHANGELOG.md) | What changed in each version |

The code, its comments in Rust and the commits are in English.

## Build

With [Rust, Node and the Visual Studio tools](docs/desenvolvimento.md#o-que-instalar) installed:

```powershell
npm ci
npm run ui:build
cargo build --release -p stapes-engine -p stapes-ui
.\target\release\stapes-engine.exe
```

## License

Proprietary, all rights reserved. See [LICENSE](LICENSE). To report a vulnerability, see [SECURITY.md](SECURITY.md#in-english).

The names and covers of the games in the pictures belong to their owners, and the volumes are only examples.
