# RandomScreenSaver

A screen saver for Windows, written in Rust: each time it starts, it runs one of your other installed screen savers,
chosen at random. In its settings you pick which ones it may choose.

<p align="center">
  <a href="https://github.com/CodeGator/RandomScreenSaver/actions/workflows/check.yml?query=branch%3Amain"><img alt="Check status" src="https://img.shields.io/github/actions/workflow/status/CodeGator/RandomScreenSaver/check.yml?branch=main&style=flat-square&label=check&labelColor=16222c&logo=github&logoColor=white"></a>
  <a href="https://github.com/CodeGator/RandomScreenSaver/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/CodeGator/RandomScreenSaver?style=flat-square&label=release&labelColor=16222c&color=fad21e"></a>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-fad21e?style=flat-square&labelColor=16222c"></a>
  <br>
  <img alt="Runs on Windows x64" src="https://img.shields.io/badge/runs%20on-Windows%20x64-fad21e?style=flat-square&labelColor=16222c">
  <img alt="Written in Rust" src="https://img.shields.io/badge/written%20in-Rust-fad21e?style=flat-square&labelColor=16222c&logo=rust&logoColor=white">
</p>

<p align="center">
  <a href="https://github.com/CodeGator/RandomScreenSaver/releases/latest"><img alt="Download RandomScreenSaver for Windows" height="40" src="https://img.shields.io/badge/Download%20for%20Windows-16222c?style=for-the-badge"></a>
</p>

## Install

Download the `.msi` from the
[latest release](https://github.com/CodeGator/RandomScreenSaver/releases/latest) and run it,
then choose **RandomScreenSaver** in Windows' screen saver settings. The
installer is not code-signed, so Windows may warn before running it.

## Build

```powershell
cargo build --release
Copy-Item target\release\RandomScreenSaver.exe target\release\RandomScreenSaver.scr
```

Copy `RandomScreenSaver.scr` somewhere permanent, then right click it and choose
**Install**. Windows runs the file from where it is.

To build the installer (`.msi`), run `tools\build-installer.ps1`. It needs the WiX Toolset v5.
The installer is not code-signed, so Windows may warn before running it.

## Which screen savers it chooses from

Those in `C:\Windows\System32` and `C:\Windows`, which are the ones Windows lists, apart from itself and the blank
one. A newly installed one is chosen from without being asked for.

## Switches

| Switch | Does |
| --- | --- |
| `/s` | Run one of the chosen screen savers |
| `/p <handle>` | Show one of them in the preview box |
| `/c` or none | Show the settings |

## Where things are

| Path | Holds |
| --- | --- |
| `src/savers.rs` | Finding, naming and running the installed screen savers |
| `src/settings.rs` | The Settings dialog |
| `src/options.rs` | Settings stored in the registry |
| `src/about.rs` | The About window |
| `assets/` | The About icon |

## Settings

A list of the installed screen savers, each with a check box, and buttons to tick or clear them all.

<img alt="The Settings window" src="docs/images/settings.png" width="360">

Each screen saver keeps its own settings: to change them, choose it in Windows' list and press **Settings**.

## License

MIT; see [LICENSE](LICENSE).

Copyright (c) 2026 CodeGator
